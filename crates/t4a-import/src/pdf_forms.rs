//! Local tax-document PDF preview extractor for W-2, 1099-INT, 1099-DIV, 1099-NEC, and 1099-R.
//!
//! Supports both:
//! - AcroForm `/V` fields (page `/Annots` widgets and catalog `/AcroForm/Fields`)
//! - Flattened PDF page content streams via [`t4a_extract::extract_page_tokens`]
//!
//! Invariants enforced by this module:
//! - **Zero PII retention:** SSNs (`###-##-####`), EINs (`##-#######`), 9-digit TINs, and
//!   taxpayer/employer/payer names or addresses are never copied into extracted `boxes`. When
//!   detected, they are stripped and surfaced via [`WarningKind::PiiColumnStripped`].
//! - **No floats in dollar amounts:** All dollar values are parsed and normalized via
//!   [`crate::csv_1099b::parse_money`] (`t4a_money::Money`). `clippy::float_arithmetic` is
//!   allowed strictly on small 2D coordinate-distance helpers over [`TextToken`].

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use t4a_extract::{TextToken, extract_page_tokens};

use crate::csv_1099b::parse_money;
use crate::{ImportError, ImportWarning, WarningKind};

/// A single tax document preview extracted from one PDF page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedPdfDocument {
    pub kind: String,
    pub page: usize,
    pub boxes: BTreeMap<String, String>,
    pub confidence_notes: Vec<String>,
}

/// Preview extraction result for a local tax-document PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfDocumentPreviewResult {
    pub documents: Vec<ExtractedPdfDocument>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormKind {
    W2,
    Int1099,
    Div1099,
    Misc1099,
    Nec1099,
    R1099,
    G1099,
    Sa1099,
    Sa5498,
    Ssa1099,
    Mortgage1098,
}

impl FormKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::W2 => "w2",
            Self::Int1099 => "1099-int",
            Self::Div1099 => "1099-div",
            Self::Misc1099 => "1099-misc",
            Self::Nec1099 => "1099-nec",
            Self::R1099 => "1099-r",
            Self::G1099 => "1099-g",
            Self::Sa1099 => "1099-sa",
            Self::Sa5498 => "5498-sa",
            Self::Ssa1099 => "ssa-1099",
            Self::Mortgage1098 => "1098",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxTarget {
    Money(&'static str),
    Date(&'static str),
    W2Box12Generic,
    W2Box12Code,
    W2State,
    Code(&'static str),
}

/// Extracts raw plain text (AcroForm field values + flattened page text tokens) from PDF bytes.
///
/// Returns an empty string for image-only/scanned PDFs that contain no extractable text or
/// AcroForm values. Callers that forward this text to an external AI provider MUST run it through
/// their PII pseudonymizer first.
pub fn extract_pdf_plain_text(bytes: &[u8]) -> Result<String, ImportError> {
    let doc = Document::load_mem(bytes).map_err(|e| ImportError::Pdf(e.to_string()))?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(ImportError::Pdf("PDF contains no pages".into()));
    }

    let mut page_id_to_num: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for (&page_num_u32, &page_id) in &pages {
        let page_num = usize::try_from(page_num_u32).unwrap_or(1);
        page_id_to_num.insert(page_id, page_num);
    }

    let acro_fields = collect_acroform_fields(&doc, &page_id_to_num);
    let mut acro_by_page: BTreeMap<usize, Vec<AcroField>> = BTreeMap::new();
    for field in acro_fields {
        acro_by_page.entry(field.page).or_default().push(field);
    }

    let mut sections = Vec::new();
    for (&page_num_u32, &page_id) in &pages {
        let page_num = usize::try_from(page_num_u32).unwrap_or(1);
        let mut lines = Vec::new();

        if let Some(fields) = acro_by_page.get(&page_num) {
            for field in fields {
                let value = field.value.trim();
                if value.is_empty() {
                    continue;
                }
                let label = if !field.tooltip.trim().is_empty() {
                    field.tooltip.trim()
                } else {
                    field.name.trim()
                };
                if label.is_empty() {
                    lines.push(value.to_string());
                } else {
                    lines.push(format!("{label}: {value}"));
                }
            }
        }

        for token in extract_page_tokens(&doc, page_id) {
            let text = token.text.trim();
            if !text.is_empty() {
                lines.push(text.to_string());
            }
        }

        if !lines.is_empty() {
            sections.push(format!("--- Page {page_num} ---\n{}", lines.join("\n")));
        }
    }

    Ok(sections.join("\n\n"))
}

/// Reads and extracts tax document previews from a PDF file on disk.
pub fn extract_tax_documents_from_pdf_file(
    path: impl AsRef<Path>,
) -> Result<PdfDocumentPreviewResult, ImportError> {
    let path_ref = path.as_ref();
    let bytes = fs::read(path_ref).map_err(|e| ImportError::Io {
        path: path_ref.display().to_string(),
        message: e.to_string(),
    })?;
    extract_tax_documents_from_pdf_bytes(&bytes)
}

/// Extracts tax document previews from raw PDF bytes in memory.
pub fn extract_tax_documents_from_pdf_bytes(
    bytes: &[u8],
) -> Result<PdfDocumentPreviewResult, ImportError> {
    let doc = Document::load_mem(bytes).map_err(|e| ImportError::Pdf(e.to_string()))?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(ImportError::Pdf("PDF contains no pages".into()));
    }

    let mut page_id_to_num: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for (&page_num_u32, &page_id) in &pages {
        let page_num = usize::try_from(page_num_u32).unwrap_or(1);
        page_id_to_num.insert(page_id, page_num);
    }

    let acro_fields = collect_acroform_fields(&doc, &page_id_to_num);
    let mut acro_by_page: BTreeMap<usize, Vec<AcroField>> = BTreeMap::new();
    for field in acro_fields {
        acro_by_page.entry(field.page).or_default().push(field);
    }

    let mut documents = Vec::new();
    let mut any_pii_stripped = false;

    for (&page_num_u32, &page_id) in &pages {
        let page_num = usize::try_from(page_num_u32).unwrap_or(1);
        let tokens = extract_page_tokens(&doc, page_id);
        let page_acro = acro_by_page
            .get(&page_num)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let Some(kind_hint) = detect_page_form_kind(&tokens, page_acro) else {
            continue;
        };

        // Multi-section consolidated 1099 statements (e.g. Robinhood/Fidelity/Schwab) often pack
        // 1099-DIV, 1099-INT, and 1099-MISC on a single page. When 2+ distinct consolidated form
        // headers appear at separate y positions, split into vertical bands and emit each nonzero
        // form section independently so sibling forms are never silently dropped.
        let consolidated_sections = detect_consolidated_page_sections(&tokens);
        if consolidated_sections.len() >= 2 {
            let mut section_emitted = false;
            for (sec_kind, sec_tokens) in consolidated_sections {
                let (mut sec_boxes, sec_pii) = extract_from_tokens(sec_kind, &sec_tokens);
                // Strip $0.00 placeholders and skip all-$0.00 summary sections on consolidated pages.
                sec_boxes.retain(|_, v| !parse_money(v).is_ok_and(|m| m.is_zero()));
                let has_nonzero_value = sec_boxes
                    .values()
                    .any(|v| parse_money(v).is_ok_and(|m| !m.is_zero()));
                if sec_pii {
                    any_pii_stripped = true;
                }
                if !has_nonzero_value {
                    continue;
                }
                let mut confidence_notes =
                    vec!["Extracted from consolidated multi-form PDF section layout.".to_string()];
                if sec_pii {
                    confidence_notes
                        .push("Stripped SSN/EIN/PII fields from extracted preview.".to_string());
                }
                confidence_notes.push(
                    "Verify all extracted box values against the original PDF before adding to your return."
                        .to_string(),
                );
                documents.push(ExtractedPdfDocument {
                    kind: sec_kind.as_str().to_string(),
                    page: page_num,
                    boxes: sec_boxes,
                    confidence_notes,
                });
                section_emitted = true;
            }
            if section_emitted {
                continue;
            }
        }

        let kind = kind_hint;

        let mut boxes = BTreeMap::new();
        let mut page_pii_stripped = false;
        let mut used_acro = false;
        let mut used_tokens = false;

        // 1. AcroForm fields take precedence when present.
        if !page_acro.is_empty() {
            let (acro_boxes, acro_pii) = extract_from_acroform(kind, page_acro);
            if !acro_boxes.is_empty() {
                used_acro = true;
                boxes.extend(acro_boxes);
            }
            if acro_pii {
                page_pii_stripped = true;
            }
        }

        // 2. Flattened content-stream text tokens fill any remaining boxes.
        if !tokens.is_empty() {
            let (token_boxes, token_pii) = extract_from_tokens(kind, &tokens);
            for (k, v) in token_boxes {
                boxes.entry(k).or_insert_with(|| {
                    used_tokens = true;
                    v
                });
            }
            if token_pii {
                page_pii_stripped = true;
            }
        }

        if matches!(kind, FormKind::Sa5498 | FormKind::Sa1099) {
            let box_num = if kind == FormKind::Sa5498 { "6" } else { "5" };
            let has_explicit = boxes.contains_key(&format!("{box_num}.hsa"))
                || boxes.contains_key(&format!("{box_num}.archer_msa"))
                || boxes.contains_key(&format!("{box_num}.ma_msa"));
            if !has_explicit {
                let raw_acct = boxes.remove(box_num);
                if let Some(acct) = raw_acct {
                    let norm = acct.trim().to_ascii_lowercase().replace(['-', '_'], " ");
                    match norm.as_str() {
                        "hsa" => {
                            boxes.insert(format!("{box_num}.hsa"), "true".to_string());
                        }
                        "archer msa" | "archer" => {
                            boxes.insert(format!("{box_num}.archer_msa"), "true".to_string());
                        }
                        "ma msa" | "medicare advantage msa" | "medicare msa" => {
                            boxes.insert(format!("{box_num}.ma_msa"), "true".to_string());
                        }
                        _ => {}
                    }
                } else {
                    let has_archer_box1 = kind == FormKind::Sa5498
                        && boxes.get("1").is_some_and(|v| {
                            parse_money(v).is_ok_and(|m| m > t4a_money::Money::ZERO)
                        });
                    if !has_archer_box1 {
                        boxes.insert(format!("{box_num}.hsa"), "true".to_string());
                    }
                }
            }
            let zero_optional_keys: &[&str] = if kind == FormKind::Sa5498 {
                &["1", "3", "4"]
            } else {
                &["2", "4"]
            };
            for key in zero_optional_keys {
                let is_zero = boxes
                    .get(*key)
                    .is_some_and(|v| parse_money(v).is_ok_and(|m| m.is_zero()));
                if is_zero {
                    boxes.remove(*key);
                }
            }
        }

        if page_pii_stripped {
            any_pii_stripped = true;
        }

        let mut confidence_notes = Vec::new();
        match (used_acro, used_tokens) {
            (true, true) => confidence_notes
                .push("Extracted from AcroForm fields and flattened PDF text layout.".to_string()),
            (true, false) => {
                confidence_notes.push("Extracted from PDF AcroForm fields.".to_string());
            }
            (false, true) => {
                confidence_notes.push("Extracted from flattened PDF text layout.".to_string());
            }
            (false, false) => {
                confidence_notes.push(
                    "Detected form header, but no labeled box values could be parsed automatically."
                        .to_string(),
                );
            }
        }
        if page_pii_stripped {
            confidence_notes
                .push("Stripped SSN/EIN/PII fields from extracted preview.".to_string());
        }
        confidence_notes.push(
            "Verify all extracted box values against the original PDF before adding to your return."
                .to_string(),
        );

        documents.push(ExtractedPdfDocument {
            kind: kind.as_str().to_string(),
            page: page_num,
            boxes,
            confidence_notes,
        });
    }

    let mut warnings = Vec::new();
    if any_pii_stripped {
        warnings.push(ImportWarning::new(
            WarningKind::PiiColumnStripped,
            "Stripped SSN/EIN/PII fields from extracted preview",
        ));
    }

    Ok(PdfDocumentPreviewResult {
        documents,
        warnings,
    })
}

#[derive(Debug, Clone)]
struct AcroField {
    page: usize,
    name: String,
    tooltip: String,
    value: String,
}

fn decode_pdf_string(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xfe, 0xff]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8(bytes.to_vec())
            .unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect())
    }
}

