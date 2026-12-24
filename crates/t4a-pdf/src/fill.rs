//! Rendering uses floating-point PDF points, never floating-point tax amounts.
#![allow(clippy::float_arithmetic)]

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{
    Document, Object, ObjectId, Stream,
    content::{Content, Operation},
    dictionary,
};
use t4a_money::Money;

use crate::fields::{resolve, widgets};
use crate::unicode_font::{
    UnicodeFont, install_unicode_font_on_page, install_unicode_font_on_xobject,
};
use crate::{Error, FieldKind, FieldMap, NegativeStyle, Result};

/// Options controlling PDF text rendering.
#[derive(Debug, Default, Clone, Copy)]
pub struct FillOptions<'a> {
    /// Optional TrueType font used when a field contains characters outside `WinAnsiEncoding`.
    pub unicode_font: Option<&'a UnicodeFont>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Money(Money),
    Text(String),
    Checkbox(bool),
}

pub struct FilledForm {
    doc: Document,
    map: FieldMap,
    drawings: Vec<(u32, Vec<u8>)>,
}

/// Only obtainable by flattening a filled official form.
#[derive(Clone)]
pub struct PrintedForm {
    pub(crate) doc: Document,
    pub(crate) form: String,
    pub(crate) jurisdiction: String,
    pub(crate) sequence: String,
}

impl PrintedForm {
    /// Keep selected physical pages of an already flattened official form.
    /// Form 8863 requires additional copies of page 2 for additional students.
    pub fn retain_pages(mut self, keep: &[u32]) -> Result<Self> {
        let pages = self.doc.get_pages();
        if keep.is_empty() || keep.iter().any(|p| !pages.contains_key(p)) {
            return Err(Error::Invalid("invalid official page selection".into()));
        }
        let remove: Vec<_> = pages
            .keys()
            .filter(|p| !keep.contains(p))
            .copied()
            .collect();
        self.doc.delete_pages(&remove);
        self.doc.prune_objects();
        Ok(self)
    }

    pub fn form_code(&self) -> &str {
        &self.form
    }
    pub fn document(&self) -> &Document {
        &self.doc
    }
    pub fn into_document(self) -> Document {
        self.doc
    }
    pub fn save(&mut self, path: impl AsRef<std::path::Path>) -> std::io::Result<std::fs::File> {
        self.doc.save(path)
    }
}

fn formatted(
    kind: FieldKind,
    style: NegativeStyle,
    max_length: Option<i64>,
    value: &Value,
) -> Result<String> {
    match (kind, value) {
        (FieldKind::MoneyDollars | FieldKind::MoneyCents, Value::Money(m)) => {
            let amount = if kind == FieldKind::MoneyDollars {
                let cents = m.cents();
                // Round without overflowing i64 at its endpoints.
                let d = cents / 100;
                let r = cents % 100;
                (d + if r.abs() >= 50 { cents.signum() } else { 0 }).to_string()
            } else {
                m.to_string()
            };
            Ok(if let Some(magnitude) = amount.strip_prefix('-') {
                match style {
                    NegativeStyle::Minus => amount.clone(),
                    NegativeStyle::Parentheses => format!("({magnitude})"),
                    NegativeStyle::PreprintedParentheses => magnitude.to_string(),
                }
            } else {
                amount
            })
        }
        (FieldKind::Ssn, Value::Text(text)) => {
            let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() != 9 || !text.chars().all(|c| c.is_ascii_digit() || c == '-') {
                return Err(Error::Invalid("SSN must contain nine digits".into()));
            }
            Ok(digits)
        }
        (FieldKind::Text, Value::Text(text)) => {
            if max_length == Some(9) && text.len() == 10 {
                let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() == 9 {
                    return Ok(digits);
                }
            }
            if max_length == Some(3) && text.len() > 3 {
                let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() == 3 {
                    return Ok(digits);
                }
            }
            Ok(text.clone())
        }
        (FieldKind::Date, Value::Text(text)) => {
            if max_length == Some(8) {
                if text.len() == 10 && text.as_bytes()[4] == b'-' && text.as_bytes()[7] == b'-' {
                    let (y, m, d) = (&text[0..4], &text[5..7], &text[8..10]);
                    return Ok(format!("{m}{d}{y}"));
                }
                if text.len() == 10 && text.as_bytes()[2] == b'/' && text.as_bytes()[5] == b'/' {
                    let (m, d, y) = (&text[0..2], &text[3..5], &text[6..10]);
                    return Ok(format!("{m}{d}{y}"));
                }
            }
            Ok(text.clone())
        }
        (FieldKind::Checkbox, Value::Checkbox(b)) => Ok(if *b { "X" } else { "" }.into()),
        _ => Err(Error::Invalid("value does not match field type".into())),
    }
}

