//! AcroForm and overlay field-map migration across tax years.
#![allow(clippy::float_arithmetic)] // PDF geometry only; money is integer cents.

use std::fmt::Write as _;

use lopdf::Document;
use serde::Serialize;

use crate::fields::page_media_box;
use crate::{Error, FieldInfo, FieldKind, FieldMap, Mapping, NegativeStyle, Result, inspect};

const EXACT_RECT_TOLERANCE_PT: f32 = 0.5;
const RENAMED_MAX_CENTER_DISTANCE_PT: f32 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationStatus {
    Exact,
    Shifted,
    RenamedCandidate,
    Missing,
    OverlayPreserved,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigrationEntry {
    pub id: String,
    pub status: MigrationStatus,
    pub old_field: String,
    pub old_page: u32,
    pub old_rect: [f32; 4],
    pub new_field: Option<String>,
    pub new_page: Option<u32>,
    pub new_rect: Option<[f32; 4]>,
    pub new_on_value: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MigrationSummary {
    pub exact: usize,
    pub shifted: usize,
    pub renamed_candidate: usize,
    pub missing: usize,
    pub overlay_preserved: usize,
    pub new_unmapped: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigrationReport {
    pub form: String,
    pub jurisdiction: String,
    pub from_year: u16,
    pub to_year: u16,
    pub overlay: bool,
    pub target_has_acroform: bool,
    pub summary: MigrationSummary,
    pub entries: Vec<MigrationEntry>,
    pub new_unmapped_fields: Vec<FieldInfo>,
}

fn rect_close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| (x - y).abs() <= EXACT_RECT_TOLERANCE_PT)
}

fn rect_center(r: [f32; 4]) -> (f32, f32) {
    ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5)
}

fn center_distance(a: [f32; 4], b: [f32; 4]) -> f32 {
    let (ax, ay) = rect_center(a);
    let (bx, by) = rect_center(b);
    ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt()
}

fn compatible_type(mapping: &Mapping, widget: &FieldInfo) -> bool {
    let expected_type = if mapping.kind == FieldKind::Checkbox {
        "Btn"
    } else {
        "Tx"
    };
    if widget.field_type != expected_type {
        return false;
    }
    if mapping.kind == FieldKind::Checkbox {
        mapping
            .on_value
            .as_ref()
            .is_some_and(|v| widget.on_values.contains(v))
    } else {
        true
    }
}

fn rect_fits_page(doc: &Document, page: u32, rect: [f32; 4]) -> Option<String> {
    let pages = doc.get_pages();
    let Some(&page_id) = pages.get(&page) else {
        return Some(format!("page {page} not present in target PDF"));
    };
    if !rect.iter().all(|v| v.is_finite()) || rect[2] - rect[0] < 4.0 || rect[3] - rect[1] < 7.0 {
        return Some("invalid overlay rectangle geometry".into());
    }
    if let Some([mx0, my0, mx1, my1]) = page_media_box(doc, page_id) {
        let (px0, py0, px1, py1) = (mx0.min(mx1), my0.min(my1), mx0.max(mx1), my0.max(my1));
        if rect[0] < px0 - 1.0 || rect[1] < py0 - 1.0 || rect[2] > px1 + 1.0 || rect[3] > py1 + 1.0
        {
            return Some(format!(
                "overlay rect outside page {page} MediaBox [{px0}, {py0}, {px1}, {py1}]"
            ));
        }
    }
    None
}

