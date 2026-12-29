//! Form 1040-X (Amended U.S. Individual Income Tax Return) reconciliation and PDF export.
//!
//! Strictly implements `research/specs/2025/us/f1040x.md` from primary IRS sources:
//! - `irs.f1040x.2025` (Rev. December 2025) and `irs.i1040x.2025`
//! - `irs.dft.f1040x.2026` and `irs.dft.i1040x.2026` (computation supported; PDF export gated off)

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use t4a_graph::{Diagnostic, Severity, Value};
use t4a_money::Money;
use t4a_pdf::{Cover, FieldMap, assemble, fill};
use t4a_tax_kernel::core_forms::{
    compute_amendment_line, compute_amendment_settlement, compute_f1040_nonrefundable_credit_cap,
};

use crate::export::{
    active_states_for_session, find_repo_root, resolve_form_pdf_path, resolve_identity_field,
    validate_household_export,
};
use crate::session::{Session, SessionError};
use crate::types::{ExportPdfRequest, ExportPdfResponse};

const CITE_1040X_2025: &str = "irs.f1040x.2025, pp. 1-2; irs.i1040x.2025, pp. 7-10";
const CITE_1040X_2026: &str = "irs.dft.f1040x.2026, pp. 2-3 (Draft)";

/// User-supplied reconciliation inputs for Form 1040-X (`Lines 16, 18, 23, Part II`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AmendInputs {
    /// Tax paid with the original return (`Line 16`, excluding interest/penalties).
    #[serde(default)]
    pub tax_paid_with_original: Money,
    /// Additional tax paid after the original return was filed (`Line 16`, excluding interest/penalties).
    #[serde(default)]
    pub additional_tax_paid: Money,
    /// Extension payment (`Form 4868` / `2350`). Defaults to amended `Schedule 3 line 10`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_payment: Option<Money>,
    /// Overpayment shown on original return (`Line 18`, excluding interest received).
    /// Defaults to `original.graph().get_value("us.f1040.l34")`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_overpayment_received: Option<Money>,
    /// Amount of `Line 21` overpayment applied to next year's estimated tax (`Line 23`).
    #[serde(default)]
    pub apply_to_next_year_est: Money,
    /// Part II — Explanation of Changes (required for filing Form 1040-X).
    #[serde(default)]
    pub explanation: String,
    /// Optional non-dependent qualifying child name when HOH/QSS, or spouse name when MFS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualifying_name: Option<String>,
}

/// One reconciled line on Form 1040-X (`Columns A, B, C` or single-column payment/refund lines).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmendLine {
    pub line: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col_a: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col_b: Option<Money>,
    pub col_c: Money,
    pub citation: String,
}

/// Complete Form 1040-X computation result comparing an original return to the active amended return.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmendReturnView {
    pub tax_year: u32,
    pub filing_status_original: String,
    pub filing_status_amended: String,
    pub tax_method: String,
    pub lines: Vec<AmendLine>,
    /// Line 20 — Amount you owe (`max(0, Line 11C - Line 19)`).
    pub amount_you_owe: Money,
    /// Line 21 — Amount overpaid on amended return (`max(0, Line 19 - Line 11C)`).
    pub overpayment: Money,
    /// Line 22 — Amount of Line 21 refunded to you (`Line 21 - Line 23`).
    pub refund: Money,
    /// Line 23 — Amount of Line 21 applied to next year's estimated tax.
    pub applied_to_estimated_tax: Money,
    /// Part I Line 25 — Dependent children living with taxpayer > half year (`[A, B, C]`).
    pub dependents_children_counts: [i64; 3],
    /// Part I Line 27 — Other dependents (`[A, B, C]`).
    pub dependents_other_counts: [i64; 3],
    /// Part II Explanation of Changes.
    pub explanation: String,
    /// Paper-filing IRS service center address (`irs.i1040x.2025` p. 12).
    pub mailing_address: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub export_ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_blocked_reason: Option<String>,
}

fn graph_money(session: &Session, id: &str) -> Money {
    session
        .graph()
        .get_value(id)
        .as_money()
        .unwrap_or(Money::ZERO)
}

fn filing_status_str(session: &Session) -> String {
    session
        .graph()
        .get_value("us.filing_status")
        .as_str()
        .unwrap_or("single")
        .to_ascii_lowercase()
}