/// Add private, uniquely named font resources without changing official fonts.
pub(crate) fn install_font(doc: &mut Document, page_id: lopdf::ObjectId) -> Result<()> {
    let resources =
        inherited_page(doc, page_id, b"Resources")?.unwrap_or(Object::Dictionary(dictionary! {}));
    let mut resources = resolve(doc, &resources)?.as_dict()?.clone();
    let mut fonts = match resources.get(b"Font") {
        Ok(f) => resolve(doc, f)?.as_dict()?.clone(),
        Err(_) => dictionary! {},
    };
    fonts.set("T4AOutputFont", dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier", "Encoding" => "WinAnsiEncoding"
    });
    resources.set("Font", fonts);
    doc.get_dictionary_mut(page_id)?.set("Resources", resources);
    Ok(())
}

pub(crate) fn inherited_page(
    doc: &Document,
    mut id: lopdf::ObjectId,
    key: &[u8],
) -> Result<Option<Object>> {
    for _ in 0..64 {
        let dict = doc.get_dictionary(id)?;
        if let Ok(value) = dict.get(key) {
            return Ok(Some(value.clone()));
        }
        let Ok(parent) = dict.get(b"Parent") else {
            return Ok(None);
        };
        id = parent.as_reference()?;
    }
    Err(Error::Invalid("cyclic page tree".into()))
}

/// Encode a string as PDF WinAnsi (CP1252 printable subset), rejecting controls and unsupported glyphs.
pub(crate) fn encode_winansi(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let byte = match ch {
            '\u{0020}'..='\u{007E}' | '\u{00A0}'..='\u{00FF}' => ch as u8,
            '\u{20AC}' => 0x80, // €
            '\u{201A}' => 0x82, // ‚
            '\u{0192}' => 0x83, // ƒ
            '\u{201E}' => 0x84, // „
            '\u{2026}' => 0x85, // …
            '\u{2020}' => 0x86, // †
            '\u{2021}' => 0x87, // ‡
            '\u{02C6}' => 0x88, // ˆ
            '\u{2030}' => 0x89, // ‰
            '\u{0160}' => 0x8A, // Š
            '\u{2039}' => 0x8B, // ‹
            '\u{0152}' => 0x8C, // Œ
            '\u{017D}' => 0x8E, // Ž
            '\u{2018}' => 0x91, // ‘
            '\u{2019}' => 0x92, // ’
            '\u{201C}' => 0x93, // “
            '\u{201D}' => 0x94, // ”
            '\u{2022}' => 0x95, // •
            '\u{2013}' => 0x96, // –
            '\u{2014}' => 0x97, // —
            '\u{02DC}' => 0x98, // ˜
            '\u{2122}' => 0x99, // ™
            '\u{0161}' => 0x9A, // š
            '\u{203A}' => 0x9B, // ›
            '\u{0153}' => 0x9C, // œ
            '\u{017E}' => 0x9E, // ž
            '\u{0178}' => 0x9F, // Ÿ
            _ => {
                return Err(Error::Invalid(
                    "only WinAnsi-encodable characters are supported".into(),
                ));
            }
        };
        out.push(byte);
    }
    Ok(out)
}

fn pdf_text_string(text: &str) -> Object {
    if text.is_ascii() {
        Object::string_literal(text)
    } else {
        let mut bytes = Vec::with_capacity(2 + text.len() * 2);
        bytes.extend_from_slice(&[0xFE, 0xFF]);
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        Object::String(bytes, lopdf::StringFormat::Hexadecimal)
    }
}

/// Inputs with unsupported glyphs, controls or too much text fail instead of silently clipping.
pub(crate) fn text_ops(text: &str, rect: [f32; 4], right: bool) -> Result<Vec<Operation>> {
    let encoded = encode_winansi(text)?;
    let [rx0, ry0, rx1, ry1] = rect;
    let (x, y, x2, y2) = (rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
    let width = x2 - x - 4.0;
    let height = y2 - y;
    let size = 10.0_f32
        .min(height - 2.0)
        .min(width / (encoded.len().max(1) as f32 * 0.6));
    if size < 5.0 {
        return Err(Error::Invalid("text does not fit field".into()));
    }
    let tx = if right {
        x2 - 2.0 - encoded.len() as f32 * size * 0.6
    } else {
        x + 2.0
    };
    Ok(vec![
        Operation::new("q", vec![]),
        Operation::new(
            "re",
            vec![x.into(), y.into(), (x2 - x).into(), height.into()],
        ),
        Operation::new("W", vec![]),
        Operation::new("n", vec![]),
        Operation::new("BT", vec![]),
        Operation::new("g", vec![0.into()]),
        Operation::new(
            "Tf",
            vec![Object::Name(b"T4AOutputFont".to_vec()), size.into()],
        ),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                tx.into(),
                (y + 2.0).into(),
            ],
        ),
        Operation::new(
            "Tj",
            vec![Object::String(encoded, lopdf::StringFormat::Literal)],
        ),
        Operation::new("ET", vec![]),
        Operation::new("Q", vec![]),
    ])
}

