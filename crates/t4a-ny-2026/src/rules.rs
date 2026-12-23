//! Full-year resident New York State Form IT-201 rules for tax year 2026.
//!
//! Specification: `research/specs/2026/ny/it201-core.md`.

use crate::{FilingStatus, Params, nys_household_credit, nys_tax};
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::Money;
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};

const IT201: &str = "nys.it2105i.2026; nys.nys50-nys.2026; nys.it201i.2025";
const IT201_INC: &str = "nys.it2105i.2026 p.2; nys.it201i.2025 p.7";
const IT201_MOD: &str = "NY Tax Law § 612; nys.it201i.2025 pp.7-10";
const IT201_DED: &str = "nys.it2105i.2026 pp.2-3, 9; NY Tax Law §§ 614, 616";
const IT201_TAX: &str = "nys.it2105i.2026 pp.3-10; nys.nys50-nys.2026 p.3; NY Tax Law § 606(b)";
const IT201_PMT: &str = "nys.it2105i.2026 p.8; nys.it201i.2025 pp.21-24";

/// New York State TY2026 full-year resident module (Form IT-201 core).
pub struct NewYork2026;

impl StateModule for NewYork2026 {
    fn state_code(&self) -> &str {
        "ny"
    }

    fn display_name(&self) -> &str {
        "New York"
    }

    fn tax_year(&self) -> u32 {
        2026
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Progressive
    }

    fn primary_form(&self) -> Option<&str> {
        Some("ny.it201")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ny.it201",
                "Form IT-201 — New York Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ny.it196",
                "Form IT-196 — New York Resident Itemized Deductions",
            ),
            StateFormMeta::new("ny.it225", "Form IT-225 — New York State Modifications"),
            StateFormMeta::new(
                "ny.it213",
                "Form IT-213 — Claim for Empire State Child Credit",
            ),
            StateFormMeta::new("ny.it215", "Form IT-215 — Claim for Earned Income Credit"),
            StateFormMeta::new(
                "ny.it112r",
                "Form IT-112-R — New York State Resident Credit",
            ),
            StateFormMeta::new(
                "ny.it201att",
                "Form IT-201-ATT — Other Tax Credits and Taxes",
            ),
            StateFormMeta::new(
                "ny.it203",
                "Form IT-203 — Nonresident and Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ny.it203b",
                "Form IT-203-B — Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction Worksheet",
            ),
            StateFormMeta::new(
                "ny.it203att",
                "Form IT-203-ATT — Other Tax Credits and Taxes (IT-203)",
            ),
            StateFormMeta::new(
                "ny.it360_1",
                "Form IT-360.1 — Change of City Resident Status",
            ),
            StateFormMeta::new(
                "ny.y203",
                "Form Y-203 — City of Yonkers Nonresident Earnings Tax Return",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        registry.add_section("new_york", "New York return (TY2026)");

        for (id, kind, label) in [
            (
                "ny.residency",
                QuestionKind::Choice,
                "New York residency status (full_year_resident, part_year_resident, nonresident)",
            ),
            (
                "ny.filing_status",
                QuestionKind::Choice,
                "New York filing status",
            ),
            (
                "ny.deduction_choice",
                QuestionKind::Choice,
                "New York deduction choice (standard, Form IT-196 itemized, or auto)",
            ),
            (
                "ny.mfs_spouse_itemizes",
                QuestionKind::Bool,
                "Married filing separately: did your spouse itemize deductions on NY Form IT-196?",
            ),
            (
                "ny.it196.home_equity_average",
                QuestionKind::Money,
                "Average home equity debt balance (Form IT-196 $100k/$50k NY limit)",
            ),
            (
                "ny.it196.home_equity_interest",
                QuestionKind::Money,
                "Home equity debt interest paid (Form IT-196)",
            ),
            (
                "ny.it225.add.0.code",
                QuestionKind::Text,
                "Form IT-225 Schedule A addition modification code (e.g. A-209, A-225)",
            ),
            (
                "ny.it225.add.0.amount",
                QuestionKind::Money,
                "Form IT-225 Schedule A addition modification amount",
            ),
            (
                "ny.it225.sub.0.code",
                QuestionKind::Text,
                "Form IT-225 Schedule B subtraction modification code (e.g. S-213, S-221)",
            ),
            (
                "ny.it225.sub.0.amount",
                QuestionKind::Money,
                "Form IT-225 Schedule B subtraction modification amount",
            ),
            (
                "ny.it213.l1",
                QuestionKind::Count,
                "Qualifying children under age 4 for Form IT-213 ($1,000 per child)",
            ),
            (
                "ny.it213.l3",
                QuestionKind::Count,
                "Qualifying children ages 4 through 16 for Form IT-213 ($500 per child)",
            ),
            (
                "ny.it215.l10",
                QuestionKind::Money,
                "Federal Earned Income Credit claimed on Form 1040 Line 27a (for Form IT-215)",
            ),
            (
                "ny.county",
                QuestionKind::Text,
                "New York State permanent home county name as of Dec 31, 2026",
            ),
            (
                "ny.school_district.name",
                QuestionKind::Text,
                "School district name",
            ),
            (
                "ny.school_district.code",
                QuestionKind::Text,
                "3-digit school district code",
            ),
            (
                "ny.sales_use_tax",
                QuestionKind::Money,
                "Sales or compensating use tax owed (enter 0 if none)",
            ),
            (
                "ny.nyc.full_year_resident",
                QuestionKind::Bool,
                "Were you a New York City resident for all of 2026?",
            ),
            (
                "ny.yonkers.full_year_resident",
                QuestionKind::Bool,
                "Were you a Yonkers resident for all of 2026?",
            ),
            (
                "ny.bond_interest_non_ny",
                QuestionKind::Money,
                "Interest income on non-New York state and local bonds",
            ),
            (
                "ny.public_employee_414h",
                QuestionKind::Money,
                "New York public employee 414(h) retirement contributions",
            ),
            (
                "ny.us_obligation_interest",
                QuestionKind::Money,
                "U.S. government bond interest included in federal income",
            ),
            (
                "ny.pension_nys_govt",
                QuestionKind::Money,
                "Pensions of NYS, local governments, and federal government",
            ),
            (
                "ny.pension_exclusion_taxpayer",
                QuestionKind::Money,
                "Taxpayer qualifying private pension/annuity exclusion (up to $20,000 if age 59 1/2+)",
            ),
            (
                "ny.pension_exclusion_spouse",
                QuestionKind::Money,
                "Spouse qualifying private pension/annuity exclusion (up to $20,000 if age 59 1/2+)",
            ),
            (
                "ny.nys_529_contributions",
                QuestionKind::Money,
                "2026 contributions to New York 529 College Savings Program (up to $5,000 / $10,000 MFJ)",
            ),
            (
                "ny.estimated_payments_made",
                QuestionKind::Money,
                "2026 New York estimated tax payments made",
            ),
            (
                "ny.prior_year_overpayment_applied",
                QuestionKind::Money,
                "2025 New York overpayment applied to 2026 estimated tax",
            ),
            (
                "ny.extension_payment_it370",
                QuestionKind::Money,
                "Amount paid with extension Form IT-370",
            ),
            (
                "ny.refund.apply_to_2026_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2027 estimated tax",
            ),
        ] {
            registry.register_question(ny_question(id, kind, label));
        }

        crate::it112r::interview(registry);
        crate::it203::interview(registry);
        crate::it360_1::interview(registry);
        crate::interview_catalog::apply(registry);
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ny.summary.total_tax".into()),
            refund_or_owed_line: Some("ny.summary.refund_or_owed".into()),
            agi_line: Some("ny.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending final 2026 NYS blank PDFs.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_it203 = graph
            .get_value("ny.it203.required")
            .as_bool()
            .unwrap_or(false)
            || matches!(
                graph.get_value("ny.residency").as_str(),
                Some("part_year" | "part_year_resident" | "nonresident")
            );
        let owe_line = if is_it203 {
            "ny.it203.l70"
        } else {
            "ny.it201.l80"
        };
        let is_balance_due =
            graph.get_value(owe_line).as_money().unwrap_or(Money::ZERO) > Money::ZERO;
        let mailing_address = if is_balance_due {
            vec![
                "STATE PROCESSING CENTER".into(),
                "PO BOX 15555".into(),
                "ALBANY NY 12212-5555".into(),
            ]
        } else {
            vec![
                "STATE PROCESSING CENTER".into(),
                "PO BOX 61000".into(),
                "ALBANY NY 12261-0001".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "TY2026 paper Form IT-201 PDF export is disabled pending final 2026 NYS-DTF blank PDFs.".into(),
                "Mailing addresses carried from IT-201-I (2025) pending IT-201-I (2026).".into(),
            ],
        })
    }
}

