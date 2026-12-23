//! Illinois tax year 2025 module (`il` — Form IL-1040, Schedule M & Schedule IL-E/EITC Step 2,
//! full-year resident Tier 1).
//!
//! Implements the verified TY2025 Illinois resident income tax rules from
//! `research/specs/2025/il/resident.md` and `crates/t4a-states-2025/params/il.toml`:
//! - Federal AGI (`us.f1040.l11a`) starting point + tax-exempt interest/dividend addback (`Line 2`)
//! - Schedule M primary subtractions (Line 22 U.S. Treasury/agency interest, Line 25 non-Illinois
//!   state tax refund recovery)
//! - Line 5 subtraction for federally taxed Social Security (`us.f1040.l6b`) and qualifying
//!   retirement income (`us.f1040.l4b`, `us.f1040.l5b`, `il.retirement.govt_plan_wages`)
//! - Line 6 Illinois income tax refund subtraction
//! - Step 4 personal/age-65+/blind/dependent exemption allowances (`$2,850` / `$1,000`, dependent
//!   base-income test, and `$250,000` / `$500,000` AGI statutory cliff)
//! - Flat 4.95% tax on Illinois net income (`Line 12`)
//! - Use tax (`Line 21`: `"none"`, `"table"`, `"worksheet"`, ST-44 cap guard)
//! - Illinois W-2 / 1099 / W-2G withholding (`Box 15 == "IL"`), estimated payments, and
//!   overpayment / refund / credit-forward / amount owed
//! - Explicit `Unsupported` scope gates for non-full-year residency (`Schedule NR`), Schedule CR,
//!   Schedule ICR, Schedule IL-E/EITC Steps 3-5, Form IL-2210, and `il.unsupported.*`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Illinois TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/il.toml");

const IL1040_CITE: &str = "ildor.il1040.2025; ildor.il1040i.2025 pp.1, 4, 6-15";
const SCHM_CITE: &str = "ildor.schm.2025; ildor.schmi.2025 pp.1-4";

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
pub struct UseTaxTableRow {
    pub max_agi: Money,
    pub tax: Money,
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
    pub table: Vec<UseTaxTableRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub note: String,
    pub min_refund: Money,
    pub min_payment: Money,
}