fn object_to_text(doc: &Document, obj: &Object) -> Option<String> {
    let resolved = match obj {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    match resolved {
        Object::String(bytes, _) => {
            let s = decode_pdf_string(bytes);
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Object::Name(bytes) => {
            let s = String::from_utf8_lossy(bytes);
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("Off") {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Object::Integer(i) => Some(i.to_string()),
        _ => None,
    }
}

fn collect_acroform_fields(
    doc: &Document,
    page_id_to_num: &BTreeMap<ObjectId, usize>,
) -> Vec<AcroField> {
    let mut out = Vec::new();
    let mut visited_ids = BTreeSet::new();

    // 1. Walk each page's /Annots for widget annotations.
    for (&page_id, &page_num) in page_id_to_num {
        let Ok(page_obj) = doc.get_object(page_id) else {
            continue;
        };
        let Ok(page_dict) = page_obj.as_dict() else {
            continue;
        };
        let Ok(annots_obj) = page_dict.get(b"Annots") else {
            continue;
        };
        let Ok(annots) = resolve_array(doc, annots_obj) else {
            continue;
        };

        for item in annots {
            let (obj_id_opt, dict_opt) = match item {
                Object::Reference(id) => (
                    Some(*id),
                    doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()),
                ),
                Object::Dictionary(d) => (None, Some(d)),
                _ => (None, None),
            };
            let Some(dict) = dict_opt else { continue };
            if let Some(id) = obj_id_opt {
                if !visited_ids.insert(id) {
                    continue;
                }
            }
            if is_widget_or_field(dict) {
                if let Some(field) = build_acro_field(doc, dict, page_num, page_id_to_num, "") {
                    out.push(field);
                }
            }
        }
    }

    // 2. Walk Catalog -> /AcroForm -> /Fields for any remaining fields not listed in /Annots.
    if let Ok(catalog) = doc.catalog() {
        if let Ok(acro_obj) = catalog.get(b"AcroForm") {
            let acro_dict = match acro_obj {
                Object::Reference(id) => doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()),
                Object::Dictionary(d) => Some(d),
                _ => None,
            };
            if let Some(acro) = acro_dict {
                if let Ok(fields_obj) = acro.get(b"Fields") {
                    if let Ok(fields) = resolve_array(doc, fields_obj) {
                        for item in fields {
                            collect_field_tree(
                                doc,
                                item,
                                "",
                                page_id_to_num,
                                &mut visited_ids,
                                &mut out,
                            );
                        }
                    }
                }
            }
        }
    }

    out
}

fn collect_field_tree(
    doc: &Document,
    item: &Object,
    parent_name: &str,
    page_id_to_num: &BTreeMap<ObjectId, usize>,
    visited_ids: &mut BTreeSet<ObjectId>,
    out: &mut Vec<AcroField>,
) {
    let (obj_id_opt, dict_opt) = match item {
        Object::Reference(id) => (
            Some(*id),
            doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()),
        ),
        Object::Dictionary(d) => (None, Some(d)),
        _ => (None, None),
    };
    let Some(dict) = dict_opt else { return };

    let partial = dict
        .get(b"T")
        .ok()
        .and_then(|o| object_to_text(doc, o))
        .unwrap_or_default();
    let full_name = if parent_name.is_empty() {
        partial
    } else if partial.is_empty() {
        parent_name.to_string()
    } else {
        format!("{parent_name}.{partial}")
    };

    if let Ok(kids_obj) = dict.get(b"Kids") {
        if let Ok(kids) = resolve_array(doc, kids_obj) {
            if !kids.is_empty() {
                for kid in kids {
                    collect_field_tree(doc, kid, &full_name, page_id_to_num, visited_ids, out);
                }
                return;
            }
        }
    }

    if let Some(id) = obj_id_opt {
        if !visited_ids.insert(id) {
            return;
        }
    }

    let page_num = dict
        .get(b"P")
        .ok()
        .and_then(|o| o.as_reference().ok())
        .and_then(|pid| page_id_to_num.get(&pid).copied())
        .unwrap_or(1);

    if let Some(field) = build_acro_field(doc, dict, page_num, page_id_to_num, &full_name) {
        out.push(field);
    }
}

fn build_acro_field(
    doc: &Document,
    dict: &Dictionary,
    default_page: usize,
    page_id_to_num: &BTreeMap<ObjectId, usize>,
    inherited_name: &str,
) -> Option<AcroField> {
    let page = dict
        .get(b"P")
        .ok()
        .and_then(|o| o.as_reference().ok())
        .and_then(|pid| page_id_to_num.get(&pid).copied())
        .unwrap_or(default_page);

    let name = if !inherited_name.is_empty() {
        inherited_name.to_string()
    } else {
        resolve_hierarchical_name(doc, dict)
    };
    let tooltip = resolve_inherited_text(doc, dict, b"TU").unwrap_or_default();
    let value = resolve_inherited_text(doc, dict, b"V")?;

    if name.is_empty() && tooltip.is_empty() {
        return None;
    }

    Some(AcroField {
        page,
        name,
        tooltip,
        value,
    })
}

fn resolve_hierarchical_name(doc: &Document, dict: &Dictionary) -> String {
    let mut parts = Vec::new();
    let mut current: Option<&Dictionary> = Some(dict);
    let mut depth = 0usize;
    while let Some(d) = current {
        if let Ok(t_obj) = d.get(b"T") {
            if let Some(t) = object_to_text(doc, t_obj) {
                parts.push(t);
            }
        }
        depth += 1;
        if depth >= 8 {
            break;
        }
        current = d
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok())
            .and_then(|id| doc.get_object(id).ok())
            .and_then(|o| o.as_dict().ok());
    }
    parts.reverse();
    parts.join(".")
}

