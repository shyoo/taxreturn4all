//! Year-over-year comparison between a prior-year `.t4a` return and the current [`Session`].
//!
//! All monetary values and deltas are computed using exact integer cents via [`t4a_money::Money`]
//! without floating-point arithmetic, formatted as fixed-decimal strings (`"1234.56"`,
//! `"-3000.00"`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use t4a_extract::extract_document;
use t4a_money::Money;
use t4a_session::{CryptoError, JurisdictionSummary, Session, SessionError, requires_passphrase};

use crate::ImportError;
use crate::csv_1099b::parse_money;
use crate::prior_year::detect_prior_tax_year_from_pdf;

/// Section grouping for a year-over-year comparison row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YoyCategory {
    Income,
    Deductions,
    TaxAndCredits,
    Payments,
    State,
}

/// A single comparable line across prior and current tax years.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearOverYearLine {
    pub id: String,
    pub label: String,
    pub category: YoyCategory,
    pub prior_value: Option<String>,
    pub current_value: Option<String>,
    pub delta: Option<String>,
}

/// Complete year-over-year comparison across Federal lines and active State summaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearOverYearComparison {
    pub prior_tax_year: u32,
    pub current_tax_year: u32,
    pub lines: Vec<YearOverYearLine>,
}

struct FederalLineSpec {
    id: &'static str,
    label: &'static str,
    category: YoyCategory,
    always_include: bool,
}

const FEDERAL_LINE_SPECS: &[FederalLineSpec] = &[
    FederalLineSpec {
        id: "us.f1040.l1a",
        label: "Wages",
        category: YoyCategory::Income,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l2b",
        label: "Taxable Interest",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l3b",
        label: "Ordinary Dividends",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l7a",
        label: "Capital Gain or (Loss)",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l8",
        label: "Additional Income",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l9",
        label: "Total Income",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l10",
        label: "Adjustments",
        category: YoyCategory::Income,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l11b",
        label: "AGI",
        category: YoyCategory::Income,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l12e",
        label: "Standard / Itemized Deduction",
        category: YoyCategory::Deductions,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.charity_non_itemizer",
        label: "Non-Itemizer Charity",
        category: YoyCategory::Deductions,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l13a",
        label: "QBI Deduction",
        category: YoyCategory::Deductions,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l13b",
        label: "Schedule 1-A Deductions",
        category: YoyCategory::Deductions,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l14",
        label: "Total Deductions",
        category: YoyCategory::Deductions,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l15",
        label: "Taxable Income",
        category: YoyCategory::Deductions,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l16",
        label: "Regular Tax",
        category: YoyCategory::TaxAndCredits,
        always_include: false,
    },
    FederalLineSpec {
        id: "us.f1040.l24",
        label: "Total Tax",
        category: YoyCategory::TaxAndCredits,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l25d",
        label: "Federal Withholding",
        category: YoyCategory::Payments,
        always_include: true,
    },
    FederalLineSpec {
        id: "us.f1040.l33",
        label: "Total Payments",
        category: YoyCategory::Payments,
        always_include: false,
    },
];

