//! Staged AI intake payload, schema definition, deterministic validation, and application to
//! [`t4a_session::Session`].
//!
//! No tax calculations happen here. Every monetary string is parsed through
//! [`t4a_import::parse_money`] using exact integer cents, every fact ID is checked against
//! [`t4a_model::InterviewRegistry::is_known_fact`] (rejecting derived lines and unknown keys),
//! and any raw SSN pattern is stripped with a warning.

use std::collections::BTreeMap;

use regex::Regex;
use serde::{Deserialize, Serialize};
use t4a_graph::{Date, Value};
use t4a_import::{ImportWarning, WarningKind, parse_money};
use t4a_model::QuestionKind;
use t4a_session::{AddDocumentRequest, AddGroupInstanceRequest, Session, Summary};

use crate::AgentError;
use crate::privacy::SSN_REDACTED;

pub const STAGED_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    STAGED_SCHEMA_VERSION
}

fn default_owner() -> String {
    "taxpayer".to_string()
}

/// Reviewable draft extraction produced by an AI provider or `t4a intake stage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedIntake {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub tax_year: u32,
    pub source_provider: String,
    #[serde(default)]
    pub documents: Vec<StagedDocument>,
    #[serde(default)]
    pub facts: BTreeMap<String, String>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<ImportWarning>,
}

/// Candidate source tax document inside [`StagedIntake`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedDocument {
    pub kind: String,
    #[serde(default = "default_owner")]
    pub owner: String,
    #[serde(default)]
    pub boxes: BTreeMap<String, String>,
    #[serde(default)]
    pub confidence_notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub severity: IssueSeverity,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RejectedDocument {
    pub index: usize,
    pub kind: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RejectedFact {
    pub id: String,
    pub value: String,
    pub reason: String,
}

/// Confidence level for a detected duplicate document match during staged intake validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DuplicateConfidence {
    Exact,
    Possible,
}

/// Describes a staged document that appears to duplicate an existing return document (or an
/// earlier entry in the same draft batch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateDocumentMatch {
    pub staged_index: usize,
    pub existing_doc_id: String,
    pub existing_label: String,
    pub confidence: DuplicateConfidence,
    pub reason: String,
}

/// Full validation result returned before human approval or return mutation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub sanitized: StagedIntake,
    pub accepted_documents: Vec<StagedDocument>,
    pub rejected_documents: Vec<RejectedDocument>,
    pub accepted_facts: BTreeMap<String, Value>,
    pub rejected_facts: Vec<RejectedFact>,
    pub warnings: Vec<ImportWarning>,
    pub issues: Vec<ValidationIssue>,
    #[serde(default)]
    pub duplicates: Vec<DuplicateDocumentMatch>,
}

/// Result returned by [`apply_staged_intake`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyIntakeResult {
    pub documents_added: usize,
    pub facts_applied: usize,
    pub warnings: Vec<ImportWarning>,
    pub summary: Summary,
}

/// Strict JSON Schema for [`StagedIntake`] covering W-2, 1099-INT/DIV/NEC/MISC/R/G/SA/K,
/// SSA-1099, 5498-SA, 1098/1098-E/1098-T, W-2G, 1099-B, K-1, and 1095-A facts.
pub fn intake_json_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["schema_version", "tax_year", "source_provider", "documents", "facts"],
        "properties": {
            "schema_version": {
                "type": "integer",
                "enum": [1],
                "description": "Schema version; must be 1."
            },
            "tax_year": {
                "type": "integer",
                "minimum": 2024,
                "maximum": 2030,
                "description": "Four-digit tax year printed on the document (e.g. 2025 or 2026)."
            },
            "source_provider": {
                "type": "string",
                "description": "Identifier of the AI provider or tool that produced this draft."
            },
            "documents": {
                "type": "array",
                "description": "Extracted W-2, 1099, 1098, 5498-SA, SSA-1099, and W-2G source documents with box keys matching IRS box numbers (never include raw SSNs).",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["kind", "owner", "boxes"],
                    "properties": {
                        "kind": {
                            "type": "string",
                            "enum": [
                                "w2",
                                "1099-int",
                                "1099-div",
                                "1099-b",
                                "1099-nec",
                                "1099-misc",
                                "1099-r",
                                "1099-g",
                                "ssa-1099",
                                "1098",
                                "1098-e",
                                "1098-t",
                                "1099-sa",
                                "5498-sa",
                                "1099-k",
                                "w2g"
                            ]
                        },
                        "owner": {
                            "type": "string",
                            "enum": ["taxpayer", "spouse", "joint"]
                        },
                        "boxes": {
                            "type": "object",
                            "description": "Map of IRS box key to string value. Monetary values as plain decimals like '1234.56', booleans as 'true'/'false'. For W-2 use keys 'b', 'c', '1'..'11', '12a.code'/'12a.amount'..'12d.code'/'12d.amount' (and '12.4.code'/'12.4.amount', etc. for >4 Box 12 items), '13.retirement', '13.statutory', '13.sick_pay', '14' (or '14.0.label'/'14.0.amount'), '15', '16'..'20'. For 1099-B use keys 'payer', 'entry_mode' ('individual' or 'summary'), '1a' (description of property, e.g. '100 sh AAPL'), '1b' (date acquired as YYYY-MM-DD or 'Various'), '1c' (date sold/disposed as YYYY-MM-DD), '1d' (proceeds), '1e' (IRS-reported cost basis for COVERED securities only; omit for noncovered securities), 'correct_basis' (informational or substantiated cost basis for noncovered securities where basis is NOT reported to IRS, or adjusted basis), '1f' (accrued market discount), '1g' (wash sale loss disallowed), '2' ('short' or 'long'), '4' (federal tax withheld), '5' ('true' if noncovered), '12' ('true' if basis reported to IRS), '16' (state tax withheld). For other 1099/1098 use printed box numbers (e.g. '1', '1a', '1b', '2', 'payer').",
                            "additionalProperties": { "type": "string" }
                        },
                        "confidence_notes": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    }
                }
            },
            "facts": {
                "type": "object",
                "description": "Optional known input facts (for example us.1099-b.<n>.box1d/box1e/box2, us.k1.<n>.entity_type/ordinary_income/guaranteed_payments/se_earnings, us.1095a.<n>.annual.a/b/c or m01..m12, us.person.<n>.*). Computed lines are forbidden.",
                "additionalProperties": { "type": "string" }
            },
            "notes": {
                "type": "array",
                "items": { "type": "string" }
            }
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxValueType {
    Money,
    Text,
    Bool,
    Code,
    Date,
    Count,
}

fn ssn_pattern() -> Regex {
    Regex::new(r"\b\d{3}-\d{2}-\d{4}\b").expect("valid SSN regex")
}

fn redact_ssn_in_str(input: &str, ssn_re: &Regex) -> (String, bool) {
    if ssn_re.is_match(input) {
        (ssn_re.replace_all(input, SSN_REDACTED).into_owned(), true)
    } else {
        (input.to_string(), false)
    }
}

fn canonicalize_doc_box_key(kind: &str, raw_key: &str) -> String {
    let trimmed = raw_key.trim();
    let lower = trimmed.to_ascii_lowercase();
    let stripped = if let Some(rest) = lower.strip_prefix("box") {
        let rest = rest.trim_start_matches([' ', '_', '-', '.']);
        if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            rest
        } else {
            lower.as_str()
        }
    } else {
        lower.as_str()
    };

    if kind == "w2" {
        if let Some(rest) = stripped.strip_prefix("12.")
            && let Some((idx_str, suffix)) = rest.split_once('.')
            && let Ok(idx) = idx_str.parse::<usize>()
            && matches!(suffix, "code" | "amount" | "year")
        {
            const FIXED: [&str; 4] = ["a", "b", "c", "d"];
            if let Some(letter) = FIXED.get(idx) {
                return format!("12{letter}.{suffix}");
            }
            return format!("12.{idx}.{suffix}");
        }
        if let Some(rest) = stripped.strip_prefix("12")
            && let Some((letter, suffix)) = rest.split_once('.')
            && letter.len() == 1
            && matches!(suffix, "code" | "amount" | "year")
        {
            let ch = letter.as_bytes()[0];
            if (b'e'..=b'z').contains(&ch) {
                let idx = 4 + (ch - b'e') as usize;
                return format!("12.{idx}.{suffix}");
            }
        }
        return match stripped {
            "13.retirement_plan" | "13_retirement_plan" | "13.retirementplan"
            | "13.retirement-plan" | "retirement_plan" => "13.retirement".to_string(),
            "13.statutory_employee"
            | "13_statutory_employee"
            | "13.statutoryemployee"
            | "13.statutory-employee"
            | "statutory_employee" => "13.statutory".to_string(),
            "13.third_party_sick_pay"
            | "13_third_party_sick_pay"
            | "13.thirdpartysickpay"
            | "13.third-party-sick-pay"
            | "13.sickpay"
            | "third_party_sick_pay" => "13.sick_pay".to_string(),
            other => other.to_string(),
        };
    }

    if kind == "1099-b" {
        if let Some((idx, inner)) = t4a_model::document::parse_1099b_line_key(stripped) {
            let canon_inner = canonicalize_doc_box_key("1099-b", inner);
            return format!("lines.{idx}.{canon_inner}");
        }
        if let Some(rest) = stripped.strip_prefix("line.")
            && let Some((idx_str, inner)) = rest.split_once('.')
            && !idx_str.is_empty()
            && idx_str.chars().all(|c| c.is_ascii_digit())
            && !inner.is_empty()
        {
            let canon_inner = canonicalize_doc_box_key("1099-b", inner);
            return format!("lines.{idx_str}.{canon_inner}");
        }
        return match stripped {
            "description"
            | "property_description"
            | "description_of_property"
            | "security"
            | "asset_description"
            | "box1a_description" => "1a".to_string(),
            "date_acquired" | "acquired_date" | "date_of_acquisition" | "box1b_date_acquired" => {
                "1b".to_string()
            }
            "date_sold"
            | "date_sold_or_disposed"
            | "sold_date"
            | "disposition_date"
            | "box1c_date_sold" => "1c".to_string(),
            "entry_mode" | "mode" | "reporting_mode" => "entry_mode".to_string(),
            "proceeds" | "box1d_proceeds" => "1d".to_string(),
            "cost_basis" | "basis" | "box1e_basis" => "1e".to_string(),
            "correct_basis"
            | "corrected_basis"
            | "informational_basis"
            | "unreported_basis"
            | "noncovered_basis"
            | "substantiated_basis"
            | "adjusted_basis" => "correct_basis".to_string(),
            "accrued_market_discount" => "1f".to_string(),
            "wash_sale" | "wash_sale_loss_disallowed" | "box1g_wash_sale" => "1g".to_string(),
            "term" | "holding_period" | "box2_term" => "2".to_string(),
            "federal_tax_withheld" | "box4_withholding" => "4".to_string(),
            "noncovered" | "noncovered_security" | "box5_noncovered" => "5".to_string(),
            "basis_reported" | "basis_reported_to_irs" | "covered" | "box12_basis_reported" => {
                "12".to_string()
            }
            "state_tax_withheld" => "16".to_string(),
            other => other.to_string(),
        };
    }

    if kind == "1099-r" {
        return match stripped {
            "2b.not_determined"
            | "2b_not_determined"
            | "2b.taxable_amount_not_determined"
            | "2b_taxable_not_determined"
            | "2b_taxable_amount_not_determined"
            | "taxable_not_determined"
            | "taxable_amount_not_determined"
            | "box2b_not_determined"
            | "box2b_taxable_not_determined" => "2b.taxable_not_determined".to_string(),
            "2b.total"
            | "2b_total"
            | "2b_total_distribution"
            | "total_distribution"
            | "box2b_total_distribution" => "2b.total_distribution".to_string(),
            "7.ira"
            | "7.ira_sep"
            | "7_ira_sep_simple"
            | "ira_sep_simple"
            | "box7_ira_sep_simple" => "7.ira_sep_simple".to_string(),
            "12.fatca" | "12_fatca" | "fatca" | "fatca_filing_requirement" => "12".to_string(),
            "gross_distribution" | "box1_gross" => "1".to_string(),
            "taxable_amount" | "box2a_taxable" => "2a".to_string(),
            "federal_tax_withheld" | "box4_withholding" => "4".to_string(),
            "distribution_code" | "box7_code" => "7".to_string(),
            "state_tax_withheld" | "box14_state_withholding" => "14".to_string(),
            "state_distribution" | "box16_state_distribution" => "16".to_string(),
            other => other.to_string(),
        };
    }

    if kind == "5498-sa" {
        return match stripped {
            "hsa" | "6_hsa" | "account_hsa" => "6.hsa".to_string(),
            "archer_msa" | "6_archer_msa" => "6.archer_msa".to_string(),
            "ma_msa" | "6_ma_msa" | "medicare_advantage_msa" => "6.ma_msa".to_string(),
            "fmv" | "fair_market_value" => "5".to_string(),
            "account_type" => "6".to_string(),
            other => other.to_string(),
        };
    }

    if kind == "1099-sa" {
        return match stripped {
            "hsa" | "5_hsa" | "account_hsa" => "5.hsa".to_string(),
            "archer_msa" | "5_archer_msa" => "5.archer_msa".to_string(),
            "ma_msa" | "5_ma_msa" | "medicare_advantage_msa" => "5.ma_msa".to_string(),
            "account_type" => "5".to_string(),
            other => other.to_string(),
        };
    }

    stripped.to_string()
}