fn resolve_inherited_text(doc: &Document, dict: &Dictionary, key: &[u8]) -> Option<String> {
    let mut current: Option<&Dictionary> = Some(dict);
    let mut depth = 0usize;
    while let Some(d) = current {
        if let Ok(obj) = d.get(key) {
            if let Some(text) = object_to_text(doc, obj) {
                return Some(text);
            }
        }
        depth += 1;
        if depth >= 8 {
            break;
        }
        current = d
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok())
            .and_then(|id| doc.get_object(id).ok())
            .and_then(|o| o.as_dict().ok());
    }
    None
}

fn resolve_array<'a>(doc: &'a Document, obj: &'a Object) -> Result<&'a Vec<Object>, ()> {
    match obj {
        Object::Array(arr) => Ok(arr),
        Object::Reference(id) => doc
            .get_object(*id)
            .map_err(|_| ())
            .and_then(|o| o.as_array().map_err(|_| ())),
        _ => Err(()),
    }
}

fn is_widget_or_field(dict: &Dictionary) -> bool {
    let is_widget = dict
        .get(b"Subtype")
        .ok()
        .and_then(|o| o.as_name().ok())
        .is_some_and(|n| n == b"Widget");
    is_widget || dict.has(b"FT") || dict.has(b"T") || dict.has(b"Parent")
}