fn ny_question(id: impl Into<String>, kind: QuestionKind, label: impl Into<String>) -> QuestionDef {
    let id = id.into();
    let choices = match id.as_str() {
        "ny.residency" => vec![
            Choice::new("full_year_resident", "Full-year resident"),
            Choice::new("part_year_resident", "Part-year resident"),
            Choice::new("nonresident", "Nonresident"),
        ],
        "ny.filing_status" => vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married filing jointly"),
            Choice::new("mfs", "Married filing separately"),
            Choice::new("hoh", "Head of household"),
            Choice::new("qss", "Qualifying surviving spouse"),
        ],
        "ny.deduction_choice" => vec![
            Choice::new("standard", "Standard deduction"),
            Choice::new("itemized", "Itemized deduction (Form IT-196)"),
            Choice::new(
                "auto",
                "Automatic (higher of NY standard or IT-196 itemized)",
            ),
        ],
        _ => vec![],
    };
    let mut q = QuestionDef::new(id, kind, "new_york", label).with_citation(IT201);
    if !choices.is_empty() {
        q = q.with_choices(choices);
    }
    q
}

pub(crate) fn status(c: &EvalContext) -> FilingStatus {
    let raw = c
        .get_str("ny.filing_status")
        .or_else(|| c.get_str("us.filing_status"));
    match raw {
        Some("single") => FilingStatus::Single,
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

pub(crate) fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).to_owned()).collect(),
        f,
    ))
}

pub(crate) fn money(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Money(f(c).round_dollars())
    })
}

pub(crate) fn transfer_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    from: &str,
    cite: &str,
) -> Result<(), GraphError> {
    let from_owned = from.to_string();
    money(g, id, label, from, cite, &[from], move |c| {
        c.get_money(&from_owned)
    })
}

fn unsupported_line(
    g: &mut Graph,
    id: &str,
    label: &str,
    inputs: &[&str],
    msg: &str,
    cite: &str,
) -> Result<(), GraphError> {
    let owned: Vec<String> = inputs.iter().map(|s| (*s).to_owned()).collect();
    let message = msg.to_string();
    let citation = cite.to_string();
    money(
        g,
        id,
        label,
        "Unsupported when supplied/non-zero; absent = $0",
        cite,
        inputs,
        move |c| {
            for k in &owned {
                if c.get_money(k) > Money::ZERO || c.get_bool(k) {
                    c.emit_unsupported(message.clone(), vec![k.clone()], Some(citation.clone()));
                }
            }
            Money::ZERO
        },
    )
}