fn unfloored_taxable_income(session: &Session, total_ded: Money) -> Money {
    graph_money(session, "us.f1040.l11a") - total_ded
}

fn line15_refundable_credits(session: &Session) -> Money {
    let l28 = graph_money(session, "us.f1040.l28");
    let l29 = graph_money(session, "us.f1040.l29");
    let l30 = graph_money(session, "us.f1040.l30");
    let l31 = graph_money(session, "us.f1040.l31");
    let ext = graph_money(session, "us.sch3.l10");
    let excess_ss = graph_money(session, "us.sch3.l11");
    (l28 + l29 + l30 + l31 - ext - excess_ss).non_negative()
}

fn tax_method_label(session: &Session) -> String {
    let g = session.graph();
    let total_tax = graph_money(session, "us.f1040.l16");
    if total_tax.is_zero() {
        return String::new();
    }
    if g.get_value("us.f8615.active").as_bool() == Some(true)
        || graph_money(session, "us.f8615.tax") > Money::ZERO
    {
        return "F8615.".into();
    }
    if g.get_value("us.f2555.filed").as_bool() == Some(true)
        || graph_money(session, "us.f2555.l45") > Money::ZERO
    {
        return "FEITW.".into();
    }
    if g.get_value("us.tax_calc.needs_schd_ws").as_bool() == Some(true) {
        return "Sch D.".into();
    }
    if g.get_value("us.tax_calc.eligible_qdcgt").as_bool() == Some(true)
        || graph_money(session, "us.f1040.ws.qdcgt.l4") > Money::ZERO
    {
        return "QDCGTW.".into();
    }
    let taxable = graph_money(session, "us.f1040.l15");
    if taxable < Money::from_dollars(100_000) && session.handle().tax_year == 2025 {
        "Table.".into()
    } else {
        "TCW.".into()
    }
}

fn dependent_counts(session: &Session) -> (i64, i64) {
    let g = session.graph();
    let total = g
        .get_value("us.dependents.count")
        .as_integer()
        .or_else(|| g.get_value("us.dependents.total").as_integer())
        .unwrap_or(0)
        .max(0);
    let mut children = 0_i64;
    let mut found_person_child_info = false;
    for i in 0..10 {
        let months = g
            .get_value(&format!("us.person.{i}.months_lived_with_taxpayer"))
            .as_integer();
        let rel = match g.get_value(&format!("us.person.{i}.relationship")) {
            Value::Enum(s) | Value::Text(s) => Some(s.as_str()),
            _ => None,
        };
        if months.is_some() || rel.is_some() {
            found_person_child_info = true;
            let is_dep = g
                .get_value(&format!("us.person.{i}.is_dependent"))
                .as_bool()
                .unwrap_or(true);
            let is_child_rel = matches!(
                rel,
                Some("son" | "daughter" | "stepchild" | "foster_child" | "adopted_child" | "child")
            );
            if is_dep && is_child_rel && months.unwrap_or(0) > 6 {
                children += 1;
            }
        }
    }
    if !found_person_child_info {
        children = g
            .get_value("us.dependents.ctc_count")
            .as_integer()
            .unwrap_or(0)
            .clamp(0, total);
    } else {
        children = children.min(total);
    }
    (children, (total - children).max(0))
}