fn normalize_words(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

fn compact_alnum(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn detect_page_form_kind(tokens: &[TextToken], acro_fields: &[AcroField]) -> Option<FormKind> {
    let mut combined = String::new();
    for t in tokens {
        combined.push(' ');
        combined.push_str(&t.text);
    }
    for f in acro_fields {
        combined.push(' ');
        combined.push_str(&f.name);
        combined.push(' ');
        combined.push_str(&f.tooltip);
    }
    let lower = combined.to_ascii_lowercase();
    let compact = compact_alnum(&combined);

    // Check specific 1099/1098/SSA forms before generic W-2 fallback.
    if lower.contains("ssa-1099")
        || compact.contains("ssa1099")
        || compact.contains("socialsecuritybenefitstatement")
    {
        return Some(FormKind::Ssa1099);
    }
    if lower.contains("1099-int") || compact.contains("1099int") {
        return Some(FormKind::Int1099);
    }
    if lower.contains("1099-div") || compact.contains("1099div") {
        return Some(FormKind::Div1099);
    }
    if lower.contains("1099-misc") || compact.contains("1099misc") {
        return Some(FormKind::Misc1099);
    }
    if lower.contains("1099-nec") || compact.contains("1099nec") {
        return Some(FormKind::Nec1099);
    }
    if lower.contains("1099-r") || compact.contains("1099r") {
        return Some(FormKind::R1099);
    }
    if lower.contains("1099-g")
        || compact.contains("1099g")
        || compact.contains("certaingovernmentpayments")
    {
        return Some(FormKind::G1099);
    }
    if lower.contains("5498-sa")
        || compact.contains("5498sa")
        || compact.contains("hsaarchermsaormedicareadvantagemsainformation")
    {
        return Some(FormKind::Sa5498);
    }
    if lower.contains("1099-sa")
        || compact.contains("1099sa")
        || compact.contains("distributionsfromanhsa")
    {
        return Some(FormKind::Sa1099);
    }
    if (lower.contains("1098") && !lower.contains("1098-e") && !lower.contains("1098-t"))
        || compact.contains("mortgageintereststatement")
    {
        return Some(FormKind::Mortgage1098);
    }

    if compact.contains("formw2")
        || compact.contains("wageandtaxstatement")
        || (lower.contains("w-2") && !lower.contains("w-2g") && !lower.contains("w-2c"))
        || (compact.contains("w2") && (compact.contains("wages") || compact.contains("medicare")))
    {
        return Some(FormKind::W2);
    }

    if compact.contains("interestincome") {
        return Some(FormKind::Int1099);
    }
    if compact.contains("dividendsanddistributions") {
        return Some(FormKind::Div1099);
    }
    if compact.contains("miscellaneousinformation") || compact.contains("miscellaneousincome") {
        return Some(FormKind::Misc1099);
    }
    if compact.contains("nonemployeecompensation") {
        return Some(FormKind::Nec1099);
    }
    if compact.contains("distributionsfrompensions") {
        return Some(FormKind::R1099);
    }

    None
}

/// Detects a consolidated 1099 header marker on a single horizontal visual line.
///
/// Returns `None` when the line mentions 2+ distinct form codes (such as a cover/summary title
/// reading `"Consolidated Forms 1099-DIV, 1099-INT, and 1099-MISC"`).
fn detect_single_line_consolidated_kind(line_text: &str) -> Option<FormKind> {
    let lower = line_text.to_ascii_lowercase();
    let compact = compact_alnum(line_text);
    let mut hits = Vec::new();
    if lower.contains("1099-int") || compact.contains("1099int") {
        hits.push(FormKind::Int1099);
    }
    if lower.contains("1099-div") || compact.contains("1099div") {
        hits.push(FormKind::Div1099);
    }
    if lower.contains("1099-misc") || compact.contains("1099misc") {
        hits.push(FormKind::Misc1099);
    }
    if lower.contains("1099-nec") || compact.contains("1099nec") {
        hits.push(FormKind::Nec1099);
    }
    if lower.contains("1099-r") || compact.contains("1099r") {
        hits.push(FormKind::R1099);
    }
    if hits.len() == 1 { Some(hits[0]) } else { None }
}

/// Splits a multi-section consolidated 1099 PDF page into top-to-bottom vertical token bands
/// when 2 or more distinct consolidated 1099 section headers appear at separate `y` coordinates.
#[allow(clippy::float_arithmetic)]
fn detect_consolidated_page_sections(tokens: &[TextToken]) -> Vec<(FormKind, Vec<TextToken>)> {
    if tokens.is_empty() {
        return Vec::new();
    }

    // Group tokens into horizontal visual lines (~6pt vertical tolerance).
    let mut sorted: Vec<&TextToken> = tokens.iter().collect();
    sorted.sort_by(|a, b| b.y.total_cmp(&a.y).then_with(|| a.x.total_cmp(&b.x)));

    let mut lines: Vec<(f32, Vec<&TextToken>)> = Vec::new();
    for tok in sorted {
        if let Some(last) = lines.last_mut()
            && (last.0 - tok.y).abs() <= 6.0
        {
            last.1.push(tok);
        } else {
            lines.push((tok.y, vec![tok]));
        }
    }

    // Identify single-form section header lines top-to-bottom (descending PDF y).
    let mut headers: Vec<(FormKind, f32)> = Vec::new();
    for (line_y, line_tokens) in &lines {
        let mut line_text = String::new();
        for (idx, tok) in line_tokens.iter().enumerate() {
            if idx > 0 {
                line_text.push(' ');
            }
            line_text.push_str(&tok.text);
        }
        let Some(kind) = detect_single_line_consolidated_kind(&line_text) else {
            continue;
        };
        // Deduplicate consecutive identical-kind headers within the same section.
        if headers.last().is_some_and(|(prev, _)| *prev == kind) {
            continue;
        }
        headers.push((kind, *line_y));
    }

    // Need at least 2 distinct form kinds on the same page to trigger multi-section splitting.
    let mut distinct_kinds = Vec::new();
    for (kind, _) in &headers {
        if !distinct_kinds.contains(kind) {
            distinct_kinds.push(*kind);
        }
    }
    if distinct_kinds.len() < 2 {
        return Vec::new();
    }

    let mut sections = Vec::with_capacity(headers.len());
    for (idx, &(kind, header_y)) in headers.iter().enumerate() {
        let top_bound = header_y + 6.0;
        let bottom_bound = headers.get(idx + 1).map(|&(_, next_y)| next_y + 6.0);
        let band_tokens: Vec<TextToken> = tokens
            .iter()
            .filter(|t| t.y <= top_bound && bottom_bound.is_none_or(|b| t.y > b))
            .cloned()
            .collect();
        sections.push((kind, band_tokens));
    }
    sections
}

fn contains_ssn(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 11 {
        return false;
    }
    for i in 0..=bytes.len() - 11 {
        let slice = &bytes[i..i + 11];
        let pattern_ok = slice[0].is_ascii_digit()
            && slice[1].is_ascii_digit()
            && slice[2].is_ascii_digit()
            && slice[3] == b'-'
            && slice[4].is_ascii_digit()
            && slice[5].is_ascii_digit()
            && slice[6] == b'-'
            && slice[7].is_ascii_digit()
            && slice[8].is_ascii_digit()
            && slice[9].is_ascii_digit()
            && slice[10].is_ascii_digit();
        if pattern_ok {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let right_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_digit();
            if left_ok && right_ok {
                return true;
            }
        }
    }
    false
}

fn contains_ein(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return false;
    }
    for i in 0..=bytes.len() - 10 {
        let slice = &bytes[i..i + 10];
        let pattern_ok = slice[0].is_ascii_digit()
            && slice[1].is_ascii_digit()
            && slice[2] == b'-'
            && slice[3].is_ascii_digit()
            && slice[4].is_ascii_digit()
            && slice[5].is_ascii_digit()
            && slice[6].is_ascii_digit()
            && slice[7].is_ascii_digit()
            && slice[8].is_ascii_digit()
            && slice[9].is_ascii_digit();
        if pattern_ok {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let right_ok = i + 10 == bytes.len() || !bytes[i + 10].is_ascii_digit();
            if left_ok && right_ok {
                return true;
            }
        }
    }
    false
}

fn contains_nine_digits(text: &str) -> bool {
    let mut run = 0usize;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            run += 1;
            if run >= 9 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn is_pii_value(text: &str) -> bool {
    contains_ssn(text) || contains_ein(text) || contains_nine_digits(text)
}

fn strip_compact_form_prefix(compact: &str) -> &str {
    let mut s = compact;
    for prefix in [
        "formw2",
        "w2",
        "formssa1099",
        "ssa1099",
        "form1099int",
        "1099int",
        "form1099div",
        "1099div",
        "form1099misc",
        "1099misc",
        "form1099nec",
        "1099nec",
        "form1099r",
        "1099r",
        "form1099g",
        "1099g",
        "form1099sa",
        "1099sa",
        "form1098",
        "1098",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if !rest.is_empty() {
                s = rest;
            }
            break;
        }
    }
    s
}

fn is_pii_label_raw(raw: &str) -> bool {
    let words_str = normalize_words(raw);
    if words_str.is_empty() {
        return false;
    }
    let words: Vec<&str> = words_str.split_whitespace().collect();
    if words
        .iter()
        .any(|w| matches!(*w, "ssn" | "tin" | "ein" | "fein"))
    {
        return true;
    }

    let compact = compact_alnum(raw);
    let cleaned = strip_compact_form_prefix(&compact);
    const EXACT_PII: &[&str] = &[
        "boxa",
        "boxb",
        "boxc",
        "boxd",
        "boxe",
        "boxf",
        "ssn",
        "tin",
        "ein",
        "fein",
        "taxid",
        "controlnumber",
        "accountnumber",
        "acctnumber",
        "acctno",
        "stateid",
        "employerstateid",
        "employersstateid",
        "employersstateidnumber",
    ];
    if EXACT_PII.contains(&cleaned) || EXACT_PII.contains(&compact.as_str()) {
        return true;
    }

    cleaned.contains("socialsecuritynumber")
        || cleaned.contains("employeridentification")
        || cleaned.contains("identificationnumber")
        || cleaned.contains("controlnumber")
        || cleaned.contains("accountnumber")
        || cleaned.contains("employeessn")
        || cleaned.contains("recipientstin")
        || cleaned.contains("recipienttin")
        || cleaned.contains("payerstin")
        || cleaned.contains("payertin")
        || cleaned.contains("payeetin")
        || cleaned.contains("taxpayertin")
        || cleaned.contains("taxpayerssn")
        || cleaned.contains("employersid")
        || cleaned.contains("employeesname")
        || cleaned.contains("employeename")
        || cleaned.contains("employersname")
        || cleaned.contains("employername")
        || cleaned.contains("recipientsname")
        || cleaned.contains("recipientname")
        || cleaned.contains("payersname")
        || cleaned.contains("payername")
        || cleaned.contains("payeesname")
        || cleaned.contains("payeename")
        || cleaned.contains("taxpayername")
        || cleaned.contains("address")
        || cleaned.contains("zipcode")
        || cleaned.starts_with("aemployee")
        || cleaned.starts_with("bemployer")
        || cleaned.starts_with("cemployer")
        || cleaned.starts_with("dcontrol")
        || cleaned.starts_with("eemployee")
        || cleaned.starts_with("femployee")
}

fn classify_box_target(kind: FormKind, raw_label: &str) -> Option<BoxTarget> {
    if is_pii_label_raw(raw_label) {
        return None;
    }
    let compact = compact_alnum(raw_label);
    if compact.is_empty() {
        return None;
    }
    let s = strip_compact_form_prefix(&compact);
    let tail = s.strip_prefix("box").unwrap_or(s);

    match kind {
        FormKind::W2 => classify_w2_compact(tail),
        FormKind::Int1099 => classify_1099int_compact(tail),
        FormKind::Div1099 => classify_1099div_compact(tail),
        FormKind::Misc1099 => classify_1099misc_compact(tail),
        FormKind::Nec1099 => classify_1099nec_compact(tail),
        FormKind::R1099 => classify_1099r_compact(tail),
        FormKind::G1099 => classify_1099g_compact(tail),
        FormKind::Sa1099 => classify_1099sa_compact(tail),
        FormKind::Sa5498 => classify_5498sa_compact(tail),
        FormKind::Ssa1099 => classify_ssa1099_compact(tail),
        FormKind::Mortgage1098 => classify_1098_compact(tail),
    }
}

fn classify_w2_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(
        tail,
        "1" | "wages" | "wagestips" | "wagestipsothercomp" | "wagestipsothercompensation"
    ) || tail.starts_with("1wages")
    {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(
        tail,
        "2" | "federalincometaxwithheld" | "fedtaxwithheld" | "fedwithholding"
    ) || tail.starts_with("2federal")
    {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "socialsecuritywages" | "sswages")
        || tail.starts_with("3socialsecuritywages")
    {
        return Some(BoxTarget::Money("3"));
    }
    if matches!(
        tail,
        "4" | "socialsecuritytaxwithheld" | "sstaxwithheld" | "sstax"
    ) || tail.starts_with("4socialsecuritytax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "5" | "medicarewages" | "medicarewagesandtips")
        || tail.starts_with("5medicarewages")
    {
        return Some(BoxTarget::Money("5"));
    }
    if matches!(tail, "6" | "medicaretax" | "medicaretaxwithheld")
        || tail.starts_with("6medicaretax")
    {
        return Some(BoxTarget::Money("6"));
    }
    if matches!(tail, "10" | "dependentcare" | "dependentcarebenefits")
        || tail.starts_with("10dependentcare")
    {
        return Some(BoxTarget::Money("10"));
    }
    if matches!(tail, "12acode" | "12ac") {
        return Some(BoxTarget::W2Box12Code);
    }
    if matches!(tail, "12aamount" | "12aamt") {
        return Some(BoxTarget::Money("12a.amount"));
    }
    if tail == "12a" || tail.starts_with("12aseeinstructions") {
        return Some(BoxTarget::W2Box12Generic);
    }
    if matches!(tail, "15" | "state") || tail.starts_with("15state") {
        return Some(BoxTarget::W2State);
    }
    if matches!(
        tail,
        "16" | "statewages" | "statewagestips" | "statewagestipsetc"
    ) || tail.starts_with("16statewages")
    {
        return Some(BoxTarget::Money("16"));
    }
    if matches!(
        tail,
        "17" | "stateincometax" | "statetax" | "statewithholding"
    ) || tail.starts_with("17stateincometax")
    {
        return Some(BoxTarget::Money("17"));
    }
    None
}

fn classify_1099int_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "interest" | "interestincome") || tail.starts_with("1interestincome") {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(tail, "2" | "earlywithdrawalpenalty") || tail.starts_with("2earlywithdrawal") {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "ussavingsbonds" | "interestonussavingsbonds")
        || tail.starts_with("3interestonus")
    {
        return Some(BoxTarget::Money("3"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "8" | "taxexemptinterest") || tail.starts_with("8taxexempt") {
        return Some(BoxTarget::Money("8"));
    }
    if matches!(tail, "6" | "foreigntaxpaid" | "foreigntax") || tail.starts_with("6foreigntax") {
        return Some(BoxTarget::Money("6"));
    }
    if matches!(tail, "17" | "statetaxwithheld" | "stateincometaxwithheld")
        || tail.starts_with("17state")
    {
        return Some(BoxTarget::Money("17"));
    }
    None
}

fn classify_1099div_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1a" | "ordinarydividends" | "totalordinarydividends")
        || tail.starts_with("1atotalordinary")
        || tail.starts_with("1aordinarydividends")
    {
        return Some(BoxTarget::Money("1a"));
    }
    if matches!(tail, "1b" | "qualifieddividends") || tail.starts_with("1bqualifieddividends") {
        return Some(BoxTarget::Money("1b"));
    }
    if matches!(
        tail,
        "2a" | "totalcapitalgain" | "capitalgaindistributions" | "totalcapitalgaindistributions"
    ) || tail.starts_with("2atotalcapitalgain")
    {
        return Some(BoxTarget::Money("2a"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "5" | "section199adividends" | "sec199adividends")
        || tail.starts_with("5section199a")
    {
        return Some(BoxTarget::Money("5"));
    }
    if matches!(tail, "7" | "foreigntaxpaid" | "foreigntax") || tail.starts_with("7foreigntax") {
        return Some(BoxTarget::Money("7"));
    }
    if matches!(tail, "12" | "exemptinterestdividends") || tail.starts_with("12exemptinterest") {
        return Some(BoxTarget::Money("12"));
    }
    None
}

fn classify_1099misc_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "rents") || tail.starts_with("1rents") {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(tail, "2" | "royalties") || tail.starts_with("2royalties") {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "otherincome") || tail.starts_with("3otherincome") {
        return Some(BoxTarget::Money("3"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(
        tail,
        "8" | "substitutepayments" | "substitutepaymentsinlieuofdividendsorinterest"
    ) || tail.starts_with("8substitute")
    {
        return Some(BoxTarget::Money("8"));
    }
    if matches!(tail, "16" | "statetaxwithheld" | "stateincometaxwithheld")
        || tail.starts_with("16state")
    {
        return Some(BoxTarget::Money("16"));
    }
    None
}

fn classify_1099nec_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "nonemployeecompensation")
        || tail.starts_with("1nonemployeecompensation")
    {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    None
}

fn classify_1099r_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "grossdistribution") || tail.starts_with("1grossdistribution") {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(tail, "2a" | "taxableamount") || tail.starts_with("2ataxableamount") {
        return Some(BoxTarget::Money("2a"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "7" | "distributioncode" | "distributioncodes")
        || tail.starts_with("7distributioncode")
    {
        return Some(BoxTarget::Code("7"));
    }
    if matches!(tail, "14" | "statetaxwithheld" | "stateincometaxwithheld")
        || tail.starts_with("14statetax")
        || tail.starts_with("14stateincometax")
    {
        return Some(BoxTarget::Money("14"));
    }
    None
}

fn classify_1098_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(
        tail,
        "1" | "mortgageinterest" | "mortgageinterestreceived" | "mortgageinterestreceivedfrompayer"
    ) || tail.starts_with("1mortgageinterest")
    {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(
        tail,
        "2" | "outstandingmortgageprincipal" | "mortgageprincipal"
    ) || tail.starts_with("2outstanding")
    {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "mortgageoriginationdate" | "originationdate")
        || tail.starts_with("3mortgageorigination")
    {
        return Some(BoxTarget::Date("3"));
    }
    if matches!(tail, "4" | "refundofoverpaidinterest") || tail.starts_with("4refund") {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "5" | "mortgageinsurancepremiums") || tail.starts_with("5mortgageinsurance") {
        return Some(BoxTarget::Money("5"));
    }
    if matches!(tail, "6" | "pointspaidonpurchaseofprincipalresidence")
        || tail.starts_with("6pointspaid")
    {
        return Some(BoxTarget::Money("6"));
    }
    if matches!(tail, "11" | "mortgageacquisitiondate" | "acquisitiondate")
        || tail.starts_with("11mortgageacquisition")
    {
        return Some(BoxTarget::Date("11"));
    }
    None
}

fn classify_1099g_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "unemploymentcompensation") || tail.starts_with("1unemployment") {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(
        tail,
        "2" | "stateorlocalincometaxrefunds" | "stateorlocaltaxrefunds" | "taxrefunds"
    ) || tail.starts_with("2stateorlocal")
    {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(
        tail,
        "4" | "federalincometaxwithheld" | "federaltaxwithheld" | "fedtaxwithheld"
    ) || tail.starts_with("4federalincometax")
    {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "11" | "stateincometaxwithheld" | "statetaxwithheld")
        || tail.starts_with("11stateincometax")
    {
        return Some(BoxTarget::Money("11"));
    }
    None
}

fn classify_1099sa_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "grossdistribution") || tail.starts_with("1grossdistribution") {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(tail, "2" | "earningsonexcesscontributions")
        || tail.starts_with("2earningsonexcess")
    {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "distributioncode") || tail.starts_with("3distributioncode") {
        return Some(BoxTarget::Code("3"));
    }
    if matches!(tail, "4" | "fmvondateofdeath") || tail.starts_with("4fmv") {
        return Some(BoxTarget::Money("4"));
    }
    None
}

fn classify_5498sa_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "1" | "archermsacontributions")
        || tail.starts_with("1employee")
        || tail.starts_with("1archermsa")
    {
        return Some(BoxTarget::Money("1"));
    }
    if matches!(tail, "2" | "totalcontributions" | "totalcontributionsmade")
        || tail.starts_with("2totalcontributions")
    {
        return Some(BoxTarget::Money("2"));
    }
    if matches!(tail, "3" | "totalhsaorarchermsacontributions")
        || tail.starts_with("3totalhsa")
        || tail.starts_with("3prioryear")
    {
        return Some(BoxTarget::Money("3"));
    }
    if matches!(tail, "4" | "rollovercontributions") || tail.starts_with("4rollover") {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "5" | "fairmarketvalue" | "fmv")
        || tail.starts_with("5fairmarketvalue")
        || tail.starts_with("5fmv")
    {
        return Some(BoxTarget::Money("5"));
    }
    None
}

fn classify_ssa1099_compact(tail: &str) -> Option<BoxTarget> {
    if matches!(tail, "3" | "benefitspaid") || tail.starts_with("3benefitspaid") {
        return Some(BoxTarget::Money("3"));
    }
    if matches!(tail, "4" | "benefitsrepaid") || tail.starts_with("4benefitsrepaid") {
        return Some(BoxTarget::Money("4"));
    }
    if matches!(tail, "5" | "netbenefits") || tail.starts_with("5netbenefits") {
        return Some(BoxTarget::Money("5"));
    }
    if matches!(
        tail,
        "6" | "voluntaryfederalincometaxwithheld" | "federalincometaxwithheld"
    ) || tail.starts_with("6voluntaryfederal")
    {
        return Some(BoxTarget::Money("6"));
    }
    None
}

fn normalize_money_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_alphabetic) || is_pii_value(trimmed) {
        return None;
    }
    parse_money(trimmed).ok().map(|m| m.to_string())
}

fn normalize_w2_box12_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_uppercase();
    if (1..=2).contains(&trimmed.len()) && trimmed.chars().all(|c| c.is_ascii_uppercase()) {
        Some(trimmed)
    } else {
        None
    }
}

