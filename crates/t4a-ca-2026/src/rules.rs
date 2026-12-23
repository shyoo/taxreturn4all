//! Full-year resident California Form 540 and Schedule CA (540) rules for tax year 2026.
//!
//! Specification: `research/specs/2026/ca/f540-core.md`.

use crate::{FilingStatus, Params, Phase2Params};
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};

const F540: &str = "ftb.taxnews-2026-10.2026; ftb.i540es.2026; ftb.p540.2025 pp.12-21";
const LINE_71: &str = "ftb.p540.2025 p.16, Line 71 (W-2, W-2G, 1099-DIV/INT/K/MISC/NEC/OID/R)";
const SCHCA: &str = "ftb.taxnews-2026-10.2026 (SB 711 / SB 1435); ftb.p540.2025 pp.58-68; ftb.p1001.2025; ftb.blank.schca.2025; ftb.sb711-final.2025";
pub(crate) const STATUS: &[&str] = &["ca.filing_status", "us.filing_status"];

/// California TY2026 full-year resident module (Form 540 & Schedule CA core).
pub struct California2026;

impl StateModule for California2026 {
    fn state_code(&self) -> &str {
        "ca"
    }

    fn display_name(&self) -> &str {
        "California"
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
        Some("ca.f540")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ca.f540",
                "Form 540 — California Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ca.f540nr",
                "Form 540NR — California Nonresident or Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new("ca.schca", "Schedule CA (540) — California Adjustments"),
            StateFormMeta::new(
                "ca.schcanr",
                "Schedule CA (540NR) — California Adjustments (Nonresidents or Part-Year Residents)",
            ),
            StateFormMeta::new(
                "ca.schd",
                "Schedule D (540) — California Capital Gain or Loss Adjustment",
            ),
            StateFormMeta::new(
                "ca.f3532",
                "Form FTB 3532 — Head of Household Filing Status Schedule",
            ),
            StateFormMeta::new(
                "ca.f3506",
                "Form FTB 3506 — Child and Dependent Care Expenses Credit",
            ),
            StateFormMeta::new(
                "ca.f3801",
                "Form FTB 3801 — Passive Activity Loss Limitations",
            ),
            StateFormMeta::new(
                "ca.f3885a",
                "Form FTB 3885A — Depreciation and Amortization Adjustments",
            ),
            StateFormMeta::new(
                "ca.schp",
                "Schedule P (540) — Alternative Minimum Tax (2025 floor)",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        registry.add_section("california", "California return (TY2026)");
        for (id, kind, label) in [
            (
                "ca.residency",
                QuestionKind::Choice,
                "California residency status",
            ),
            (
                "ca.filing_status",
                QuestionKind::Choice,
                "California filing status",
            ),
            (
                "ca.ftb3532.confirmed",
                QuestionKind::Bool,
                "Confirmed Head of Household eligibility under Form FTB 3532",
            ),
            (
                "ca.health_coverage.full_year",
                QuestionKind::Bool,
                "Entire tax household had qualifying health coverage all year (2026)",
            ),
            (
                "ca.dependents.count",
                QuestionKind::Count,
                "Number of qualifying California dependents",
            ),
            (
                "ca.is_registered_domestic_partner",
                QuestionKind::Bool,
                "Are you in a California Registered Domestic Partnership (RDP)?",
            ),
            (
                "ca.spouse.itemizes",
                QuestionKind::Bool,
                "Did your spouse itemize deductions on a separate California return (MFS)?",
            ),
            (
                "ca.renters.paid_rent_half_year",
                QuestionKind::Bool,
                "Paid rent on California principal home for at least half of 2026",
            ),
            (
                "ca.renters.lived_with_claiming_person",
                QuestionKind::Bool,
                "Lived with someone who could claim you as a dependent for more than half the year",
            ),
            (
                "ca.renters.property_tax_exempt",
                QuestionKind::Bool,
                "Property lived in was exempt from California property taxes",
            ),
            (
                "ca.renters.claimed_homeowners_exemption",
                QuestionKind::Bool,
                "Claimed California homeowner's property tax exemption during 2026",
            ),
            (
                "ca.hsa.interest",
                QuestionKind::Money,
                "Interest earned inside Health Savings Account (HSA)",
            ),
            (
                "ca.hsa.dividends",
                QuestionKind::Money,
                "Dividends earned inside Health Savings Account (HSA)",
            ),
            (
                "ca.hsa.medical_expenses",
                QuestionKind::Money,
                "Qualified medical expenses paid from HSA distributions (CA-only itemizing)",
            ),
            (
                "ca.interest.us_obligations_excluded_from_box3",
                QuestionKind::Money,
                "U.S. government obligation interest excluded from 1099-INT Box 3",
            ),
            (
                "ca.interest.other_state_municipal",
                QuestionKind::Money,
                "Non-California state and municipal bond interest",
            ),
            (
                "ca.alimony.received_post2018_pre2026",
                QuestionKind::Money,
                "Alimony received under post-2018 / pre-2026 agreements",
            ),
            (
                "ca.alimony.paid_post2018_pre2026",
                QuestionKind::Money,
                "Alimony paid under post-2018 / pre-2026 agreements",
            ),
            (
                "ca.use_tax.method",
                QuestionKind::Choice,
                "Use tax method: none or worksheet (lookup_table unsupported pending 2026 FTB table)",
            ),
            (
                "ca.use_tax.purchases_1000_or_more",
                QuestionKind::Money,
                "Untaxed purchases of individual items $1,000 or more",
            ),
            (
                "ca.use_tax.local_rate",
                QuestionKind::Text,
                "California local sales/use tax rate percentage (e.g. 9.25)",
            ),
            (
                "ca.use_tax.other_state_tax_paid",
                QuestionKind::Money,
                "Sales tax paid to another state on those purchases",
            ),
            (
                "ca.itemized.property_taxes",
                QuestionKind::Money,
                "California real estate and personal property taxes (CA-only itemizers)",
            ),
            (
                "ca.itemized.foreign_property_taxes",
                QuestionKind::Money,
                "Foreign real property taxes paid (Schedule CA Part II line 6, Col. C)",
            ),
            (
                "ca.itemized.home_equity_average",
                QuestionKind::Money,
                "Average balance of non-acquisition home equity debt (CA $100k / $50k MFS limit)",
            ),
            (
                "ca.itemized.home_equity_interest",
                QuestionKind::Money,
                "Interest paid on non-acquisition home equity debt (CA $100k / $50k MFS limit)",
            ),
            (
                "ca.itemized.mortgage_interest",
                QuestionKind::Money,
                "California-qualified home mortgage interest direct override",
            ),
            (
                "ca.itemized.mortgage_eligibility_confirmed",
                QuestionKind::Bool,
                "Confirmed mortgage interest override meets CA $1M/$100k debt limits",
            ),
            (
                "ca.itemized.mortgage_interest_credit",
                QuestionKind::Money,
                "Mortgage interest credit reduction restored on Schedule CA Part II line 8",
            ),
            (
                "ca.itemized.investment_interest",
                QuestionKind::Money,
                "California deductible investment interest expense",
            ),
            (
                "ca.itemized.employee_expenses",
                QuestionKind::Money,
                "Unreimbursed employee business expenses (incl. educator expenses, 2% floor)",
            ),
            (
                "ca.itemized.tax_preparation_fees",
                QuestionKind::Money,
                "Tax preparation fees (2% floor)",
            ),
            (
                "ca.itemized.investment_fees",
                QuestionKind::Money,
                "Other expenses & investment fees (2% floor)",
            ),
            (
                "ca.itemized.gambling_losses",
                QuestionKind::Money,
                "Gross wagering losses (CA allows 100% of non-CA-lottery losses up to winnings)",
            ),
            (
                "ca.itemized.ca_lottery_losses",
                QuestionKind::Money,
                "California State Lottery wagering losses (disallowed for CA)",
            ),
            (
                "ca.estimated_payments_made",
                QuestionKind::Money,
                "2026 California estimated tax payments made",
            ),
            (
                "ca.withholding_592b_593",
                QuestionKind::Money,
                "2026 California Form 592-B / 593 withholding",
            ),
            (
                "ca.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2027 estimated tax",
            ),
        ] {
            registry.register_question(california_question(id, kind, label));
        }
        crate::charity::interview(registry);
        crate::schd::interview(registry);
        crate::rental::interview(registry);
        crate::hoh::interview(registry);
        crate::credits::interview(registry);
        crate::f540nr::interview(registry);
        crate::interview_catalog::apply(registry);
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ca.summary.total_tax".into()),
            refund_or_owed_line: Some("ca.summary.refund_or_owed".into()),
            agi_line: Some("ca.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending late-December 2026 FTB blank PDFs.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_balance_due = graph
            .get_value("ca.summary.amount_owed")
            .as_money()
            .unwrap_or(Money::ZERO)
            > Money::ZERO;
        let mailing_address = if is_balance_due {
            vec![
                "Franchise Tax Board".into(),
                "PO Box 942867".into(),
                "Sacramento CA 94267-0001".into(),
            ]
        } else {
            vec![
                "Franchise Tax Board".into(),
                "PO Box 942840".into(),
                "Sacramento CA 94240-0001".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "TY2026 paper Form 540 PDF export is disabled pending final 2026 FTB blank PDFs."
                    .into(),
                "Attach Copy B of California Form(s) W-2 to Form 540 Side 1 when 2026 forms ship."
                    .into(),
                "Mailing addresses carried from ftb.p540.2025 pending 2026 FTB 540 Booklet.".into(),
            ],
        })
    }
}

fn california_question(
    id: impl Into<String>,
    kind: QuestionKind,
    label: impl Into<String>,
) -> QuestionDef {
    let id = id.into();
    let choices = match id.as_str() {
        "ca.residency" => vec![
            Choice::new("full_year_resident", "Full-year resident (Form 540)"),
            Choice::new("part_year_resident", "Part-year resident (Form 540NR)"),
            Choice::new("nonresident", "Nonresident (Form 540NR)"),
        ],
        "ca.use_tax.method" => vec![
            Choice::new("none", "No use tax due"),
            Choice::new("worksheet", "Use tax worksheet"),
            Choice::new(
                "lookup_table",
                "Lookup table (not supported pending 2026 FTB table)",
            ),
        ],
        "ca.filing_status" => vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married/RDP filing jointly"),
            Choice::new("mfs", "Married/RDP filing separately"),
            Choice::new("hoh", "Head of household"),
            Choice::new("qss", "Qualifying surviving spouse/RDP"),
        ],
        _ => vec![],
    };
    let mut q = QuestionDef::new(id, kind, "california", label).with_citation(F540);
    if !choices.is_empty() {
        q = q.with_choices(choices);
    }
    q
}