/// Paper-filing Form 1040-X address per `irs.i1040x.2025` p. 12 ("Where To File").
fn form_1040x_mailing_address(session: &Session) -> Vec<String> {
    let g = session.graph();
    let has_2555 = g.get_value("us.f2555.filed").as_bool() == Some(true)
        || graph_money(session, "us.f2555.l45") > Money::ZERO;
    let raw_state = session
        .save_file()
        .facts
        .get("id.address.state")
        .and_then(|v| match v {
            Value::Text(s) | Value::Enum(s) => Some(s.to_ascii_uppercase()),
            _ => None,
        });
    let state = raw_state.or_else(|| {
        active_states_for_session(session)
            .first()
            .map(|s| s.to_ascii_uppercase())
    });

    if has_2555 || matches!(state.as_deref(), Some("PR" | "GU" | "VI" | "AS" | "MP")) {
        return vec![
            "Department of the Treasury".into(),
            "Internal Revenue Service".into(),
            "Austin, TX 73301-0215".into(),
        ];
    }

    match state.as_deref() {
        Some("AL" | "AR" | "FL" | "GA" | "LA" | "MS" | "OK" | "TX") => vec![
            "Department of the Treasury".into(),
            "Internal Revenue Service".into(),
            "Austin, TX 73301-0052".into(),
        ],
        Some(
            "AK" | "AZ" | "CA" | "CO" | "HI" | "ID" | "IA" | "KS" | "MI" | "MT" | "NE" | "NV"
            | "NM" | "ND" | "OH" | "OR" | "SD" | "UT" | "WA" | "WY",
        ) => vec![
            "Department of the Treasury".into(),
            "Internal Revenue Service".into(),
            "Ogden, UT 84201-0052".into(),
        ],
        Some(
            "CT" | "DE" | "DC" | "IL" | "IN" | "KY" | "ME" | "MD" | "MA" | "MN" | "MO" | "NH"
            | "NJ" | "NY" | "NC" | "PA" | "RI" | "SC" | "TN" | "VT" | "VA" | "WV" | "WI",
        ) => vec![
            "Department of the Treasury".into(),
            "Internal Revenue Service".into(),
            "Kansas City, MO 64999-0052".into(),
        ],
        _ => vec![
            "Use the address for your state in the Instructions for Form 1040-X".into(),
            "(Rev. December 2025), page 12, \"Where To File\".".into(),
        ],
    }
}

fn col_line(line: &str, label: &str, col_a: Money, col_c: Money, citation: &str) -> AmendLine {
    AmendLine {
        line: line.into(),
        label: label.into(),
        col_a: Some(col_a),
        col_b: Some(Money::from_cents(compute_amendment_line(
            col_a.cents(),
            col_c.cents(),
        ))),
        col_c,
        citation: citation.into(),
    }
}

fn single_line(line: &str, label: &str, col_c: Money, citation: &str) -> AmendLine {
    AmendLine {
        line: line.into(),
        label: label.into(),
        col_a: None,
        col_b: None,
        col_c,
        citation: citation.into(),
    }
}

