//! Prior-year `.t4a` save-file loader and carryover extractor.
//!
//! Opens a plaintext JSON or passphrase-encrypted `.t4a` [`t4a_model::SaveFile`], evaluates it
//! through [`t4a_session::Session`], and extracts typed carryover schedules alongside a
//! ready-to-import `BTreeMap<String, t4a_graph::Value>` for the next tax year:
//! - Schedule D capital loss carryover inputs (`us.capital_loss.prior.*`)
//! - Schedule A FIFO charitable carryovers (`us.scha.charity.carryover.<n>.*`) for `2021..=2025`
//!   (dropping expired `2020` amounts from `us.scha.ws.charity_carryover.*`)
//! - Schedule E / Form 8582 passive unallowed loss carryforwards per rental property
//! - Form 4562 and rental depreciable asset roll-forward records

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use t4a_extract::{ExtractOutput, TextToken, classify_page, extract_document, extract_page_tokens};
use t4a_graph::{Graph, Value};
use t4a_money::{Money, Rate};
use t4a_session::{
    CapitalLossHistory, CapitalLossYearRecord, CarryoverHistory, CryptoError,
    MortgagePointsHistory, RentalDepreciationHistory, Session, SessionError, requires_passphrase,
};

use crate::csv_1099b::parse_money;
use crate::{ImportError, ImportWarning, WarningKind};

const CHARITY_CATEGORIES: [&str; 5] = [
    "cash_first",
    "ordinary_first",
    "ordinary_other",
    "capital_gain_first",
    "capital_gain_other",
];

const MAX_SCHA_CARRYOVER_ROWS: usize = 10;

/// Extracted Schedule D capital loss carryover inputs and computed next-year carryovers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalLossCarryover {
    /// Signed prior-year taxable income before the zero floor (`us.f1040.l11b - us.f1040.l14`).
    pub taxable_income: Money,
    /// Prior-year Schedule D Line 7 (net short-term capital gain or loss).
    pub schd_l7: Money,
    /// Prior-year Schedule D Line 15 (net long-term capital gain or loss).
    pub schd_l15: Money,
    /// Prior-year Schedule D Line 16 (combined capital gain or loss).
    pub schd_l16: Money,
    /// Prior-year Schedule D Line 21 (allowed capital loss deduction, negative or zero).
    pub schd_l21: Money,
    /// Short-term capital loss carryover to next tax year (`us.schd.ws.next_carryover.l8`).
    pub short_term_carryover: Money,
    /// Long-term capital loss carryover to next tax year (`us.schd.ws.next_carryover.l13`).
    pub long_term_carryover: Money,
}

/// A single surviving Schedule A charitable carryover entry (`2021..=2025`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharitableCarryoverEntry {
    pub index: usize,
    pub year: i64,
    pub category: String,
    pub amount: Money,
}

/// Passive activity unallowed loss carryforward for a Schedule E rental property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RentalPassiveCarryover {
    pub property_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip: Option<String>,
    pub unallowed_loss_carryforward: Money,
}

/// Depreciable or amortizable asset roll-forward record extracted from Form 4562 / Schedule E.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepreciableAssetRollForward {
    pub activity: String,
    pub asset_key: String,
    pub description: String,
    pub placed_in_service_date: String,
    pub cost_basis: Money,
    pub recovery_period: String,
    pub prior_depreciation_accumulated: Money,
    pub current_year_depreciation: Money,
}

/// Complete carryover and roll-forward bundle extracted from a prior-year `.t4a` return.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryoverBundle {
    pub source_tax_year: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_loss: Option<CapitalLossCarryover>,
    pub charitable_carryovers: Vec<CharitableCarryoverEntry>,
    pub expired_charitable_2020: Money,
    pub rental_passive_carryovers: Vec<RentalPassiveCarryover>,
    pub depreciable_assets: Vec<DepreciableAssetRollForward>,
    pub sec179_carryover: Money,
    /// Multi-year carryover timeline context rolled forward from the prior `.t4a` or PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carryover_history: Option<CarryoverHistory>,
    pub facts: BTreeMap<String, Value>,
    pub warnings: Vec<ImportWarning>,
}

/// Opens a prior-year `.t4a` file (plaintext JSON or encrypted) or a flattened tax return `.pdf`,
/// and extracts all carryovers and asset roll-forwards.
pub fn extract_carryovers_from_file(
    path: impl AsRef<Path>,
    passphrase: Option<&str>,
) -> Result<CarryoverBundle, ImportError> {
    let path_ref = path.as_ref();
    let raw_bytes = fs::read(path_ref).map_err(|e| ImportError::Io {
        path: path_ref.display().to_string(),
        message: e.to_string(),
    })?;

    let filename = path_ref.file_name().and_then(|n| n.to_str());
    extract_carryovers_from_bytes(&raw_bytes, filename, passphrase)
}

/// Extracts carryovers and roll-forwards from in-memory `.t4a` (`T4A_ENC_02`, `T4A_ENC_01`,
/// or plaintext JSON) or `.pdf` bytes.
pub fn extract_carryovers_from_bytes(
    raw_bytes: &[u8],
    filename: Option<&str>,
    passphrase: Option<&str>,
) -> Result<CarryoverBundle, ImportError> {
    let is_pdf = raw_bytes.starts_with(b"%PDF-")
        || filename.is_some_and(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        });
    if is_pdf {
        return extract_carryovers_from_pdf_bytes(raw_bytes);
    }

    if requires_passphrase(raw_bytes) && passphrase.is_none_or(str::is_empty) {
        return Err(ImportError::PassphraseRequired);
    }

    let mut session = Session::new();
    match session.open_return_bytes(raw_bytes, passphrase) {
        Ok(_) => {}
        Err(SessionError::Crypto(CryptoError::PassphraseRequired)) => {
            return Err(ImportError::PassphraseRequired);
        }
        Err(err) => return Err(ImportError::Session(err)),
    }

    Ok(extract_carryovers_from_session(&session))
}

/// Reads a prior-year flattened Form 1040 / Schedule D PDF from disk and extracts capital loss
/// carryovers with zero PII retention.
pub fn extract_carryovers_from_pdf_file(
    path: impl AsRef<Path>,
) -> Result<CarryoverBundle, ImportError> {
    let path_ref = path.as_ref();
    let raw_bytes = fs::read(path_ref).map_err(|e| ImportError::Io {
        path: path_ref.display().to_string(),
        message: e.to_string(),
    })?;
    extract_carryovers_from_pdf_bytes(&raw_bytes)
}

/// Extracts capital loss carryovers from raw prior-year Form 1040 / Schedule D PDF bytes with
/// zero PII retention.
pub fn extract_carryovers_from_pdf_bytes(bytes: &[u8]) -> Result<CarryoverBundle, ImportError> {
    let doc = t4a_pdf::load_mem(bytes).map_err(|e| ImportError::Pdf(e.to_string()))?;
    let output = extract_document(&doc).map_err(|e| ImportError::Pdf(e.to_string()))?;

    if !output.per_form_page_counts.contains_key("f1040")
        && !output.per_form_page_counts.contains_key("schd")
    {
        return Err(ImportError::Pdf(
            "no recognized Form 1040 or Schedule D pages found in prior-year PDF".into(),
        ));
    }

    let source_tax_year = detect_prior_tax_year_from_pdf(&doc, output.tax_year);
    Ok(extract_carryovers_from_extracted(source_tax_year, &output))
}

/// Computes short-term and long-term capital loss carryovers per the IRS Schedule D
/// Capital Loss Carryover Worksheet (`irs.i1040sd` p. 10) using exact integer-cent `Money`.
fn calc_carryover_ws(
    prior_ti: Money,
    prior_l7: Money,
    prior_l15: Money,
    prior_l16: Money,
    prior_l21: Money,
) -> (Money, Money) {
    if prior_l21 >= Money::ZERO || (prior_l21.abs() >= prior_l16.abs() && prior_ti >= Money::ZERO) {
        return (Money::ZERO, Money::ZERO);
    }
    let l1 = prior_ti;
    let l2 = (-prior_l21).non_negative();
    let l3 = (l1 + l2).non_negative();
    let l4 = l2.min(l3);

    let (l5, st_carryover) = if prior_l7 < Money::ZERO {
        let l5 = -prior_l7;
        let l6 = prior_l15.non_negative();
        let l7 = l4 + l6;
        (l5, (l5 - l7).non_negative())
    } else {
        (Money::ZERO, Money::ZERO)
    };

    let lt_carryover = if prior_l15 < Money::ZERO {
        let l9 = -prior_l15;
        let l10 = prior_l7.non_negative();
        let l11 = (l4 - l5).non_negative();
        let l12 = l10 + l11;
        (l9 - l12).non_negative()
    } else {
        Money::ZERO
    };

    (st_carryover, lt_carryover)
}

fn read_extracted_money(
    values: &BTreeMap<String, String>,
    id: &str,
    warnings: &mut Vec<ImportWarning>,
) -> Option<Money> {
    let raw = values.get(id)?;
    match parse_money(raw) {
        Ok(m) => Some(m),
        Err(err) => {
            warnings.push(ImportWarning::new(
                WarningKind::CarryoverReviewRequired,
                format!("Could not parse extracted amount for {id} ({raw:?}): {err}"),
            ));
            None
        }
    }
}