fn normalize_state_code(raw: &str) -> Option<(String, bool)> {
    let trimmed = raw.trim();
    let pii_present = is_pii_value(trimmed);
    let first = trimmed.split_whitespace().next()?;
    let upper = first.to_ascii_uppercase();
    if upper.len() == 2 && upper.chars().all(|c| c.is_ascii_uppercase()) {
        Some((upper, pii_present))
    } else {
        None
    }
}

fn normalize_dist_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed.is_empty() || trimmed.len() > 2 || is_pii_value(&trimmed) {
        return None;
    }
    if trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(trimmed)
    } else {
        None
    }
}

fn apply_target_values(
    target: BoxTarget,
    primary: &str,
    secondary: Option<&str>,
    boxes: &mut BTreeMap<String, String>,
) -> (bool, bool) {
    if is_pii_value(primary) || secondary.is_some_and(is_pii_value) {
        return (false, true);
    }

    match target {
        BoxTarget::Money(key) => {
            if let Some(norm) = normalize_money_value(primary) {
                boxes.insert(key.to_string(), norm);
                return (true, false);
            }
            (false, false)
        }
        BoxTarget::Date(key) => {
            if let Some(date) = t4a_model::document::parse_us_or_iso_date(primary) {
                boxes.insert(key.to_string(), date.to_string());
                return (true, false);
            }
            (false, false)
        }
        BoxTarget::W2Box12Code => {
            if let Some(code) = normalize_w2_box12_code(primary) {
                boxes.insert("12a.code".to_string(), code);
                return (true, false);
            }
            (false, false)
        }
        BoxTarget::W2Box12Generic => {
            let parts: Vec<&str> = primary.split_whitespace().collect();
            if parts.len() == 2 {
                if let (Some(code), Some(amt)) = (
                    normalize_w2_box12_code(parts[0]),
                    normalize_money_value(parts[1]),
                ) {
                    boxes.insert("12a.code".to_string(), code);
                    boxes.insert("12a.amount".to_string(), amt);
                    return (true, false);
                }
            }
            if let Some(code) = normalize_w2_box12_code(primary) {
                boxes.insert("12a.code".to_string(), code);
                if let Some(sec) = secondary {
                    if let Some(amt) = normalize_money_value(sec) {
                        boxes.insert("12a.amount".to_string(), amt);
                    }
                }
                return (true, false);
            }
            if let Some(amt) = normalize_money_value(primary) {
                boxes.insert("12a.amount".to_string(), amt);
                return (true, false);
            }
            (false, false)
        }
        BoxTarget::W2State => {
            if let Some((st, had_pii)) = normalize_state_code(primary) {
                boxes.insert("15".to_string(), st);
                return (true, had_pii);
            }
            (false, false)
        }
        BoxTarget::Code(key) => {
            if let Some(code) = normalize_dist_code(primary) {
                boxes.insert(key.to_string(), code);
                return (true, false);
            }
            (false, false)
        }
    }
}