/// Compares a prior-year [`Session`] against the active/current [`Session`].
pub fn compare_sessions(
    prior: &Session,
    current: &Session,
) -> Result<YearOverYearComparison, ImportError> {
    let prior_summary = prior.get_summary()?;
    let current_summary = current.get_summary()?;

    let mut lines = Vec::new();

    for spec in FEDERAL_LINE_SPECS {
        let prior_money = read_federal_money(prior, spec.id, spec.always_include);
        let current_money = read_federal_money(current, spec.id, spec.always_include);
        let include = spec.always_include
            || prior_money.is_some_and(|m| !m.is_zero())
            || current_money.is_some_and(|m| !m.is_zero());
        if include {
            lines.push(build_money_line(
                spec.id,
                spec.label,
                spec.category,
                prior_money,
                current_money,
            ));
        }
    }

    let prior_fed = prior_summary.jurisdictions.iter().find(|j| j.id == "us");
    let current_fed = current_summary.jurisdictions.iter().find(|j| j.id == "us");
    let prior_fed_ro = prior_fed.and_then(|j| parse_money(&j.refund_or_owed).ok());
    let current_fed_ro = current_fed.and_then(|j| parse_money(&j.refund_or_owed).ok());
    lines.push(build_money_line(
        "us.summary.refund_or_owed",
        "Federal Refund / (Owed)",
        YoyCategory::Payments,
        prior_fed_ro,
        current_fed_ro,
    ));

    let mut state_map: BTreeMap<
        String,
        (Option<&JurisdictionSummary>, Option<&JurisdictionSummary>),
    > = BTreeMap::new();
    for j in prior_summary.jurisdictions.iter().filter(|j| j.id != "us") {
        state_map.entry(j.id.clone()).or_default().0 = Some(j);
    }
    for j in current_summary
        .jurisdictions
        .iter()
        .filter(|j| j.id != "us")
    {
        state_map.entry(j.id.clone()).or_default().1 = Some(j);
    }

    for (state_id, (prior_state, current_state)) in state_map {
        let label = current_state
            .or(prior_state)
            .map(|j| j.label.as_str())
            .unwrap_or(&state_id);

        let prior_agi = prior_state
            .and_then(|j| j.agi.as_deref())
            .and_then(|s| parse_money(s).ok());
        let current_agi = current_state
            .and_then(|j| j.agi.as_deref())
            .and_then(|s| parse_money(s).ok());
        lines.push(build_money_line(
            format!("{state_id}.summary.agi"),
            format!("{label} AGI"),
            YoyCategory::State,
            prior_agi,
            current_agi,
        ));

        let prior_tax = prior_state.and_then(|j| parse_money(&j.total_tax).ok());
        let current_tax = current_state.and_then(|j| parse_money(&j.total_tax).ok());
        lines.push(build_money_line(
            format!("{state_id}.summary.total_tax"),
            format!("{label} Total Tax"),
            YoyCategory::State,
            prior_tax,
            current_tax,
        ));

        let prior_ro = prior_state.and_then(|j| parse_money(&j.refund_or_owed).ok());
        let current_ro = current_state.and_then(|j| parse_money(&j.refund_or_owed).ok());
        lines.push(build_money_line(
            format!("{state_id}.summary.refund_or_owed"),
            format!("{label} Refund / (Owed)"),
            YoyCategory::State,
            prior_ro,
            current_ro,
        ));
    }

    Ok(YearOverYearComparison {
        prior_tax_year: prior.handle().tax_year,
        current_tax_year: current.handle().tax_year,
        lines,
    })
}

/// Opens a prior-year `.t4a` file (plaintext JSON or encrypted) or a flattened tax
/// return `.pdf` and compares it against the active `current` [`Session`].
pub fn compare_with_prior_file(
    path: &Path,
    passphrase: Option<&str>,
    current: &Session,
) -> Result<YearOverYearComparison, ImportError> {
    let raw_bytes = fs::read(path).map_err(|e| ImportError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    let filename = path.file_name().and_then(|n| n.to_str());
    compare_with_prior_bytes(&raw_bytes, filename, passphrase, current)
}

/// Compares in-memory prior-year `.t4a` (`T4A_ENC_02`, `T4A_ENC_01`, or plaintext JSON)
/// or `.pdf` bytes against the active `current` [`Session`].
pub fn compare_with_prior_bytes(
    raw_bytes: &[u8],
    filename: Option<&str>,
    passphrase: Option<&str>,
    current: &Session,
) -> Result<YearOverYearComparison, ImportError> {
    let is_pdf = raw_bytes.starts_with(b"%PDF-")
        || filename.is_some_and(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        });
    if is_pdf {
        return compare_with_prior_pdf_bytes(raw_bytes, current);
    }

    if requires_passphrase(raw_bytes) && passphrase.is_none_or(str::is_empty) {
        return Err(ImportError::PassphraseRequired);
    }

    let mut prior = Session::new();
    match prior.open_return_bytes(raw_bytes, passphrase) {
        Ok(_) => {}
        Err(SessionError::Crypto(CryptoError::PassphraseRequired)) => {
            return Err(ImportError::PassphraseRequired);
        }
        Err(err) => return Err(ImportError::Session(err)),
    }

    compare_sessions(&prior, current)
}