fn field_ops(
    text: &str,
    rect: [f32; 4],
    right: bool,
    cells: Option<i64>,
) -> Result<Vec<Operation>> {
    let [rx0, ry0, rx1, ry1] = rect;
    let rect = [rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1)];
    let mut ops = text_ops(text, rect, right)?;
    if let Some(cells) = cells.filter(|n| *n > 0) {
        let cell = (rect[2] - rect[0]) / cells as f32;
        let size = 10.0_f32.min(rect[3] - rect[1] - 2.0).min(cell / 0.6);
        if size < 5.0 {
            return Err(Error::Invalid("comb cells are too narrow".into()));
        }
        for op in &mut ops {
            if op.operator == "Tf" {
                op.operands[1] = size.into();
            }
            if op.operator == "Tm" {
                op.operands[4] = (rect[0] + (cell - size * 0.6) / 2.0).into();
            }
        }
        let position = ops.iter().position(|o| o.operator == "Tj").unwrap();
        // One string in the text layer, with each character centered in its comb cell.
        ops.insert(
            position,
            Operation::new("Tc", vec![(cell - size * 0.6).into()]),
        );
    }
    Ok(ops)
}

/// Fill an official blank. Values are keyed by map ids; unknown ids are errors.
pub fn fill(doc: Document, map: &FieldMap, values: &BTreeMap<String, Value>) -> Result<FilledForm> {
    fill_with_options(doc, map, values, &FillOptions::default())
}