pub(crate) fn extract_carryovers_from_extracted(
    source_tax_year: u32,
    output: &ExtractOutput,
) -> CarryoverBundle {
    let values = &output.values;
    let mut facts = BTreeMap::new();
    let mut warnings = Vec::new();

    let raw_l7 = read_extracted_money(values, "us.schd.l7", &mut warnings);
    let raw_l15 = read_extracted_money(values, "us.schd.l15", &mut warnings);
    let raw_l16 = read_extracted_money(values, "us.schd.l16", &mut warnings);
    let raw_l21 = read_extracted_money(values, "us.schd.l21", &mut warnings);

    let has_schd = output.per_form_page_counts.contains_key("schd")
        || raw_l7.is_some()
        || raw_l15.is_some()
        || raw_l16.is_some()
        || raw_l21.is_some();

    let schd_l7 = raw_l7.unwrap_or(Money::ZERO);
    let schd_l15 = raw_l15.unwrap_or(Money::ZERO);
    let schd_l16 = raw_l16.unwrap_or(Money::ZERO);
    let mut schd_l21 = raw_l21.unwrap_or(Money::ZERO);

    if schd_l16 < Money::ZERO && schd_l21 > Money::ZERO {
        schd_l21 = -schd_l21;
        warnings.push(ImportWarning::new(
            WarningKind::CarryoverReviewRequired,
            "Schedule D Line 21 was extracted as a positive value on a capital loss; negated to represent the allowed deduction — verify against your prior-year Schedule D",
        ));
    }

    if has_schd && schd_l16 != schd_l7 + schd_l15 {
        warnings.push(ImportWarning::new(
            WarningKind::CarryoverReviewRequired,
            format!(
                "Schedule D Line 16 ({schd_l16}) does not equal Line 7 ({schd_l7}) + Line 15 ({schd_l15}); verify prior-year Schedule D amounts"
            ),
        ));
    }

    if !has_schd
        && read_extracted_money(values, "us.f1040.l7a", &mut warnings)
            .is_some_and(|m| m < Money::ZERO)
    {
        warnings.push(ImportWarning::new(
            WarningKind::CarryoverReviewRequired,
            "Form 1040 Line 7a shows a capital loss, but no Schedule D pages were found in the PDF; include Schedule D to import capital loss carryovers",
        ));
    }

    let agi = read_extracted_money(values, "us.f1040.l11b", &mut warnings)
        .or_else(|| read_extracted_money(values, "us.f1040.l11", &mut warnings))
        .or_else(|| read_extracted_money(values, "us.f1040.l11a", &mut warnings));
    let l14 = read_extracted_money(values, "us.f1040.l14", &mut warnings);
    let l15 = read_extracted_money(values, "us.f1040.l15", &mut warnings);

    let taxable_income = match (agi, l14) {
        (Some(agi_val), Some(l14_val)) => {
            let computed_ti = agi_val - l14_val;
            if let Some(l15_val) = l15
                && l15_val > Money::ZERO
                && (computed_ti - l15_val).abs() > Money::from_dollars(2)
            {
                warnings.push(ImportWarning::new(
                    WarningKind::CarryoverReviewRequired,
                    format!(
                        "Form 1040 Line 11 ({agi_val}) minus Line 14 ({l14_val}) does not match Line 15 ({l15_val}); verify prior-year taxable income"
                    ),
                ));
                if computed_ti < Money::ZERO {
                    l15_val
                } else {
                    computed_ti
                }
            } else {
                computed_ti
            }
        }
        _ => {
            if has_schd && schd_l16 < Money::ZERO {
                if let Some(l15_val) = l15 {
                    warnings.push(ImportWarning::new(
                        WarningKind::CarryoverReviewRequired,
                        "Prior-year AGI or Total Deductions (Line 14) was not extracted; using Form 1040 Line 15 — verify negative taxable income if Line 15 is $0",
                    ));
                    l15_val
                } else {
                    warnings.push(ImportWarning::new(
                        WarningKind::CarryoverReviewRequired,
                        "Prior-year Form 1040 taxable income inputs (Lines 11/14/15) were not extracted; defaulted taxable income to $0.00 — verify against your prior-year return",
                    ));
                    Money::ZERO
                }
            } else {
                l15.unwrap_or(Money::ZERO)
            }
        }
    };

    let (short_term_carryover, long_term_carryover) =
        calc_carryover_ws(taxable_income, schd_l7, schd_l15, schd_l16, schd_l21);

    let has_carryover = short_term_carryover > Money::ZERO || long_term_carryover > Money::ZERO;
    if has_carryover {
        facts.insert(
            "us.capital_loss.prior.taxable_income".into(),
            Value::Money(taxable_income),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l7".into(),
            Value::Money(schd_l7),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l15".into(),
            Value::Money(schd_l15),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l16".into(),
            Value::Money(schd_l16),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l21".into(),
            Value::Money(schd_l21),
        );
    }

    let capital_loss = if has_carryover || has_schd {
        Some(CapitalLossCarryover {
            taxable_income,
            schd_l7,
            schd_l15,
            schd_l16,
            schd_l21,
            short_term_carryover,
            long_term_carryover,
        })
    } else {
        None
    };

    let carryover_history = if has_carryover {
        let deducted = (-schd_l21).non_negative();
        let record = CapitalLossYearRecord {
            tax_year: source_tax_year,
            opening_short_term: Money::ZERO,
            opening_long_term: Money::ZERO,
            current_year_net_gain_or_loss: schd_l16,
            deducted_against_ordinary_income: deducted,
            ending_short_term: short_term_carryover,
            ending_long_term: long_term_carryover,
            source: Some("pdf_import".into()),
        };
        Some(CarryoverHistory {
            capital_loss: Some(CapitalLossHistory {
                origin_year: Some(source_tax_year),
                original_short_term_loss: (-schd_l7).non_negative(),
                original_long_term_loss: (-schd_l15).non_negative(),
                notes: None,
                prior_years: vec![record],
            }),
            charitable: Vec::new(),
            digital_assets_answer: None,
            rental_assets: Vec::new(),
            mortgage_points: Vec::new(),
        })
    } else {
        None
    };

    CarryoverBundle {
        source_tax_year,
        capital_loss,
        charitable_carryovers: Vec::new(),
        expired_charitable_2020: Money::ZERO,
        rental_passive_carryovers: Vec::new(),
        depreciable_assets: Vec::new(),
        sec179_carryover: Money::ZERO,
        carryover_history,
        facts,
        warnings,
    }
}

