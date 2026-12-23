//! Georgia TY2025 individual income tax module (`ga` — Form 500 & Schedule 1).
//!
//! Implements Tier 1 full-year resident core for Georgia Form 500 (`StateTaxRegime::Flat`,
//! 5.19% HB 111 flat rate) per `research/specs/2025/ga/resident.md` and `params/ga.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim Georgia TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/ga.toml");

const C_F500: &str = "GA Form 500 (2025) pp.1-5; GA IT-511 Booklet (2025) pp.8-19";
const C_TAX_RATE: &str =
    "GA IT-511 Booklet (2025) pp.9, 17, Form 500 Line 16; GA Form 500 (2025) p.3, Line 16";
const C_SCH1: &str = "GA Form 500 Schedule 1 (2025) pp.1-2; GA IT-511 Booklet (2025) pp.20-25";
const C_CREDITS: &str = "GA IT-511 Booklet (2025) pp.9, 17-18, 34-35";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxRateParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub flat_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub over: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl StandardDeductionParams {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub dependent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementExclusionParams {
    pub source: String,
    pub note: String,
    pub age_62_born_before: String,
    pub age_65_born_before: String,
    pub max_earned_income: Money,
    pub cap_age_62_64_or_disabled: Money,
    pub cap_age_65_plus: Money,
    pub military_under_62_base_cap: Money,
    pub military_under_62_additional_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub note: String,
    pub path2college_529_limit_single: Money,
    pub path2college_529_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    pub low_income_credit_agi_limit: Money,
    pub eligible_itemizer_credit_max_per_taxpayer: Money,
}

/// Verified TY2025 Georgia tax parameters from `params/ga.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub retirement_exclusion: RetirementExclusionParams,
    pub subtractions: SubtractionsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ga.toml"))
    }
}

/// Georgia TY2025 [`StateModule`] (Form 500 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Georgia2025;

impl StateModule for Georgia2025 {
    fn state_code(&self) -> &str {
        "ga"
    }

    fn display_name(&self) -> &str {
        "Georgia"
    }

    fn tax_year(&self) -> u32 {
        2025
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Flat
    }