fn compare_with_prior_pdf_bytes(
    bytes: &[u8],
    current: &Session,
) -> Result<YearOverYearComparison, ImportError> {
    let doc = t4a_pdf::load_mem(bytes).map_err(|e| ImportError::Pdf(e.to_string()))?;
    let output = extract_document(&doc).map_err(|e| ImportError::Pdf(e.to_string()))?;
    if output.pages_recognised == 0 {
        return Err(ImportError::Pdf(
            "no recognized Form 1040 or tax return pages found in prior-year PDF".into(),
        ));
    }

    let prior_tax_year = detect_prior_tax_year_from_pdf(&doc, output.tax_year);
    let current_summary = current.get_summary()?;

    let mut lines = Vec::new();
    for spec in FEDERAL_LINE_SPECS {
        let prior_money = read_prior_pdf_federal_money(&output.values, spec.id);
        let current_money = read_federal_money(current, spec.id, spec.always_include);
        let include = spec.always_include
            || prior_money.is_some_and(|m| !m.is_zero())
            || current_money.is_some_and(|m| !m.is_zero());
        if include {
            lines.push(build_money_line(
                spec.id,
                spec.label,
                spec.category,
                prior_money,
                current_money,
            ));
        }
    }

    let prior_fed_ro = read_prior_pdf_refund_or_owed(&output.values);
    let current_fed = current_summary.jurisdictions.iter().find(|j| j.id == "us");
    let current_fed_ro = current_fed.and_then(|j| parse_money(&j.refund_or_owed).ok());
    lines.push(build_money_line(
        "us.summary.refund_or_owed",
        "Federal Refund / (Owed)",
        YoyCategory::Payments,
        prior_fed_ro,
        current_fed_ro,
    ));

    for j in current_summary
        .jurisdictions
        .iter()
        .filter(|j| j.id != "us")
    {
        let current_agi = j.agi.as_deref().and_then(|s| parse_money(s).ok());
        lines.push(build_money_line(
            format!("{}.summary.agi", j.id),
            format!("{} AGI", j.label),
            YoyCategory::State,
            None,
            current_agi,
        ));

        let current_tax = parse_money(&j.total_tax).ok();
        lines.push(build_money_line(
            format!("{}.summary.total_tax", j.id),
            format!("{} Total Tax", j.label),
            YoyCategory::State,
            None,
            current_tax,
        ));

        let current_ro = parse_money(&j.refund_or_owed).ok();
        lines.push(build_money_line(
            format!("{}.summary.refund_or_owed", j.id),
            format!("{} Refund / (Owed)", j.label),
            YoyCategory::State,
            None,
            current_ro,
        ));
    }

    Ok(YearOverYearComparison {
        prior_tax_year,
        current_tax_year: current.handle().tax_year,
        lines,
    })
}

fn read_prior_pdf_federal_money(values: &BTreeMap<String, String>, id: &str) -> Option<Money> {
    let raw = values.get(id).or_else(|| {
        if id == "us.f1040.l11b" {
            values
                .get("us.f1040.l11")
                .or_else(|| values.get("us.f1040.l11a"))
        } else {
            None
        }
    })?;
    parse_money(raw).ok()
}