fn extract_from_acroform(kind: FormKind, fields: &[AcroField]) -> (BTreeMap<String, String>, bool) {
    let mut boxes = BTreeMap::new();
    let mut pii_stripped = false;

    for field in fields {
        if is_pii_value(&field.value)
            || is_pii_label_raw(&field.name)
            || (!field.tooltip.is_empty() && is_pii_label_raw(&field.tooltip))
        {
            pii_stripped = true;
            continue;
        }

        let target = classify_box_target(kind, &field.name).or_else(|| {
            if field.tooltip.is_empty() {
                None
            } else {
                classify_box_target(kind, &field.tooltip)
            }
        });

        if let Some(t) = target {
            let (_, stripped) = apply_target_values(t, &field.value, None, &mut boxes);
            if stripped {
                pii_stripped = true;
            }
        }
    }

    (boxes, pii_stripped)
}

#[derive(Debug, Clone)]
struct TextChunk {
    text: String,
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChunkRole {
    PiiLabel,
    BoxLabel(BoxTarget),
    Candidate,
}

#[derive(Debug, Clone)]
struct ClassifiedChunk {
    chunk: TextChunk,
    role: ChunkRole,
}

#[allow(clippy::float_arithmetic)]
fn same_visual_row(a_y: f32, b_y: f32) -> bool {
    (a_y - b_y).abs() <= 3.5
}

#[allow(clippy::float_arithmetic)]
fn token_gap(prev_right: f32, next_x: f32) -> f32 {
    next_x - prev_right
}

#[allow(clippy::float_arithmetic)]
fn chunk_from_tokens(tokens: &[&TextToken]) -> TextChunk {
    let mut text = String::new();
    let mut left = tokens[0].x;
    let mut right = tokens[0].x + tokens[0].width;
    let mut bottom = tokens[0].y;
    let mut top = tokens[0].y + tokens[0].height;

    for (idx, tok) in tokens.iter().enumerate() {
        if idx > 0 {
            text.push(' ');
        }
        text.push_str(&tok.text);
        left = left.min(tok.x);
        right = right.max(tok.x + tok.width);
        bottom = bottom.min(tok.y);
        top = top.max(tok.y + tok.height);
    }

    TextChunk {
        text,
        left,
        right,
        bottom,
        top,
    }
}

#[allow(clippy::float_arithmetic)]
fn build_row_chunks(kind: FormKind, tokens: &[TextToken]) -> Vec<TextChunk> {
    if tokens.is_empty() {
        return Vec::new();
    }

    let mut sorted: Vec<&TextToken> = tokens.iter().collect();
    sorted.sort_by(|a, b| b.y.total_cmp(&a.y).then_with(|| a.x.total_cmp(&b.x)));

    let mut rows: Vec<Vec<&TextToken>> = Vec::new();
    for tok in sorted {
        if let Some(last_row) = rows.last_mut() {
            if same_visual_row(last_row[0].y, tok.y) {
                last_row.push(tok);
                continue;
            }
        }
        rows.push(vec![tok]);
    }

    let mut chunks = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut current: Vec<&TextToken> = Vec::new();
        for tok in row {
            if let Some(&prev) = current.last() {
                let gap = token_gap(prev.x + prev.width, tok.x);
                let cur_chunk = chunk_from_tokens(&current);
                let cur_is_label = is_pii_label_raw(&cur_chunk.text)
                    || classify_box_target(kind, &cur_chunk.text).is_some();
                let tok_starts_new_label =
                    is_pii_label_raw(&tok.text) || classify_box_target(kind, &tok.text).is_some();
                let tok_is_value = tok.text.starts_with('$')
                    || is_pii_value(&tok.text)
                    || normalize_money_value(&tok.text).is_some();

                if gap > 16.0 || (cur_is_label && (tok_starts_new_label || tok_is_value)) {
                    chunks.push(cur_chunk);
                    current.clear();
                }
            }
            current.push(tok);
        }
        if !current.is_empty() {
            chunks.push(chunk_from_tokens(&current));
        }
    }