impl Session {
    /// Computes a Form 1040-X reconciliation comparing `original` (as originally filed/adjusted)
    /// against `self` (the corrected amended return). Works for both TY2025 and TY2026 returns.
    pub fn compute_amendment(
        &self,
        original: &Session,
        inputs: &AmendInputs,
    ) -> Result<AmendReturnView, SessionError> {
        let orig_year = original.handle().tax_year;
        let amend_year = self.handle().tax_year;
        if orig_year != amend_year {
            return Err(SessionError::Graph(format!(
                "Form 1040-X requires original ({orig_year}) and amended ({amend_year}) returns to share the same tax year"
            )));
        }
        if !matches!(amend_year, 2025 | 2026) {
            return Err(SessionError::UnsupportedJurisdiction {
                jurisdiction: "us.f1040x".into(),
                tax_year: amend_year,
            });
        }

        let cite = if amend_year == 2025 {
            CITE_1040X_2025
        } else {
            CITE_1040X_2026
        };

        let fs_orig = filing_status_str(original);
        let fs_amend = filing_status_str(self);
        let mut diagnostics = Vec::new();

        for d in original.get_diagnostics()? {
            if matches!(d.severity, Severity::Error | Severity::Unsupported) {
                diagnostics.push(Diagnostic {
                    message: format!("Original return blocker: {}", d.message),
                    ..d
                });
            }
        }
        for d in self.get_diagnostics()? {
            if matches!(d.severity, Severity::Error | Severity::Unsupported) {
                diagnostics.push(Diagnostic {
                    message: format!("Amended return blocker: {}", d.message),
                    ..d
                });
            }
        }

        if fs_orig == "mfj" && matches!(fs_amend.as_str(), "mfs" | "single") {
            diagnostics.push(Diagnostic::warning(
                "Changing filing status from Married Filing Jointly to separate after the original due date is generally not permitted",
                vec!["us.filing_status".into()],
                Some("irs.i1040x.2025, p. 6".into()),
            ));
        }

        if inputs.tax_paid_with_original.is_negative() || inputs.additional_tax_paid.is_negative() {
            diagnostics.push(Diagnostic::error(
                "Line 16 tax payments cannot be negative (exclude penalties and interest)",
                vec!["us.f1040x.l16".into()],
                Some("irs.i1040x.2025, p. 9".into()),
            ));
        }
        if inputs.extension_payment.is_some_and(|m| m.is_negative()) {
            diagnostics.push(Diagnostic::error(
                "Extension payment cannot be negative",
                vec!["us.f1040x.l16".into()],
                Some("irs.i1040x.2025, p. 9".into()),
            ));
        }
        if inputs
            .prior_overpayment_received
            .is_some_and(|m| m.is_negative())
        {
            diagnostics.push(Diagnostic::error(
                "Line 18 prior overpayment cannot be negative",
                vec!["us.f1040x.l18".into()],
                Some("irs.i1040x.2025, p. 10".into()),
            ));
        }

        let l1_a = graph_money(original, "us.f1040.l11a");
        let l1_c = graph_money(self, "us.f1040.l11a");

        let mut lines = Vec::new();
        lines.push(col_line("1", "Adjusted gross income", l1_a, l1_c, cite));

        let (total_ded_a, total_ded_c, qbi_13a_a, qbi_13a_c, sch1a_13b_a, sch1a_13b_c) =
            if amend_year == 2025 {
                let d_a = graph_money(original, "us.f1040.l12e");
                let d_c = graph_money(self, "us.f1040.l12e");
                lines.push(col_line(
                    "2",
                    "Itemized deductions or standard deduction",
                    d_a,
                    d_c,
                    cite,
                ));
                let l3_a = l1_a - d_a;
                let l3_c = l1_c - d_c;
                lines.push(col_line(
                    "3",
                    "Subtract line 2 from line 1",
                    l3_a,
                    l3_c,
                    cite,
                ));

                let qbi_a = graph_money(original, "us.f1040.l13a");
                let qbi_c = graph_money(self, "us.f1040.l13a");
                lines.push(col_line(
                    "4a",
                    "Qualified business income deduction",
                    qbi_a,
                    qbi_c,
                    cite,
                ));

                let s1a_a = graph_money(original, "us.f1040.l13b");
                let s1a_c = graph_money(self, "us.f1040.l13b");
                lines.push(col_line(
                    "4b",
                    "Schedule 1-A deductions (tips, overtime, car loan interest, seniors)",
                    s1a_a,
                    s1a_c,
                    cite,
                ));

                (
                    d_a + qbi_a + s1a_a,
                    d_c + qbi_c + s1a_c,
                    qbi_a,
                    qbi_c,
                    s1a_a,
                    s1a_c,
                )
            } else {
                let l2a_a = graph_money(original, "us.f1040.l12e");
                let l2a_c = graph_money(self, "us.f1040.l12e");
                lines.push(col_line(
                    "2a",
                    "Itemized deductions or standard deduction",
                    l2a_a,
                    l2a_c,
                    cite,
                ));
                let l2b_a = graph_money(original, "us.f1040.charity_non_itemizer");
                let l2b_c = graph_money(self, "us.f1040.charity_non_itemizer");
                lines.push(col_line(
                    "2b",
                    "Charitable contribution deduction for non-itemizers",
                    l2b_a,
                    l2b_c,
                    cite,
                ));
                let l2c_a = l2a_a + l2b_a;
                let l2c_c = l2a_c + l2b_c;
                lines.push(col_line("2c", "Add lines 2a and 2b", l2c_a, l2c_c, cite));

                let l3_a = l1_a - l2c_a;
                let l3_c = l1_c - l2c_c;
                lines.push(col_line(
                    "3",
                    "Subtract line 2c from line 1",
                    l3_a,
                    l3_c,
                    cite,
                ));

                let s1a_a = graph_money(original, "us.f1040.l13b");
                let s1a_c = graph_money(self, "us.f1040.l13b");
                lines.push(col_line(
                    "4a",
                    "Schedule 1-A deductions (tips, overtime, car loan interest, seniors)",
                    s1a_a,
                    s1a_c,
                    cite,
                ));

                let qbi_a = graph_money(original, "us.f1040.l13a");
                let qbi_c = graph_money(self, "us.f1040.l13a");
                lines.push(col_line(
                    "4b",
                    "Qualified business income deduction",
                    qbi_a,
                    qbi_c,
                    cite,
                ));

                (
                    l2c_a + qbi_a + s1a_a,
                    l2c_c + qbi_c + s1a_c,
                    qbi_a,
                    qbi_c,
                    s1a_a,
                    s1a_c,
                )
            };

        // Line 5 (`irs.i1040x.2025` p. 8): Columns A/B can be negative if Lines 1-4b changed
        // (showing true negative loss instead of $0), while Column C is floored at $0.
        let income_ded_changed = l1_a != l1_c
            || total_ded_a != total_ded_c
            || qbi_13a_a != qbi_13a_c
            || sch1a_13b_a != sch1a_13b_c;
        let l5_unfloored_a = unfloored_taxable_income(original, total_ded_a);
        let l5_a = if income_ded_changed && l5_unfloored_a.is_negative() {
            l5_unfloored_a
        } else {
            graph_money(original, "us.f1040.l15")
        };
        let l5_c = graph_money(self, "us.f1040.l15");
        lines.push(col_line("5", "Taxable income", l5_a, l5_c, cite));

        // Tax Liability: Lines 6–11
        let l6_a = graph_money(original, "us.f1040.l16") + graph_money(original, "us.f1040.l17");
        let l6_c = graph_money(self, "us.f1040.l16") + graph_money(self, "us.f1040.l17");
        lines.push(col_line("6", "Tax", l6_a, l6_c, cite));

        let l7_a = graph_money(original, "us.f1040.l21");
        let l7_c = graph_money(self, "us.f1040.l21");
        lines.push(col_line("7", "Nonrefundable credits", l7_a, l7_c, cite));

        let l8_a = Money::from_cents(
            compute_f1040_nonrefundable_credit_cap(l6_a.cents(), l7_a.cents())
                .tax_after_credits_cents,
        );
        let l8_c = Money::from_cents(
            compute_f1040_nonrefundable_credit_cap(l6_c.cents(), l7_c.cents())
                .tax_after_credits_cents,
        );
        lines.push(col_line(
            "8",
            "Subtract line 7 from line 6",
            l8_a,
            l8_c,
            cite,
        ));

        let l10_a = graph_money(original, "us.f1040.l23");
        let l10_c = graph_money(self, "us.f1040.l23");
        lines.push(col_line("10", "Other taxes", l10_a, l10_c, cite));

        let total_tax_c = if amend_year == 2025 {
            let l11_a = l8_a + l10_a;
            let l11_c = l8_c + l10_c;
            lines.push(col_line("11", "Total tax", l11_a, l11_c, cite));
            l11_c
        } else {
            let l11a_a = l8_a + l10_a;
            let l11a_c = l8_c + l10_c;
            lines.push(col_line(
                "11a",
                "Add lines 8 and 10 (total tax)",
                l11a_a,
                l11a_c,
                cite,
            ));
            lines.push(col_line(
                "11b",
                "Form 1062 line 15",
                Money::ZERO,
                Money::ZERO,
                cite,
            ));
            lines.push(col_line(
                "11c",
                "Add lines 11a and 11b",
                l11a_a,
                l11a_c,
                cite,
            ));
            l11a_c
        };

        // Payments: Lines 12–17
        let l12_a = graph_money(original, "us.f1040.l25d") + graph_money(original, "us.sch3.l11");
        let l12_c = graph_money(self, "us.f1040.l25d") + graph_money(self, "us.sch3.l11");
        lines.push(col_line(
            "12",
            "Federal income tax withheld and excess SS/RRTA withheld",
            l12_a,
            l12_c,
            cite,
        ));

        let l13_a = graph_money(original, "us.f1040.l26");
        let l13_c = graph_money(self, "us.f1040.l26");
        lines.push(col_line("13", "Estimated tax payments", l13_a, l13_c, cite));

        let l14_a = graph_money(original, "us.f1040.l27a");
        let l14_c = graph_money(self, "us.f1040.l27a");
        lines.push(col_line(
            "14",
            "Earned income credit (EIC)",
            l14_a,
            l14_c,
            cite,
        ));

        let l15_a = line15_refundable_credits(original);
        let l15_c = line15_refundable_credits(self);
        lines.push(col_line("15", "Refundable credits", l15_a, l15_c, cite));

        let extension_paid = inputs
            .extension_payment
            .unwrap_or_else(|| graph_money(self, "us.sch3.l10"));
        let l16 = extension_paid + inputs.tax_paid_with_original + inputs.additional_tax_paid;
        lines.push(single_line(
            "16",
            "Paid with extension, original return, and after filing",
            l16,
            cite,
        ));

        let total_payments = if amend_year == 2025 {
            let l17 = l12_c + l13_c + l14_c + l15_c + l16;
            lines.push(single_line("17", "Total payments", l17, cite));
            l17
        } else {
            let l17a = l12_c + l13_c + l14_c + l15_c + l16;
            lines.push(single_line(
                "17a",
                "Add lines 12 through 15, col C, and line 16",
                l17a,
                cite,
            ));
            let l17b = graph_money(self, "us.sch3a.l8");
            lines.push(single_line("17b", "Amount from Schedule 3-A", l17b, cite));
            let l17c = (l17a - l17b).non_negative();
            lines.push(single_line("17c", "Total payments", l17c, cite));
            l17c
        };

        // Refund or Amount You Owe: Lines 18–23
        let l18 = inputs
            .prior_overpayment_received
            .unwrap_or_else(|| graph_money(original, "us.f1040.l34"));
        lines.push(single_line(
            "18",
            "Overpayment shown on original return",
            l18,
            cite,
        ));

        let settlement = compute_amendment_settlement(
            total_tax_c.cents(),
            total_payments.cents(),
            l18.cents(),
            inputs.apply_to_next_year_est.cents(),
        );
        let l19 = Money::from_cents(settlement.line19_available_cents);
        lines.push(single_line(
            "19",
            "Amount available to pay additional tax",
            l19,
            cite,
        ));

        let amount_you_owe = Money::from_cents(settlement.amount_you_owe_cents);
        lines.push(single_line("20", "Amount you owe", amount_you_owe, cite));

        let overpayment = Money::from_cents(settlement.overpayment_cents);
        lines.push(single_line("21", "Overpayment", overpayment, cite));

        if inputs.apply_to_next_year_est.is_negative()
            || inputs.apply_to_next_year_est > overpayment
        {
            diagnostics.push(Diagnostic::error(
                format!(
                    "Line 23 estimated-tax application ({}) must be between $0.00 and Line 21 overpayment ({})",
                    inputs.apply_to_next_year_est, overpayment
                ),
                vec!["us.f1040x.l23".into()],
                Some("irs.i1040x.2025, p. 10".into()),
            ));
        }

        let applied_to_estimated_tax = Money::from_cents(settlement.applied_to_estimated_tax_cents);
        let refund = Money::from_cents(settlement.refund_cents);
        lines.push(single_line("22", "Refund", refund, cite));
        lines.push(single_line(
            "23",
            "Applied to next year's estimated tax",
            applied_to_estimated_tax,
            cite,
        ));

        let (dep_child_a, dep_other_a) = dependent_counts(original);
        let (dep_child_c, dep_other_c) = dependent_counts(self);
        let dependents_children_counts = [
            dep_child_a,
            compute_amendment_line(dep_child_a, dep_child_c),
            dep_child_c,
        ];
        let dependents_other_counts = [
            dep_other_a,
            compute_amendment_line(dep_other_a, dep_other_c),
            dep_other_c,
        ];

        if inputs.explanation.trim().is_empty() {
            diagnostics.push(Diagnostic::warning(
                "Part II Explanation of Changes is blank; complete Part II before filing Form 1040-X",
                vec!["us.f1040x.l31.explanation".into()],
                Some("irs.f1040x.2025, p. 1".into()),
            ));
        }

        let export_blocked_reason = if amend_year != 2025 {
            Some(format!(
                "Official fillable IRS Form 1040-X PDF for tax year {amend_year} is still draft/unpublished; preview and computations are ready, while paper-filing PDF export requires TY2025."
            ))
        } else if let Some(blocker) = diagnostics
            .iter()
            .find(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        {
            Some(blocker.message.clone())
        } else if inputs.explanation.trim().is_empty() {
            Some("Enter a Part II Explanation of Changes before exporting Form 1040-X.".into())
        } else {
            None
        };

        Ok(AmendReturnView {
            tax_year: amend_year,
            filing_status_original: fs_orig,
            filing_status_amended: fs_amend,
            tax_method: tax_method_label(self),
            lines,
            amount_you_owe,
            overpayment,
            refund,
            applied_to_estimated_tax,
            dependents_children_counts,
            dependents_other_counts,
            explanation: inputs.explanation.clone(),
            mailing_address: form_1040x_mailing_address(self),
            diagnostics,
            export_ready: export_blocked_reason.is_none(),
            export_blocked_reason,
        })
    }

    /// Exports a filled, flattened official TY2025 Form 1040-X PDF package with cover instructions.
    pub fn export_amendment_pdf_bytes(
        &self,
        original: &Session,
        inputs: &AmendInputs,
    ) -> Result<(Vec<u8>, ExportPdfResponse), SessionError> {
        let view = self.compute_amendment(original, inputs)?;
        if let Some(reason) = view.export_blocked_reason {
            return Err(SessionError::Graph(format!(
                "Form 1040-X PDF export refused: {reason}"
            )));
        }
        validate_household_export(self)?;

        let root = self
            .forms_root()
            .map(Path::to_path_buf)
            .unwrap_or_else(find_repo_root);
        let map_path = root.join("forms/2025/f1040x.fields.toml");
        let map_str = std::fs::read_to_string(&map_path)
            .map_err(|e| SessionError::Io(map_path.display().to_string(), e.to_string()))?;
        let map = FieldMap::parse(&map_str).map_err(|e| SessionError::Graph(e.to_string()))?;
        let pdf_path = resolve_form_pdf_path(self, &root, &map.pdf);
        let blank_doc = t4a_pdf::load(&pdf_path)
            .map_err(|e| SessionError::Io(pdf_path.display().to_string(), e.to_string()))?;

        let mut values: BTreeMap<String, t4a_pdf::Value> = BTreeMap::new();
        for field in &map.fields {
            if field.id.starts_with("id.")
                && let Some(val) = resolve_identity_field(self, &field.id)
            {
                values.insert(field.id.clone(), val);
            }
        }
        if let Some(name) = inputs
            .qualifying_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            values.insert(
                "id.f1040x.qualifying.name".into(),
                t4a_pdf::Value::Text(name.trim().into()),
            );
        } else if view.filing_status_amended == "mfs" {
            let first = resolve_identity_field(self, "id.spouse.name.first");
            let last = resolve_identity_field(self, "id.spouse.name.last");
            if let (Some(t4a_pdf::Value::Text(f)), Some(t4a_pdf::Value::Text(l))) = (first, last) {
                values.insert(
                    "id.f1040x.qualifying.name".into(),
                    t4a_pdf::Value::Text(format!("{} {}", f.trim(), l.trim()).trim().into()),
                );
            }
        }

        values.insert(
            "us.f1040x.l0.year".into(),
            t4a_pdf::Value::Text(view.tax_year.to_string()),
        );
        for status_code in ["single", "mfj", "mfs", "hoh", "qss"] {
            values.insert(
                format!("us.f1040x.l0.filing.{status_code}"),
                t4a_pdf::Value::Checkbox(view.filing_status_amended == status_code),
            );
        }

        for row in &view.lines {
            if let Some(col_a) = row.col_a {
                values.insert(
                    format!("us.f1040x.l{}.a", row.line),
                    t4a_pdf::Value::Money(col_a),
                );
            }
            if let Some(col_b) = row.col_b {
                values.insert(
                    format!("us.f1040x.l{}.b", row.line),
                    t4a_pdf::Value::Money(col_b),
                );
            }
            let c_id = if row.col_a.is_some() {
                format!("us.f1040x.l{}.c", row.line)
            } else {
                format!("us.f1040x.l{}", row.line)
            };
            values.insert(c_id, t4a_pdf::Value::Money(row.col_c));
        }

        if !view.tax_method.is_empty() {
            values.insert(
                "us.f1040x.l6.method".into(),
                t4a_pdf::Value::Text(view.tax_method.clone()),
            );
        }
        values.insert(
            "us.f1040x.l15.sch8812".into(),
            t4a_pdf::Value::Checkbox(graph_money(self, "us.f1040.l28") > Money::ZERO),
        );
        values.insert(
            "us.f1040x.l15.f2439".into(),
            t4a_pdf::Value::Checkbox(graph_money(self, "us.sch3.l13a") > Money::ZERO),
        );
        values.insert(
            "us.f1040x.l15.f4136".into(),
            t4a_pdf::Value::Checkbox(graph_money(self, "us.sch3.l12") > Money::ZERO),
        );
        values.insert(
            "us.f1040x.l15.f8863".into(),
            t4a_pdf::Value::Checkbox(graph_money(self, "us.f1040.l29") > Money::ZERO),
        );
        values.insert(
            "us.f1040x.l15.f8885".into(),
            t4a_pdf::Value::Checkbox(false),
        );
        values.insert(
            "us.f1040x.l15.f8962".into(),
            t4a_pdf::Value::Checkbox(graph_money(self, "us.sch3.l9") > Money::ZERO),
        );
        let l30 = graph_money(self, "us.f1040.l30");
        let other_refund = graph_money(self, "us.sch3.l13z");
        let has_other_ref = l30 > Money::ZERO || other_refund > Money::ZERO;
        values.insert(
            "us.f1040x.l15.other".into(),
            t4a_pdf::Value::Checkbox(has_other_ref),
        );
        if l30 > Money::ZERO {
            values.insert(
                "us.f1040x.l15.other_text".into(),
                t4a_pdf::Value::Text("Form 8839".into()),
            );
        }
        if !view.applied_to_estimated_tax.is_zero() {
            values.insert(
                "us.f1040x.l23.year".into(),
                t4a_pdf::Value::Text((view.tax_year + 1).to_string()),
            );
        }

        for (col_idx, suffix) in ["a", "b", "c"].iter().enumerate() {
            values.insert(
                format!("us.f1040x.l25.{suffix}"),
                t4a_pdf::Value::Text(view.dependents_children_counts[col_idx].to_string()),
            );
            values.insert(
                format!("us.f1040x.l27.{suffix}"),
                t4a_pdf::Value::Text(view.dependents_other_counts[col_idx].to_string()),
            );
        }
        values.insert(
            "us.f1040x.l31.explanation".into(),
            t4a_pdf::Value::Text(view.explanation.trim().into()),
        );

        let filled =
            fill(blank_doc, &map, &values).map_err(|e| SessionError::Graph(e.to_string()))?;
        let printed = filled
            .flatten()
            .map_err(|e| SessionError::Graph(e.to_string()))?;

        let prior_year = self.handle().tax_year.saturating_sub(1);
        let mut attachments = vec![
            "SIGN & DATE (Form 1040-X, Page 2 - Sign Here): Handwrite your signature and date in ink (both spouses if filing jointly).".into(),
            format!(
                "IP PIN / PRIOR-YEAR AGI (Form 1040-X, Page 2 - Sign Here): Enter your 6-digit IRS Identity Protection PIN (Notice CP01A or IRS.gov/IPPIN) ONLY if issued; otherwise leave blank. Do NOT enter prior-year AGI here ({prior_year} Form 1040, Line 11 is for e-file only)."
            ),
            "Attach a completed updated Form 1040 (and new/changed schedules) behind Form 1040-X.".into(),
            "Attach copies of any corrected or additional Forms W-2, W-2c, or 1099-R with withholding.".into(),
        ];
        if view.amount_you_owe > Money::ZERO {
            attachments.push(
                "Pay Line 20 electronically at IRS.gov/Payments or enclose a check/money order loose.".into(),
            );
        }
        attachments.push("Keep a signed copy of this amended return for your records.".into());
        let cover = Cover {
            mailing_address: view.mailing_address.clone(),
            attachments,
        };

        let mut assembled = assemble("us", vec![printed], &cover)
            .map_err(|e| SessionError::Graph(e.to_string()))?;
        let mut bytes = Vec::new();
        assembled
            .save_to(&mut bytes)
            .map_err(|e| SessionError::Io("memory".into(), e.to_string()))?;
        let pages = assembled.get_pages().len() as u32;

        Ok((
            bytes,
            ExportPdfResponse {
                pages,
                forms: vec!["f1040x".into()],
            },
        ))
    }

    /// Exports a filled, flattened official TY2025 Form 1040-X PDF directly to disk.
    pub fn export_amendment_pdf(
        &self,
        original: &Session,
        inputs: &AmendInputs,
        req: ExportPdfRequest,
    ) -> Result<ExportPdfResponse, SessionError> {
        let (bytes, response) = self.export_amendment_pdf_bytes(original, inputs)?;
        let out_path = Path::new(&req.path);
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| SessionError::Io(parent.display().to_string(), e.to_string()))?;
        }
        std::fs::write(out_path, &bytes).map_err(|e| SessionError::Io(req.path, e.to_string()))?;
        Ok(response)
    }
}