    fn primary_form(&self) -> Option<&str> {
        Some("ga.f500")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ga.f500", "Form 500 — Georgia Individual Income Tax Return"),
            StateFormMeta::new(
                "ga.f500.sch1",
                "Form 500 Schedule 1 — Adjustments to Income",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ga.summary.total_tax".into()),
            refund_or_owed_line: Some("ga.summary.refund_or_owed".into()),
            agi_line: Some("ga.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f500" | "ga.f500" => Some(true),
            "sch1" | "ga.f500.sch1" => {
                Some(m("ga.sch1.l6") > Money::ZERO || m("ga.sch1.l13") > Money::ZERO)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ga.f500.l45")
            .as_money()
            .unwrap_or(Money::ZERO);
        // gador.it511.2025 p.45 Form 500 ("Where to Mail")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Georgia Department of Revenue Processing Center".into(),
                "PO Box 740399".into(),
                "Atlanta, GA 30374-0399".into(),
            ]
        } else {
            vec![
                "Georgia Department of Revenue Processing Center".into(),
                "PO Box 740392".into(),
                "Atlanta, GA 30374-0392".into(),
            ]
        };
        let mut attachments = vec![
            "Attach copies of all W-2 and 1099 statements showing Georgia income tax withheld."
                .into(),
            "Do not staple forms or checks; include Form 500 Schedule 1 if adjustments apply."
                .into(),
            "Sign and date Form 500 page 5 (both spouses must sign if filing a joint return)."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Georgia Department of Revenue\" and include your SSN.".into(),
            );
            attachments
                .push("Enclose Form 525-TV payment voucher with your check or money order.".into());
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_ga_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ga", "Georgia", C_F500, false);

        for (fact, kind, label, help, cite) in [
            (
                "ga.f500.l7b.unborn_dependents",
                QuestionKind::Count,
                "Number of unborn dependents",
                "Unborn children with a detectable human heartbeat as of Dec 31, 2025 (Form 500 Line 7b, $4,000 exemption each).",
                C_F500,
            ),
            (
                "ga.sch1.l1.non_ga_muni_interest",
                QuestionKind::Money,
                "Non-Georgia municipal or state bond interest",
                "Tax-exempt interest from obligations of states or municipalities other than Georgia (Schedule 1 Line 1).",
                C_SCH1,
            ),
            (
                "ga.sch1.l9.path2college_529",
                QuestionKind::Money,
                "Path2College 529 Plan contributions",
                "Deductible contributions to Georgia Path2College 529 Plan ($4,000 cap Single/HOH/MFS; $8,000 MFJ per beneficiary, Schedule 1 Line 9).",
                C_SCH1,
            ),
            (
                "ga.f500.l31.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment credited to 2026 Georgia estimated tax",
                "Amount of overpayment applied to 2026 Georgia estimated tax (Form 500 Line 31).",
                C_F500,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ga", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Georgia TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Georgia2025)
}

fn parse_status(ctx: &EvalContext) -> FilingStatus {
    match ctx.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let idx = id.split('.').nth(2)?;
            idx.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn doc_owner<'a>(ctx: &'a EvalContext<'_>, base: &str) -> &'a str {
    ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer")
}

fn person_retirement_cap(
    ctx: &EvalContext,
    dob_id: &str,
    disabled_id: &str,
    p: &RetirementExclusionParams,
) -> Money {
    let cutoff65: Date = p.age_65_born_before.parse().expect("valid age 65 cutoff");
    let cutoff62: Date = p.age_62_born_before.parse().expect("valid age 62 cutoff");
    if ctx.get_date(dob_id).is_some_and(|d| d < cutoff65) {
        p.cap_age_65_plus
    } else if ctx.get_date(dob_id).is_some_and(|d| d < cutoff62) || ctx.get_bool(disabled_id) {
        p.cap_age_62_64_or_disabled
    } else {
        Money::ZERO
    }
}

fn split_joint_amount(amount: Money, person: &str) -> Money {
    let half = amount.mul_rate(Rate::new(1, 2));
    if person == "taxpayer" {
        half
    } else {
        amount - half
    }
}

fn compute_retirement_exclusion(
    ctx: &EvalContext,
    person: &str,
    p: &RetirementExclusionParams,
) -> Money {
    let st = parse_status(ctx);
    if person == "spouse" && st != FilingStatus::Mfj {
        return Money::ZERO;
    }
    let (dob_id, disabled_id, other_earned_id, other_unearned_id) = if person == "taxpayer" {
        (
            "us.taxpayer.dob",
            "ga.sch1.l7a.permanently_disabled",
            "ga.sch1.l7a.other_earned_income",
            "ga.sch1.l7a.other_unearned_income",
        )
    } else {
        (
            "us.spouse.dob",
            "ga.sch1.l7d.permanently_disabled",
            "ga.sch1.l7d.other_earned_income",
            "ga.sch1.l7d.other_unearned_income",
        )
    };
    let cap = person_retirement_cap(ctx, dob_id, disabled_id, p);
    if cap.is_zero() {
        return Money::ZERO;
    }

    let mut earned = ctx.get_money(other_earned_id).non_negative();
    for base in doc_bases(ctx, "w2") {
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj || owner == person {
            earned += ctx.get_money(&format!("{base}.box1")).non_negative();
        }
    }
    let earned_capped = earned.min(p.max_earned_income);

    let mut unearned = ctx.get_money(other_unearned_id).non_negative()
        + ctx
            .get_money(&format!("us.ira.{person}.taxable"))
            .non_negative();

    for base in doc_bases(ctx, "1099-r") {
        let owner = doc_owner(ctx, &base);
        if (st != FilingStatus::Mfj || owner == person)
            && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
        {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                unearned += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    // Taxable interest excluding U.S. government interest (box3, subtracted on Schedule 1 Line 10).
    for base in doc_bases(ctx, "1099-int") {
        let box1 = ctx.get_money(&format!("{base}.box1")).non_negative();
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj {
            unearned += box1;
        } else if owner == "joint" {
            unearned += split_joint_amount(box1, person);
        } else if owner == person {
            unearned += box1;
        }
    }

    for base in doc_bases(ctx, "1099-div") {
        let box1a = ctx.get_money(&format!("{base}.box1a")).non_negative();
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj {
            unearned += box1a;
        } else if owner == "joint" {
            unearned += split_joint_amount(box1a, person);
        } else if owner == person {
            unearned += box1a;
        }
    }

    let net_cap_gain = ctx.get_money("us.f1040.l7a").non_negative();
    if st != FilingStatus::Mfj {
        unearned += net_cap_gain;
    } else {
        unearned += split_joint_amount(net_cap_gain, person);
    }

    (earned_capped + unearned).min(cap)
}

fn is_non_zero_boundary_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        _ => true,
    }
}

fn node(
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

fn money_line(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |ctx| {
        Value::Money(f(ctx).round_dollars())
    })
}

fn boundary_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    input: &str,
    cite: &str,
    msg: &str,
) -> Result<(), GraphError> {
    let key = input.to_owned();
    let cite_owned = cite.to_owned();
    let msg_owned = msg.to_owned();
    money_line(
        g,
        id,
        label,
        "Unsupported boundary ($0 in Tier 1)",
        cite,
        &[input],
        move |ctx| {
            if !ctx.get_money(&key).is_zero() {
                ctx.emit_unsupported(
                    msg_owned.clone(),
                    vec![key.clone()],
                    Some(cite_owned.clone()),
                );
            }
            Money::ZERO
        },
    )
}

fn register_ga_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 1 boundaries
    node(
        g,
        "ga.scope",
        "Georgia Tier 1 scope check",
        "Verifies full-year residency and checks explicit unsupported boundaries",
        C_F500,
        &[
            "ga.residency",
            "ga.other_state_credit_claimed",
            "ga.unsupported.*",
        ],
        |ctx| {
            let mut supported = true;
            if let Some(res) = ctx.get_str("ga.residency")
                && res != "full_year_resident"
            {
                supported = false;
                ctx.emit_unsupported(
                    "Georgia part-year resident and nonresident returns (Schedule 3) are outside Tier 1 scope",
                    vec!["ga.residency".into()],
                    Some(C_F500.into()),
                );
            }
            if ctx.get_bool("ga.other_state_credit_claimed") {
                supported = false;
                ctx.emit_unsupported(
                    "Georgia Form 500 Line 18 Other State(s) Tax Credit is outside Tier 1 scope",
                    vec!["ga.other_state_credit_claimed".into()],
                    Some(C_CREDITS.into()),
                );
            }
            for (key, val) in ctx.query("ga.unsupported.*") {
                if is_non_zero_boundary_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Georgia Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_F500.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // Form 500 Header & Dependents
    node(
        g,
        "ga.f500.l4",
        "Georgia Residency Status",
        "1 (Full-year), 2 (Part-year), 3 (Nonresident)",
        C_F500,
        &["ga.residency"],
        |ctx| {
            Value::Text(
                match ctx.get_str("ga.residency") {
                    Some("part_year_resident") => "2",
                    Some("nonresident") => "3",
                    _ => "1",
                }
                .into(),
            )
        },
    )?;

    node(
        g,
        "ga.f500.l5",
        "Georgia Filing Status",
        "A (Single), B (MFJ), C (MFS), D (HOH/QSS)",
        C_F500,
        &["us.filing_status"],
        |ctx| {
            Value::Text(
                match parse_status(ctx) {
                    FilingStatus::Single => "A",
                    FilingStatus::Mfj => "B",
                    FilingStatus::Mfs => "C",
                    FilingStatus::Hoh | FilingStatus::Qss => "D",
                }
                .into(),
            )
        },
    )?;

    node(
        g,
        "ga.f500.l7a",
        "Number of Qualified Dependents",
        "us.dependents.count",
        C_F500,
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;

    node(
        g,
        "ga.f500.l7b",
        "Number of Unborn Dependents",
        "ga.f500.l7b.unborn_dependents",
        C_F500,
        &["ga.f500.l7b.unborn_dependents"],
        |ctx| Value::Integer(ctx.get_integer("ga.f500.l7b.unborn_dependents").max(0)),
    )?;

    node(
        g,
        "ga.f500.l7c",
        "Total Number of Dependents",
        "ga.f500.l7a + ga.f500.l7b",
        C_F500,
        &["ga.f500.l7a", "ga.f500.l7b"],
        |ctx| Value::Integer(ctx.get_integer("ga.f500.l7a") + ctx.get_integer("ga.f500.l7b")),
    )?;

    // Schedule 1: Adjustments to Income
    money_line(
        g,
        "ga.sch1.l1",
        "Non-Georgia Municipal/State Bond Interest",
        "ga.sch1.l1.non_ga_muni_interest",
        C_SCH1,
        &["ga.sch1.l1.non_ga_muni_interest"],
        |ctx| {
            ctx.get_money("ga.sch1.l1.non_ga_muni_interest")
                .non_negative()
        },
    )?;

    boundary_money(
        g,
        "ga.sch1.l2",
        "Other Georgia Schedule 1 Additions",
        "ga.sch1.l2.other_additions",
        C_SCH1,
        "Georgia Schedule 1 Lines 2-5 additions (Form 4972, 81-86 depreciation, Fed NOL, other) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l6",
        "Total Additions",
        "ga.sch1.l1 + ga.sch1.l2",
        C_SCH1,
        &["ga.sch1.l1", "ga.sch1.l2"],
        |ctx| ctx.get_money("ga.sch1.l1") + ctx.get_money("ga.sch1.l2"),
    )?;

    let ret = &p.retirement_exclusion;
    let ret_deps = [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.w2.*.**",
        "us.1099-r.*.**",
        "us.1099-int.*.**",
        "us.1099-div.*.**",
        "us.ira.taxpayer.taxable",
        "us.ira.spouse.taxable",
        "us.f1040.l7a",
        "ga.sch1.l7a.permanently_disabled",
        "ga.sch1.l7d.permanently_disabled",
        "ga.sch1.l7a.other_earned_income",
        "ga.sch1.l7d.other_earned_income",
        "ga.sch1.l7a.other_unearned_income",
        "ga.sch1.l7d.other_unearned_income",
    ];

    money_line(
        g,
        "ga.sch1.l7a",
        "Taxpayer Retirement Income Exclusion",
        "min(earned_capped_5000 + unearned, max_excl)",
        C_SCH1,
        &ret_deps,
        move |ctx| compute_retirement_exclusion(ctx, "taxpayer", ret),
    )?;

    boundary_money(
        g,
        "ga.sch1.l7b",
        "Taxpayer Military Retirement Exclusion (< age 62)",
        "ga.sch1.l7b.military_retirement",
        C_SCH1,
        "Georgia Schedule 1 Line 7b military retirement exclusion (< age 62) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l7d",
        "Spouse Retirement Income Exclusion (MFJ)",
        "min(earned_capped_5000 + unearned, max_excl) if MFJ",
        C_SCH1,
        &ret_deps,
        move |ctx| compute_retirement_exclusion(ctx, "spouse", ret),
    )?;

    boundary_money(
        g,
        "ga.sch1.l7e",
        "Spouse Military Retirement Exclusion (< age 62)",
        "ga.sch1.l7e.military_retirement",
        C_SCH1,
        "Georgia Schedule 1 Line 7e spouse military retirement exclusion (< age 62) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l7",
        "Total Retirement Income Exclusion",
        "ga.sch1.l7a + ga.sch1.l7b + ga.sch1.l7d + ga.sch1.l7e",
        C_SCH1,
        &["ga.sch1.l7a", "ga.sch1.l7b", "ga.sch1.l7d", "ga.sch1.l7e"],
        |ctx| {
            ctx.get_money("ga.sch1.l7a")
                + ctx.get_money("ga.sch1.l7b")
                + ctx.get_money("ga.sch1.l7d")
                + ctx.get_money("ga.sch1.l7e")
        },
    )?;

    money_line(
        g,
        "ga.sch1.l8",
        "Social Security Benefits (taxable portion)",
        "us.f1040.l6b",
        C_SCH1,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative(),
    )?;

    let p2c_single = p.subtractions.path2college_529_limit_single;
    let p2c_mfj = p.subtractions.path2college_529_limit_mfj;
    money_line(
        g,
        "ga.sch1.l9",
        "Path2College 529 Plan Deduction",
        "min(contribution, per_beneficiary_cap) ($4,000 / $8,000 MFJ)",
        C_SCH1,
        &[
            "us.filing_status",
            "ga.sch1.l9.path2college_529",
            "ga.sch1.l9.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = if parse_status(ctx) == FilingStatus::Mfj {
                p2c_mfj
            } else {
                p2c_single
            };
            let per_ben: Money = ctx
                .query("ga.sch1.l9.beneficiary.*.amount")
                .into_iter()
                .map(|(_, v)| {
                    v.as_money()
                        .unwrap_or(Money::ZERO)
                        .non_negative()
                        .round_dollars()
                        .min(cap)
                })
                .sum();
            let scalar = ctx
                .get_money("ga.sch1.l9.path2college_529")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    money_line(
        g,
        "ga.sch1.l10",
        "Interest on U.S. Obligations",
        "sum(us.1099-int.*.box3)",
        C_SCH1,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    boundary_money(
        g,
        "ga.sch1.l11",
        "81-86 Depreciation and Other Subtractions",
        "ga.sch1.l11.other_subtractions",
        C_SCH1,
        "Georgia Schedule 1 Lines 11-12 depreciation and other subtractions are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l13",
        "Total Subtractions",
        "l7 + l8 + l9 + l10 + l11",
        C_SCH1,
        &[
            "ga.sch1.l7",
            "ga.sch1.l8",
            "ga.sch1.l9",
            "ga.sch1.l10",
            "ga.sch1.l11",
        ],
        |ctx| {
            ctx.get_money("ga.sch1.l7")
                + ctx.get_money("ga.sch1.l8")
                + ctx.get_money("ga.sch1.l9")
                + ctx.get_money("ga.sch1.l10")
                + ctx.get_money("ga.sch1.l11")
        },
    )?;

    money_line(
        g,
        "ga.sch1.l14",
        "Net Adjustments",
        "ga.sch1.l6 - ga.sch1.l13 (signed)",
        C_SCH1,
        &["ga.sch1.l6", "ga.sch1.l13"],
        |ctx| ctx.get_money("ga.sch1.l6") - ctx.get_money("ga.sch1.l13"),
    )?;

    // Form 500 Income, Deductions, Tax, Credits, Payments
    money_line(
        g,
        "ga.f500.l8",
        "Federal adjusted gross income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_F500,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l9",
        "Adjustments from Schedule 1",
        "ga.sch1.l14",
        C_F500,
        &["ga.sch1.l14"],
        |ctx| ctx.get_money("ga.sch1.l14"),
    )?;

    money_line(
        g,
        "ga.f500.l10",
        "Georgia adjusted gross income",
        "ga.f500.l8 + ga.f500.l9",
        C_F500,
        &["ga.f500.l8", "ga.f500.l9"],
        |ctx| ctx.get_money("ga.f500.l8") + ctx.get_money("ga.f500.l9"),
    )?;

    money_line(
        g,
        "ga.f500.l11",
        "Georgia Standard Deduction",
        "$24,000 MFJ or $12,000 Single/MFS/HOH/QSS if not itemizing federally",
        C_F500,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
        ],
        move |ctx| {
            let st = parse_status(ctx);
            let itemizes = ctx.get_bool("us.f1040.itemizes")
                || (st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"));
            if itemizes {
                Money::ZERO
            } else {
                p.standard_deduction.for_status(st)
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l12c",
        "Georgia Itemized Deductions",
        "$0 in Tier 1 (Unsupported if federal return itemizes)",
        C_F500,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
        ],
        |ctx| {
            let st = parse_status(ctx);
            let itemizes = ctx.get_bool("us.f1040.itemizes")
                || (st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"));
            if itemizes {
                ctx.emit_unsupported(
                    "Georgia Form 500 Line 12 itemized deductions and Line 19 Eligible Itemizer Tax Credit are outside Tier 1 scope",
                    vec!["ga.f500.l12".into()],
                    Some(C_F500.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "ga.f500.l13",
        "Balance after deduction",
        "ga.f500.l10 - (ga.f500.l11 + ga.f500.l12c)",
        C_F500,
        &["ga.f500.l10", "ga.f500.l11", "ga.f500.l12c"],
        |ctx| {
            ctx.get_money("ga.f500.l10")
                - ctx.get_money("ga.f500.l11")
                - ctx.get_money("ga.f500.l12c")
        },
    )?;

    let dep_ex = p.exemptions.dependent;
    money_line(
        g,
        "ga.f500.l14",
        "Dependent Exemption",
        "ga.f500.l7c * $4,000",
        C_F500,
        &["ga.f500.l7c"],
        move |ctx| dep_ex.mul_rate(Rate::new(i128::from(ctx.get_integer("ga.f500.l7c")), 1)),
    )?;

    money_line(
        g,
        "ga.f500.l15a",
        "Income before Georgia NOL",
        "ga.f500.l13 - ga.f500.l14",
        C_F500,
        &["ga.f500.l13", "ga.f500.l14"],
        |ctx| ctx.get_money("ga.f500.l13") - ctx.get_money("ga.f500.l14"),
    )?;

    boundary_money(
        g,
        "ga.f500.l15b",
        "Georgia NOL utilized",
        "ga.f500.l15b.nol_utilized",
        C_F500,
        "Georgia Form 500 Line 15b NOL utilization (Schedule 4) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l15c",
        "Georgia Taxable Income",
        "ga.f500.l15a - ga.f500.l15b",
        C_F500,
        &["ga.f500.l15a", "ga.f500.l15b"],
        |ctx| ctx.get_money("ga.f500.l15a") - ctx.get_money("ga.f500.l15b"),
    )?;

    let flat_rate = p.tax_rate.flat_rate;
    money_line(
        g,
        "ga.f500.l16",
        "Tax (5.19% flat rate)",
        "round_dollars(max(0, ga.f500.l15c) * 5.19%)",
        C_TAX_RATE,
        &["ga.f500.l15c"],
        move |ctx| eval_flat_tax(ctx.get_money("ga.f500.l15c"), flat_rate),
    )?;

    let lic_limit = p.credits.low_income_credit_agi_limit;
    money_line(
        g,
        "ga.f500.l17",
        "Low Income Credit",
        "$0 in Tier 1 (Unsupported when tax > $0 and Federal AGI < $20,000)",
        C_CREDITS,
        &[
            "ga.f500.l16",
            "ga.f500.l8",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ga.f500.l17.low_income_credit_claimed",
        ],
        move |ctx| {
            let eligible_and_affects_tax = ctx.get_money("ga.f500.l16") > Money::ZERO
                && ctx.get_money("ga.f500.l8") < lic_limit
                && !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            if eligible_and_affects_tax || ctx.get_bool("ga.f500.l17.low_income_credit_claimed") {
                ctx.emit_unsupported(
                    "Georgia Low Income Credit (Form 500 Line 17) is outside Tier 1 scope",
                    vec!["ga.f500.l17".into()],
                    Some(C_CREDITS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    boundary_money(
        g,
        "ga.f500.l20",
        "Other Nonrefundable Credits (IND-CR / Schedule 2)",
        "ga.f500.l20.other_credits",
        C_CREDITS,
        "Georgia Form 500 nonrefundable credits (Lines 19-21, IND-CR, Schedule 2) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l22",
        "Total Credits Used",
        "min(ga.f500.l16, ga.f500.l17 + ga.f500.l20)",
        C_F500,
        &["ga.f500.l16", "ga.f500.l17", "ga.f500.l20"],
        |ctx| {
            ctx.get_money("ga.f500.l16")
                .min(ctx.get_money("ga.f500.l17") + ctx.get_money("ga.f500.l20"))
        },
    )?;

    money_line(
        g,
        "ga.f500.l23",
        "Balance (tax after credits)",
        "max(0, ga.f500.l16 - ga.f500.l22)",
        C_F500,
        &["ga.f500.l16", "ga.f500.l22"],
        |ctx| (ctx.get_money("ga.f500.l16") - ctx.get_money("ga.f500.l22")).non_negative(),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "ga.f500.l24",
        "Georgia Income Tax Withheld (W-2 & 1099)",
        "sum_state_w2_withholding(GA) + sum_state_1099_withholding(GA)",
        C_F500,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "GA") + sum_state_1099_withholding(ctx, "GA"),
    )?;

    boundary_money(
        g,
        "ga.f500.l25",
        "Other GA Income Tax Withheld (G2-A/FL/LP/RP)",
        "ga.f500.l25.other_withholding",
        C_F500,
        "Georgia Form 500 Line 25 other withholding (G2-A/FL/LP/RP) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l26",
        "Estimated Tax Paid + Form IT-560",
        "ga.estimated_payments",
        C_F500,
        &["ga.estimated_payments"],
        |ctx| ctx.get_money("ga.estimated_payments").non_negative(),
    )?;

    boundary_money(
        g,
        "ga.f500.l27",
        "Schedule 2B Refundable Tax Credits",
        "ga.f500.l27.refundable_credits",
        C_CREDITS,
        "Georgia Schedule 2B refundable tax credits (Line 27) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l28",
        "Total Payments",
        "l24 + l25 + l26 + l27",
        C_F500,
        &["ga.f500.l24", "ga.f500.l25", "ga.f500.l26", "ga.f500.l27"],
        |ctx| {
            ctx.get_money("ga.f500.l24")
                + ctx.get_money("ga.f500.l25")
                + ctx.get_money("ga.f500.l26")
                + ctx.get_money("ga.f500.l27")
        },
    )?;

    money_line(
        g,
        "ga.f500.l29",
        "Balance Due",
        "max(0, ga.f500.l23 - ga.f500.l28)",
        C_F500,
        &["ga.f500.l23", "ga.f500.l28"],
        |ctx| (ctx.get_money("ga.f500.l23") - ctx.get_money("ga.f500.l28")).non_negative(),
    )?;

    money_line(
        g,
        "ga.f500.l30",
        "Overpayment",
        "max(0, ga.f500.l28 - ga.f500.l23)",
        C_F500,
        &["ga.f500.l28", "ga.f500.l23"],
        |ctx| (ctx.get_money("ga.f500.l28") - ctx.get_money("ga.f500.l23")).non_negative(),
    )?;

    money_line(
        g,
        "ga.f500.l31",
        "Credited to 2026 Estimated Tax",
        "min(ga.f500.l30, ga.f500.l31.apply_to_estimated_tax)",
        C_F500,
        &["ga.f500.l30", "ga.f500.l31.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ga.f500.l30").min(
                ctx.get_money("ga.f500.l31.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    boundary_money(
        g,
        "ga.f500.l42",
        "Form 500 UET, late penalty, and interest",
        "ga.f500.l42.penalties",
        C_F500,
        "Georgia Form 500 Lines 42-44 penalties and interest are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l45",
        "Total Amount Due",
        "If l29 > 0: l29 + l42; else max(0, l42 - (l30 - l31))",
        C_F500,
        &["ga.f500.l29", "ga.f500.l30", "ga.f500.l31", "ga.f500.l42"],
        |ctx| {
            let l29 = ctx.get_money("ga.f500.l29");
            let l42 = ctx.get_money("ga.f500.l42");
            if l29 > Money::ZERO {
                l29 + l42
            } else {
                (l42 - (ctx.get_money("ga.f500.l30") - ctx.get_money("ga.f500.l31"))).non_negative()
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l46",
        "Refund",
        "max(0, ga.f500.l30 - ga.f500.l31 - ga.f500.l42)",
        C_F500,
        &["ga.f500.l30", "ga.f500.l31", "ga.f500.l42"],
        |ctx| {
            (ctx.get_money("ga.f500.l30")
                - ctx.get_money("ga.f500.l31")
                - ctx.get_money("ga.f500.l42"))
            .non_negative()
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "ga.summary.agi",
        "Georgia Adjusted Gross Income",
        "ga.f500.l10",
        C_F500,
        &["ga.f500.l10"],
        |ctx| ctx.get_money("ga.f500.l10"),
    )?;
    money_line(
        g,
        "ga.summary.total_tax",
        "Georgia Total Tax",
        "ga.f500.l23",
        C_F500,
        &["ga.f500.l23"],
        |ctx| ctx.get_money("ga.f500.l23"),
    )?;
    money_line(
        g,
        "ga.summary.refund_or_owed",
        "Georgia Refund or Amount Owed",
        "ga.f500.l28 - ga.f500.l23",
        C_F500,
        &["ga.f500.l28", "ga.f500.l23"],
        |ctx| ctx.get_money("ga.f500.l28") - ctx.get_money("ga.f500.l23"),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("ga register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id.starts_with(&format!("{e}.")))
        };
        let facts = scenario.to_graph_facts();
        diags.extend(
            interview.unread_fact_errors(&graph, facts.keys().filter(|id| !behind_boundary(id))),
        );
        (scenario, graph, diags)
    }

    fn assert_expected_lines(scenario: &Scenario, graph: &Graph) {
        for (line_id, expected_str) in &scenario.expected {
            let val = graph.get_value(line_id);
            let matched = if let Some(actual_i) = val.as_integer() {
                expected_str
                    .trim()
                    .parse::<i64>()
                    .is_ok_and(|e| e == actual_i)
            } else {
                let expected_money: Money = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
                val.as_money() == Some(expected_money)
            };
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("5.19").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(12_000));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(24_000));
        assert_eq!(p.exemptions.dependent, Money::from_dollars(4_000));
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn all_ga_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2025/ga/ga-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/ga/ga-mfj-dependents.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/ga/ga-investor-treasury.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/ga/ga-senior-retirement.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/ga/ga-high-earner-adjustments.toml"),
                vec![],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2025/ga/ga-high-earner-other-state-unsupported.toml"
                ),
                vec!["ga.other_state_credit_claimed"],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            assert_eq!(
                unsup, expected_unsup,
                "unsupported mismatch in {}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Georgia2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("f500", &g), Some(true));
        assert_eq!(m.form_required("ga.f500", &g), Some(true));
        assert_eq!(m.form_required("sch1", &g), Some(false));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ga.f500.l45", Value::Money(Money::ZERO));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 740392")),
            "expected refund PO Box 740392: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("ga.f500.l45", Value::Money(Money::from_dollars(400)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 740399")),
            "expected balance-due PO Box 740399: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Georgia Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