/// Splits a labeled W-2 Box 14 string such as `"VPDI 4491.46"` or `"CA SDI: $1,601.60"`
/// into `(label, Some(normalized_amount))`, or `(label, None)` if no trailing amount is present.
fn split_w2_box14_text(raw: &str) -> (String, Option<String>) {
    let trimmed = raw.trim();
    if let Some((idx, last_tok)) = trimmed.split_whitespace().enumerate().last()
        && idx > 0
        && let Ok(money) = parse_money(last_tok)
    {
        let prefix = trimmed[..trimmed.len() - last_tok.len()]
            .trim()
            .trim_end_matches([':', '-', '='])
            .trim();
        if !prefix.is_empty() {
            return (prefix.to_string(), Some(money.to_string()));
        }
    }
    (trimmed.to_string(), None)
}

fn classify_doc_box(kind: &str, box_key: &str) -> Option<BoxValueType> {
    match kind {
        "w2" => match box_key {
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "10" | "11" | "12a.amount"
            | "12b.amount" | "12c.amount" | "12d.amount" | "14" | "16" | "17" | "18" | "19" => {
                Some(BoxValueType::Money)
            }
            "13.retirement" | "13.sick_pay" | "13.statutory" => Some(BoxValueType::Bool),
            "12a.year" | "12b.year" | "12c.year" | "12d.year" => Some(BoxValueType::Count),
            "12a.code" | "12b.code" | "12c.code" | "12d.code" | "15" | "15.state" => {
                Some(BoxValueType::Code)
            }
            "b" | "c" | "9" | "20" | "payer" => Some(BoxValueType::Text),
            other => {
                if let Some(rest) = other.strip_prefix("12.")
                    && let Some((idx_str, suffix)) = rest.split_once('.')
                    && !idx_str.is_empty()
                    && idx_str.chars().all(|c| c.is_ascii_digit())
                {
                    return match suffix {
                        "amount" => Some(BoxValueType::Money),
                        "code" => Some(BoxValueType::Code),
                        "year" => Some(BoxValueType::Count),
                        _ => None,
                    };
                }
                if let Some(rest) = other.strip_prefix("14.") {
                    if let Some(seg) = rest.strip_suffix(".label")
                        && !seg.is_empty()
                    {
                        return Some(BoxValueType::Text);
                    }
                    if let Some(seg) = rest.strip_suffix(".amount")
                        && !seg.is_empty()
                    {
                        return Some(BoxValueType::Money);
                    }
                }
                None
            }
        },
        "1099-int" => match box_key {
            "1"
            | "2"
            | "3"
            | "4"
            | "5"
            | "6"
            | "8"
            | "9"
            | "10"
            | "11"
            | "12"
            | "13"
            | "17"
            | "foreign_tax.refundable_excess"
            | "foreign_tax.related_payment_tax" => Some(BoxValueType::Money),
            "has_fatca_filing_requirement" | "foreign_tax.is_eligible" => Some(BoxValueType::Bool),
            "7" | "14" | "15" | "16" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-div" => match box_key {
            "1a"
            | "1b"
            | "2a"
            | "2b"
            | "2c"
            | "2d"
            | "2e"
            | "2f"
            | "3"
            | "4"
            | "5"
            | "6"
            | "7"
            | "9"
            | "10"
            | "12"
            | "13"
            | "16"
            | "foreign_tax.refundable_excess"
            | "foreign_tax.related_payment_tax" => Some(BoxValueType::Money),
            "11" | "foreign_tax.is_eligible" => Some(BoxValueType::Bool),
            "8" | "14" | "15" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-b" => {
            let inner = t4a_model::document::parse_1099b_line_key(box_key)
                .map(|(_, k)| k)
                .unwrap_or(box_key);
            match inner {
                "1d" | "1e" | "correct_basis" | "1f" | "1g" | "4" | "16" => {
                    Some(BoxValueType::Money)
                }
                "3.collectibles" | "3.qof" | "5" | "7" | "12" => Some(BoxValueType::Bool),
                "2" | "entry_mode" => Some(BoxValueType::Code),
                "1a" | "1b" | "1c" | "14" | "15" | "payer" => Some(BoxValueType::Text),
                _ => None,
            }
        }
        "1099-nec" => match box_key {
            "1" | "4" | "5" | "7" => Some(BoxValueType::Money),
            "2" => Some(BoxValueType::Bool),
            "6" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-misc" => match box_key {
            "1" | "2" | "3" | "4" | "5" | "6" | "8" | "10" | "12" | "14" | "15" | "16" | "18" => {
                Some(BoxValueType::Money)
            }
            "7" | "13" => Some(BoxValueType::Bool),
            "17" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-r" => match box_key {
            "1" | "2a" | "3" | "4" | "5" | "6" | "8.amount" | "8.percent" | "9a" | "9b" | "10"
            | "14" | "16" | "17" | "19" => Some(BoxValueType::Money),
            "2b.taxable_not_determined"
            | "2b.total_distribution"
            | "7.ira_sep_simple"
            | "12"
            | "has_qcd"
            | "is_conversion"
            | "is_inherited"
            | "is_roth" => Some(BoxValueType::Bool),
            "11" => Some(BoxValueType::Count),
            "13" => Some(BoxValueType::Date),
            "7" => Some(BoxValueType::Code),
            "15" | "18" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-g" => match box_key {
            "1" | "2" | "4" | "5" | "6" | "7" | "9" | "11" | "interest" => {
                Some(BoxValueType::Money)
            }
            "3" => Some(BoxValueType::Count),
            "8" | "has_contribution_adjustment" | "is_identity_theft" => Some(BoxValueType::Bool),
            "10a" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "ssa-1099" => match box_key {
            "3" | "4" | "5" | "6" => Some(BoxValueType::Money),
            "has_prior_year_lump_sum" => Some(BoxValueType::Bool),
            "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1098" => match box_key {
            "1" | "2" | "4" | "5" | "6" => Some(BoxValueType::Money),
            "3" | "11" => Some(BoxValueType::Date),
            "7" => Some(BoxValueType::Bool),
            "9" => Some(BoxValueType::Count),
            "10" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1098-e" => match box_key {
            "1" => Some(BoxValueType::Money),
            "2" => Some(BoxValueType::Bool),
            "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1098-t" => match box_key {
            "1" | "4" | "5" | "6" => Some(BoxValueType::Money),
            "7" | "8" | "9" => Some(BoxValueType::Bool),
            "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-sa" => match box_key {
            "1" | "2" | "4" | "qualified_medical_expenses" => Some(BoxValueType::Money),
            "5.hsa" | "5.archer_msa" | "5.ma_msa" => Some(BoxValueType::Bool),
            "3" | "5" => Some(BoxValueType::Code),
            "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "5498-sa" => match box_key {
            "1" | "2" | "3" | "4" | "5" => Some(BoxValueType::Money),
            "6.hsa" | "6.archer_msa" | "6.ma_msa" => Some(BoxValueType::Bool),
            "6" => Some(BoxValueType::Code),
            "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "1099-k" => match box_key {
            "1a" | "1b" | "1c" | "1d" | "4" | "5a" | "5b" | "5c" | "5d" | "5e" | "5f" | "5g"
            | "5h" | "5i" | "5j" | "5k" | "5l" | "8" => Some(BoxValueType::Money),
            "3" => Some(BoxValueType::Count),
            "2" | "6" | "7" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        "w2g" => match box_key {
            "1" | "4" | "15" => Some(BoxValueType::Money),
            "2" => Some(BoxValueType::Date),
            "3" | "13" | "14" | "payer" => Some(BoxValueType::Text),
            _ => None,
        },
        _ => None,
    }
}

/// Normalizes state-code boxes (such as Form 1099-R Box 15 `State/Payer's state no.`) so a
/// leading 2-letter US state abbreviation — even when followed by a payer state ID like
/// `"CA / 123-4567"` or `"ca 99-12345"` — is stored as the uppercase 2-letter code (`"CA"`)
/// expected by state withholding rules.
fn normalize_state_code_box(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic() {
        let is_delimited = bytes.len() == 2
            || matches!(
                bytes[2],
                b' ' | b'\t' | b'/' | b'-' | b':' | b',' | b'(' | b'\\'
            );
        if is_delimited {
            return trimmed[..2].to_ascii_uppercase();
        }
    }
    trimmed.to_string()
}

fn validate_box_value(box_type: BoxValueType, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    match box_type {
        BoxValueType::Money => {
            let money =
                parse_money(trimmed).map_err(|e| format!("invalid monetary amount: {e}"))?;
            Ok(money.to_string())
        }
        BoxValueType::Bool => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "false" => Ok(trimmed.to_ascii_lowercase()),
            _ => Err(format!("expected 'true' or 'false', got {trimmed:?}")),
        },
        BoxValueType::Date => {
            let date: Date =
                t4a_model::document::parse_us_or_iso_date(trimmed).ok_or_else(|| {
                    format!("invalid date (expected YYYY-MM-DD or MM/DD/YYYY): {trimmed:?}")
                })?;
            Ok(date.to_string())
        }
        BoxValueType::Count => {
            let n: i64 = trimmed
                .parse()
                .map_err(|_| format!("expected whole number, got {trimmed:?}"))?;
            Ok(n.to_string())
        }
        BoxValueType::Code | BoxValueType::Text => Ok(trimmed.to_string()),
    }
}

fn question_kind_for_fact(session: &Session, fact_id: &str) -> Option<QuestionKind> {
    for q in session.interview_registry().questions() {
        if q.fact == fact_id
            || (q.fact.contains('*') && t4a_graph::matches_pattern(&q.fact, fact_id))
        {
            return Some(q.kind);
        }
    }
    None
}

fn is_1099b_money_field(fact_id: &str) -> bool {
    if !fact_id.starts_with("us.1099-b.") {
        return false;
    }
    matches!(
        fact_id.rsplit('.').next(),
        Some("box1d" | "box1e" | "box1f" | "box1g" | "box4" | "box17")
    )
}

fn parse_fact_value(session: &Session, fact_id: &str, raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("fact value cannot be empty".into());
    }

    if fact_id.starts_with("id.") && !session.graph().reads(fact_id) {
        return Ok(Value::Text(trimmed.to_string()));
    }

    if let Some(kind) = question_kind_for_fact(session, fact_id) {
        return match kind {
            QuestionKind::Money => parse_money(trimmed)
                .map(Value::Money)
                .map_err(|e| format!("invalid money value for {fact_id}: {e}")),
            QuestionKind::Bool => match trimmed.to_ascii_lowercase().as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                _ => Err(format!("expected boolean 'true'/'false' for {fact_id}")),
            },
            QuestionKind::Date => trimmed
                .parse::<Date>()
                .map(Value::Date)
                .map_err(|e| format!("invalid date for {fact_id}: {e}")),
            QuestionKind::Count => {
                let n = trimmed
                    .parse::<i64>()
                    .map_err(|_| format!("expected integer count for {fact_id}"))?;
                let val = Value::Integer(n);
                session
                    .interview_registry()
                    .validate_fact_value(fact_id, &val)?;
                Ok(val)
            }
            QuestionKind::Choice => Ok(Value::Enum(trimmed.to_string())),
            QuestionKind::Text | QuestionKind::Document => Ok(Value::Text(trimmed.to_string())),
        };
    }

    if is_1099b_money_field(fact_id) {
        return parse_money(trimmed)
            .map(Value::Money)
            .map_err(|e| format!("invalid money value for {fact_id}: {e}"));
    }

    if matches!(fact_id.rsplit('.').next(), Some("entity_type" | "state")) {
        return Ok(Value::Enum(trimmed.to_string()));
    }

    if trimmed.eq_ignore_ascii_case("true") {
        return Ok(Value::Bool(true));
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Ok(Value::Bool(false));
    }
    if trimmed.len() == 10
        && trimmed.chars().nth(4) == Some('-')
        && trimmed.chars().nth(7) == Some('-')
        && let Ok(date) = trimmed.parse::<Date>()
    {
        return Ok(Value::Date(date));
    }
    if let Ok(money) = parse_money(trimmed) {
        return Ok(Value::Money(money));
    }
    Ok(Value::Enum(trimmed.to_string()))
}

/// Validates a [`StagedIntake`] against an active [`Session`] without mutating the return.
pub fn validate_staged_intake(intake: &StagedIntake, session: &Session) -> ValidationReport {
    let ssn_re = ssn_pattern();
    let mut warnings = intake.warnings.clone();
    let mut issues = Vec::new();
    let mut ssn_stripped_fields = Vec::new();

    if intake.schema_version != STAGED_SCHEMA_VERSION {
        issues.push(ValidationIssue {
            severity: IssueSeverity::Error,
            field: "schema_version".into(),
            message: format!(
                "unsupported staged intake schema_version {} (expected {STAGED_SCHEMA_VERSION})",
                intake.schema_version
            ),
        });
    }

    let expected_year = session.handle().tax_year;
    if intake.tax_year != expected_year {
        issues.push(ValidationIssue {
            severity: IssueSeverity::Error,
            field: "tax_year".into(),
            message: format!(
                "staged intake tax_year {} does not match active return tax year {expected_year}",
                intake.tax_year
            ),
        });
    }

    let (source_provider, sp_hit) = redact_ssn_in_str(&intake.source_provider, &ssn_re);
    if sp_hit {
        ssn_stripped_fields.push("source_provider".to_string());
    }

    let mut sanitized_notes = Vec::with_capacity(intake.notes.len());
    for (idx, note) in intake.notes.iter().enumerate() {
        let (clean, hit) = redact_ssn_in_str(note, &ssn_re);
        if hit {
            ssn_stripped_fields.push(format!("notes[{idx}]"));
        }
        sanitized_notes.push(clean);
    }

    let mut accepted_documents = Vec::new();
    let mut rejected_documents = Vec::new();
    let mut sanitized_docs = Vec::with_capacity(intake.documents.len());

    for (doc_idx, doc) in intake.documents.iter().enumerate() {
        let kind = doc.kind.trim().to_ascii_lowercase();
        let owner = if doc.owner.trim().is_empty() {
            "taxpayer".to_string()
        } else {
            doc.owner.trim().to_ascii_lowercase()
        };

        let mut doc_notes = Vec::with_capacity(doc.confidence_notes.len());
        for (n_idx, note) in doc.confidence_notes.iter().enumerate() {
            let (clean, hit) = redact_ssn_in_str(note, &ssn_re);
            if hit {
                ssn_stripped_fields.push(format!("documents[{doc_idx}].confidence_notes[{n_idx}]"));
            }
            doc_notes.push(clean);
        }

        let mut clean_boxes = BTreeMap::new();
        for (k, v) in &doc.boxes {
            let (clean_v, hit) = redact_ssn_in_str(v, &ssn_re);
            let canonical_k = canonicalize_doc_box_key(&kind, k);
            if hit {
                ssn_stripped_fields.push(format!("documents[{doc_idx}].boxes.{canonical_k}"));
            }
            if kind == "w2"
                && canonical_k == "14"
                && !clean_v.trim().is_empty()
                && parse_money(clean_v.trim()).is_err()
            {
                let (label, maybe_amount) = split_w2_box14_text(&clean_v);
                clean_boxes.insert("14.0.label".to_string(), label);
                if let Some(amount) = maybe_amount {
                    clean_boxes.insert("14.0.amount".to_string(), amount);
                }
                continue;
            }
            clean_boxes.insert(canonical_k, clean_v);
        }

        if kind == "1099-b" {
            let mut prefixes: std::collections::BTreeSet<String> =
                std::collections::BTreeSet::new();
            let mut has_flat_keys = false;
            for k in clean_boxes.keys() {
                if let Some((idx, _)) = t4a_model::document::parse_1099b_line_key(k) {
                    prefixes.insert(format!("lines.{idx}."));
                } else if matches!(k.as_str(), "1e" | "5" | "12" | "correct_basis") {
                    has_flat_keys = true;
                }
            }
            if has_flat_keys {
                prefixes.insert(String::new());
            }
            for prefix in prefixes {
                let k5 = format!("{prefix}5");
                let k12 = format!("{prefix}12");
                let k1e = format!("{prefix}1e");
                let k_corr = format!("{prefix}correct_basis");
                let is_box5_true = clean_boxes
                    .get(&k5)
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
                let is_box12_true = clean_boxes
                    .get(&k12)
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
                let is_box12_false = clean_boxes
                    .get(&k12)
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"));
                let is_noncovered = (is_box5_true || is_box12_false) && !is_box12_true;
                if is_noncovered
                    && let Some(raw_1e) = clean_boxes.get(&k1e).cloned()
                    && let Ok(parsed_1e) = parse_money(raw_1e.trim())
                {
                    clean_boxes.remove(&k1e);
                    if parsed_1e.is_zero() {
                        issues.push(ValidationIssue {
                            severity: IssueSeverity::Warning,
                            field: format!("documents[{doc_idx}].boxes.{k1e}"),
                            message: "Removed $0.00 Box 1e on noncovered 1099-B (basis is not reported to the IRS; enter substantiated cost basis in correct_basis if known).".into(),
                        });
                    } else if !clean_boxes.contains_key(&k_corr) {
                        clean_boxes.insert(k_corr.clone(), parsed_1e.to_string());
                        issues.push(ValidationIssue {
                            severity: IssueSeverity::Warning,
                            field: format!("documents[{doc_idx}].boxes.{k_corr}"),
                            message: "Moved noncovered 1099-B informational cost basis from Box 1e to correct_basis (IRS Box 1e is blank for noncovered securities; verify any equity-compensation adjustments before saving).".into(),
                        });
                    } else {
                        issues.push(ValidationIssue {
                            severity: IssueSeverity::Warning,
                            field: format!("documents[{doc_idx}].boxes.{k1e}"),
                            message: "Removed Box 1e on noncovered 1099-B because substantiated basis is already recorded in correct_basis.".into(),
                        });
                    }
                }
            }
        }

        if kind == "1099-r" && !clean_boxes.contains_key("7.ira_sep_simple") {
            clean_boxes.insert("7.ira_sep_simple".to_string(), "false".to_string());
        }

        if kind == "5498-sa" || kind == "1099-sa" {
            let box_num = if kind == "5498-sa" { "6" } else { "5" };
            let hsa_k = format!("{box_num}.hsa");
            let archer_k = format!("{box_num}.archer_msa");
            let ma_k = format!("{box_num}.ma_msa");
            if let Some(raw_acct) = clean_boxes.remove(box_num) {
                let norm_acct = raw_acct
                    .trim()
                    .to_ascii_lowercase()
                    .replace(['-', '_'], " ");
                match norm_acct.as_str() {
                    "hsa" => {
                        clean_boxes.insert(hsa_k.clone(), "true".to_string());
                    }
                    "archer msa" | "archer" => {
                        clean_boxes.insert(archer_k.clone(), "true".to_string());
                    }
                    "ma msa" | "medicare advantage msa" | "medicare msa" => {
                        clean_boxes.insert(ma_k.clone(), "true".to_string());
                    }
                    _ => {
                        clean_boxes.insert(box_num.to_string(), raw_acct);
                    }
                }
            }
            let any_acct_flag = clean_boxes.contains_key(&hsa_k)
                || clean_boxes.contains_key(&archer_k)
                || clean_boxes.contains_key(&ma_k)
                || clean_boxes.contains_key(box_num);
            if !any_acct_flag {
                let has_archer_box1 = kind == "5498-sa"
                    && clean_boxes.get("1").is_some_and(|v| {
                        parse_money(v.trim()).is_ok_and(|m| m > t4a_money::Money::ZERO)
                    });
                if !has_archer_box1 {
                    clean_boxes.insert(hsa_k, "true".to_string());
                }
            }
        }

        let clean_doc = StagedDocument {
            kind: kind.clone(),
            owner: owner.clone(),
            boxes: clean_boxes.clone(),
            confidence_notes: doc_notes,
        };
        sanitized_docs.push(clean_doc.clone());

        if !matches!(
            kind.as_str(),
            "w2" | "1099-int"
                | "1099-div"
                | "1099-b"
                | "1099-nec"
                | "1099-misc"
                | "1099-r"
                | "1099-g"
                | "ssa-1099"
                | "1098"
                | "1098-e"
                | "1098-t"
                | "1099-sa"
                | "5498-sa"
                | "1099-k"
                | "w2g"
        ) {
            let reason = format!("unsupported document kind {:?}", doc.kind);
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: format!("documents[{doc_idx}].kind"),
                message: reason.clone(),
            });
            rejected_documents.push(RejectedDocument {
                index: doc_idx,
                kind: doc.kind.clone(),
                reason,
            });
            continue;
        }

        if !matches!(owner.as_str(), "taxpayer" | "spouse" | "joint") {
            let reason = format!("unsupported document owner {:?}", doc.owner);
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: format!("documents[{doc_idx}].owner"),
                message: reason.clone(),
            });
            rejected_documents.push(RejectedDocument {
                index: doc_idx,
                kind,
                reason,
            });
            continue;
        }

        let mut normalized_boxes = BTreeMap::new();
        let mut doc_errors: Vec<String> = Vec::new();
        for (box_key, raw_val) in &clean_boxes {
            let Some(box_type) = classify_doc_box(&kind, box_key) else {
                let reason = format!("unknown box key {box_key:?} for document kind {kind:?}");
                issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: format!("documents[{doc_idx}].boxes.{box_key}"),
                    message: reason.clone(),
                });
                doc_errors.push(reason);
                continue;
            };
            match validate_box_value(box_type, raw_val) {
                Ok(mut norm) => {
                    let inner_key = if kind == "1099-b" {
                        t4a_model::document::parse_1099b_line_key(box_key)
                            .map(|(_, k)| k)
                            .unwrap_or(box_key.as_str())
                    } else {
                        box_key.as_str()
                    };
                    if kind == "1099-b" && inner_key == "2" {
                        let lower_term = norm.trim().to_ascii_lowercase();
                        norm = match lower_term.as_str() {
                            "short" | "short-term" | "short term" | "st" => "short".to_string(),
                            "long" | "long-term" | "long term" | "lt" => "long".to_string(),
                            "ordinary" => "ordinary".to_string(),
                            _ => {
                                let reason = format!(
                                    "invalid value for 1099-b box 2: expected 'short', 'long', or 'ordinary', got {norm:?}"
                                );
                                issues.push(ValidationIssue {
                                    severity: IssueSeverity::Error,
                                    field: format!("documents[{doc_idx}].boxes.{box_key}"),
                                    message: reason.clone(),
                                });
                                doc_errors.push(reason);
                                continue;
                            }
                        };
                    }
                    if kind == "1099-b" && inner_key == "entry_mode" {
                        let lower_mode = norm.trim().to_ascii_lowercase();
                        norm = match lower_mode.as_str() {
                            "individual" | "detail" | "transaction" | "line" => {
                                "individual".to_string()
                            }
                            "summary" | "totals" | "aggregate" => "summary".to_string(),
                            _ => {
                                let reason = format!(
                                    "invalid value for 1099-b entry_mode: expected 'individual' or 'summary', got {norm:?}"
                                );
                                issues.push(ValidationIssue {
                                    severity: IssueSeverity::Error,
                                    field: format!("documents[{doc_idx}].boxes.{box_key}"),
                                    message: reason.clone(),
                                });
                                doc_errors.push(reason);
                                continue;
                            }
                        };
                    }
                    if kind == "1099-b" && matches!(inner_key, "1b" | "1c") {
                        let trimmed_date = norm.trim();
                        if trimmed_date.eq_ignore_ascii_case("various") {
                            norm = "Various".to_string();
                        } else if let Some(parsed) =
                            t4a_model::document::parse_us_or_iso_date(trimmed_date)
                        {
                            norm = parsed.to_string();
                        } else {
                            norm = trimmed_date.to_string();
                        }
                    }
                    if matches!(
                        (kind.as_str(), box_key.as_str()),
                        ("1099-r", "15")
                            | ("1099-int", "15")
                            | ("1099-div", "14")
                            | ("1099-misc", "17")
                            | ("1099-nec", "6")
                            | ("1099-k", "6")
                            | ("w2g", "13")
                    ) {
                        norm = normalize_state_code_box(&norm);
                    }
                    normalized_boxes.insert(box_key.clone(), norm);
                }
                Err(err) => {
                    let reason = format!("invalid value for {kind} box {box_key}: {err}");
                    issues.push(ValidationIssue {
                        severity: IssueSeverity::Error,
                        field: format!("documents[{doc_idx}].boxes.{box_key}"),
                        message: reason.clone(),
                    });
                    doc_errors.push(reason);
                }
            }
        }

        if !doc_errors.is_empty() {
            rejected_documents.push(RejectedDocument {
                index: doc_idx,
                kind,
                reason: doc_errors.join("; "),
            });
        } else {
            accepted_documents.push(StagedDocument {
                kind,
                owner,
                boxes: normalized_boxes,
                confidence_notes: clean_doc.confidence_notes,
            });
        }
    }

    let mut sanitized_facts = BTreeMap::new();
    let mut accepted_facts = BTreeMap::new();
    let mut rejected_facts = Vec::new();

    for (fact_id, raw_val) in &intake.facts {
        let (clean_val, hit) = redact_ssn_in_str(raw_val, &ssn_re);
        if hit {
            ssn_stripped_fields.push(format!("facts.{fact_id}"));
        }
        sanitized_facts.insert(fact_id.clone(), clean_val.clone());

        if session.graph().derived_defs().contains_key(fact_id) {
            let reason = format!("{fact_id} is a computed line, not an input fact");
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: format!("facts.{fact_id}"),
                message: reason.clone(),
            });
            rejected_facts.push(RejectedFact {
                id: fact_id.clone(),
                value: clean_val,
                reason,
            });
            continue;
        }

        if !session
            .interview_registry()
            .is_known_fact(session.graph(), fact_id)
        {
            let reason = format!("unknown or unread fact ID {fact_id:?}");
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: format!("facts.{fact_id}"),
                message: reason.clone(),
            });
            rejected_facts.push(RejectedFact {
                id: fact_id.clone(),
                value: clean_val,
                reason,
            });
            continue;
        }

        match parse_fact_value(session, fact_id, &clean_val) {
            Ok(val) => {
                accepted_facts.insert(fact_id.clone(), val);
            }
            Err(reason) => {
                issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: format!("facts.{fact_id}"),
                    message: reason.clone(),
                });
                rejected_facts.push(RejectedFact {
                    id: fact_id.clone(),
                    value: clean_val,
                    reason,
                });
            }
        }
    }

    for field in ssn_stripped_fields {
        let msg = format!("Stripped SSN-shaped value from staged intake field {field}");
        warnings.push(ImportWarning {
            kind: WarningKind::PiiColumnStripped,
            lot_index: None,
            row: None,
            field: Some(field.clone()),
            message: msg.clone(),
        });
        issues.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            field,
            message: msg,
        });
    }

    let coalesced_sanitized = coalesce_1099b_documents(sanitized_docs);
    let coalesced_accepted = coalesce_1099b_documents(accepted_documents);
    let duplicates = detect_duplicate_documents(&coalesced_accepted, session);
    for dup in &duplicates {
        issues.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            field: format!("documents[{}]", dup.staged_index),
            message: dup.reason.clone(),
        });
    }

    let valid = !issues.iter().any(|i| i.severity == IssueSeverity::Error)
        && rejected_documents.is_empty()
        && rejected_facts.is_empty();

    ValidationReport {
        valid,
        sanitized: StagedIntake {
            schema_version: intake.schema_version,
            tax_year: intake.tax_year,
            source_provider,
            documents: coalesced_sanitized,
            facts: sanitized_facts,
            notes: sanitized_notes,
            warnings: warnings.clone(),
        },
        accepted_documents: coalesced_accepted,
        rejected_documents,
        accepted_facts,
        rejected_facts,
        warnings,
        issues,
        duplicates,
    }
}

