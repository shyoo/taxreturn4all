//! AcroForm inspection and the versioned mapping contract.
#![allow(clippy::float_arithmetic)] // PDF geometry only; money is integer cents.

use std::collections::BTreeSet;

use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Serialize)]
pub struct FieldInfo {
    pub name: String,
    pub field_type: String,
    /// One-based physical PDF page; rectangles use bottom-left PDF points.
    pub page: u32,
    pub rect: [f32; 4],
    pub max_length: Option<i64>,
    pub on_values: Vec<String>,
    /// Accessible tooltip, when supplied by the publisher (not a guessed label).
    pub label: Option<String>,
}

pub(crate) struct Widget {
    pub info: FieldInfo,
    pub object: ObjectId,
    pub value_object: ObjectId,
    pub flags: i64,
}

pub(crate) fn resolve<'a>(doc: &'a Document, obj: &'a Object) -> Result<&'a Object> {
    Ok(doc.dereference(obj)?.1)
}

fn inherited<'a>(doc: &'a Document, start: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    let mut dict = start;
    for _ in 0..64 {
        if let Ok(value) = dict.get(key) {
            return resolve(doc, value).ok();
        }
        dict = resolve(doc, dict.get(b"Parent").ok()?)
            .ok()?
            .as_dict()
            .ok()?;
    }
    None
}

pub(crate) fn string(obj: &Object) -> Option<String> {
    match obj {
        Object::String(bytes, _) if bytes.starts_with(&[0xfe, 0xff]) => {
            let units: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|p| u16::from_be_bytes([p[0], p[1]]))
                .collect();
            String::from_utf16(&units).ok()
        }
        Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Object::Name(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}

pub(crate) fn widgets(doc: &Document) -> Result<Vec<Widget>> {
    let mut result = Vec::new();
    for (page, page_id) in doc.get_pages() {
        let dict = doc.get_dictionary(page_id)?;
        let Ok(annots) = dict.get(b"Annots") else {
            continue;
        };
        for annot in resolve(doc, annots)?.as_array()? {
            let object = annot.as_reference()?;
            let dict = doc.get_dictionary(object)?;
            if dict.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Widget") {
                continue;
            }
            let mut names = Vec::new();
            let mut current = dict;
            let mut owner = object;
            let mut found_owner = false;
            for depth in 0..64 {
                if let Ok(t) = current.get(b"T") {
                    names.push(
                        string(t).ok_or_else(|| Error::Invalid("field name encoding".into()))?,
                    );
                    if !found_owner {
                        found_owner = true;
                    }
                }
                let Ok(parent) = current.get(b"Parent") else {
                    break;
                };
                if depth == 63 {
                    return Err(Error::Invalid("cyclic field tree".into()));
                }
                let parent_id = parent.as_reference()?;
                if !found_owner {
                    owner = parent_id;
                }
                current = doc.get_dictionary(parent_id)?;
            }
            names.reverse();
            let rect = dict.get(b"Rect")?.as_array()?;
            if rect.len() != 4 {
                return Err(Error::Invalid("field rectangle".into()));
            }
            let mut coords = [0.0; 4];
            for (dest, src) in coords.iter_mut().zip(rect) {
                *dest = src.as_float()?;
            }
            let ft = inherited(doc, dict, b"FT")
                .and_then(string)
                .unwrap_or_default();
            let mut on_values = Vec::new();
            let states = dict
                .get(b"AP")
                .ok()
                .and_then(|ap| resolve(doc, ap).ok()?.as_dict().ok()?.get(b"N").ok())
                .and_then(|normal| resolve(doc, normal).ok()?.as_dict().ok());
            if let ("Btn", Some(states)) = (ft.as_str(), states) {
                on_values = states
                    .iter()
                    .filter(|(key, _)| key.as_slice() != b"Off")
                    .map(|(key, _)| String::from_utf8_lossy(key).into_owned())
                    .collect();
                on_values.sort();
            }
            result.push(Widget {
                info: FieldInfo {
                    name: names.join("."),
                    field_type: ft,
                    page,
                    rect: coords,
                    max_length: inherited(doc, dict, b"MaxLen").and_then(|v| v.as_i64().ok()),
                    label: inherited(doc, dict, b"TU").and_then(string),
                    on_values,
                },
                object,
                value_object: owner,
                flags: inherited(doc, dict, b"Ff")
                    .and_then(|v| v.as_i64().ok())
                    .unwrap_or(0),
            });
        }
    }
    Ok(result)
}

pub fn inspect(doc: &Document) -> Result<Vec<FieldInfo>> {
    Ok(widgets(doc)?.into_iter().map(|w| w.info).collect())
}

