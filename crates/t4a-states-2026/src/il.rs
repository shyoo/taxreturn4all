//! Illinois tax year 2026 module (`il` — Form IL-1040, Schedule M, Schedule NR, Schedule CR,
//! and Schedule IL-E/EITC Step 2).
//!
//! Implements the verified TY2026 Illinois income tax rules from
//! `research/specs/2026/il/resident.md`, `research/specs/2026/il/phase2.md`, and `params/il.toml`:
//! - Federal AGI (`us.f1040.l11b`, fallback `us.f1040.l11a`) starting point + tax-exempt interest addback (`Line 2`)
//! - Schedule M primary subtractions (Line 22 U.S. Treasury/agency interest, Line 25 non-Illinois
//!   state tax refund recovery)
//! - Line 5 subtraction for federally taxed Social Security (`us.f1040.l6b`) and qualifying
//!   retirement income (`us.f1040.l4b`, `us.f1040.l5b`, `il.retirement.govt_plan_wages`)
//! - Line 6 Illinois income tax refund subtraction
//! - Step 4 personal/age-65+/blind/dependent exemption allowances (`$2,925` / `$1,000`, dependent
//!   base-income test at `$2,925`, and `$250,000` / `$500,000` AGI statutory cliff)
//! - Schedule NR part-year / nonresident income allocation, 3-decimal apportionment ratio,
//!   prorated Line 10 exemption allowance, and `IA / KY / MI / WI` wage reciprocity
//! - Flat 4.95% tax on Illinois net income (`Line 12` / `Schedule NR Line 52`)
//! - Schedule CR credit for income tax paid to other states (`Line 15`, 3-decimal ratio,
//!   reciprocity block on `IA / KY / MI / WI` wages, nonresident ineligibility guard)
//! - Use tax (`Line 21`: `"none"`, `"worksheet"`, ST-44 cap guard; `"table"` guarded `Unsupported`
//!   pending 2026 IL-1040-I UT Table)
//! - Explicit `Unsupported` scope gates for Schedule ICR, Schedule IL-E/EITC Steps 3-5,
//!   Form IL-2210, unrecognized residency values, and `il.unsupported.*`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    direct_allocation_with_prorated_deductions, eval_flat_tax, eval_proportional_ostc,
    is_wage_reciprocal, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Illinois TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/il.toml");

const IL1040_CITE: &str = "il-dor.il1040es.2026; il-dor.il700t.2026; il-dor.qa-exemption.2026; ildor.il1040.2025/il1040i.2025 baseline";
const SCHM_CITE: &str = "ildor.schm.2025; ildor.schmi.2025 pp.1-4 baseline";
const SCHNR_CITE: &str =
    "ildor.schnr.2025 Lines 3, 5-52; ildor.schnri.2025 pp.1-9; il-dor.il1040es.2026";
const SCHCR_CITE: &str =
    "ildor.schcr.2025 Lines 42-55; ildor.schcri.2025 pp.1-5; ildor.il1040i.2025 pp.3, 9";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

impl FilingStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hoh,
            Some("qss") => Self::Qss,
            _ => Self::Single,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("il.residency") {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn is_schcr_reciprocal_wage_blocked(ctx: &EvalContext) -> bool {
    ctx.get_bool("il.other_state_credit_claimed")
        && ctx
            .get_str("il.ostc.other_state")
            .is_some_and(|st| is_wage_reciprocal("il", st))
        && !ctx.get_bool("il.ostc.non_wage_income")
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub personal_allowance: Money,
    pub dependent_allowance: Money,
    pub age_65_plus: Money,
    pub blind: Money,
    pub aged_born_before: String,
    pub agi_limit_mfj: Money,
    pub agi_limit_other: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyTaxAndEducationCreditsParams {
    pub source: String,
    pub note: String,
    pub agi_limit_mfj: Money,
    pub agi_limit_other: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub property_tax_rate: Rate,
    pub k12_education_floor: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub k12_education_rate: Rate,
    pub k12_education_max: Money,
    pub volunteer_emergency_worker_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcAndCtcParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub il_eitc_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub il_ctc_rate: Rate,
    pub il_ctc_child_age_limit: i64,
    pub investment_income_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollegeAndAbleParams {
    pub source: String,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
    pub able_limit_single: Money,
    pub able_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub general_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub food_drug_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub agi_table_rate_above_100k: Rate,
    pub il1040_cap_single: Money,
    pub il1040_cap_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub note: String,
    pub min_refund: Money,
    pub min_payment: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportionmentParams {
    pub source: String,
    pub note: String,
    pub ratio_decimal_places: u32,
}

/// Verified TY2026 Illinois tax parameters from `params/il.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax: TaxParams,
    pub flat_tax: FlatTaxParams,
    pub exemptions: ExemptionsParams,
    pub property_tax_and_education_credits: PropertyTaxAndEducationCreditsParams,
    pub eitc_and_ctc: EitcAndCtcParams,
    pub college_and_able: CollegeAndAbleParams,
    pub use_tax: UseTaxParams,
    pub payment_thresholds: PaymentThresholdsParams,
    pub apportionment: ApportionmentParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/il.toml"))
    }
}

fn is_active_unsupported_value(val: &Value) -> bool {
    if val.is_absent() {
        return false;
    }
    if let Some(b) = val.as_bool() {
        return b;
    }
    if let Some(m) = val.as_money() {
        return m > Money::ZERO;
    }
    if let Some(i) = val.as_integer() {
        return i != 0;
    }
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("false") {
            return false;
        }
        if let Ok(m) = trimmed.parse::<Money>() {
            return m > Money::ZERO;
        }
        return true;
    }
    true
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

fn next_day(d: Date) -> Option<Date> {
    Date::from_ymd(d.year, d.month, d.day + 1)
        .ok()
        .or_else(|| Date::from_ymd(d.year, d.month + 1, 1).ok())
        .or_else(|| Date::from_ymd(d.year + 1, 1, 1).ok())
}

fn reached_age_65(ctx: &EvalContext, person: &str) -> bool {
    let Some(dob) = ctx.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    let cutoff: Date = Params::load()
        .exemptions
        .aged_born_before
        .parse()
        .expect("valid aged_born_before date in params/il.toml");
    if dob >= cutoff {
        return false;
    }
    if let Some(death) = ctx.get_date(&format!("us.{person}.date_of_death")) {
        let age = dob.age_on(death.year, death.month, death.day);
        return age >= 65
            || (age == 64
                && next_day(death).is_some_and(|d| (d.month, d.day) == (dob.month, dob.day)));
    }
    true
}

fn over_exemption_agi_limit(ctx: &EvalContext) -> bool {
    let status = FilingStatus::from_ctx(ctx);
    let agi = ctx.get_money("il.il1040.l1");
    let ex = &Params::load().exemptions;
    let limit = if status == FilingStatus::Mfj {
        ex.agi_limit_mfj
    } else {
        ex.agi_limit_other
    };
    agi > limit
}

fn reg_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> Value + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|&s| s.to_string()).collect(),
        f,
    ))
}

fn reg_money<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> Money + Send + Sync + 'static,
{
    reg_node(g, id, label, desc, cite, deps, move |ctx| {
        Value::Money(f(ctx))
    })
}