#[allow(clippy::float_arithmetic)]
fn pdf_page_dimensions(doc: &Document, page_id: ObjectId) -> (f32, f32) {
    let to_f32 = |obj: &Object| match obj {
        Object::Real(f) => Some(*f),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    };
    if let Ok(dict) = doc.get_dictionary(page_id)
        && let Ok(Object::Array(arr)) = dict.get(b"MediaBox").or_else(|_| dict.get(b"CropBox"))
        && arr.len() >= 4
    {
        let x0 = to_f32(&arr[0]).unwrap_or(0.0);
        let y0 = to_f32(&arr[1]).unwrap_or(0.0);
        let x1 = to_f32(&arr[2]).unwrap_or(612.0);
        let y1 = to_f32(&arr[3]).unwrap_or(792.0);
        return (x1 - x0, y1 - y0);
    }
    (612.0, 792.0)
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

#[allow(clippy::float_arithmetic)]
fn detect_edition_year_in_page_tokens(tokens: &[TextToken], height: f32) -> Option<u32> {
    for token in tokens
        .iter()
        .filter(|t| t.y > height * 0.85 || t.y < height * 0.08)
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

pub(crate) fn detect_prior_tax_year_from_pdf(doc: &Document, fallback_year: u32) -> u32 {
    let pages = doc.get_pages();
    let mut secondary_year: Option<u32> = None;

    for (&_page_num, &page_id) in &pages {
        let (width, height) = pdf_page_dimensions(doc, page_id);
        let tokens = extract_page_tokens(doc, page_id);
        let Some(cls) = classify_page(&tokens, width, height) else {
            continue;
        };
        if cls.form == "f1040" && cls.form_page == 1 {
            if let Some(year) = detect_edition_year_in_page_tokens(&tokens, height) {
                return year;
            }
        } else if (cls.form == "f1040" || cls.form == "schd") && secondary_year.is_none() {
            secondary_year = detect_edition_year_in_page_tokens(&tokens, height);
        }
    }

    secondary_year.unwrap_or(fallback_year)
}

/// Extracts all carryovers and roll-forward records from an already-loaded [`Session`].
pub fn extract_carryovers_from_session(session: &Session) -> CarryoverBundle {
    let source_tax_year = session.handle().tax_year;
    let graph = session.graph();

    let mut facts = BTreeMap::new();
    let mut warnings = Vec::new();

    let capital_loss = extract_capital_loss_carryover(graph, &mut facts);
    if session
        .handle()
        .states
        .iter()
        .any(|s| s.eq_ignore_ascii_case("ca"))
    {
        extract_ca_capital_loss_carryover(graph, capital_loss.as_ref(), &mut facts);
    }
    let (charitable_carryovers, expired_charitable_2020) =
        extract_charitable_carryovers(graph, &mut facts, &mut warnings);
    let rental_passive_carryovers = extract_rental_passive_carryovers(graph, &mut facts);
    let (depreciable_assets, sec179_carryover) =
        extract_depreciable_assets(graph, source_tax_year, &mut facts);
    let carryover_history = roll_forward_carryover_history(
        session,
        source_tax_year,
        capital_loss.as_ref(),
        &charitable_carryovers,
        &mut facts,
    );

    CarryoverBundle {
        source_tax_year,
        capital_loss,
        charitable_carryovers,
        expired_charitable_2020,
        rental_passive_carryovers,
        depreciable_assets,
        sec179_carryover,
        carryover_history,
        facts,
        warnings,
    }
}

fn extract_ca_capital_loss_carryover(
    graph: &Graph,
    fed_capital_loss: Option<&CapitalLossCarryover>,
    facts: &mut BTreeMap<String, Value>,
) {
    let ca_l8 = graph_money(graph, "ca.schd.l8");
    let ca_l11 = graph_money(graph, "ca.schd.l11");
    let ca_next = graph_money(graph, "ca.schd.ws.next_carryover.l8");
    if ca_next <= Money::ZERO || ca_l8 >= Money::ZERO {
        return;
    }
    let fed_next = fed_capital_loss
        .map(|c| c.short_term_carryover + c.long_term_carryover)
        .unwrap_or(Money::ZERO);
    if ca_next == fed_next {
        facts.insert("ca.capital_loss.same_as_federal".into(), Value::Bool(true));
    } else {
        let ca_agi = graph_money(graph, "ca.f540.l17");
        let ca_ded = graph_money(graph, "ca.f540.l18");
        facts.insert("ca.capital_loss.same_as_federal".into(), Value::Bool(false));
        facts.insert("ca.capital_loss.prior.agi".into(), Value::Money(ca_agi));
        facts.insert(
            "ca.capital_loss.prior.deduction".into(),
            Value::Money(ca_ded),
        );
        facts.insert("ca.capital_loss.prior.schd_l8".into(), Value::Money(ca_l8));
        facts.insert(
            "ca.capital_loss.prior.schd_l11".into(),
            Value::Money(ca_l11),
        );
    }
}

/// Rolls forward the prior return's multi-year carryover timeline into the next tax year by
/// preserving `origin_year`, original losses, notes, and prior-year rows, and appending the
/// finalized record for `source_tax_year`.
fn roll_forward_carryover_history(
    session: &Session,
    source_tax_year: u32,
    capital_loss: Option<&CapitalLossCarryover>,
    charitable_carryovers: &[CharitableCarryoverEntry],
    facts: &mut BTreeMap<String, Value>,
) -> Option<CarryoverHistory> {
    let graph = session.graph();
    let existing = session.carryover_history();

    let next_cap = if let Some(cl) = capital_loss {
        let has_next_carryover =
            cl.short_term_carryover > Money::ZERO || cl.long_term_carryover > Money::ZERO;
        let prior_cap = existing.and_then(|h| h.capital_loss.as_ref());
        if has_next_carryover || prior_cap.is_some() {
            let opening_st = graph_money(graph, "us.schd.ws.carryover.l8");
            let opening_lt = graph_money(graph, "us.schd.ws.carryover.l13");
            // Schedule D Line 16 equals current-year net capital gain/loss minus entering ST/LT
            // carryovers (`us.schd.l6` = -opening_st, `us.schd.l14` = -opening_lt).
            let current_year_net = cl.schd_l16 + opening_st + opening_lt;
            let deducted = (-cl.schd_l21).non_negative();
            let current_record = CapitalLossYearRecord {
                tax_year: source_tax_year,
                opening_short_term: opening_st,
                opening_long_term: opening_lt,
                current_year_net_gain_or_loss: current_year_net,
                deducted_against_ordinary_income: deducted,
                ending_short_term: cl.short_term_carryover,
                ending_long_term: cl.long_term_carryover,
                source: Some("t4a_import".into()),
            };

            let mut hist = prior_cap.cloned().unwrap_or_else(|| CapitalLossHistory {
                origin_year: Some(source_tax_year),
                original_short_term_loss: (-cl.schd_l7).non_negative(),
                original_long_term_loss: (-cl.schd_l15).non_negative(),
                notes: None,
                prior_years: Vec::new(),
            });
            if hist.origin_year.is_none() {
                hist.origin_year = Some(source_tax_year);
            }
            if hist.original_short_term_loss.is_zero()
                && hist.original_long_term_loss.is_zero()
                && hist.prior_years.is_empty()
            {
                hist.original_short_term_loss = (-cl.schd_l7).non_negative();
                hist.original_long_term_loss = (-cl.schd_l15).non_negative();
            }
            if let Some(slot) = hist
                .prior_years
                .iter_mut()
                .find(|row| row.tax_year == source_tax_year)
            {
                *slot = current_record;
            } else {
                hist.prior_years.push(current_record);
                hist.prior_years.sort_by_key(|row| row.tax_year);
            }
            Some(hist)
        } else {
            None
        }
    } else {
        existing.and_then(|h| h.capital_loss.clone())
    };

    let next_charitable = if !charitable_carryovers.is_empty() {
        let prior_items = existing.map(|h| h.charitable.as_slice()).unwrap_or(&[]);
        charitable_carryovers
            .iter()
            .map(|entry| {
                let origin_year = u32::try_from(entry.year).unwrap_or(source_tax_year);
                let matched = prior_items
                    .iter()
                    .find(|p| p.origin_year == origin_year && p.category == entry.category);
                t4a_session::CharitableCarryoverHistoryItem {
                    origin_year,
                    category: entry.category.clone(),
                    original_amount: matched
                        .map(|m| m.original_amount)
                        .filter(|a| *a > Money::ZERO)
                        .unwrap_or(entry.amount),
                    remaining_amount: entry.amount,
                    notes: matched.and_then(|m| m.notes.clone()),
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let existing_rental = existing.map(|h| h.rental_assets.as_slice()).unwrap_or(&[]);
    let mut next_rental_assets = Vec::new();
    for p in 0..3 {
        let pref = format!("us.rental.property.{p}");
        let basis = graph_money(graph, &format!("{pref}.building_basis"));
        let prior_input = graph_money(graph, &format!("{pref}.prior_depreciation"));
        let current_dep = graph_money(graph, &format!("{pref}.l18"));
        let year = graph
            .get_value(&format!("{pref}.placed_in_service_year"))
            .as_integer()
            .unwrap_or(0);
        let month = graph
            .get_value(&format!("{pref}.placed_in_service_month"))
            .as_integer()
            .unwrap_or(0);
        let is_foreign = graph
            .get_value(&format!("{pref}.is_foreign"))
            .as_bool()
            .unwrap_or(false);
        let prev = existing_rental.iter().find(|r| r.property_index == p);
        if prev.is_some() || basis > Money::ZERO {
            let mut rolled = prev.cloned().unwrap_or(RentalDepreciationHistory {
                property_index: p,
                ..Default::default()
            });
            rolled.property_index = p;
            if basis > Money::ZERO {
                rolled.building_basis = basis;
            }
            if year > 0 {
                rolled.placed_in_service_year = u32::try_from(year).ok();
            }
            if (1..=12).contains(&month) {
                rolled.placed_in_service_month = u8::try_from(month).ok();
            }
            rolled.is_foreign = is_foreign || rolled.is_foreign;
            let accumulated = prior_input + current_dep;
            if accumulated > Money::ZERO || prev.is_some() {
                rolled.prior_depreciation = accumulated;
            }
            next_rental_assets.push(rolled);
        }
    }

    let existing_points = existing
        .map(|h| h.mortgage_points.as_slice())
        .unwrap_or(&[]);
    let mut point_indices: std::collections::BTreeSet<usize> =
        existing_points.iter().map(|p| p.points_index).collect();
    for id in graph.values().keys() {
        if let Some(rest) = id.strip_prefix("us.scha.mortgage.points.")
            && let Some((idx_str, field)) = rest.split_once('.')
            && field == "paid"
            && let Ok(idx) = idx_str.parse::<usize>()
        {
            point_indices.insert(idx);
        }
    }
    let mut next_mortgage_points = Vec::new();
    let mut next_out_idx = 0usize;
    for idx in point_indices {
        let base = format!("us.scha.mortgage.points.{idx}");
        let prev_hist = existing_points.iter().find(|p| p.points_index == idx);
        let paid = {
            let g = graph_money(graph, &format!("{base}.paid"));
            if g > Money::ZERO {
                g
            } else {
                prev_hist.map(|p| p.points_paid).unwrap_or(Money::ZERO)
            }
        };
        if paid <= Money::ZERO {
            continue;
        }
        let has_ended = graph
            .get_value(&format!("{base}.has_ended"))
            .as_bool()
            .unwrap_or_else(|| prev_hist.is_some_and(|p| p.has_ended));
        let is_same_lender = graph
            .get_value(&format!("{base}.is_same_lender_refinance"))
            .as_bool()
            .unwrap_or_else(|| prev_hist.is_some_and(|p| p.is_same_lender_refinance));
        if has_ended && !is_same_lender {
            continue;
        }
        let term = graph
            .get_value(&format!("{base}.term_months"))
            .as_integer()
            .unwrap_or_else(|| prev_hist.map(|p| p.term_months).unwrap_or(0));
        let payments = graph
            .get_value(&format!("{base}.payments_this_year"))
            .as_integer()
            .unwrap_or_else(|| prev_hist.map(|p| p.payments_this_year).unwrap_or(0));
        let immediate = {
            let g = graph_money(graph, &format!("{base}.eligible_immediate_share"));
            if g > Money::ZERO {
                g
            } else {
                prev_hist
                    .map(|p| p.eligible_immediate_share)
                    .unwrap_or(Money::ZERO)
            }
        }
        .min(paid)
        .non_negative();
        let prev_deducted = {
            let g = graph_money(graph, &format!("{base}.previously_deducted"));
            if g > Money::ZERO {
                g
            } else {
                prev_hist
                    .map(|p| p.previously_deducted)
                    .unwrap_or(Money::ZERO)
            }
        };
        let deducted_this_year = if has_ended {
            Money::ZERO
        } else {
            immediate
                + if term > 0 && payments > 0 {
                    (paid - immediate).mul_rate(Rate::new(i128::from(payments), i128::from(term)))
                } else {
                    Money::ZERO
                }
        };
        let new_prev_deducted = (prev_deducted + deducted_this_year).min(paid);
        let remaining = (paid - new_prev_deducted).non_negative();
        if remaining <= Money::ZERO {
            continue;
        }
        let next_payments = if term > 0 && paid > immediate {
            let monthly_ratable_done = (new_prev_deducted - immediate).non_negative();
            let amort_base = (paid - immediate).non_negative();
            let est_months_left = if amort_base > Money::ZERO {
                let remaining_amort = (amort_base - monthly_ratable_done).non_negative();
                let est = ((i128::from(remaining_amort.cents()) * i128::from(term))
                    + i128::from(amort_base.cents())
                    - 1)
                    / i128::from(amort_base.cents());
                i64::try_from(est.max(1)).unwrap_or(12)
            } else {
                12
            };
            est_months_left.min(12)
        } else {
            12
        };
        let is_eligible = graph
            .get_value(&format!("{base}.is_eligible"))
            .as_bool()
            .unwrap_or(true);
        let out_idx = next_out_idx;
        next_out_idx += 1;
        let out_base = format!("us.scha.mortgage.points.{out_idx}");
        facts.insert(format!("{out_base}.paid"), Value::Money(paid));
        facts.insert(format!("{out_base}.is_reported"), Value::Bool(false));
        facts.insert(format!("{out_base}.is_eligible"), Value::Bool(is_eligible));
        facts.insert(format!("{out_base}.has_ended"), Value::Bool(false));
        facts.insert(
            format!("{out_base}.is_same_lender_refinance"),
            Value::Bool(false),
        );
        facts.insert(
            format!("{out_base}.eligible_immediate_share"),
            Value::Money(Money::ZERO),
        );
        facts.insert(
            format!("{out_base}.previously_deducted"),
            Value::Money(new_prev_deducted),
        );
        facts.insert(format!("{out_base}.term_months"), Value::Integer(term));
        facts.insert(
            format!("{out_base}.payments_this_year"),
            Value::Integer(next_payments),
        );
        next_mortgage_points.push(MortgagePointsHistory {
            points_index: out_idx,
            label: prev_hist.and_then(|p| p.label.clone()),
            loan_type: prev_hist
                .map(|p| p.loan_type.clone())
                .unwrap_or_else(|| "refinance".into()),
            points_date: prev_hist.and_then(|p| p.points_date.clone()),
            points_paid: paid,
            is_reported: false,
            term_months: term,
            eligible_immediate_share: Money::ZERO,
            previously_deducted: new_prev_deducted,
            payments_this_year: next_payments,
            has_ended: false,
            is_same_lender_refinance: false,
            notes: prev_hist.and_then(|p| p.notes.clone()),
        });
    }

    let rolled = CarryoverHistory {
        capital_loss: next_cap,
        charitable: next_charitable,
        digital_assets_answer: None,
        rental_assets: next_rental_assets,
        mortgage_points: next_mortgage_points,
    };
    if rolled.is_empty() {
        None
    } else {
        Some(rolled)
    }
}

fn graph_money(graph: &Graph, id: &str) -> Money {
    graph.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn extract_capital_loss_carryover(
    graph: &Graph,
    facts: &mut BTreeMap<String, Value>,
) -> Option<CapitalLossCarryover> {
    let schedule_required = graph
        .get_value("us.capital.schedule_required")
        .as_bool()
        .unwrap_or(false);
    let st_carryover = graph_money(graph, "us.schd.ws.next_carryover.l8");
    let lt_carryover = graph_money(graph, "us.schd.ws.next_carryover.l13");

    if !schedule_required && st_carryover.is_zero() && lt_carryover.is_zero() {
        return None;
    }

    let taxable_income = graph_money(graph, "us.f1040.l11b") - graph_money(graph, "us.f1040.l14");
    let schd_l7 = graph_money(graph, "us.schd.l7");
    let schd_l15 = graph_money(graph, "us.schd.l15");
    let schd_l16 = graph_money(graph, "us.schd.l16");
    let schd_l21 = graph_money(graph, "us.schd.l21");

    if st_carryover > Money::ZERO || lt_carryover > Money::ZERO {
        facts.insert(
            "us.capital_loss.prior.taxable_income".into(),
            Value::Money(taxable_income),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l7".into(),
            Value::Money(schd_l7),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l15".into(),
            Value::Money(schd_l15),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l16".into(),
            Value::Money(schd_l16),
        );
        facts.insert(
            "us.capital_loss.prior.schd_l21".into(),
            Value::Money(schd_l21),
        );
    }

    Some(CapitalLossCarryover {
        taxable_income,
        schd_l7,
        schd_l15,
        schd_l16,
        schd_l21,
        short_term_carryover: st_carryover,
        long_term_carryover: lt_carryover,
    })
}

fn extract_charitable_carryovers(
    graph: &Graph,
    facts: &mut BTreeMap<String, Value>,
    warnings: &mut Vec<ImportWarning>,
) -> (Vec<CharitableCarryoverEntry>, Money) {
    let expired_2020 = graph_money(graph, "us.scha.ws.charity_carryover.2020.expired");
    let mut entries = Vec::new();

    // Emit surviving source years 2021..=2025 in oldest-year-first (FIFO) order.
    for year in 2021..=2025 {
        for cat in CHARITY_CATEGORIES {
            let node_id = format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.{year}");
            let amount = graph_money(graph, &node_id);
            if amount > Money::ZERO {
                let idx = entries.len();
                if idx < MAX_SCHA_CARRYOVER_ROWS {
                    facts.insert(
                        format!("us.scha.charity.carryover.{idx}.amount"),
                        Value::Money(amount),
                    );
                    facts.insert(
                        format!("us.scha.charity.carryover.{idx}.year"),
                        Value::Integer(year),
                    );
                    facts.insert(
                        format!("us.scha.charity.carryover.{idx}.category"),
                        Value::Enum(cat.to_string()),
                    );
                } else if idx == MAX_SCHA_CARRYOVER_ROWS {
                    warnings.push(ImportWarning::new(
                        WarningKind::CarryoverRowLimitExceeded,
                        format!(
                            "More than {MAX_SCHA_CARRYOVER_ROWS} charitable carryover rows exist; additional rows kept in carryover bundle only"
                        ),
                    ));
                }
                entries.push(CharitableCarryoverEntry {
                    index: idx,
                    year,
                    category: cat.to_string(),
                    amount,
                });
            }
        }
    }

    (entries, expired_2020)
}

fn extract_rental_passive_carryovers(
    graph: &Graph,
    facts: &mut BTreeMap<String, Value>,
) -> Vec<RentalPassiveCarryover> {
    let mut carryovers = Vec::new();
    for p in 0..3 {
        let cf = graph_money(
            graph,
            &format!("us.rental.property.{p}.unallowed_loss_carryforward"),
        );
        if cf > Money::ZERO {
            facts.insert(
                format!("us.rental.property.{p}.prior_unallowed_loss"),
                Value::Money(cf),
            );
            carryovers.push(RentalPassiveCarryover {
                property_index: p,
                street: graph
                    .get_value(&format!("us.rental.property.{p}.address.street"))
                    .as_str()
                    .map(ToOwned::to_owned),
                city: graph
                    .get_value(&format!("us.rental.property.{p}.address.city"))
                    .as_str()
                    .map(ToOwned::to_owned),
                state: graph
                    .get_value(&format!("us.rental.property.{p}.address.state"))
                    .as_str()
                    .map(ToOwned::to_owned),
                zip: graph
                    .get_value(&format!("us.rental.property.{p}.address.zip"))
                    .as_str()
                    .map(ToOwned::to_owned),
                unallowed_loss_carryforward: cf,
            });
        }
    }
    carryovers
}

fn format_placed_in_service_date(year: i64, month: i64, fallback_year: u32) -> String {
    let effective_year = if year > 0 {
        year
    } else {
        i64::from(fallback_year)
    };
    if (1..=12).contains(&month) {
        format!("{effective_year:04}-{month:02}")
    } else {
        format!("{effective_year:04}")
    }
}

fn get_any_money(graph: &Graph, prefixes: &[&str], suffixes: &[&str]) -> Money {
    for p in prefixes {
        for s in suffixes {
            let v = graph_money(graph, &format!("{p}.{s}"));
            if !v.is_zero() {
                return v;
            }
        }
    }
    Money::ZERO
}

fn get_any_int(graph: &Graph, prefixes: &[&str], suffixes: &[&str]) -> i64 {
    for p in prefixes {
        for s in suffixes {
            if let Some(i) = graph.get_value(&format!("{p}.{s}")).as_integer() {
                if i != 0 {
                    return i;
                }
            }
        }
    }
    0
}

fn get_any_str<'a>(graph: &'a Graph, prefixes: &[&str], suffixes: &[&str]) -> Option<&'a str> {
    for p in prefixes {
        for s in suffixes {
            if let Some(text) = graph.get_value(&format!("{p}.{s}")).as_str() {
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn get_any_display(graph: &Graph, prefixes: &[&str], suffixes: &[&str]) -> Option<String> {
    for p in prefixes {
        for s in suffixes {
            let val = graph.get_value(&format!("{p}.{s}"));
            if let Some(text) = val.to_display_string() {
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn extract_depreciable_assets(
    graph: &Graph,
    tax_year: u32,
    facts: &mut BTreeMap<String, Value>,
) -> (Vec<DepreciableAssetRollForward>, Money) {
    let mut assets = Vec::new();

    // 1. Schedule E rental property buildings & persistent identity entered on `us.rental.property.<p>`
    let mut recorded_rental_buildings: [Option<Money>; 3] = [None, None, None];
    for p in 0..3 {
        let pref = format!("us.rental.property.{p}");
        let basis = graph_money(graph, &format!("{pref}.building_basis"));
        let street_opt = graph
            .get_value(&format!("{pref}.address.street"))
            .as_str()
            .filter(|s| !s.is_empty());
        let has_active_rental = basis > Money::ZERO
            || (street_opt.is_some()
                && (!graph.get_value(&format!("{pref}.l3")).is_absent()
                    || !graph
                        .get_value(&format!("{pref}.fair_rental_days"))
                        .is_absent()
                    || !graph
                        .get_value(&format!("{pref}.unallowed_loss_carryforward"))
                        .is_absent()));

        if has_active_rental {
            for field in [
                "address.street",
                "address.city",
                "address.state",
                "address.zip",
            ] {
                if let Some(text) = graph
                    .get_value(&format!("{pref}.{field}"))
                    .as_str()
                    .filter(|s| !s.is_empty())
                {
                    facts.insert(format!("{pref}.{field}"), Value::Text(text.to_string()));
                }
            }
            if let Some(ptype) = graph
                .get_value(&format!("{pref}.property_type"))
                .as_integer()
                .filter(|v| *v > 0)
            {
                facts.insert(format!("{pref}.property_type"), Value::Integer(ptype));
            }
            for bool_field in ["is_foreign", "qjv", "active_participation"] {
                if let Some(b) = graph.get_value(&format!("{pref}.{bool_field}")).as_bool() {
                    facts.insert(format!("{pref}.{bool_field}"), Value::Bool(b));
                }
            }
        }

        if basis > Money::ZERO {
            recorded_rental_buildings[p] = Some(basis);
            let prior_input = graph_money(graph, &format!("{pref}.prior_depreciation"));
            let current_dep = graph_money(graph, &format!("{pref}.l18"));
            let accumulated = prior_input + current_dep;
            let year = graph
                .get_value(&format!("{pref}.placed_in_service_year"))
                .as_integer()
                .unwrap_or(0);
            let month = graph
                .get_value(&format!("{pref}.placed_in_service_month"))
                .as_integer()
                .unwrap_or(0);
            let is_foreign = graph
                .get_value(&format!("{pref}.is_foreign"))
                .as_bool()
                .unwrap_or(false);

            let letter = ["A", "B", "C"][p];
            let description = match street_opt {
                Some(addr) => format!("Rental property {letter} building ({addr})"),
                None => format!("Rental property {letter} building"),
            };
            let recovery_period = if is_foreign { "30 yrs" } else { "27.5 yrs" };

            facts.insert(format!("{pref}.building_basis"), Value::Money(basis));
            facts.insert(
                format!("{pref}.prior_depreciation"),
                Value::Money(accumulated),
            );
            if year > 0 {
                facts.insert(
                    format!("{pref}.placed_in_service_year"),
                    Value::Integer(year),
                );
            }
            if (1..=12).contains(&month) {
                facts.insert(
                    format!("{pref}.placed_in_service_month"),
                    Value::Integer(month),
                );
            }
            if is_foreign {
                facts.insert(format!("{pref}.is_foreign"), Value::Bool(true));
            }

            assets.push(DepreciableAssetRollForward {
                activity: pref,
                asset_key: "building".into(),
                description,
                placed_in_service_date: format_placed_in_service_date(year, month, tax_year),
                cost_basis: basis,
                recovery_period: recovery_period.into(),
                prior_depreciation_accumulated: accumulated,
                current_year_depreciation: current_dep,
            });
        }
    }

    // 2. Form 4562 per-activity assets
    let activities = [
        ("us.f4562.direct", "us.f4562"),
        ("us.f4562.schc.0", "us.f4562.biz.0"),
        ("us.f4562.schc.1", "us.f4562.biz.1"),
        ("us.f4562.schc.2", "us.f4562.biz.2"),
        ("us.f4562.sche.0", "us.f4562.rental.0"),
        ("us.f4562.sche.1", "us.f4562.rental.1"),
        ("us.f4562.sche.2", "us.f4562.rental.2"),
    ];

    let gds_lines = [
        ("l19a", "3-year GDS property", "3 yrs"),
        ("l19b", "5-year GDS property", "5 yrs"),
        ("l19c", "7-year GDS property", "7 yrs"),
        ("l19d", "10-year GDS property", "10 yrs"),
        ("l19e", "15-year GDS property", "15 yrs"),
        ("l19f", "20-year GDS property", "20 yrs"),
        ("l19g", "25-year GDS property", "25 yrs"),
        ("l19h", "50-year GDS property", "50 yrs"),
        ("l19i", "Residential rental property (27.5 yrs)", "27.5 yrs"),
        ("l19j", "Nonresidential real property (39 yrs)", "39 yrs"),
    ];

    let ads_lines = [
        ("l20a", "ADS Class life property", ""),
        ("l20b", "ADS 12-year property", "12 yrs"),
        ("l20c", "ADS 30-year residential rental", "30 yrs"),
        ("l20d", "ADS 40-year nonresidential real", "40 yrs"),
        ("l20e", "ADS 50-year property", "50 yrs"),
    ];

    let total_sec179_elected = graph_money(graph, "us.f4562.l8");
    let total_sec179_allowed = graph_money(graph, "us.f4562.l12");
    let sec179_carryover = graph_money(graph, "us.f4562.l13");

    for (act, alt) in activities {
        let prefixes = [act, alt];

        // Part I Section 179 assets
        for i in 0..4 {
            let cost_s = format!("sec179.{i}.cost");
            let item_cost_s = format!("sec179.item.{i}.cost");
            let cost = get_any_money(graph, &prefixes, &[&cost_s, &item_cost_s]);
            if cost > Money::ZERO {
                let desc_s = format!("sec179.{i}.description");
                let item_desc_s = format!("sec179.item.{i}.description");
                let description = get_any_str(graph, &prefixes, &[&desc_s, &item_desc_s])
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| format!("Section 179 property #{i}"));
                let elected = if i < 2 {
                    graph_money(graph, &format!("{act}.l6.{i}.c"))
                } else {
                    get_any_money(
                        graph,
                        &prefixes,
                        &[
                            &format!("sec179.{i}.elected_cost"),
                            &format!("sec179.item.{i}.elected_cost"),
                        ],
                    )
                };
                let current_dep = if total_sec179_elected == total_sec179_allowed {
                    elected
                } else if total_sec179_elected.is_zero() {
                    Money::ZERO
                } else {
                    elected.min(total_sec179_allowed)
                };
                assets.push(DepreciableAssetRollForward {
                    activity: act.into(),
                    asset_key: format!("sec179.{i}"),
                    description,
                    placed_in_service_date: format!("{tax_year:04}"),
                    cost_basis: cost,
                    recovery_period: "Section 179".into(),
                    prior_depreciation_accumulated: current_dep,
                    current_year_depreciation: current_dep,
                });
            }
        }

        // Part II Special depreciation allowance (Line 14)
        let l14 = graph_money(graph, &format!("{act}.l14"));
        if l14 > Money::ZERO {
            let bonus_basis = get_any_money(
                graph,
                &prefixes,
                &[
                    "l14.qualified_property_basis",
                    "bonus.eligible_basis_post_jan19",
                    "l14.bonus_acquired_post_jan19_cost",
                    "bonus.eligible_basis_pre_jan20",
                    "l14.bonus_pre_jan20_cost",
                    "l14.bonus_pre_jan20_long_prod_cost",
                ],
            );
            assets.push(DepreciableAssetRollForward {
                activity: act.into(),
                asset_key: "bonus.l14".into(),
                description: "Special depreciation allowance property (Form 4562 Line 14)".into(),
                placed_in_service_date: format!("{tax_year:04}"),
                cost_basis: if bonus_basis > Money::ZERO {
                    bonus_basis
                } else {
                    l14
                },
                recovery_period: "Bonus (Sec. 168(k))".into(),
                prior_depreciation_accumulated: l14,
                current_year_depreciation: l14,
            });
        }

        // Part III GDS assets
        for (line, default_desc, recovery) in gds_lines {
            let short_line = line.trim_start_matches('l');
            let row_slots: Vec<(String, Option<usize>)> =
                std::iter::once((format!("gds.{line}"), None))
                    .chain((0..4).map(|idx| (format!("gds.{line}.{idx}"), Some(idx))))
                    .collect();

            for (row_prefix, idx_opt) in row_slots {
                let alt_row_prefix = format!(
                    "gds.{short_line}{}",
                    idx_opt.map_or(String::new(), |i| format!(".{i}"))
                );
                let basis = get_any_money(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.basis"),
                        &format!("{alt_row_prefix}.basis"),
                    ],
                );
                if basis.is_zero() {
                    continue;
                }
                if line == "l19i"
                    && idx_opt.is_none()
                    && let Some(p_str) = act.strip_prefix("us.f4562.sche.")
                    && let Ok(p_idx) = p_str.parse::<usize>()
                    && recorded_rental_buildings.get(p_idx).copied().flatten() == Some(basis)
                {
                    continue;
                }
                let year = get_any_int(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.placed_in_service_year"),
                        &format!("{row_prefix}.year_placed_in_service"),
                        &format!("{alt_row_prefix}.placed_in_service_year"),
                        &format!("{alt_row_prefix}.year_placed_in_service"),
                    ],
                );
                let month = get_any_int(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.placed_in_service_month"),
                        &format!("{row_prefix}.month_placed_in_service"),
                        &format!("{alt_row_prefix}.placed_in_service_month"),
                        &format!("{alt_row_prefix}.month_placed_in_service"),
                    ],
                );
                let description = get_any_str(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.description"),
                        &format!("{alt_row_prefix}.description"),
                    ],
                )
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| default_desc.to_string());

                let current_dep =
                    if (line == "l19i" || line == "l19j") && idx_opt.is_some_and(|i| i < 2) {
                        graph_money(graph, &format!("{act}.{line}.{}.g", idx_opt.unwrap()))
                    } else if idx_opt.is_none() {
                        graph_money(graph, &format!("{act}.{line}.g"))
                    } else {
                        let total_basis = graph_money(graph, &format!("{act}.{line}.c"));
                        let total_dep = graph_money(graph, &format!("{act}.{line}.g"));
                        if total_basis == basis {
                            total_dep
                        } else if let Some(ratio) = basis.ratio(total_basis) {
                            total_dep.mul_rate_dollars(ratio)
                        } else {
                            Money::ZERO
                        }
                    };
                let prior_input = get_any_money(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.prior_depreciation"),
                        &format!("{alt_row_prefix}.prior_depreciation"),
                    ],
                );

                assets.push(DepreciableAssetRollForward {
                    activity: act.into(),
                    asset_key: row_prefix,
                    description,
                    placed_in_service_date: format_placed_in_service_date(year, month, tax_year),
                    cost_basis: basis,
                    recovery_period: recovery.into(),
                    prior_depreciation_accumulated: prior_input + current_dep,
                    current_year_depreciation: current_dep,
                });
            }
        }

        // Part III ADS assets
        for (line, default_desc, default_recovery) in ads_lines {
            let short_line = line.trim_start_matches('l');
            let row_slots: Vec<(String, Option<usize>)> =
                std::iter::once((format!("ads.{line}"), None))
                    .chain((0..4).map(|idx| (format!("ads.{line}.{idx}"), Some(idx))))
                    .collect();

            for (row_prefix, idx_opt) in row_slots {
                let alt_row_prefix = format!(
                    "ads.{short_line}{}",
                    idx_opt.map_or(String::new(), |i| format!(".{i}"))
                );
                let basis = get_any_money(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.basis"),
                        &format!("{alt_row_prefix}.basis"),
                    ],
                );
                if basis.is_zero() {
                    continue;
                }
                if line == "l20c"
                    && idx_opt.is_none()
                    && let Some(p_str) = act.strip_prefix("us.f4562.sche.")
                    && let Ok(p_idx) = p_str.parse::<usize>()
                    && recorded_rental_buildings.get(p_idx).copied().flatten() == Some(basis)
                {
                    continue;
                }
                let year = get_any_int(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.placed_in_service_year"),
                        &format!("{row_prefix}.year_placed_in_service"),
                        &format!("{alt_row_prefix}.placed_in_service_year"),
                    ],
                );
                let month = get_any_int(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.placed_in_service_month"),
                        &format!("{row_prefix}.month_placed_in_service"),
                        &format!("{alt_row_prefix}.placed_in_service_month"),
                    ],
                );
                let description = get_any_str(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.description"),
                        &format!("{alt_row_prefix}.description"),
                    ],
                )
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| default_desc.to_string());
                let recovery_period = if !default_recovery.is_empty() {
                    default_recovery.to_string()
                } else {
                    let rec = get_any_int(
                        graph,
                        &prefixes,
                        &[
                            &format!("{row_prefix}.recovery_period"),
                            &format!("{row_prefix}.recovery_period_years"),
                        ],
                    );
                    if rec > 0 {
                        format!("{rec} yrs")
                    } else {
                        "10 yrs".into()
                    }
                };
                let total_basis = graph_money(graph, &format!("{act}.{line}.c"));
                let total_dep = graph_money(graph, &format!("{act}.{line}.g"));
                let current_dep = if idx_opt.is_none() || total_basis == basis {
                    total_dep
                } else if let Some(ratio) = basis.ratio(total_basis) {
                    total_dep.mul_rate_dollars(ratio)
                } else {
                    Money::ZERO
                };
                let prior_input = get_any_money(
                    graph,
                    &prefixes,
                    &[
                        &format!("{row_prefix}.prior_depreciation"),
                        &format!("{alt_row_prefix}.prior_depreciation"),
                    ],
                );

                assets.push(DepreciableAssetRollForward {
                    activity: act.into(),
                    asset_key: row_prefix,
                    description,
                    placed_in_service_date: format_placed_in_service_date(year, month, tax_year),
                    cost_basis: basis,
                    recovery_period,
                    prior_depreciation_accumulated: prior_input + current_dep,
                    current_year_depreciation: current_dep,
                });
            }
        }

        // Part V Listed Property
        for v in 0..2 {
            let item_prefixes = [
                format!("listed.{v}"),
                format!("listed.item.{v}"),
                format!("listed.gt50.{v}"),
                format!("listed.le50.{v}"),
            ];
            let cost_keys: Vec<String> =
                item_prefixes.iter().map(|p| format!("{p}.cost")).collect();
            let cost_refs: Vec<&str> = cost_keys.iter().map(String::as_str).collect();
            let cost = get_any_money(graph, &prefixes, &cost_refs);
            if cost.is_zero() {
                continue;
            }
            let desc_keys: Vec<String> = item_prefixes
                .iter()
                .map(|p| format!("{p}.description"))
                .collect();
            let desc_refs: Vec<&str> = desc_keys.iter().map(String::as_str).collect();
            let description = get_any_str(graph, &prefixes, &desc_refs)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("Listed property #{v}"));
            let rec_keys: Vec<String> = item_prefixes
                .iter()
                .map(|p| format!("{p}.recovery_period"))
                .collect();
            let rec_refs: Vec<&str> = rec_keys.iter().map(String::as_str).collect();
            let rec_period = match get_any_int(graph, &prefixes, &rec_refs) {
                r if r > 0 => format!("{r} yrs"),
                _ => "5 yrs".into(),
            };
            let current_dep = graph_money(graph, &format!("{act}.l26.{v}.h"))
                + graph_money(graph, &format!("{act}.l26.{v}.i"))
                + graph_money(graph, &format!("{act}.l27.{v}.h"));
            let prior_keys: Vec<String> = item_prefixes
                .iter()
                .map(|p| format!("{p}.prior_depreciation"))
                .collect();
            let prior_refs: Vec<&str> = prior_keys.iter().map(String::as_str).collect();
            let prior_input = get_any_money(graph, &prefixes, &prior_refs);

            assets.push(DepreciableAssetRollForward {
                activity: act.into(),
                asset_key: format!("listed.{v}"),
                description,
                placed_in_service_date: format!("{tax_year:04}"),
                cost_basis: cost,
                recovery_period: rec_period,
                prior_depreciation_accumulated: prior_input + current_dep,
                current_year_depreciation: current_dep,
            });
        }

        // Part VI Amortization
        for a in 0..2 {
            let cost = graph_money(graph, &format!("{act}.l42.{a}.c"));
            if cost.is_zero() {
                continue;
            }
            let description = graph
                .get_value(&format!("{act}.l42.{a}.a"))
                .as_str()
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("Amortizable asset #{a}"));
            let start_date = graph
                .get_value(&format!("{act}.l42.{a}.b"))
                .to_display_string()
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    get_any_display(
                        graph,
                        &prefixes,
                        &[
                            &format!("amort.{a}.start_date"),
                            &format!("amort.item.{a}.start_date"),
                            &format!("amort.{a}.date_begins"),
                            &format!("amort.item.{a}.date_begins"),
                        ],
                    )
                })
                .unwrap_or_else(|| format!("{tax_year:04}"));
            let months = graph
                .get_value(&format!("{act}.l42.{a}.e"))
                .as_integer()
                .unwrap_or(0);
            let recovery_period = if months > 0 {
                format!("{months} months")
            } else {
                "Amortization".into()
            };
            let current_dep = graph_money(graph, &format!("{act}.l42.{a}.f"));

            assets.push(DepreciableAssetRollForward {
                activity: act.into(),
                asset_key: format!("amort.{a}"),
                description,
                placed_in_service_date: start_date,
                cost_basis: cost,
                recovery_period,
                prior_depreciation_accumulated: current_dep,
                current_year_depreciation: current_dep,
            });
        }

        // Part III Line 17 prior-year MACRS aggregate (if not already captured under rental building)
        let l17 = graph_money(graph, &format!("{act}.l17"));
        if l17 > Money::ZERO {
            assets.push(DepreciableAssetRollForward {
                activity: act.into(),
                asset_key: "l17.prior_year_macrs".into(),
                description: "Prior-year MACRS assets (Form 4562 Line 17)".into(),
                placed_in_service_date: format!("pre-{tax_year:04}"),
                cost_basis: Money::ZERO,
                recovery_period: "MACRS".into(),
                prior_depreciation_accumulated: l17,
                current_year_depreciation: l17,
            });
        }
    }

    (assets, sec179_carryover)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn carryover_ws_preserves_negative_taxable_income_and_splits_st_lt() {
        // Negative taxable income (-$12,600) offsets the $3,000 deduction so full $8,000 carries over
        let (st, lt) = calc_carryover_ws(m(-12_600), m(-2_000), m(-6_000), m(-8_000), m(-3_000));
        assert_eq!(st, m(2_000));
        assert_eq!(lt, m(6_000));

        // Positive taxable income absorbs short-term loss first, then long-term loss
        let (st2, lt2) = calc_carryover_ws(m(70_400), m(-4_000), m(-8_000), m(-12_000), m(-3_000));
        assert_eq!(st2, m(1_000));
        assert_eq!(lt2, m(8_000));
    }

    #[test]
    fn positive_schd_l21_and_mismatched_l16_and_l15_fallback_emit_review_warnings() {
        // Positive schd_l21 with negative schd_l16 is negated and emits CarryoverReviewRequired;
        // mismatched l16 != l7 + l15 also emits CarryoverReviewRequired;
        // missing AGI/l14 with l15 = 0 emits CarryoverReviewRequired.
        let output = ExtractOutput {
            tax_year: 2024,
            pages_total: 2,
            pages_recognised: 2,
            duplicate_pages_skipped: 0,
            per_form_page_counts: BTreeMap::from([("f1040".into(), 1), ("schd".into(), 1)]),
            values: BTreeMap::from([
                ("us.f1040.l15".into(), "0".into()),
                ("us.schd.l7".into(), "-4000".into()),
                ("us.schd.l15".into(), "-5000".into()),
                ("us.schd.l16".into(), "-10000".into()),
                ("us.schd.l21".into(), "3000".into()),
            ]),
            unmatched_amount_count: 0,
        };

        let bundle = extract_carryovers_from_extracted(2024, &output);
        let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
        assert_eq!(cap.schd_l21, m(-3_000));
        assert_eq!(cap.taxable_income, Money::ZERO);
        assert_eq!(cap.short_term_carryover, m(1_000));
        assert_eq!(cap.long_term_carryover, m(5_000));
        assert_eq!(
            bundle.facts.get("us.capital_loss.prior.schd_l21"),
            Some(&Value::Money(m(-3_000)))
        );
        let review_warnings: Vec<_> = bundle
            .warnings
            .iter()
            .filter(|w| w.kind == WarningKind::CarryoverReviewRequired)
            .collect();
        assert_eq!(review_warnings.len(), 3);
    }

    #[test]
    fn extract_carryovers_from_bytes_supports_v2_app_envelope_v2_passphrase_v1_and_json() {
        use t4a_session::{
            NewReturnRequest, SaveProtection, SetFactRequest, encrypt_with_passphrase,
        };

        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.capital_loss.prior.taxable_income",
                serde_json::json!("40000"),
            ),
            ("us.capital_loss.prior.schd_l7", serde_json::json!("0")),
            ("us.capital_loss.prior.schd_l15", serde_json::json!("-8000")),
            ("us.capital_loss.prior.schd_l16", serde_json::json!("-8000")),
            ("us.capital_loss.prior.schd_l21", serde_json::json!("-3000")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }

        // T4A_ENC_02 mode 0x01 opens without passphrase
        let app_bytes = session.save_return_bytes(None).unwrap();
        let bundle_app =
            extract_carryovers_from_bytes(&app_bytes, Some("prior.t4a"), None).unwrap();
        assert_eq!(
            bundle_app
                .capital_loss
                .as_ref()
                .unwrap()
                .long_term_carryover,
            m(5_000)
        );

        // T4A_ENC_02 mode 0x02 requires passphrase
        let pw = "prior-v2-pw";
        let pw_bytes = session.save_return_bytes(Some(pw)).unwrap();
        assert_eq!(
            extract_carryovers_from_bytes(&pw_bytes, None, None).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert_eq!(
            extract_carryovers_from_bytes(&pw_bytes, None, Some("")).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert!(matches!(
            extract_carryovers_from_bytes(&pw_bytes, None, Some("wrong")).unwrap_err(),
            ImportError::Session(_)
        ));
        let bundle_pw = extract_carryovers_from_bytes(&pw_bytes, None, Some(pw)).unwrap();
        assert_eq!(bundle_pw, bundle_app);

        // Plaintext JSON and legacy T4A_ENC_01
        let plain_bytes = session
            .save_return_bytes_with_protection(SaveProtection::PlaintextJson)
            .unwrap();
        assert_eq!(
            extract_carryovers_from_bytes(&plain_bytes, None, None).unwrap(),
            bundle_app
        );

        let v1_bytes = encrypt_with_passphrase(&plain_bytes, pw).unwrap();
        assert_eq!(
            extract_carryovers_from_bytes(&v1_bytes, None, None).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert_eq!(
            extract_carryovers_from_bytes(&v1_bytes, None, Some(pw)).unwrap(),
            bundle_app
        );
    }

    #[test]
    fn carryover_history_and_crypto_sale_roll_forward_across_tax_years() {
        use t4a_session::{AddDocumentRequest, NewReturnRequest, SetFactRequest};

        // TY2025 return:
        // - $12,000 LT loss originated in TY2024, $3,000 deducted in TY2024 -> $9,000 entering TY2025
        // - Sold crypto for $1,435.13 with $1,000.00 cost basis -> $435 ST gain (Form 8949 Box I)
        // - Offsets $435 gain + $3,000 ordinary deduction -> $5,565 LT carryover to TY2026
        let mut s25 = Session::new();
        s25.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            ("us.taxpayer.dob", serde_json::json!("1990-04-01")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("unmarried"),
            ),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            (
                "us.capital_loss.prior.taxable_income",
                serde_json::json!("85000.00"),
            ),
            ("us.capital_loss.prior.schd_l7", serde_json::json!("0.00")),
            (
                "us.capital_loss.prior.schd_l15",
                serde_json::json!("-12000.00"),
            ),
            (
                "us.capital_loss.prior.schd_l16",
                serde_json::json!("-12000.00"),
            ),
            (
                "us.capital_loss.prior.schd_l21",
                serde_json::json!("-3000.00"),
            ),
        ] {
            s25.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        // Add W-2 wages so 2025 taxable income is well above $0
        s25.add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("c".into(), "Synthetic Employer".into()),
                ("b".into(), "00-0000001".into()), // pii-ok: synthetic test EIN
                ("1".into(), "95000.00".into()),
                ("2".into(), "15000.00".into()),
            ]),
        })
        .unwrap();
        // Add crypto sale ($1,435.13 proceeds - $1,000.00 basis = $435.13 -> $435 rounded gain)
        s25.add_document(AddDocumentRequest {
            kind: "capital-sale".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("description".into(), "0.5 ETH".into()),
                ("exchange".into(), "Coinbase".into()),
                ("digital_asset".into(), "true".into()),
                ("term".into(), "short".into()),
                ("proceeds".into(), "1435.13".into()),
                ("basis".into(), "1000.00".into()),
                ("records_complete".into(), "true".into()),
                ("wash_sale_reviewed".into(), "true".into()),
            ]),
        })
        .unwrap();
        // Persist multi-year origin context on TY2025 return
        s25.set_carryover_history(Some(CarryoverHistory {
            capital_loss: Some(CapitalLossHistory {
                origin_year: Some(2024),
                original_short_term_loss: Money::ZERO,
                original_long_term_loss: m(12_000),
                notes: Some("2024 stock loss from prior prep".into()),
                prior_years: vec![CapitalLossYearRecord {
                    tax_year: 2024,
                    opening_short_term: Money::ZERO,
                    opening_long_term: Money::ZERO,
                    current_year_net_gain_or_loss: m(-12_000),
                    deducted_against_ordinary_income: m(3_000),
                    ending_short_term: Money::ZERO,
                    ending_long_term: m(9_000),
                    source: Some("manual".into()),
                }],
            }),
            charitable: Vec::new(),
            digital_assets_answer: Some(true),
            rental_assets: Vec::new(),
            mortgage_points: Vec::new(),
        }));

        assert_eq!(
            s25.graph().get_value("us.f8949.i.l2.h"),
            &Value::Money(m(435))
        );
        assert_eq!(
            s25.graph().get_value("us.schd.l14"),
            &Value::Money(m(-9_000))
        );
        assert_eq!(
            s25.graph().get_value("us.schd.l16"),
            &Value::Money(m(-8_565))
        );
        assert_eq!(
            s25.graph().get_value("us.f1040.l7a"),
            &Value::Money(m(-3_000))
        );
        assert_eq!(
            s25.graph().get_value("us.schd.ws.next_carryover.l13"),
            &Value::Money(m(5_565))
        );

        // Save TY2025 as encrypted `.t4a` and roll forward into TY2026
        let saved_2025 = s25.save_return_bytes(None).unwrap();
        let bundle =
            extract_carryovers_from_bytes(&saved_2025, Some("return-2025.t4a"), None).unwrap();
        let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
        assert_eq!(cap.short_term_carryover, Money::ZERO);
        assert_eq!(cap.long_term_carryover, m(5_565));

        let hist = bundle
            .carryover_history
            .as_ref()
            .and_then(|h| h.capital_loss.as_ref())
            .expect("rolled-forward carryover history expected");
        assert_eq!(hist.origin_year, Some(2024));
        assert_eq!(hist.original_long_term_loss, m(12_000));
        assert_eq!(
            hist.notes.as_deref(),
            Some("2024 stock loss from prior prep")
        );
        assert_eq!(hist.prior_years.len(), 2);
        assert_eq!(hist.prior_years[0].tax_year, 2024);
        assert_eq!(hist.prior_years[0].ending_long_term, m(9_000));
        assert_eq!(hist.prior_years[1].tax_year, 2025);
        assert_eq!(hist.prior_years[1].opening_long_term, m(9_000));
        assert_eq!(hist.prior_years[1].current_year_net_gain_or_loss, m(435));
        assert_eq!(
            hist.prior_years[1].deducted_against_ordinary_income,
            m(3_000)
        );
        assert_eq!(hist.prior_years[1].ending_long_term, m(5_565));

        // Load rolled-forward facts into TY2026 session and verify Schedule D Line 14 enters at -$5,565
        let mut s26 = Session::new();
        s26.new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
        s26.set_fact(SetFactRequest {
            id: "us.filing_status".into(),
            value: Some(serde_json::json!("single")),
        })
        .unwrap();
        s26.apply_facts(bundle.facts).unwrap();
        assert_eq!(
            s26.graph().get_value("us.schd.l14"),
            &Value::Money(m(-5_565))
        );
    }

    #[test]
    fn rental_depreciation_history_rolls_forward_from_ty2025_to_ty2026() {
        use t4a_session::{AddGroupInstanceRequest, NewReturnRequest, SetFactRequest};

        let mut s25 = Session::new();
        s25.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
        s25.add_group_instance(AddGroupInstanceRequest {
            group: "us.rental.property".into(),
        })
        .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.rental.property.0.address.street",
                serde_json::json!("123 Oak St"),
            ),
            ("us.rental.property.0.property_type", serde_json::json!(1)),
            (
                "us.rental.property.0.fair_rental_days",
                serde_json::json!(153),
            ),
            ("us.rental.property.0.l3", serde_json::json!("15000.00")),
            (
                "us.rental.property.0.building_basis",
                serde_json::json!("275000.00"),
            ),
            (
                "us.rental.property.0.placed_in_service_year",
                serde_json::json!(2025),
            ),
            (
                "us.rental.property.0.placed_in_service_month",
                serde_json::json!(8),
            ),
            (
                "us.f4562.sche.0.gds.l19i.basis",
                serde_json::json!("275000.00"),
            ),
            (
                "us.f4562.sche.0.gds.l19i.placed_in_service_month",
                serde_json::json!(8),
            ),
        ] {
            s25.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        s25.set_carryover_history(Some(CarryoverHistory {
            rental_assets: vec![RentalDepreciationHistory {
                property_index: 0,
                purchase_date: Some("2025-08-01".into()),
                purchase_price: m(400_000),
                land_value: m(125_000),
                capital_improvements: Money::ZERO,
                converted_from_personal: false,
                fmv_at_conversion: Money::ZERO,
                land_fmv_at_conversion: Money::ZERO,
                building_basis: m(275_000),
                placed_in_service_year: Some(2025),
                placed_in_service_month: Some(8),
                is_foreign: false,
                prior_depreciation: Money::ZERO,
                notes: Some("Closing statement recorded".into()),
            }],
            ..Default::default()
        }));

        // TY2025 Year 1 August mid-month GDS: $275,000 * 1.364% = $3,751
        assert_eq!(
            s25.graph().get_value("us.rental.property.0.l18"),
            &Value::Money(m(3_751))
        );
        assert_eq!(
            s25.graph().get_value("us.f4562.required"),
            &Value::Bool(true)
        );

        let saved_2025 = s25.save_return_bytes(None).unwrap();
        let bundle =
            extract_carryovers_from_bytes(&saved_2025, Some("rental-2025.t4a"), None).unwrap();

        // Building should appear once (no duplicate from f4562 gds.l19i)
        let buildings: Vec<_> = bundle
            .depreciable_assets
            .iter()
            .filter(|a| a.cost_basis == m(275_000))
            .collect();
        assert_eq!(buildings.len(), 1);
        assert_eq!(buildings[0].current_year_depreciation, m(3_751));
        assert_eq!(buildings[0].prior_depreciation_accumulated, m(3_751));

        // Year-1 Form 4562 facts must NOT be rolled forward into TY2026
        assert!(!bundle.facts.contains_key("us.f4562.sche.0.gds.l19i.basis"));
        assert_eq!(
            bundle.facts.get("us.rental.property.0.address.street"),
            Some(&Value::Text("123 Oak St".into()))
        );
        assert_eq!(
            bundle.facts.get("us.rental.property.0.building_basis"),
            Some(&Value::Money(m(275_000)))
        );
        assert_eq!(
            bundle.facts.get("us.rental.property.0.prior_depreciation"),
            Some(&Value::Money(m(3_751)))
        );

        let rolled_assets = &bundle
            .carryover_history
            .as_ref()
            .expect("carryover history expected")
            .rental_assets;
        assert_eq!(rolled_assets.len(), 1);
        assert_eq!(
            rolled_assets[0].purchase_date.as_deref(),
            Some("2025-08-01")
        );
        assert_eq!(rolled_assets[0].purchase_price, m(400_000));
        assert_eq!(rolled_assets[0].land_value, m(125_000));
        assert_eq!(rolled_assets[0].building_basis, m(275_000));
        assert_eq!(rolled_assets[0].prior_depreciation, m(3_751));
        assert_eq!(
            rolled_assets[0].notes.as_deref(),
            Some("Closing statement recorded")
        );

        // Apply rolled-forward facts into a fresh TY2026 return
        let mut s26 = Session::new();
        s26.new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
        s26.set_fact(SetFactRequest {
            id: "us.filing_status".into(),
            value: Some(serde_json::json!("single")),
        })
        .unwrap();
        s26.apply_facts(bundle.facts).unwrap();

        // TY2026 full-year 27.5-yr GDS: $275,000 * 2 / 55 = $10,000, Form 4562 NOT required
        assert_eq!(
            s26.graph().get_value("us.rental.property.0.l18"),
            &Value::Money(m(10_000))
        );
        assert_eq!(
            s26.graph().get_value("us.f4562.required"),
            &Value::Bool(false)
        );
    }

    #[test]
    fn rolls_forward_active_refinance_points_and_skips_ended_schedule() {
        use t4a_session::{NewReturnRequest, SetFactRequest};
        let mut s25 = Session::new();
        s25.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.scha.mortgage.points.0.paid",
                serde_json::json!("3600.00"),
            ),
            (
                "us.scha.mortgage.points.0.is_reported",
                serde_json::json!(false),
            ),
            (
                "us.scha.mortgage.points.0.is_eligible",
                serde_json::json!(true),
            ),
            (
                "us.scha.mortgage.points.0.has_ended",
                serde_json::json!(false),
            ),
            (
                "us.scha.mortgage.points.0.is_same_lender_refinance",
                serde_json::json!(false),
            ),
            (
                "us.scha.mortgage.points.0.eligible_immediate_share",
                serde_json::json!("0.00"),
            ),
            (
                "us.scha.mortgage.points.0.previously_deducted",
                serde_json::json!("0.00"),
            ),
            (
                "us.scha.mortgage.points.0.term_months",
                serde_json::json!(360),
            ),
            (
                "us.scha.mortgage.points.0.payments_this_year",
                serde_json::json!(12),
            ),
            // Schedule 1: ended / paid off -> must NOT roll forward
            (
                "us.scha.mortgage.points.1.paid",
                serde_json::json!("1800.00"),
            ),
            (
                "us.scha.mortgage.points.1.is_reported",
                serde_json::json!(false),
            ),
            (
                "us.scha.mortgage.points.1.is_eligible",
                serde_json::json!(true),
            ),
            (
                "us.scha.mortgage.points.1.has_ended",
                serde_json::json!(true),
            ),
            (
                "us.scha.mortgage.points.1.is_same_lender_refinance",
                serde_json::json!(false),
            ),
            (
                "us.scha.mortgage.points.1.previously_deducted",
                serde_json::json!("300.00"),
            ),
        ] {
            s25.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        s25.set_carryover_history(Some(CarryoverHistory {
            mortgage_points: vec![MortgagePointsHistory {
                points_index: 0,
                label: Some("2020 Refinance".into()),
                loan_type: "refinance".into(),
                points_date: Some("2020-07-01".into()),
                points_paid: m(3_600),
                is_reported: false,
                term_months: 360,
                eligible_immediate_share: Money::ZERO,
                previously_deducted: Money::ZERO,
                payments_this_year: 12,
                has_ended: false,
                is_same_lender_refinance: false,
                notes: Some("Synthetic refi".into()),
            }],
            ..Default::default()
        }));

        let bundle = extract_carryovers_from_session(&s25);
        assert_eq!(
            bundle.facts.get("us.scha.mortgage.points.0.paid"),
            Some(&Value::Money(m(3_600)))
        );
        assert_eq!(
            bundle.facts.get("us.scha.mortgage.points.0.is_reported"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            bundle
                .facts
                .get("us.scha.mortgage.points.0.previously_deducted"),
            Some(&Value::Money(m(120)))
        );
        assert_eq!(
            bundle
                .facts
                .get("us.scha.mortgage.points.0.payments_this_year"),
            Some(&Value::Integer(12))
        );
        assert!(!bundle.facts.contains_key("us.scha.mortgage.points.1.paid"));
        let rolled = &bundle
            .carryover_history
            .as_ref()
            .expect("carryover_history")
            .mortgage_points;
        assert_eq!(rolled.len(), 1);
        assert_eq!(rolled[0].label.as_deref(), Some("2020 Refinance"));
        assert_eq!(rolled[0].previously_deducted, m(120));
        assert!(!rolled[0].is_reported);
        assert_eq!(rolled[0].eligible_immediate_share, Money::ZERO);
    }

    #[test]
    fn ca_capital_loss_carryover_rolls_forward_equal_and_divergent() {
        // Case 1: equal federal and CA carryover -> same_as_federal = true
        let mut s_eq = Session::new();
        s_eq.new_return(t4a_session::NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
        for (id, v) in [
            ("us.filing_status", serde_json::json!("mfj")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("married"),
            ),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("us.w2.0.box1", serde_json::json!("100000.00")),
            ("us.w2.0.box15", serde_json::json!("CA")),
            ("us.capital_sales.0.proceeds", serde_json::json!("2000.00")),
            ("us.capital_sales.0.basis", serde_json::json!("13000.00")),
            ("us.capital_sales.0.term", serde_json::json!("long")),
            (
                "us.capital_sales.0.records_complete",
                serde_json::json!(true),
            ),
            (
                "us.capital_sales.0.wash_sale_reviewed",
                serde_json::json!(true),
            ),
        ] {
            s_eq.set_fact(t4a_session::SetFactRequest {
                id: id.into(),
                value: Some(v),
            })
            .unwrap();
        }
        let b_eq = extract_carryovers_from_session(&s_eq);
        assert_eq!(
            b_eq.facts.get("ca.capital_loss.same_as_federal"),
            Some(&Value::Bool(true))
        );
        assert!(!b_eq.facts.contains_key("ca.capital_loss.prior.schd_l8"));

        // Case 2: CA HSA capital gain shrinks CA carryover -> same_as_federal = false + 4 lines
        s_eq.set_fact(t4a_session::SetFactRequest {
            id: "ca.hsa.capital_gain".into(),
            value: Some(serde_json::json!("2500.00")),
        })
        .unwrap();
        let b_diff = extract_carryovers_from_session(&s_eq);
        assert_eq!(
            b_diff.facts.get("ca.capital_loss.same_as_federal"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            b_diff.facts.get("ca.capital_loss.prior.schd_l8"),
            Some(&Value::Money(m(-8_500)))
        );
        assert_eq!(
            b_diff.facts.get("ca.capital_loss.prior.schd_l11"),
            Some(&Value::Money(m(-3_000)))
        );
        assert!(b_diff.facts.contains_key("ca.capital_loss.prior.agi"));
        assert!(b_diff.facts.contains_key("ca.capital_loss.prior.deduction"));
    }
}