/// Verified TY2025 Illinois tax parameters from `params/il.toml`.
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
        "Federal Form 1040 Line 11a (or 11b fallback)",
        "ildor.il1040.2025 Line 1; ildor.il1040i.2025 p.7",
        &["us.f1040.l11a", "us.f1040.l11b"],
        |ctx| {
            let agi = if !ctx.get("us.f1040.l11a").is_absent() {
                ctx.get_money("us.f1040.l11a")
            } else {
                ctx.get_money("us.f1040.l11b")
            };
            agi.round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l2",
        "Federally tax-exempt interest and dividend income",
        "Federal Form 1040 Line 2a federally tax-exempt interest",
        "ildor.il1040.2025 Line 2; ildor.il1040i.2025 p.7",
        &["us.f1040.l2a"],
        |ctx| ctx.get_money("us.f1040.l2a").non_negative().round_dollars(),
    )?;

    reg_money(
        g,
        "il.il1040.l3",
        "Other additions (Schedule M)",
        "Additions transferred from Schedule M Line 12",
        "ildor.il1040.2025 Line 3",
        &["il.schm.l12"],
        |ctx| ctx.get_money("il.schm.l12"),
    )?;

    reg_money(
        g,
        "il.il1040.l4",
        "Total income",
        "Form IL-1040 Line 1 + Line 2 + Line 3",
        "ildor.il1040.2025 Line 4",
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
        "ildor.il1040.2025 Line 6; ildor.il1040i.2025 p.7",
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
        "ildor.il1040.2025 Line 7",
        &["il.schm.l42"],
        |ctx| ctx.get_money("il.schm.l42"),
    )?;

    reg_money(
        g,
        "il.il1040.l8",
        "Total subtractions",
        "Form IL-1040 Line 5 + Line 6 + Line 7",
        "ildor.il1040.2025 Line 8",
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
        "ildor.il1040.2025 Line 9; ildor.il1040i.2025 p.7",
        &["il.il1040.l4", "il.il1040.l8"],
        |ctx| {
            (ctx.get_money("il.il1040.l4") - ctx.get_money("il.il1040.l8"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.schile.s2.l1",
        "Dependent exemption allowance",
        "Schedule IL-E/EITC Step 2 Line 1 ($2,850 per dependent, $0 above AGI cliff)",
        "ildor.schile.2025 Step 2 Line 1; ildor.schilei.2025 p.2",
        &["us.dependents.count", "us.filing_status", "il.il1040.l1"],
        |ctx| {
            if over_exemption_agi_limit(ctx) {
                return Money::ZERO;
            }
            let count = ctx.get_integer("us.dependents.count").max(0);
            mul_money_i64(Params::load().exemptions.dependent_allowance, count).round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l10a",
        "Personal exemption (yourself and spouse)",
        "$2,850 per qualifying filer ($0 above $250k / $500k MFJ AGI cliff; dependent base-income test)",
        "ildor.il1040.2025 Line 10a; ildor.il1040i.2025 p.8",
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
        "$1,000 per qualifying spouse born before 1961-01-02 ($0 above AGI cliff)",
        "ildor.il1040.2025 Line 10b; ildor.il1040i.2025 p.8",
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
        "ildor.il1040.2025 Line 10c; ildor.il1040i.2025 p.8",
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
        "ildor.il1040.2025 Line 10d; ildor.il1040i.2025 p.8",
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
        "ildor.il1040.2025 Line 10; ildor.il1040i.2025 p.8",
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
        "max(0, Line 9 - Line 10)",
        "ildor.il1040.2025 Line 11; ildor.il1040i.2025 p.8",
        &["il.il1040.l9", "il.il1040.l10"],
        |ctx| {
            (ctx.get_money("il.il1040.l9") - ctx.get_money("il.il1040.l10"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "il.il1040.l12",
        "Tax amount",
        "4.95% of Illinois net income (Line 11), rounded to whole dollars",
        "ildor.il1040.2025 Line 12; ildor.il1040i.2025 pp.1, 4",
        &["il.il1040.l11"],
        |ctx| {
            eval_flat_tax(ctx.get_money("il.il1040.l11"), Params::load().tax.rate).round_dollars()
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
        "ildor.il1040.2025 Line 14",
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
        "$0 in Tier 1 (Unsupported diagnostic emitted by il.scope when claimed)",
        "ildor.il1040.2025 Line 15",
        &["il.other_state_credit_claimed"],
        |_ctx| Money::ZERO,
    )?;

    reg_money(
        g,
        "il.il1040.l16",
        "Credits from Schedule ICR",
        "$0 in Tier 1 (Unsupported diagnostic emitted by il.scope when claimed)",
        "ildor.il1040.2025 Line 16; ildor.schicr.2025",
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
        "ildor.il1040.2025 Line 18",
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
        "ildor.il1040.2025 Line 19",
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
        "Illinois use tax from UT Table, UT Worksheet, or $0 when none",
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
            let agi = ctx.get_money("il.il1040.l1").non_negative();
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
                    if let Some(row) = p.table.iter().find(|r| agi <= r.max_agi) {
                        row.tax
                    } else {
                        agi.mul_rate(p.agi_table_rate_above_100k).round_dollars()
                    }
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
        "ildor.il1040.2025 Line 23",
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

fn register_il1040_steps_8_to_11_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    reg_money(
        g,
        "il.il1040.l24",
        "Total tax carried forward",
        "Form IL-1040 Line 23 carried forward",
        "ildor.il1040.2025 p.2 Line 24",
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
        "ildor.il1040.2025 p.2 Line 25; ildor.schwit.2025 Line 11",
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
        "2025 IL-1040-ES / IL-505-I payments plus 2024 overpayment applied",
        "ildor.il1040.2025 p.2 Line 26; ildor.il1040i.2025 p.12",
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

    let eitc_cite = "ildor.il1040.2025 p.2 Line 29; ildor.schile.2025 Step 4";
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
        "ildor.il1040.2025 p.2 Line 30; ildor.schile.2025 Step 5",
        &["il.eitc.claimed"],
        |_ctx| Money::ZERO,
    )?;

    reg_money(
        g,
        "il.il1040.l31",
        "Total payments and refundable credit",
        "Sum of Form IL-1040 Lines 25 through 30",
        "ildor.il1040.2025 p.2 Line 31",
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
        "ildor.il1040.2025 p.2 Line 32",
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
        "ildor.il1040.2025 p.2 Line 33",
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
        "ildor.il1040.2025 p.2 Line 35; ildor.il1040i.2025 p.13",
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
        "ildor.il1040.2025 p.2 Line 36",
        &["il.il1040.l34", "il.il1040.l35"],
        |ctx| (ctx.get_money("il.il1040.l34") + ctx.get_money("il.il1040.l35")).round_dollars(),
    )?;

    reg_money(
        g,
        "il.il1040.l37",
        "Overpayment",
        "max(0, Line 32 - Line 36)",
        "ildor.il1040.2025 p.2 Line 37",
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
        "ildor.il1040.2025 p.2 Line 40; ildor.il1040i.2025 p.14",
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
        "ildor.il1040.2025 p.2 Line 38; ildor.il1040i.2025 p.14",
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
        "ildor.il1040.2025 p.2 Line 41; ildor.il1040i.2025 p.15",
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

    // Derived PDF checkbox indicators for Form IL-1040 (Steps 1, 4, and 11).
    let cb_cite = "ildor.il1040.2025 Steps 1, 4, 11; ildor.il1040i.2025 pp.6, 8, 14";
    for (id, label, status) in [
        (
            "il.il1040.l0.filing.single",
            "Filing status: Single",
            FilingStatus::Single,
        ),
        (
            "il.il1040.l0.filing.mfj",
            "Filing status: Married filing jointly",
            FilingStatus::Mfj,
        ),
        (
            "il.il1040.l0.filing.mfs",
            "Filing status: Married filing separately",
            FilingStatus::Mfs,
        ),
        (
            "il.il1040.l0.filing.qss",
            "Filing status: Widowed (Qualifying surviving spouse)",
            FilingStatus::Qss,
        ),
        (
            "il.il1040.l0.filing.hoh",
            "Filing status: Head of household",
            FilingStatus::Hoh,
        ),
    ] {
        reg_node(
            g,
            id,
            label,
            "Form IL-1040 Step 1 Line B filing status checkbox",
            cb_cite,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    reg_node(
        g,
        "il.il1040.l0.dependent.taxpayer",
        "Taxpayer can be claimed as a dependent",
        "Form IL-1040 Step 1 Line C You checkbox",
        cb_cite,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;
    reg_node(
        g,
        "il.il1040.l0.dependent.spouse",
        "Spouse can be claimed as a dependent",
        "Form IL-1040 Step 1 Line C Spouse checkbox",
        cb_cite,
        &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
            )
        },
    )?;
    reg_node(
        g,
        "il.il1040.l0.nonresident",
        "Illinois nonresident checkbox",
        "Form IL-1040 Step 1 Line D Nonresident checkbox",
        cb_cite,
        &["il.residency"],
        |ctx| Value::Bool(ctx.get_str("il.residency") == Some("nonresident")),
    )?;
    reg_node(
        g,
        "il.il1040.l0.part_year",
        "Illinois part-year resident checkbox",
        "Form IL-1040 Step 1 Line D Part-year resident checkbox",
        cb_cite,
        &["il.residency"],
        |ctx| {
            Value::Bool(matches!(
                ctx.get_str("il.residency"),
                Some("part_year" | "part_year_resident")
            ))
        },
    )?;
    reg_node(
        g,
        "il.il1040.l10b.you",
        "Taxpayer age 65 or older checkbox",
        "Form IL-1040 Step 4 Line 10b You checkbox",
        cb_cite,
        &["us.taxpayer.dob", "us.taxpayer.date_of_death"],
        |ctx| Value::Bool(reached_age_65(ctx, "taxpayer")),
    )?;
    reg_node(
        g,
        "il.il1040.l10b.spouse",
        "Spouse age 65 or older checkbox",
        "Form IL-1040 Step 4 Line 10b Spouse checkbox",
        cb_cite,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.spouse.date_of_death",
        ],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj && reached_age_65(ctx, "spouse"),
            )
        },
    )?;
    reg_node(
        g,
        "il.il1040.l10c.you",
        "Taxpayer legally blind checkbox",
        "Form IL-1040 Step 4 Line 10c You checkbox",
        cb_cite,
        &["us.taxpayer.is_blind"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.is_blind")),
    )?;
    reg_node(
        g,
        "il.il1040.l10c.spouse",
        "Spouse legally blind checkbox",
        "Form IL-1040 Step 4 Line 10c Spouse checkbox",
        cb_cite,
        &["us.filing_status", "us.spouse.is_blind"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.is_blind"),
            )
        },
    )?;
    reg_node(
        g,
        "il.il1040.l39b.paper_check",
        "Refund by paper check checkbox",
        "Form IL-1040 Step 11 Line 39b paper check checkbox when Line 38 refund > $0",
        cb_cite,
        &["il.il1040.l38"],
        |ctx| Value::Bool(ctx.get_money("il.il1040.l38") > Money::ZERO),
    )?;

    reg_node(
        g,
        "il.scope",
        "Illinois Tier 1 full-year resident scope gate",
        "Enforces full_year_resident Form IL-1040 scope and rejects Schedule CR, Schedule ICR, Schedule IL-E/EITC Steps 3-5, and il.unsupported.* flags",
        IL1040_CITE,
        &[
            "il.residency",
            "il.other_state_credit_claimed",
            "il.schicr.claimed",
            "il.eitc.claimed",
            "il.unsupported.*",
        ],
        |ctx| {
            let mut in_scope = true;
            if ctx.get_str("il.residency") != Some("full_year_resident") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois Form IL-1040 Tier 1 supports full-year residents only; Schedule NR part-year/nonresident apportionment is outside Tier 1 scope",
                    vec!["il.residency".into()],
                    Some("ildor.il1040.2025 Step 1 Line D; ildor.il1040i.2025 pp.3, 6".into()),
                );
            }
            if ctx.get_bool("il.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois Schedule CR credit for tax paid to other states (IL-1040 Line 15) is outside Tier 1 scope",
                    vec!["il.other_state_credit_claimed".into()],
                    Some("ildor.il1040.2025 Line 15; ildor.il1040i.2025 p.9".into()),
                );
            }
            if ctx.get_bool("il.schicr.claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois Schedule ICR property tax / K-12 education / volunteer emergency worker credits (IL-1040 Line 16) are outside Tier 1 scope",
                    vec!["il.schicr.claimed".into()],
                    Some("ildor.schicr.2025; ildor.il1040.2025 Line 16".into()),
                );
            }
            if ctx.get_bool("il.eitc.claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Illinois EITC and Child Tax Credit (Schedule IL-E/EITC Steps 3-5, IL-1040 Lines 29-30) are outside Tier 1 scope",
                    vec!["il.eitc.claimed".into()],
                    Some("ildor.schile.2025 Steps 3-5; ildor.il1040.2025 Lines 29-30".into()),
                );
            }
            for (key, val) in ctx.query("il.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Illinois Tier 1 scope"),
                        vec![key.to_string()],
                        Some(SCHM_CITE.into()),
                    );
                }
            }
            Value::Bool(in_scope)
        },
    )?;

    Ok(())
}