    chunks
}

#[allow(clippy::float_arithmetic)]
fn is_inline_right_candidate(
    label: &TextChunk,
    cand: &TextChunk,
    other_labels: &[&TextChunk],
) -> Option<f32> {
    if !same_visual_row(label.bottom, cand.bottom) {
        return None;
    }
    let dx = cand.left - label.right;
    if dx < -2.0 || dx > 380.0 {
        return None;
    }
    for other in other_labels {
        if same_visual_row(label.bottom, other.bottom)
            && other.left > label.left + 1.0
            && other.left < cand.left
        {
            return None;
        }
    }
    Some(dx.max(0.0))
}

#[allow(clippy::float_arithmetic)]
fn is_below_candidate(
    label: &TextChunk,
    cand: &TextChunk,
    other_labels: &[&TextChunk],
) -> Option<f32> {
    let dy = label.bottom - cand.bottom;
    if dy < 3.0 || dy > 60.0 {
        return None;
    }
    let horiz_min = label.left - 18.0;
    let horiz_max = label.right + 45.0;
    if cand.right < horiz_min || cand.left > horiz_max {
        return None;
    }
    for other in other_labels {
        if other.bottom < label.bottom - 1.0
            && other.bottom > cand.bottom + 1.0
            && other.right >= horiz_min
            && other.left <= horiz_max
        {
            return None;
        }
    }
    let dx = (cand.left - label.left).abs();
    Some(dy * 2.0 + dx)
}

#[allow(clippy::float_arithmetic)]
fn sort_chunks_reading_order(chunks: &mut [ClassifiedChunk]) {
    chunks.sort_by(|a, b| {
        b.chunk
            .bottom
            .total_cmp(&a.chunk.bottom)
            .then_with(|| a.chunk.left.total_cmp(&b.chunk.left))
    });
}

fn split_chunk_pair(chunk: &TextChunk, lhs: &str, rhs: &str) -> Vec<TextChunk> {
    let mid = split_x_midpoint(chunk);
    vec![
        TextChunk {
            text: lhs.to_string(),
            left: chunk.left,
            right: mid,
            bottom: chunk.bottom,
            top: chunk.top,
        },
        TextChunk {
            text: rhs.to_string(),
            left: mid,
            right: chunk.right,
            bottom: chunk.bottom,
            top: chunk.top,
        },
    ]
}

fn split_inline_label_and_value(kind: FormKind, chunk: TextChunk) -> Vec<TextChunk> {
    if let Some((lhs, rhs)) = chunk.text.rsplit_once(':') {
        let lhs_trim = lhs.trim();
        let rhs_trim = rhs.trim();
        if !lhs_trim.is_empty()
            && !rhs_trim.is_empty()
            && classify_box_target(kind, lhs_trim).is_some()
        {
            return split_chunk_pair(&chunk, lhs_trim, rhs_trim);
        }
    }

    if let Some(dollar_idx) = chunk.text.find('$') {
        if dollar_idx > 0 {
            let lhs_trim = chunk.text[..dollar_idx].trim();
            let rhs_trim = chunk.text[dollar_idx..].trim();
            if !lhs_trim.is_empty()
                && !rhs_trim.is_empty()
                && classify_box_target(kind, lhs_trim).is_some()
            {
                return split_chunk_pair(&chunk, lhs_trim, rhs_trim);
            }
        }
    }

    let words: Vec<&str> = chunk.text.split_whitespace().collect();
    if words.len() >= 2 {
        let last = words[words.len() - 1];
        let prefix = words[..words.len() - 1].join(" ");
        let target = classify_box_target(kind, &prefix);
        let last_looks_like_money = last.starts_with('$')
            || last.contains('.')
            || last.contains(',')
            || normalize_money_value(last).is_some();
        let last_looks_like_date = matches!(target, Some(BoxTarget::Date(_)))
            && t4a_model::document::parse_us_or_iso_date(last).is_some();
        let last_looks_like_code = matches!(target, Some(BoxTarget::W2State | BoxTarget::Code(_)))
            && (1..=2).contains(&last.len())
            && last.chars().all(|c| c.is_ascii_alphanumeric());
        if target.is_some()
            && (last_looks_like_money || last_looks_like_date || last_looks_like_code)
        {
            return split_chunk_pair(&chunk, &prefix, last);
        }
    }

    // Handle single-run PDF streams where inter-word spaces collapse before a trailing date.
    for suffix_len in [10usize, 8usize] {
        if chunk.text.len() > suffix_len
            && chunk.text.is_char_boundary(chunk.text.len() - suffix_len)
        {
            let split_at = chunk.text.len() - suffix_len;
            let (prefix, tail_date) = chunk.text.split_at(split_at);
            if matches!(classify_box_target(kind, prefix), Some(BoxTarget::Date(_)))
                && t4a_model::document::parse_us_or_iso_date(tail_date).is_some()
            {
                return split_chunk_pair(&chunk, prefix, tail_date);
            }
        }
    }

    // Handle single-run PDF streams where inter-word spaces collapse before a code/state suffix.
    if chunk.text.len() > 2 && chunk.text.is_char_boundary(chunk.text.len() - 2) {
        let split_at = chunk.text.len() - 2;
        let (prefix, tail2) = chunk.text.split_at(split_at);
        if tail2.bytes().all(|b| b.is_ascii_uppercase())
            && matches!(classify_box_target(kind, prefix), Some(BoxTarget::W2State))
        {
            return split_chunk_pair(&chunk, prefix, tail2);
        }
    }
    if chunk.text.len() > 1 && chunk.text.is_char_boundary(chunk.text.len() - 1) {
        let split_at = chunk.text.len() - 1;
        let (prefix, tail1) = chunk.text.split_at(split_at);
        if tail1
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
            && matches!(classify_box_target(kind, prefix), Some(BoxTarget::Code(_)))
        {
            return split_chunk_pair(&chunk, prefix, tail1);
        }
    }

    vec![chunk]
}