pub(crate) fn status(c: &EvalContext) -> FilingStatus {
    let raw = c
        .get_str("ca.filing_status")
        .or_else(|| c.get_str("us.filing_status"));
    match raw {
        Some("single") => FilingStatus::Single,
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => {
            c.emit_error(
                "Select a valid California filing status",
                vec!["ca.filing_status".into()],
                Some(F540.into()),
            );
            FilingStatus::Single
        }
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

pub(crate) fn sum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    deps: &[&str],
) -> Result<(), GraphError> {
    let owned: Vec<String> = deps.iter().map(|s| (*s).to_owned()).collect();
    money(g, id, label, &deps.join(" + "), cite, deps, move |c| {
        owned
            .iter()
            .map(|s| {
                if s.contains('*') {
                    c.sum_money(s)
                } else {
                    c.get_money(s)
                }
            })
            .sum()
    })
}

pub(crate) fn difference(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_owned(), b.to_owned());
    money(
        g,
        id,
        label,
        &format!("max(0, {a} - {b})"),
        cite,
        &[a, b],
        move |c| (c.get_money(&aa) - c.get_money(&bb)).non_negative(),
    )
}

fn times(m: Money, n: i64) -> Money {
    m.mul_rate(Rate::new(i128::from(n), 1))
}

pub(crate) fn transfer(
    g: &mut Graph,
    id: &str,
    upstream: &str,
    cite: &str,
) -> Result<(), GraphError> {
    sum(g, id, id, cite, &[upstream])
}

fn boundary(g: &mut Graph, id: &str, input: &str, cite: &str) -> Result<(), GraphError> {
    let (key, citation) = (input.to_owned(), cite.to_owned());
    money(
        g,
        id,
        id,
        "unsupported when supplied; absent = zero",
        cite,
        &[input],
        move |c| {
            if !c.get(&key).is_absent() {
                c.emit_unsupported(
                    format!("{key} requires a TY2026 California form not yet supported"),
                    vec![key.clone()],
                    Some(citation.clone()),
                );
            }
            c.get_money(&key)
        },
    )
}

pub(crate) fn is_active_val(v: &Value) -> bool {
    match v {
        Value::Absent => false,
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty(),
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Date(_) => true,
    }
}

fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, selected) in [
        ("ca.f540.l1.single", FilingStatus::Single),
        ("ca.f540.l2.joint", FilingStatus::Mfj),
        ("ca.f540.l3.separate", FilingStatus::Mfs),
        ("ca.f540.l4.hoh", FilingStatus::Hoh),
        ("ca.f540.l5.survivor", FilingStatus::Qss),
    ] {
        node(
            g,
            id,
            "Filing status checkbox",
            "checked for the California filing status",
            F540,
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
    }

    node(
        g,
        "ca.scope",
        "California TY2026 support boundaries",
        "full-year resident Form 540 core; out-of-scope forms and unpublished 2026 tables emit Unsupported",
        SCHCA,
        &[
            "ca.residency",
            "ca.residency.status",
            "ca.f540nr.required",
            "ca.filing_status",
            "us.filing_status",
            "ca.is_registered_domestic_partner",
            "ca.ftb3532.confirmed",
            "ca.hoh.ftb3532_confirmed",
            "ca.ftb3532.marital_status",
            "us.hoh.qualifying_people",
            "ca.ftb3514.eligible",
            "ca.f3514.eligible",
            "ca.ftb3514.claim_credit",
            "ca.ftb3514.yctc_eligible",
            "ca.ftb3514.fytc_eligible",
            "ca.ftb3800.*",
            "ca.ftb3803.*",
            "ca.kiddie_tax.*",
            "ca.unsupported.*",
            "ca.hsa.archer_msa_rollover",
            "ca.business.has_depreciation_difference",
            "ca.retirement.has_basis_difference",
        ],
        |c| {
            if let (Some(ca), Some(us)) =
                (c.get_str("ca.filing_status"), c.get_str("us.filing_status"))
                && ca != us
            {
                c.emit_unsupported(
                    "Different federal/California filing statuses require a pro forma return not implemented",
                    vec!["ca.filing_status".into(), "us.filing_status".into()],
                    Some(F540.into()),
                );
            }
            if c.get_bool("ca.is_registered_domestic_partner") {
                c.emit_unsupported(
                    "RDP pro forma federal return adjustments require FTB Pub 737",
                    vec!["ca.is_registered_domestic_partner".into()],
                    Some(F540.into()),
                );
            }
            if status(c) == FilingStatus::Hoh
                && !c.get_bool("ca.ftb3532.confirmed")
                && !c.get_bool("ca.hoh.ftb3532_confirmed")
                && c.get_str("ca.ftb3532.marital_status").is_none()
                && c.get_str("us.hoh.qualifying_people")
                    .unwrap_or_default()
                    .is_empty()
            {
                c.emit_unsupported(
                    "California Head of Household status requires Form FTB 3532 confirmation or qualifying person details",
                    vec!["ca.ftb3532.confirmed".into()],
                    Some(F540.into()),
                );
            }
            for key in [
                "ca.ftb3514.eligible",
                "ca.f3514.eligible",
                "ca.ftb3514.claim_credit",
                "ca.ftb3514.yctc_eligible",
                "ca.ftb3514.fytc_eligible",
            ] {
                if c.get_bool(key) {
                    c.emit_unsupported(
                        "CalEITC / YCTC / FYTC (Form FTB 3514) is unsupported pending late-December 2026 FTB 3514 tables",
                        vec![key.into()],
                        Some(F540.into()),
                    );
                }
            }
            for pattern in ["ca.ftb3800.*", "ca.ftb3803.*", "ca.kiddie_tax.*"] {
                for (k, v) in c.query(pattern) {
                    if is_active_val(v) {
                        c.emit_unsupported(
                            format!("{k} requires a specialty FTB form not implemented in TY2026"),
                            vec![k.to_string()],
                            Some(SCHCA.into()),
                        );
                    }
                }
            }
            for key in [
                "ca.hsa.archer_msa_rollover",
                "ca.business.has_depreciation_difference",
                "ca.retirement.has_basis_difference",
            ] {
                if !c.get(key).is_absent() {
                    c.emit_unsupported(
                        format!("{key} requires FTB 3805P, 3885A, or separate basis calculation"),
                        vec![key.into()],
                        Some(SCHCA.into()),
                    );
                }
            }
            for (key, _) in c.query("ca.unsupported.*") {
                c.emit_unsupported(
                    format!("{key} is outside the resident core"),
                    vec![key.into()],
                    Some(SCHCA.into()),
                );
            }
            Value::Bool(true)
        },
    )?;

    crate::schd::register(g)?;
    crate::rental::register(g)?;
    adjustments(g)?;
    exemptions(g)?;
    itemized(g)?;
    crate::hoh::register(g)?;
    crate::credits::register(g)?;

    sum(g, "ca.f540.l12", "State wages", F540, &["us.w2.*.box16"])?;
    transfer(g, "ca.f540.l13", "us.f1040.l11b", F540)?;

    money(
        g,
        "ca.f540.l14",
        "California subtractions",
        "positive column B plus negative column C",
        SCHCA,
        &["ca.schca.s1.l27.b", "ca.schca.s1.l27.c"],
        |c| {
            c.get_money("ca.schca.s1.l27.b").non_negative()
                + (-c.get_money("ca.schca.s1.l27.c")).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l16",
        "California additions",
        "positive column C plus negative column B",
        SCHCA,
        &["ca.schca.s1.l27.b", "ca.schca.s1.l27.c"],
        |c| {
            c.get_money("ca.schca.s1.l27.c").non_negative()
                + (-c.get_money("ca.schca.s1.l27.b")).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l15",
        "Income after subtractions",
        "line 13 - line 14",
        F540,
        &["ca.f540.l13", "ca.f540.l14"],
        |c| c.get_money("ca.f540.l13") - c.get_money("ca.f540.l14"),
    )?;
    sum(
        g,
        "ca.f540.l17",
        "California AGI",
        F540,
        &["ca.f540.l15", "ca.f540.l16"],
    )?;

    transfer(g, "ca.f540.l18", "ca.schca.s2.l30", F540)?;
    difference(
        g,
        "ca.f540.l19",
        "California taxable income",
        F540,
        "ca.f540.l17",
        "ca.f540.l18",
    )?;

    money(
        g,
        "ca.f540.l31",
        "California tax",
        "2026 Tax Rate Schedules X/Y/Z (Info diagnostic emitted when 0 < l19 <= $100,000 pending printed Tax Table)",
        "ftb.taxnews-2026-10.2026, 2026 California tax rate schedules",
        &["ca.f540.l19", "ca.filing_status", "us.filing_status"],
        |c| {
            let l19 = c.get_money("ca.f540.l19").round_dollars().non_negative();
            let p = Params::load();
            if l19 > Money::ZERO && l19 <= p.tax_table.use_table_below {
                c.emit_info(
                    "Taxable income <= $100,000 computed using 2026 Tax Rate Schedules X/Y/Z; the printed 2026 FTB Tax Table ($100 bands, expected late December 2026) may differ by a few dollars.",
                    vec!["ca.f540.l19".into(), "ca.f540.l31".into()],
                    Some(p.tax_table.source.clone()),
                );
            }
            crate::california_tax(status(c), l19)
        },
    )?;

    difference(
        g,
        "ca.f540.l33",
        "Tax less exemptions",
        F540,
        "ca.f540.l31",
        "ca.f540.l32",
    )?;
    boundary(g, "ca.f540.l34", "ca.additional_tax.g1_5870a", F540)?;
    sum(
        g,
        "ca.f540.l35",
        "Tax before credits",
        F540,
        &["ca.f540.l33", "ca.f540.l34"],
    )?;

    money(
        g,
        "ca.f540.l40",
        "Child and dependent care credit",
        "min(FTB3506 line12, max(0, Form540 line35 - Schedule P line24))",
        "ftb.f3506.2025; ftb.schp.2025 Part III Section A1; R&TC § 17052.6",
        &["ca.f3506.l12", "ca.f540.l35", "ca.schp.l24"],
        |c| {
            c.get_money("ca.f3506.l12")
                .min((c.get_money("ca.f540.l35") - c.get_money("ca.schp.l24")).non_negative())
        },
    )?;
    for n in [43, 44, 45] {
        boundary(
            g,
            &format!("ca.f540.l{n}"),
            &format!("ca.special_credit.l{n}"),
            F540,
        )?;
    }
    renters(g)?;
    sum(
        g,
        "ca.f540.l47",
        "Total nonrefundable credits",
        F540,
        &[
            "ca.f540.l40",
            "ca.f540.l43",
            "ca.f540.l44",
            "ca.f540.l45",
            "ca.f540.l46",
        ],
    )?;
    difference(
        g,
        "ca.f540.l48",
        "Tax less credits",
        F540,
        "ca.f540.l35",
        "ca.f540.l47",
    )?;

    crate::amt::register(g)?;
    money(
        g,
        "ca.mental_health.excess",
        "Taxable income exceeding Behavioral Health Services Tax threshold",
        "max(0, line 19 - $1,000,000)",
        &Params::load().mental_health_tax.source,
        &["ca.f540.l19"],
        |c| {
            (c.get_money("ca.f540.l19") - Params::load().mental_health_tax.threshold).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l62",
        "Behavioral Health Services Tax",
        "round(excess taxable income * 1%)",
        &Params::load().mental_health_tax.source,
        &["ca.mental_health.excess"],
        |c| {
            c.get_money("ca.mental_health.excess")
                .mul_rate(Params::load().mental_health_tax.rate)
        },
    )?;
    boundary(g, "ca.f540.l63", "ca.other_taxes", F540)?;
    sum(
        g,
        "ca.f540.l64",
        "Total California tax",
        F540,
        &["ca.f540.l48", "ca.f540.l61", "ca.f540.l62", "ca.f540.l63"],
    )?;

    money(
        g,
        "ca.f540.l71",
        "California withholding",
        "Total California income tax withheld from W-2, W-2G, and Forms 1099",
        LINE_71,
        &[
            "us.w2.*.box17",
            "us.w2.*.box15",
            "us.w2g.*.box15",
            "us.w2g.*.box13",
            "us.1099-r.*.box14",
            "us.1099-r.*.box15",
            "us.1099-int.*.box17",
            "us.1099-int.*.box15",
            "us.1099-div.*.box16",
            "us.1099-div.*.box14",
            "us.1099-misc.*.box16",
            "us.1099-misc.*.box17",
            "us.1099-nec.*.box5",
            "us.1099-nec.*.box6",
            "us.1099-oid.*.box14",
            "us.1099-oid.*.box12",
            "us.1099-k.*.box8",
            "us.1099-k.*.box6",
            "ca.1099.*.ca_withheld",
        ],
        |c| {
            let mut withheld = c.sum_money("ca.1099.*.ca_withheld");
            let doc_specs = [
                ("W-2", "us.w2.*.box17", ".box17", ".box15", "box 15"),
                ("W-2G", "us.w2g.*.box15", ".box15", ".box13", "box 13"),
                ("1099-R", "us.1099-r.*.box14", ".box14", ".box15", "box 15"),
                (
                    "1099-INT",
                    "us.1099-int.*.box17",
                    ".box17",
                    ".box15",
                    "box 15",
                ),
                (
                    "1099-DIV",
                    "us.1099-div.*.box16",
                    ".box16",
                    ".box14",
                    "box 14",
                ),
                (
                    "1099-MISC",
                    "us.1099-misc.*.box16",
                    ".box16",
                    ".box17",
                    "box 17",
                ),
                ("1099-NEC", "us.1099-nec.*.box5", ".box5", ".box6", "box 6"),
                (
                    "1099-OID",
                    "us.1099-oid.*.box14",
                    ".box14",
                    ".box12",
                    "box 12",
                ),
                ("1099-K", "us.1099-k.*.box8", ".box8", ".box6", "box 6"),
            ];
            for (doc_name, pattern, tax_box, state_box, box_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(s) if s.eq_ignore_ascii_case("CA") => {
                            withheld += v.as_money().unwrap_or(Money::ZERO);
                        }
                        None if v.as_money().is_some_and(|m| !m.is_zero()) => {
                            c.emit_unsupported(
                                format!("{doc_name} state withholding requires {box_label} to identify California"),
                                vec![state_id],
                                Some(LINE_71.into()),
                            );
                        }
                        _ => {}
                    }
                }
            }
            withheld
        },
    )?;

    transfer(g, "ca.f540.l72", "ca.estimated_payments_made", F540)?;
    transfer(g, "ca.f540.l73", "ca.withholding_592b_593", F540)?;
    boundary(g, "ca.f540.l74", "ca.refundable_credit.other", F540)?;
    for (n, upstream) in [
        (75, "ca.f3514.l20"),
        (76, "ca.f3514.l28"),
        (77, "ca.f3514.l39"),
    ] {
        boundary(g, &format!("ca.f540.l{n}"), upstream, F540)?;
    }

    sum(
        g,
        "ca.f540.l78",
        "Total California payments",
        F540,
        &[
            "ca.f540.l71",
            "ca.f540.l72",
            "ca.f540.l73",
            "ca.f540.l74",
            "ca.f540.l75",
            "ca.f540.l76",
            "ca.f540.l77",
        ],
    )?;

    use_tax(g)?;

    money(
        g,
        "ca.f540.l92",
        "Individual shared responsibility penalty",
        "zero for confirmed full-year household coverage; otherwise FTB 3853 unsupported",
        F540,
        &["ca.health_coverage.full_year"],
        |c| {
            if !c.get_bool("ca.health_coverage.full_year") {
                c.emit_unsupported(
                    "Confirm full-year household health coverage or complete unsupported Form FTB 3853",
                    vec!["ca.health_coverage.full_year".into()],
                    Some(F540.into()),
                );
            }
            Money::ZERO
        },
    )?;

    for (n, a, b) in [
        (93, 78, 91),
        (94, 91, 78),
        (95, 93, 92),
        (96, 92, 93),
        (97, 95, 64),
        (100, 64, 95),
    ] {
        difference(
            g,
            &format!("ca.f540.l{n}"),
            "Payment/tax balance",
            F540,
            &format!("ca.f540.l{a}"),
            &format!("ca.f540.l{b}"),
        )?;
    }

    money(
        g,
        "ca.f540.l98",
        "Apply overpayment to 2027 estimated tax",
        "elected amount cannot exceed line 97",
        F540,
        &["ca.refund.apply_to_estimated_tax", "ca.f540.l97"],
        |c| {
            let elected = c.get_money("ca.refund.apply_to_estimated_tax");
            let available = c.get_money("ca.f540.l97");
            if elected < Money::ZERO || elected > available {
                c.emit_error(
                    "Estimated-tax election exceeds available overpayment",
                    vec!["ca.refund.apply_to_estimated_tax".into()],
                    Some(F540.into()),
                );
            }
            elected.non_negative().min(available)
        },
    )?;

    difference(
        g,
        "ca.f540.l99",
        "Available overpayment",
        F540,
        "ca.f540.l97",
        "ca.f540.l98",
    )?;

    sum(
        g,
        "ca.f540.l110",
        "Voluntary contributions",
        F540,
        &["ca.contributions.*"],
    )?;

    money(
        g,
        "ca.f540.l111",
        "Amount owed",
        "max(0, use-tax balance + ISR balance + tax due + contributions - available overpayment)",
        F540,
        &[
            "ca.f540.l94",
            "ca.f540.l96",
            "ca.f540.l100",
            "ca.f540.l110",
            "ca.f540.l99",
        ],
        |c| {
            (c.get_money("ca.f540.l94")
                + c.get_money("ca.f540.l96")
                + c.get_money("ca.f540.l100")
                + c.get_money("ca.f540.l110")
                - c.get_money("ca.f540.l99"))
            .non_negative()
        },
    )?;

    boundary(g, "ca.f540.l112", "ca.late_penalties_interest", F540)?;
    boundary(g, "ca.f540.l113", "ca.f5805.penalty", F540)?;

    money(
        g,
        "ca.f540.l114",
        "Total amount due",
        "max(0, line 111 + penalties - remaining overpayment)",
        F540,
        &[
            "ca.f540.l111",
            "ca.f540.l112",
            "ca.f540.l113",
            "ca.f540.l99",
            "ca.f540.l110",
        ],
        |c| {
            (c.get_money("ca.f540.l111")
                + c.get_money("ca.f540.l112")
                + c.get_money("ca.f540.l113")
                - (c.get_money("ca.f540.l99") - c.get_money("ca.f540.l110")).non_negative())
            .non_negative()
        },
    )?;

    money(
        g,
        "ca.f540.l115",
        "Refund",
        "max(0, line 99 - contributions - penalties)",
        F540,
        &[
            "ca.f540.l99",
            "ca.f540.l110",
            "ca.f540.l112",
            "ca.f540.l113",
        ],
        |c| {
            (c.get_money("ca.f540.l99")
                - c.get_money("ca.f540.l110")
                - c.get_money("ca.f540.l112")
                - c.get_money("ca.f540.l113"))
            .non_negative()
        },
    )?;

    money(
        g,
        "ca.f540.refund_or_owed",
        "California refund or amount owed",
        "line 115 - line 114",
        F540,
        &["ca.f540.l115", "ca.f540.l114"],
        |c| c.get_money("ca.f540.l115") - c.get_money("ca.f540.l114"),
    )?;

    // Register Form 540NR / Schedule CA (540NR) and dynamic dashboard summary nodes
    crate::f540nr::register(g)?;

    Ok(())
}

fn adjustments(g: &mut Graph) -> Result<(), GraphError> {
    for line in [
        "1a", "1b", "1c", "1d", "1e", "1f", "1g", "1h", "1z", "2b", "3b", "4b", "5b", "6b", "7a",
    ] {
        transfer(
            g,
            &format!("ca.schca.l{line}.a"),
            &format!("us.f1040.l{line}"),
            SCHCA,
        )?;
    }
    for line in ["2a", "3a", "4a", "5a", "6a"] {
        transfer(
            g,
            &format!("ca.schca.l{line}"),
            &format!("us.f1040.l{line}"),
            SCHCA,
        )?;
    }
    let section_b_lines: Vec<String> = ["1", "2a", "3", "4", "5", "6", "7"]
        .into_iter()
        .map(str::to_owned)
        .chain("abcdefghijklmnopqrstuvz".chars().map(|l| format!("8{l}")))
        .collect();
    let section_c_lines: Vec<String> = (11..=21)
        .map(|n| {
            if n == 19 {
                "19a".to_owned()
            } else {
                n.to_string()
            }
        })
        .chain(["23".to_owned()])
        .chain("abcdefghijkz".chars().map(|l| format!("24{l}")))
        .chain(["25".to_owned()])
        .collect();
    for line in section_b_lines.iter().chain(&section_c_lines) {
        transfer(
            g,
            &format!("ca.schca.s1.l{line}.a"),
            &format!("us.sch1.l{line}"),
            SCHCA,
        )?;
    }
    transfer(g, "ca.schca.s1.l9a.a", "us.sch1.l9", SCHCA)?;

    // Section A, columns B and C
    money(
        g,
        "ca.schca.l1h.c",
        "Employer HSA contributions",
        "sum W-2 box 12 code W",
        SCHCA,
        &["us.w2.**"],
        |c| {
            c.query("us.w2.**")
                .iter()
                .filter(|(id, v)| {
                    id.contains(".box12") && id.ends_with(".code") && v.as_str() == Some("W")
                })
                .map(|(id, _)| c.get_money(&id.replace(".code", ".amount")))
                .sum()
        },
    )?;
    node(
        g,
        "ca.schca.l1h.description",
        "Type of other earned income",
        "named when line 1h carries employer HSA contributions",
        SCHCA,
        &["ca.schca.l1h.c"],
        |c| {
            if c.get_money("ca.schca.l1h.c").is_zero() {
                Value::Absent
            } else {
                Value::Text("Employer HSA contribution".into())
            }
        },
    )?;
    sum(
        g,
        "ca.schca.l1z.c",
        "Wage and earned income additions",
        SCHCA,
        &["ca.schca.l1h.c"],
    )?;
    sum(
        g,
        "ca.schca.l2b.b",
        "U.S. obligation interest subtraction",
        SCHCA,
        &[
            "us.1099-int.*.box3",
            "ca.interest.us_obligations_excluded_from_box3",
        ],
    )?;
    sum(
        g,
        "ca.schca.l2b.c",
        "California taxable interest additions",
        SCHCA,
        &["ca.hsa.interest", "ca.interest.other_state_municipal"],
    )?;
    transfer(g, "ca.schca.l3b.c", "ca.hsa.dividends", SCHCA)?;
    transfer(g, "ca.schca.l6b.b", "us.f1040.l6b", SCHCA)?;

    // Section B, columns B and C
    for (id, upstream) in [
        ("ca.schca.s1.l1.b", "us.sch1.l1"),
        ("ca.schca.s1.l7.b", "us.sch1.l7"),
        ("ca.schca.s1.l8f.b", "us.sch1.l8f"),
    ] {
        transfer(g, id, upstream, SCHCA)?;
    }
    transfer(
        g,
        "ca.schca.s1.l2a.c",
        "ca.alimony.received_post2018_pre2026",
        SCHCA,
    )?;
    sum(
        g,
        "ca.schca.s1.l9a.b",
        "Other income subtractions",
        SCHCA,
        &["ca.schca.s1.l8f.b"],
    )?;

    let line_10_a: Vec<String> = ["1z", "2b", "3b", "4b", "5b", "6b", "7a"]
        .iter()
        .map(|l| format!("ca.schca.l{l}.a"))
        .chain(
            ["1", "2a", "3", "4", "5", "6", "7", "9a"]
                .iter()
                .map(|l| format!("ca.schca.s1.l{l}.a")),
        )
        .collect();
    let line_10_a: Vec<&str> = line_10_a.iter().map(String::as_str).collect();
    sum(g, "ca.schca.s1.l10.a", "Federal income", SCHCA, &line_10_a)?;
    sum(
        g,
        "ca.schca.s1.l10.b",
        "Income subtractions",
        SCHCA,
        &[
            "ca.schca.l2b.b",
            "ca.schca.l6b.b",
            "ca.schca.l7a.b",
            "ca.schca.s1.l1.b",
            "ca.schca.s1.l5.b",
            "ca.schca.s1.l7.b",
            "ca.schca.s1.l9a.b",
        ],
    )?;
    sum(
        g,
        "ca.schca.s1.l10.c",
        "Income additions",
        SCHCA,
        &[
            "ca.schca.l1z.c",
            "ca.schca.l2b.c",
            "ca.schca.l3b.c",
            "ca.schca.l7a.c",
            "ca.schca.s1.l2a.c",
            "ca.schca.s1.l5.c",
        ],
    )?;

    // Section C, columns B and C
    for (id, upstream) in [
        ("ca.schca.s1.l11.b", "us.sch1.l11"),
        ("ca.schca.s1.l13.b", "us.sch1.l13"),
    ] {
        transfer(g, id, upstream, SCHCA)?;
    }
    transfer(
        g,
        "ca.schca.s1.l19a.c",
        "ca.alimony.paid_post2018_pre2026",
        SCHCA,
    )?;

    let line_26_a: Vec<String> = section_c_lines
        .iter()
        .filter(|l| !l.starts_with("24"))
        .map(|l| format!("ca.schca.s1.l{l}.a"))
        .collect();
    let line_26_a: Vec<&str> = line_26_a.iter().map(String::as_str).collect();
    sum(
        g,
        "ca.schca.s1.l26.a",
        "Federal adjustments to income",
        SCHCA,
        &line_26_a,
    )?;
    sum(
        g,
        "ca.schca.s1.l26.b",
        "Disallowed federal adjustments",
        SCHCA,
        &["ca.schca.s1.l11.b", "ca.schca.s1.l13.b"],
    )?;
    sum(
        g,
        "ca.schca.s1.l26.c",
        "Additional California adjustments",
        SCHCA,
        &["ca.schca.s1.l19a.c"],
    )?;

    for col in ["a", "b", "c"] {
        let (a, b) = (
            format!("ca.schca.s1.l10.{col}"),
            format!("ca.schca.s1.l26.{col}"),
        );
        let (aa, bb) = (a.clone(), b.clone());
        money(
            g,
            &format!("ca.schca.s1.l27.{col}"),
            "Net California adjustment",
            "line 10 - line 26 (signed)",
            SCHCA,
            &[&a, &b],
            move |c| c.get_money(&aa) - c.get_money(&bb),
        )?;
    }
    Ok(())
}

fn exemptions(g: &mut Graph) -> Result<(), GraphError> {
    for person in ["taxpayer", "spouse"] {
        for field in ["can_be_claimed_as_dependent", "is_blind", "is_senior"] {
            let (ca, us) = (
                format!("ca.{person}.{field}"),
                format!("us.{person}.{field}"),
            );
            let dob = format!("us.{person}.dob");
            let (cc, uu, dd) = (ca.clone(), us.clone(), dob.clone());
            let senior = field == "is_senior";
            node(
                g,
                &format!("ca.exemptions.{person}.{field}"),
                field,
                "California answer, otherwise federal fact (senior dob <= 1962-01-01)",
                F540,
                &[&ca, &us, &dob],
                move |c| {
                    let answer = c
                        .get(&cc)
                        .as_bool()
                        .or_else(|| c.get(&uu).as_bool())
                        .unwrap_or_else(|| {
                            senior && c.get_date(&dd).is_some_and(|d| d <= Date::new(1962, 1, 1))
                        });
                    Value::Bool(answer)
                },
            )?;
        }
    }

    for (n, selected) in [
        (1, FilingStatus::Single),
        (2, FilingStatus::Mfj),
        (3, FilingStatus::Mfs),
        (4, FilingStatus::Hoh),
        (5, FilingStatus::Qss),
    ] {
        node(
            g,
            &format!("ca.f540.l{n}"),
            "Filing status",
            "selected California filing status",
            F540,
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
    }

    node(
        g,
        "ca.f540.l6",
        "Claimable dependent",
        "taxpayer or joint spouse claimable",
        F540,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
            "ca.exemptions.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent")
                    || (status(c) == FilingStatus::Mfj
                        && c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent")),
            )
        },
    )?;

    node(
        g,
        "ca.f540.l7.count",
        "Personal exemption count",
        "one; joint/QSS two; exclude claimable persons",
        F540,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
            "ca.exemptions.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            let claimed = c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent");
            let s = status(c);
            let count = if s == FilingStatus::Mfj {
                i64::from(!claimed)
                    + i64::from(!c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent"))
            } else if claimed {
                0
            } else if s == FilingStatus::Qss {
                2
            } else {
                1
            };
            Value::Integer(count)
        },
    )?;

    for (n, field) in [(8, "is_blind"), (9, "is_senior")] {
        let (tp, sp) = (
            format!("ca.exemptions.taxpayer.{field}"),
            format!("ca.exemptions.spouse.{field}"),
        );
        let (t, s) = (tp.clone(), sp.clone());
        node(
            g,
            &format!("ca.f540.l{n}.count"),
            field,
            "qualifying taxpayer plus joint spouse, excluding persons claimable by others",
            F540,
            &[
                "ca.filing_status",
                "us.filing_status",
                &tp,
                &sp,
                "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
                "ca.exemptions.spouse.can_be_claimed_as_dependent",
            ],
            move |c| {
                Value::Integer(
                    i64::from(
                        c.get_bool(&t)
                            && !c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent"),
                    ) + i64::from(
                        status(c) == FilingStatus::Mfj
                            && c.get_bool(&s)
                            && !c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent"),
                    ),
                )
            },
        )?;
    }

    node(
        g,
        "ca.f540.l10.count",
        "Dependent exemption count",
        "California count or federal dependent count",
        F540,
        &["ca.dependents.count", "us.dependents.count"],
        |c| {
            Value::Integer(
                c.get("ca.dependents.count")
                    .as_integer()
                    .unwrap_or_else(|| c.get_integer("us.dependents.count"))
                    .max(0),
            )
        },
    )?;

    let ex = &Params::load().exemption_credits;
    for (n, amount) in [
        (7, ex.personal),
        (8, ex.blind),
        (9, ex.senior),
        (10, ex.dependent),
    ] {
        let count = format!("ca.f540.l{n}.count");
        let key = count.clone();
        let is_blind = n == 8;
        money(
            g,
            &format!("ca.f540.l{n}"),
            "Exemption credit",
            "count * 2026 credit ($158 personal/blind/senior; $491 dependent)",
            &ex.source,
            &[&count],
            move |c| {
                let cnt = c.get_integer(&key);
                if is_blind && cnt > 0 {
                    c.emit_info(
                        "TY2026 blind exemption credit uses $158 R&TC § 17054 parity with personal/senior credit pending late-December 2026 FTB 540 Booklet confirmation.",
                        vec!["ca.f540.l8".into()],
                        Some(Params::load().exemption_credits.source.clone()),
                    );
                }
                times(amount, cnt)
            },
        )?;
    }

    sum(
        g,
        "ca.f540.l11",
        "Total exemption credit",
        &ex.source,
        &["ca.f540.l7", "ca.f540.l8", "ca.f540.l9", "ca.f540.l10"],
    )?;

    money(
        g,
        "ca.f540.l32",
        "Exemption credit after AGI phaseout boundary",
        "l11 when federal AGI <= TY2025 phaseout floor; Unsupported above floor pending 2026 FTB thresholds",
        &ex.source,
        &[
            "ca.f540.l13",
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l11",
        ],
        |c| {
            let p = &Params::load().exemption_credits;
            let l11 = c.get_money("ca.f540.l11");
            let l13 = c.get_money("ca.f540.l13");
            let floor = *p.phaseout_floor_2025.get(status(c));
            if l13 > floor && l11 > Money::ZERO {
                c.emit_unsupported(
                    "2026 California exemption credit AGI phaseout thresholds are not yet published (above conservative TY2025 floor)",
                    vec!["ca.f540.l32".into(), "ca.f540.l13".into()],
                    Some(p.source.clone()),
                );
                return Money::ZERO;
            }
            l11
        },
    )?;

    Ok(())
}