/// Illinois TY2025 [`StateModule`] (`StateTaxRegime::Flat`).
#[derive(Debug, Clone, Default)]
pub struct Illinois2025;

impl StateModule for Illinois2025 {
    fn state_code(&self) -> &str {
        "il"
    }

    fn display_name(&self) -> &str {
        "Illinois"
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
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let _ = Params::load();
        graph.register_batch(|g| {
            register_schedule_m_and_schile(g)?;
            register_il1040_steps_2_to_7(g)?;
            register_il1040_steps_8_to_11_and_summary(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "il", "Illinois", IL1040_CITE, false);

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
            .with_citation("ildor.schicr.2025"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.eitc.claimed",
                QuestionKind::Bool,
                "il",
                "Claiming Illinois EITC or Child Tax Credit (Schedule IL-E/EITC Steps 3-5)",
            )
            .with_citation("ildor.schile.2025"),
        );

        registry.register_question(
            QuestionDef::new(
                "il.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "il",
                "Illinois overpayment credited forward to 2026 estimated tax",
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

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "il1040" | "il.il1040" => Some(true),
            "schm" | "il.schm" => {
                Some(m("il.schm.l12") > Money::ZERO || m("il.schm.l42") > Money::ZERO)
            }
            "schile" | "il.schile" => Some(m("il.schile.s2.l1") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // ildor.il1040i.2025 pp.1, 16: Form IL-1040 mailing addresses (payment vs. no payment enclosed).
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
                "Attach Schedule IL-WIT and all Form(s) W-2, W-2G, and 1099 showing Illinois income tax withheld.".into(),
                "Attach Schedule M and Schedule IL-E/EITC if applicable.".into(),
                "Sign and date Form IL-1040 page 2 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }
}

/// Builds the Illinois TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Illinois2025)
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
        m.register_rules(&mut graph).expect("il register_rules");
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
            let expected_money: Money = expected_str
                .parse()
                .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
            assert_eq!(
                graph.get_value(line_id).as_money(),
                Some(expected_money),
                "line {line_id} mismatch in {}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax.rate, Rate::percent("4.95").unwrap());
        assert_eq!(p.exemptions.personal_allowance, Money::from_dollars(2_850));
        assert_eq!(p.exemptions.dependent_allowance, Money::from_dollars(2_850));
        assert_eq!(p.exemptions.age_65_plus, Money::from_dollars(1_000));
        assert_eq!(p.exemptions.blind, Money::from_dollars(1_000));
        assert_eq!(p.exemptions.agi_limit_other, Money::from_dollars(250_000));
        assert_eq!(p.exemptions.agi_limit_mfj, Money::from_dollars(500_000));

        let bad = PARAMS_TOML.replace("personal_allowance", "personal_allow");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_exclusion() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-senior-retirement-exclusion.toml"
        ));
        // Note: the upstream fixture omits `us.ira.taxpayer.prior_basis` and
        // `us.ira.taxpayer.year_end_value`, causing `t4a-fed-2025` (Form 8606) to emit a single
        // federal Error diagnostic. Assert no other diagnostics exist and all 18 lines match.
        let non_ira_basis: Vec<_> = diags
            .iter()
            .filter(|d| !d.ids.iter().any(|id| id == "us.ira.taxpayer.prior_basis"))
            .collect();
        assert!(
            non_ira_basis.is_empty(),
            "unexpected diagnostics beyond federal IRA basis prompt: {non_ira_basis:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_exclusion_with_ira_basis_confirmed() {
        let mut scenario = Scenario::from_toml_str(include_str!(
            "../../../fixtures/states/2025/il/il-senior-retirement-exclusion.toml"
        ))
        .expect("valid fixture");
        scenario.facts.insert(
            "us.ira.taxpayer.prior_basis".into(),
            toml::Value::String("0.00".into()),
        );
        scenario.facts.insert(
            "us.ira.taxpayer.year_end_value".into(),
            toml::Value::String("0.00".into()),
        );
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("il register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let diags = graph.get_diagnostics();
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn use_tax_table_worksheet_and_scope_gates() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("il.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(45_000)));
        g.set_value("il.use_tax.method", Value::Enum("table".into()));
        assert_eq!(
            g.get_value("il.il1040.l21").as_money(),
            Some(Money::from_dollars(23))
        );

        g.set_value("il.use_tax.method", Value::Enum("worksheet".into()));
        g.set_value("il.use_tax.amount", Value::Money(Money::from_dollars(601)));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "il.il1040.l21"))
        );
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_agi_exemption_cliff() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-high-agi-exemption-cliff.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/il/il-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["il.residency".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
