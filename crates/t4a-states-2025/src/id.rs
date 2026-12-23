//! Idaho tax year 2025 module (`id` — Form 40 & Form 39R, full-year resident Tier 1).
//!
//! Implements the verified TY2025 Idaho resident income tax rules from
//! `research/specs/2025/id/resident.md` and `crates/t4a-states-2025/params/id.toml`:
//! - Federal AGI (`us.f1040.l11b`) starting point
//! - Form 39R Part A/B primary resident additions and subtractions (U.S. government interest,
//!   state income tax refund, Social Security / RRB)
//! - Idaho standard deduction (including age 65+ / blind / dependent limitation) vs. itemized
//!   deductions (subtracting Schedule A state/local income or sales tax)
//! - Form 40 Line 18 conformity to QBI (`us.f1040.l13a`) and Schedule 1-A (`us.f1040.l13b`)
//! - Flat 5.3% tax above filing-status zero-tax bracket threshold (`$4,811` / `$9,622`)
//! - Idaho Child Tax Credit (`$205` per qualifying child age 16 or under)
//! - Permanent Building Fund (`$10` for required filers unless blind or public assistance)
//! - Food Tax Credit (`$155` per eligible full-year resident, or prorated by qualified months)
//! - Idaho W-2 / 1099 / W-2G withholding (`Box 15 == "ID"`) and estimated payments
//! - Explicit `Unsupported` scope gates for non-full-year residency and out-of-scope forms/credits.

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

/// The Idaho TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/id.toml");

const F40_CITE: &str = "idstc.f40.2025; idstc.i40.2025 pp.2-13";
const F39R_CITE: &str = "idstc.f39r.2025; idstc.i40.2025 pp.27-32";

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
pub struct ByStatus<T> {
    pub single: T,
    pub mfj: T,
    pub mfs: T,
    pub hoh: T,
    pub qss: T,
}