fn itemized(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.standard_deduction",
        "California standard deduction",
        "2026 basic standard deduction ($5,900 / $11,800; $0 if MFS spouse itemizes; Unsupported if dependent)",
        &Params::load().standard_deduction.source,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l6",
            "ca.spouse.itemizes",
        ],
        |c| {
            let p = &Params::load().standard_deduction;
            let s = status(c);
            if s == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes") {
                return Money::ZERO;
            }
            if c.get_bool("ca.f540.l6") {
                c.emit_unsupported(
                    "2026 California dependent standard deduction minimum and earned-income add-on are not yet published by FTB",
                    vec!["ca.f540.l6".into(), "ca.standard_deduction".into()],
                    Some(p.source.clone()),
                );
                return Money::ZERO;
            }
            *p.basic.get(s)
        },
    )?;

    // --- Medical & Dental Expenses (Schedule CA Part II Lines 1–4) ---
    for (n, upstream) in [
        ("1", "us.scha.l1"),
        ("2", "us.scha.l2"),
        ("3", "us.scha.l3"),
        ("4", "us.scha.l4"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}.a"), upstream, SCHCA)?;
    }
    money(
        g,
        "ca.schca.s2.l4",
        "California medical deduction (Schedule CA Line 4)",
        "max(0, (ca.itemized.medical_expenses ?? us.scha.l1) + ca.hsa.medical_expenses - round(7.5% * max(0, FAGI)))",
        &Phase2Params::load().medical.source,
        &[
            "us.scha.l1",
            "ca.itemized.medical_expenses",
            "ca.hsa.medical_expenses",
            "ca.f540.l13",
        ],
        |c| {
            let medical = c
                .get("ca.itemized.medical_expenses")
                .as_money()
                .unwrap_or_else(|| c.get_money("us.scha.l1"));
            let floor = c
                .get_money("ca.f540.l13")
                .non_negative()
                .mul_rate_dollars(Phase2Params::load().medical.agi_floor_rate);
            (medical + c.get_money("ca.hsa.medical_expenses") - floor).non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l4.b",
        "Schedule CA Line 4 Column B — Medical subtraction",
        SCHCA,
        "ca.schca.s2.l4.a",
        "ca.schca.s2.l4",
    )?;
    difference(
        g,
        "ca.schca.s2.l4.c",
        "Schedule CA Line 4 Column C — Medical addition",
        SCHCA,
        "ca.schca.s2.l4",
        "ca.schca.s2.l4.a",
    )?;

    // --- Taxes You Paid (Schedule CA Part II Lines 5a–7; uncapped property taxes, no income/sales/foreign income tax) ---
    for (n, upstream) in [
        ("5a", "us.scha.l5a"),
        ("5b", "us.scha.l5b"),
        ("5c", "us.scha.l5c"),
        ("5d", "us.scha.l5d"),
        ("5e", "us.scha.l5e"),
        ("6", "us.scha.l6"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}.a"), upstream, SCHCA)?;
    }
    transfer(g, "ca.schca.s2.l5a.b", "ca.schca.s2.l5a.a", SCHCA)?;
    transfer(g, "ca.schca.s2.l5e.b", "ca.schca.s2.l5a.b", SCHCA)?;
    money(
        g,
        "ca.schca.s2.l5e.c",
        "Schedule CA Line 5e Column C — Excess SALT over federal cap restored",
        "max(0, us.scha.l5d - us.scha.l5e)",
        SCHCA,
        &[
            "ca.schca.s2.l5a.a",
            "ca.schca.s2.l5b.a",
            "ca.schca.s2.l5c.a",
            "ca.schca.s2.l5d.a",
            "ca.schca.s2.l5e.a",
        ],
        |c| {
            let l5d = if !c.get("ca.schca.s2.l5d.a").is_absent()
                && !c.get_money("ca.schca.s2.l5d.a").is_zero()
            {
                c.get_money("ca.schca.s2.l5d.a")
            } else {
                c.get_money("ca.schca.s2.l5a.a")
                    + c.get_money("ca.schca.s2.l5b.a")
                    + c.get_money("ca.schca.s2.l5c.a")
            };
            (l5d - c.get_money("ca.schca.s2.l5e.a")).non_negative()
        },
    )?;
    transfer(g, "ca.schca.s2.l6.b", "ca.schca.s2.l6.a", SCHCA)?;
    transfer(
        g,
        "ca.schca.s2.l6.c",
        "ca.itemized.foreign_property_taxes",
        SCHCA,
    )?;
    sum(
        g,
        "ca.schca.s2.l7.a",
        "Schedule CA Line 7 Column A — Federal taxes paid",
        SCHCA,
        &["ca.schca.s2.l5e.a", "ca.schca.s2.l6.a"],
    )?;
    money(
        g,
        "ca.schca.s2.l7.b",
        "Schedule CA Line 7 Column B — Tax subtractions",
        "l5e.b + l6.b (plus reduction if ca.itemized.property_taxes < federal property tax)",
        SCHCA,
        &[
            "ca.schca.s2.l5e.a",
            "ca.schca.s2.l5e.b",
            "ca.schca.s2.l5e.c",
            "ca.schca.s2.l6.b",
            "ca.itemized.property_taxes",
        ],
        |c| {
            let base = c.get_money("ca.schca.s2.l5e.b") + c.get_money("ca.schca.s2.l6.b");
            if let Some(ca_prop) = c.get("ca.itemized.property_taxes").as_money() {
                let fed_prop = c.get_money("ca.schca.s2.l5e.a") - c.get_money("ca.schca.s2.l5e.b")
                    + c.get_money("ca.schca.s2.l5e.c");
                base + (fed_prop - ca_prop).non_negative()
            } else {
                base
            }
        },
    )?;
    money(
        g,
        "ca.schca.s2.l7.c",
        "Schedule CA Line 7 Column C — Tax additions",
        "l5e.c + l6.c (plus ca.itemized.property_taxes addition if provided)",
        SCHCA,
        &[
            "ca.schca.s2.l5e.a",
            "ca.schca.s2.l5e.b",
            "ca.schca.s2.l5e.c",
            "ca.schca.s2.l6.c",
            "ca.itemized.property_taxes",
        ],
        |c| {
            let base = c.get_money("ca.schca.s2.l5e.c") + c.get_money("ca.schca.s2.l6.c");
            if let Some(ca_prop) = c.get("ca.itemized.property_taxes").as_money() {
                let fed_prop = c.get_money("ca.schca.s2.l5e.a") - c.get_money("ca.schca.s2.l5e.b")
                    + c.get_money("ca.schca.s2.l5e.c");
                base + (ca_prop - fed_prop).non_negative()
            } else {
                base
            }
        },
    )?;
    money(
        g,
        "ca.schca.s2.l7",
        "California deductible taxes (Schedule CA Line 7)",
        "(ca.itemized.property_taxes ?? (us.scha.l5b + us.scha.l5c)) + ca.itemized.foreign_property_taxes",
        SCHCA,
        &["ca.schca.s2.l7.a", "ca.schca.s2.l7.b", "ca.schca.s2.l7.c"],
        |c| {
            (c.get_money("ca.schca.s2.l7.a") - c.get_money("ca.schca.s2.l7.b")
                + c.get_money("ca.schca.s2.l7.c"))
            .non_negative()
        },
    )?;

    // --- Interest You Paid (Schedule CA Part II Lines 8a–10; $1M acq + $100k home equity, 0% MIP) ---
    for (n, upstream) in [
        ("8a", "us.scha.l8a"),
        ("8b", "us.scha.l8b"),
        ("8c", "us.scha.l8c"),
        ("8d", "us.scha.l8d"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}.a"), upstream, SCHCA)?;
    }
    transfer(g, "ca.schca.s2.l8d.b", "ca.schca.s2.l8d.a", SCHCA)?;
    sum(
        g,
        "ca.schca.s2.l8e.a",
        "Schedule CA Line 8e Column A — Federal mortgage interest and MIP",
        SCHCA,
        &[
            "ca.schca.s2.l8a.a",
            "ca.schca.s2.l8b.a",
            "ca.schca.s2.l8c.a",
            "ca.schca.s2.l8d.a",
        ],
    )?;

    money(
        g,
        "ca.schca.ws.mortgage.ca_allowed",
        "California qualified home mortgage interest ($1M acq + $100k home equity; $500k/$50k MFS)",
        "Pub 936 Table 1 ratio rounded to 3 places under CA $1,000,000 / $100,000 limits (or explicit ca.itemized.mortgage_interest)",
        &Phase2Params::load().mortgage.source,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.schca.s2.l8a.a",
            "ca.schca.s2.l8b.a",
            "ca.schca.s2.l8c.a",
            "us.1098.*.box1",
            "us.scha.mortgage_interest_1098",
            "us.scha.mortgage.interest_not_reported",
            "us.scha.mortgage_interest_unreported",
            "us.scha.mortgage_points",
            "us.scha.mortgage.points_reported.current",
            "us.scha.mortgage.points_unreported.current",
            "us.scha.ws.mortgage.l1",
            "us.scha.ws.mortgage.l2",
            "us.scha.ws.mortgage.l7",
            "us.scha.ws.mortgage.l13",
            "us.scha.mortgage.grandfathered_average",
            "us.scha.mortgage.older_acquisition_average",
            "us.scha.mortgage.newer_acquisition_average",
            "ca.itemized.home_equity_average",
            "ca.itemized.home_equity_interest",
            "ca.itemized.mortgage_interest",
            "ca.itemized.mortgage_eligibility_confirmed",
        ],
        |c| {
            if let Some(direct) = c.get("ca.itemized.mortgage_interest").as_money() {
                if !c.get_bool("ca.itemized.mortgage_eligibility_confirmed") {
                    c.emit_unsupported(
                        "Confirm mortgage interest meets California acquisition/equity debt limits",
                        vec!["ca.itemized.mortgage_eligibility_confirmed".into()],
                        Some(SCHCA.into()),
                    );
                }
                return direct.non_negative();
            }

            let fed_mort_ex_mip = c.get_money("ca.schca.s2.l8a.a")
                + c.get_money("ca.schca.s2.l8b.a")
                + c.get_money("ca.schca.s2.l8c.a");
            let grandfathered = if !c.get("us.scha.ws.mortgage.l1").is_absent() {
                c.get_money("us.scha.ws.mortgage.l1").non_negative()
            } else {
                c.get_money("us.scha.mortgage.grandfathered_average")
                    .non_negative()
            };
            let older_acq = if !c.get("us.scha.ws.mortgage.l2").is_absent() {
                c.get_money("us.scha.ws.mortgage.l2").non_negative()
            } else {
                c.get_money("us.scha.mortgage.older_acquisition_average")
                    .non_negative()
            };
            let newer_acq = if !c.get("us.scha.ws.mortgage.l7").is_absent() {
                c.get_money("us.scha.ws.mortgage.l7").non_negative()
            } else {
                c.get_money("us.scha.mortgage.newer_acquisition_average")
                    .non_negative()
            };
            let he_avg = c
                .get_money("ca.itemized.home_equity_average")
                .non_negative();
            let acq_avg = older_acq + newer_acq;
            let total_avg = grandfathered + acq_avg + he_avg;

            let gross_fed_mort = if !c.get("us.scha.ws.mortgage.l13").is_absent() {
                c.get_money("us.scha.ws.mortgage.l13").non_negative()
                    + c.get_money("us.scha.mortgage.points_reported.current")
                        .non_negative()
                    + c.get_money("us.scha.mortgage.points_unreported.current")
                        .non_negative()
                    + c.get_money("us.scha.mortgage_points").non_negative()
            } else {
                let raw = c.sum_money("us.1098.*.box1")
                    + c.get_money("us.scha.mortgage_interest_1098").non_negative()
                    + c.get_money("us.scha.mortgage.interest_not_reported")
                        .non_negative()
                    + c.get_money("us.scha.mortgage_interest_unreported")
                        .non_negative()
                    + c.get_money("us.scha.mortgage_points").non_negative();
                if raw.is_zero() && fed_mort_ex_mip > Money::ZERO {
                    fed_mort_ex_mip
                } else {
                    raw
                }
            };
            let he_int = c
                .get_money("ca.itemized.home_equity_interest")
                .non_negative();
            let gross_total_mort = gross_fed_mort + he_int;

            if he_int > Money::ZERO && he_avg.is_zero() {
                c.emit_unsupported(
                    "Home equity debt interest requires average home equity debt balance (ca.itemized.home_equity_average) for CA $100k/$50k limit",
                    vec!["ca.itemized.home_equity_average".into()],
                    Some(Phase2Params::load().mortgage.source.clone()),
                );
                return fed_mort_ex_mip;
            }

            if total_avg > Money::ZERO {
                let mp = &Phase2Params::load().mortgage;
                let div = if status(c) == FilingStatus::Mfs {
                    i128::from(mp.mfs_divisor)
                } else {
                    1
                };
                let acq_limit = mp.acq_limit.mul_rate_dollars(Rate::new(1, div));
                let he_limit = mp.he_limit.mul_rate_dollars(Rate::new(1, div));
                let qual_acq =
                    grandfathered + acq_avg.min((acq_limit - grandfathered).non_negative());
                let qual_he = he_avg.min(he_limit);
                let qual_total = (qual_acq + qual_he).min(total_avg);
                let ratio = qual_total
                    .ratio(total_avg)
                    .unwrap_or(Rate::ZERO)
                    .round_places(3);
                gross_total_mort.mul_rate_dollars(ratio)
            } else {
                fed_mort_ex_mip
            }
        },
    )?;

    money(
        g,
        "ca.schca.s2.l8e.b",
        "Schedule CA Line 8e Column B — Mortgage interest and MIP subtractions",
        "l8d.b + max(0, (l8a.a + l8b.a + l8c.a) - ca_mort)",
        SCHCA,
        &[
            "ca.schca.s2.l8a.a",
            "ca.schca.s2.l8b.a",
            "ca.schca.s2.l8c.a",
            "ca.schca.s2.l8d.b",
            "ca.schca.ws.mortgage.ca_allowed",
        ],
        |c| {
            let fed_ex_mip = c.get_money("ca.schca.s2.l8a.a")
                + c.get_money("ca.schca.s2.l8b.a")
                + c.get_money("ca.schca.s2.l8c.a");
            let ca_mort = c.get_money("ca.schca.ws.mortgage.ca_allowed");
            c.get_money("ca.schca.s2.l8d.b") + (fed_ex_mip - ca_mort).non_negative()
        },
    )?;
    money(
        g,
        "ca.schca.s2.l8e.c",
        "Schedule CA Line 8e Column C — Mortgage interest additions",
        "max(0, ca_mort - (l8a.a + l8b.a + l8c.a)) + ca.itemized.mortgage_interest_credit",
        SCHCA,
        &[
            "ca.schca.s2.l8a.a",
            "ca.schca.s2.l8b.a",
            "ca.schca.s2.l8c.a",
            "ca.schca.ws.mortgage.ca_allowed",
            "ca.itemized.mortgage_interest_credit",
        ],
        |c| {
            let fed_ex_mip = c.get_money("ca.schca.s2.l8a.a")
                + c.get_money("ca.schca.s2.l8b.a")
                + c.get_money("ca.schca.s2.l8c.a");
            let ca_mort = c.get_money("ca.schca.ws.mortgage.ca_allowed");
            (ca_mort - fed_ex_mip).non_negative()
                + c.get_money("ca.itemized.mortgage_interest_credit")
                    .non_negative()
        },
    )?;
    money(
        g,
        "ca.schca.s2.l8e",
        "California deductible home mortgage interest (Schedule CA Line 8e)",
        "l8e.a - l8e.b + l8e.c",
        SCHCA,
        &[
            "ca.schca.s2.l8e.a",
            "ca.schca.s2.l8e.b",
            "ca.schca.s2.l8e.c",
        ],
        |c| {
            (c.get_money("ca.schca.s2.l8e.a") - c.get_money("ca.schca.s2.l8e.b")
                + c.get_money("ca.schca.s2.l8e.c"))
            .non_negative()
        },
    )?;

    transfer(g, "ca.schca.s2.l9.a", "us.scha.l9", SCHCA)?;
    money(
        g,
        "ca.schca.s2.l9",
        "California deductible investment interest (Schedule CA Line 9)",
        "ca.itemized.investment_interest ?? us.scha.l9 (Unsupported if investment_interest_difference != 0)",
        SCHCA,
        &[
            "ca.schca.s2.l9.a",
            "ca.itemized.investment_interest",
            "ca.itemized.investment_interest_difference",
        ],
        |c| {
            if !c
                .get("ca.itemized.investment_interest_difference")
                .is_absent()
                && c.get_money("ca.itemized.investment_interest_difference") != Money::ZERO
            {
                c.emit_unsupported(
                    "Investment interest differences require FTB 3526",
                    vec!["ca.itemized.investment_interest_difference".into()],
                    Some(SCHCA.into()),
                );
            }
            c.get("ca.itemized.investment_interest")
                .as_money()
                .unwrap_or_else(|| c.get_money("ca.schca.s2.l9.a"))
                .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l9.b",
        "Schedule CA Line 9 Column B — Investment interest subtraction",
        SCHCA,
        "ca.schca.s2.l9.a",
        "ca.schca.s2.l9",
    )?;
    difference(
        g,
        "ca.schca.s2.l9.c",
        "Schedule CA Line 9 Column C — Investment interest addition",
        SCHCA,
        "ca.schca.s2.l9",
        "ca.schca.s2.l9.a",
    )?;

    sum(
        g,
        "ca.schca.s2.l10.a",
        "Schedule CA Line 10 Column A — Total federal interest",
        SCHCA,
        &["ca.schca.s2.l8e.a", "ca.schca.s2.l9.a"],
    )?;
    sum(
        g,
        "ca.schca.s2.l10.b",
        "Schedule CA Line 10 Column B — Total interest subtractions",
        SCHCA,
        &["ca.schca.s2.l8e.b", "ca.schca.s2.l9.b"],
    )?;
    sum(
        g,
        "ca.schca.s2.l10.c",
        "Schedule CA Line 10 Column C — Total interest additions",
        SCHCA,
        &["ca.schca.s2.l8e.c", "ca.schca.s2.l9.c"],
    )?;
    sum(
        g,
        "ca.schca.s2.l10",
        "California deductible interest (Schedule CA Line 10)",
        SCHCA,
        &["ca.schca.s2.l8e", "ca.schca.s2.l9"],
    )?;

    // --- Gifts to Charity (Schedule CA Part II Lines 11–14) ---
    crate::charity::register(g)?;

    // --- Casualty and Theft Losses (Schedule CA Part II Line 15 <- TY2026 us.scha.l16) ---
    transfer(g, "ca.schca.s2.l15.a", "us.scha.l16", SCHCA)?;
    money(
        g,
        "ca.schca.s2.l15.b",
        "Schedule CA Line 15 Column B",
        "$0",
        SCHCA,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "ca.schca.s2.l15.c",
        "Schedule CA Line 15 Column C",
        "$0",
        SCHCA,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "ca.schca.s2.l15",
        "California casualty and theft losses (Schedule CA Line 15)",
        "us.scha.l16 (Unsupported if > $0 or ca.itemized.casualty_difference != 0)",
        SCHCA,
        &["ca.schca.s2.l15.a", "ca.itemized.casualty_difference"],
        |c| {
            let fed = c.get_money("ca.schca.s2.l15.a");
            if fed > Money::ZERO {
                c.emit_unsupported(
                    "California casualty and theft loss adjustments require FTB Form 4684 reconciliation",
                    vec!["ca.schca.s2.l15.a".into()],
                    Some(SCHCA.into()),
                );
            }
            if c.get_money("ca.itemized.casualty_difference") != Money::ZERO {
                c.emit_unsupported(
                    "California casualty and theft loss differences require FTB Form 4684 reconciliation",
                    vec!["ca.itemized.casualty_difference".into()],
                    Some(SCHCA.into()),
                );
            }
            fed
        },
    )?;

    // --- Other Itemized Deductions (Schedule CA Part II Line 16 <- TY2026 us.scha.l17z) ---
    // Nonconformity: restores 100% non-CA-lottery wagering losses (vs federal 90% § 70114)
    // and subtracts excess educator expenses us.scha.l17k (vs federal § 70110(b)).
    money(
        g,
        "ca.schca.s2.l16.a",
        "Schedule CA Line 16 Column A — Federal other itemized deductions",
        "us.scha.l17z (fallback to us.scha.l17a + us.scha.l17k if l17z absent)",
        SCHCA,
        &["us.scha.l17z", "us.scha.l17a", "us.scha.l17k"],
        |c| {
            if !c.get("us.scha.l17z").is_absent() {
                c.get_money("us.scha.l17z")
            } else {
                c.get_money("us.scha.l17a") + c.get_money("us.scha.l17k")
            }
        },
    )?;
    money(
        g,
        "ca.schca.ws.gambling_allowed",
        "California allowed wagering losses (100% of non-CA-lottery losses up to winnings)",
        "min(max(0, gross_losses - ca_lottery_losses), gambling_winnings)",
        SCHCA,
        &[
            "us.scha.l17a",
            "us.scha.gambling_losses",
            "us.scha.gambling_winnings",
            "ca.itemized.gambling_losses",
            "ca.itemized.ca_lottery_losses",
        ],
        |c| {
            let l17a = c.get_money("us.scha.l17a");
            let has_ca_gambling = !c.get("ca.itemized.gambling_losses").is_absent();
            let gross_losses = if has_ca_gambling {
                c.get_money("ca.itemized.gambling_losses").non_negative()
            } else {
                c.get_money("us.scha.gambling_losses").non_negative()
            };
            let winnings = c.get_money("us.scha.gambling_winnings").non_negative();
            if l17a > Money::ZERO
                && !has_ca_gambling
                && (c.get("us.scha.gambling_losses").is_absent()
                    || c.get("us.scha.gambling_winnings").is_absent())
            {
                c.emit_unsupported(
                    "Schedule A gambling losses require gross wagering losses and winnings for California 100% vs federal 90% reconciliation",
                    vec!["us.scha.gambling_losses".into()],
                    Some(SCHCA.into()),
                );
                return l17a;
            }
            let ca_lottery = c.get_money("ca.itemized.ca_lottery_losses").non_negative();
            let eligible = (gross_losses - ca_lottery).non_negative();
            if !has_ca_gambling || !c.get("us.scha.gambling_winnings").is_absent() {
                eligible.min(winnings)
            } else {
                eligible
            }
        },
    )?;
    money(
        g,
        "ca.schca.s2.l16.b",
        "Schedule CA Line 16 Column B — Other itemized subtractions",
        "us.scha.l17k + max(0, us.scha.l17a - ca_gambling)",
        SCHCA,
        &[
            "us.scha.l17k",
            "us.scha.l17a",
            "ca.schca.ws.gambling_allowed",
        ],
        |c| {
            let l17k = c.get_money("us.scha.l17k").non_negative();
            let wag_sub = (c.get_money("us.scha.l17a")
                - c.get_money("ca.schca.ws.gambling_allowed"))
            .non_negative();
            l17k + wag_sub
        },
    )?;
    money(
        g,
        "ca.schca.s2.l16.c",
        "Schedule CA Line 16 Column C — Other itemized additions",
        "max(0, ca_gambling - us.scha.l17a)",
        SCHCA,
        &["us.scha.l17a", "ca.schca.ws.gambling_allowed"],
        |c| {
            (c.get_money("ca.schca.ws.gambling_allowed") - c.get_money("us.scha.l17a"))
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.schca.s2.l16",
        "California other itemized deductions (Schedule CA Line 16)",
        "l16.a - l16.b + l16.c",
        SCHCA,
        &[
            "ca.schca.s2.l16.a",
            "ca.schca.s2.l16.b",
            "ca.schca.s2.l16.c",
            "ca.itemized.other_difference",
            "us.scha.l17b",
            "us.scha.l17c",
            "us.scha.l17d",
            "us.scha.l17e",
            "us.scha.l17f",
            "us.scha.l17g",
            "us.scha.l17h",
            "us.scha.l17i",
            "us.scha.l17j",
        ],
        |c| {
            if c.get_money("ca.itemized.other_difference") != Money::ZERO {
                c.emit_unsupported(
                    "California lottery losses and federal estate tax deductions require separate adjustment",
                    vec!["ca.itemized.other_difference".into()],
                    Some(SCHCA.into()),
                );
            }
            for letter in ['b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j'] {
                let id = format!("us.scha.l17{letter}");
                if c.get_money(&id) > Money::ZERO {
                    c.emit_unsupported(
                        format!("Schedule A Line 17{letter} requires California Schedule CA verification"),
                        vec![id],
                        Some(SCHCA.into()),
                    );
                }
            }
            (c.get_money("ca.schca.s2.l16.a") - c.get_money("ca.schca.s2.l16.b")
                + c.get_money("ca.schca.s2.l16.c"))
            .non_negative()
        },
    )?;

    // --- Subtotal (Lines 17–18; pre-§ 68 federal vs CA) ---
    for col in ["a", "b", "c"] {
        let deps: Vec<String> = ["4", "7", "10", "14", "15", "16"]
            .iter()
            .map(|l| format!("ca.schca.s2.l{l}.{col}"))
            .collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.s2.l17.{col}"),
            "Schedule CA Part II Line 17 subtotal",
            SCHCA,
            &dep_refs,
        )?;
    }
    money(
        g,
        "ca.schca.s2.l18",
        "Adjusted California itemized deductions (Schedule CA Line 18)",
        "l4 + l7 + l10 + l14 + l15 + l16 (excludes federal IRC § 68 2/37 cap)",
        SCHCA,
        &[
            "ca.schca.s2.l4",
            "ca.schca.s2.l7",
            "ca.schca.s2.l10",
            "ca.schca.s2.l14",
            "ca.schca.s2.l15",
            "ca.schca.s2.l16",
        ],
        |c| {
            c.get_money("ca.schca.s2.l4")
                + c.get_money("ca.schca.s2.l7")
                + c.get_money("ca.schca.s2.l10")
                + c.get_money("ca.schca.s2.l14")
                + c.get_money("ca.schca.s2.l15")
                + c.get_money("ca.schca.s2.l16")
        },
    )?;

    // --- 2% Floor Miscellaneous Deductions (Schedule CA Part II Lines 19–25) ---
    sum(
        g,
        "ca.schca.s2.l19",
        "Unreimbursed employee expenses (includes reallocated federal excess educator expenses)",
        SCHCA,
        &["ca.itemized.employee_expenses", "us.scha.l17k"],
    )?;
    for (n, upstream) in [
        (20, "ca.itemized.tax_preparation_fees"),
        (21, "ca.itemized.investment_fees"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}"), upstream, SCHCA)?;
    }
    sum(
        g,
        "ca.schca.s2.l22",
        "Miscellaneous expenses",
        SCHCA,
        &["ca.schca.s2.l19", "ca.schca.s2.l20", "ca.schca.s2.l21"],
    )?;
    transfer(g, "ca.schca.s2.l23", "ca.f540.l13", SCHCA)?;
    money(
        g,
        "ca.schca.s2.l24",
        "Miscellaneous deduction floor",
        "2% federal AGI",
        &Phase2Params::load().misc.source,
        &["ca.schca.s2.l23"],
        |c| {
            c.get_money("ca.schca.s2.l23")
                .non_negative()
                .mul_rate_dollars(Phase2Params::load().misc.agi_floor_rate)
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l25",
        "Allowed miscellaneous expenses",
        SCHCA,
        "ca.schca.s2.l22",
        "ca.schca.s2.l24",
    )?;
    sum(
        g,
        "ca.schca.s2.l26",
        "Total itemized deductions",
        SCHCA,
        &["ca.schca.s2.l18", "ca.schca.s2.l25"],
    )?;
    boundary(g, "ca.schca.s2.l27", "ca.itemized.other_adjustments", SCHCA)?;
    sum(
        g,
        "ca.schca.s2.l28",
        "Itemized deductions before limitation",
        SCHCA,
        &["ca.schca.s2.l26", "ca.schca.s2.l27"],
    )?;

    money(
        g,
        "ca.schca.s2.l29",
        "California itemized deductions",
        "line 28 when federal AGI <= TY2025 limitation floor; Unsupported above floor pending 2026 FTB thresholds",
        &Params::load().itemized_deductions_limitation.source,
        &[
            "ca.schca.s2.l28",
            "ca.f540.l13",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            let p = &Params::load().itemized_deductions_limitation;
            let total = c.get_money("ca.schca.s2.l28");
            let l13 = c.get_money("ca.f540.l13");
            let floor = *p.phaseout_floor_2025.get(status(c));
            if total > Money::ZERO && l13 > floor {
                c.emit_unsupported(
                    "2026 California itemized deduction limitation thresholds are not yet published (above conservative TY2025 floor)",
                    vec!["ca.schca.s2.l29".into(), "ca.f540.l13".into()],
                    Some(p.source.clone()),
                );
            }
            total
        },
    )?;

    money(
        g,
        "ca.schca.s2.l30",
        "California deduction",
        "max(itemized, standard); MFS spouse itemizes forces itemized",
        SCHCA,
        &[
            "ca.schca.s2.l29",
            "ca.schca.s2.l28",
            "ca.standard_deduction",
            "ca.spouse.itemizes",
            "ca.filing_status",
            "us.filing_status",
            "us.f1040.itemizes",
        ],
        |c| {
            let s = status(c);
            let mfs_forced = s == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes");
            if c.get_bool("us.f1040.itemizes")
                || c.get_money("ca.schca.s2.l28") > Money::ZERO
                || mfs_forced
            {
                c.emit_info(
                    "Schedule CA (540) Part II line layout (l1..l30) is mapped from 2025 FTB Schedule CA pending late-December 2026 release of Form 540 Booklet and Schedule CA (540) (2026).",
                    vec!["ca.schca.s2.l30".into()],
                    Some(SCHCA.into()),
                );
            }
            if mfs_forced {
                c.get_money("ca.schca.s2.l29")
            } else {
                c.get_money("ca.schca.s2.l29")
                    .max(c.get_money("ca.standard_deduction"))
            }
        },
    )?;

    Ok(())
}

fn renters(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f540.l46",
        "Nonrefundable renter's credit",
        "qualification record, status credit ($60/$120), and 2026 California AGI cap ($55,830/$111,660)",
        &Params::load().renters_credit.source,
        &[
            "ca.f540nr.required",
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l17",
            "ca.residency",
            "ca.residency.status",
            "ca.renters.paid_rent_half_year",
            "ca.renters.lived_with_claiming_person",
            "ca.renters.property_tax_exempt",
            "ca.renters.claimed_homeowners_exemption",
            "ca.renters.spouse_claimed_homeowners_exemption",
            "ca.renters.spouses_lived_apart_all_year",
            "ca.renters.mfs_lived_together",
            "ca.renters.mfs_claim_full",
            "ca.renters.mfs_spouse_qualifies",
            "ca.renters.mfs_spouse_claims_zero",
        ],
        |c| {
            let p = &Params::load().renters_credit;
            let s = status(c);
            if c.get_bool("ca.f540nr.required")
                || !c.get_bool("ca.renters.paid_rent_half_year")
                || c.get_money("ca.f540.l17") > p.agi_limit(s)
                || c.get_bool("ca.renters.lived_with_claiming_person")
                || c.get_bool("ca.renters.property_tax_exempt")
                || c.get_bool("ca.renters.claimed_homeowners_exemption")
                || c.get_str("ca.residency")
                    .is_some_and(|r| !matches!(r, "full_year" | "full_year_resident"))
            {
                return Money::ZERO;
            }
            if c.get_bool("ca.renters.spouse_claimed_homeowners_exemption") {
                if !c.get_bool("ca.renters.spouses_lived_apart_all_year") {
                    return Money::ZERO;
                }
                if s == FilingStatus::Mfj {
                    return p.amount_single;
                }
            }
            if s == FilingStatus::Mfs && c.get_bool("ca.renters.mfs_claim_full") {
                if c.get_bool("ca.renters.mfs_lived_together")
                    && c.get_bool("ca.renters.mfs_spouse_qualifies")
                    && c.get_bool("ca.renters.mfs_spouse_claims_zero")
                {
                    return p.amount_mfj;
                }
                c.emit_error(
                    "Full MFS renter credit requires both spouses qualify, shared rental, and spouse claims zero",
                    vec!["ca.renters.mfs_claim_full".into()],
                    Some(p.source.clone()),
                );
            }
            p.standard_amount(s)
        },
    )
}

