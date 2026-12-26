//! Core extraction engine matching text tokens against non-PII field rectangles.
#![allow(clippy::float_arithmetic)]

use lopdf::{Document, Object};
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::LazyLock;
use t4a_pdf::{FieldKind, FieldMap, Mapping};
use thiserror::Error;

use crate::output::ExtractOutput;
use crate::page_id::classify_page;
use crate::tokens::{TextToken, extract_page_tokens};

#[derive(Debug, Error)]
pub enum ExtractError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("PDF parsing error: {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("Field map parsing error: {0}")]
    FieldMap(#[from] t4a_pdf::Error),
    #[error("Output error: {0}")]
    Output(#[from] crate::output::OutputError),
}

/// Default tolerance in points (~1.76 mm) for token coordinate matching.
pub const DEFAULT_TOLERANCE_PT: f32 = 5.0;

static RE_NINE_DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{9}").unwrap());
static RE_SSN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{3}-\d{2}-\d{4}$").unwrap());
static RE_EIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{2}-\d{7}$").unwrap());
static RE_PHONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{3}-\d{3}-\d{4}$").unwrap());
static RE_AMOUNT_COMMAS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,3}(,\d{3})*(\.\d{0,2})?$").unwrap());
static RE_AMOUNT_PLAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+(\.\d{0,2})?$").unwrap());

/// Strictly validates and normalizes an amount token.
///
/// Returns None if the token:
/// - Contains any alphabetic letters
/// - Contains 9 consecutive digits (potential SSN/routing)
/// - Matches SSN, EIN, or phone number patterns
/// - Does not strictly conform to an amount format (optional leading minus/parentheses, optional $, digits, optional cents)
pub fn validate_and_normalize_amount(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Strict rejection 1: Reject any token containing letters
    if trimmed.chars().any(|c| c.is_alphabetic()) {
        return None;
    }

    // Strict rejection 2: Reject 9-digit runs
    if RE_NINE_DIGITS.is_match(trimmed) {
        return None;
    }

    // Strict rejection 3: Reject SSN, EIN, Phone patterns
    if RE_SSN.is_match(trimmed) || RE_EIN.is_match(trimmed) || RE_PHONE.is_match(trimmed) {
        return None;
    }

    // Check negative style: parentheses (123.45)
    let is_neg_paren = trimmed.starts_with('(') && trimmed.ends_with(')');
    let inner = if is_neg_paren {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    };

    // Check leading minus (-123 or unicode minus −123)
    let is_neg_minus = inner.starts_with('-') || inner.starts_with('\u{2212}');
    let inner = if is_neg_minus {
        inner[inner.chars().next()?.len_utf8()..].trim()
    } else {
        inner
    };

    let is_negative = is_neg_paren || is_neg_minus;

    // Optional leading dollar sign
    let inner = inner.strip_prefix('$').unwrap_or(inner).trim();

    if inner.is_empty() {
        return None;
    }

    // Must match either comma-separated or plain digits
    if !RE_AMOUNT_COMMAS.is_match(inner) && !RE_AMOUNT_PLAIN.is_match(inner) {
        return None;
    }

    // Some flattened form printouts use a terminal decimal point for whole dollars.
    let no_commas = inner.trim_end_matches('.').replace(',', "");

    // Handle zero
    if no_commas == "0" || no_commas == "0.00" || no_commas == "0.0" {
        return Some("0".to_string());
    }

    if is_negative {
        Some(format!("-{no_commas}"))
    } else {
        Some(no_commas)
    }
}

/// Checks if a token represents a checkbox mark.
pub fn is_checkbox_token(raw: &str) -> bool {
    let t = raw.trim();
    t.eq_ignore_ascii_case("x")
        || t == "1"
        || t == "✓"
        || t.eq_ignore_ascii_case("[x]")
        || t.eq_ignore_ascii_case("true")
}

/// Formats a line ID with an instance index according to CONVENTIONS.md:
/// `us.schc.0.l31`, `us.f8949.1.short.l1.0.d`.
pub fn format_line_id(base_id: &str, instance: u32) -> String {
    let parts: Vec<&str> = base_id.split('.').collect();
    if parts.len() < 3 {
        return base_id.to_string();
    }

    // If already contains an instance number or person segment after form, keep as is
    if parts[2].parse::<u32>().is_ok() || parts[2] == "taxpayer" || parts[2] == "spouse" {
        return base_id.to_string();
    }

    // Format: <jur>.<form>.<instance>.<rest...>
    let jur = parts[0];
    let form = parts[1];
    let rest = parts[2..].join(".");
    format!("{jur}.{form}.{instance}.{rest}")
}

/// Forms the engine models as several numbered instances (`us.schc.<n>.l31`). Their values are
/// always written with the instance index; every other form writes its first page under the plain
/// field-map id so the output compares directly with engine line ids.
const MULTI_INSTANCE_FORMS: &[&str] = &["schc", "f8949"];

/// The output line id for a value read from `instance` of a form page.
pub fn output_line_id(form: &str, base_id: &str, instance: u32) -> String {
    if form == "f8863" {
        if let Some(rest) = base_id.strip_prefix("us.f8863.student.") {
            return format!("us.f8863.{instance}.{rest}");
        }
        return base_id.to_string();
    }
    if instance == 0 && !MULTI_INSTANCE_FORMS.contains(&form) {
        base_id.to_string()
    } else {
        format_line_id(base_id, instance)
    }
}

fn contains(rect: [f32; 4], x: f32, y: f32, tolerance: f32) -> bool {
    let [rx0, ry0, rx1, ry1] = rect;
    let (x0, y0, x1, y1) = (rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
    x >= x0 - tolerance && x <= x1 + tolerance && y >= y0 - tolerance && y <= y1 + tolerance
}

/// Chooses the field a token centred at (`cx`, `cy`) belongs to, or `None`.
///
/// Allowlist by construction: only non-PII money and checkbox fields can receive a value, and a
/// token lying inside any other field's rectangle (identity, bank, date or free-text boxes) is
/// discarded before the matching tolerance can carry it into a neighbouring money box.
pub fn select_field<'a>(
    page_fields: &[&'a Mapping],
    cx: f32,
    cy: f32,
    is_amount: bool,
    is_checkbox: bool,
    tolerance: f32,
) -> Option<&'a Mapping> {
    let allowed = |f: &Mapping| {
        !f.pii
            && matches!(
                f.kind,
                FieldKind::MoneyDollars | FieldKind::MoneyCents | FieldKind::Checkbox
            )
    };
    if page_fields
        .iter()
        .any(|f| !allowed(f) && contains(f.rect, cx, cy, 0.0))
    {
        return None;
    }
    let mut best: Option<(&'a Mapping, f32)> = None;
    for &field in page_fields {
        if !allowed(field) || !contains(field.rect, cx, cy, tolerance) {
            continue;
        }
        let kind_matches = if field.kind == FieldKind::Checkbox {
            is_checkbox
        } else {
            is_amount
        };
        let [rx0, ry0, rx1, ry1] = field.rect;
        let (x0, y0, x1, y1) = (rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
        // Money belongs to the field's row. Expanding vertically can admit the printed
        // line number from the following row (e.g. Schedule D 2025 line 4 into line 3(g)).
        // Keep horizontal tolerance for differences in number alignment across printouts.
        if field.kind != FieldKind::Checkbox && (cy < y0 || cy > y1) {
            continue;
        }
        let dist_sq = (cx - (x0 + x1) / 2.0).powi(2) + (cy - (y0 + y1) / 2.0).powi(2);
        if kind_matches && best.is_none_or(|(_, d)| dist_sq < d) {
            best = Some((field, dist_sq));
        }
    }
    best.map(|(field, _)| field)
}

/// Embedded official 2025 form field maps.
fn load_all_field_maps() -> Result<HashMap<String, FieldMap>, t4a_pdf::Error> {
    const EMBEDDED_MAPS: &[(&str, &str)] = &[
        (
            "f1040",
            include_str!("../../../forms/2025/f1040.fields.toml"),
        ),
        (
            "f1040sr",
            include_str!("../../../forms/2025/f1040sr.fields.toml"),
        ),
        (
            "f1040v",
            include_str!("../../../forms/2025/f1040v.fields.toml"),
        ),
        (
            "f1040x",
            include_str!("../../../forms/2025/f1040x.fields.toml"),
        ),
        (
            "f2210",
            include_str!("../../../forms/2025/f2210.fields.toml"),
        ),
        (
            "f2441",
            include_str!("../../../forms/2025/f2441.fields.toml"),
        ),
        (
            "f3506",
            include_str!("../../../forms/2025/f3506.fields.toml"),
        ),
        (
            "f3514",
            include_str!("../../../forms/2025/f3514.fields.toml"),
        ),
        (
            "f3532",
            include_str!("../../../forms/2025/f3532.fields.toml"),
        ),
        (
            "f5329",
            include_str!("../../../forms/2025/f5329.fields.toml"),
        ),
        ("f540", include_str!("../../../forms/2025/f540.fields.toml")),
        (
            "f5805",
            include_str!("../../../forms/2025/f5805.fields.toml"),
        ),
        (
            "f6251",
            include_str!("../../../forms/2025/f6251.fields.toml"),
        ),
        (
            "f7206",
            include_str!("../../../forms/2025/f7206.fields.toml"),
        ),
        (
            "f8880",
            include_str!("../../../forms/2025/f8880.fields.toml"),
        ),
        (
            "scheic",
            include_str!("../../../forms/2025/scheic.fields.toml"),
        ),
        (
            "it201",
            include_str!("../../../forms/2025/it201.fields.toml"),
        ),
        ("it2", include_str!("../../../forms/2025/it2.fields.toml")),
        (
            "it1099r",
            include_str!("../../../forms/2025/it1099r.fields.toml"),
        ),
        (
            "it201v",
            include_str!("../../../forms/2025/it201v.fields.toml"),
        ),
        (
            "f8606",
            include_str!("../../../forms/2025/f8606.fields.toml"),
        ),
        (
            "f8863",
            include_str!("../../../forms/2025/f8863.fields.toml"),
        ),
        (
            "f8889",
            include_str!("../../../forms/2025/f8889.fields.toml"),
        ),
        (
            "f8949",
            include_str!("../../../forms/2025/f8949.fields.toml"),
        ),
        (
            "f8959",
            include_str!("../../../forms/2025/f8959.fields.toml"),
        ),
        (
            "f8960",
            include_str!("../../../forms/2025/f8960.fields.toml"),
        ),
        (
            "f8995",
            include_str!("../../../forms/2025/f8995.fields.toml"),
        ),
        (
            "f8995a",
            include_str!("../../../forms/2025/f8995a.fields.toml"),
        ),
        (
            "f1116",
            include_str!("../../../forms/2025/f1116.fields.toml"),
        ),
        ("sch1", include_str!("../../../forms/2025/sch1.fields.toml")),
        (
            "sch1a",
            include_str!("../../../forms/2025/sch1a.fields.toml"),
        ),
        ("sch2", include_str!("../../../forms/2025/sch2.fields.toml")),
        ("sch3", include_str!("../../../forms/2025/sch3.fields.toml")),
        (
            "sch8812",
            include_str!("../../../forms/2025/sch8812.fields.toml"),
        ),
        ("scha", include_str!("../../../forms/2025/scha.fields.toml")),
        ("schb", include_str!("../../../forms/2025/schb.fields.toml")),
        ("schc", include_str!("../../../forms/2025/schc.fields.toml")),
        (
            "schca",
            include_str!("../../../forms/2025/schca.fields.toml"),
        ),
        (
            "caschd",
            include_str!("../../../forms/2025/caschd.fields.toml"),
        ),
        ("schd", include_str!("../../../forms/2025/schd.fields.toml")),
        (
            "schse",
            include_str!("../../../forms/2025/schse.fields.toml"),
        ),
        ("sche", include_str!("../../../forms/2025/sche.fields.toml")),
        (
            "f8582",
            include_str!("../../../forms/2025/f8582.fields.toml"),
        ),
        (
            "f3801",
            include_str!("../../../forms/2025/f3801.fields.toml"),
        ),
        (
            "f3885a",
            include_str!("../../../forms/2025/f3885a.fields.toml"),
        ),
        (
            "it196",
            include_str!("../../../forms/2025/it196.fields.toml"),
        ),
        (
            "it213",
            include_str!("../../../forms/2025/it213.fields.toml"),
        ),
        (
            "it214",
            include_str!("../../../forms/2025/it214.fields.toml"),
        ),
        (
            "it215",
            include_str!("../../../forms/2025/it215.fields.toml"),
        ),
        (
            "it216",
            include_str!("../../../forms/2025/it216.fields.toml"),
        ),
        (
            "it225",
            include_str!("../../../forms/2025/it225.fields.toml"),
        ),
        (
            "it272",
            include_str!("../../../forms/2025/it272.fields.toml"),
        ),
        ("y203", include_str!("../../../forms/2025/y203.fields.toml")),
        (
            "it112r",
            include_str!("../../../forms/2025/it112r.fields.toml"),
        ),
        (
            "it201att",
            include_str!("../../../forms/2025/it201att.fields.toml"),
        ),
        (
            "it203",
            include_str!("../../../forms/2025/it203.fields.toml"),
        ),
        (
            "it203b",
            include_str!("../../../forms/2025/it203b.fields.toml"),
        ),
        (
            "it203att",
            include_str!("../../../forms/2025/it203att.fields.toml"),
        ),
        (
            "it360_1",
            include_str!("../../../forms/2025/it360_1.fields.toml"),
        ),
        (
            "f540nr",
            include_str!("../../../forms/2025/f540nr.fields.toml"),
        ),
        (
            "schcanr",
            include_str!("../../../forms/2025/schcanr.fields.toml"),
        ),
        (
            "f4562",
            include_str!("../../../forms/2025/f4562.fields.toml"),
        ),
        (
            "f8283",
            include_str!("../../../forms/2025/f8283.fields.toml"),
        ),
        (
            "it2105_9",
            include_str!("../../../forms/2025/it2105_9.fields.toml"),
        ),
        (
            "it209",
            include_str!("../../../forms/2025/it209.fields.toml"),
        ),
        (
            "it227",
            include_str!("../../../forms/2025/it227.fields.toml"),
        ),
        (
            "co_dr0104",
            include_str!("../../../forms/2025/co_dr0104.fields.toml"),
        ),
        (
            "il1040",
            include_str!("../../../forms/2025/il1040.fields.toml"),
        ),
        (
            "in_it40",
            include_str!("../../../forms/2025/in_it40.fields.toml"),
        ),
        (
            "ma_form1",
            include_str!("../../../forms/2025/ma_form1.fields.toml"),
        ),
        (
            "md502",
            include_str!("../../../forms/2025/md502.fields.toml"),
        ),
        (
            "mn_m1",
            include_str!("../../../forms/2025/mn_m1.fields.toml"),
        ),
        ("or40", include_str!("../../../forms/2025/or40.fields.toml")),
        ("pa40", include_str!("../../../forms/2025/pa40.fields.toml")),
        (
            "ut_tc40",
            include_str!("../../../forms/2025/ut_tc40.fields.toml"),
        ),
        (
            "va760",
            include_str!("../../../forms/2025/va760.fields.toml"),
        ),
        (
            "ar1000f",
            include_str!("../../../forms/2025/ar1000f.fields.toml"),
        ),
        (
            "az140",
            include_str!("../../../forms/2025/az140.fields.toml"),
        ),
        ("id40", include_str!("../../../forms/2025/id40.fields.toml")),
        (
            "ks_k40",
            include_str!("../../../forms/2025/ks_k40.fields.toml"),
        ),
        (
            "ky740",
            include_str!("../../../forms/2025/ky740.fields.toml"),
        ),
        (
            "la_it540",
            include_str!("../../../forms/2025/la_it540.fields.toml"),
        ),
        (
            "mo1040",
            include_str!("../../../forms/2025/mo1040.fields.toml"),
        ),
        (
            "ms_80_105",
            include_str!("../../../forms/2025/ms_80_105.fields.toml"),
        ),
        (
            "ne_1040n",
            include_str!("../../../forms/2025/ne_1040n.fields.toml"),
        ),
        (
            "oh_it1040",
            include_str!("../../../forms/2025/oh_it1040.fields.toml"),
        ),
        (
            "hi_n11",
            include_str!("../../../forms/2025/hi_n11.fields.toml"),
        ),
        (
            "nj_1040",
            include_str!("../../../forms/2025/nj_1040.fields.toml"),
        ),
        (
            "ok_511",
            include_str!("../../../forms/2025/ok_511.fields.toml"),
        ),
        (
            "ri_1040",
            include_str!("../../../forms/2025/ri_1040.fields.toml"),
        ),
        (
            "ri_sch_m",
            include_str!("../../../forms/2025/ri_sch_m.fields.toml"),
        ),
        (
            "vt_in111",
            include_str!("../../../forms/2025/vt_in111.fields.toml"),
        ),
        (
            "wi_form1",
            include_str!("../../../forms/2025/wi_form1.fields.toml"),
        ),
        (
            "dc_d40",
            include_str!("../../../forms/2025/dc_d40.fields.toml"),
        ),
        (
            "dc_schi",
            include_str!("../../../forms/2025/dc_schi.fields.toml"),
        ),
        (
            "dc_schs",
            include_str!("../../../forms/2025/dc_schs.fields.toml"),
        ),
        (
            "de_pitres",
            include_str!("../../../forms/2025/de_pitres.fields.toml"),
        ),
        (
            "de_pitrss",
            include_str!("../../../forms/2025/de_pitrss.fields.toml"),
        ),
        (
            "ga_f500",
            include_str!("../../../forms/2025/ga_f500.fields.toml"),
        ),
        (
            "ia_1040",
            include_str!("../../../forms/2025/ia_1040.fields.toml"),
        ),
        (
            "nd_nd1",
            include_str!("../../../forms/2025/nd_nd1.fields.toml"),
        ),
        (
            "al_f40",
            include_str!("../../../forms/2025/al_f40.fields.toml"),
        ),
        (
            "mi_mi1040",
            include_str!("../../../forms/2025/mi_mi1040.fields.toml"),
        ),
        (
            "mi_sch1",
            include_str!("../../../forms/2025/mi_sch1.fields.toml"),
        ),
        (
            "mi_schedulew",
            include_str!("../../../forms/2025/mi_schedulew.fields.toml"),
        ),
        (
            "mi_f4884",
            include_str!("../../../forms/2025/mi_f4884.fields.toml"),
        ),
        (
            "mt_f2",
            include_str!("../../../forms/2025/mt_f2.fields.toml"),
        ),
        (
            "mt_sch1",
            include_str!("../../../forms/2025/mt_sch1.fields.toml"),
        ),
        (
            "nc_d400",
            include_str!("../../../forms/2025/nc_d400.fields.toml"),
        ),
        (
            "nc_schs",
            include_str!("../../../forms/2025/nc_schs.fields.toml"),
        ),
        (
            "nc_scha",
            include_str!("../../../forms/2025/nc_scha.fields.toml"),
        ),
        (
            "ct_f1040",
            include_str!("../../../forms/2025/ct_f1040.fields.toml"),
        ),
        (
            "me_f1040me",
            include_str!("../../../forms/2025/me_f1040me.fields.toml"),
        ),
        (
            "nm_pit1",
            include_str!("../../../forms/2025/nm_pit1.fields.toml"),
        ),
        (
            "pr_f482",
            include_str!("../../../forms/2025/pr_f482.fields.toml"),
        ),
        (
            "sc_sc1040",
            include_str!("../../../forms/2025/sc_sc1040.fields.toml"),
        ),
        (
            "wv_f_it140",
            include_str!("../../../forms/2025/wv_f_it140.fields.toml"),
        ),
    ];

    let mut maps = HashMap::new();
    for (name, content) in EMBEDDED_MAPS {
        let map = FieldMap::parse(content)?;
        maps.insert((*name).to_string(), map);
    }
    Ok(maps)
}

fn to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(f) => Some(*f),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

fn page_dimensions(doc: &Document, page_id: lopdf::ObjectId) -> (f32, f32) {
    if let Ok(dict) = doc.get_dictionary(page_id) {
        if let Ok(Object::Array(arr)) = dict.get(b"MediaBox").or_else(|_| dict.get(b"CropBox")) {
            if arr.len() >= 4 {
                let x0 = to_f32(&arr[0]).unwrap_or(0.0);
                let y0 = to_f32(&arr[1]).unwrap_or(0.0);
                let x1 = to_f32(&arr[2]).unwrap_or(612.0);
                let y1 = to_f32(&arr[3]).unwrap_or(792.0);
                return (x1 - x0, y1 - y0);
            }
        }
    }
    (612.0, 792.0)
}

/// Every line id the extractor can emit for the first `instances` copies of each form page,
/// mapped to its form. A line outside this set is never read from a printout, so its absence
/// from an extraction says nothing about the printed value.
pub fn readable_line_ids(instances: u32) -> Result<BTreeMap<String, String>, ExtractError> {
    let mut ids = BTreeMap::new();
    for (form, map) in load_all_field_maps()? {
        for field in &map.fields {
            let readable = !field.pii
                && matches!(
                    field.kind,
                    FieldKind::MoneyDollars | FieldKind::MoneyCents | FieldKind::Checkbox
                );
            if readable {
                let canonical_form = if form == "f1040sr" {
                    "f1040".to_string()
                } else {
                    form.clone()
                };
                for instance in 0..instances {
                    ids.insert(
                        output_line_id(&form, &field.id, instance),
                        canonical_form.clone(),
                    );
                }
            }
        }
    }
    Ok(ids)
}

fn find_standalone_edition_year(text: &str) -> Option<u32> {
    for (needle, year) in [("2026", 2026), ("2025", 2025), ("2024", 2024)] {
        let mut start = 0;
        while let Some(idx) = text[start..].find(needle) {
            let abs = start + idx;
            let before_ok = abs == 0
                || !text[..abs]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_digit());
            let end = abs + needle.len();
            let after_ok = end == text.len()
                || !text[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit());
            if before_ok && after_ok {
                return Some(year);
            }
            start = abs + 1;
        }
    }
    None
}

fn detect_page_edition_year(tokens: &[TextToken], page_height: f32) -> Option<u32> {
    for token in tokens
        .iter()
        .filter(|t| t.y > page_height * 0.85 || t.y < page_height * 0.08)
    {
        if let Some(year) = find_standalone_edition_year(&token.text) {
            return Some(year);
        }
    }
    for token in tokens {
        if let Some(year) = find_standalone_edition_year(&token.text) {
            return Some(year);
        }
    }
    None
}

fn map_2024_f1040_p1_anchor(label: &str) -> Option<(&'static str, bool)> {
    match label {
        "1a" => Some(("us.f1040.l1a", false)),
        "1b" => Some(("us.f1040.l1b", false)),
        "1c" => Some(("us.f1040.l1c", false)),
        "1d" => Some(("us.f1040.l1d", false)),
        "1e" => Some(("us.f1040.l1e", false)),
        "1f" => Some(("us.f1040.l1f", false)),
        "1g" => Some(("us.f1040.l1g", false)),
        "1h" => Some(("us.f1040.l1h", false)),
        "1z" => Some(("us.f1040.l1z", false)),
        "2b" => Some(("us.f1040.l2b", false)),
        "3b" => Some(("us.f1040.l3b", false)),
        "4b" => Some(("us.f1040.l4b", false)),
        "5b" => Some(("us.f1040.l5b", false)),
        "6b" => Some(("us.f1040.l6b", false)),
        "7" | "7a" => Some(("us.f1040.l7a", false)),
        "8" => Some(("us.f1040.l8", false)),
        "9" => Some(("us.f1040.l9", false)),
        "10" => Some(("us.f1040.l10", false)),
        "11" | "11a" => Some(("us.f1040.l11a", false)),
        "12" | "12e" => Some(("us.f1040.l12e", false)),
        "13" | "13a" => Some(("us.f1040.l13a", false)),
        "13b" => Some(("us.f1040.l13b", false)),
        "14" => Some(("us.f1040.l14", false)),
        "15" => Some(("us.f1040.l15", false)),
        _ => None,
    }
}

fn map_2024_f1040_p2_anchor(label: &str) -> Option<(&'static str, bool)> {
    match label {
        "11b" => Some(("us.f1040.l11b", false)),
        "12" | "12e" => Some(("us.f1040.l12e", false)),
        "13" | "13a" => Some(("us.f1040.l13a", false)),
        "13b" => Some(("us.f1040.l13b", false)),
        "14" => Some(("us.f1040.l14", false)),
        "15" => Some(("us.f1040.l15", false)),
        "16" => Some(("us.f1040.l16", false)),
        "17" => Some(("us.f1040.l17", false)),
        "18" => Some(("us.f1040.l18", false)),
        "19" => Some(("us.f1040.l19", false)),
        "20" => Some(("us.f1040.l20", false)),
        "21" => Some(("us.f1040.l21", false)),
        "22" => Some(("us.f1040.l22", false)),
        "23" => Some(("us.f1040.l23", false)),
        "24" => Some(("us.f1040.l24", false)),
        "25d" => Some(("us.f1040.l25d", false)),
        "26" => Some(("us.f1040.l26", false)),
        "32" => Some(("us.f1040.l32", false)),
        "33" => Some(("us.f1040.l33", false)),
        "34" => Some(("us.f1040.l34", false)),
        "35a" => Some(("us.f1040.l35a", false)),
        "37" => Some(("us.f1040.l37", false)),
        _ => None,
    }
}

fn map_2024_schd_p1_anchor(label: &str) -> Option<(&'static str, bool)> {
    match label {
        "4" => Some(("us.schd.l4", false)),
        "5" => Some(("us.schd.l5", false)),
        "6" => Some(("us.schd.l6", true)),
        "7" => Some(("us.schd.l7", false)),
        "11" => Some(("us.schd.l11", false)),
        "12" => Some(("us.schd.l12", false)),
        "13" => Some(("us.schd.l13", false)),
        "14" => Some(("us.schd.l14", true)),
        "15" => Some(("us.schd.l15", false)),
        _ => None,
    }
}

fn map_2024_schd_p2_anchor(label: &str) -> Option<(&'static str, bool)> {
    match label {
        "16" => Some(("us.schd.l16", false)),
        "18" => Some(("us.schd.l18", false)),
        "19" => Some(("us.schd.l19", false)),
        "21" => Some(("us.schd.l21", true)),
        _ => None,
    }
}

fn extract_anchored_2024_page(
    form: &str,
    form_page: u32,
    tokens: &[TextToken],
) -> Option<Vec<(String, String)>> {
    struct AnchorConfig {
        gutter_x_min: f32,
        gutter_x_max: f32,
        y_min: f32,
        y_max: f32,
        amt_cx_min: f32,
        amt_cx_max: f32,
        mapper: fn(&str) -> Option<(&'static str, bool)>,
    }

    let cfg = match (form, form_page) {
        ("f1040", 1) => AnchorConfig {
            gutter_x_min: 476.0,
            gutter_x_max: 504.5,
            y_min: 40.0,
            y_max: 500.0,
            amt_cx_min: 504.0,
            amt_cx_max: 582.0,
            mapper: map_2024_f1040_p1_anchor,
        },
        ("f1040", 2) => AnchorConfig {
            gutter_x_min: 476.0,
            gutter_x_max: 504.5,
            y_min: 360.0,
            y_max: 760.0,
            amt_cx_min: 504.0,
            amt_cx_max: 582.0,
            mapper: map_2024_f1040_p2_anchor,
        },
        ("schd", 1) => AnchorConfig {
            gutter_x_min: 478.0,
            gutter_x_max: 504.5,
            y_min: 42.0,
            y_max: 450.0,
            amt_cx_min: 504.0,
            amt_cx_max: 582.0,
            mapper: map_2024_schd_p1_anchor,
        },
        ("schd", 2) => AnchorConfig {
            gutter_x_min: 464.0,
            gutter_x_max: 492.0,
            y_min: 250.0,
            y_max: 720.0,
            amt_cx_min: 489.0,
            amt_cx_max: 582.0,
            mapper: map_2024_schd_p2_anchor,
        },
        _ => return None,
    };

    let mut anchors: Vec<(&str, bool, f32, f32)> = Vec::new();
    for t in tokens {
        let right = t.x + t.width;
        let cy = t.y + t.height / 2.0;
        if t.x < cfg.gutter_x_min || right > cfg.gutter_x_max || cy < cfg.y_min || cy > cfg.y_max {
            continue;
        }
        let label = t.text.trim();
        if let Some((line_id, preprinted_parens)) = (cfg.mapper)(label) {
            anchors.push((line_id, preprinted_parens, right, cy));
        }
    }

    if anchors.len() < 2 {
        return None;
    }

    let mut pairs = Vec::new();
    for (line_id, preprinted_parens, box_right, box_cy) in anchors {
        let mut best: Option<(String, f32)> = None;
        for t in tokens {
            let amt_cx = t.x + t.width / 2.0;
            let amt_cy = t.y + t.height / 2.0;
            if t.x < box_right + 1.5 || amt_cx < cfg.amt_cx_min || amt_cx > cfg.amt_cx_max {
                continue;
            }
            let dy = (amt_cy - box_cy).abs();
            if dy > 5.5 {
                continue;
            }
            let Some(mut amt) = validate_and_normalize_amount(&t.text) else {
                continue;
            };
            if let Some(stripped) = amt.strip_suffix(".00") {
                amt = stripped.to_string();
            }
            if amt.ends_with('.') {
                amt.pop();
            }
            if preprinted_parens && !amt.starts_with('-') && amt != "0" {
                amt = format!("-{amt}");
            }
            if best.as_ref().is_none_or(|(_, best_dy)| dy < *best_dy) {
                best = Some((amt, dy));
            }
        }
        if let Some((amt, _)) = best {
            pairs.push((line_id.to_string(), amt));
        }
    }

    Some(pairs)
}

fn mapping_2024(id: &str, page: u32, rect: [f32; 4], negative: t4a_pdf::NegativeStyle) -> Mapping {
    Mapping {
        id: id.to_string(),
        field: String::new(),
        kind: FieldKind::MoneyDollars,
        page,
        rect,
        pii: false,
        on_value: None,
        negative,
    }
}

fn load_2024_fallback_fields(form: &str, form_page: u32) -> Vec<Mapping> {
    use t4a_pdf::NegativeStyle::{Minus as Plain, PreprintedParentheses as Parens};
    match (form, form_page) {
        ("f1040", 1) => vec![
            mapping_2024("us.f1040.l1a", 1, [504.0, 352.0, 576.0, 365.0], Plain),
            mapping_2024("us.f1040.l1z", 1, [504.0, 244.0, 576.0, 258.0], Plain),
            mapping_2024("us.f1040.l2b", 1, [504.0, 232.0, 576.0, 245.5], Plain),
            mapping_2024("us.f1040.l3b", 1, [504.0, 220.0, 576.0, 233.5], Plain),
            mapping_2024("us.f1040.l4b", 1, [504.0, 208.0, 576.0, 221.5], Plain),
            mapping_2024("us.f1040.l5b", 1, [504.0, 196.0, 576.0, 210.0], Plain),
            mapping_2024("us.f1040.l6b", 1, [504.0, 184.0, 576.0, 196.5], Plain),
            mapping_2024("us.f1040.l7a", 1, [504.0, 160.5, 576.0, 174.0], Plain),
            mapping_2024("us.f1040.l8", 1, [504.0, 148.5, 576.0, 161.5], Plain),
            mapping_2024("us.f1040.l9", 1, [504.0, 136.5, 576.0, 149.5], Plain),
            mapping_2024("us.f1040.l10", 1, [504.0, 124.5, 576.0, 137.0], Plain),
            mapping_2024("us.f1040.l11a", 1, [504.0, 112.5, 576.0, 125.0], Plain),
            mapping_2024("us.f1040.l12e", 1, [504.0, 100.5, 576.0, 113.0], Plain),
            mapping_2024("us.f1040.l13a", 1, [504.0, 88.5, 576.0, 101.0], Plain),
            mapping_2024("us.f1040.l14", 1, [504.0, 76.5, 576.0, 89.0], Plain),
            mapping_2024("us.f1040.l15", 1, [504.0, 64.5, 576.0, 77.0], Plain),
        ],
        ("f1040", 2) => vec![
            mapping_2024("us.f1040.l16", 2, [504.0, 742.5, 576.0, 756.0], Plain),
            mapping_2024("us.f1040.l17", 2, [504.0, 730.5, 576.0, 743.0], Plain),
            mapping_2024("us.f1040.l18", 2, [504.0, 718.5, 576.0, 731.5], Plain),
            mapping_2024("us.f1040.l19", 2, [504.0, 706.5, 576.0, 719.0], Plain),
            mapping_2024("us.f1040.l20", 2, [504.0, 694.5, 576.0, 707.5], Plain),
            mapping_2024("us.f1040.l21", 2, [504.0, 682.5, 576.0, 695.5], Plain),
            mapping_2024("us.f1040.l22", 2, [504.0, 670.5, 576.0, 684.0], Plain),
            mapping_2024("us.f1040.l23", 2, [504.0, 658.5, 576.0, 671.0], Plain),
            mapping_2024("us.f1040.l24", 2, [504.0, 646.5, 576.0, 660.0], Plain),
            mapping_2024("us.f1040.l25d", 2, [504.0, 586.5, 576.0, 600.0], Plain),
            mapping_2024("us.f1040.l26", 2, [504.0, 574.5, 576.0, 587.0], Plain),
            mapping_2024("us.f1040.l32", 2, [504.0, 502.5, 576.0, 515.0], Plain),
            mapping_2024("us.f1040.l33", 2, [504.0, 490.0, 576.0, 503.0], Plain),
            mapping_2024("us.f1040.l34", 2, [504.0, 478.5, 576.0, 491.0], Plain),
            mapping_2024("us.f1040.l35a", 2, [504.0, 466.5, 576.0, 479.0], Plain),
            mapping_2024("us.f1040.l37", 2, [504.0, 406.5, 576.0, 419.5], Plain),
        ],
        ("schd", 1) => vec![
            mapping_2024("us.schd.l4", 1, [504.0, 420.0, 576.0, 432.0], Plain),
            mapping_2024("us.schd.l5", 1, [504.0, 408.0, 576.0, 420.0], Plain),
            mapping_2024("us.schd.l6", 1, [507.0, 384.0, 573.0, 396.0], Parens),
            mapping_2024("us.schd.l7", 1, [504.0, 360.0, 576.0, 372.5], Plain),
            mapping_2024("us.schd.l11", 1, [504.0, 132.0, 576.0, 144.0], Plain),
            mapping_2024("us.schd.l12", 1, [504.0, 120.0, 576.0, 132.0], Plain),
            mapping_2024("us.schd.l13", 1, [504.0, 108.0, 576.0, 120.0], Plain),
            mapping_2024("us.schd.l14", 1, [507.0, 84.0, 573.0, 96.0], Parens),
            mapping_2024("us.schd.l15", 1, [504.0, 60.0, 576.0, 72.5], Plain),
        ],
        ("schd", 2) => vec![
            mapping_2024("us.schd.l16", 2, [489.6, 695.0, 576.0, 708.0], Plain),
            mapping_2024("us.schd.l18", 2, [489.6, 528.0, 576.0, 540.0], Plain),
            mapping_2024("us.schd.l19", 2, [489.6, 492.0, 576.0, 504.0], Plain),
            mapping_2024("us.schd.l21", 2, [492.6, 359.5, 573.0, 372.5], Parens),
        ],
        _ => Vec::new(),
    }
}

/// Extracts return values from a loaded PDF document using default tolerance.
pub fn extract_document(doc: &Document) -> Result<ExtractOutput, ExtractError> {
    extract_document_with_tolerance(doc, DEFAULT_TOLERANCE_PT)
}

/// Extracts return values from a loaded PDF document with a custom matching tolerance.
pub fn extract_document_with_tolerance(
    doc: &Document,
    tolerance: f32,
) -> Result<ExtractOutput, ExtractError> {
    let maps = load_all_field_maps()?;
    let pages = doc.get_pages();
    let pages_total = pages.len();

    let mut pages_recognised = 0;
    let mut duplicate_pages_skipped = 0;
    let mut singleton_pages: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut per_form_page_counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut unmatched_amount_count = 0;

    // Track instance index per (form, page)
    let mut form_page_counts: HashMap<(String, u32), u32> = HashMap::new();
    let mut prev_classification: Option<crate::page_id::PageClassification> = None;
    let mut seen_us_form = false;
    let mut seen_state_after_us = false;

    for page_num in 1..=pages_total as u32 {
        let Some(&page_id) = pages.get(&page_num) else {
            continue;
        };

        let (width, height) = page_dimensions(doc, page_id);
        let tokens = extract_page_tokens(doc, page_id);

        let classification = match classify_page(&tokens, width, height) {
            Some(c) => c,
            None if prev_classification
                .as_ref()
                .is_some_and(|c| c.form == "ut_tc40" && c.form_page == 1)
                && tokens
                    .iter()
                    .all(|t| t.text.chars().filter(|ch| ch.is_ascii_alphabetic()).count() < 4)
                && {
                    let min_dim = width.min(height);
                    let max_dim = width.max(height);
                    (500.0..=700.0).contains(&min_dim) && (700.0..=900.0).contains(&max_dim)
                } =>
            {
                crate::page_id::PageClassification {
                    form: "ut_tc40".into(),
                    form_page: 2,
                }
            }
            None => {
                prev_classification = None;
                continue;
            }
        };
        prev_classification = Some(classification.clone());

        let is_us_form = maps
            .get(&classification.form)
            .is_some_and(|m| m.jurisdiction == "us");
        if is_us_form && seen_state_after_us {
            // Skip duplicate copies of federal forms appended behind a state return
            // (e.g., CA/AL/DE/IA/ID/MN/MS/MT/ND/NE/OR/VT/WI federal-copy packets) so
            // multi-instance forms like Form 8863 or Schedule C are never double-counted.
            pages_recognised += 1;
            duplicate_pages_skipped += 1;
            continue;
        }
        if is_us_form {
            seen_us_form = true;
        } else if seen_us_form {
            seen_state_after_us = true;
        }

        pages_recognised += 1;
        *per_form_page_counts
            .entry(classification.form.clone())
            .or_insert(0) += 1;

        // Packages can repeat their filing forms. Require identical content bytes and
        // resource bindings as well as positioned text. Text alone cannot distinguish
        // differing images or embedded objects. All comparisons stay in memory.
        // Never deduplicate repeatable businesses, transaction pages or per-person forms.
        if matches!(
            classification.form.as_str(),
            "f1040"
                | "f1040sr"
                | "f1040v"
                | "f1040x"
                | "sch1"
                | "sch1a"
                | "sch2"
                | "sch3"
                | "scha"
                | "schb"
                | "schd"
                | "sche"
                | "scheic"
                | "f2210"
                | "f4562"
                | "f6251"
                | "f7206"
                | "f8283"
                | "f8582"
                | "f8880"
                | "f8959"
                | "f8960"
                | "f540"
                | "f540nr"
                | "schca"
                | "schcanr"
                | "f3506"
                | "f3801"
                | "f3885a"
                | "f5805"
                | "it201"
                | "it201v"
                | "it209"
                | "it2105_9"
                | "it213"
                | "it214"
                | "it215"
                | "it216"
                | "it227"
                | "it272"
                | "y203"
                | "it112r"
                | "it201att"
                | "it203"
                | "it203b"
                | "it203att"
                | "it360_1"
                | "co_dr0104"
                | "il1040"
                | "in_it40"
                | "ma_form1"
                | "md502"
                | "mn_m1"
                | "or40"
                | "pa40"
                | "ut_tc40"
                | "va760"
                | "ar1000f"
                | "az140"
                | "id40"
                | "ks_k40"
                | "ky740"
                | "la_it540"
                | "mo1040"
                | "ms_80_105"
                | "ne_1040n"
                | "oh_it1040"
                | "hi_n11"
                | "nj_1040"
                | "ok_511"
                | "ri_1040"
                | "ri_sch_m"
                | "vt_in111"
                | "wi_form1"
                | "dc_d40"
                | "dc_schi"
                | "dc_schs"
                | "de_pitres"
                | "de_pitrss"
                | "ga_f500"
                | "ia_1040"
                | "nd_nd1"
                | "al_f40"
                | "mi_mi1040"
                | "mi_sch1"
                | "mi_schedulew"
                | "mi_f4884"
                | "mt_f2"
                | "mt_sch1"
                | "nc_d400"
                | "nc_schs"
                | "nc_scha"
                | "ct_f1040"
                | "me_f1040me"
                | "nm_pit1"
                | "pr_f482"
                | "sc_sc1040"
                | "wv_f_it140"
        ) {
            let seen = singleton_pages.entry(classification.clone()).or_default();
            if let (Ok(content), Ok(resources)) = (
                doc.get_page_content(page_id),
                doc.get_page_resources(page_id),
            ) {
                let signature = (content, resources, tokens.clone());
                if seen.contains(&signature) {
                    duplicate_pages_skipped += 1;
                    continue;
                }
                seen.push(signature);
            }
        }

        let instance_idx = *form_page_counts
            .entry((classification.form.clone(), classification.form_page))
            .or_insert(0);
        *form_page_counts
            .get_mut(&(classification.form.clone(), classification.form_page))
            .unwrap() += 1;

        let is_2024_f1040_or_schd = matches!(classification.form.as_str(), "f1040" | "schd")
            && detect_page_edition_year(&tokens, height) == Some(2024);

        if is_2024_f1040_or_schd
            && let Some(anchored) =
                extract_anchored_2024_page(&classification.form, classification.form_page, &tokens)
        {
            for (field_id, amt) in anchored {
                let line_id = output_line_id(&classification.form, &field_id, instance_idx);
                values.insert(line_id, amt);
            }
            continue;
        }

        let fallback_2024_fields = if is_2024_f1040_or_schd {
            load_2024_fallback_fields(&classification.form, classification.form_page)
        } else {
            Vec::new()
        };

        let Some(field_map) = maps.get(&classification.form) else {
            continue;
        };

        let page_fields: Vec<&Mapping> = if !fallback_2024_fields.is_empty() {
            fallback_2024_fields.iter().collect()
        } else {
            field_map
                .fields
                .iter()
                .filter(|f| f.page == classification.form_page)
                .collect()
        };

        for token in &tokens {
            let cx = token.x + token.width / 2.0;
            let cy = token.y + token.height / 2.0;

            let maybe_amount = validate_and_normalize_amount(&token.text);
            let is_cb = is_checkbox_token(&token.text);
            if maybe_amount.is_none() && !is_cb {
                continue;
            }

            let Some(field) = select_field(
                &page_fields,
                cx,
                cy,
                maybe_amount.is_some(),
                is_cb,
                tolerance,
            ) else {
                if maybe_amount.is_some() {
                    unmatched_amount_count += 1;
                }
                continue;
            };
            let line_id = output_line_id(&classification.form, &field.id, instance_idx);

            if field.kind == FieldKind::Checkbox {
                values.insert(line_id, "true".to_string());
            } else if let Some(mut amt) = maybe_amount {
                // For MoneyDollars, normalize whole dollars without .00
                if field.kind == FieldKind::MoneyDollars {
                    if let Some(stripped) = amt.strip_suffix(".00") {
                        amt = stripped.to_string();
                    }
                    if amt.ends_with('.') {
                        amt.pop();
                    }
                }
                // If the form itself preprints parentheses around the box (e.g. Schedule 1 line 8a NOL),
                // the magnitude was printed without parentheses, so restore the negative sign.
                if matches!(
                    field.negative,
                    t4a_pdf::NegativeStyle::PreprintedParentheses
                ) && !amt.starts_with('-')
                    && amt != "0"
                {
                    amt = format!("-{amt}");
                }
                values.insert(line_id, amt);
            }
        }
    }

    Ok(ExtractOutput {
        tax_year: 2025,
        pages_total,
        pages_recognised,
        duplicate_pages_skipped,
        per_form_page_counts,
        values,
        unmatched_amount_count,
    })
}

/// Loads a PDF file and extracts its values without writing anything.
pub fn extract_file(input_pdf: &Path) -> Result<ExtractOutput, ExtractError> {
    extract_document(&t4a_pdf::load(input_pdf)?)
}

/// Convenience alias for `extract_file`.
pub fn extract_pdf(input_pdf: &Path) -> Result<ExtractOutput, ExtractError> {
    extract_file(input_pdf)
}

/// Convenience function that loads a PDF file, extracts values, and writes output.
pub fn extract_and_write(
    input_pdf: &Path,
    out_path: &Path,
    as_scenario: bool,
) -> Result<ExtractOutput, ExtractError> {
    let doc = t4a_pdf::load(input_pdf)?;
    let output = extract_document(&doc)?;
    output.write_to_file(out_path, as_scenario)?;
    Ok(output)
}