/// Read stored AcroForm values keyed by our ids, before flattening. Checkbox values
/// are normalized to `true`/`false`, including widgets sharing a radio group.
pub fn read_values(
    doc: &Document,
    map: &FieldMap,
) -> Result<std::collections::BTreeMap<String, String>> {
    if map.overlay {
        return Err(Error::Invalid(
            "overlay maps do not store AcroForm values; inspect flattened text instead".into(),
        ));
    }
    map.validate(doc)?;
    let fields = widgets(doc)?;
    let mut result = std::collections::BTreeMap::new();
    for m in &map.fields {
        let f = fields
            .iter()
            .find(|f| f.info.name == m.field && f.info.page == m.page && f.info.rect == m.rect)
            .unwrap();
        let owner = doc.get_dictionary(f.value_object)?;
        if let Ok(value) = owner.get(b"V") {
            let value = string(value).unwrap_or_default();
            let value = if m.kind == FieldKind::Checkbox {
                (m.on_value.as_deref() == Some(value.as_str())).to_string()
            } else {
                value
            };
            result.insert(m.id.clone(), value);
        }
    }
    Ok(result)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    MoneyDollars,
    MoneyCents,
    Text,
    Checkbox,
    Ssn,
    Date,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NegativeStyle {
    #[default]
    Minus,
    Parentheses,
    /// The official form already prints parentheses: emit magnitude inside them.
    PreprintedParentheses,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub id: String,
    pub field: String,
    pub kind: FieldKind,
    pub page: u32,
    pub rect: [f32; 4],
    pub pii: bool,
    pub on_value: Option<String>,
    #[serde(default)]
    pub negative: NegativeStyle,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldMap {
    pub form: String,
    pub jurisdiction: String,
    pub year: u16,
    pub source: String,
    pub pdf: String,
    /// 1040 uses zero; attachments use the number printed on the official form.
    pub sequence: String,
    pub complete: bool,
    /// When true, the official PDF has no AcroForm widgets and `fill()` draws values directly at
    /// validated page coordinates (`[x0, y0, x1, y1]`).
    #[serde(default)]
    pub overlay: bool,
    pub fields: Vec<Mapping>,
}

impl FieldMap {
    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    pub fn validate(&self, doc: &Document) -> Result<()> {
        let sequence = regex::Regex::new(r"^[0-9]{1,3}[A-Z]?$").unwrap();
        let valid_jurisdiction = self.jurisdiction == "us"
            || (self.jurisdiction.len() == 2
                && self.jurisdiction.chars().all(|c| c.is_ascii_lowercase()));
        if !matches!(self.year, 2025 | 2026)
            || !valid_jurisdiction
            || !sequence.is_match(&self.sequence)
        {
            return Err(Error::Invalid(
                "unsupported year, jurisdiction or attachment sequence".into(),
            ));
        }
        let line = regex::Regex::new(
            r"^(us|[a-z]{2})\.[a-z][a-z0-9_]*(\.[a-z0-9_]+)*\.l(?:[0-9]+[a-z]?|[a-z]{1,2}[0-9]?)(\.[a-z0-9_]+)*$",
        )
        .unwrap();
        let identity = regex::Regex::new(r"^id\.[a-z0-9][a-z0-9_-]*(\.[a-z0-9_-]+)+$").unwrap();
        if self.overlay && self.complete {
            return Err(Error::Invalid(
                "overlay field map cannot set complete = true".into(),
            ));
        }
        let pages = doc.get_pages();
        let fields = if self.overlay {
            Vec::new()
        } else {
            inspect(doc)?
        };
        let mut ids = BTreeSet::new();
        let mut targets = BTreeSet::new();
        for m in &self.fields {
            if !m.id.starts_with("id.")
                && !m
                    .id
                    .starts_with(&format!("{}.{}.", self.jurisdiction, self.form))
                && !(self.form == "f1040sr" && m.id.starts_with("us.f1040."))
                && !(self.form == "sche" && m.id.starts_with("us.rental.property."))
                && !(self.form == "f3801" && m.id.starts_with("ca.ftb3801."))
                && !(self.form == "f3885a" && m.id.starts_with("ca.ftb3885a."))
                && !(self.jurisdiction == "ct"
                    && self.form == "f1040"
                    && (m.id.starts_with("ct.sch1.") || m.id.starts_with("ct.sch3.")))
            {
                return Err(Error::Invalid(format!(
                    "map id belongs to another form: {}",
                    m.id
                )));
            }
            if !(line.is_match(&m.id) || identity.is_match(&m.id) && m.pii)
                || !ids.insert(&m.id)
                || !targets.insert((&m.field, m.page, m.rect.map(f32::to_bits)))
            {
                return Err(Error::Invalid(format!(
                    "invalid or duplicate map id/target: {}",
                    m.id
                )));
            }
            if self.overlay {
                let Some(&page_id) = pages.get(&m.page) else {
                    return Err(Error::Invalid(format!(
                        "overlay page out of range: {} page {}",
                        m.id, m.page
                    )));
                };
                if !m.rect.iter().all(|v| v.is_finite())
                    || m.rect[2] - m.rect[0] < 4.0
                    || m.rect[3] - m.rect[1] < 7.0
                {
                    return Err(Error::Invalid(format!(
                        "invalid overlay rectangle for {}",
                        m.id
                    )));
                }
                if let Some([mx0, my0, mx1, my1]) = page_media_box(doc, page_id) {
                    let (px0, py0, px1, py1) =
                        (mx0.min(mx1), my0.min(my1), mx0.max(mx1), my0.max(my1));
                    if m.rect[0] < px0 - 1.0
                        || m.rect[1] < py0 - 1.0
                        || m.rect[2] > px1 + 1.0
                        || m.rect[3] > py1 + 1.0
                    {
                        return Err(Error::Invalid(format!(
                            "overlay rectangle outside page MediaBox: {}",
                            m.id
                        )));
                    }
                }
                if m.kind == FieldKind::Ssn && !m.pii {
                    return Err(Error::Invalid(format!("SSN field must mark pii: {}", m.id)));
                }
                continue;
            }
            let f = fields
                .iter()
                .find(|f| f.name == m.field && f.page == m.page && f.rect == m.rect)
                .ok_or_else(|| Error::Invalid(format!("map geometry/name mismatch: {}", m.id)))?;
            if (m.kind == FieldKind::Checkbox) != (f.field_type == "Btn")
                || (m.kind != FieldKind::Checkbox && f.field_type != "Tx")
                || (m.kind == FieldKind::Ssn && !m.pii)
                || (m.kind == FieldKind::Checkbox
                    && !m.on_value.as_ref().is_some_and(|v| f.on_values.contains(v)))
            {
                return Err(Error::Invalid(format!(
                    "map type/on-value mismatch: {}",
                    m.id
                )));
            }
        }
        if self.complete && targets.len() != fields.len() {
            return Err(Error::Invalid(format!("incomplete map for {}", self.form)));
        }
        Ok(())
    }
}

pub(crate) fn page_media_box(doc: &Document, mut page_id: ObjectId) -> Option<[f32; 4]> {
    for _ in 0..64 {
        let dict = doc.get_dictionary(page_id).ok()?;
        if let Ok(obj) = dict.get(b"MediaBox")
            && let Ok(mb) = resolve(doc, obj)
            && let Ok(arr) = mb.as_array()
            && arr.len() == 4
        {
            let mut out = [0.0f32; 4];
            for (dst, src) in out.iter_mut().zip(arr) {
                *dst = match src {
                    Object::Integer(i) => *i as f32,
                    Object::Real(r) => *r,
                    _ => return None,
                };
            }
            return Some(out);
        }
        page_id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_two_letter_state_codes() {
        let doc = Document::with_version("1.7");
        let make_map = |jur: &str| FieldMap {
            form: "f1".into(),
            jurisdiction: jur.into(),
            year: 2025,
            source: "src".into(),
            pdf: "pdf".into(),
            sequence: "00".into(),
            complete: false,
            overlay: false,
            fields: vec![],
        };

        // Accept "us" and any lowercase 2-letter code
        assert!(make_map("us").validate(&doc).is_ok());
        assert!(make_map("ca").validate(&doc).is_ok());
        assert!(make_map("ny").validate(&doc).is_ok());
        assert!(make_map("ds").validate(&doc).is_ok());

        // Reject invalid jurisdictions
        assert!(make_map("usa").validate(&doc).is_err());
        assert!(make_map("c").validate(&doc).is_err());
        assert!(make_map("CA").validate(&doc).is_err());
        assert!(make_map("12").validate(&doc).is_err());
        assert!(make_map("california").validate(&doc).is_err());
    }

    #[test]
    fn validates_overlay_bounds_and_disallows_complete() {
        use lopdf::dictionary;

        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            dictionary! {"Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1}.into(),
        );
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", catalog);

        let base_field = Mapping {
            id: "ct.f1040.l1".into(),
            field: "Line 1".into(),
            kind: FieldKind::MoneyDollars,
            page: 1,
            rect: [450.0, 600.0, 540.0, 614.0],
            pii: false,
            on_value: None,
            negative: NegativeStyle::Minus,
        };
        let valid = FieldMap {
            form: "f1040".into(),
            jurisdiction: "ct".into(),
            year: 2025,
            source: "src".into(),
            pdf: "pdf".into(),
            sequence: "0".into(),
            complete: false,
            overlay: true,
            fields: vec![base_field.clone()],
        };
        assert!(valid.validate(&doc).is_ok());

        let mut complete_bad = valid.clone();
        complete_bad.complete = true;
        assert!(complete_bad.validate(&doc).is_err());

        let mut bad_page = valid.clone();
        bad_page.fields[0].page = 2;
        assert!(bad_page.validate(&doc).is_err());

        let mut out_of_bounds = valid.clone();
        out_of_bounds.fields[0].rect = [580.0, 600.0, 650.0, 614.0];
        assert!(out_of_bounds.validate(&doc).is_err());

        let mut inverted = valid.clone();
        inverted.fields[0].rect = [500.0, 600.0, 450.0, 614.0];
        assert!(inverted.validate(&doc).is_err());

        let mut letter_line = valid;
        letter_line.fields[0] = Mapping {
            id: "sc.sc1040.la".into(),
            ..base_field
        };
        letter_line.form = "sc1040".into();
        letter_line.jurisdiction = "sc".into();
        assert!(letter_line.validate(&doc).is_ok());
    }
}