/// Diffs a prior-year `FieldMap` against a newly published blank PDF for `to_year`.
pub fn diff_field_map(
    old_map: &FieldMap,
    new_doc: &Document,
    to_year: u16,
) -> Result<MigrationReport> {
    if !matches!(to_year, 2025 | 2026) {
        return Err(Error::Invalid(format!(
            "unsupported migration target year: {to_year}"
        )));
    }
    let widgets = inspect(new_doc)?;
    let target_has_acroform = !widgets.is_empty();
    let mut entries = Vec::with_capacity(old_map.fields.len());
    let mut summary = MigrationSummary::default();

    if old_map.overlay {
        for m in &old_map.fields {
            if let Some(reason) = rect_fits_page(new_doc, m.page, m.rect) {
                summary.missing += 1;
                entries.push(MigrationEntry {
                    id: m.id.clone(),
                    status: MigrationStatus::Missing,
                    old_field: m.field.clone(),
                    old_page: m.page,
                    old_rect: m.rect,
                    new_field: None,
                    new_page: None,
                    new_rect: None,
                    new_on_value: m.on_value.clone(),
                    reason,
                });
            } else {
                summary.overlay_preserved += 1;
                let reason = if target_has_acroform {
                    format!(
                        "overlay rect fits target page MediaBox; note target PDF exposes {} AcroForm widget(s)",
                        widgets.len()
                    )
                } else {
                    "overlay rect fits target page MediaBox".into()
                };
                entries.push(MigrationEntry {
                    id: m.id.clone(),
                    status: MigrationStatus::OverlayPreserved,
                    old_field: m.field.clone(),
                    old_page: m.page,
                    old_rect: m.rect,
                    new_field: Some(m.field.clone()),
                    new_page: Some(m.page),
                    new_rect: Some(m.rect),
                    new_on_value: m.on_value.clone(),
                    reason,
                });
            }
        }
        let mut new_unmapped_fields = widgets;
        new_unmapped_fields.sort_by(|a, b| {
            a.page
                .cmp(&b.page)
                .then_with(|| b.rect[3].total_cmp(&a.rect[3]))
                .then_with(|| a.rect[0].total_cmp(&b.rect[0]))
        });
        summary.new_unmapped = new_unmapped_fields.len();
        return Ok(MigrationReport {
            form: old_map.form.clone(),
            jurisdiction: old_map.jurisdiction.clone(),
            from_year: old_map.year,
            to_year,
            overlay: true,
            target_has_acroform,
            summary,
            entries,
            new_unmapped_fields,
        });
    }

    let mut claimed = vec![false; widgets.len()];
    let mut matched: Vec<Option<(MigrationStatus, usize, String)>> =
        vec![None; old_map.fields.len()];

    // Pass 1: Exact name + same page + rect within 0.5pt + compatible type/on_value.
    for (mi, m) in old_map.fields.iter().enumerate() {
        if let Some((wi, _)) = widgets.iter().enumerate().find(|(wi, w)| {
            !claimed[*wi]
                && w.name == m.field
                && w.page == m.page
                && rect_close(w.rect, m.rect)
                && compatible_type(m, w)
        }) {
            claimed[wi] = true;
            matched[mi] = Some((
                MigrationStatus::Exact,
                wi,
                "same field name, page, and rect".into(),
            ));
        }
    }

    // Pass 2: Shifted — same field name + compatible type/on_value, moved page or rect.
    for (mi, m) in old_map.fields.iter().enumerate() {
        if matched[mi].is_some() {
            continue;
        }
        if let Some((wi, w)) = widgets
            .iter()
            .enumerate()
            .find(|(wi, w)| !claimed[*wi] && w.name == m.field && compatible_type(m, w))
        {
            claimed[wi] = true;
            let dist = center_distance(w.rect, m.rect);
            matched[mi] = Some((
                MigrationStatus::Shifted,
                wi,
                format!(
                    "same field name shifted from p.{} {:?} to p.{} {:?} (center delta {dist:.1}pt)",
                    m.page, m.rect, w.page, w.rect
                ),
            ));
        }
    }

    // Pass 3: RenamedCandidate — same page + compatible type/on_value, matched by exact non-empty
    // tooltip or nearest geometry within 36pt.
    for (mi, m) in old_map.fields.iter().enumerate() {
        if matched[mi].is_some() {
            continue;
        }
        let mut best: Option<(usize, f32, bool)> = None;
        for (wi, w) in widgets.iter().enumerate() {
            if claimed[wi] || w.page != m.page || !compatible_type(m, w) {
                continue;
            }
            let dist = center_distance(w.rect, m.rect);
            let tooltip_match = w
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_some_and(|lbl| m.field.contains(lbl) || lbl == m.id);
            if dist <= RENAMED_MAX_CENTER_DISTANCE_PT || tooltip_match {
                let better = match best {
                    None => true,
                    Some((_, best_dist, best_tip)) => {
                        (tooltip_match && !best_tip)
                            || (tooltip_match == best_tip && dist < best_dist)
                    }
                };
                if better {
                    best = Some((wi, dist, tooltip_match));
                }
            }
        }
        if let Some((wi, dist, tooltip_match)) = best {
            let w = &widgets[wi];
            claimed[wi] = true;
            let via = if tooltip_match {
                "tooltip + same page"
            } else {
                "nearest geometry on same page"
            };
            matched[mi] = Some((
                MigrationStatus::RenamedCandidate,
                wi,
                format!(
                    "renamed candidate via {via} ({} -> {}, center delta {dist:.1}pt)",
                    m.field, w.name
                ),
            ));
        }
    }

    for (mi, m) in old_map.fields.iter().enumerate() {
        match &matched[mi] {
            Some((status, wi, reason)) => {
                let w = &widgets[*wi];
                match status {
                    MigrationStatus::Exact => summary.exact += 1,
                    MigrationStatus::Shifted => summary.shifted += 1,
                    MigrationStatus::RenamedCandidate => summary.renamed_candidate += 1,
                    MigrationStatus::Missing | MigrationStatus::OverlayPreserved => {}
                }
                entries.push(MigrationEntry {
                    id: m.id.clone(),
                    status: *status,
                    old_field: m.field.clone(),
                    old_page: m.page,
                    old_rect: m.rect,
                    new_field: Some(w.name.clone()),
                    new_page: Some(w.page),
                    new_rect: Some(w.rect),
                    new_on_value: if m.kind == FieldKind::Checkbox {
                        m.on_value.clone()
                    } else {
                        None
                    },
                    reason: reason.clone(),
                });
            }
            None => {
                summary.missing += 1;
                entries.push(MigrationEntry {
                    id: m.id.clone(),
                    status: MigrationStatus::Missing,
                    old_field: m.field.clone(),
                    old_page: m.page,
                    old_rect: m.rect,
                    new_field: None,
                    new_page: None,
                    new_rect: None,
                    new_on_value: m.on_value.clone(),
                    reason: "no matching AcroForm widget found in target PDF".into(),
                });
            }
        }
    }

    let mut new_unmapped_fields: Vec<FieldInfo> = widgets
        .into_iter()
        .enumerate()
        .filter_map(|(wi, w)| (!claimed[wi]).then_some(w))
        .collect();
    new_unmapped_fields.sort_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then_with(|| b.rect[3].total_cmp(&a.rect[3]))
            .then_with(|| a.rect[0].total_cmp(&b.rect[0]))
    });
    summary.new_unmapped = new_unmapped_fields.len();

    Ok(MigrationReport {
        form: old_map.form.clone(),
        jurisdiction: old_map.jurisdiction.clone(),
        from_year: old_map.year,
        to_year,
        overlay: false,
        target_has_acroform,
        summary,
        entries,
        new_unmapped_fields,
    })
}