fn use_tax(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f540.l91",
        "Use tax",
        "none = $0; worksheet = actual purchase tax less other-state tax; lookup_table = Unsupported pending 2026 FTB table",
        F540,
        &[
            "ca.use_tax.method",
            "ca.use_tax.paid_directly_to_cdtfa",
            "ca.use_tax.purchases_1000_or_more",
            "ca.use_tax.purchases_under_1000",
            "ca.use_tax.local_rate",
            "ca.use_tax.other_state_tax_paid",
            "ca.use_tax.excluded_items",
        ],
        |c| {
            if c.get_bool("ca.use_tax.excluded_items") {
                c.emit_unsupported(
                    "Vehicles, vessels, aircraft, and registered-business use tax must be reported to CDTFA",
                    vec!["ca.use_tax.excluded_items".into()],
                    Some(F540.into()),
                );
            }
            if c.get_bool("ca.use_tax.paid_directly_to_cdtfa") {
                return Money::ZERO;
            }
            let method = c.get_str("ca.use_tax.method").unwrap_or("none");
            for id in [
                "ca.use_tax.purchases_1000_or_more",
                "ca.use_tax.other_state_tax_paid",
            ] {
                if c.get_money(id) < Money::ZERO {
                    c.emit_error(
                        "Use-tax purchases and tax paid cannot be negative",
                        vec![id.into()],
                        Some(F540.into()),
                    );
                    return Money::ZERO;
                }
            }
            if method == "none"
                && (!c.get_money("ca.use_tax.purchases_1000_or_more").is_zero()
                    || c.get_bool("ca.use_tax.purchases_under_1000"))
            {
                c.emit_error(
                    "Supplied untaxed purchases require a use-tax computation method",
                    vec!["ca.use_tax.method".into()],
                    Some(F540.into()),
                );
            }
            match method {
                "none" => Money::ZERO,
                "lookup_table" => {
                    c.emit_unsupported(
                        "2026 California Estimated Use Tax Lookup Table is not yet published by FTB",
                        vec!["ca.use_tax.method".into()],
                        Some(F540.into()),
                    );
                    Money::ZERO
                }
                "worksheet" => {
                    if c.get_bool("ca.use_tax.purchases_under_1000") {
                        c.emit_unsupported(
                            "2026 California Estimated Use Tax Lookup Table for items under $1,000 is not yet published by FTB",
                            vec!["ca.use_tax.purchases_under_1000".into()],
                            Some(F540.into()),
                        );
                    }
                    let rate = c.get_rate("ca.use_tax.local_rate").or_else(|| {
                        c.get_str("ca.use_tax.local_rate")
                            .and_then(|s| Rate::percent(s).ok())
                    });
                    let Some(rate) = rate else {
                        c.emit_error(
                            "Enter verified locality use-tax percentage",
                            vec!["ca.use_tax.local_rate".into()],
                            Some(F540.into()),
                        );
                        return Money::ZERO;
                    };
                    if rate < Rate::ZERO || rate > Rate::ONE {
                        c.emit_error(
                            "Use-tax locality rate must be a nonnegative percentage no greater than 100",
                            vec!["ca.use_tax.local_rate".into()],
                            Some(F540.into()),
                        );
                        return Money::ZERO;
                    }
                    let actual = c
                        .get_money("ca.use_tax.purchases_1000_or_more")
                        .mul_rate(rate);
                    let paid = c.get_money("ca.use_tax.other_state_tax_paid");
                    if paid > actual {
                        c.emit_error(
                            "Other-state tax credit cannot exceed California tax on those purchases",
                            vec!["ca.use_tax.other_state_tax_paid".into()],
                            Some(F540.into()),
                        );
                    }
                    actual - paid.min(actual)
                }
                _ => {
                    c.emit_error(
                        "Unknown California use-tax method",
                        vec!["ca.use_tax.method".into()],
                        Some(F540.into()),
                    );
                    Money::ZERO
                }
            }
        },
    )
}