/// Fill an official blank with explicit rendering options (e.g., Unicode CID font fallback).
pub fn fill_with_options(
    mut doc: Document,
    map: &FieldMap,
    values: &BTreeMap<String, Value>,
    options: &FillOptions<'_>,
) -> Result<FilledForm> {
    map.validate(&doc)?;
    for id in values.keys() {
        if !map.fields.iter().any(|m| &m.id == id) {
            return Err(Error::Invalid(format!("unmapped value id: {id}")));
        }
    }
    let fields = if map.overlay {
        for &page_id in doc.get_pages().values() {
            if let Some(res) = inherited_page(&doc, page_id, b"Resources")?
                && let Ok(fonts) = resolve(&doc, &res)?.as_dict()?.get(b"Font")
                && resolve(&doc, fonts)?
                    .as_dict()
                    .is_ok_and(|d| d.has(b"T4AOutputFont"))
            {
                return Err(Error::Invalid("expected an official blank PDF".into()));
            }
        }
        Vec::new()
    } else {
        let fields = widgets(&doc)?;
        // Reject user-filled nonblank inputs: their existing values must not disappear on flattening.
        // Official blanks may contain ReadOnly static defaults, whitespace padding, or untouched /V == /DV.
        for field in &fields {
            if field.flags & 1 != 0 {
                continue;
            }
            let d = doc.get_dictionary(field.value_object)?;
            if let Ok(raw_v) = d.get(b"V") {
                let v = resolve(&doc, raw_v)?;
                // Official blanks like NJ-1040 line 6 ("x  1000") may contain a stray "." placeholder /V without /DV.
                let blank = match v {
                    Object::String(s, _) => s.iter().all(u8::is_ascii_whitespace) || s == b".",
                    Object::Name(s) => s == b"Off",
                    Object::Null => true,
                    _ => false,
                };
                let matches_default = d
                    .get(b"DV")
                    .ok()
                    .and_then(|dv| resolve(&doc, dv).ok())
                    .is_some_and(|dv| dv == v);
                if !blank && !matches_default {
                    return Err(Error::Invalid("expected an official blank PDF".into()));
                }
            }
        }
        fields
    };
    for page in doc.get_pages().values() {
        install_font(&mut doc, *page)?;
    }
    let mut drawings = Vec::new();
    let mut selected: BTreeMap<ObjectId, String> = BTreeMap::new();
    let mut used_unicode: BTreeMap<u16, (char, f32)> = BTreeMap::new();
    let mut unicode_pages: BTreeSet<u32> = BTreeSet::new();
    let mut unicode_xobjects: Vec<ObjectId> = Vec::new();
    for mapping in &map.fields {
        let Some(value) = values.get(&mapping.id) else {
            continue;
        };
        if map.overlay {
            let text = formatted(mapping.kind, mapping.negative, None, value)?;
            if mapping.kind == FieldKind::Checkbox && text.is_empty() {
                continue;
            }
            let right = matches!(
                mapping.kind,
                FieldKind::MoneyDollars | FieldKind::MoneyCents
            );
            let page_ops = match field_ops(&text, mapping.rect, right, None) {
                Ok(page_ops) => page_ops,
                Err(winansi_err) => {
                    if let Some(unicode_font) = options.unicode_font
                        && encode_winansi(&text).is_err()
                    {
                        unicode_pages.insert(mapping.page);
                        unicode_font.text_ops(
                            &text,
                            mapping.rect,
                            right,
                            None,
                            &mut used_unicode,
                        )?
                    } else {
                        return Err(winansi_err);
                    }
                }
            };
            drawings.push((
                mapping.page,
                Content {
                    operations: page_ops,
                }
                .encode()?,
            ));
            continue;
        }
        let field = fields
            .iter()
            .find(|f| {
                f.info.name == mapping.field
                    && f.info.page == mapping.page
                    && f.info.rect == mapping.rect
            })
            .unwrap();
        let text = formatted(mapping.kind, mapping.negative, field.info.max_length, value)?;
        if field
            .info
            .max_length
            .is_some_and(|max| text.chars().count() as i64 > max)
        {
            return Err(Error::Invalid(format!(
                "maximum field length exceeded: {}",
                mapping.id
            )));
        }
        let button = mapping.kind == FieldKind::Checkbox;
        if button && field.flags & (1 << 16) != 0 {
            return Err(Error::Invalid("push buttons are unsupported".into()));
        }
        let stored = if button {
            let name = if matches!(value, Value::Checkbox(true)) {
                mapping.on_value.as_deref().unwrap()
            } else {
                "Off"
            };
            if name != "Off"
                && selected
                    .insert(field.value_object, name.to_string())
                    .is_some()
            {
                return Err(Error::Invalid(
                    "multiple selections in one button group".into(),
                ));
            }
            doc.get_dictionary_mut(field.object)?
                .set("AS", Object::Name(name.as_bytes().to_vec()));
            Object::Name(name.as_bytes().to_vec())
        } else {
            pdf_text_string(&text)
        };
        // An Off widget must not overwrite a selected sibling group's V.
        if !button
            || !selected.contains_key(&field.value_object)
            || matches!(value, Value::Checkbox(true))
        {
            doc.get_dictionary_mut(field.value_object)?.set("V", stored);
        }
        let right = matches!(
            mapping.kind,
            FieldKind::MoneyDollars | FieldKind::MoneyCents
        );
        let cells = if field.flags & (1 << 24) != 0 {
            field.info.max_length
        } else {
            None
        };
        let [rx0, ry0, rx1, ry1] = mapping.rect;
        let (x, y, x2, y2) = (rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
        let (page_ops, ap_ops, uses_unicode) = match field_ops(&text, mapping.rect, right, cells) {
            Ok(page_ops) => (
                page_ops,
                field_ops(&text, [0.0, 0.0, x2 - x, y2 - y], right, cells)?,
                false,
            ),
            Err(winansi_err) => {
                if let Some(unicode_font) = options.unicode_font
                    && encode_winansi(&text).is_err()
                {
                    let page_ops = unicode_font.text_ops(
                        &text,
                        mapping.rect,
                        right,
                        cells,
                        &mut used_unicode,
                    )?;
                    let ap_ops = unicode_font.text_ops(
                        &text,
                        [0.0, 0.0, x2 - x, y2 - y],
                        right,
                        cells,
                        &mut used_unicode,
                    )?;
                    (page_ops, ap_ops, true)
                } else {
                    return Err(winansi_err);
                }
            }
        };
        if uses_unicode {
            unicode_pages.insert(mapping.page);
        }
        drawings.push((
            mapping.page,
            Content {
                operations: page_ops,
            }
            .encode()?,
        ));
        let appearance = Content { operations: ap_ops }.encode()?;
        let ap_id = doc.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "FormType" => 1,
            "BBox" => vec![0.into(),0.into(),(x2-x).into(),(y2-y).into()],
            "Resources" => dictionary! {"Font" => dictionary! {"T4AOutputFont" => dictionary! {
                "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier", "Encoding" => "WinAnsiEncoding"
            }}}
        }, appearance));
        if uses_unicode {
            unicode_xobjects.push(ap_id);
        }
        let normal = if button {
            let blank = doc.add_object(Stream::new(dictionary! {
                "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(),0.into(),(x2-x).into(),(y2-y).into()]
            }, Vec::new()));
            let mut states = dictionary! {"Off" => blank};
            states.set(
                mapping.on_value.as_ref().unwrap().as_bytes().to_vec(),
                if text.is_empty() { blank } else { ap_id },
            );
            Object::Dictionary(states)
        } else {
            ap_id.into()
        };
        doc.get_dictionary_mut(field.object)?
            .set("AP", dictionary! {"N" => normal});
    }
    if !used_unicode.is_empty()
        && let Some(unicode_font) = options.unicode_font
    {
        let font_id = unicode_font.embed_in_document(&mut doc, &used_unicode)?;
        let pages = doc.get_pages();
        for page_num in unicode_pages {
            install_unicode_font_on_page(&mut doc, pages[&page_num], font_id)?;
        }
        for ap_id in unicode_xobjects {
            install_unicode_font_on_xobject(&mut doc, ap_id, font_id)?;
        }
    }
    if let Ok(acro) = doc.catalog()?.get(b"AcroForm") {
        let acro = acro.as_reference()?;
        let dict = doc.get_dictionary_mut(acro)?;
        dict.remove(b"XFA");
        dict.set("NeedAppearances", false);
    }
    doc.catalog_mut()?.remove(b"Perms");
    doc.catalog_mut()?.remove(b"OpenAction");
    doc.catalog_mut()?.remove(b"AA");
    // Clear any stale `/Encrypt` trailer from an already-decrypted input before saving.
    crate::load::strip_stale_encrypt_trailer(&mut doc);
    // Drop XFA streams and invalidated signatures from the saved file, too.
    doc.prune_objects();
    Ok(FilledForm {
        doc,
        map: map.clone(),
        drawings,
    })
}