fn register(g: &mut Graph) -> Result<(), GraphError> {
    // Page 1: Items A, B, C, H
    for (id, selected) in [
        ("ny.it201.item_a.single", FilingStatus::Single),
        ("ny.it201.item_a.mfj", FilingStatus::Mfj),
        ("ny.it201.item_a.mfs", FilingStatus::Mfs),
        ("ny.it201.item_a.hoh", FilingStatus::Hoh),
        ("ny.it201.item_a.qss", FilingStatus::Qss),
    ] {
        node(
            g,
            id,
            "Item A filing status",
            "Selected filing status",
            IT201,
            &["ny.filing_status", "us.filing_status"],
            move |c| Value::Bool(status(c) == selected),
        )?;
    }

    node(
        g,
        "ny.it201.item_c.yes",
        "Item C: Dependent on another return Yes",
        "us.taxpayer.can_be_claimed_as_dependent",
        IT201,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |c| Value::Bool(c.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;

    node(
        g,
        "ny.it201.item_h.count",
        "Item H: Dependents count",
        "ny.dependents.count or us.dependents.count",
        IT201,
        &["ny.dependents.count", "us.dependents.count"],
        |c| {
            let count = if !c.get("ny.dependents.count").is_absent() {
                c.get_integer("ny.dependents.count")
            } else {
                c.get_integer("us.dependents.count")
            };
            Value::Integer(count.max(0))
        },
    )?;

    // Page 2: Federal Income and Adjustments (Lines 1 through 19)
    transfer_money(
        g,
        "ny.it201.l1",
        "Wages, salaries, tips",
        "us.f1040.l1z",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l2",
        "Taxable interest income",
        "us.f1040.l2b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l3",
        "Ordinary dividends",
        "us.f1040.l3b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l4",
        "Taxable state and local refunds",
        "us.sch1.l1",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l5",
        "Alimony received",
        "us.sch1.l2a",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l6",
        "Business income or loss",
        "us.sch1.l3",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l7",
        "Capital gain or loss",
        "us.f1040.l7a",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l8",
        "Other gains or losses",
        "us.sch1.l4",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l9",
        "Taxable IRA distributions",
        "us.f1040.l4b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l10",
        "Taxable pensions and annuities",
        "us.f1040.l5b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l11",
        "Rental real estate, royalties, partnerships, etc.",
        "us.sch1.l5",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l13",
        "Farm income or loss",
        "us.sch1.l6",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l14",
        "Unemployment compensation",
        "us.sch1.l7",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l15",
        "Taxable Social Security benefits",
        "us.f1040.l6b",
        IT201_INC,
    )?;
    transfer_money(g, "ny.it201.l16", "Other income", "us.sch1.l9", IT201_INC)?;

    money(
        g,
        "ny.it201.l17",
        "Total federal income",
        "Sum of lines 1 through 11 and 13 through 16",
        IT201_INC,
        &[
            "ny.it201.l1",
            "ny.it201.l2",
            "ny.it201.l3",
            "ny.it201.l4",
            "ny.it201.l5",
            "ny.it201.l6",
            "ny.it201.l7",
            "ny.it201.l8",
            "ny.it201.l9",
            "ny.it201.l10",
            "ny.it201.l11",
            "ny.it201.l13",
            "ny.it201.l14",
            "ny.it201.l15",
            "ny.it201.l16",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l1")
                + m("ny.it201.l2")
                + m("ny.it201.l3")
                + m("ny.it201.l4")
                + m("ny.it201.l5")
                + m("ny.it201.l6")
                + m("ny.it201.l7")
                + m("ny.it201.l8")
                + m("ny.it201.l9")
                + m("ny.it201.l10")
                + m("ny.it201.l11")
                + m("ny.it201.l13")
                + m("ny.it201.l14")
                + m("ny.it201.l15")
                + m("ny.it201.l16")
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l18",
        "Total federal adjustments to income",
        "us.sch1.l26",
        IT201_INC,
    )?;

    money(
        g,
        "ny.it201.l19",
        "Federal adjusted gross income",
        "us.f1040.l11b (or line 17 minus line 18)",
        IT201_INC,
        &["ny.it201.l17", "ny.it201.l18", "us.f1040.l11b"],
        |c| {
            if let Some(agi) = c.get("us.f1040.l11b").as_money() {
                agi
            } else {
                c.get_money("ny.it201.l17") - c.get_money("ny.it201.l18")
            }
        },
    )?;

    // Page 2: New York Additions (Lines 20 through 24)
    transfer_money(
        g,
        "ny.it201.l20",
        "Interest on state/local bonds (non-NY)",
        "ny.bond_interest_non_ny",
        IT201_MOD,
    )?;

    money(
        g,
        "ny.it201.l21",
        "Public employee 414(h) contributions",
        "ny.public_employee_414h plus W-2 box 14 414(h) entries",
        IT201_MOD,
        &["ny.public_employee_414h", "us.w2.**"],
        |c| {
            let mut sum_414h = c.get_money("ny.public_employee_414h");
            for (k, v) in c.query("us.w2.**") {
                if k.contains(".box14") {
                    if k.ends_with(".code")
                        && v.as_str()
                            .is_some_and(|s| s.to_ascii_lowercase().contains("414"))
                    {
                        sum_414h += c.get_money(&k.replace(".code", ".amount"));
                    } else if k.ends_with(".label")
                        && v.as_str()
                            .is_some_and(|s| s.to_ascii_lowercase().contains("414"))
                    {
                        if let Some(prefix) = k.strip_suffix(".label") {
                            let code_has_414 = c
                                .get(&format!("{prefix}.code"))
                                .as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("414"));
                            if !code_has_414 {
                                sum_414h += c.get_money(&format!("{prefix}.amount"));
                            }
                        }
                    } else if k.contains("414") && !k.ends_with(".code") && !k.ends_with(".label") {
                        sum_414h += v.as_money().unwrap_or(Money::ZERO);
                    }
                }
            }
            sum_414h
        },
    )?;

    money(
        g,
        "ny.it201.l22",
        "New York's 529 nonqualified withdrawals",
        "Nonqualified withdrawals minus basis recovery",
        IT201_MOD,
        &[
            "ny.nys_529_nonqualified_withdrawal",
            "ny.529_total_contributions",
            "ny.529_prior_subtractions",
            "ny.529_prior_additions",
            "ny.nys_529_contributions",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let l1 = c.get_money("ny.nys_529_nonqualified_withdrawal");
            if l1 == Money::ZERO {
                return Money::ZERO;
            }
            let l2 = c.get_money("ny.529_total_contributions");
            let prior_sub = c.get_money("ny.529_prior_subtractions");
            let l5 = c.get_money("ny.529_prior_additions");
            if l2 == Money::ZERO && prior_sub == Money::ZERO && l5 == Money::ZERO {
                return l1;
            }
            let params = Params::load();
            let cap = if status(c) == FilingStatus::Mfj {
                params.modifications.nys_529_deduction_cap_mfj
            } else {
                params.modifications.nys_529_deduction_cap_single
            };
            let cur_sub = c.get_money("ny.nys_529_contributions").min(cap);
            let l3 = cur_sub + prior_sub;
            let l4 = (l2 - l3).non_negative();
            let l6 = l4 + l5;
            (l1 - l6).non_negative()
        },
    )?;

    // Line 23 (ny.it201.l23) is registered by crate::modifications::register.

    money(
        g,
        "ny.it201.l24",
        "Total additions",
        "Line 19 + lines 20 through 23",
        IT201_MOD,
        &[
            "ny.it201.l19",
            "ny.it201.l20",
            "ny.it201.l21",
            "ny.it201.l22",
            "ny.it201.l23",
        ],
        |c| {
            c.get_money("ny.it201.l19")
                + c.get_money("ny.it201.l20")
                + c.get_money("ny.it201.l21")
                + c.get_money("ny.it201.l22")
                + c.get_money("ny.it201.l23")
        },
    )?;

    // Page 2: New York Subtractions (Lines 25 through 33)
    money(
        g,
        "ny.it201.l25",
        "State/local tax refund modification",
        "Line 4 + ny.state_local_tax_refund_in_fed_agi",
        IT201_MOD,
        &["ny.it201.l4", "ny.state_local_tax_refund_in_fed_agi"],
        |c| c.get_money("ny.it201.l4") + c.get_money("ny.state_local_tax_refund_in_fed_agi"),
    )?;

    transfer_money(
        g,
        "ny.it201.l26",
        "NYS and local government and federal pensions",
        "ny.pension_nys_govt",
        IT201_MOD,
    )?;
    transfer_money(
        g,
        "ny.it201.l27",
        "Taxable Social Security subtraction (§ 612(c)(3-c))",
        "ny.it201.l15",
        IT201_MOD,
    )?;

    money(
        g,
        "ny.it201.l28",
        "Interest income on U.S. government bonds",
        "ny.us_obligation_interest or sum(us.1099-int.*.box3)",
        IT201_MOD,
        &["ny.us_obligation_interest", "us.1099-int.*.box3"],
        |c| {
            let direct = c.get_money("ny.us_obligation_interest");
            if direct > Money::ZERO {
                direct
            } else {
                c.sum_money("us.1099-int.*.box3")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l29",
        "Pension and annuity income exclusion (§ 612(c)(3-a))",
        "min(l9 + l10 - l26, min(tp, $20k) + min(sp, $20k) + min(ben, $20k))",
        IT201_MOD,
        &[
            "ny.pension_exclusion_taxpayer",
            "ny.pension_exclusion_spouse",
            "ny.beneficiary_pension_exclusion",
            "ny.it201.l9",
            "ny.it201.l10",
            "ny.it201.l26",
        ],
        |c| {
            let cap = Params::load().modifications.pension_exclusion_cap;
            let tp = c.get_money("ny.pension_exclusion_taxpayer").min(cap);
            let sp = c.get_money("ny.pension_exclusion_spouse").min(cap);
            let ben = c.get_money("ny.beneficiary_pension_exclusion").min(cap);
            let available = (c.get_money("ny.it201.l9") + c.get_money("ny.it201.l10")
                - c.get_money("ny.it201.l26"))
            .non_negative();
            (tp + sp + ben).min(available)
        },
    )?;

    money(
        g,
        "ny.it201.l30",
        "New York's 529 college savings deduction",
        "min(contributions, $5k / $10k MFJ) + qualified 529 earnings in FAGI",
        IT201_MOD,
        &[
            "ny.nys_529_contributions",
            "ny.529_qualified_earnings_in_fed_agi",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let params = Params::load();
            let cap = if status(c) == FilingStatus::Mfj {
                params.modifications.nys_529_deduction_cap_mfj
            } else {
                params.modifications.nys_529_deduction_cap_single
            };
            c.get_money("ny.nys_529_contributions").min(cap)
                + c.get_money("ny.529_qualified_earnings_in_fed_agi")
        },
    )?;

    // Line 31 (ny.it201.l31) is registered by crate::modifications::register.

    money(
        g,
        "ny.it201.l32",
        "Total New York subtractions",
        "Sum of lines 25 through 31",
        IT201_MOD,
        &[
            "ny.it201.l25",
            "ny.it201.l26",
            "ny.it201.l27",
            "ny.it201.l28",
            "ny.it201.l29",
            "ny.it201.l30",
            "ny.it201.l31",
        ],
        |c| {
            c.get_money("ny.it201.l25")
                + c.get_money("ny.it201.l26")
                + c.get_money("ny.it201.l27")
                + c.get_money("ny.it201.l28")
                + c.get_money("ny.it201.l29")
                + c.get_money("ny.it201.l30")
                + c.get_money("ny.it201.l31")
        },
    )?;

    money(
        g,
        "ny.it201.l33",
        "New York adjusted gross income (NYAGI)",
        "Line 24 minus Line 32",
        IT201_MOD,
        &["ny.it201.l24", "ny.it201.l32"],
        |c| c.get_money("ny.it201.l24") - c.get_money("ny.it201.l32"),
    )?;

    // Page 2: Deduction (Line 34) is registered by crate::itemized::register.
    // Dependent Exemptions (Line 36) follow below.

    money(
        g,
        "ny.it201.l35",
        "Line 33 minus line 34",
        "max(0, Line 33 - Line 34)",
        IT201_DED,
        &["ny.it201.l33", "ny.it201.l34"],
        |c| (c.get_money("ny.it201.l33") - c.get_money("ny.it201.l34")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l36",
        "Dependent exemption amount",
        "Item H dependents count * $1,000",
        IT201_DED,
        &["ny.it201.item_h.count"],
        |c| {
            let amt = Params::load().dependent_exemption.amount_per_dependent;
            Money::from_cents(amt.cents() * c.get_integer("ny.it201.item_h.count").max(0))
        },
    )?;

    money(
        g,
        "ny.it201.l37",
        "Taxable income",
        "max(0, Line 35 - Line 36)",
        IT201_DED,
        &["ny.it201.l35", "ny.it201.l36"],
        |c| (c.get_money("ny.it201.l35") - c.get_money("ny.it201.l36")).non_negative(),
    )?;

    transfer_money(
        g,
        "ny.it201.l38",
        "Taxable income from line 37",
        "ny.it201.l37",
        IT201_DED,
    )?;

    // Page 3: NYS Tax & Credits (Lines 39 through 46)
    money(
        g,
        "ny.it201.l39",
        "New York State tax",
        "2026 NYS Rate Schedules (<= $107,650 NYAGI) or Worksheets 1-16 (> $107,650 NYAGI)",
        IT201_TAX,
        &[
            "ny.filing_status",
            "us.filing_status",
            "ny.it201.l33",
            "ny.it201.l38",
        ],
        |c| {
            let ny_agi = c.get_money("ny.it201.l33");
            let ti = c.get_money("ny.it201.l38");
            let p = Params::load();
            if ny_agi <= p.tax_table.ny_agi_threshold
                && ti > Money::ZERO
                && ti < p.tax_table.taxable_income_limit
            {
                c.emit_info(
                    "NYS taxable income < $65,000 computed from 2026 NYS Tax Rate Schedule; final printed $50-band NYS Tax Table in IT-201-I (2026) may differ by ~$1-$2.",
                    vec!["ny.it201.l38".into(), "ny.it201.l39".into()],
                    Some(p.tax_table.source.clone()),
                );
            }
            nys_tax(status(c), ny_agi, ti)
        },
    )?;

    money(
        g,
        "ny.it201.l40",
        "New York State household credit",
        "Statutory Tables 1-3 (NY Tax Law § 606(b)); Info diagnostic when > $0 pending IT-201-I (2026)",
        IT201_TAX,
        &[
            "ny.filing_status",
            "us.filing_status",
            "ny.it201.l19",
            "ny.it201.item_h.count",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.mfs_spouse_federal_agi",
            "ny.mfs_spouse_dependents_count",
        ],
        |c| {
            let fed_agi = c.get_money("ny.it201.l19");
            let deps = c.get_integer("ny.it201.item_h.count").max(0) as usize;
            let is_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let mfs_agi = c.get("ny.mfs_spouse_federal_agi").as_money();
            let mfs_deps = c
                .get("ny.mfs_spouse_dependents_count")
                .as_integer()
                .map(|n| n.max(0) as usize);
            let credit = nys_household_credit(status(c), fed_agi, deps, is_dep, mfs_agi, mfs_deps);
            if credit > Money::ZERO {
                c.emit_info(
                    "NYS Household Credit uses unindexed statutory NY Tax Law § 606(b) tables pending IT-201-I (2026) confirmation.",
                    vec!["ny.it201.l40".into()],
                    Some(Params::load().household_credit.source.clone()),
                );
            }
            credit
        },
    )?;

    money(
        g,
        "ny.it201.l41",
        "Resident credit (Form IT-112-R)",
        "Form IT-112-R Line 34 when computed, or explicit ny.resident_credit_it112r",
        IT201_TAX,
        &["ny.it112r.l34", "ny.resident_credit_it112r"],
        |c| {
            let from_form = c.get_money("ny.it112r.l34");
            if from_form > Money::ZERO {
                from_form
            } else {
                c.get_money("ny.resident_credit_it112r")
            }
        },
    )?;

    unsupported_line(
        g,
        "ny.it201.l42",
        "Other NYS nonrefundable credits (Form IT-201-ATT)",
        &["ny.other_nonrefundable_credits_it201att", "ny.it201att.l7"],
        "Form IT-201-ATT other NYS nonrefundable credits are unsupported in TY2026 core",
        IT201_TAX,
    )?;

    money(
        g,
        "ny.it201.l43",
        "Total nonrefundable credits",
        "Line 40 + Line 41 + Line 42",
        IT201_TAX,
        &["ny.it201.l40", "ny.it201.l41", "ny.it201.l42"],
        |c| c.get_money("ny.it201.l40") + c.get_money("ny.it201.l41") + c.get_money("ny.it201.l42"),
    )?;

    money(
        g,
        "ny.it201.l44",
        "Line 39 minus line 43",
        "max(0, Line 39 - Line 43)",
        IT201_TAX,
        &["ny.it201.l39", "ny.it201.l43"],
        |c| (c.get_money("ny.it201.l39") - c.get_money("ny.it201.l43")).non_negative(),
    )?;

    unsupported_line(
        g,
        "ny.it201.l45",
        "Net other New York State taxes (Form IT-201-ATT)",
        &[
            "ny.it201att.l30",
            "ny.net_other_nys_taxes_it201att",
            "ny.other_nys_taxes_it201att",
        ],
        "Form IT-201-ATT other NYS taxes are unsupported in TY2026 core",
        IT201_TAX,
    )?;

    money(
        g,
        "ny.it201.l46",
        "Total New York State taxes",
        "Line 44 + Line 45",
        IT201_TAX,
        &["ny.it201.l44", "ny.it201.l45"],
        |c| c.get_money("ny.it201.l44") + c.get_money("ny.it201.l45"),
    )?;

    // Register NYC (l47..l54, l69, l69a, l73) and Yonkers/MCTMT (l54a..l58, l74)
    crate::nyc::register(g)?;
    crate::yonkers::register(g)?;

    // Page 3: Sales/Use Tax, Voluntary Contributions, Total Taxes (Lines 59 through 62)
    money(
        g,
        "ny.it201.l59",
        "Sales or use tax",
        "ny.sales_use_tax (>= $0)",
        IT201,
        &["ny.sales_use_tax"],
        |c| {
            let v = c.get_money("ny.sales_use_tax");
            if v < Money::ZERO {
                c.emit_error(
                    "Sales or use tax cannot be negative",
                    vec!["ny.sales_use_tax".into()],
                    Some(IT201.into()),
                );
                Money::ZERO
            } else {
                v
            }
        },
    )?;

    unsupported_line(
        g,
        "ny.it201.l60",
        "Voluntary contributions (Form IT-227)",
        &["ny.voluntary_contributions_it227", "ny.it227.p2.l1"],
        "Form IT-227 voluntary contributions are unsupported in TY2026 core",
        IT201,
    )?;

    money(
        g,
        "ny.it201.l61",
        "Total NYS, NYC, Yonkers, sales tax, MCTMT, and contributions",
        "Line 46 + Line 58 + Line 59 + Line 60",
        IT201,
        &[
            "ny.it201.l46",
            "ny.it201.l58",
            "ny.it201.l59",
            "ny.it201.l60",
        ],
        |c| {
            c.get_money("ny.it201.l46")
                + c.get_money("ny.it201.l58")
                + c.get_money("ny.it201.l59")
                + c.get_money("ny.it201.l60")
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l62",
        "Total taxes from line 61",
        "ny.it201.l61",
        IT201,
    )?;

    // Page 4: Refundable Credits, Withholding, Payments (Lines 63 through 76)
    // Lines 63 (IT-213), 65 (IT-215), and 70 (IT-215 NYC) are registered by crate::credits::register.
    for (line, label, inputs, msg) in [
        (
            "64",
            "NYS/NYC child and dependent care credit (Form IT-216)",
            &["ny.child_care_credit_it216", "ny.it216.claim_credit"][..],
            "Child and dependent care credit (Form IT-216) is unsupported pending 2026 Form IT-216 release",
        ),
        (
            "66",
            "NYS noncustodial parent EIC (Form IT-209)",
            &[
                "ny.noncustodial_eic_it209",
                "ny.noncustodial_parent_eic_it209",
            ][..],
            "Noncustodial parent EIC (Form IT-209) is unsupported pending 2026 Form IT-209 release",
        ),
        (
            "67",
            "Real property tax credit (Form IT-214)",
            &["ny.real_property_tax_credit_it214", "ny.it214.claim_credit"][..],
            "Real property tax credit (Form IT-214) is unsupported pending 2026 Form IT-214 release",
        ),
        (
            "68",
            "College tuition credit (Form IT-272)",
            &["ny.college_tuition_credit_it272", "ny.it272.claim_credit"][..],
            "College tuition credit (Form IT-272) is unsupported pending 2026 Form IT-272 release",
        ),
        (
            "70a",
            "NYC income tax elimination credit (Form IT-270)",
            &["ny.nyc.tax_elimination_credit_it270"][..],
            "NYC income tax elimination credit (Form IT-270) is unsupported in TY2026 core",
        ),
        (
            "71",
            "Other refundable credits (Form IT-201-ATT)",
            &[
                "ny.other_refundable_credits_it201att",
                "ny.it201att.l18",
                "ny.claim_of_right_credit_it257",
            ][..],
            "Other refundable credits (Form IT-201-ATT) are unsupported in TY2026 core",
        ),
    ] {
        unsupported_line(
            g,
            &format!("ny.it201.l{line}"),
            label,
            inputs,
            msg,
            IT201_PMT,
        )?;
    }

    money(
        g,
        "ny.it201.l72",
        "Total New York State tax withheld",
        "Sum of NY tax withheld reported on W-2, 1099-R, 1099-G, W-2G, and ny.withholding.*",
        IT201_PMT,
        &[
            "us.w2.*.box17",
            "us.w2.*.box15",
            "us.1099-r.*.box14",
            "us.1099-r.*.box15",
            "us.1099-g.*.box11",
            "us.1099-g.*.box10a",
            "us.w2g.*.box15",
            "us.w2g.*.box13",
            "ny.withholding.taxpayer",
            "ny.withholding.spouse",
        ],
        |c| {
            let mut withheld =
                c.get_money("ny.withholding.taxpayer") + c.get_money("ny.withholding.spouse");
            let doc_specs = [
                ("W-2", "us.w2.*.box17", ".box17", ".box15", "box 15"),
                ("1099-R", "us.1099-r.*.box14", ".box14", ".box15", "box 15"),
                (
                    "1099-G",
                    "us.1099-g.*.box11",
                    ".box11",
                    ".box10a",
                    "box 10a",
                ),
                ("W-2G", "us.w2g.*.box15", ".box15", ".box13", "box 13"),
            ];
            for (doc_name, pattern, tax_box, state_box, box_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(s) if s.eq_ignore_ascii_case("NY") => {
                            withheld += v.as_money().unwrap_or(Money::ZERO);
                        }
                        None if v.as_money().is_some_and(|m| !m.is_zero()) => {
                            c.emit_unsupported(
                                format!("{doc_name} state withholding requires {box_label} to identify New York"),
                                vec![state_id],
                                Some(IT201_PMT.into()),
                            );
                        }
                        _ => {}
                    }
                }
            }
            withheld
        },
    )?;

    money(
        g,
        "ny.it201.l75",
        "Total estimated tax and extension payments",
        "ny.estimated_payments_made + ny.prior_year_overpayment_applied + ny.extension_payment_it370",
        IT201_PMT,
        &[
            "ny.estimated_payments_made",
            "ny.prior_year_overpayment_applied",
            "ny.extension_payment_it370",
        ],
        |c| {
            c.get_money("ny.estimated_payments_made")
                + c.get_money("ny.prior_year_overpayment_applied")
                + c.get_money("ny.extension_payment_it370")
        },
    )?;

    money(
        g,
        "ny.it201.l76",
        "Total payments",
        "Sum of lines 63 through 75",
        IT201_PMT,
        &[
            "ny.it201.l63",
            "ny.it201.l64",
            "ny.it201.l65",
            "ny.it201.l66",
            "ny.it201.l67",
            "ny.it201.l68",
            "ny.it201.l69",
            "ny.it201.l69a",
            "ny.it201.l70",
            "ny.it201.l70a",
            "ny.it201.l71",
            "ny.it201.l72",
            "ny.it201.l73",
            "ny.it201.l74",
            "ny.it201.l75",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l63")
                + m("ny.it201.l64")
                + m("ny.it201.l65")
                + m("ny.it201.l66")
                + m("ny.it201.l67")
                + m("ny.it201.l68")
                + m("ny.it201.l69")
                + m("ny.it201.l69a")
                + m("ny.it201.l70")
                + m("ny.it201.l70a")
                + m("ny.it201.l71")
                + m("ny.it201.l72")
                + m("ny.it201.l73")
                + m("ny.it201.l74")
                + m("ny.it201.l75")
        },
    )?;

    // Page 4: Overpayment, Refund, Amount Owed (Lines 77 through 82)
    money(
        g,
        "ny.it201.l77",
        "Amount overpaid",
        "max(0, Line 76 - Line 62)",
        IT201_PMT,
        &["ny.it201.l76", "ny.it201.l62"],
        |c| (c.get_money("ny.it201.l76") - c.get_money("ny.it201.l62")).non_negative(),
    )?;

    unsupported_line(
        g,
        "ny.it201.l78a",
        "Refund deposit to NYS 529 account (Form IT-195)",
        &["ny.refund.apply_to_529"],
        "Form IT-195 direct deposit into 529 account is unsupported in TY2026 core",
        IT201_PMT,
    )?;

    money(
        g,
        "ny.it201.l79",
        "Applied to 2027 estimated tax",
        "elected amount <= Line 77",
        IT201_PMT,
        &["ny.refund.apply_to_2026_estimated_tax", "ny.it201.l77"],
        |c| {
            let l79 = c.get_money("ny.refund.apply_to_2026_estimated_tax");
            let l77 = c.get_money("ny.it201.l77");
            if l79 < Money::ZERO || l79 > l77 {
                c.emit_error(
                    "Amount applied to estimated tax cannot exceed overpayment",
                    vec![
                        "ny.refund.apply_to_2026_estimated_tax".into(),
                        "ny.it201.l77".into(),
                    ],
                    Some(IT201_PMT.into()),
                );
            }
            l79.non_negative().min(l77)
        },
    )?;

    money(
        g,
        "ny.it201.l78",
        "Amount of line 77 available for refund",
        "max(0, Line 77 - Line 79)",
        IT201_PMT,
        &["ny.it201.l77", "ny.it201.l79"],
        |c| (c.get_money("ny.it201.l77") - c.get_money("ny.it201.l79")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l78b",
        "Total refund after NYS 529 deposit",
        "max(0, Line 78 - Line 78a)",
        IT201_PMT,
        &["ny.it201.l78", "ny.it201.l78a"],
        |c| (c.get_money("ny.it201.l78") - c.get_money("ny.it201.l78a")).non_negative(),
    )?;

    unsupported_line(
        g,
        "ny.it201.l81",
        "Estimated tax penalty (Form IT-2105.9)",
        &["ny.estimated_tax_penalty_it2105_9", "ny.it2105_9.penalty"],
        "Form IT-2105.9 estimated tax penalty is unsupported in TY2026 core",
        IT201_PMT,
    )?;

    unsupported_line(
        g,
        "ny.it201.l82",
        "Other penalties and interest",
        &["ny.other_penalties_and_interest"],
        "Late filing or payment penalties and interest are unsupported in TY2026 core",
        IT201_PMT,
    )?;

    money(
        g,
        "ny.it201.l80",
        "Amount you owe",
        "max(0, Line 62 + Line 81 + Line 82 - Line 76)",
        IT201_PMT,
        &[
            "ny.it201.l62",
            "ny.it201.l76",
            "ny.it201.l81",
            "ny.it201.l82",
        ],
        |c| {
            (c.get_money("ny.it201.l62")
                + c.get_money("ny.it201.l81")
                + c.get_money("ny.it201.l82")
                - c.get_money("ny.it201.l76"))
            .non_negative()
        },
    )?;

    money(
        g,
        "ny.it201.refund_or_owed",
        "New York refund or amount owed",
        "Line 78b minus Line 80",
        IT201_PMT,
        &["ny.it201.l78b", "ny.it201.l80"],
        |c| c.get_money("ny.it201.l78b") - c.get_money("ny.it201.l80"),
    )?;

    // Scope & validation checks
    node(
        g,
        "ny.scope",
        "New York TY2026 scope and validation check",
        "Full-year resident IT-201, IT-112-R, IT-203/IT-203-B/IT-203-ATT, and IT-360.1 with Phase-2 IT-196, IT-225, IT-213, and IT-215",
        IT201,
        &[
            "ny.residency",
            "ny.filing_status",
            "us.filing_status",
            "ny.item_a_joint_exception",
            "ny.special_condition_code_1",
            "ny.special_condition_code_2",
            "ny.it201.item_h.count",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |c| {
            if let Some(res) = c.get_str("ny.residency")
                && !matches!(
                    res,
                    "" | "full_year"
                        | "full_year_resident"
                        | "part_year"
                        | "part_year_resident"
                        | "nonresident"
                )
            {
                c.emit_unsupported(
                    format!("Unknown New York residency value '{res}'"),
                    vec!["ny.residency".into()],
                    Some(IT201.into()),
                );
            }
            if let Some(exc) = c.get_str("ny.item_a_joint_exception")
                && exc != "none"
            {
                c.emit_unsupported(
                    "Item A joint filing status exceptions are unsupported in TY2026 core",
                    vec!["ny.item_a_joint_exception".into()],
                    Some(IT201.into()),
                );
            }
            if let (Some(ny_st), Some(us_st)) =
                (c.get_str("ny.filing_status"), c.get_str("us.filing_status"))
                && ny_st != us_st
            {
                c.emit_unsupported(
                    "Filing status on New York return does not match federal return",
                    vec!["ny.filing_status".into(), "us.filing_status".into()],
                    Some(IT201.into()),
                );
            }
            for k in ["ny.special_condition_code_1", "ny.special_condition_code_2"] {
                if c.get_str(k).is_some_and(|s| !s.trim().is_empty()) {
                    c.emit_unsupported(
                        "Form IT-201 Item G special condition codes are unsupported in TY2026 core",
                        vec![k.into()],
                        Some(IT201.into()),
                    );
                }
            }
            if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                && c.get_integer("ny.it201.item_h.count") > 0
            {
                c.emit_error(
                    "Taxpayer claimed as dependent cannot claim dependents on Form IT-201 Item H",
                    vec![
                        "us.taxpayer.can_be_claimed_as_dependent".into(),
                        "ny.it201.item_h.count".into(),
                    ],
                    Some(IT201.into()),
                );
            }
            Value::Bool(true)
        },
    )?;

    // Register Phase-2 submodules (Form IT-196, Form IT-225, Form IT-213, Form IT-215)
    crate::itemized::register(g)?;
    crate::modifications::register(g)?;
    crate::credits::register(g)?;

    // Register Phase-3 submodules (Form IT-112-R, Form IT-203/IT-203-B/IT-203-ATT, Form IT-360.1/IT-201-ATT)
    crate::it112r::register(g)?;
    crate::it203::register(g)?;
    crate::it360_1::register(g)?;

    // Dashboard summary nodes (switch dynamically between IT-201 and IT-203)
    money(
        g,
        "ny.summary.agi",
        "New York adjusted gross income",
        "Form IT-203 Line 31 Federal/NYS AGI when nonresident/part-year, else Form IT-201 Line 33",
        IT201,
        &[
            "ny.it203.required",
            "ny.residency",
            "ny.it203.l31.nys",
            "ny.it201.l33",
        ],
        |c| {
            if crate::it203::is_it203_active(c) {
                c.get_money("ny.it203.l31.nys")
            } else {
                c.get_money("ny.it201.l33")
            }
        },
    )?;
    money(
        g,
        "ny.summary.total_tax",
        "Total New York State and local taxes",
        "Form IT-203 Line 58 when nonresident/part-year, else Form IT-201 Line 61",
        IT201,
        &[
            "ny.it203.required",
            "ny.residency",
            "ny.it203.l58",
            "ny.it201.l61",
        ],
        |c| {
            if crate::it203::is_it203_active(c) {
                c.get_money("ny.it203.l58")
            } else {
                c.get_money("ny.it201.l61")
            }
        },
    )?;
    money(
        g,
        "ny.summary.refund_or_owed",
        "New York refund or amount owed",
        "Form IT-203 refund or owed when nonresident/part-year, else Form IT-201",
        IT201,
        &[
            "ny.it203.required",
            "ny.residency",
            "ny.it203.refund_or_owed",
            "ny.it201.refund_or_owed",
        ],
        |c| {
            if crate::it203::is_it203_active(c) {
                c.get_money("ny.it203.refund_or_owed")
            } else {
                c.get_money("ny.it201.refund_or_owed")
            }
        },
    )?;

    Ok(())
}