fn read_prior_pdf_refund_or_owed(values: &BTreeMap<String, String>) -> Option<Money> {
    let overpaid = values.get("us.f1040.l34").and_then(|s| parse_money(s).ok());
    let owed = values.get("us.f1040.l37").and_then(|s| parse_money(s).ok());
    match (overpaid, owed) {
        (Some(ref_amt), _) if ref_amt > Money::ZERO => Some(ref_amt),
        (_, Some(owed_amt)) if owed_amt > Money::ZERO => Some(-owed_amt),
        (Some(Money::ZERO), _) | (_, Some(Money::ZERO)) => Some(Money::ZERO),
        _ => None,
    }
}

fn read_federal_money(session: &Session, id: &str, always_include: bool) -> Option<Money> {
    let val = session.graph().get_value(id).as_money();
    if val.is_some() {
        return val;
    }
    if always_include && session.graph().derived_defs().contains_key(id) {
        Some(Money::ZERO)
    } else {
        None
    }
}

fn build_money_line(
    id: impl Into<String>,
    label: impl Into<String>,
    category: YoyCategory,
    prior: Option<Money>,
    current: Option<Money>,
) -> YearOverYearLine {
    let delta = match (prior, current) {
        (Some(p), Some(c)) => c.checked_sub(p).map(|d| d.to_string()),
        _ => None,
    };
    YearOverYearLine {
        id: id.into(),
        label: label.into(),
        category,
        prior_value: prior.map(|m| m.to_string()),
        current_value: current.map(|m| m.to_string()),
        delta,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_session::{
        AddDocumentRequest, NewReturnRequest, SaveProtection, SetFactRequest,
        encrypt_with_passphrase,
    };

    #[test]
    fn compare_with_prior_bytes_handles_v2_app_envelope_v2_passphrase_v1_and_json() {
        let mut prior = Session::new();
        prior
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        prior
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        prior
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "50000.00".into())]),
            })
            .unwrap();

        let mut current = Session::new();
        current
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec![],
            })
            .unwrap();
        current
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        current
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "62000.00".into())]),
            })
            .unwrap();

        let expected = compare_sessions(&prior, &current).unwrap();

        // T4A_ENC_02 mode 0x01 opens without passphrase
        let app_bytes = prior.save_return_bytes(None).unwrap();
        let cmp_app =
            compare_with_prior_bytes(&app_bytes, Some("prior.t4a"), None, &current).unwrap();
        assert_eq!(cmp_app, expected);
        let wages = cmp_app
            .lines
            .iter()
            .find(|l| l.id == "us.f1040.l1a")
            .unwrap();
        assert_eq!(wages.delta.as_deref(), Some("12000.00"));

        // T4A_ENC_02 mode 0x02 requires passphrase
        let pw = "yoy-v2-secret";
        let pw_bytes = prior.save_return_bytes(Some(pw)).unwrap();
        assert_eq!(
            compare_with_prior_bytes(&pw_bytes, None, None, &current).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert_eq!(
            compare_with_prior_bytes(&pw_bytes, None, Some(""), &current).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert!(matches!(
            compare_with_prior_bytes(&pw_bytes, None, Some("wrong"), &current).unwrap_err(),
            ImportError::Session(_)
        ));
        assert_eq!(
            compare_with_prior_bytes(&pw_bytes, None, Some(pw), &current).unwrap(),
            expected
        );

        // Plaintext JSON and legacy T4A_ENC_01
        let plain_bytes = prior
            .save_return_bytes_with_protection(SaveProtection::PlaintextJson)
            .unwrap();
        assert_eq!(
            compare_with_prior_bytes(&plain_bytes, None, None, &current).unwrap(),
            expected
        );

        let v1_bytes = encrypt_with_passphrase(&plain_bytes, pw).unwrap();
        assert_eq!(
            compare_with_prior_bytes(&v1_bytes, None, None, &current).unwrap_err(),
            ImportError::PassphraseRequired
        );
        assert_eq!(
            compare_with_prior_bytes(&v1_bytes, None, Some(pw), &current).unwrap(),
            expected
        );
    }
}