fn append_page_contents(doc: &mut Document, page_id: ObjectId, content: Vec<u8>) -> Result<()> {
    let mut current: Vec<Object> = match doc.get_dictionary(page_id)?.get(b"Contents") {
        Ok(Object::Reference(id)) => {
            let mut deref_id = *id;
            let mut depth = 0;
            loop {
                match doc.get_object(deref_id) {
                    Ok(Object::Array(arr)) => break arr.clone(),
                    Ok(Object::Reference(next)) if depth < 8 => {
                        deref_id = *next;
                        depth += 1;
                    }
                    _ => break vec![Object::Reference(deref_id)],
                }
            }
        }
        Ok(Object::Array(arr)) => arr.clone(),
        _ => Vec::new(),
    };
    let mut wrapped = Vec::new();
    if !current.is_empty() {
        // Isolate any unbalanced q/cm state left by the underlying official page streams
        // so flattened field overlays always render in clean page coordinates.
        let save_id = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
        current.insert(0, Object::Reference(save_id));
        wrapped.extend_from_slice(b"Q\n");
    }
    wrapped.extend_from_slice(&content);
    let stream_id = doc.add_object(Stream::new(dictionary! {}, wrapped));
    current.push(Object::Reference(stream_id));
    doc.get_dictionary_mut(page_id)?.set("Contents", current);
    Ok(())
}

fn obj_as_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(v) => Some(*v),
        Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

/// Replace the IRS optical-dropout light-cyan background fill (`0.863 1 0.984 rg`)
/// with pure white (`1 1 1 rg`) on flattened filing copies so printed/viewed Form 1040
/// pages have a crisp white background without modifying the official blank on disk.
fn strip_dropout_background_tint(doc: &mut Document) -> Result<()> {
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let mut visited: BTreeSet<ObjectId> = BTreeSet::new();
    let mut stream_ids: Vec<ObjectId> = Vec::new();
    for page_id in page_ids {
        let Ok(contents) = doc.get_dictionary(page_id).and_then(|d| d.get(b"Contents")) else {
            continue;
        };
        let refs: Vec<Object> = match contents {
            Object::Reference(id) => {
                let mut deref_id = *id;
                let mut depth = 0;
                loop {
                    match doc.get_object(deref_id) {
                        Ok(Object::Array(arr)) => break arr.clone(),
                        Ok(Object::Reference(next)) if depth < 8 => {
                            deref_id = *next;
                            depth += 1;
                        }
                        _ => break vec![Object::Reference(deref_id)],
                    }
                }
            }
            Object::Array(arr) => arr.clone(),
            _ => Vec::new(),
        };
        for item in refs {
            if let Object::Reference(id) = item
                && visited.insert(id)
            {
                stream_ids.push(id);
            }
        }
    }
    for sid in stream_ids {
        let raw_bytes = {
            let Ok(Object::Stream(stream)) = doc.get_object(sid) else {
                continue;
            };
            if stream.dict.has(b"Filter") {
                match stream.decompressed_content() {
                    Ok(bytes) => bytes,
                    Err(_) => continue,
                }
            } else {
                stream.content.clone()
            }
        };
        let Ok(mut content) = Content::decode(&raw_bytes) else {
            continue;
        };
        let mut changed = false;
        for op in &mut content.operations {
            if op.operator == "rg"
                && op.operands.len() == 3
                && let (Some(r), Some(g), Some(b)) = (
                    obj_as_f32(&op.operands[0]),
                    obj_as_f32(&op.operands[1]),
                    obj_as_f32(&op.operands[2]),
                )
                && (r - 0.863).abs() < 0.01
                && (g - 1.0).abs() < 0.01
                && (b - 0.984).abs() < 0.01
            {
                op.operands = vec![1.into(), 1.into(), 1.into()];
                changed = true;
            }
        }
        if changed {
            let encoded = content.encode()?;
            if let Ok(Object::Stream(stream)) = doc.get_object_mut(sid) {
                stream.set_plain_content(encoded);
            }
        }
    }
    Ok(())
}