fn kind_str(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::MoneyDollars => "money-dollars",
        FieldKind::MoneyCents => "money-cents",
        FieldKind::Text => "text",
        FieldKind::Checkbox => "checkbox",
        FieldKind::Ssn => "ssn",
        FieldKind::Date => "date",
    }
}

fn negative_str(neg: NegativeStyle) -> &'static str {
    match neg {
        NegativeStyle::Minus => "minus",
        NegativeStyle::Parentheses => "parentheses",
        NegativeStyle::PreprintedParentheses => "preprinted-parentheses",
    }
}

/// Renders a review-ready `year = to_year`, `complete = false` TOML draft preserving IDs and types.
pub fn render_migrated_toml(
    old_map: &FieldMap,
    report: &MigrationReport,
    new_source: &str,
    new_pdf: &str,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "form = {:?}", old_map.form);
    let _ = writeln!(out, "jurisdiction = {:?}", old_map.jurisdiction);
    let _ = writeln!(out, "year = {}", report.to_year);
    let _ = writeln!(out, "source = {new_source:?}");
    let _ = writeln!(out, "pdf = {new_pdf:?}");
    let _ = writeln!(out, "sequence = {:?}", old_map.sequence);
    let _ = writeln!(out, "complete = false");
    if old_map.overlay {
        let _ = writeln!(out, "overlay = true");
    }
    let _ = writeln!(
        out,
        "# MIGRATION SUMMARY ({}->{}): exact={}, shifted={}, renamed_candidate={}, missing={}, overlay_preserved={}, new_unmapped={}",
        report.from_year,
        report.to_year,
        report.summary.exact,
        report.summary.shifted,
        report.summary.renamed_candidate,
        report.summary.missing,
        report.summary.overlay_preserved,
        report.summary.new_unmapped
    );

    for (m, entry) in old_map.fields.iter().zip(report.entries.iter()) {
        out.push('\n');
        let prefix = if entry.status == MigrationStatus::Missing {
            "# "
        } else {
            ""
        };
        if entry.status != MigrationStatus::Exact
            && entry.status != MigrationStatus::OverlayPreserved
        {
            let _ = writeln!(out, "# MIGRATION [{:?}]: {}", entry.status, entry.reason);
        }
        let field_name = entry.new_field.as_deref().unwrap_or(&m.field);
        let page = entry.new_page.unwrap_or(m.page);
        let rect = entry.new_rect.unwrap_or(m.rect);
        let _ = writeln!(out, "{prefix}[[fields]]");
        let _ = writeln!(out, "{prefix}id = {:?}", m.id);
        let _ = writeln!(out, "{prefix}field = {:?}", field_name);
        let _ = writeln!(out, "{prefix}kind = {:?}", kind_str(m.kind));
        let _ = writeln!(out, "{prefix}page = {page}");
        let _ = writeln!(
            out,
            "{prefix}rect = [{}, {}, {}, {}]",
            rect[0], rect[1], rect[2], rect[3]
        );
        let _ = writeln!(out, "{prefix}pii = {}", m.pii);
        if let Some(on_value) = &m.on_value {
            let _ = writeln!(out, "{prefix}on_value = {:?}", on_value);
        }
        if m.negative != NegativeStyle::Minus {
            let _ = writeln!(out, "{prefix}negative = {:?}", negative_str(m.negative));
        }
    }

    if !report.new_unmapped_fields.is_empty() {
        out.push('\n');
        let _ = writeln!(
            out,
            "# UNMAPPED WIDGETS IN TARGET PDF ({}):",
            report.new_unmapped_fields.len()
        );
        for w in &report.new_unmapped_fields {
            let _ = writeln!(
                out,
                "# - page={} type={} name={:?} rect={:?} on_values={:?} label={:?}",
                w.page, w.field_type, w.name, w.rect, w.on_values, w.label
            );
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Dictionary, Object, Stream, content::Content};

    type WidgetSpec<'a> = (&'a str, &'a str, [f32; 4], Option<&'a str>, Option<&'a str>);

    fn make_acroform_doc(widgets: &[WidgetSpec<'_>]) -> Document {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let mut annot_ids = Vec::new();
        let mut field_ids = Vec::new();
        for (name, ft, rect, on_val, tooltip) in widgets {
            let mut d = Dictionary::from_iter([
                ("Type", Object::Name(b"Annot".to_vec())),
                ("Subtype", Object::Name(b"Widget".to_vec())),
                ("FT", Object::Name(ft.as_bytes().to_vec())),
                ("T", Object::string_literal(*name)),
                (
                    "Rect",
                    Object::Array(rect.iter().map(|v| Object::Real(*v)).collect()),
                ),
            ]);
            if let Some(tip) = tooltip {
                d.set("TU", Object::string_literal(*tip));
            }
            if *ft == "Btn"
                && let Some(on) = on_val
            {
                let ap_n = Dictionary::from_iter([
                    (on.as_bytes(), Object::Dictionary(Dictionary::new())),
                    (b"Off".as_slice(), Object::Dictionary(Dictionary::new())),
                ]);
                d.set(
                    "AP",
                    Object::Dictionary(Dictionary::from_iter([("N", Object::Dictionary(ap_n))])),
                );
            }
            let id = doc.add_object(d);
            annot_ids.push(Object::Reference(id));
            field_ids.push(Object::Reference(id));
        }

        let content_id = doc.add_object(Stream::new(
            Dictionary::new(),
            Content { operations: vec![] }.encode().unwrap(),
        ));
        let page_id = doc.add_object(Dictionary::from_iter([
            ("Type", Object::Name(b"Page".to_vec())),
            ("Parent", Object::Reference(pages_id)),
            (
                "MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(612),
                    Object::Integer(792),
                ]),
            ),
            ("Contents", Object::Reference(content_id)),
            ("Annots", Object::Array(annot_ids)),
        ]));
        doc.objects.insert(
            pages_id,
            Object::Dictionary(Dictionary::from_iter([
                ("Type", Object::Name(b"Pages".to_vec())),
                ("Count", Object::Integer(1)),
                ("Kids", Object::Array(vec![Object::Reference(page_id)])),
            ])),
        );
        let acro_id = doc.add_object(Dictionary::from_iter([(
            "Fields",
            Object::Array(field_ids),
        )]));
        let catalog_id = doc.add_object(Dictionary::from_iter([
            ("Type", Object::Name(b"Catalog".to_vec())),
            ("Pages", Object::Reference(pages_id)),
            ("AcroForm", Object::Reference(acro_id)),
        ]));
        doc.trailer.set("Root", Object::Reference(catalog_id));
        doc
    }

    #[test]
    fn diff_and_render_handles_exact_shifted_renamed_missing_and_validates_2026() {
        let old_map = FieldMap {
            form: "f1040".into(),
            jurisdiction: "us".into(),
            year: 2025,
            source: "irs.blank.f1040.2025".into(),
            pdf: "forms/official/2025/f1040.pdf".into(),
            sequence: "0".into(),
            complete: true,
            overlay: false,
            fields: vec![
                Mapping {
                    id: "us.f1040.l1z".into(),
                    field: "f1_exact".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [100.0, 600.0, 200.0, 620.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Minus,
                },
                Mapping {
                    id: "us.f1040.l2b".into(),
                    field: "f1_shift".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [100.0, 560.0, 200.0, 580.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Minus,
                },
                Mapping {
                    id: "us.f1040.l3b".into(),
                    field: "f1_old_tip".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [100.0, 520.0, 200.0, 540.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Minus,
                },
                Mapping {
                    id: "us.f1040.l4b".into(),
                    field: "f1_old_geo".into(),
                    kind: FieldKind::Checkbox,
                    page: 1,
                    rect: [100.0, 480.0, 120.0, 500.0],
                    pii: false,
                    on_value: Some("Yes".into()),
                    negative: NegativeStyle::Minus,
                },
                Mapping {
                    id: "us.f1040.l5b".into(),
                    field: "f1_gone".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [100.0, 400.0, 200.0, 420.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Parentheses,
                },
            ],
        };

        let new_doc = make_acroform_doc(&[
            ("f1_exact", "Tx", [100.2, 600.0, 200.2, 620.0], None, None),
            ("f1_shift", "Tx", [150.0, 550.0, 250.0, 570.0], None, None),
            (
                "f1_renamed_by_tip",
                "Tx",
                [100.0, 460.0, 200.0, 480.0],
                None,
                Some("f1_old_tip"),
            ),
            (
                "c1_renamed_geo",
                "Btn",
                [105.0, 482.0, 125.0, 502.0],
                Some("Yes"),
                None,
            ),
            (
                "f1_brand_new",
                "Tx",
                [300.0, 700.0, 400.0, 720.0],
                None,
                None,
            ),
        ]);

        let report = diff_field_map(&old_map, &new_doc, 2026).unwrap();
        assert_eq!(report.summary.exact, 1);
        assert_eq!(report.summary.shifted, 1);
        assert_eq!(report.summary.renamed_candidate, 2);
        assert_eq!(report.summary.missing, 1);
        assert_eq!(report.summary.new_unmapped, 1);
        assert_eq!(report.new_unmapped_fields[0].name, "f1_brand_new");

        let rendered = render_migrated_toml(
            &old_map,
            &report,
            "irs.blank.f1040.2026",
            "forms/official/2026/f1040.pdf",
        );
        let parsed = FieldMap::parse(&rendered).unwrap();
        assert_eq!(parsed.year, 2026);
        assert!(!parsed.complete);
        assert_eq!(parsed.fields.len(), 4);
        parsed.validate(&new_doc).unwrap();
    }

    #[test]
    fn overlay_migration_checks_mediabox_bounds() {
        let overlay_map = FieldMap {
            form: "f1040".into(),
            jurisdiction: "ct".into(),
            year: 2025,
            source: "ct.src.2025".into(),
            pdf: "ct.pdf".into(),
            sequence: "00".into(),
            complete: false,
            overlay: true,
            fields: vec![
                Mapping {
                    id: "ct.f1040.l1".into(),
                    field: "ct_overlay_ok".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [400.0, 600.0, 500.0, 616.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Minus,
                },
                Mapping {
                    id: "ct.f1040.l2".into(),
                    field: "ct_overlay_oob".into(),
                    kind: FieldKind::MoneyDollars,
                    page: 1,
                    rect: [700.0, 600.0, 760.0, 616.0],
                    pii: false,
                    on_value: None,
                    negative: NegativeStyle::Minus,
                },
            ],
        };
        let doc = make_acroform_doc(&[]);
        let report = diff_field_map(&overlay_map, &doc, 2026).unwrap();
        assert!(report.overlay);
        assert_eq!(report.summary.overlay_preserved, 1);
        assert_eq!(report.summary.missing, 1);
    }
}