fn normalize_payer_text(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_payer_entity_suffixes(raw: &str) -> String {
    const ENTITY_SUFFIXES: &[&str] = &[
        "llc",
        "inc",
        "incorporated",
        "corp",
        "corporation",
        "co",
        "company",
        "ltd",
        "limited",
        "lp",
        "llp",
        "na",
        "plc",
    ];
    let norm = normalize_payer_text(raw);
    let mut tokens: Vec<&str> = norm.split_whitespace().collect();
    while tokens.len() > 1 && tokens.last().is_some_and(|t| ENTITY_SUFFIXES.contains(t)) {
        tokens.pop();
    }
    tokens.join(" ")
}

fn payer_core_tokens(raw: &str) -> std::collections::BTreeSet<String> {
    const NOISE: &[&str] = &[
        "the",
        "llc",
        "inc",
        "incorporated",
        "corp",
        "corporation",
        "co",
        "company",
        "ltd",
        "limited",
        "lp",
        "llp",
        "na",
        "plc",
        "brokerage",
        "securities",
        "services",
        "service",
        "financial",
        "investments",
        "investment",
        "wealth",
        "management",
        "clearing",
        "bank",
        "trust",
        "group",
        "holdings",
        "advisors",
        "advisory",
        "capital",
        "markets",
        "of",
        "and",
    ];
    let norm = normalize_payer_text(raw);
    let all: std::collections::BTreeSet<String> =
        norm.split_whitespace().map(ToOwned::to_owned).collect();
    let core: std::collections::BTreeSet<String> = all
        .iter()
        .filter(|t| !NOISE.contains(&t.as_str()))
        .cloned()
        .collect();
    if core.is_empty() { all } else { core }
}

fn payers_match(a: &str, b: &str) -> bool {
    let na = normalize_payer_text(a);
    let nb = normalize_payer_text(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    if na == nb || strip_payer_entity_suffixes(&na) == strip_payer_entity_suffixes(&nb) {
        return true;
    }
    let ca = payer_core_tokens(&na);
    let cb = payer_core_tokens(&nb);
    !ca.is_empty() && !cb.is_empty() && (ca.is_subset(&cb) || cb.is_subset(&ca))
}

fn extract_staged_1099b_lots(boxes: &BTreeMap<String, String>) -> Vec<BTreeMap<String, String>> {
    let mut lines: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    for (k, v) in boxes {
        if let Some((idx, inner)) = t4a_model::document::parse_1099b_line_key(k) {
            lines
                .entry(idx)
                .or_default()
                .insert(inner.to_string(), v.clone());
        }
    }
    if lines.is_empty() {
        return vec![boxes.clone()];
    }
    let inherited: Vec<(&str, &String)> = ["payer", "records_complete", "wash_sale_reviewed"]
        .into_iter()
        .filter_map(|k| boxes.get(k).map(|v| (k, v)))
        .collect();
    lines
        .into_values()
        .map(|mut lot| {
            for (k, v) in &inherited {
                lot.entry((*k).to_string()).or_insert_with(|| (*v).clone());
            }
            lot
        })
        .collect()
}

/// Coalesces multiple Form 1099-B entries sharing `(owner, normalized_payer)` into a single
/// multi-line `1099-b` [`StagedDocument`] using `lines.<idx>.*` keys. Single-line `1099-b`
/// documents (and entries with blank payer) remain unchanged.
fn coalesce_1099b_documents(docs: Vec<StagedDocument>) -> Vec<StagedDocument> {
    let mut result: Vec<StagedDocument> = Vec::with_capacity(docs.len());
    let mut group_pos: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut group_counts: BTreeMap<usize, usize> = BTreeMap::new();

    for doc in docs {
        let is_1099b = doc.kind.eq_ignore_ascii_case("1099-b");
        if !is_1099b {
            result.push(doc);
            continue;
        }
        let owner_key = doc.owner.trim().to_ascii_lowercase();
        let raw_payer = doc.boxes.get("payer").map(String::as_str).unwrap_or("");
        let payer_key = strip_payer_entity_suffixes(raw_payer);
        if payer_key.is_empty() {
            result.push(doc);
            continue;
        }
        let gkey = (owner_key, payer_key);
        if let Some(&target_idx) = group_pos.get(&gkey) {
            let count = group_counts.get(&target_idx).copied().unwrap_or(1);
            if count == 1 {
                // Convert existing single-line doc at `target_idx` into multi-line `lines.0.*`
                // if it is still flat.
                let existing = &mut result[target_idx];
                let existing_has_lines = existing
                    .boxes
                    .keys()
                    .any(|k| t4a_model::document::parse_1099b_line_key(k).is_some());
                let existing_lots = extract_staged_1099b_lots(&existing.boxes);
                let mut rebuilt: BTreeMap<String, String> = BTreeMap::new();
                if let Some(p) = existing.boxes.get("payer") {
                    rebuilt.insert("payer".to_string(), p.clone());
                }
                for stmt_k in ["records_complete", "wash_sale_reviewed"] {
                    if let Some(val) = existing.boxes.get(stmt_k) {
                        rebuilt.insert(stmt_k.to_string(), val.clone());
                    }
                }
                for (li, lot) in existing_lots.into_iter().enumerate() {
                    for (k, v) in lot {
                        if matches!(k.as_str(), "payer") {
                            continue;
                        }
                        if existing_has_lines
                            && matches!(k.as_str(), "records_complete" | "wash_sale_reviewed")
                            && rebuilt.get(&k) == Some(&v)
                        {
                            continue;
                        }
                        rebuilt.insert(format!("lines.{li}.{k}"), v);
                    }
                }
                existing.boxes = rebuilt;
            }
            let existing = &mut result[target_idx];
            let mut next_lot_idx = existing
                .boxes
                .keys()
                .filter_map(|k| t4a_model::document::parse_1099b_line_key(k).map(|(i, _)| i + 1))
                .max()
                .unwrap_or(0);
            let incoming_lots = extract_staged_1099b_lots(&doc.boxes);
            for lot in incoming_lots {
                for (k, v) in lot {
                    if k == "payer" {
                        continue;
                    }
                    if matches!(k.as_str(), "records_complete" | "wash_sale_reviewed")
                        && existing.boxes.get(&k) == Some(&v)
                    {
                        continue;
                    }
                    existing
                        .boxes
                        .insert(format!("lines.{next_lot_idx}.{k}"), v);
                }
                next_lot_idx += 1;
            }
            for note in doc.confidence_notes {
                if !existing.confidence_notes.contains(&note) {
                    existing.confidence_notes.push(note);
                }
            }
            // If `records_complete` / `wash_sale_reviewed` were only set at statement level on the
            // first doc and differ on the second doc, drop the conflicting statement-level key only
            // when the incoming doc explicitly overrode it per lot — already handled above since
            // per-lot values take precedence in `extract_1099b_lot_maps`.
            group_counts.insert(target_idx, next_lot_idx.max(count + 1));
        } else {
            let idx = result.len();
            let lot_count = extract_staged_1099b_lots(&doc.boxes).len().max(1);
            group_pos.insert(gkey, idx);
            group_counts.insert(idx, lot_count);
            result.push(doc);
        }
    }

    result
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Lot1099BFingerprint {
    desc: String,
    date_acq: String,
    date_sold: String,
    amounts: BTreeMap<String, i64>,
    term: String,
    noncovered: bool,
    covered: bool,
}

fn lot_1099b_fingerprint(boxes: &BTreeMap<String, String>) -> Option<Lot1099BFingerprint> {
    let mut amounts = BTreeMap::new();
    for k in ["1d", "1e", "correct_basis", "1f", "1g", "4", "16"] {
        if let Some(raw) = boxes.get(k)
            && let Ok(m) = parse_money(raw.trim())
            && !m.is_zero()
        {
            amounts.insert(k.to_string(), m.cents());
        }
    }
    if amounts.is_empty() {
        return None;
    }
    let norm_txt = |k: &str| {
        boxes
            .get(k)
            .map(|s| normalize_payer_text(s))
            .unwrap_or_default()
    };
    let bool_true = |k: &str| {
        boxes
            .get(k)
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
    };
    Some(Lot1099BFingerprint {
        desc: norm_txt("1a"),
        date_acq: norm_txt("1b"),
        date_sold: norm_txt("1c"),
        amounts,
        term: norm_txt("2"),
        noncovered: bool_true("5"),
        covered: bool_true("12"),
    })
}

fn doc_money_signature(kind: &str, boxes: &BTreeMap<String, String>) -> BTreeMap<String, i64> {
    let mut sig = BTreeMap::new();
    for (k, v) in boxes {
        if is_zero_optional_staged_box(kind, k, v) {
            continue;
        }
        if matches!(classify_doc_box(kind, k), Some(BoxValueType::Money))
            && let Ok(m) = parse_money(v.trim())
            && !m.is_zero()
        {
            sig.insert(k.clone(), m.cents());
        }
    }
    sig
}

fn format_doc_label(kind: &str, boxes: &BTreeMap<String, String>) -> String {
    let upper = kind.to_ascii_uppercase();
    let payer = boxes
        .get("payer")
        .or_else(|| boxes.get("c"))
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match payer {
        Some(p) => format!("{upper} ({p})"),
        None => upper,
    }
}

fn format_amount_summary(sig: &BTreeMap<String, i64>) -> String {
    sig.iter()
        .take(3)
        .map(|(k, cents)| {
            let m = t4a_money::Money::from_cents(*cents);
            format!("{k}: ${m}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn detect_duplicate_documents(
    staged_docs: &[StagedDocument],
    session: &Session,
) -> Vec<DuplicateDocumentMatch> {
    let existing_docs = session.get_documents();
    let mut matches = Vec::new();

    for (staged_idx, staged) in staged_docs.iter().enumerate() {
        let kind = staged.kind.trim().to_ascii_lowercase();
        let owner = staged.owner.trim().to_ascii_lowercase();
        let staged_payer = staged
            .boxes
            .get("payer")
            .or_else(|| staged.boxes.get("c"))
            .map(String::as_str)
            .unwrap_or("");
        let staged_label = format_doc_label(&kind, &staged.boxes);

        let staged_1099b_lots: Vec<Lot1099BFingerprint> = if kind == "1099-b" {
            let mut lots: Vec<_> = extract_staged_1099b_lots(&staged.boxes)
                .iter()
                .filter_map(lot_1099b_fingerprint)
                .collect();
            lots.sort();
            lots
        } else {
            Vec::new()
        };
        let staged_money_sig = if kind == "1099-b" {
            BTreeMap::new()
        } else {
            doc_money_signature(&kind, &staged.boxes)
        };
        if (kind == "1099-b" && staged_1099b_lots.is_empty())
            || (kind != "1099-b" && staged_money_sig.is_empty())
        {
            continue;
        }

        let mut best_match: Option<DuplicateDocumentMatch> = None;
        for existing in &existing_docs {
            if !existing.kind.eq_ignore_ascii_case(&kind)
                || !existing.owner.eq_ignore_ascii_case(&owner)
            {
                continue;
            }
            let existing_payer = existing
                .data
                .get("payer")
                .or_else(|| existing.data.get("c"))
                .map(String::as_str)
                .unwrap_or("");
            let existing_label = format_doc_label(&kind, &existing.data);

            let payer_overlap = !staged_payer.trim().is_empty()
                && !existing_payer.trim().is_empty()
                && payers_match(staged_payer, existing_payer);
            let payer_missing = staged_payer.trim().is_empty() || existing_payer.trim().is_empty();
            let payer_distinct = !payer_overlap && !payer_missing;

            let (amounts_match, summary_text) = if kind == "1099-b" {
                let mut existing_lots: Vec<Lot1099BFingerprint> =
                    extract_staged_1099b_lots(&existing.data)
                        .iter()
                        .filter_map(lot_1099b_fingerprint)
                        .collect();
                if existing_lots.is_empty() {
                    continue;
                }
                existing_lots.sort();
                let all_present = staged_1099b_lots.iter().all(|l| existing_lots.contains(l));
                let exact_lots = staged_1099b_lots == existing_lots || all_present;
                let note = format!("{} transaction(s)", staged_1099b_lots.len());
                (exact_lots, note)
            } else {
                let existing_sig = doc_money_signature(&kind, &existing.data);
                if existing_sig.is_empty() {
                    continue;
                }
                let exact = staged_money_sig == existing_sig;
                (exact, format_amount_summary(&staged_money_sig))
            };

            let candidate = if amounts_match && (payer_overlap || payer_missing) {
                Some(DuplicateDocumentMatch {
                    staged_index: staged_idx,
                    existing_doc_id: existing.id.clone(),
                    existing_label: existing_label.clone(),
                    confidence: DuplicateConfidence::Exact,
                    reason: format!(
                        "Duplicate of existing {existing_label} — same owner and amounts ({summary_text})."
                    ),
                })
            } else if amounts_match && payer_distinct {
                Some(DuplicateDocumentMatch {
                    staged_index: staged_idx,
                    existing_doc_id: existing.id.clone(),
                    existing_label: existing_label.clone(),
                    confidence: DuplicateConfidence::Possible,
                    reason: format!(
                        "Possible duplicate of existing {existing_label} — different payer name, but matching amounts ({summary_text})."
                    ),
                })
            } else if !amounts_match && payer_overlap {
                Some(DuplicateDocumentMatch {
                    staged_index: staged_idx,
                    existing_doc_id: existing.id.clone(),
                    existing_label: existing_label.clone(),
                    confidence: DuplicateConfidence::Possible,
                    reason: format!(
                        "Possible duplicate of existing {existing_label} — same payer and owner, but different amounts (may be a corrected form)."
                    ),
                })
            } else {
                None
            };

            if let Some(cand) = candidate {
                let replace = match &best_match {
                    None => true,
                    Some(prev) => {
                        prev.confidence == DuplicateConfidence::Possible
                            && cand.confidence == DuplicateConfidence::Exact
                    }
                };
                if replace {
                    best_match = Some(cand);
                }
            }
        }

        // Also catch exact intra-draft duplicates for non-1099-B documents.
        if best_match.is_none() && kind != "1099-b" {
            for (prev_idx, prev) in staged_docs[..staged_idx].iter().enumerate() {
                if !prev.kind.eq_ignore_ascii_case(&kind)
                    || !prev.owner.eq_ignore_ascii_case(&owner)
                {
                    continue;
                }
                let prev_payer = prev
                    .boxes
                    .get("payer")
                    .or_else(|| prev.boxes.get("c"))
                    .map(String::as_str)
                    .unwrap_or("");
                let payer_ok = prev_payer.trim().is_empty()
                    || staged_payer.trim().is_empty()
                    || payers_match(prev_payer, staged_payer);
                if payer_ok && doc_money_signature(&kind, &prev.boxes) == staged_money_sig {
                    best_match = Some(DuplicateDocumentMatch {
                        staged_index: staged_idx,
                        existing_doc_id: format!("staged:{prev_idx}"),
                        existing_label: format!("earlier draft {staged_label}"),
                        confidence: DuplicateConfidence::Exact,
                        reason: format!(
                            "Duplicate of earlier draft entry ({staged_label}) in this import batch."
                        ),
                    });
                    break;
                }
            }
        }

        if let Some(m) = best_match {
            matches.push(m);
        }
    }

    matches
}

/// Returns true when an extracted optional box carries an empty `$0.00` (or `false` checkbox)
/// placeholder that consolidated brokerage statements routinely print on unused lines and should
/// not be persisted as an active source-box entry.
fn is_zero_optional_staged_box(kind: &str, box_key: &str, value: &str) -> bool {
    let trimmed = value.trim();
    if kind == "1099-div" {
        if box_key == "11" {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(
            box_key,
            "2b" | "2c"
                | "2d"
                | "2e"
                | "2f"
                | "3"
                | "5"
                | "6"
                | "7"
                | "9"
                | "10"
                | "12"
                | "13"
                | "16"
        ) {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1099-int" {
        if box_key == "has_fatca_filing_requirement" {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(
            box_key,
            "2" | "3" | "4" | "5" | "6" | "8" | "9" | "10" | "11" | "12" | "13" | "17"
        ) {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1099-misc" {
        if matches!(box_key, "7" | "13") {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(
            box_key,
            "1" | "2" | "3" | "4" | "5" | "6" | "8" | "10" | "12" | "14" | "15" | "16" | "18"
        ) {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1098" {
        if box_key == "7" {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(box_key, "4" | "5" | "6") {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
        if box_key == "10" {
            let lower = trimmed.to_ascii_lowercase();
            return trimmed.is_empty()
                || matches!(lower.as_str(), "none" | "n/a" | "na" | "-" | "--")
                || parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1099-b" {
        let key = t4a_model::document::parse_1099b_line_key(box_key)
            .map(|(_, inner)| inner)
            .unwrap_or(box_key);
        if matches!(key, "5" | "3.collectibles" | "3.qof" | "7") {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(key, "1f" | "1g" | "4" | "16") {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "5498-sa" {
        if matches!(box_key, "6.archer_msa" | "6.ma_msa") {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(box_key, "1" | "3" | "4") {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1099-sa" {
        if matches!(box_key, "5.archer_msa" | "5.ma_msa") {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(box_key, "2" | "4") {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    if kind == "1099-r" {
        if matches!(
            box_key,
            "2b.taxable_not_determined" | "2b.total_distribution" | "12"
        ) {
            return trimmed.eq_ignore_ascii_case("false");
        }
        if matches!(
            box_key,
            "3" | "6" | "8.amount" | "8.percent" | "9a" | "10" | "14" | "16" | "17" | "19"
        ) {
            return parse_money(trimmed).is_ok_and(|m| m.is_zero());
        }
    }
    false
}

/// Validates and applies a human-approved [`StagedIntake`] to `session`.
///
/// Rejects the entire batch without mutating `session` if validation reports any error.
pub fn apply_staged_intake(
    session: &mut Session,
    intake: &StagedIntake,
) -> Result<ApplyIntakeResult, AgentError> {
    let report = validate_staged_intake(intake, session);
    if !report.valid {
        let messages: Vec<String> = report
            .issues
            .iter()
            .filter(|i| i.severity == IssueSeverity::Error)
            .map(|i| format!("{}: {}", i.field, i.message))
            .collect();
        return Err(AgentError::Validation(messages.join("; ")));
    }

    let mut documents_added = 0usize;
    for doc in report.accepted_documents {
        let boxes = doc
            .boxes
            .into_iter()
            .filter(|(k, v)| !is_zero_optional_staged_box(&doc.kind, k, v))
            .collect();
        session.add_document(AddDocumentRequest {
            kind: doc.kind,
            owner: doc.owner,
            boxes,
        })?;
        documents_added += 1;
    }

    // Auto-expand repeatable groups referenced by staged facts (parent groups first).
    let mut needed_counts: BTreeMap<String, usize> = BTreeMap::new();
    for fact_id in report.accepted_facts.keys() {
        for (group_path, index) in session.interview_registry().owning_instances(fact_id) {
            let entry = needed_counts.entry(group_path).or_insert(0);
            *entry = (*entry).max(index + 1);
        }
    }
    let mut expansions: Vec<(usize, String, usize)> = needed_counts
        .into_iter()
        .map(|(path, need)| (path.split('.').count(), path, need))
        .collect();
    expansions.sort();
    for (_, group_path, needed) in expansions {
        let active = session
            .group_counts()
            .get(&group_path)
            .copied()
            .unwrap_or(0);
        for _ in active..needed {
            session.add_group_instance(AddGroupInstanceRequest {
                group: group_path.clone(),
            })?;
        }
    }

    let facts_applied = report.accepted_facts.len();
    if !report.accepted_facts.is_empty() {
        session.apply_facts(report.accepted_facts)?;
    }

    let summary = session.get_summary()?;
    Ok(ApplyIntakeResult {
        documents_added,
        facts_applied,
        warnings: report.warnings,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money::Money;
    use t4a_session::{NewReturnRequest, SetFactRequest};

    fn setup_session_2025() -> Session {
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
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-03-15")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        session
    }

    #[test]
    fn validates_rejects_derived_unknown_invalid_money_and_strips_raw_ssn() {
        let session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "openai".into(),
            documents: vec![
                StagedDocument {
                    kind: "w2".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "$55,000.25".into()),
                        ("2".into(), "6,000.00".into()),
                        ("c".into(), "Employer 900-12-3456".into()), // pii-ok: synthetic SSN
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "bogus-form".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::new(),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::from([
                ("us.f1040.l11a".into(), "99999.00".into()), // derived line -> must reject
                ("us.totally.unknown_fact".into(), "100.00".into()), // unknown -> must reject
                ("us.1099-b.0.box1d".into(), "not-money".into()), // bad money -> must reject
                ("us.1099-b.1.box1d".into(), "$1,500.50".into()), // valid exact money
            ]),
            notes: vec!["Check SSN 900-12-3456".into()], // pii-ok: synthetic SSN
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(!report.valid);
        assert_eq!(report.accepted_documents.len(), 1);
        assert_eq!(report.accepted_documents[0].boxes["1"], "55000.25");
        assert_eq!(
            report.accepted_documents[0].boxes["c"],
            "Employer [SSN-REDACTED]"
        );
        assert_eq!(report.rejected_documents.len(), 1);
        assert_eq!(report.rejected_documents[0].kind, "bogus-form");

        assert_eq!(
            report.accepted_facts.get("us.1099-b.1.box1d"),
            Some(&Value::Money(Money::from_cents(150_050)))
        );
        assert_eq!(report.rejected_facts.len(), 3);
        assert!(
            report
                .rejected_facts
                .iter()
                .any(|f| f.id == "us.f1040.l11a" && f.reason.contains("computed line"))
        );
        assert!(
            report
                .rejected_facts
                .iter()
                .any(|f| f.id == "us.totally.unknown_fact")
        );
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.kind == WarningKind::PiiColumnStripped)
        );
        assert!(
            !serde_json::to_string(&report.sanitized)
                .unwrap()
                .contains("900-12-3456") // pii-ok: synthetic SSN assertion
        );
    }

    #[test]
    fn apply_staged_intake_applies_documents_and_facts_and_computes_via_engine() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "75000.00".into()),
                    ("2".into(), "10000.00".into()),
                ]),
                confidence_notes: vec!["from W-2 photo".into()],
            }],
            facts: BTreeMap::from([
                ("us.1099-b.0.box1d".into(), "3000.00".into()),
                ("us.1099-b.0.box1e".into(), "2000.00".into()),
                ("us.1099-b.0.box2".into(), "short".into()),
                ("us.1099-b.0.box12".into(), "true".into()),
                ("us.1099-b.0.records_complete".into(), "true".into()),
                ("us.1099-b.0.wash_sale_reviewed".into(), "true".into()),
            ]),
            notes: vec![],
            warnings: vec![],
        };

        let result = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(result.documents_added, 1);
        assert_eq!(result.facts_applied, 6);
        assert_eq!(
            session.graph().get_value("us.f1040.l1a"),
            &Value::Money(Money::from_dollars(75_000))
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l7a"),
            &Value::Money(Money::from_dollars(1_000))
        );
    }

    #[test]
    fn supports_extended_doc_kinds_auto_expands_groups_and_preserves_enum_strings() {
        // 1. Extended document kinds on TY2025 + auto-expanded us.person.0
        let mut s2025 = setup_session_2025();
        let intake_2025 = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "local:ollama".into(),
            documents: vec![
                StagedDocument {
                    kind: "1098".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "12500.00".into()),
                        ("2".into(), "400000.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1098-e".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([("1".into(), "1500.00".into())]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-sa".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "1200.00".into()),
                        ("3".into(), "1".into()),
                        ("5".into(), "HSA".into()),
                        ("qualified_medical_expenses".into(), "1200.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "5498-sa".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("2".into(), "3000.00".into()),
                        ("6.hsa".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-k".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([("1a".into(), "2500.00".into())]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "w2g".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "800.00".into()),
                        ("4".into(), "100.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::from([
                ("us.person.0.dob".into(), "2018-05-01".into()),
                ("us.person.0.relationship".into(), "son".into()),
                ("us.person.0.months_lived_with_taxpayer".into(), "12".into()),
                ("us.person.0.citizenship".into(), "us_citizen".into()),
                ("us.person.0.ssn_valid_for_employment".into(), "true".into()),
                (
                    "us.hsa.taxpayer.months.december.coverage".into(),
                    "self_only".into(),
                ),
                ("us.hsa.taxpayer.use_last_month_rule".into(), "true".into()),
                (
                    "us.hsa.taxpayer.is_eligibility_confirmed".into(),
                    "true".into(),
                ),
                ("us.hsa.taxpayer.contributions".into(), "4300.00".into()),
            ]),
            notes: vec![],
            warnings: vec![],
        };
        let res25 = apply_staged_intake(&mut s2025, &intake_2025).unwrap();
        assert_eq!(res25.documents_added, 6);
        assert_eq!(s2025.group_counts().get("us.person").copied(), Some(1));

        // 2. TY2026 Choice string preservation ("1065" stays Enum) + auto-expand us.k1 + us.1095a
        let mut s2026 = Session::new();
        s2026
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec![],
            })
            .unwrap();
        let intake_2026 = StagedIntake {
            schema_version: 1,
            tax_year: 2026,
            source_provider: "claude".into(),
            documents: vec![StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "45000.00".into())]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::from([
                ("us.filing_status".into(), "single".into()),
                ("us.taxpayer.dob".into(), "1990-01-01".into()),
                ("us.k1.0.entity_type".into(), "1065".into()),
                ("us.k1.0.materially_participated".into(), "true".into()),
                ("us.k1.0.basis_at_risk_confirmed".into(), "true".into()),
                ("us.k1.0.ordinary_income".into(), "10000.00".into()),
                ("us.1095a.0.annual.a".into(), "6000.00".into()),
                ("us.1095a.0.annual.b".into(), "6200.00".into()),
                ("us.1095a.0.annual.c".into(), "1200.00".into()),
            ]),
            notes: vec![],
            warnings: vec![],
        };
        let report_2026 = validate_staged_intake(&intake_2026, &s2026);
        assert!(report_2026.valid, "issues: {:?}", report_2026.issues);
        assert_eq!(
            report_2026.accepted_facts.get("us.k1.0.entity_type"),
            Some(&Value::Enum("1065".into()))
        );
        let res26 = apply_staged_intake(&mut s2026, &intake_2026).unwrap();
        assert_eq!(res26.documents_added, 1);
        assert_eq!(s2026.group_counts().get("us.k1").copied(), Some(1));
        assert_eq!(s2026.group_counts().get("us.1095a").copied(), Some(1));

        let bad_months = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "claude".into(),
            documents: vec![],
            facts: BTreeMap::from([("us.person.0.months_lived_with_taxpayer".into(), "13".into())]),
            notes: vec![],
            warnings: vec![],
        };
        let bad_report = validate_staged_intake(&bad_months, &s2025);
        assert!(!bad_report.valid);
        assert!(bad_report.issues.iter().any(|i| {
            i.field == "facts.us.person.0.months_lived_with_taxpayer"
                && i.message.contains("between 0 and 12")
        }));
    }

    #[test]
    fn normalizes_w2_box13_aliases_and_labeled_box14_text() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "125000.00".into()),
                    ("2".into(), "22000.00".into()),
                    ("13.retirement_plan".into(), "true".into()),
                    ("13.statutory_employee".into(), "false".into()),
                    ("13.third_party_sick_pay".into(), "false".into()),
                    ("14".into(), "VPDI 1450.25".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "125000.00".into()),
                    ("17".into(), "7500.00".into()),
                    ("c".into(), "Synthetic Corp".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "unexpected issues: {:?}", report.issues);
        assert_eq!(report.accepted_documents.len(), 1);
        let boxes = &report.sanitized.documents[0].boxes;
        assert_eq!(boxes.get("13.retirement").map(String::as_str), Some("true"));
        assert_eq!(boxes.get("13.statutory").map(String::as_str), Some("false"));
        assert_eq!(boxes.get("13.sick_pay").map(String::as_str), Some("false"));
        assert!(!boxes.contains_key("13.retirement_plan"));
        assert_eq!(boxes.get("14.0.label").map(String::as_str), Some("VPDI"));
        assert_eq!(
            boxes.get("14.0.amount").map(String::as_str),
            Some("1450.25")
        );

        let applied = apply_staged_intake(&mut session, &report.sanitized).unwrap();
        assert_eq!(applied.documents_added, 1);
        assert_eq!(
            session.graph().get_value("us.w2.0.box13.retirement"),
            &Value::Bool(true)
        );
        let docs = session.get_documents();
        assert_eq!(
            docs[0].data.get("14.0.label").map(String::as_str),
            Some("VPDI")
        );
        assert_eq!(
            docs[0].data.get("14.0.amount").map(String::as_str),
            Some("1450.25")
        );
        assert!(
            !session
                .get_diagnostics()
                .unwrap()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14")),
            "California VPDI from staged W-2 intake must not trigger us.w2.0.box14 diagnostic"
        );
    }

    #[test]
    fn normalizes_and_validates_w2_with_more_than_four_box12_entries() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "140000.00".into()),
                    ("2".into(), "24000.00".into()),
                    ("12.0.code".into(), "C".into()),
                    ("12.0.amount".into(), "240.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "23500.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "14200.00".into()),
                    ("12d.code".into(), "V".into()),
                    ("12d.amount".into(), "5000.00".into()),
                    ("12e.code".into(), "W".into()),
                    ("12e.amount".into(), "4300.00".into()),
                    ("12.5.code".into(), "Q".into()),
                    ("12.5.amount".into(), "1800.00".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "unexpected issues: {:?}", report.issues);
        let boxes = &report.sanitized.documents[0].boxes;
        assert_eq!(boxes.get("12a.code").map(String::as_str), Some("C"));
        assert_eq!(boxes.get("12a.amount").map(String::as_str), Some("240.00"));
        assert_eq!(boxes.get("12.4.code").map(String::as_str), Some("W"));
        assert_eq!(
            boxes.get("12.4.amount").map(String::as_str),
            Some("4300.00")
        );
        assert!(!boxes.contains_key("12e.code"));
        assert_eq!(boxes.get("12.5.code").map(String::as_str), Some("Q"));
        assert_eq!(
            boxes.get("12.5.amount").map(String::as_str),
            Some("1800.00")
        );

        let applied = apply_staged_intake(&mut session, &report.sanitized).unwrap();
        assert_eq!(applied.documents_added, 1);
        assert_eq!(
            session
                .graph()
                .get_value("us.hsa.taxpayer.employer_contributions"),
            &Value::Money(t4a_money::Money::from_dollars(4300))
        );
        assert_eq!(
            session.graph().get_value("us.documents.combat_pay"),
            &Value::Money(t4a_money::Money::from_dollars(1800))
        );
    }

    #[test]
    fn brokerage_1099_div_zero_box2c_applies_cleanly_while_positive_box2c_is_unsupported() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Brokerage LLC".into()),
                        ("1a".into(), "6420.50".into()),
                        ("1b".into(), "4810.25".into()),
                        ("2a".into(), "0.00".into()),
                        ("2b".into(), "0.00".into()),
                        ("2c".into(), "0.00".into()),
                        ("2d".into(), "0.00".into()),
                        ("2e".into(), "0.00".into()),
                        ("2f".into(), "0.00".into()),
                        ("3".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("5".into(), "215.40".into()),
                        ("6".into(), "0.00".into()),
                        ("7".into(), "0.00".into()),
                        ("8".into(), "See detail".into()),
                        ("9".into(), "0.00".into()),
                        ("10".into(), "0.00".into()),
                        ("11".into(), "false".into()),
                        ("12".into(), "0.00".into()),
                        ("13".into(), "0.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-int".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Brokerage LLC".into()),
                        ("1".into(), "345.67".into()),
                        ("6".into(), "0.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 2);

        let docs = session.get_documents();
        assert_eq!(docs.len(), 2);
        // Zero optional boxes (like 2c, 7, 11=false, 1099-INT 6) are omitted; real values stay.
        assert!(!docs[0].data.contains_key("2c"));
        assert!(!docs[0].data.contains_key("7"));
        assert!(!docs[0].data.contains_key("11"));
        assert_eq!(docs[0].data.get("5").map(String::as_str), Some("215.40"));
        assert!(!docs[1].data.contains_key("6"));

        let diags = session.get_diagnostics().unwrap();
        assert!(
            !diags.iter().any(|d| d
                .ids
                .iter()
                .any(|id| id.contains("box2c") || id.contains("foreign_tax"))),
            "unexpected box2c/foreign_tax diagnostic on zero-value brokerage import: {diags:?}"
        );
        assert_eq!(
            session.graph().get_value("us.f8995.l6"),
            &Value::Money(Money::from_dollars(215))
        );

        // Positive Section 1202 gain in Box 2c MUST be retained and trigger Unsupported.
        let mut session_pos = setup_session_2025();
        let intake_pos = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1a".into(), "1000.00".into()),
                    ("2a".into(), "500.00".into()),
                    ("2c".into(), "250.00".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        apply_staged_intake(&mut session_pos, &intake_pos).unwrap();
        let pos_docs = session_pos.get_documents();
        assert_eq!(
            pos_docs[0].data.get("2c").map(String::as_str),
            Some("250.00")
        );
        let pos_diags = session_pos.get_diagnostics().unwrap();
        assert!(
            pos_diags
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.1099-div.0.box2c")),
            "expected Unsupported diagnostic for positive Box 2c, got: {pos_diags:?}"
        );
    }

    #[test]
    fn supports_consolidated_1099b_documents_normalizes_term_and_strips_zero_optional_boxes() {
        let schema = intake_json_schema();
        let kind_enum = schema["properties"]["documents"]["items"]["properties"]["kind"]["enum"]
            .as_array()
            .expect("documents[].kind enum");
        assert!(
            kind_enum.iter().any(|v| v.as_str() == Some("1099-b")),
            "intake_json_schema must include 1099-b in documents[].kind enum"
        );

        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Brokerage LLC".into()),
                        ("1d".into(), "12500.50".into()),
                        ("1e".into(), "11000.00".into()),
                        ("1g".into(), "0.00".into()),
                        ("2".into(), "Short-Term".into()),
                        ("4".into(), "0.00".into()),
                        ("5".into(), "false".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Brokerage LLC".into()),
                        ("proceeds".into(), "24000.00".into()),
                        ("cost_basis".into(), "18000.00".into()),
                        ("wash_sale".into(), "250.00".into()),
                        ("holding_period".into(), "Long-Term".into()),
                        ("basis_reported".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid consolidated 1099-B intake, got issues: {:?}",
            report.issues
        );
        assert_eq!(
            report.accepted_documents.len(),
            1,
            "same-broker 1099-B lines should coalesce into one document"
        );
        assert_eq!(
            report.accepted_documents[0]
                .boxes
                .get("lines.0.2")
                .map(String::as_str),
            Some("short")
        );
        assert_eq!(
            report.accepted_documents[0]
                .boxes
                .get("lines.1.2")
                .map(String::as_str),
            Some("long")
        );

        let res = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(res.documents_added, 1);

        let docs = session.get_documents();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].kind, "1099-b");
        assert_eq!(
            docs[0].data.get("lines.0.1d").map(String::as_str),
            Some("12500.50")
        );
        assert_eq!(
            docs[0].data.get("lines.0.2").map(String::as_str),
            Some("short")
        );
        assert!(!docs[0].data.contains_key("lines.0.1g"));
        assert!(!docs[0].data.contains_key("lines.0.4"));
        assert!(!docs[0].data.contains_key("lines.0.5"));
        assert_eq!(
            docs[0].data.get("lines.1.1d").map(String::as_str),
            Some("24000.00")
        );
        assert_eq!(
            docs[0].data.get("lines.1.1g").map(String::as_str),
            Some("250.00")
        );
        assert_eq!(
            docs[0].data.get("lines.1.2").map(String::as_str),
            Some("long")
        );
        assert_eq!(
            session.graph().get_value("us.1099-b.0.box2"),
            &Value::Enum("short".into())
        );
        assert_eq!(
            session.graph().get_value("us.1099-b.1.box2"),
            &Value::Enum("long".into())
        );

        // Invalid box 2 term must be rejected.
        let bad_intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1d".into(), "1000.00".into()),
                    ("2".into(), "medium".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        let bad_report = validate_staged_intake(&bad_intake, &session);
        assert!(!bad_report.valid);
        assert!(
            bad_report
                .issues
                .iter()
                .any(|i| i.field == "documents[0].boxes.2"),
            "expected error on invalid 1099-b box 2, got: {:?}",
            bad_report.issues
        );
    }

    #[test]
    fn noncovered_1099b_recategorizes_informational_1e_to_correct_basis_and_strips_zero_1e() {
        let mut session = setup_session_2025();

        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![
                // Noncovered stock-plan lot where AI put informational basis in Box 1e
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Stock Plan Broker".into()),
                        ("1d".into(), "25000.00".into()),
                        ("1e".into(), "24500.00".into()),
                        ("2".into(), "short".into()),
                        ("5".into(), "true".into()),
                        ("12".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
                // Noncovered lot where AI copied $0.00 covered-securities summary into Box 1e
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Stock Plan Broker".into()),
                        ("1d".into(), "8000.00".into()),
                        ("1e".into(), "0.00".into()),
                        ("2".into(), "long".into()),
                        ("5".into(), "true".into()),
                        ("12".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid report, got: {:?}",
            report.issues
        );

        // Both same-broker lots coalesce into documents[0] as lines.0.* and lines.1.*.
        assert_eq!(report.sanitized.documents.len(), 1);
        assert!(
            !report.sanitized.documents[0]
                .boxes
                .contains_key("lines.0.1e")
        );
        assert_eq!(
            report.sanitized.documents[0]
                .boxes
                .get("lines.0.correct_basis")
                .map(String::as_str),
            Some("24500.00")
        );
        assert!(report.issues.iter().any(|i| {
            i.severity == IssueSeverity::Warning && i.field == "documents[0].boxes.correct_basis"
        }));

        // Lot 1: $0.00 Box 1e stripped without inventing $0 correct_basis.
        assert!(
            !report.sanitized.documents[0]
                .boxes
                .contains_key("lines.1.1e")
        );
        assert!(
            !report.sanitized.documents[0]
                .boxes
                .contains_key("lines.1.correct_basis")
        );
        assert!(report.issues.iter().any(|i| {
            i.severity == IssueSeverity::Warning && i.field == "documents[1].boxes.1e"
        }));

        // Apply lot 0 and verify direct graph projection (`us.1099-b.0.correct_basis`, no `box1e`).
        let single_intake = StagedIntake {
            documents: vec![intake.documents[0].clone()],
            ..intake
        };
        apply_staged_intake(&mut session, &single_intake).unwrap();
        assert!(session.graph().get_value("us.1099-b.0.box1e").is_absent());
        assert_eq!(
            session.graph().get_value("us.1099-b.0.correct_basis"),
            &Value::Money(t4a_money::Money::from_dollars(24500))
        );
        assert_eq!(
            session.graph().get_value("us.1099-b.0.box5"),
            &Value::Bool(true)
        );
        assert_eq!(
            session.graph().get_value("us.1099-b.0.box12"),
            &Value::Bool(false)
        );

        // Confirm records_complete + wash_sale_reviewed and verify Schedule D short-term Box B gain = $500.
        for fact_id in [
            "us.1099-b.0.records_complete",
            "us.1099-b.0.wash_sale_reviewed",
        ] {
            session
                .set_fact(t4a_session::SetFactRequest {
                    id: fact_id.into(),
                    value: Some(serde_json::json!(true)),
                })
                .unwrap();
        }
        assert_eq!(
            session.graph().get_value("us.schd.l2.d"),
            &Value::Money(t4a_money::Money::from_dollars(25000))
        );
        assert_eq!(
            session.graph().get_value("us.schd.l2.e"),
            &Value::Money(t4a_money::Money::from_dollars(24500))
        );
        assert_eq!(
            session.graph().get_value("us.schd.l2.h"),
            &Value::Money(t4a_money::Money::from_dollars(500))
        );
    }

    #[test]
    fn canonicalizes_1099_r_box_2b_not_determined_and_applies_cleanly() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "5000.00".into()),
                    ("2a".into(), "5000.00".into()),
                    ("2b.not_determined".into(), "true".into()),
                    ("2b.total_distribution".into(), "true".into()),
                    ("7".into(), "2".into()),
                    ("7.ira_sep_simple".into(), "true".into()),
                    ("12".into(), "false".into()),
                    ("16".into(), "5000.00".into()),
                    ("payer".into(), "Synthetic Trust Co".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected 1099-R with 2b.not_determined alias to validate cleanly, issues={:?}",
            report.issues
        );
        let sanitized_boxes = &report.sanitized.documents[0].boxes;
        assert!(!sanitized_boxes.contains_key("2b.not_determined"));
        assert_eq!(
            sanitized_boxes
                .get("2b.taxable_not_determined")
                .map(String::as_str),
            Some("true")
        );
        assert_eq!(
            sanitized_boxes
                .get("2b.total_distribution")
                .map(String::as_str),
            Some("true")
        );

        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 1);
        assert_eq!(
            session
                .graph()
                .get_value("us.1099-r.0.box2b.taxable_not_determined"),
            &Value::Bool(true)
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.1099-r.0.box2b.total_distribution"),
            &Value::Bool(true)
        );
        // Optional unchecked boolean Box 12 ("false") is stripped on apply.
        assert!(session.graph().get_value("us.1099-r.0.box12").is_absent());
    }

    #[test]
    fn form_1099r_box15_normalizes_state_code_and_strips_payer_state_id_suffix() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-r".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Custodian".into()),
                        ("1".into(), "10000.00".into()),
                        ("2a".into(), "0.00".into()),
                        ("7".into(), "G".into()),
                        ("15".into(), "ca".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-r".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Custodian".into()),
                        ("1".into(), "5000.00".into()),
                        ("2a".into(), "5000.00".into()),
                        ("7".into(), "7".into()),
                        ("14".into(), "400.00".into()),
                        ("15".into(), "CA / 801-2345-6".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "unexpected issues: {:?}", report.issues);
        assert_eq!(
            report.accepted_documents[0]
                .boxes
                .get("15")
                .map(String::as_str),
            Some("CA")
        );
        assert_eq!(
            report.accepted_documents[1]
                .boxes
                .get("15")
                .map(String::as_str),
            Some("CA")
        );

        apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(
            session.graph().get_value("us.1099-r.0.box15").as_str(),
            Some("CA")
        );
        assert_eq!(
            session.graph().get_value("us.1099-r.1.box15").as_str(),
            Some("CA")
        );
    }

    #[test]
    fn direct_rollover_1099r_code_g_defaults_ira_false_and_computes_zero_taxable_without_unsupported()
     {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "20000.00".into()),
                    ("2a".into(), "0.00".into()),
                    ("3".into(), "0.00".into()),
                    ("4".into(), "0.00".into()),
                    ("5".into(), "20000.00".into()),
                    ("6".into(), "0.00".into()),
                    ("7".into(), "G".into()),
                    ("14".into(), "0.00".into()),
                    ("15".into(), "CA".into()),
                    ("payer".into(), "Synthetic Plan Custodian".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "issues={:?}", report.issues);
        assert_eq!(
            report.sanitized.documents[0]
                .boxes
                .get("7.ira_sep_simple")
                .map(String::as_str),
            Some("false")
        );

        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 1);

        // Persisted Document keeps Box 7 = "G" verbatim.
        let docs = session.get_documents();
        assert_eq!(docs[0].data.get("7").map(String::as_str), Some("G"));
        assert_eq!(
            docs[0].data.get("7.ira_sep_simple").map(String::as_str),
            Some("false")
        );

        // TY2025 Form 1040 Line 5a = $20,000, Line 5b = $0, zero 1099-R Unsupported diagnostics.
        assert_eq!(
            session.graph().get_value("us.f1040.l5a"),
            &Value::Money(t4a_money::Money::from_dollars(20_000))
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l5b"),
            &Value::Money(t4a_money::Money::ZERO)
        );
        let r_diags: Vec<_> = session
            .graph()
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.ids.iter().any(|id| id.contains("us.1099-r.")))
            .collect();
        assert!(
            r_diags.is_empty(),
            "expected no 1099-R diagnostics for nontaxable code G direct rollover, got {r_diags:?}"
        );

        // Safety guard: a taxable code G rollover (Box 2a > $0) must still emit Unsupported on TY2025.
        let mut taxable_session = setup_session_2025();
        let taxable_intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "20000.00".into()),
                    ("2a".into(), "500.00".into()),
                    ("7".into(), "G".into()),
                    ("payer".into(), "Synthetic Plan Custodian".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        apply_staged_intake(&mut taxable_session, &taxable_intake).unwrap();
        let taxable_r_diags: Vec<_> = taxable_session
            .graph()
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.ids.iter().any(|id| id == "us.1099-r.0.box7"))
            .collect();
        assert!(
            !taxable_r_diags.is_empty(),
            "taxable code G rollover must still emit Unsupported on TY2025"
        );
    }

    #[test]
    fn form_1098_normalizes_us_dates_and_strips_zero_optional_boxes() {
        let mut session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "cli:agy".into(),
            documents: vec![StagedDocument {
                kind: "1098".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Summit Home Lending".into()),
                    ("1".into(), "10200.00".into()),
                    ("2".into(), "621000.00".into()),
                    ("3".into(), "07/01/20".into()),
                    ("4".into(), "0.00".into()),
                    ("5".into(), "0.00".into()),
                    ("6".into(), "0.00".into()),
                    ("7".into(), "false".into()),
                    ("11".into(), "06/01/2025".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid 1098 intake: {:?}",
            report.issues
        );
        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 1);
        let docs = session.get_documents();
        assert_eq!(
            docs[0].data.get("3").map(String::as_str),
            Some("2020-07-01")
        );
        assert_eq!(
            docs[0].data.get("11").map(String::as_str),
            Some("2025-06-01")
        );
        assert!(!docs[0].data.contains_key("4"));
        assert!(!docs[0].data.contains_key("5"));
        assert!(!docs[0].data.contains_key("6"));
        assert!(!docs[0].data.contains_key("7"));
    }

    #[test]
    fn form_5498sa_and_1099sa_normalize_account_type_and_strip_zeros() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "claude".into(),
            documents: vec![
                StagedDocument {
                    kind: "5498-sa".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "0.00".into()),
                        ("2".into(), "4300.00".into()),
                        ("3".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("5".into(), "12500.00".into()),
                        ("6".into(), "HSA".into()),
                        ("6.archer_msa".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-sa".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "500.00".into()),
                        ("2".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("5".into(), "HSA".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid SA intake: {:?}",
            report.issues
        );
        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 2);
        let docs = session.get_documents();
        let d5498 = docs.iter().find(|d| d.kind == "5498-sa").unwrap();
        assert_eq!(d5498.data.get("6.hsa").map(String::as_str), Some("true"));
        assert!(!d5498.data.contains_key("1"));
        assert!(!d5498.data.contains_key("3"));
        assert!(!d5498.data.contains_key("4"));
        assert!(!d5498.data.contains_key("6.archer_msa"));
        let d1099 = docs.iter().find(|d| d.kind == "1099-sa").unwrap();
        assert_eq!(d1099.data.get("5.hsa").map(String::as_str), Some("true"));
        assert!(!d1099.data.contains_key("2"));
        assert!(!d1099.data.contains_key("4"));
    }

    #[test]
    fn consolidated_brokerage_1099_validates_applies_all_four_kinds_and_strips_zero_optional_boxes()
    {
        let mut session = Session::new();
        session
            .new_return(t4a_session::NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        let intake = StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "claude".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-int".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("1".into(), "142.50".into()),
                        ("2".into(), "0.00".into()),
                        ("3".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("6".into(), "0.00".into()),
                        ("8".into(), "0.00".into()),
                        ("has_fatca_filing_requirement".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("1a".into(), "310.00".into()),
                        ("1b".into(), "200.00".into()),
                        ("2c".into(), "0.00".into()),
                        ("7".into(), "0.00".into()),
                        ("11".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("1d".into(), "2500.00".into()),
                        ("1e".into(), "2100.00".into()),
                        ("2".into(), "short".into()),
                        ("12".into(), "true".into()),
                        ("1g".into(), "0.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("1d".into(), "4000.00".into()),
                        ("1e".into(), "3200.00".into()),
                        ("2".into(), "long".into()),
                        ("5".into(), "true".into()),
                        ("12".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-misc".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("1".into(), "0.00".into()),
                        ("2".into(), "0.00".into()),
                        ("3".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("7".into(), "false".into()),
                        ("8".into(), "18.75".into()),
                        ("16".into(), "0.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid consolidated 1099 intake: {:?}",
            report.issues
        );
        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 4);
        let docs = session.get_documents();
        assert_eq!(docs.len(), 4);
        let d_int = docs.iter().find(|d| d.kind == "1099-int").unwrap();
        assert_eq!(d_int.data.get("1").map(String::as_str), Some("142.50"));
        assert!(!d_int.data.contains_key("2"));
        assert!(!d_int.data.contains_key("6"));
        assert!(!d_int.data.contains_key("has_fatca_filing_requirement"));
        let d_div = docs.iter().find(|d| d.kind == "1099-div").unwrap();
        assert_eq!(d_div.data.get("1a").map(String::as_str), Some("310.00"));
        assert!(!d_div.data.contains_key("2c"));
        let b_docs: Vec<_> = docs.iter().filter(|d| d.kind == "1099-b").collect();
        assert_eq!(b_docs.len(), 1);
        assert!(!b_docs[0].data.contains_key("lines.1.1e"));
        assert_eq!(
            b_docs[0]
                .data
                .get("lines.1.correct_basis")
                .map(String::as_str),
            Some("3200.00")
        );
        assert_eq!(
            b_docs[0].data.get("lines.0.1d").map(String::as_str),
            Some("2500.00")
        );
        assert!(!b_docs[0].data.contains_key("lines.0.1g"));
        let d_misc = docs.iter().find(|d| d.kind == "1099-misc").unwrap();
        assert_eq!(d_misc.data.get("8").map(String::as_str), Some("18.75"));
        assert!(!d_misc.data.contains_key("1"));
        assert!(!d_misc.data.contains_key("3"));
        assert!(!d_misc.data.contains_key("7"));
        assert!(!d_misc.data.contains_key("16"));
    }

    #[test]
    fn multiline_1099b_normalizes_detail_aliases_dates_and_entry_mode() {
        let mut session = Session::new();
        session
            .new_return(t4a_session::NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();

        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("entry_mode".into(), "individual".into()),
                        ("description".into(), "100 sh AAPL".into()),
                        ("date_acquired".into(), "03/15/2024".into()),
                        ("date_sold".into(), "2025-08-20".into()),
                        ("1d".into(), "18000.00".into()),
                        ("1e".into(), "15000.00".into()),
                        ("2".into(), "long-term".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("mode".into(), "totals".into()),
                        ("property_description".into(), "Various RSU lots".into()),
                        ("acquired_date".into(), "various".into()),
                        ("disposition_date".into(), "09/10/2025".into()),
                        ("1d".into(), "12000.00".into()),
                        ("correct_basis".into(), "10000.00".into()),
                        ("2".into(), "short".into()),
                        ("5".into(), "true".into()),
                        ("12".into(), "false".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(
            report.valid,
            "expected valid multi-line 1099-B intake: {:?}",
            report.issues
        );
        assert_eq!(
            report.accepted_documents.len(),
            1,
            "same-broker 1099-B rows must coalesce into one document"
        );
        let d0 = &report.accepted_documents[0].boxes;
        assert_eq!(
            d0.get("lines.0.entry_mode").map(String::as_str),
            Some("individual")
        );
        assert_eq!(
            d0.get("lines.0.1a").map(String::as_str),
            Some("100 sh AAPL")
        );
        assert_eq!(d0.get("lines.0.1b").map(String::as_str), Some("2024-03-15"));
        assert_eq!(d0.get("lines.0.1c").map(String::as_str), Some("2025-08-20"));
        assert_eq!(
            d0.get("lines.1.entry_mode").map(String::as_str),
            Some("summary")
        );
        assert_eq!(
            d0.get("lines.1.1a").map(String::as_str),
            Some("Various RSU lots")
        );
        assert_eq!(d0.get("lines.1.1b").map(String::as_str), Some("Various"));
        assert_eq!(d0.get("lines.1.1c").map(String::as_str), Some("2025-09-10"));

        let applied = apply_staged_intake(&mut session, &intake).unwrap();
        assert_eq!(applied.documents_added, 1);
        assert!(
            session
                .graph()
                .get_value("us.1099-b.0.entry_mode")
                .is_absent()
        );
        assert!(
            session
                .graph()
                .get_value("us.1099-b.0.boxentry_mode")
                .is_absent()
        );
        let docs = session.get_documents();
        assert_eq!(docs.len(), 1);
        assert_eq!(
            docs[0].data.get("lines.0.1a").map(String::as_str),
            Some("100 sh AAPL")
        );
        assert_eq!(
            docs[0].data.get("lines.1.entry_mode").map(String::as_str),
            Some("summary")
        );

        // Invalid entry_mode is rejected.
        let bad = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![StagedDocument {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("entry_mode".into(), "bogus_mode".into()),
                    ("1d".into(), "500.00".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };
        let bad_report = validate_staged_intake(&bad, &session);
        assert!(!bad_report.valid);
        assert!(
            bad_report
                .issues
                .iter()
                .any(|i| i.field.contains("entry_mode") && i.severity == IssueSeverity::Error)
        );
    }

    #[test]
    fn coalesces_same_broker_1099b_but_separates_distinct_brokers_and_owners() {
        let session = setup_session_2025();
        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Broker Alpha LLC".into()),
                        ("1a".into(), "10 sh AAA".into()),
                        ("1d".into(), "1000.00".into()),
                        ("1e".into(), "800.00".into()),
                        ("2".into(), "short".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec!["line 1".into()],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Broker Alpha".into()),
                        ("1a".into(), "20 sh BBB".into()),
                        ("1d".into(), "2000.00".into()),
                        ("1e".into(), "1500.00".into()),
                        ("2".into(), "long".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec!["line 2".into()],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "spouse".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Broker Alpha LLC".into()),
                        ("1a".into(), "5 sh CCC".into()),
                        ("1d".into(), "500.00".into()),
                        ("1e".into(), "400.00".into()),
                        ("2".into(), "short".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
                StagedDocument {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Broker Beta Inc".into()),
                        ("1a".into(), "30 sh DDD".into()),
                        ("1d".into(), "3000.00".into()),
                        ("1e".into(), "2500.00".into()),
                        ("2".into(), "long".into()),
                        ("12".into(), "true".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "issues: {:?}", report.issues);
        assert_eq!(report.accepted_documents.len(), 3);
        assert_eq!(report.sanitized.documents.len(), 3);
        assert_eq!(
            report.accepted_documents[0]
                .boxes
                .get("lines.0.1a")
                .map(String::as_str),
            Some("10 sh AAA")
        );
        assert_eq!(
            report.accepted_documents[0]
                .boxes
                .get("lines.1.1a")
                .map(String::as_str),
            Some("20 sh BBB")
        );
        assert_eq!(report.accepted_documents[0].confidence_notes.len(), 2);
        assert_eq!(report.accepted_documents[1].owner, "spouse");
        assert!(report.accepted_documents[1].boxes.contains_key("1a"));
        assert_eq!(
            report.accepted_documents[2]
                .boxes
                .get("payer")
                .map(String::as_str),
            Some("Broker Beta Inc")
        );
    }

    #[test]
    fn detects_exact_and_possible_duplicate_documents_and_ignores_placeholders() {
        let mut session = setup_session_2025();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Fidelity Brokerage Services LLC".into()),
                    ("1a".into(), "420.50".into()),
                    ("1b".into(), "310.00".into()),
                ]),
            })
            .unwrap();
        // Blank placeholder should never match anything.
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("payer".into(), "Placeholder Bank".into())]),
            })
            .unwrap();

        let intake = StagedIntake {
            schema_version: STAGED_SCHEMA_VERSION,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![
                // Exact duplicate (payer wording variation)
                StagedDocument {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Fidelity".into()),
                        ("1a".into(), "420.50".into()),
                        ("1b".into(), "310.00".into()),
                        ("2a".into(), "0.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                // Possible duplicate (same payer, different amounts)
                StagedDocument {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Fidelity Investments".into()),
                        ("1a".into(), "500.00".into()),
                        ("1b".into(), "350.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                // Possible duplicate (different payer, identical amounts)
                StagedDocument {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Vanguard".into()),
                        ("1a".into(), "420.50".into()),
                        ("1b".into(), "310.00".into()),
                    ]),
                    confidence_notes: vec![],
                },
                // Not a duplicate of blank placeholder 1099-INT
                StagedDocument {
                    kind: "1099-int".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Placeholder Bank".into()),
                        ("1".into(), "88.25".into()),
                    ]),
                    confidence_notes: vec![],
                },
                // Intra-draft exact duplicate of index 3
                StagedDocument {
                    kind: "1099-int".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Placeholder Bank".into()),
                        ("1".into(), "88.25".into()),
                    ]),
                    confidence_notes: vec![],
                },
            ],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(&intake, &session);
        assert!(report.valid, "duplicates must warn, not fail validation");
        assert_eq!(report.duplicates.len(), 4);
        assert_eq!(report.duplicates[0].staged_index, 0);
        assert_eq!(report.duplicates[0].confidence, DuplicateConfidence::Exact);
        assert_eq!(report.duplicates[1].staged_index, 1);
        assert_eq!(
            report.duplicates[1].confidence,
            DuplicateConfidence::Possible
        );
        assert_eq!(report.duplicates[2].staged_index, 2);
        assert_eq!(
            report.duplicates[2].confidence,
            DuplicateConfidence::Possible
        );
        assert_eq!(report.duplicates[3].staged_index, 4);
        assert_eq!(report.duplicates[3].confidence, DuplicateConfidence::Exact);
        assert_eq!(report.duplicates[3].existing_doc_id, "staged:3");
    }
}