impl FilledForm {
    /// Inspect/save this document for a pre-flatten round trip. Do not log taxpayer values.
    pub fn document(&self) -> &Document {
        &self.doc
    }

    pub fn flatten(mut self) -> Result<PrintedForm> {
        strip_dropout_background_tint(&mut self.doc)?;
        let pages = self.doc.get_pages();
        let mut by_page: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for (page, bytes) in self.drawings {
            let entry = by_page.entry(page).or_default();
            if !entry.is_empty() && !entry.ends_with(b"\n") {
                entry.push(b'\n');
            }
            entry.extend_from_slice(&bytes);
        }
        for (page, bytes) in by_page {
            append_page_contents(&mut self.doc, pages[&page], bytes)?;
        }
        for page in pages.values() {
            let annots = self.doc.get_dictionary(*page)?.get(b"Annots").ok().cloned();
            if let Some(annots) = annots {
                let keep = resolve(&self.doc, &annots)?
                    .as_array()?
                    .iter()
                    .filter_map(|a| {
                        let d = resolve(&self.doc, a).ok()?.as_dict().ok()?;
                        (d.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Widget"))
                            .then_some(a.clone())
                    })
                    .collect::<Vec<_>>();
                self.doc.get_dictionary_mut(*page)?.set("Annots", keep);
            }
        }
        self.doc.catalog_mut()?.remove(b"AcroForm");
        self.doc.prune_objects();
        Ok(PrintedForm {
            doc: self.doc,
            form: self.map.form,
            jurisdiction: self.map.jurisdiction,
            sequence: self.map.sequence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_winansi_maps_accented_latin_and_cp1252_subset() {
        assert_eq!(encode_winansi("José García").unwrap(), b"Jos\xE9 Garc\xEDa");
        assert_eq!(
            encode_winansi("Renée Müller").unwrap(),
            b"Ren\xE9e M\xFCller"
        );
        assert_eq!(
            encode_winansi("François Lefèvre").unwrap(),
            b"Fran\xE7ois Lef\xE8vre"
        );
        assert_eq!(
            encode_winansi("€100—‘ok’").unwrap(),
            b"\x80100\x97\x91ok\x92"
        );

        let all_cp1252_mid = "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ";
        assert_eq!(
            encode_winansi(all_cp1252_mid).unwrap(),
            vec![
                0x80, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8E, 0x91,
                0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9E, 0x9F,
            ]
        );
        assert_eq!(
            encode_winansi("\u{00A0}¿Àÿ").unwrap(),
            vec![0xA0, 0xBF, 0xC0, 0xFF]
        );
    }

    #[test]
    fn encode_winansi_rejects_controls_cjk_cyrillic_and_emoji() {
        for bad in [
            "\n",
            "\r",
            "\t",
            "\0",
            "\x7F",
            "\u{0080}",
            "\u{0081}",
            "\u{009F}",
            "김철수",
            "田中",
            "Иван",
            "😀",
            "José😀",
        ] {
            let err = encode_winansi(bad).unwrap_err();
            assert!(
                err.to_string().contains("WinAnsi"),
                "unexpected error for {bad:?}: {err}"
            );
        }
    }

    #[test]
    fn text_ops_uses_glyph_count_for_fitting_and_right_alignment() {
        let rect = [10.0, 20.0, 200.0, 40.0];
        let ascii_ops = text_ops("Jose", rect, true).unwrap();
        let latin_ops = text_ops("José", rect, true).unwrap();

        let tf_size = |ops: &[Operation]| -> f32 {
            ops.iter().find(|op| op.operator == "Tf").unwrap().operands[1]
                .as_float()
                .unwrap()
        };
        let tm_x = |ops: &[Operation]| -> f32 {
            ops.iter().find(|op| op.operator == "Tm").unwrap().operands[4]
                .as_float()
                .unwrap()
        };
        assert_eq!(tf_size(&latin_ops), tf_size(&ascii_ops));
        assert_eq!(tm_x(&latin_ops), tm_x(&ascii_ops));

        let tj = latin_ops.iter().find(|op| op.operator == "Tj").unwrap();
        assert_eq!(
            tj.operands[0],
            Object::String(b"Jos\xE9".to_vec(), lopdf::StringFormat::Literal)
        );

        // Tight box: 4 glyphs fit at size 5.0 (width 16 - 4 = 12 => 12 / (4 * 0.6) = 5.0),
        // whereas 5 UTF-8 bytes would fail (< 5.0).
        let tight = [0.0, 0.0, 16.0, 20.0];
        assert!(text_ops("José", tight, false).is_ok());

        // Verify Content encode -> decode preserves literal WinAnsi bytes.
        let encoded_stream = Content {
            operations: text_ops("€100—‘ok’ (x)", rect, false).unwrap(),
        }
        .encode()
        .unwrap();
        let decoded = Content::decode(&encoded_stream).unwrap();
        let decoded_tj = decoded
            .operations
            .iter()
            .find(|op| op.operator == "Tj")
            .unwrap();
        assert_eq!(
            decoded_tj.operands[0].as_str().unwrap(),
            b"\x80100\x97\x91ok\x92 (x)"
        );
    }

    #[test]
    fn field_ops_comb_cells_emit_single_winansi_bytes_with_tc() {
        let ops = field_ops("José", [0.0, 0.0, 48.0, 20.0], false, Some(4)).unwrap();
        assert!(ops.iter().any(|op| op.operator == "Tc"));
        let tj = ops.iter().find(|op| op.operator == "Tj").unwrap();
        assert_eq!(
            tj.operands[0],
            Object::String(b"Jos\xE9".to_vec(), lopdf::StringFormat::Literal)
        );
    }

    #[test]
    fn fill_with_options_embeds_cid_unicode_font_and_roundtrips_tounicode() {
        use crate::fields::FieldMap;
        use crate::unicode_font::test_util::build_minimal_unicode_ttf;
        use crate::unicode_font::{UNICODE_FONT_RESOURCE, UnicodeFont};

        // Build a synthetic official blank PDF with two AcroForm text widgets on page 1.
        let mut blank = Document::with_version("1.7");
        let pages_id = blank.new_object_id();
        let page_id = blank.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        let w1 = blank.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "FT" => "Tx",
            "T" => Object::string_literal("TaxpayerName"),
            "Rect" => vec![72.into(), 700.into(), 320.into(), 720.into()],
            "P" => page_id,
        });
        let w2 = blank.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "FT" => "Tx",
            "T" => Object::string_literal("SpouseName"),
            "Rect" => vec![72.into(), 660.into(), 320.into(), 680.into()],
            "P" => page_id,
        });
        blank
            .get_dictionary_mut(page_id)
            .unwrap()
            .set("Annots", vec![w1.into(), w2.into()]);
        blank.objects.insert(
            pages_id,
            dictionary! {"Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1}.into(),
        );
        let acro = blank.add_object(dictionary! {"Fields" => vec![w1.into(), w2.into()]});
        let catalog = blank.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => acro,
        });
        blank.trailer.set("Root", catalog);