#[allow(clippy::float_arithmetic)]
fn split_x_midpoint(chunk: &TextChunk) -> f32 {
    chunk.left + (chunk.right - chunk.left) * 0.75
}

fn extract_from_tokens(kind: FormKind, tokens: &[TextToken]) -> (BTreeMap<String, String>, bool) {
    let mut boxes = BTreeMap::new();
    let mut pii_stripped = tokens
        .iter()
        .any(|t| contains_ssn(&t.text) || contains_ein(&t.text));

    let raw_chunks = build_row_chunks(kind, tokens);
    let mut chunks = Vec::with_capacity(raw_chunks.len());
    for c in raw_chunks {
        if contains_ssn(&c.text) || contains_ein(&c.text) {
            pii_stripped = true;
        }
        chunks.extend(split_inline_label_and_value(kind, c));
    }

    let mut classified: Vec<ClassifiedChunk> = chunks
        .into_iter()
        .map(|chunk| {
            let role = if is_pii_label_raw(&chunk.text) {
                ChunkRole::PiiLabel
            } else if let Some(target) = classify_box_target(kind, &chunk.text) {
                ChunkRole::BoxLabel(target)
            } else {
                ChunkRole::Candidate
            };
            ClassifiedChunk { chunk, role }
        })
        .collect();
    sort_chunks_reading_order(&mut classified);

    // If a descriptive box label (e.g. "7 Distribution code(s)") is paired with a short bare
    // code/number value that happens to match the same box number (e.g. "7"), demote the short
    // duplicate to a candidate value so it isn't mistaken for a second label.
    let descriptive_labels: Vec<(BoxTarget, TextChunk)> = classified
        .iter()
        .filter_map(|c| match c.role {
            ChunkRole::BoxLabel(t) if c.chunk.text.trim().len() > 2 => Some((t, c.chunk.clone())),
            _ => None,
        })
        .collect();
    for item in &mut classified {
        if let ChunkRole::BoxLabel(target) = item.role {
            if item.chunk.text.trim().len() <= 2
                && descriptive_labels.iter().any(|(t, lbl)| {
                    (*t == target
                        || (matches!(t, BoxTarget::Code(_))
                            && is_inline_right_candidate(lbl, &item.chunk, &[]).is_some()))
                        && is_same_cell_value_position(lbl, &item.chunk)
                })
            {
                item.role = ChunkRole::Candidate;
            }
        }
    }

    let all_label_chunks: Vec<&TextChunk> = classified
        .iter()
        .filter(|c| !matches!(c.role, ChunkRole::Candidate))
        .map(|c| &c.chunk)
        .collect();

    // Mark candidates that belong to a PII label so we never repurpose a ZIP/EIN/control number.
    let mut excluded_candidates = BTreeSet::new();
    for item in &classified {
        if item.role != ChunkRole::PiiLabel {
            continue;
        }
        if let Some((cand_idx, _)) = find_best_candidate(
            &item.chunk,
            &classified,
            &all_label_chunks,
            &excluded_candidates,
        ) {
            pii_stripped = true;
            excluded_candidates.insert(cand_idx);
        }
    }

    for (idx, item) in classified.iter().enumerate() {
        if matches!(item.role, ChunkRole::Candidate) && is_pii_value(&item.chunk.text) {
            pii_stripped = true;
            excluded_candidates.insert(idx);
        }
    }

    for item in &classified {
        let ChunkRole::BoxLabel(target) = item.role else {
            continue;
        };
        let Some((cand_idx, mode)) = find_best_candidate(
            &item.chunk,
            &classified,
            &all_label_chunks,
            &excluded_candidates,
        ) else {
            continue;
        };

        let primary = classified[cand_idx].chunk.text.as_str();
        let secondary = if matches!(target, BoxTarget::W2Box12Generic) && mode == MatchMode::Inline
        {
            classified
                .iter()
                .enumerate()
                .filter(|(j, c)| {
                    *j != cand_idx
                        && matches!(c.role, ChunkRole::Candidate)
                        && !excluded_candidates.contains(j)
                })
                .filter_map(|(j, c)| {
                    is_inline_right_candidate(
                        &classified[cand_idx].chunk,
                        &c.chunk,
                        &all_label_chunks,
                    )
                    .map(|dist| (j, dist))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(j, _)| (j, classified[j].chunk.text.as_str()))
        } else {
            None
        };

        let (matched, stripped) =
            apply_target_values(target, primary, secondary.map(|(_, s)| s), &mut boxes);
        if stripped {
            pii_stripped = true;
        }
        if matched {
            excluded_candidates.insert(cand_idx);
            if let Some((sec_idx, _)) = secondary {
                if boxes.contains_key("12a.amount") {
                    excluded_candidates.insert(sec_idx);
                }
            }
        }
    }

    (boxes, pii_stripped)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchMode {
    Inline,
    Below,
}

#[allow(clippy::float_arithmetic)]
fn is_same_cell_value_position(label: &TextChunk, cand: &TextChunk) -> bool {
    let inline = same_visual_row(label.bottom, cand.bottom) && cand.left > label.right - 2.0;
    let below = label.bottom - cand.bottom >= 3.0
        && label.bottom - cand.bottom <= 60.0
        && cand.right >= label.left - 18.0
        && cand.left <= label.right + 45.0;
    inline || below
}

#[allow(clippy::float_arithmetic)]
fn find_best_candidate(
    label: &TextChunk,
    classified: &[ClassifiedChunk],
    all_labels: &[&TextChunk],
    excluded: &BTreeSet<usize>,
) -> Option<(usize, MatchMode)> {
    let inline = classified
        .iter()
        .enumerate()
        .filter(|(idx, c)| matches!(c.role, ChunkRole::Candidate) && !excluded.contains(idx))
        .filter_map(|(idx, c)| {
            is_inline_right_candidate(label, &c.chunk, all_labels).map(|d| (idx, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));

    if let Some((idx, _)) = inline {
        return Some((idx, MatchMode::Inline));
    }

    classified
        .iter()
        .enumerate()
        .filter(|(idx, c)| matches!(c.role, ChunkRole::Candidate) && !excluded.contains(idx))
        .filter_map(|(idx, c)| is_below_candidate(label, &c.chunk, all_labels).map(|d| (idx, d)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(idx, _)| (idx, MatchMode::Below))
}