impl<T> ByStatus<T> {
    fn get(&self, status: FilingStatus) -> &T {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub zero_bracket_threshold: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub over: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
    pub additional_unmarried: Money,
    pub additional_married: Money,
    pub aged_born_before: String,
    pub dependent_min: Money,
    pub dependent_earned_threshold: Money,
    pub dependent_earned_add: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionParams {
    pub source: String,
    pub note: String,
    pub salt_cap_trigger: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_child: Money,
    pub max_age_dec31: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermanentBuildingFundParams {
    pub source: String,
    pub note: String,
    pub tax: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirementsParams {
    pub source: String,
    pub note: String,
    pub single_under_65: Money,
    pub single_65_plus: Money,
    pub hoh_under_65: Money,
    pub hoh_65_plus: Money,
    pub mfj_under_65: Money,
    pub mfj_one_65_plus: Money,
    pub mfj_both_65_plus: Money,
    pub qss_under_65: Money,
    pub qss_65_plus: Money,
    pub mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoodTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_person: Money,
    pub per_month: Money,
    pub receipts_max_per_person: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeForAgedOrDisabledParams {
    pub source: String,
    pub note: String,
    pub credit_per_person: Money,
    pub credit_max: Money,
    pub credit_per_month: Money,
    pub deduction_per_person: Money,
    pub deduction_max_count: i64,
    pub deduction_per_month: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementDeductionParams {
    pub source: String,
    pub note: String,
    pub max_single: Money,
    pub max_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavingsAccountsParams {
    pub source: String,
    pub msa_limit_single: Money,
    pub msa_limit_mfj: Money,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
    pub first_time_home_limit_single: Money,
    pub first_time_home_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsDeductionParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub note: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2025 Idaho tax parameters from `params/id.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax: TaxParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deduction: ItemizedDeductionParams,
    pub child_tax_credit: ChildTaxCreditParams,
    pub permanent_building_fund: PermanentBuildingFundParams,
    pub filing_requirements: FilingRequirementsParams,
    pub food_tax_credit: FoodTaxCreditParams,
    pub home_for_aged_or_disabled: HomeForAgedOrDisabledParams,
    pub retirement_deduction: RetirementDeductionParams,
    pub savings_accounts: SavingsAccountsParams,
    pub use_tax: UseTaxParams,
    pub capital_gains_deduction: CapitalGainsDeductionParams,
    pub payment_thresholds: PaymentThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/id.toml"))
    }
}

// `Session::set_fact` coerces `id.*` facts to `Value::Text` so leading zeroes on SSNs/ZIPs
// are preserved, whereas TOML fixtures parse typed Money/Bool/Integer values. These helpers
// read both representations uniformly.
fn read_id_money(ctx: &EvalContext, id: &str) -> Money {
    let val = ctx.get(id);
    if let Some(m) = val.as_money() {
        m
    } else if let Some(i) = val.as_integer() {
        Money::from_dollars(i)
    } else if let Some(s) = val.as_str() {
        s.trim().parse::<Money>().unwrap_or(Money::ZERO)
    } else {
        Money::ZERO
    }
}

fn read_id_bool(ctx: &EvalContext, id: &str) -> bool {
    let val = ctx.get(id);
    if let Some(b) = val.as_bool() {
        b
    } else if let Some(s) = val.as_str() {
        s.trim().eq_ignore_ascii_case("true")
    } else {
        false
    }
}

fn read_id_integer(ctx: &EvalContext, id: &str) -> i64 {
    let val = ctx.get(id);
    if let Some(i) = val.as_integer() {
        i
    } else if let Some(s) = val.as_str() {
        s.trim().parse::<i64>().unwrap_or(0)
    } else {
        0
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
        .standard_deduction
        .aged_born_before
        .parse()
        .expect("valid aged_born_before date in params/id.toml");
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

fn register_form_39r(g: &mut Graph) -> Result<(), GraphError> {
    let cite_a1 = "idstc.f39r.2025 Part A Line 1; idstc.i40.2025 p.27";
    reg_money(
        g,
        "id.f39r.a.l1",
        "Federal NOL deduction",
        "Federal net operating loss addback ($0 in Tier 1; Unsupported if non-zero)",
        cite_a1,
        &["us.sch1.l8a"],
        move |ctx| {
            let nol = ctx.get_money("us.sch1.l8a");
            if !nol.is_zero() {
                ctx.emit_unsupported(
                    "Idaho Form 39R Part A Line 1 federal NOL addback is outside Tier 1 scope",
                    vec!["id.f39r.a.l1".into()],
                    Some(cite_a1.into()),
                );
            }
            Money::ZERO
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.a.l2",
        "Non-Idaho capital loss carryover",
        "id.f39r.a.l2.input",
        "Non-Idaho capital loss carryover addition (Form 39R Part A Line 2) is outside Tier 1 scope",
        "idstc.f39r.2025 Part A Line 2; idstc.i40.2025 p.27",
    )?;

    reg_money(
        g,
        "id.f39r.a.l3",
        "Non-Idaho state and local bond interest",
        "Interest and dividends from non-Idaho state and municipal obligations",
        "idstc.f39r.2025 Part A Line 3; idstc.i40.2025 p.28",
        &["id.f39r.a.l3.input"],
        |ctx| {
            read_id_money(ctx, "id.f39r.a.l3.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.a.l4",
        "Nonqualified IDeal withdrawal",
        "id.f39r.a.l4.input",
        "Nonqualified IDeal 529 withdrawal addition (Form 39R Part A Line 4) is outside Tier 1 scope",
        "idstc.f39r.2025 Part A Line 4; idstc.i40.2025 p.28",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.a.l5",
        "Bonus depreciation addition",
        "id.f39r.a.l5.input",
        "Idaho bonus depreciation addition (Form 39R Part A Line 5) is outside Tier 1 scope",
        "idstc.f39r.2025 Part A Line 5; idstc.i40.2025 p.28",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.a.l6",
        "Other additions",
        "id.f39r.a.l6.input",
        "Other Form 39R Part A Line 6 additions are outside Tier 1 scope",
        "idstc.f39r.2025 Part A Line 6; idstc.i40.2025 pp.28-29",
    )?;

    reg_money(
        g,
        "id.f39r.a.l7",
        "Total additions",
        "Sum of Form 39R Part A Lines 1 through 6",
        "idstc.f39r.2025 Part A Line 7",
        &[
            "id.f39r.a.l1",
            "id.f39r.a.l2",
            "id.f39r.a.l3",
            "id.f39r.a.l4",
            "id.f39r.a.l5",
            "id.f39r.a.l6",
        ],
        |ctx| {
            (ctx.get_money("id.f39r.a.l1")
                + ctx.get_money("id.f39r.a.l2")
                + ctx.get_money("id.f39r.a.l3")
                + ctx.get_money("id.f39r.a.l4")
                + ctx.get_money("id.f39r.a.l5")
                + ctx.get_money("id.f39r.a.l6"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f39r.b.l2",
        "State income tax refund",
        "Taxable state/local income tax refund included in federal AGI (Schedule 1 Line 1)",
        "idstc.f39r.2025 Part B Line 2; idstc.i40.2025 p.29",
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    reg_money(
        g,
        "id.f39r.b.l3",
        "Interest from U.S. government obligations",
        "U.S. Savings Bond and Treasury obligation interest minus any non-exempt portion",
        "idstc.f39r.2025 Part B Line 3; idstc.i40.2025 p.29",
        &[
            "us.1099-int.*.box3",
            "us.1099-oid.*.box8",
            "id.f39r.b.l3.excluded",
        ],
        |ctx| {
            let gross = ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8");
            let excluded = read_id_money(ctx, "id.f39r.b.l3.excluded").non_negative();
            (gross - excluded).non_negative().round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f39r.b.l7",
        "Social Security and railroad benefits",
        "Federally taxable Social Security and equivalent railroad retirement benefits (Form 1040 Line 6b)",
        "idstc.f39r.2025 Part B Line 7; idstc.i40.2025 pp.30-31",
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.b.l8f",
        "Retirement benefits deduction",
        "id.f39r.b.l8f.claimed",
        "Idaho Form 39R Part B Line 8 qualifying military/CSRS/FRF/police retirement deduction is outside Tier 1 scope",
        "idstc.f39r.2025 Part B Lines 8a-8f; idstc.i40.2025 pp.31-32",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f39r.b.l10",
        "Idaho capital gains deduction",
        "id.f39r.b.l10.claimed",
        "Idaho capital gains deduction (Form CG / Form 39R Part B Line 10) is outside Tier 1 scope",
        "idstc.f39r.2025 Part B Line 10; idstc.i40.2025 p.32; idstc.cg.2025",
    )?;

    reg_money(
        g,
        "id.f39r.b.l24",
        "Total subtractions",
        "Sum of Form 39R Part B subtractions",
        "idstc.f39r.2025 Part B Line 24",
        &[
            "id.f39r.b.l2",
            "id.f39r.b.l3",
            "id.f39r.b.l7",
            "id.f39r.b.l8f",
            "id.f39r.b.l10",
        ],
        |ctx| {
            (ctx.get_money("id.f39r.b.l2")
                + ctx.get_money("id.f39r.b.l3")
                + ctx.get_money("id.f39r.b.l7")
                + ctx.get_money("id.f39r.b.l8f")
                + ctx.get_money("id.f39r.b.l10"))
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_form_40_page1(g: &mut Graph) -> Result<(), GraphError> {
    for (suffix, status, label) in [
        ("single", FilingStatus::Single, "Single"),
        ("mfj", FilingStatus::Mfj, "Married filing jointly"),
        ("mfs", FilingStatus::Mfs, "Married filing separately"),
        ("hoh", FilingStatus::Hoh, "Head of household"),
        (
            "qss",
            FilingStatus::Qss,
            "Qualifying surviving spouse with qualifying dependents",
        ),
    ] {
        reg_node(
            g,
            &format!("id.f40.l0.filing.{suffix}"),
            &format!("Form 40 filing status checkbox: {label}"),
            "Matches federal filing status",
            "idstc.f40.2025 p.1 Filing Status; idstc.i40.2025 p.7",
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    reg_node(
        g,
        "id.f40.l6a",
        "Household: Yourself",
        "1 unless taxpayer can be claimed as a dependent on another return",
        "idstc.f40.2025 p.1 Line 6a; idstc.i40.2025 p.7",
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |ctx| {
            Value::Integer(if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                0
            } else {
                1
            })
        },
    )?;

    reg_node(
        g,
        "id.f40.l6b",
        "Household: Spouse",
        "1 if MFJ and spouse cannot be claimed as a dependent on another return",
        "idstc.f40.2025 p.1 Line 6b; idstc.i40.2025 p.7",
        &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
        |ctx| {
            let joint = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            Value::Integer(
                if joint && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent") {
                    1
                } else {
                    0
                },
            )
        },
    )?;

    reg_node(
        g,
        "id.f40.l6c",
        "Household: Dependents",
        "Total qualifying dependents claimed on federal return",
        "idstc.f40.2025 p.1 Line 6c; idstc.i40.2025 p.7",
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;

    reg_node(
        g,
        "id.f40.l6d",
        "Household: Total",
        "Sum of Form 40 Lines 6a, 6b, and 6c",
        "idstc.f40.2025 p.1 Line 6d; idstc.i40.2025 p.7",
        &["id.f40.l6a", "id.f40.l6b", "id.f40.l6c"],
        |ctx| {
            Value::Integer(
                ctx.get_integer("id.f40.l6a")
                    + ctx.get_integer("id.f40.l6b")
                    + ctx.get_integer("id.f40.l6c"),
            )
        },
    )?;

    reg_money(
        g,
        "id.f40.l7",
        "Federal adjusted gross income",
        "Federal Form 1040 Line 11b (or 11a fallback)",
        "idstc.f40.2025 p.1 Line 7; idstc.i40.2025 p.7",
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
        "id.f40.l8",
        "Additions from Form 39R",
        "Total additions transferred from Form 39R Part A Line 7",
        "idstc.f40.2025 p.1 Line 8",
        &["id.f39r.a.l7"],
        |ctx| ctx.get_money("id.f39r.a.l7"),
    )?;

    reg_money(
        g,
        "id.f40.l9",
        "Total",
        "Form 40 Line 7 plus Line 8",
        "idstc.f40.2025 p.1 Line 9",
        &["id.f40.l7", "id.f40.l8"],
        |ctx| (ctx.get_money("id.f40.l7") + ctx.get_money("id.f40.l8")).round_dollars(),
    )?;

    reg_money(
        g,
        "id.f40.l10",
        "Subtractions from Form 39R",
        "Total subtractions transferred from Form 39R Part B Line 24",
        "idstc.f40.2025 p.1 Line 10",
        &["id.f39r.b.l24"],
        |ctx| ctx.get_money("id.f39r.b.l24"),
    )?;

    let nol_cite = "idstc.f40.2025 p.1 Line 11; idstc.i40.2025 p.7";
    reg_money(
        g,
        "id.f40.l11",
        "Total Adjusted Income",
        "Form 40 Line 9 minus Line 10 (Form 56 NOL unsupported if negative)",
        nol_cite,
        &["id.f40.l9", "id.f40.l10"],
        move |ctx| {
            let diff = ctx.get_money("id.f40.l9") - ctx.get_money("id.f40.l10");
            if diff.is_negative() {
                ctx.emit_unsupported(
                    "Negative Idaho Total Adjusted Income (Form 56 NOL) is outside Tier 1 scope",
                    vec!["id.f40.l11".into()],
                    Some(nol_cite.into()),
                );
                Money::ZERO
            } else {
                diff.round_dollars()
            }
        },
    )?;

    Ok(())
}

fn register_form_40_page2(g: &mut Graph) -> Result<(), GraphError> {
    reg_node(
        g,
        "id.f40.l12a.taxpayer",
        "Age 65 or older: Yourself",
        "Taxpayer born before 1961-01-02 (adjusted for date of death)",
        "idstc.f40.2025 p.2 Line 12a; idstc.i40.2025 p.8",
        &["us.taxpayer.dob", "us.taxpayer.date_of_death"],
        |ctx| Value::Bool(reached_age_65(ctx, "taxpayer")),
    )?;

    reg_node(
        g,
        "id.f40.l12a.spouse",
        "Age 65 or older: Spouse",
        "MFJ spouse born before 1961-01-02 (adjusted for date of death)",
        "idstc.f40.2025 p.2 Line 12a; idstc.i40.2025 p.8",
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
        "id.f40.l12b.taxpayer",
        "Blind: Yourself",
        "Taxpayer legally blind at end of 2025",
        "idstc.f40.2025 p.2 Line 12b; idstc.i40.2025 p.8",
        &["us.taxpayer.is_blind"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.is_blind")),
    )?;

    reg_node(
        g,
        "id.f40.l12b.spouse",
        "Blind: Spouse",
        "MFJ spouse legally blind at end of 2025",
        "idstc.f40.2025 p.2 Line 12b; idstc.i40.2025 p.8",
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
        "id.f40.l12c",
        "Claimed dependent",
        "Someone else can claim taxpayer as a dependent",
        "idstc.f40.2025 p.2 Line 12c; idstc.i40.2025 p.8",
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;

    reg_money(
        g,
        "id.f40.l13",
        "Itemized deductions",
        "Federal Schedule A Line 17 when itemizing on federal return",
        "idstc.f40.2025 p.2 Line 13; idstc.i40.2025 p.8",
        &["us.f1040.itemizes", "us.scha.l17"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                ctx.get_money("us.scha.l17").non_negative().round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    reg_money(
        g,
        "id.f40.l14",
        "State/local income or sales taxes on Sch. A",
        "State/local income or sales tax component of federal Schedule A SALT deduction",
        "idstc.f40.2025 p.2 Line 14; idstc.i40.2025 p.8",
        &[
            "us.f1040.itemizes",
            "us.filing_status",
            "us.scha.l5a",
            "us.scha.l5b",
            "us.scha.l5c",
            "us.scha.l5d",
            "us.scha.l5e",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let trigger = *Params::load()
                .itemized_deduction
                .salt_cap_trigger
                .get(status);
            let total_salt = ctx.get_money("us.scha.l5d");
            let addback = if total_salt <= trigger {
                ctx.get_money("us.scha.l5a")
            } else {
                (ctx.get_money("us.scha.l5e")
                    - ctx.get_money("us.scha.l5b")
                    - ctx.get_money("us.scha.l5c"))
                .non_negative()
            };
            addback.non_negative().round_dollars()
        },
    )?;

    let ftc_cite = "idstc.f40.2025 p.2 Line 15; idstc.i40.2025 p.8";
    reg_money(
        g,
        "id.f40.l15",
        "Idaho itemized deductions",
        "max(0, Line 13 - Line 14) when itemizing",
        ftc_cite,
        &[
            "us.f1040.itemizes",
            "id.f40.l13",
            "id.f40.l14",
            "us.f1040.l20",
        ],
        move |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            if ctx.get_money("us.f1040.l20") > Money::ZERO {
                ctx.emit_unsupported(
                    "Idaho foreign tax credit itemized deduction add-on (Form 40 Line 15 / i40 p.8) is outside Tier 1 scope",
                    vec!["us.f1040.l20".into()],
                    Some(ftc_cite.into()),
                );
            }
            (ctx.get_money("id.f40.l13") - ctx.get_money("id.f40.l14"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l16",
        "Idaho standard deduction",
        "Idaho Standard Deduction Worksheet (IRC Jan 1, 2026 conformity)",
        "idstc.f40.2025 p.2 Line 16; idstc.i40.2025 pp.8-9",
        &[
            "us.filing_status",
            "us.taxpayer.is_dual_status",
            "us.spouse.itemizes_separate",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.f1040.l1z",
            "id.f40.l12a.taxpayer",
            "id.f40.l12a.spouse",
            "id.f40.l12b.taxpayer",
            "id.f40.l12b.spouse",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if ctx.get_bool("us.taxpayer.is_dual_status")
                || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"))
            {
                return Money::ZERO;
            }
            let p = &Params::load().standard_deduction;
            let basic = *p.basic.get(status);
            let boxes = i64::from(ctx.get_bool("id.f40.l12a.taxpayer"))
                + i64::from(ctx.get_bool("id.f40.l12a.spouse"))
                + i64::from(ctx.get_bool("id.f40.l12b.taxpayer"))
                + i64::from(ctx.get_bool("id.f40.l12b.spouse"));
            let per_box = if matches!(status, FilingStatus::Single | FilingStatus::Hoh) {
                p.additional_unmarried
            } else {
                p.additional_married
            };
            let additional = mul_money_i64(per_box, boxes);

            let is_dependent = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            let base = if is_dependent {
                let earned = ctx.get_money("us.f1040.l1z").non_negative();
                basic.min(p.dependent_min.max(earned + p.dependent_earned_add))
            } else {
                basic
            };
            (base + additional).round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l17",
        "Subtotal after deduction",
        "max(0, Line 11 - larger of Line 15 or Line 16, or Line 15 if mandatory itemizing)",
        "idstc.f40.2025 p.2 Line 17; idstc.i40.2025 p.8",
        &[
            "id.f40.l11",
            "id.f40.l15",
            "id.f40.l16",
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.taxpayer.is_dual_status",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let mandatory_itemize = ctx.get_bool("us.taxpayer.is_dual_status")
                || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"));
            let l15 = ctx.get_money("id.f40.l15");
            let l16 = ctx.get_money("id.f40.l16");
            let deduction = if mandatory_itemize { l15 } else { l15.max(l16) };
            (ctx.get_money("id.f40.l11") - deduction)
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l18",
        "QBI and Federal Schedule 1-A deductions",
        "Federal QBI deduction (1040 Line 13a) plus Schedule 1-A deductions (1040 Line 13b)",
        "idstc.f40.2025 p.2 Line 18; idstc.i40.2025 p.9",
        &["us.f1040.l13a", "us.f1040.l13b"],
        |ctx| {
            (ctx.get_money("us.f1040.l13a") + ctx.get_money("us.f1040.l13b"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l19",
        "Idaho taxable income",
        "max(0, Line 17 - Line 18)",
        "idstc.f40.2025 p.2 Line 19",
        &["id.f40.l17", "id.f40.l18"],
        |ctx| {
            (ctx.get_money("id.f40.l17") - ctx.get_money("id.f40.l18"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_node(
        g,
        "id.f40.filing_required",
        "Idaho resident filing requirement met",
        "True when federal gross income (1040 Line 9) meets or exceeds Idaho resident filing threshold",
        "idstc.i40.2025 pp.4-5 Idaho Resident Filing Requirements",
        &[
            "us.filing_status",
            "us.f1040.l9",
            "id.f40.l12a.taxpayer",
            "id.f40.l12a.spouse",
            "id.f40.l12c",
            "id.f40.l16",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp_65 = ctx.get_bool("id.f40.l12a.taxpayer");
            let sp_65 = ctx.get_bool("id.f40.l12a.spouse");
            let fr = &Params::load().filing_requirements;
            let mut threshold = match status {
                FilingStatus::Single => {
                    if tp_65 {
                        fr.single_65_plus
                    } else {
                        fr.single_under_65
                    }
                }
                FilingStatus::Hoh => {
                    if tp_65 {
                        fr.hoh_65_plus
                    } else {
                        fr.hoh_under_65
                    }
                }
                FilingStatus::Mfj => match (tp_65, sp_65) {
                    (true, true) => fr.mfj_both_65_plus,
                    (true, false) | (false, true) => fr.mfj_one_65_plus,
                    (false, false) => fr.mfj_under_65,
                },
                FilingStatus::Qss => {
                    if tp_65 {
                        fr.qss_65_plus
                    } else {
                        fr.qss_under_65
                    }
                }
                FilingStatus::Mfs => fr.mfs,
            };
            if ctx.get_bool("id.f40.l12c") && status != FilingStatus::Mfs {
                let dep_std = ctx.get_money("id.f40.l16");
                if dep_std > Money::ZERO {
                    threshold = threshold.min(dep_std);
                }
            }
            let gross = ctx.get_money("us.f1040.l9");
            Value::Bool(gross >= threshold)
        },
    )?;

    reg_money(
        g,
        "id.f40.l20",
        "Idaho tax",
        "5.3% of Idaho taxable income above zero-tax bracket threshold ($4,811 / $9,622), or $0 if NRF",
        "idstc.i40.2025 p.9 Form 40 Line 20 Tax Worksheet",
        &["us.filing_status", "id.f40.l19", "id.f40.filing_required"],
        |ctx| {
            if !ctx.get_bool("id.f40.filing_required") {
                return Money::ZERO;
            }
            let p = &Params::load().tax;
            let status = FilingStatus::from_ctx(ctx);
            let threshold = *p.zero_bracket_threshold.get(status);
            let above = (ctx.get_money("id.f40.l19") - threshold).non_negative();
            eval_flat_tax(above, p.rate).round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l21",
        "Credit for tax paid to other states",
        "$0 in Tier 1 (Unsupported diagnostic emitted by id.scope when claimed)",
        "idstc.f40.2025 p.2 Line 21; idstc.i40.2025 p.9",
        &["id.other_state_credit_claimed"],
        |_ctx| Money::ZERO,
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l22",
        "Form 39R Part D credits",
        "id.f39r.d.input",
        "Idaho Form 39R Part D credits (Form 40 Line 22) are outside Tier 1 scope",
        "idstc.f40.2025 p.2 Line 22; idstc.i40.2025 p.9",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l23",
        "Form 44 business credits",
        "id.f44.credits.input",
        "Idaho Form 44 business credits (Form 40 Line 23) are outside Tier 1 scope",
        "idstc.f40.2025 p.2 Line 23",
    )?;

    reg_money(
        g,
        "id.f40.l24",
        "Idaho Child Tax Credit",
        "$205 per qualifying child age 16 or under, limited to remaining Idaho income tax",
        "idstc.f40.2025 p.2 Line 24; idstc.i40.2025 pp.9-10",
        &[
            "us.dependents.ctc_count",
            "id.f40.l20",
            "id.f40.l21",
            "id.f40.l22",
            "id.f40.l23",
        ],
        |ctx| {
            let count = ctx.get_integer("us.dependents.ctc_count").max(0);
            let max_credit = mul_money_i64(Params::load().child_tax_credit.per_child, count);
            let prior_credits = ctx.get_money("id.f40.l21")
                + ctx.get_money("id.f40.l22")
                + ctx.get_money("id.f40.l23");
            let remaining_tax = (ctx.get_money("id.f40.l20") - prior_credits).non_negative();
            max_credit.min(remaining_tax).round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l25",
        "Total Credits",
        "Sum of Form 40 Lines 21 through 24",
        "idstc.f40.2025 p.2 Line 25",
        &["id.f40.l21", "id.f40.l22", "id.f40.l23", "id.f40.l24"],
        |ctx| {
            (ctx.get_money("id.f40.l21")
                + ctx.get_money("id.f40.l22")
                + ctx.get_money("id.f40.l23")
                + ctx.get_money("id.f40.l24"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l26",
        "Tax after credits",
        "max(0, Line 20 - Line 25)",
        "idstc.f40.2025 p.2 Line 26",
        &["id.f40.l20", "id.f40.l25"],
        |ctx| {
            (ctx.get_money("id.f40.l20") - ctx.get_money("id.f40.l25"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l27",
        "Fuels tax due (Form 75)",
        "id.f75.tax.input",
        "Idaho Form 75 fuels tax due (Form 40 Line 27) is outside Tier 1 scope",
        "idstc.f40.2025 p.2 Line 27; idstc.i40.2025 p.10",
    )?;

    reg_money(
        g,
        "id.f40.l28",
        "Sales/use tax due",
        "Idaho 6% sales/use tax due on untaxed out-of-state purchases",
        "idstc.f40.2025 p.2 Line 28; idstc.i40.2025 p.10",
        &["id.use_tax.amount"],
        |ctx| {
            read_id_money(ctx, "id.use_tax.amount")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l29",
        "Credit recapture (Form 44)",
        "id.f44.recapture.input",
        "Idaho Form 44 credit recapture (Form 40 Line 29) is outside Tier 1 scope",
        "idstc.f40.2025 p.2 Line 29; idstc.i40.2025 p.10",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l30",
        "QIE recapture (Form 49ER)",
        "id.f49er.recapture.input",
        "Idaho Form 49ER QIE recapture (Form 40 Line 30) is outside Tier 1 scope",
        "idstc.f40.2025 p.2 Line 30; idstc.i40.2025 p.10",
    )?;

    reg_money(
        g,
        "id.f40.l31",
        "Permanent building fund tax",
        "$10 when required to file unless blind or receiving Idaho public assistance",
        "idstc.f40.2025 p.2 Line 31; idstc.i40.2025 pp.4-5, 10",
        &[
            "id.f40.filing_required",
            "id.f40.l12b.taxpayer",
            "id.f40.l12b.spouse",
            "id.public_assistance_received",
        ],
        |ctx| {
            let required = ctx.get_bool("id.f40.filing_required");
            let blind = ctx.get_bool("id.f40.l12b.taxpayer") || ctx.get_bool("id.f40.l12b.spouse");
            let pub_assist = read_id_bool(ctx, "id.public_assistance_received");
            if required && !blind && !pub_assist {
                Params::load().permanent_building_fund.tax
            } else {
                Money::ZERO
            }
        },
    )?;

    reg_node(
        g,
        "id.f40.l31.public_assistance",
        "Received Idaho public assistance payments checkbox",
        "id.public_assistance_received",
        "idstc.f40.2025 p.2 Line 31; idstc.i40.2025 p.10",
        &["id.public_assistance_received"],
        |ctx| Value::Bool(read_id_bool(ctx, "id.public_assistance_received")),
    )?;

    reg_money(
        g,
        "id.f40.l32",
        "Total Tax",
        "Sum of Form 40 Lines 26 through 31",
        "idstc.f40.2025 p.2 Line 32",
        &[
            "id.f40.l26",
            "id.f40.l27",
            "id.f40.l28",
            "id.f40.l29",
            "id.f40.l30",
            "id.f40.l31",
        ],
        |ctx| {
            (ctx.get_money("id.f40.l26")
                + ctx.get_money("id.f40.l27")
                + ctx.get_money("id.f40.l28")
                + ctx.get_money("id.f40.l29")
                + ctx.get_money("id.f40.l30")
                + ctx.get_money("id.f40.l31"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l41",
        "Total Tax Plus Donations",
        "Form 40 Line 32 plus voluntary donations (Lines 33-40)",
        "idstc.f40.2025 p.2 Lines 33-41",
        &["id.f40.l32", "id.donations.*"],
        |ctx| {
            let mut donations = Money::ZERO;
            for (_, val) in ctx.query("id.donations.*") {
                let m = if let Some(m) = val.as_money() {
                    m
                } else if let Some(s) = val.as_str() {
                    s.trim().parse::<Money>().unwrap_or(Money::ZERO)
                } else {
                    Money::ZERO
                };
                donations += m.non_negative();
            }
            (ctx.get_money("id.f40.l32") + donations).round_dollars()
        },
    )?;

    Ok(())
}

fn register_form_40_page3_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    reg_unsupported_money_boundary(
        g,
        "id.f40.l42",
        "Parental Choice Tax Credit",
        "id.parental_choice_credit.input",
        "Idaho Parental Choice Tax Credit (Form 40 Line 42) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 42; idstc.i40.2025 p.11",
    )?;

    let food_cite = "idstc.f40.2025 p.3 Line 43; idstc.i40.2025 pp.11-12";
    let compute_food_credit = |ctx: &EvalContext| -> Money {
        if ctx.get_bool("id.f40.l12c") {
            return Money::ZERO;
        }
        let members = ctx.get_integer("id.f40.l6d").max(0);
        let p = &Params::load().food_tax_credit;
        let max_credit = mul_money_i64(p.per_person, members);
        let disq = read_id_integer(ctx, "id.food_credit.disqualified_months").max(0);
        if disq == 0 {
            max_credit.round_dollars()
        } else {
            let qual_months = (members * 12 - disq).max(0);
            mul_money_i64(p.per_month, qual_months)
                .round_dollars()
                .min(max_credit)
        }
    };

    reg_money(
        g,
        "id.f40.l43.calculated",
        "Calculated Food Tax Credit (before donation election)",
        "$155 per qualifying household member ($0 if claimed as dependent)",
        food_cite,
        &[
            "id.f40.l12c",
            "id.f40.l6d",
            "id.food_credit.disqualified_months",
        ],
        compute_food_credit,
    )?;

    reg_node(
        g,
        "id.f40.l43.donate",
        "Donate Food Tax Credit to Cooperative Welfare Fund checkbox",
        "id.food_credit.donate",
        food_cite,
        &["id.food_credit.donate"],
        |ctx| Value::Bool(read_id_bool(ctx, "id.food_credit.donate")),
    )?;

    reg_money(
        g,
        "id.f40.l43",
        "Food Tax Credit",
        "$155 per qualifying household member ($0 if claimed as dependent or donated)",
        food_cite,
        &[
            "id.f40.l12c",
            "id.f40.l6d",
            "id.food_credit.donate",
            "id.food_credit.disqualified_months",
            "id.food_credit.receipt_method",
        ],
        move |ctx| {
            if read_id_bool(ctx, "id.food_credit.receipt_method") {
                ctx.emit_unsupported(
                    "Receipt-based Idaho Food Tax Credit (> $155/person) is outside Tier 1 scope",
                    vec!["id.food_credit.receipt_method".into()],
                    Some(food_cite.into()),
                );
            }
            if read_id_bool(ctx, "id.food_credit.donate") {
                return Money::ZERO;
            }
            compute_food_credit(ctx)
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l44",
        "Maintaining home for aged/disabled",
        "id.f39r.e.claimed",
        "Maintaining a home for an aged/disabled family member credit (Form 39R Part E / Line 44) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 44; idstc.i40.2025 p.12",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l45",
        "Special fuels / gasoline tax refund",
        "id.fuels_refund.input",
        "Idaho special fuels/gasoline tax refund (Form 40 Line 45) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 45; idstc.i40.2025 p.12",
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    reg_money(
        g,
        "id.f40.l46",
        "Idaho income tax withheld",
        "Sum of W-2 Box 17 and 1099/W-2G state income tax withheld where state == \"ID\"",
        "idstc.f40.2025 p.3 Line 46; idstc.i40.2025 p.12",
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "ID") + sum_state_1099_withholding(ctx, "ID"))
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l47",
        "Form 51 estimated payments",
        "2025 Form 51 estimated payments and 2024 overpayment applied",
        "idstc.f40.2025 p.3 Line 47; idstc.i40.2025 p.12",
        &["id.estimated_payments"],
        |ctx| {
            read_id_money(ctx, "id.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l48",
        "Paid by entity / withheld / ABE",
        "id.abe_withholding.input",
        "Pass-through / ABE withholding (Form 40 Line 48) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 48; idstc.i40.2025 p.12",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l49",
        "Tax Reimbursement / Claim of Right",
        "id.claim_of_right.input",
        "Idaho Claim of Right credit (Form 40 Line 49) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 49; idstc.i40.2025 pp.12-13",
    )?;

    reg_money(
        g,
        "id.f40.l50",
        "Total Payments and Other Credits",
        "Sum of Form 40 Lines 42 through 49",
        "idstc.f40.2025 p.3 Line 50",
        &[
            "id.f40.l42",
            "id.f40.l43",
            "id.f40.l44",
            "id.f40.l45",
            "id.f40.l46",
            "id.f40.l47",
            "id.f40.l48",
            "id.f40.l49",
        ],
        |ctx| {
            (ctx.get_money("id.f40.l42")
                + ctx.get_money("id.f40.l43")
                + ctx.get_money("id.f40.l44")
                + ctx.get_money("id.f40.l45")
                + ctx.get_money("id.f40.l46")
                + ctx.get_money("id.f40.l47")
                + ctx.get_money("id.f40.l48")
                + ctx.get_money("id.f40.l49"))
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l51",
        "Tax Due",
        "max(0, Line 41 - Line 50)",
        "idstc.f40.2025 p.3 Line 51",
        &["id.f40.l41", "id.f40.l50"],
        |ctx| {
            (ctx.get_money("id.f40.l41") - ctx.get_money("id.f40.l50"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l52",
        "Penalty and Interest",
        "id.penalty_interest.input",
        "Idaho penalty and interest (Form 40 Line 52) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 52; idstc.i40.2025 p.13",
    )?;

    reg_unsupported_money_boundary(
        g,
        "id.f40.l53",
        "Prior-year denied refund credit",
        "id.denied_refund_credit.input",
        "Prior-year denied refund credit (Form 40 Line 53) is outside Tier 1 scope",
        "idstc.f40.2025 p.3 Line 53; idstc.i40.2025 p.13",
    )?;

    reg_money(
        g,
        "id.f40.l54",
        "Total Due",
        "max(0, Line 51 + Line 52 - Line 53)",
        "idstc.f40.2025 p.3 Line 54; idstc.i40.2025 p.13",
        &["id.f40.l51", "id.f40.l52", "id.f40.l53"],
        |ctx| {
            (ctx.get_money("id.f40.l51") + ctx.get_money("id.f40.l52")
                - ctx.get_money("id.f40.l53"))
            .non_negative()
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l55",
        "Overpaid",
        "max(0, Line 50 - Line 41 - Line 52)",
        "idstc.f40.2025 p.3 Line 55",
        &["id.f40.l50", "id.f40.l41", "id.f40.l52"],
        |ctx| {
            (ctx.get_money("id.f40.l50")
                - ctx.get_money("id.f40.l41")
                - ctx.get_money("id.f40.l52"))
            .non_negative()
            .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l56b",
        "Apply to 2026",
        "Overpayment applied to 2026 estimated tax",
        "idstc.f40.2025 p.3 Line 56; idstc.i40.2025 p.13",
        &["id.f40.l55", "id.refund.apply_to_estimated_tax"],
        |ctx| {
            let overpaid = ctx.get_money("id.f40.l55");
            let requested = read_id_money(ctx, "id.refund.apply_to_estimated_tax").non_negative();
            requested.min(overpaid).round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.f40.l56a",
        "Refund",
        "max(0, Line 55 - Line 56b)",
        "idstc.f40.2025 p.3 Line 56; idstc.i40.2025 p.13",
        &["id.f40.l55", "id.f40.l56b"],
        |ctx| {
            (ctx.get_money("id.f40.l55") - ctx.get_money("id.f40.l56b"))
                .non_negative()
                .round_dollars()
        },
    )?;

    reg_money(
        g,
        "id.summary.agi",
        "Idaho Total Adjusted Income",
        "Form 40 Line 11 Total Adjusted Income",
        F40_CITE,
        &["id.f40.l11"],
        |ctx| ctx.get_money("id.f40.l11"),
    )?;

    reg_money(
        g,
        "id.summary.total_tax",
        "Idaho Total Tax",
        "Form 40 Line 32 Total Tax",
        F40_CITE,
        &["id.f40.l32"],
        |ctx| ctx.get_money("id.f40.l32"),
    )?;

    reg_money(
        g,
        "id.summary.refund_or_owed",
        "Idaho refund or amount owed",
        "Form 40 Line 55 overpaid minus Line 54 total due",
        F40_CITE,
        &["id.f40.l55", "id.f40.l54"],
        |ctx| ctx.get_money("id.f40.l55") - ctx.get_money("id.f40.l54"),
    )?;

    let mut scope_deps = vec![
        "id.residency",
        "id.other_state_credit_claimed",
        "id.unsupported.*",
    ];
    scope_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    scope_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);

    reg_node(
        g,
        "id.scope",
        "Idaho Tier 1 full-year resident scope gate",
        "Enforces full_year_resident Form 40 scope and rejects out-of-scope credits, missing withholding state codes, and id.unsupported.* flags",
        F40_CITE,
        &scope_deps,
        |ctx| {
            let mut in_scope = true;
            if ctx.get_str("id.residency") != Some("full_year_resident") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Idaho Form 40 Tier 1 supports full-year residents only; Form 43 / Form 39NR is outside Tier 1 scope",
                    vec!["id.residency".into()],
                    Some("idstc.i40.2025 pp.2, 5 Form 43 Part-Year/Nonresident scope".into()),
                );
            }
            if read_id_bool(ctx, "id.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Idaho Form 40 Line 21 / Form 39R Part C credit for tax paid to another state is outside Tier 1 scope",
                    vec!["id.other_state_credit_claimed".into()],
                    Some("idstc.f40.2025 p.2 Line 21; idstc.i40.2025 p.9".into()),
                );
            }
            for (key, val) in ctx.query("id.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Idaho Tier 1 scope"),
                        vec![key.to_string()],
                        Some(F39R_CITE.into()),
                    );
                }
            }
            const STATE_BOX_SPECS: &[(&str, &str, &str)] = &[
                ("us.w2.*.box17", ".box17", ".box15"),
                ("us.w2g.*.box15", ".box15", ".box13"),
                ("us.1099-r.*.box14", ".box14", ".box15"),
                ("us.1099-int.*.box17", ".box17", ".box15"),
                ("us.1099-div.*.box16", ".box16", ".box14"),
                ("us.1099-misc.*.box16", ".box16", ".box17"),
                ("us.1099-nec.*.box5", ".box5", ".box6"),
                ("us.1099-oid.*.box14", ".box14", ".box12"),
                ("us.1099-k.*.box8", ".box8", ".box6"),
            ];
            for &(pattern, amount_box, state_box) in STATE_BOX_SPECS {
                for (id, val) in ctx.query(pattern) {
                    let amt = val.as_money().unwrap_or(Money::ZERO);
                    if amt > Money::ZERO
                        && let Some(prefix) = id.strip_suffix(amount_box)
                    {
                        let state_id = format!("{prefix}{state_box}");
                        if ctx.get_str(&state_id).is_none_or(|s| s.trim().is_empty()) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                "State withholding reported with missing state code is outside Tier 1 scope",
                                vec![id.to_string()],
                                Some("idstc.i40.2025 p.12 Line 46".into()),
                            );
                        }
                    }
                }
            }
            Value::Bool(in_scope)
        },
    )?;

    Ok(())
}

/// Idaho TY2025 [`StateModule`] (`StateTaxRegime::Flat`).
#[derive(Debug, Clone, Default)]
pub struct Idaho2025;

impl StateModule for Idaho2025 {
    fn state_code(&self) -> &str {
        "id"
    }

    fn display_name(&self) -> &str {
        "Idaho"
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
        Some("id.f40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("id.f40", "Form 40 — Idaho Individual Income Tax Return"),
            StateFormMeta::new("id.f39r", "Form 39R — Idaho Supplemental Schedule"),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let _ = Params::load();
        graph.register_batch(|g| {
            register_form_39r(g)?;
            register_form_40_page1(g)?;
            register_form_40_page2(g)?;
            register_form_40_page3_and_summary(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "id", "Idaho", F40_CITE, false);

        registry.register_question(
            QuestionDef::new(
                "id.f39r.a.l3.input",
                QuestionKind::Money,
                "id",
                "Non-Idaho state and local municipal bond interest and dividends",
            )
            .with_citation("idstc.f39r.2025 Part A Line 3; idstc.i40.2025 p.28"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.f39r.b.l3.excluded",
                QuestionKind::Money,
                "id",
                "Portion of 1099-INT Box 3 not exempt from Idaho tax",
            )
            .with_citation("idstc.f39r.2025 Part B Line 3; idstc.i40.2025 p.29"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.use_tax.amount",
                QuestionKind::Money,
                "id",
                "Idaho sales/use tax due on untaxed out-of-state purchases (6%)",
            )
            .with_citation("idstc.f40.2025 p.2 Line 28; idstc.i40.2025 p.10"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.public_assistance_received",
                QuestionKind::Bool,
                "id",
                "Received Idaho public assistance at year-end (exempts $10 Permanent Building Fund tax)",
            )
            .with_citation("idstc.f40.2025 p.2 Line 31; idstc.i40.2025 p.10"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.food_credit.donate",
                QuestionKind::Bool,
                "id",
                "Donate entire Idaho Food Tax Credit to Cooperative Welfare Fund",
            )
            .with_citation("idstc.f40.2025 p.3 Line 43; idstc.i40.2025 p.12"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.food_credit.disqualified_months",
                QuestionKind::Count,
                "id",
                "Total person-months disqualified for Idaho Food Tax Credit",
            )
            .with_citation("idstc.i40.2025 p.11 Line 43"),
        );

        registry.register_question(
            QuestionDef::new(
                "id.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "id",
                "Idaho overpayment amount applied to 2026 estimated tax",
            )
            .with_citation("idstc.f40.2025 p.3 Line 56; idstc.i40.2025 p.13"),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("id.summary.total_tax".into()),
            refund_or_owed_line: Some("id.summary.refund_or_owed".into()),
            agi_line: Some("id.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f40" | "id.f40" => Some(true),
            "f39r" | "id.f39r" => {
                Some(m("id.f39r.a.l7") > Money::ZERO || m("id.f39r.b.l24") > Money::ZERO)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("id.f40.l54")
            .as_money()
            .unwrap_or(Money::ZERO);
        // idstc.i40.2025 p.5 ("Where to File", PDF p.7) & idstc.f40.2025 p.3
        let mailing_address = if due > Money::ZERO {
            vec![
                "Idaho State Tax Commission".into(),
                "PO Box 83784".into(),
                "Boise, ID 83707-3784".into(),
            ]
        } else {
            vec![
                "Idaho State Tax Commission".into(),
                "PO Box 56".into(),
                "Boise, ID 83756-0056".into(),
            ]
        };
        // idstc.i40.2025 p.6 ("What to Include and What to Keep", PDF p.8) & idstc.f40.2025 p.1 ("Don't Staple")
        let mut attachments = vec![
            "Place legible Forms W-2 and 1099 showing Idaho withholding on top of Form 40 (do not staple).".into(),
            "Place Form 39R and other Idaho schedules behind Form 40, followed by a complete copy of federal Form 1040 and schedules.".into(),
            "Sign and date Form 40 page 3 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, make payable to Idaho State Tax Commission and enclose with your return (or pay electronically at tax.idaho.gov/epay).".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }
}

/// Builds the Idaho TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Idaho2025)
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
        m.register_rules(&mut graph).expect("id register_rules");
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
            if let Some(m) = val.as_money() {
                let expected_money: Money = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
                assert_eq!(m, expected_money, "line {line_id} in {}", scenario.meta.id);
            } else if let Some(i) = val.as_integer() {
                let expected_int: i64 = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad int {expected_str:?} for {line_id}: {e}"));
                assert_eq!(i, expected_int, "line {line_id} in {}", scenario.meta.id);
            } else {
                panic!(
                    "unexpected value type {val:?} for {line_id} in {}",
                    scenario.meta.id
                );
            }
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax.rate, Rate::percent("5.3").unwrap());
        assert_eq!(
            *p.tax.zero_bracket_threshold.get(FilingStatus::Single),
            Money::from_dollars(4_811)
        );
        assert_eq!(
            *p.tax.zero_bracket_threshold.get(FilingStatus::Mfj),
            Money::from_dollars(9_622)
        );
        assert_eq!(p.child_tax_credit.per_child, Money::from_dollars(205));
        assert_eq!(p.food_tax_credit.per_person, Money::from_dollars(155));
        assert_eq!(p.permanent_building_fund.tax, Money::from_dollars(10));

        let bad = PARAMS_TOML.replace("per_child", "per_kid");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/id/id-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/id/id-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_social_security() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/id/id-senior-social-security.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/id/id-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/id/id-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["id.residency".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn food_credit_pbf_and_other_state_credit_gates() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("id.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l9", Value::Money(Money::from_dollars(25_000)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(25_000)));

        assert_eq!(
            g.get_value("id.f40.l31").as_money(),
            Some(Money::from_dollars(10))
        );
        assert_eq!(
            g.get_value("id.f40.l43").as_money(),
            Some(Money::from_dollars(155))
        );

        g.set_value("id.public_assistance_received", Value::Bool(true));
        g.set_value("id.food_credit.donate", Value::Bool(true));
        assert_eq!(g.get_value("id.f40.l31").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("id.f40.l43").as_money(), Some(Money::ZERO));

        g.set_value("id.other_state_credit_claimed", Value::Bool(true));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "id.other_state_credit_claimed"))
        );
    }

    #[test]
    fn form_required_and_export_cover_match_id_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("f40", &graph), Some(true));
        assert_eq!(m.form_required("id.f40", &graph), Some(true));

        let cover_refund_or_zero = m.export_cover(&graph).unwrap();
        assert_eq!(
            cover_refund_or_zero.mailing_address,
            vec![
                "Idaho State Tax Commission",
                "PO Box 56",
                "Boise, ID 83756-0056",
            ]
        );
        assert!(
            !cover_refund_or_zero
                .attachments
                .iter()
                .any(|a| a.contains("tax.idaho.gov/epay"))
        );

        let mut due_graph = Graph::new();
        m.register_rules(&mut due_graph).unwrap();
        due_graph.set_value("id.residency", Value::Enum("full_year_resident".into()));
        due_graph.set_value("us.filing_status", Value::Enum("single".into()));
        due_graph.set_value("us.f1040.l9", Value::Money(Money::from_dollars(40_000)));
        due_graph.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(40_000)));
        due_graph.recompute_all();

        let cover_due = m.export_cover(&due_graph).unwrap();
        assert_eq!(
            cover_due.mailing_address,
            vec![
                "Idaho State Tax Commission",
                "PO Box 83784",
                "Boise, ID 83707-3784",
            ]
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|a| a.contains("tax.idaho.gov/epay"))
        );
    }
}