        let map = FieldMap::parse(
            r#"
form = "f1040"
jurisdiction = "us"
year = 2025
source = "synthetic"
pdf = "unused.pdf"
sequence = "00"
complete = true

[[fields]]
id = "id.taxpayer.name.full"
field = "TaxpayerName"
kind = "text"
page = 1
rect = [72.0, 700.0, 320.0, 720.0]
pii = true

[[fields]]
id = "id.spouse.name.full"
field = "SpouseName"
kind = "text"
page = 1
rect = [72.0, 660.0, 320.0, 680.0]
pii = true
"#,
        )
        .unwrap();

        let font = UnicodeFont::from_ttf_bytes(build_minimal_unicode_ttf()).unwrap();

        // 1. WinAnsi-only inputs must not bloat the document with Type0/CIDFontType2 objects.
        let mut ascii_vals = BTreeMap::new();
        ascii_vals.insert(
            "id.taxpayer.name.full".into(),
            Value::Text("José García".into()),
        );
        let winansi_filled = fill_with_options(
            blank.clone(),
            &map,
            &ascii_vals,
            &FillOptions {
                unicode_font: Some(&font),
            },
        )
        .unwrap()
        .flatten()
        .unwrap();
        let has_cid = winansi_filled.document().objects.values().any(|obj| {
            obj.as_dict()
                .ok()
                .and_then(|d| d.get(b"Subtype").ok())
                .and_then(|s| s.as_name().ok())
                == Some(b"CIDFontType2")
        });
        assert!(!has_cid, "WinAnsi-only fill should not embed CIDFontType2");

        // 2. Non-WinAnsi CJK + Cyrillic values embed CIDFontType2 + Identity-H + ToUnicode cleanly.
        let mut uni_vals = BTreeMap::new();
        uni_vals.insert(
            "id.taxpayer.name.full".into(),
            Value::Text("김철수 / José".into()),
        );
        uni_vals.insert(
            "id.spouse.name.full".into(),
            Value::Text("田中 / Иван".into()),
        );
        let filled = fill_with_options(
            blank,
            &map,
            &uni_vals,
            &FillOptions {
                unicode_font: Some(&font),
            },
        )
        .unwrap();
        let printed = filled.flatten().unwrap();
        let doc = printed.document();