fn reg_unsupported_money_boundary(
    g: &mut Graph,
    id: &str,
    label: &str,
    input_fact: &str,
    msg: &'static str,
    cite: &str,
) -> Result<(), GraphError> {
    let fact = input_fact.to_string();
    let cite_owned = cite.to_string();
    reg_money(
        g,
        id,
        label,
        "Unsupported boundary line ($0 in Tier 1)",
        cite,
        &[input_fact],
        move |ctx| {
            if is_active_unsupported_value(ctx.get(&fact)) {
                ctx.emit_unsupported(msg, vec![fact.clone()], Some(cite_owned.clone()));
            }
            Money::ZERO
        },
    )
}

fn register_schedule_m_and_schile(g: &mut Graph) -> Result<(), GraphError> {
    reg_unsupported_money_boundary(
        g,
        "il.schm.l12",
        "Total Additions",
        "il.schm.additions.input",
        "Schedule M additions (Lines 1-11) are outside Illinois Tier 1 scope",
        "ildor.schm.2025 Step 2 Line 12",
    )?;

    reg_money(
        g,
        "il.schm.l22",
        "U.S. Treasury bonds, bills, notes, savings bonds, and U.S. agency interest",
        "U.S. Savings Bond and Treasury obligation interest minus any non-exempt portion",
        "ildor.schm.2025 Line 22; ildor.schmi.2025 p.3; ildor.pub101.2025 p.3",
        &[
            "us.1099-int.*.box3",
            "us.1099-oid.*.box8",
            "il.schm.l22.excluded",
        ],
        |ctx| {
            let gross = ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8");
            let excluded = ctx.get_money("il.schm.l22.excluded").non_negative();
            (gross - excluded).non_negative().round_dollars()
        },
    )?;

    let refund_cite =
        "ildor.schm.2025 Line 25; ildor.schmi.2025 p.4; ildor.il1040i.2025 p.7 Line 6";
    reg_money(
        g,
        "il.schm.l25",
        "Recovery of items deducted on federal Sch. A (other than IL refunds)",
        "Non-Illinois state/local tax refunds included in federal Schedule 1 Line 1",
        refund_cite,
        &[
            "il.other_state_refund_in_sch1_l1",
            "il.il_refund_in_sch1_l1",
            "us.sch1.l1",
        ],
        move |ctx| {
            let fed_refund = ctx.get_money("us.sch1.l1");
            let il_refund = ctx.get_money("il.il_refund_in_sch1_l1").non_negative();
            let other_refund = ctx
                .get_money("il.other_state_refund_in_sch1_l1")
                .non_negative();
            if fed_refund > Money::ZERO && il_refund + other_refund != fed_refund {
                ctx.emit_unsupported(
                    "Unallocated state/local tax refund on federal Schedule 1 Line 1 requires allocation between IL-1040 Line 6 and Schedule M Line 25",
                    vec!["us.sch1.l1".into()],
                    Some(refund_cite.into()),
                );
            }
            other_refund.round_dollars()
        },
    )?;

    let schm_other_cite = "ildor.schm.2025 Step 3 Line 42";
    reg_money(
        g,
        "il.schm.l42",
        "Total Subtractions",
        "Sum of Schedule M Lines 13 through 41",
        schm_other_cite,
        &[
            "il.schm.l22",
            "il.schm.l25",
            "il.schm.other_subtractions.input",
        ],
        move |ctx| {
            if is_active_unsupported_value(ctx.get("il.schm.other_subtractions.input")) {
                ctx.emit_unsupported(
                    "Other Schedule M subtractions beyond Lines 22 and 25 are outside Illinois Tier 1 scope",
                    vec!["il.schm.other_subtractions.input".into()],
                    Some(schm_other_cite.into()),
                );
            }
            (ctx.get_money("il.schm.l22") + ctx.get_money("il.schm.l25")).round_dollars()
        },
    )?;

    Ok(())
}