        let has_type0 = doc.objects.values().any(|obj| {
            obj.as_dict().ok().is_some_and(|d| {
                d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Type0")
                    && d.get(b"Encoding").and_then(Object::as_name).ok() == Some(b"Identity-H")
            })
        });
        let has_cid2 = doc.objects.values().any(|obj| {
            obj.as_dict().ok().is_some_and(|d| {
                d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"CIDFontType2")
                    && d.get(b"W").is_ok()
            })
        });
        assert!(has_type0 && has_cid2);

        // Verify emitted GID hex strings + ToUnicode CMap round-trip back to original strings.
        let page_id = doc.get_pages()[&1];
        let res_fonts = doc
            .get_dictionary(page_id)
            .unwrap()
            .get(b"Resources")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Font")
            .unwrap()
            .as_dict()
            .unwrap();
        let type0_id = res_fonts
            .get(UNICODE_FONT_RESOURCE.as_bytes())
            .unwrap()
            .as_reference()
            .unwrap();
        let cmap_id = doc
            .get_dictionary(type0_id)
            .unwrap()
            .get(b"ToUnicode")
            .unwrap()
            .as_reference()
            .unwrap();
        let cmap_stream = doc.get_object(cmap_id).unwrap().as_stream().unwrap();
        let cmap_str = String::from_utf8(
            cmap_stream
                .decompressed_content()
                .unwrap_or_else(|_| cmap_stream.content.clone()),
        )
        .unwrap();
        let mut gid_to_char = BTreeMap::<u16, char>::new();
        for line in cmap_str.lines() {
            if let Some(rest) = line.strip_prefix('<')
                && let Some((gid_hex, rhs)) = rest.split_once("> <")
                && let Some(uni_hex) = rhs.strip_suffix('>')
            {
                let gid = u16::from_str_radix(gid_hex, 16).unwrap();
                let u = u16::from_str_radix(uni_hex, 16).unwrap();
                gid_to_char.insert(gid, char::from_u32(u32::from(u)).unwrap());
            }
        }
        let decoded = doc.extract_text(&[1]).unwrap_or_default();
        let _ = decoded;
        for expected in ["김철수 / José", "田中 / Иван"] {
            let enc = font.measure_and_encode(expected).unwrap();
            let roundtrip: String = enc
                .glyphs
                .iter()
                .map(|&(gid, _, _)| gid_to_char[&gid])
                .collect();
            assert_eq!(roundtrip, expected);
        }
    }

    #[test]
    fn append_page_contents_preserves_indirect_contents_array() {
        let mut doc = Document::with_version("1.7");
        let s1 = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 10 Tf (ORIG) Tj ET\n".to_vec(),
        ));
        let indirect_arr = doc.add_object(Object::Array(vec![s1.into()]));
        let pages = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "Contents" => indirect_arr,
        });
        doc.objects.insert(
            pages,
            dictionary! {"Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1}.into(),
        );
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages});
        doc.trailer.set("Root", catalog);

        append_page_contents(&mut doc, page_id, b"q BT (ADDED) Tj ET Q".to_vec()).unwrap();
        doc.prune_objects();

        let bytes = doc.get_page_content(page_id).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("(ORIG)"), "missing original stream: {text}");
        assert!(text.contains("(ADDED)"), "missing appended stream: {text}");
    }

    #[test]
    fn overlay_fill_renders_text_and_rejects_refill() {
        use crate::fields::FieldMap;

        let mut blank = Document::with_version("1.7");
        let pages_id = blank.new_object_id();
        let s1 = blank.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 10 Tf (1. Federal AGI) Tj ET\n".to_vec(),
        ));
        let page_id = blank.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => s1,
        });
        blank.objects.insert(
            pages_id,
            dictionary! {"Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1}.into(),
        );
        let catalog = blank.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        blank.trailer.set("Root", catalog);

        let map = FieldMap::parse(
            r#"
form = "f1040"
jurisdiction = "ct"
year = 2025
source = "synthetic"
pdf = "unused.pdf"
sequence = "0"
complete = false
overlay = true

[[fields]]
id = "ct.f1040.l1"
field = "Line 1"
kind = "money-dollars"
page = 1
rect = [460.0, 620.0, 540.0, 634.0]
pii = false

[[fields]]
id = "ct.f1040.l0.filing.single"
field = "Single"
kind = "checkbox"
page = 1
rect = [100.0, 680.0, 112.0, 692.0]
pii = false
on_value = "X"
"#,
        )
        .unwrap();

        let values = BTreeMap::from([
            (
                "ct.f1040.l1".into(),
                Value::Money(Money::from_dollars(12345)),
            ),
            ("ct.f1040.l0.filing.single".into(), Value::Checkbox(true)),
        ]);
        let filled = fill(blank, &map, &values).unwrap();
        let printed = filled.flatten().unwrap();
        let extracted = printed.document().extract_text(&[1]).unwrap();
        assert!(extracted.contains("12345"));
        assert!(extracted.contains('X'));
        assert!(
            fill(printed.document().clone(), &map, &values).is_err(),
            "flattened overlay PDF must reject refill"
        );
    }
}