fn register_il1040_steps_2_to_7(g: &mut Graph) -> Result<(), GraphError> {
    reg_money(
        g,
        "il.il1040.l1",
        "Federal adjusted gross income",
        "Federal Form 1040 Line 11b (or 11a fallback)",
        IL1040_CITE,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            let agi = if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            };
            agi.round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l2",
        "Federally tax-exempt interest and dividend income",
        "Federal Form 1040 Line 2a federally tax-exempt interest",
        IL1040_CITE,
        &["us.f1040.l2a"],
        |ctx| ctx.get_money("us.f1040.l2a").non_negative().round_dollars(),
    )?;

    reg_money(
        g,
        "il.il1040.l3",
        "Other additions (Schedule M)",
        "Additions transferred from Schedule M Line 12",
        IL1040_CITE,
        &["il.schm.l12"],
        |ctx| ctx.get_money("il.schm.l12"),
    )?;

    reg_money(
        g,
        "il.il1040.l4",
        "Total income",
        "Form IL-1040 Line 1 + Line 2 + Line 3",
        IL1040_CITE,
        &["il.il1040.l1", "il.il1040.l2", "il.il1040.l3"],
        |ctx| {
            (ctx.get_money("il.il1040.l1")
                + ctx.get_money("il.il1040.l2")
                + ctx.get_money("il.il1040.l3"))
            .round_dollars()
        },
    )?;

    let ret_cite = "ildor.il1040.2025 Line 5; ildor.il1040i.2025 p.7; ildor.pub120.2025 pp.2-3";
    reg_money(
        g,
        "il.il1040.l5",
        "Social Security benefits and certain retirement plans",
        "100% of federally taxed Social Security, IRAs, and qualified pensions/annuities",
        ret_cite,
        &[
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l6b",
            "il.retirement.govt_plan_wages",
            "il.retirement.nonqualified_subtraction_excluded",
            "us.f4972.l30",
        ],
        move |ctx| {
            if ctx.get_money("us.f4972.l30") > Money::ZERO {
                ctx.emit_unsupported(
                    "Form 4972 10-year averaging lump-sum distributions do not qualify for Illinois Line 5 subtraction",
                    vec!["us.f4972.l30".into()],
                    Some(ret_cite.into()),
                );
            }
            let total = ctx.get_money("us.f1040.l4b").non_negative()
                + ctx.get_money("us.f1040.l5b").non_negative()
                + ctx.get_money("us.f1040.l6b").non_negative()
                + ctx
                    .get_money("il.retirement.govt_plan_wages")
                    .non_negative()
                - ctx
                    .get_money("il.retirement.nonqualified_subtraction_excluded")
                    .non_negative();
            total.non_negative().round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l6",
        "Illinois Income Tax overpayment",
        "Illinois income tax overpayment included in federal Schedule 1 Line 1",
        IL1040_CITE,
        &["il.il_refund_in_sch1_l1"],
        |ctx| {
            ctx.get_money("il.il_refund_in_sch1_l1")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l7",
        "Other subtractions (Schedule M)",
        "Subtractions transferred from Schedule M Line 42",
        IL1040_CITE,
        &["il.schm.l42"],
        |ctx| ctx.get_money("il.schm.l42"),
    )?;

    reg_money(
        g,
        "il.il1040.l8",
        "Total subtractions",
        "Form IL-1040 Line 5 + Line 6 + Line 7",
        IL1040_CITE,
        &["il.il1040.l5", "il.il1040.l6", "il.il1040.l7"],
        |ctx| {
            (ctx.get_money("il.il1040.l5")
                + ctx.get_money("il.il1040.l6")
                + ctx.get_money("il.il1040.l7"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l9",
        "Illinois base income",
        "max(0, Line 4 - Line 8)",
        IL1040_CITE,
        &["il.il1040.l4", "il.il1040.l8"],
        |ctx| {
            (ctx.get_money("il.il1040.l4") - ctx.get_money("il.il1040.l8"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let ex_cite = &Params::load().exemptions.source;
    reg_money(
        g,
        "il.schile.s2.l1",
        "Dependent exemption allowance",
        "Schedule IL-E/EITC Step 2 Line 1 ($2,925 per dependent, $0 above AGI cliff)",
        ex_cite,
        &[
            "us.dependents.total",
            "us.dependents.count",
            "us.filing_status",
            "il.il1040.l1",
        ],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                return Money::ZERO;
            }
            let count = if !ctx.get("us.dependents.total").is_absent() {
                ctx.get_integer("us.dependents.total")
            } else {
                ctx.get_integer("us.dependents.count")
            }
            .max(0);
            mul_money_i64(Params::load().exemptions.dependent_allowance, count).round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10a",
        "Personal exemption (yourself and spouse)",
        "$2,925 per qualifying filer ($0 above $250k / $500k MFJ AGI cliff; dependent base-income test)",
        ex_cite,
        &[
            "us.filing_status",
            "il.il1040.l1",
            "il.il1040.l9",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                return Money::ZERO;
            }
            let p_allow = Params::load().exemptions.personal_allowance;
            let status = FilingStatus::from_ctx(ctx);
            let l9 = ctx.get_money("il.il1040.l9");
            let tp_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let sp_dep = ctx.get_bool("us.spouse.can_be_claimed_as_dependent");

            if status == FilingStatus::Mfj {
                let both_allow = p_allow + p_allow;
                match (tp_dep, sp_dep) {
                    (false, false) => both_allow,
                    (true, false) | (false, true) => {
                        if l9 <= p_allow {
                            both_allow
                        } else {
                            p_allow
                        }
                    }
                    (true, true) => {
                        if l9 <= both_allow {
                            both_allow
                        } else {
                            Money::ZERO
                        }
                    }
                }
            } else if tp_dep && l9 > p_allow {
                Money::ZERO
            } else {
                p_allow
            }
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10b",
        "Age 65 or older exemption",
        "$1,000 per qualifying spouse born before 1962-01-01 ($0 above AGI cliff)",
        ex_cite,
        &[
            "us.filing_status",
            "il.il1040.l1",
            "us.taxpayer.dob",
            "us.taxpayer.date_of_death",
            "us.spouse.dob",
            "us.spouse.date_of_death",
        ],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                return Money::ZERO;
            }
            let joint = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let count = i64::from(reached_age_65(ctx, "taxpayer"))
                + if joint {
                    i64::from(reached_age_65(ctx, "spouse"))
                } else {
                    0
                };
            mul_money_i64(Params::load().exemptions.age_65_plus, count)
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10c",
        "Legally blind exemption",
        "$1,000 per qualifying blind spouse ($0 above AGI cliff)",
        ex_cite,
        &[
            "us.filing_status",
            "il.il1040.l1",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
        ],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                return Money::ZERO;
            }
            let joint = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let count = i64::from(ctx.get_bool("us.taxpayer.is_blind"))
                + if joint {
                    i64::from(ctx.get_bool("us.spouse.is_blind"))
                } else {
                    0
                };
            mul_money_i64(Params::load().exemptions.blind, count)
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10d",
        "Dependent exemption",
        "Transferred from Schedule IL-E/EITC Step 2 Line 1 ($0 above AGI cliff)",
        ex_cite,
        &["us.filing_status", "il.il1040.l1", "il.schile.s2.l1"],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("il.schile.s2.l1")
            }
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10",
        "Exemption allowance",
        "Sum of Lines 10a through 10d ($0 above $250k / $500k MFJ AGI cliff)",
        ex_cite,
        &[
            "us.filing_status",
            "il.il1040.l1",
            "il.il1040.l10a",
            "il.il1040.l10b",
            "il.il1040.l10c",
            "il.il1040.l10d",
        ],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                Money::ZERO
            } else {
                (ctx.get_money("il.il1040.l10a")
                    + ctx.get_money("il.il1040.l10b")
                    + ctx.get_money("il.il1040.l10c")
                    + ctx.get_money("il.il1040.l10d"))
                .round_dollars()
            }
        },
    )?;

    reg_money(
        g,
        "il.il1040.l11",
        "Net income",
        "max(0, Line 9 - Line 10) for full-year residents; Schedule NR Line 51 for part-year/nonresidents",
        IL1040_CITE,
        &[
            "il.residency",
            "il.il1040.l9",
            "il.il1040.l10",
            "il.schnr.l51",
        ],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("il.schnr.l51")
            } else {
                (ctx.get_money("il.il1040.l9") - ctx.get_money("il.il1040.l10"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    reg_money(
        g,
        "il.il1040.l12",
        "Tax amount",
        "4.95% of Illinois net income (Line 11) for full-year residents; Schedule NR Line 52 for part-year/nonresidents",
        &Params::load().flat_tax.source,
        &["il.residency", "il.il1040.l11", "il.schnr.l52"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("il.schnr.l52")
            } else {
                eval_flat_tax(ctx.get_money("il.il1040.l11"), Params::load().tax.rate)
                    .round_dollars()
            }
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l13",
        "Recapture of investment tax credits",
        "il.f4255.recapture.input",
        "Schedule 4255 investment credit recapture (IL-1040 Line 13) is outside Tier 1 scope",
        "ildor.il1040.2025 Line 13",
    )?;

    reg_money(
        g,
        "il.il1040.l14",
        "Income tax",
        "max(0, Line 12 + Line 13)",
        IL1040_CITE,
        &["il.il1040.l12", "il.il1040.l13"],
        |ctx| {
            (ctx.get_money("il.il1040.l12") + ctx.get_money("il.il1040.l13"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l15",
        "Credit for tax paid to other states",
        "Schedule CR Line 55 credit for income taxes paid to other states (full-year and part-year residents)",
        SCHCR_CITE,
        &["il.schcr.l55"],
        |ctx| ctx.get_money("il.schcr.l55"),
    )?;

    reg_money(
        g,
        "il.il1040.l16",
        "Credits from Schedule ICR",
        "$0 in Tier 1 (Unsupported diagnostic emitted by il.scope when claimed)",
        IL1040_CITE,
        &["il.schicr.claimed"],
        |_ctx| Money::ZERO,
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l17",
        "Credit from Schedule 1299-C",
        "il.sch1299c.credit.input",
        "Schedule 1299-C credits (IL-1040 Line 17) are outside Tier 1 scope",
        "ildor.il1040.2025 Line 17",
    )?;

    reg_money(
        g,
        "il.il1040.l18",
        "Total nonrefundable credits",
        "min(Line 14, Line 15 + Line 16 + Line 17)",
        IL1040_CITE,
        &[
            "il.il1040.l14",
            "il.il1040.l15",
            "il.il1040.l16",
            "il.il1040.l17",
        ],
        |ctx| {
            let credits = ctx.get_money("il.il1040.l15")
                + ctx.get_money("il.il1040.l16")
                + ctx.get_money("il.il1040.l17");
            ctx.get_money("il.il1040.l14").min(credits).round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l19",
        "Tax after nonrefundable credits",
        "max(0, Line 14 - Line 18)",
        IL1040_CITE,
        &["il.il1040.l14", "il.il1040.l18"],
        |ctx| {
            (ctx.get_money("il.il1040.l14") - ctx.get_money("il.il1040.l18"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l20",
        "Household employment tax",
        "il.household_employment_tax.input",
        "Illinois household employment tax (IL-1040 Line 20) is outside Tier 1 scope",
        "ildor.il1040.2025 Line 20; ildor.il1040i.2025 p.9",
    )?;

    let ut_cite = "ildor.il1040.2025 Line 21; ildor.il1040i.2025 pp.9-10";
    reg_money(
        g,
        "il.il1040.l21",
        "Use tax",
        "Illinois use tax from UT Worksheet or $0 when none (table method Unsupported pending 2026 UT Table)",
        ut_cite,
        &[
            "us.filing_status",
            "il.il1040.l1",
            "il.use_tax.method",
            "il.use_tax.amount",
        ],
        move |ctx| {
            let p = &Params::load().use_tax;
            let status = FilingStatus::from_ctx(ctx);
            let method = ctx.get_str("il.use_tax.method");
            let tax = match method {
                None | Some("none") => {
                    if ctx.get_money("il.use_tax.amount") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Use tax amount requires il.use_tax.method = \"worksheet\"",
                            vec!["il.use_tax.amount".into()],
                            Some(ut_cite.into()),
                        );
                    }
                    Money::ZERO
                }
                Some("table") => {
                    ctx.emit_unsupported(
                        "Illinois Use Tax (UT) Table lookup is outside TY2026 Tier 1 scope pending publication of 2026 IL-1040-I",
                        vec!["il.use_tax.method".into()],
                        Some(ut_cite.into()),
                    );
                    Money::ZERO
                }
                Some("worksheet") => ctx
                    .get_money("il.use_tax.amount")
                    .non_negative()
                    .round_dollars(),
                Some(_) => {
                    ctx.emit_unsupported(
                        "Unrecognized Illinois use tax method (expected none, table, or worksheet)",
                        vec!["il.use_tax.method".into()],
                        Some(ut_cite.into()),
                    );
                    Money::ZERO
                }
            };
            let cap = if status == FilingStatus::Mfj {
                p.il1040_cap_mfj
            } else {
                p.il1040_cap_single
            };
            if tax > cap {
                ctx.emit_unsupported(
                    "Illinois use tax exceeding $600 ($1,200 MFJ) requires Form ST-44 instead of IL-1040 Line 21",
                    vec!["il.il1040.l21".into()],
                    Some(ut_cite.into()),
                );
            }
            tax
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l22",
        "Cannabis / gaming licensee surcharges",
        "il.surcharge.input",
        "Illinois cannabis/gaming licensee surcharge (IL-1040 Line 22) is outside Tier 1 scope",
        "ildor.il1040.2025 Line 22; ildor.il1040i.2025 p.11",
    )?;

    reg_money(
        g,
        "il.il1040.l23",
        "Total Tax",
        "Sum of Form IL-1040 Lines 19 through 22",
        IL1040_CITE,
        &[
            "il.il1040.l19",
            "il.il1040.l20",
            "il.il1040.l21",
            "il.il1040.l22",
        ],
        |ctx| {
            (ctx.get_money("il.il1040.l19")
                + ctx.get_money("il.il1040.l20")
                + ctx.get_money("il.il1040.l21")
                + ctx.get_money("il.il1040.l22"))
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_schedule_nr(g: &mut Graph) -> Result<(), GraphError> {
    let mut l38_deps = vec![
        "il.residency",
        "il.nr.domicile_state",
        "il.schnr.il_wages",
        "il.schnr.il_other_income",
    ];
    l38_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    reg_money(
        g,
        "il.schnr.l38",
        "Illinois portion of federal adjusted gross income",
        "Schedule NR Lines 5-38 Column B (IL wages with IA/KY/MI/WI reciprocity + IL other income)",
        SCHNR_CITE,
        &l38_deps,
        |ctx| {
            let residency = Residency::from_ctx(ctx);
            if !residency.is_py_or_nr() {
                return Money::ZERO;
            }
            let wages_il = if !ctx.get("il.schnr.il_wages").is_absent() {
                ctx.get_money("il.schnr.il_wages").non_negative()
            } else if residency == Residency::Nonresident
                && ctx
                    .get_str("il.nr.domicile_state")
                    .is_some_and(|st| is_wage_reciprocal("il", st))
            {
                Money::ZERO
            } else {
                sum_state_w2_wages(ctx, "IL").non_negative()
            };
            let other_income = ctx.get_money("il.schnr.il_other_income");
            (wages_il + other_income).round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.schnr.l46",
        "Illinois base income (Schedule NR)",
        "max(0, Line 38 + il_additions - il_subtractions)",
        SCHNR_CITE,
        &[
            "il.residency",
            "il.schnr.l38",
            "il.schnr.il_additions",
            "il.schnr.il_subtractions",
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let l38 = ctx.get_money("il.schnr.l38");
            let additions = ctx.get_money("il.schnr.il_additions").non_negative();
            let subtractions = ctx.get_money("il.schnr.il_subtractions").non_negative();
            (l38 + additions - subtractions)
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.schnr.l47",
        "Total base income (Schedule NR)",
        "Copy Form IL-1040 Line 9",
        SCHNR_CITE,
        &["il.residency", "il.il1040.l9"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("il.il1040.l9")
            } else {
                Money::ZERO
            }
        },
    )?;

    reg_node(
        g,
        "il.schnr.l48",
        "Schedule NR apportionment ratio",
        "clamp_unit(round_places(Line 46 / Line 47, 3))",
        SCHNR_CITE,
        &["il.residency", "il.schnr.l46", "il.schnr.l47"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Rate(Rate::ZERO);
            }
            let ratio = compute_apportionment_ratio(
                ctx.get_money("il.schnr.l46"),
                ctx.get_money("il.schnr.l47"),
                ApportionmentRatioConfig {
                    decimal_places: Params::load().apportionment.ratio_decimal_places,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    )?;

    reg_money(
        g,
        "il.schnr.l50",
        "Prorated Illinois exemption allowance",
        "round_dollars(IL-1040 Line 10 * Schedule NR Line 48)",
        SCHNR_CITE,
        &[
            "il.residency",
            "il.schnr.l46",
            "il.schnr.l48",
            "il.il1040.l10",
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr()
                || ctx.get_money("il.schnr.l46") <= Money::ZERO
            {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("il.schnr.l48").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("il.il1040.l10"), ratio, true)
        },
    )?;

    reg_money(
        g,
        "il.schnr.l51",
        "Illinois net income (PY/NR)",
        "max(0, Schedule NR Line 46 - Schedule NR Line 50)",
        SCHNR_CITE,
        &[
            "il.residency",
            "il.schnr.l46",
            "il.schnr.l48",
            "il.il1040.l10",
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let l46 = ctx.get_money("il.schnr.l46");
            let ratio = ctx.get_rate("il.schnr.l48").unwrap_or(Rate::ZERO);
            direct_allocation_with_prorated_deductions(
                l46,
                ctx.get_money("il.il1040.l10"),
                ratio,
                true,
            )
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.schnr.l52",
        "Illinois tax (PY/NR)",
        "4.95% of Schedule NR Line 51, rounded to whole dollars",
        SCHNR_CITE,
        &["il.residency", "il.schnr.l51"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            eval_flat_tax(ctx.get_money("il.schnr.l51"), Params::load().tax.rate).round_dollars()
        },
    )?;

    Ok(())
}

fn register_schedule_cr(g: &mut Graph) -> Result<(), GraphError> {
    reg_money(
        g,
        "il.schcr.l42a",
        "Schedule CR Illinois base income base",
        "IL-1040 Line 9 (full-year), Schedule NR Line 46 (part-year), or $0 (nonresident)",
        SCHCR_CITE,
        &["il.residency", "il.il1040.l9", "il.schnr.l46"],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => ctx.get_money("il.il1040.l9"),
            Residency::PartYear => ctx.get_money("il.schnr.l46"),
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    reg_money(
        g,
        "il.schcr.l42b",
        "Schedule CR non-Illinois taxed income",
        "min(Line 42 Col A, max(0, qualifying_income)), $0 if unclaimed, nonresident, or reciprocal wage state",
        SCHCR_CITE,
        &[
            "il.residency",
            "il.other_state_credit_claimed",
            "il.ostc.other_state",
            "il.ostc.non_wage_income",
            "il.ostc.qualifying_income",
            "il.schcr.l42a",
        ],
        |ctx| {
            if !ctx.get_bool("il.other_state_credit_claimed")
                || Residency::from_ctx(ctx) == Residency::Nonresident
                || is_schcr_reciprocal_wage_blocked(ctx)
            {
                return Money::ZERO;
            }
            let l42a = ctx.get_money("il.schcr.l42a").non_negative();
            let qual = ctx
                .get_money("il.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            l42a.min(qual)
        },
    )?;

    reg_node(
        g,
        "il.schcr.l43",
        "Schedule CR decimal",
        "clamp_unit(round_places(Line 42 Col B / Line 42 Col A, 3))",
        SCHCR_CITE,
        &["il.schcr.l42a", "il.schcr.l42b"],
        |ctx| {
            let ratio = compute_apportionment_ratio(
                ctx.get_money("il.schcr.l42b"),
                ctx.get_money("il.schcr.l42a"),
                ApportionmentRatioConfig {
                    decimal_places: Params::load().apportionment.ratio_decimal_places,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    )?;

    reg_money(
        g,
        "il.schcr.l52",
        "Schedule CR Illinois tax limit base",
        "IL-1040 Line 12 (full-year) or part-year IL tax on Line 42 Col A base",
        SCHCR_CITE,
        &[
            "il.residency",
            "il.il1040.l12",
            "il.il1040.l9",
            "il.il1040.l10",
            "il.schcr.l42a",
        ],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => ctx.get_money("il.il1040.l12"),
            Residency::PartYear => {
                let l42a = ctx.get_money("il.schcr.l42a");
                let l9 = ctx.get_money("il.il1040.l9");
                let l10 = ctx.get_money("il.il1040.l10");
                let ratio = compute_apportionment_ratio(
                    l42a,
                    l9,
                    ApportionmentRatioConfig {
                        decimal_places: Params::load().apportionment.ratio_decimal_places,
                        cap_at_one: true,
                    },
                );
                let net_inc = direct_allocation_with_prorated_deductions(l42a, l10, ratio, true);
                eval_flat_tax(net_inc, Params::load().tax.rate).round_dollars()
            }
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    reg_money(
        g,
        "il.schcr.l54",
        "Schedule CR proportional Illinois tax limit",
        "round_dollars(Schedule CR Line 52 * Schedule CR Line 43)",
        SCHCR_CITE,
        &[
            "il.residency",
            "il.other_state_credit_claimed",
            "il.ostc.other_state",
            "il.ostc.non_wage_income",
            "il.schcr.l52",
            "il.schcr.l43",
        ],
        |ctx| {
            if !ctx.get_bool("il.other_state_credit_claimed")
                || Residency::from_ctx(ctx) == Residency::Nonresident
                || is_schcr_reciprocal_wage_blocked(ctx)
            {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("il.schcr.l43").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("il.schcr.l52"), ratio, true)
        },
    )?;

    reg_money(
        g,
        "il.schcr.l55",
        "Credit for tax paid to other states (Schedule CR)",
        "min(other-state tax paid, Line 54); $0 with Error for nonresidents or IA/KY/MI/WI reciprocal wages",
        SCHCR_CITE,
        &[
            "il.residency",
            "il.other_state_credit_claimed",
            "il.ostc.other_state",
            "il.ostc.non_wage_income",
            "il.ostc.tax_paid",
            "il.schcr.l42a",
            "il.schcr.l42b",
            "il.schcr.l52",
            "il.schcr.l54",
        ],
        |ctx| {
            if !ctx.get_bool("il.other_state_credit_claimed") {
                return Money::ZERO;
            }
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                ctx.emit_error(
                    "Illinois Schedule CR credit (IL-1040 Line 15) is only available to full-year and part-year Illinois residents, not nonresidents",
                    vec!["il.other_state_credit_claimed".into(), "il.residency".into()],
                    Some(SCHCR_CITE.into()),
                );
                return Money::ZERO;
            }
            if is_schcr_reciprocal_wage_blocked(ctx) {
                ctx.emit_error(
                    "Illinois Schedule CR does not allow a credit for taxes paid on wages earned in reciprocal-agreement states (IA, KY, MI, WI) unless the income is non-wage income",
                    vec![
                        "il.ostc.other_state".into(),
                        "il.other_state_credit_claimed".into(),
                    ],
                    Some(SCHCR_CITE.into()),
                );
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("il.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            let ostc = eval_proportional_ostc(
                ctx.get_money("il.schcr.l42b"),
                ctx.get_money("il.schcr.l42a"),
                ctx.get_money("il.schcr.l52"),
                tax_paid,
                OstcRatioConfig {
                    decimal_places: Params::load().apportionment.ratio_decimal_places,
                    round_credit_to_dollars: true,
                },
            );
            ostc.credit
                .min(ctx.get_money("il.schcr.l54"))
                .round_dollars()
        },
    )?;

    Ok(())
}

fn register_il1040_steps_8_to_11_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    reg_money(
        g,
        "il.il1040.l24",
        "Total tax carried forward",
        "Form IL-1040 Line 23 carried forward",
        IL1040_CITE,
        &["il.il1040.l23"],
        |ctx| ctx.get_money("il.il1040.l23"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    reg_money(
        g,
        "il.il1040.l25",
        "Illinois Income Tax withheld",
        "Sum of W-2 Box 17 and 1099/W-2G state income tax withheld where state == \"IL\"",
        "il-dor.pub130.2026; ildor.il1040.2025 p.2 Line 25",
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "IL") + sum_state_1099_withholding(ctx, "IL"))
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l26",
        "Estimated payments",
        "2026 IL-1040-ES / IL-505-I payments plus 2025 overpayment applied",
        "il-dor.il1040es.2026",
        &["il.estimated_payments"],
        |ctx| {
            ctx.get_money("il.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l27",
        "Pass-through withholding",
        "il.passthrough_withholding.input",
        "Illinois pass-through withholding (IL-1040 Line 27) is outside Tier 1 scope",
        "ildor.il1040.2025 p.2 Line 27",
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l28",
        "Pass-through entity tax credit",
        "il.ptet_credit.input",
        "Illinois pass-through entity tax credit (IL-1040 Line 28) is outside Tier 1 scope",
        "ildor.il1040.2025 p.2 Line 28",
    )?;

    let eitc_cite = "il-dor.il1040es.2026 p.2; ildor.schile.2025 Step 4 baseline";
    reg_money(
        g,
        "il.il1040.l29",
        "Illinois Earned Income Tax Credit",
        "$0 in Tier 1 (Unsupported if claimed or federal EITC > $0 without opt-out)",
        eitc_cite,
        &["il.eitc.claimed", "us.f1040.l27a", "us.eic.opt_out"],
        move |ctx| {
            if !ctx.get_bool("il.eitc.claimed")
                && ctx.get_money("us.f1040.l27a") > Money::ZERO
                && !ctx.get_bool("us.eic.opt_out")
            {
                ctx.emit_unsupported(
                    "Illinois Earned Income Tax Credit (Schedule IL-E/EITC Step 4) is outside Tier 1 scope when federal EITC is claimed",
                    vec!["il.eitc.claimed".into()],
                    Some(eitc_cite.into()),
                );
            }
            Money::ZERO
        },
    )?;

    reg_money(
        g,
        "il.il1040.l30",
        "Illinois Child Tax Credit",
        "$0 in Tier 1 (Unsupported diagnostic emitted by il.scope when il.eitc.claimed)",
        "il-dor.il1040es.2026 p.2; ildor.schile.2025 Step 5 baseline",
        &["il.eitc.claimed"],
        |_ctx| Money::ZERO,
    )?;

    reg_money(
        g,
        "il.il1040.l31",
        "Total payments and refundable credit",
        "Sum of Form IL-1040 Lines 25 through 30",
        IL1040_CITE,
        &[
            "il.il1040.l25",
            "il.il1040.l26",
            "il.il1040.l27",
            "il.il1040.l28",
            "il.il1040.l29",
            "il.il1040.l30",
        ],
        |ctx| {
            (ctx.get_money("il.il1040.l25")
                + ctx.get_money("il.il1040.l26")
                + ctx.get_money("il.il1040.l27")
                + ctx.get_money("il.il1040.l28")
                + ctx.get_money("il.il1040.l29")
                + ctx.get_money("il.il1040.l30"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l32",
        "Overpayment before penalty/donations",
        "max(0, Line 31 - Line 24)",
        IL1040_CITE,
        &["il.il1040.l31", "il.il1040.l24"],
        |ctx| {
            (ctx.get_money("il.il1040.l31") - ctx.get_money("il.il1040.l24"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l33",
        "Tax balance due before penalty/donations",
        "max(0, Line 24 - Line 31)",
        IL1040_CITE,
        &["il.il1040.l24", "il.il1040.l31"],
        |ctx| {
            (ctx.get_money("il.il1040.l24") - ctx.get_money("il.il1040.l31"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "il.il1040.l34",
        "Estimated tax penalty (Form IL-2210)",
        "il.il2210.penalty.input",
        "Form IL-2210 estimated tax penalty (IL-1040 Line 34) is outside Tier 1 scope",
        "ildor.il1040.2025 p.2 Line 34; ildor.il1040i.2025 p.13",
    )?;

    reg_money(
        g,
        "il.il1040.l35",
        "Voluntary charitable donations (Sch. G)",
        "Sum of voluntary Schedule G donations",
        IL1040_CITE,
        &["il.donations.*"],
        |ctx| {
            ctx.sum_money("il.donations.*")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l36",
        "Total penalty and donations",
        "Line 34 + Line 35",
        IL1040_CITE,
        &["il.il1040.l34", "il.il1040.l35"],
        |ctx| (ctx.get_money("il.il1040.l34") + ctx.get_money("il.il1040.l35")).round_dollars(),
    )?;

    reg_money(
        g,
        "il.il1040.l37",
        "Overpayment",
        "max(0, Line 32 - Line 36)",
        IL1040_CITE,
        &["il.il1040.l32", "il.il1040.l36"],
        |ctx| {
            (ctx.get_money("il.il1040.l32") - ctx.get_money("il.il1040.l36"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l40",
        "Amount credited forward",
        "Overpayment credited forward to next year estimated tax",
        IL1040_CITE,
        &["il.il1040.l37", "il.refund.apply_to_estimated_tax"],
        |ctx| {
            let overpaid = ctx.get_money("il.il1040.l37");
            let requested = ctx
                .get_money("il.refund.apply_to_estimated_tax")
                .non_negative();
            requested.min(overpaid).round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l38",
        "Refund",
        "max(0, Line 37 - Line 40)",
        IL1040_CITE,
        &["il.il1040.l37", "il.il1040.l40"],
        |ctx| {
            (ctx.get_money("il.il1040.l37") - ctx.get_money("il.il1040.l40"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l41",
        "Amount you owe",
        "Tax balance due plus penalties/donations exceeding any overpayment",
        IL1040_CITE,
        &["il.il1040.l32", "il.il1040.l33", "il.il1040.l36"],
        |ctx| {
            let l32 = ctx.get_money("il.il1040.l32");
            let l33 = ctx.get_money("il.il1040.l33");
            let l36 = ctx.get_money("il.il1040.l36");
            if l33 > Money::ZERO {
                (l33 + l36).round_dollars()
            } else if l32 < l36 {
                (l36 - l32).round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    reg_money(
        g,
        "il.summary.agi",
        "Illinois base income",
        "Form IL-1040 Line 9 Illinois base income",
        IL1040_CITE,
        &["il.il1040.l9"],
        |ctx| ctx.get_money("il.il1040.l9"),
    )?;

    reg_money(
        g,
        "il.summary.total_tax",
        "Illinois Total Tax",
        "Form IL-1040 Line 23 Total Tax",
        IL1040_CITE,
        &["il.il1040.l23"],
        |ctx| ctx.get_money("il.il1040.l23"),
    )?;

    reg_money(
        g,
        "il.summary.refund_or_owed",
        "Illinois refund or amount owed",
        "Form IL-1040 Line 37 overpayment minus Line 41 amount owed",
        IL1040_CITE,
        &["il.il1040.l37", "il.il1040.l41"],
        |ctx| ctx.get_money("il.il1040.l37") - ctx.get_money("il.il1040.l41"),
    )?;

    let jan1_1962 = Date::new(1962, 1, 1);
    reg_node(
        g,
        "il.scope",
        "Illinois Tier 2 scope gate",
        "Enforces supported Illinois residency values, emits Info for Jan. 1, 1962 birthday nuance, and rejects Schedule ICR, Schedule IL-E/EITC Steps 3-5, and il.unsupported.* flags",
        IL1040_CITE,
        &[
            "il.residency",
            "il.schicr.claimed",
            "il.eitc.claimed",
            "il.unsupported.*",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
        ],
        move |ctx| {
            let mut in_scope = true;
            if let Some(residency) = ctx.get_str("il.residency")
                && !residency.trim().is_empty()
                && !matches!(
                    residency,
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                in_scope = false;
                ctx.emit_unsupported(
                    "Unrecognized Illinois residency status (expected full_year_resident, part_year_resident, or nonresident)",
                    vec!["il.residency".into()],
                    Some(IL1040_CITE.into()),
                );
            }
            if ctx.get_bool("il.schicr.claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois Schedule ICR property tax / K-12 education / volunteer emergency worker credits (IL-1040 Line 16) are outside Tier 2 scope",
                    vec!["il.schicr.claimed".into()],
                    Some(IL1040_CITE.into()),
                );
            }
            if ctx.get_bool("il.eitc.claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois EITC and Child Tax Credit (Schedule IL-E/EITC Steps 3-5, IL-1040 Lines 29-30) are outside Tier 2 scope",
                    vec!["il.eitc.claimed".into()],
                    Some(IL1040_CITE.into()),
                );
            }
            for (key, val) in ctx.query("il.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Illinois scope"),
                        vec![key.to_string()],
                        Some(SCHM_CITE.into()),
                    );
                }
            }
            let tp_jan1 = ctx.get_date("us.taxpayer.dob") == Some(jan1_1962);
            let sp_jan1 = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                && ctx.get_date("us.spouse.dob") == Some(jan1_1962);
            if tp_jan1 || sp_jan1 {
                ctx.emit_info(
                    "Birthday 1962-01-01: il-dor.qa-exemption.2026 applies the $1,000 age 65+ exemption to taxpayers born before 1962-01-01; verify the Jan. 1 boundary once 2026 Form IL-1040-I is published.",
                    vec!["il.il1040.l10b".into()],
                    Some("il-dor.qa-exemption.2026".into()),
                );
            }
            Value::Bool(in_scope)
        },
    )?;

    Ok(())
}

/// Illinois TY2026 [`StateModule`] (`StateTaxRegime::Flat`).
#[derive(Debug, Clone, Default)]
pub struct Illinois2026;

impl StateModule for Illinois2026 {
    fn state_code(&self) -> &str {
        "il"
    }

    fn display_name(&self) -> &str {
        "Illinois"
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
        StateTaxRegime::Flat
    }

    fn primary_form(&self) -> Option<&str> {
        Some("il.il1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "il.il1040",
                "Form IL-1040 — Illinois Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "il.schm",
                "Schedule M — Other Additions and Subtractions for Individuals",
            ),
            StateFormMeta::new(
                "il.schile",
                "Schedule IL-E/EITC — Illinois Exemption and Earned Income Credit",
            ),
            StateFormMeta::new(
                "il.schnr",
                "Schedule NR — Nonresident and Part-Year Resident Computation of Illinois Tax",
            ),
            StateFormMeta::new(
                "il.schcr",
                "Schedule CR — Credit for Tax Paid to Other States",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let _ = Params::load();
        graph.register_batch(|g| {
            register_schedule_m_and_schile(g)?;
            register_il1040_steps_2_to_7(g)?;
            register_schedule_nr(g)?;
            register_schedule_cr(g)?;
            register_il1040_steps_8_to_11_and_summary(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "il", "Illinois", IL1040_CITE, false);
        register_tier2_ostc_interview(registry, "il", "Illinois", SCHCR_CITE);

        registry.register_question(
            QuestionDef::new(
                "il.ostc.non_wage_income",
                QuestionKind::Bool,
                "il",
                "Other-state income from IA, KY, MI, or WI is non-wage income (business/rental)",
            )
            .with_help("Reciprocal agreements with IA, KY, MI, and WI bar Schedule CR credits on employee wages, not non-wage income.")
            .with_condition(|g| g.get_value("il.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(SCHCR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.nr.domicile_state",
                QuestionKind::Text,
                "il",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS code of your domicile state (triggers IA/KY/MI/WI wage reciprocity when set).")
            .with_condition(|g| g.get_value("il.residency").as_str() == Some("nonresident"))
            .with_citation(SCHNR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schnr.il_wages",
                QuestionKind::Money,
                "il",
                "Illinois-source W-2 wages (Schedule NR Line 5 Col B)",
            )
            .with_help("Override for Illinois-portion wages; defaults to W-2s with Box 15 = IL (zeroed for IA/KY/MI/WI nonresidents).")
            .with_condition(|g| {
                matches!(
                    g.get_value("il.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(SCHNR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schnr.il_other_income",
                QuestionKind::Money,
                "il",
                "Net Illinois-source non-wage income and adjustments (Schedule NR Lines 6-36 Col B)",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("il.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(SCHNR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schnr.il_additions",
                QuestionKind::Money,
                "il",
                "Illinois-portion additions (Schedule NR Lines 39-40 Col B)",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("il.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(SCHNR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schnr.il_subtractions",
                QuestionKind::Money,
                "il",
                "Illinois-portion subtractions (Schedule NR Lines 42-44 Col B)",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("il.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(SCHNR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.use_tax.method",
                QuestionKind::Choice,
                "il",
                "Illinois use tax reporting method (Form IL-1040 Line 21)",
            )
            .with_choices(vec![
                Choice::new("none", "None ($0)"),
                Choice::new("table", "Use Tax (UT) Table based on federal AGI"),
                Choice::new("worksheet", "Exact Use Tax (UT) Worksheet amount"),
            ])
            .with_citation("ildor.il1040.2025 Line 21; ildor.il1040i.2025 pp.9-10"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.use_tax.amount",
                QuestionKind::Money,
                "il",
                "Illinois use tax worksheet amount",
            )
            .with_citation("ildor.il1040i.2025 p.10 UT Worksheet"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.retirement.govt_plan_wages",
                QuestionKind::Money,
                "il",
                "Government retirement or Sec. 457 deferred compensation included in 1040 Line 1z",
            )
            .with_citation("ildor.pub120.2025 p.2"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.retirement.nonqualified_subtraction_excluded",
                QuestionKind::Money,
                "il",
                "Non-qualified retirement plan amounts on 1040 Line 4b/5b ineligible for IL Line 5",
            )
            .with_citation("ildor.pub120.2025 p.3"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schm.l22.excluded",
                QuestionKind::Money,
                "il",
                "Portion of 1099-INT Box 3 not exempt from Illinois tax",
            )
            .with_citation("ildor.pub101.2025 p.3"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.il_refund_in_sch1_l1",
                QuestionKind::Money,
                "il",
                "Illinois income tax overpayment included in federal Schedule 1 Line 1",
            )
            .with_citation("ildor.il1040i.2025 p.7 Line 6"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.other_state_refund_in_sch1_l1",
                QuestionKind::Money,
                "il",
                "Non-Illinois state/local tax refunds included in federal Schedule 1 Line 1",
            )
            .with_citation("ildor.schmi.2025 p.4 Line 25"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.schicr.claimed",
                QuestionKind::Bool,
                "il",
                "Claiming Illinois Schedule ICR credits (Property Tax, K-12 Education, Volunteer Emergency Worker)",
            )
            .with_citation(IL1040_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.eitc.claimed",
                QuestionKind::Bool,
                "il",
                "Claiming Illinois EITC or Child Tax Credit (Schedule IL-E/EITC Steps 3-5)",
            )
            .with_citation(IL1040_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "il.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "il",
                "Illinois overpayment credited forward to 2027 estimated tax",
            )
            .with_citation("ildor.il1040.2025 Line 40; ildor.il1040i.2025 p.14"),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("il.summary.total_tax".into()),
            refund_or_owed_line: Some("il.summary.refund_or_owed".into()),
            agi_line: Some("il.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form IL-1040 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // ildor.il1040i.2025 pp.1, 16 mailing addresses carried for TY2026 pre-filing.
        let due = graph
            .get_value("il.il1040.l41")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Illinois Department of Revenue".into(),
                "PO Box 19027".into(),
                "Springfield IL 62794-9027".into(),
            ]
        } else {
            vec![
                "Illinois Department of Revenue".into(),
                "PO Box 19041".into(),
                "Springfield IL 62794-9041".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "TY2026 paper Form IL-1040 PDF export is disabled pending 2026 Form IL-1040 / IL-1040-I release.".into(),
                "Attach Schedule IL-WIT and all Form(s) W-2, W-2G, and 1099 showing Illinois income tax withheld.".into(),
                "Mailing addresses carried from ildor.il1040i.2025 pp.1, 16 pending 2026 IL-1040-I.".into(),
            ],
        })
    }
}

/// Builds the Illinois TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Illinois2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_il_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn params_load_and_verify_ty2026_exemption_indexing() {
        let p = Params::load();
        assert_eq!(p.tax.rate, Rate::percent("4.95").unwrap());
        assert_eq!(p.exemptions.personal_allowance, d(2_925));
        assert_eq!(p.exemptions.dependent_allowance, d(2_925));
        assert_eq!(p.exemptions.age_65_plus, d(1_000));
        assert_eq!(p.exemptions.aged_born_before, "1962-01-01");
        assert_eq!(p.apportionment.ratio_decimal_places, 3);

        let bad = PARAMS_TOML.replace("personal_allowance", "personal_allow");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"il.schnr".to_string()));
        assert!(form_ids.contains(&"il.schcr".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "il.residency",
            "il.nr.domicile_state",
            "il.schnr.il_wages",
            "il.schnr.il_other_income",
            "il.schnr.il_additions",
            "il.schnr.il_subtractions",
            "il.other_state_credit_claimed",
            "il.ostc.other_state",
            "il.ostc.qualifying_income",
            "il.ostc.tax_paid",
            "il.ostc.non_wage_income",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }
    }

    #[test]
    fn use_tax_table_unsupported_and_jan1_1962_info_diagnostic() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("il.il1040", &Graph::new()), Some(false));

        let mut g = setup_il_graph();

        g.set_value("il.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(45_000)));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));

        assert_eq!(g.get_value("il.il1040.l10b").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Info && diag.ids.iter().any(|id| id == "il.il1040.l10b")
        }));

        g.set_value("il.use_tax.method", Value::Enum("table".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "il.use_tax.method")
        }));
    }

    #[test]
    fn unrecognized_residency_emits_unsupported() {
        let mut g = setup_il_graph();
        g.set_value("il.residency", Value::Enum("visitor".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "il.residency")
        }));
    }

    #[test]
    fn worked_example_1_nonresident_zero_il_source_tx_w2() {
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g.get_value("il.schnr.l46").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("il.schnr.l51").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("il.il1040.l12").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("il.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| { matches!(diag.severity, Severity::Error | Severity::Unsupported) })
        );
    }

    #[test]
    fn worked_example_2_nonresident_mixed_tx_and_il_w2() {
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("IL".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert_eq!(g.get_value("il.il1040.l9").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("il.il1040.l10").as_money(), Some(d(2_925)));
        assert_eq!(g.get_value("il.schnr.l46").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("il.schnr.l48").as_rate(),
            Some(Rate::decimal("0.400").unwrap())
        );
        assert_eq!(g.get_value("il.schnr.l50").as_money(), Some(d(1_170)));
        assert_eq!(g.get_value("il.schnr.l51").as_money(), Some(d(38_830)));
        assert_eq!(g.get_value("il.il1040.l12").as_money(), Some(d(1_922)));
    }

    #[test]
    fn worked_example_3_resident_schedule_cr_ny() {
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("il.other_state_credit_claimed", Value::Bool(true));
        g.set_value("il.ostc.other_state", Value::Text("NY".into()));
        g.set_value("il.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("il.ostc.tax_paid", Value::Money(d(2_500)));

        assert_eq!(g.get_value("il.il1040.l11").as_money(), Some(d(97_075)));
        assert_eq!(g.get_value("il.il1040.l12").as_money(), Some(d(4_805)));
        assert_eq!(
            g.get_value("il.schcr.l43").as_rate(),
            Some(Rate::decimal("0.400").unwrap())
        );
        assert_eq!(g.get_value("il.schcr.l54").as_money(), Some(d(1_922)));
        assert_eq!(g.get_value("il.il1040.l15").as_money(), Some(d(1_922)));
        assert_eq!(
            g.get_value("il.summary.total_tax").as_money(),
            Some(d(2_883))
        );
    }

    #[test]
    fn worked_example_4_part_year_plus_schedule_cr_mo() {
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("il.schnr.il_wages", Value::Money(d(70_000)));
        g.set_value("il.other_state_credit_claimed", Value::Bool(true));
        g.set_value("il.ostc.other_state", Value::Text("MO".into()));
        g.set_value("il.ostc.qualifying_income", Value::Money(d(20_000)));
        g.set_value("il.ostc.tax_paid", Value::Money(d(1_500)));

        assert_eq!(
            g.get_value("il.schnr.l48").as_rate(),
            Some(Rate::decimal("0.700").unwrap())
        );
        assert_eq!(g.get_value("il.schnr.l50").as_money(), Some(d(2_048)));
        assert_eq!(g.get_value("il.schnr.l51").as_money(), Some(d(67_952)));
        assert_eq!(g.get_value("il.schnr.l52").as_money(), Some(d(3_364)));
        assert_eq!(
            g.get_value("il.schcr.l43").as_rate(),
            Some(Rate::decimal("0.286").unwrap())
        );
        assert_eq!(g.get_value("il.schcr.l54").as_money(), Some(d(962)));
        assert_eq!(g.get_value("il.il1040.l15").as_money(), Some(d(962)));
        assert_eq!(
            g.get_value("il.summary.total_tax").as_money(),
            Some(d(2_402))
        );
    }

    #[test]
    fn worked_example_5_reciprocity_blocks_wi_wages_but_allows_non_wage() {
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("il.other_state_credit_claimed", Value::Bool(true));
        g.set_value("il.ostc.other_state", Value::Text("WI".into()));
        g.set_value("il.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("il.ostc.tax_paid", Value::Money(d(1_800)));

        assert_eq!(g.get_value("il.il1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "il.ostc.other_state")
        }));

        g.set_value("il.ostc.non_wage_income", Value::Bool(true));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );
        assert_eq!(g.get_value("il.il1040.l15").as_money(), Some(d(1_800)));
    }

    #[test]
    fn nonresident_reciprocity_domicile_and_cr_ineligibility_and_py_fallback() {
        // Nonresident domiciled in WI: IL W-2 wages zeroed unless il_wages explicitly set.
        let mut g = setup_il_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("il.residency", Value::Enum("nonresident".into()));
        g.set_value("il.nr.domicile_state", Value::Text("WI".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("IL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        assert_eq!(g.get_value("il.schnr.l38").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("il.il1040.l12").as_money(), Some(Money::ZERO));

        // Nonresident claiming Schedule CR emits Error and returns $0.
        g.set_value("il.other_state_credit_claimed", Value::Bool(true));
        g.set_value("il.ostc.other_state", Value::Text("NY".into()));
        g.set_value("il.ostc.qualifying_income", Value::Money(d(20_000)));
        g.set_value("il.ostc.tax_paid", Value::Money(d(1_000)));
        assert_eq!(g.get_value("il.il1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "il.other_state_credit_claimed")
        }));

        // Part-year without il.schnr.il_wages defaults to sum_state_w2_wages("IL"), not l1.
        let mut py = setup_il_graph();
        py.set_value("us.filing_status", Value::Enum("single".into()));
        py.set_value("il.residency", Value::Enum("part_year_resident".into()));
        py.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        py.set_value("us.w2.0.box15", Value::Text("TX".into()));
        py.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(py.get_value("il.schnr.l38").as_money(), Some(Money::ZERO));
        assert_eq!(py.get_value("il.il1040.l12").as_money(), Some(Money::ZERO));
    }
}
