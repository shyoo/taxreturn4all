//! New Jersey TY2026 individual income tax module (`nj` — Form NJ-1040, Form NJ-1040NR,
//! Part-Year NJ-1040 & Schedule NJ-COJ + Worksheet I).
//!
//! Implements Tier 1 & Tier 2 rules for New Jersey (`StateTaxRegime::Progressive`, Table A &
//! Table B progressive brackets + `$50`-bin Tax Table `< $100,000` per `nj-dot.nj1040i.2026`
//! pp.54–62) per `research/specs/2026/nj/resident.md`, `research/specs/2026/nj/phase2.md`,
//! and `params/nj.toml`:
//! - Regular, Senior (65+), Blind/Disabled, Veteran, Dependent, and College exemptions (Lines 6–13,
//!   prorated by `months_resident / 12` for part-year residents)
//! - W-2 wages, taxable interest (excluding U.S. Treasury/Savings Bonds), non-NJ municipal bonds,
//!   ordinary dividends, Schedule NJ-DOP capital gains (floored at `$0`), and pensions/IRAs
//! - Worksheet F medical expenses (`> 2%` NJ Gross Income)
//! - Worksheet G/H & Worksheet I co-optimization of Property Tax Deduction (`$15,000` / `$7,500`
//!   MFS same home) vs. refundable Property Tax Credit (`$50` / `$25` MFS same home, prorated for
//!   part-year) with Schedule NJ-COJ credit for taxes paid to other jurisdictions (`Line 3`
//!   6-decimal ratio capped at `1.000000`; PA state PIT disallowed with Philadelphia local wage
//!   tax / non-wage exceptions)
//! - Form NJ-1040NR (Column A everywhere / Column B NJ-source, Line 41 uncapped 4-decimal ratio
//!   allowing `> 1.0000`, Line 42 `round_dollars(l40 * l41)`, PA/NJ wage reciprocity)
//! - NJ W-2 / 1099 / W-2G withholding (`Box 15 == "NJ"`) and NJ estimated payments
//! - Explicit `Unsupported` scope gates (`nj.scope`) for unrecognized `nj.residency`, dual-status
//!   part-year returns (`nj.py_dual_return`), Pension & Other Retirement Income Exclusions
//!   (`nj.pension_exclusion`), NJEITC, NJ Child Tax Credit, NJ Child & Dependent Care Credit,
//!   business/pass-through income, shared responsibility payment, and `nj.unsupported.*` flags.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS,
    STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio,
    deserialize_percent_rate, eval_brackets, eval_proportional_ostc, is_wage_reciprocal,
    prorate_by_months, register_tier1_resident_interview, register_tier2_ostc_interview,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
    tax_base_then_prorate,
};

/// Verbatim New Jersey TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nj.toml");

const C_NJ1040: &str = "nj-dot.nj1040.2026; nj-dot.nj1040i.2026";
const C_EXEMPTIONS: &str = "nj-dot.nj1040i.2026; nj-dot.nj1040.2026";
const C_INCOME: &str = "nj-dot.nj1040i.2026; nj-dot.nj1040.2026";
const C_PENSION: &str = "nj-dot.nj1040i.2026 pp.20-21 (Lines 28a-28b, Worksheet D)";
const C_MEDICAL: &str = "nj-dot.nj1040i.2026; nj-dot.nj1040.2026";
const C_PROPTAX: &str = "nj-dot.njit35.2026; nj-dot.nj1040i.2026";
const C_TAX: &str = "nj-dot.nj1040i.2026 pp.54-63 (Tax Table & Rate Schedules)";
const C_PAYMENTS: &str = "nj-dot.nj1040.2026; nj-dot.nj1040i.2026";
const C_PARTYEAR: &str = "nj-dot.nj1040i.2026; nj-dot.njit35.2026";
const C_NR: &str = "nj-dot.nj1040nr.2026; nj-dot.nj1040nri.2026; nj-dot.njwt.2026";
const C_COJ: &str = "nj-dot.nj1040i.2026; nj-dot.schedulenjcoj.2025 baseline";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResidencyMode {
    FullYearResident,
    PartYearResident,
    Nonresident,
    Unsupported,
}

impl ResidencyMode {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("nj.residency") {
            None | Some("full_year_resident") => Self::FullYearResident,
            Some("part_year_resident") => Self::PartYearResident,
            Some("nonresident") => Self::Nonresident,
            Some(_) => Self::Unsupported,
        }
    }
}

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
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBracketsParams {
    fn for_status(&self, status: FilingStatus) -> &[Bracket] {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTableParams {
    pub source: String,
    pub use_table_below: Money,
    pub bin_size: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdParams {
    pub source: String,
    pub single: Money,
    pub mfs: Money,
    pub mfj: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl FilingThresholdParams {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub regular: Money,
    pub senior_65_plus: Money,
    pub blind_or_disabled: Money,
    pub veteran: Money,
    pub dependent_child: Money,
    pub other_dependent: Money,
    pub dependent_college: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MedicalDeductionParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub agi_floor_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub tenant_rent_rate: Rate,
    pub max_deduction_default: Money,
    pub max_deduction_mfs_same_home: Money,
    pub credit_amount_default: Money,
    pub credit_amount_mfs_same_home: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusMoneyMap {
    pub single: Money,
    pub mfs: Money,
    pub mfj: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl StatusMoneyMap {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusRateMap {
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub single: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub mfs: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub mfj: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub hoh: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub qss: Rate,
}

impl StatusRateMap {
    fn for_status(&self, status: FilingStatus) -> Rate {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PensionExclusionParams {
    pub source: String,
    pub min_age: i32,
    pub income_cliff: Money,
    pub tier1_max_income: Money,
    pub tier2_max_income: Money,
    pub tier3_max_income: Money,
    pub tier1_cap: StatusMoneyMap,
    pub tier2_rate: StatusRateMap,
    pub tier3_rate: StatusRateMap,
    pub other_retirement_earned_income_limit: Money,
    pub special_exclusion_mfj_hoh_qss: Money,
    pub special_exclusion_single_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NjEitcParams {
    pub source: String,
    pub tier1_supported: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub federal_eic_rate: Rate,
    pub childless_age_18_plus_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NjChildTaxCreditParams {
    pub source: String,
    pub tier1_supported: bool,
    pub max_taxable_income: Money,
    pub max_child_age_dec31: i32,
    pub tier1_income: Money,
    pub tier1_amount: Money,
    pub tier2_income: Money,
    pub tier2_amount: Money,
    pub tier3_income: Money,
    pub tier3_amount: Money,
    pub tier4_income: Money,
    pub tier4_amount: Money,
    pub tier5_income: Money,
    pub tier5_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonresidentParams {
    pub source: String,
    pub nr_ratio_decimal_places: u32,
    pub nr_ratio_cap_at_one: bool,
    pub reciprocal_wage_states: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartYearParams {
    pub source: String,
    pub months_in_year: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleCojParams {
    pub source: String,
    pub ratio_decimal_places: u32,
    pub cap_at_one: bool,
    pub round_credit_to_dollars: bool,
    pub disallowed_wage_tax_states: Vec<String>,
}

/// Verified TY2026 New Jersey tax parameters from `params/nj.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub filing_threshold: FilingThresholdParams,
    pub exemptions: ExemptionsParams,
    pub medical_deduction: MedicalDeductionParams,
    pub property_tax: PropertyTaxParams,
    pub pension_exclusion: PensionExclusionParams,
    pub nj_eitc: NjEitcParams,
    pub nj_child_tax_credit: NjChildTaxCreditParams,
    pub nonresident: NonresidentParams,
    pub part_year: PartYearParams,
    pub schedule_coj: ScheduleCojParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/nj.toml"))
    }
}

fn node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps.iter().map(|&s| s.to_string()).collect(),
        compute,
    ))
}

fn money_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Money(compute(ctx))
    })
}

fn rate_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Rate + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Rate(compute(ctx))
    })
}

fn part_year_months(ctx: &EvalContext, p: &Params) -> u32 {
    if ctx.get("nj.py.months_resident").is_absent() {
        return p.part_year.months_in_year;
    }
    ctx.get_integer("nj.py.months_resident")
        .clamp(0, i64::from(p.part_year.months_in_year)) as u32
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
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

fn age_on_dec31_2026(ctx: &EvalContext, person: &str) -> Option<i32> {
    ctx.get_date(&format!("us.{person}.dob"))
        .map(|dob| dob.age_on(2026, 12, 31))
}

fn is_senior_65_plus(ctx: &EvalContext, person: &str) -> bool {
    age_on_dec31_2026(ctx, person).is_some_and(|age| age >= 65)
}

fn is_blind_or_disabled(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_bool(&format!("us.{person}.is_blind"))
        || ctx.get_bool(&format!("nj.{person}.is_disabled"))
}

fn is_age_62_or_disabled(ctx: &EvalContext, person: &str, min_age: i32) -> bool {
    age_on_dec31_2026(ctx, person).is_some_and(|age| age >= min_age)
        || ctx.get_bool(&format!("nj.{person}.is_disabled"))
}

fn dependent_total(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn count_dependent_children_and_other(ctx: &EvalContext) -> (i64, i64) {
    let total_deps = dependent_total(ctx);
    if total_deps == 0 {
        return (0, 0);
    }
    let person_rels = ctx.query("us.person.*.relationship");
    if person_rels.is_empty() {
        return (total_deps, 0);
    }
    let child_rels: i64 = person_rels
        .iter()
        .filter(|(_, v)| {
            matches!(
                v.as_str(),
                Some("son" | "daughter" | "stepchild" | "foster_child" | "grandchild")
            )
        })
        .count() as i64;
    let dep_children = child_rels.min(total_deps);
    let other_deps = (total_deps - dep_children).max(0);
    (dep_children, other_deps)
}

fn pension_chart_max(
    ctx: &EvalContext,
    p: &Params,
    status: FilingStatus,
    l27: Money,
    pct_base: Money,
) -> Money {
    let pe = &p.pension_exclusion;
    if l27 > pe.income_cliff {
        return Money::ZERO;
    }
    if l27 <= pe.tier1_max_income {
        let cap = pe.tier1_cap.for_status(status);
        if ResidencyMode::from_ctx(ctx) == ResidencyMode::PartYearResident {
            prorate_by_months(cap, part_year_months(ctx, p), true)
        } else {
            cap
        }
    } else if l27 <= pe.tier2_max_income {
        pct_base.mul_rate_dollars(pe.tier2_rate.for_status(status))
    } else {
        pct_base.mul_rate_dollars(pe.tier3_rate.for_status(status))
    }
}

fn compute_pension_exclusion_l28a(ctx: &EvalContext, p: &Params) -> Money {
    let pe = &p.pension_exclusion;
    let l27 = ctx.get_money("nj.nj1040.l27");
    if l27 > pe.income_cliff {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    let tp_ok = is_age_62_or_disabled(ctx, "taxpayer", pe.min_age);
    let sp_ok = status == FilingStatus::Mfj && is_age_62_or_disabled(ctx, "spouse", pe.min_age);
    if !tp_ok && !sp_ok {
        return Money::ZERO;
    }

    let l20a = ctx.get_money("nj.nj1040.l20a");
    let eligible_l20a = if tp_ok && (status != FilingStatus::Mfj || sp_ok) {
        l20a
    } else {
        let mut owned_pension = Money::ZERO;
        for base in doc_bases(ctx, "1099-r") {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            let matches_eligible = (owner != "spouse" && tp_ok) || (owner == "spouse" && sp_ok);
            if matches_eligible {
                let box2a_id = format!("{base}.box2a");
                let amt = if !ctx.get(&box2a_id).is_absent() {
                    ctx.get_money(&box2a_id)
                } else {
                    ctx.get_money(&format!("{base}.box1"))
                };
                owned_pension += amt.non_negative();
            }
        }
        owned_pension.min(l20a).round_dollars()
    };

    let cap = pension_chart_max(ctx, p, status, l27, eligible_l20a);
    eligible_l20a.min(cap).non_negative().round_dollars()
}

fn compute_other_retirement_l28b(ctx: &EvalContext, p: &Params) -> Money {
    let pe = &p.pension_exclusion;
    let l27 = ctx.get_money("nj.nj1040.l27");
    if l27 > pe.income_cliff {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    let tp_age62 = age_on_dec31_2026(ctx, "taxpayer").is_some_and(|a| a >= pe.min_age);
    let sp_age62 = status == FilingStatus::Mfj
        && age_on_dec31_2026(ctx, "spouse").is_some_and(|a| a >= pe.min_age);
    if !tp_age62 && !sp_age62 {
        return Money::ZERO;
    }
    let earned_business = ctx.get_money("nj.nj1040.l15")
        + ctx.get_money("nj.nj1040.l18")
        + ctx.get_money("nj.nj1040.l21")
        + ctx.get_money("nj.nj1040.l22");
    if earned_business > pe.other_retirement_earned_income_limit {
        return Money::ZERO;
    }
    let l28a = ctx.get_money("nj.nj1040.l28a");
    let max_excl = pension_chart_max(ctx, p, status, l27, l27);
    (max_excl - l28a).non_negative().round_dollars()
}

fn compute_nj_tax(p: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.for_status(status);
    if taxable_income < p.tax_table.use_table_below {
        let bin = p.tax_table.bin_size;
        if taxable_income < bin {
            return Money::ZERO;
        }
        let bin_cents = bin.cents();
        let half_bin_cents = bin_cents / 2;
        let bin_floor = (taxable_income.cents() / bin_cents) * bin_cents;
        let midpoint = Money::from_cents(bin_floor + half_bin_cents);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(taxable_income, brackets).round_dollars()
    }
}

fn raw_property_tax_paid(ctx: &EvalContext, p: &PropertyTaxParams) -> (bool, Money) {
    let res_type = ctx
        .get_str("nj.property_tax.residency_type")
        .unwrap_or("none");
    let taxes = ctx.get_money("nj.property_tax.taxes_paid").non_negative();
    let rent = ctx.get_money("nj.property_tax.rent_paid").non_negative();
    let rent_portion = rent.mul_rate_dollars(p.tenant_rent_rate);
    let raw = match res_type {
        "homeowner" => taxes,
        "tenant" => rent_portion,
        "both" => taxes + rent_portion,
        _ => Money::ZERO,
    };
    let is_eligible_type = matches!(res_type, "homeowner" | "tenant" | "both") && raw > Money::ZERO;
    (is_eligible_type, raw.round_dollars())
}

#[derive(Debug, Clone, Copy)]
struct PropTaxAndCojEval {
    l40a: Money,
    l41_deduction: Money,
    l44_coj: Money,
    l56_credit: Money,
    coj_ratio: Rate,
    col_a_coj: Money,
    col_b_coj: Money,
    worksheet_i_l4: Money,
    disallowed_nonresident_coj: bool,
    disallowed_pa_wage_coj: bool,
}

fn evaluate_prop_tax_and_coj(ctx: &EvalContext, p: &Params) -> PropTaxAndCojEval {
    let res_mode = ResidencyMode::from_ctx(ctx);
    let coj_claimed = ctx.get_bool("nj.other_state_credit_claimed");
    let other_state = ctx.get_str("nj.ostc.other_state").unwrap_or("").trim();
    let is_pa_or_reciprocal = !other_state.is_empty()
        && (is_wage_reciprocal("nj", other_state)
            || p.schedule_coj
                .disallowed_wage_tax_states
                .iter()
                .any(|s| s.eq_ignore_ascii_case(other_state)));
    let disallowed_nonresident_coj = coj_claimed && res_mode == ResidencyMode::Nonresident;
    let disallowed_pa_wage_coj = coj_claimed
        && res_mode != ResidencyMode::Nonresident
        && is_pa_or_reciprocal
        && !ctx.get_bool("nj.ostc.is_local_wage_tax")
        && !ctx.get_bool("nj.ostc.non_wage_income");

    if res_mode == ResidencyMode::Nonresident {
        return PropTaxAndCojEval {
            l40a: Money::ZERO,
            l41_deduction: Money::ZERO,
            l44_coj: Money::ZERO,
            l56_credit: Money::ZERO,
            coj_ratio: Rate::ZERO,
            col_a_coj: Money::ZERO,
            col_b_coj: Money::ZERO,
            worksheet_i_l4: Money::ZERO,
            disallowed_nonresident_coj,
            disallowed_pa_wage_coj: false,
        };
    }

    let status = FilingStatus::from_ctx(ctx);
    let l29_full_year = ctx.get_money("nj.nj1040.l29_full_year");
    let l29 = ctx.get_money("nj.nj1040.l29");
    let l39 = ctx.get_money("nj.nj1040.l39");
    let threshold = p.filing_threshold.for_status(status);
    let months = if res_mode == ResidencyMode::PartYearResident {
        part_year_months(ctx, p)
    } else {
        p.part_year.months_in_year
    };

    let (eligible_type, raw) = raw_property_tax_paid(ctx, &p.property_tax);
    let mfs_same = status == FilingStatus::Mfs && ctx.get_bool("nj.property_tax.mfs_same_home");
    let base_credit_amt = if mfs_same {
        p.property_tax.credit_amount_mfs_same_home
    } else {
        p.property_tax.credit_amount_default
    };
    let credit_amt = if res_mode == ResidencyMode::PartYearResident {
        prorate_by_months(base_credit_amt, months, true)
    } else {
        base_credit_amt
    };

    if l29_full_year <= threshold {
        let senior_or_bd = is_senior_65_plus(ctx, "taxpayer")
            || is_blind_or_disabled(ctx, "taxpayer")
            || (status == FilingStatus::Mfj
                && (is_senior_65_plus(ctx, "spouse") || is_blind_or_disabled(ctx, "spouse")));
        let l56_credit = if eligible_type && senior_or_bd {
            credit_amt
        } else {
            Money::ZERO
        };
        return PropTaxAndCojEval {
            l40a: Money::ZERO,
            l41_deduction: Money::ZERO,
            l44_coj: Money::ZERO,
            l56_credit,
            coj_ratio: Rate::ZERO,
            col_a_coj: Money::ZERO,
            col_b_coj: Money::ZERO,
            worksheet_i_l4: Money::ZERO,
            disallowed_nonresident_coj: false,
            disallowed_pa_wage_coj,
        };
    }

    let (l40a, ded, eff_credit_amt) = if eligible_type {
        let effective_paid = if mfs_same {
            Money::from_cents(raw.cents() / 2).round_dollars()
        } else {
            raw
        };
        let max_ded = if mfs_same {
            p.property_tax.max_deduction_mfs_same_home
        } else {
            p.property_tax.max_deduction_default
        };
        (effective_paid, effective_paid.min(max_ded), credit_amt)
    } else {
        (Money::ZERO, Money::ZERO, Money::ZERO)
    };

    let coj_eligible = coj_claimed && !disallowed_pa_wage_coj;
    let qual_inc = ctx
        .get_money("nj.ostc.qualifying_income")
        .non_negative()
        .round_dollars();
    let other_tax_paid = ctx
        .get_money("nj.ostc.tax_paid")
        .non_negative()
        .round_dollars();
    let coj_ratio = if coj_eligible {
        compute_apportionment_ratio(
            qual_inc.min(l29),
            l29,
            ApportionmentRatioConfig {
                decimal_places: p.schedule_coj.ratio_decimal_places,
                cap_at_one: p.schedule_coj.cap_at_one,
            },
        )
    } else {
        Rate::ZERO
    };
    let ostc_cfg = OstcRatioConfig {
        decimal_places: p.schedule_coj.ratio_decimal_places,
        round_credit_to_dollars: p.schedule_coj.round_credit_to_dollars,
    };

    let tax_a = compute_nj_tax(p, status, (l39 - ded).non_negative());
    let tax_b = compute_nj_tax(p, status, l39);
    let (col_a_coj, col_b_coj) = if coj_eligible {
        (
            eval_proportional_ostc(qual_inc, l29, tax_a, other_tax_paid, ostc_cfg).credit,
            eval_proportional_ostc(qual_inc, l29, tax_b, other_tax_paid, ostc_cfg).credit,
        )
    } else {
        (Money::ZERO, Money::ZERO)
    };

    let net_a = (tax_a - col_a_coj).non_negative();
    let net_b = (tax_b - col_b_coj).non_negative();
    let worksheet_i_l4 = (net_b - net_a).non_negative();

    let (l41_deduction, l44_coj, l56_credit) =
        if eligible_type && ded > Money::ZERO && worksheet_i_l4 >= eff_credit_amt {
            (ded, col_a_coj, Money::ZERO)
        } else {
            (Money::ZERO, col_b_coj, eff_credit_amt)
        };

    PropTaxAndCojEval {
        l40a,
        l41_deduction,
        l44_coj,
        l56_credit,
        coj_ratio,
        col_a_coj,
        col_b_coj,
        worksheet_i_l4,
        disallowed_nonresident_coj: false,
        disallowed_pa_wage_coj,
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

fn map_unsupported_id(key: &str) -> String {
    match key {
        "nj.unsupported.eitc" => "nj.eitc".to_string(),
        "nj.unsupported.child_tax_credit" => "nj.child_tax_credit".to_string(),
        "nj.unsupported.child_dependent_care_credit" => {
            "nj.child_dependent_care_credit".to_string()
        }
        "nj.unsupported.business_income" => "nj.business_income".to_string(),
        "nj.unsupported.use_tax" => "nj.use_tax".to_string(),
        "nj.unsupported.shared_responsibility_payment" => {
            "nj.shared_responsibility_payment".to_string()
        }
        "nj.unsupported.excess_ui_di_fli" => "nj.excess_ui_di_fli".to_string(),
        "nj.unsupported.pension_exclusion" => "nj.pension_exclusion".to_string(),
        _ => key.to_string(),
    }
}

fn register_nj_exemptions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let reg = p.exemptions.regular;
    money_node(
        g,
        "nj.nj1040.l6",
        "Regular exemption",
        "$2,000 if MFJ, else $1,000",
        C_EXEMPTIONS,
        &["us.filing_status"],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                mul_money_i64(reg, 2)
            } else {
                reg
            }
        },
    )?;

    let senior = p.exemptions.senior_65_plus;
    money_node(
        g,
        "nj.nj1040.l7",
        "Senior 65+ exemption",
        "count(taxpayer/spouse age >= 65 on 12/31/2026) * $1,000",
        C_EXEMPTIONS,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        move |ctx| {
            let mut count = i64::from(is_senior_65_plus(ctx, "taxpayer"));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                count += i64::from(is_senior_65_plus(ctx, "spouse"));
            }
            mul_money_i64(senior, count)
        },
    )?;

    let blind_disabled = p.exemptions.blind_or_disabled;
    money_node(
        g,
        "nj.nj1040.l8",
        "Blind or disabled exemption",
        "count(taxpayer/spouse blind or disabled) * $1,000",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "nj.taxpayer.is_disabled",
            "nj.spouse.is_disabled",
        ],
        move |ctx| {
            let mut count = i64::from(is_blind_or_disabled(ctx, "taxpayer"));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                count += i64::from(is_blind_or_disabled(ctx, "spouse"));
            }
            mul_money_i64(blind_disabled, count)
        },
    )?;

    let vet = p.exemptions.veteran;
    money_node(
        g,
        "nj.nj1040.l9",
        "Veteran exemption",
        "count(taxpayer/spouse veteran) * $6,000",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "nj.taxpayer.is_veteran",
            "nj.spouse.is_veteran",
        ],
        move |ctx| {
            let mut count = i64::from(ctx.get_bool("nj.taxpayer.is_veteran"));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                count += i64::from(ctx.get_bool("nj.spouse.is_veteran"));
            }
            mul_money_i64(vet, count)
        },
    )?;

    let dep_child = p.exemptions.dependent_child;
    money_node(
        g,
        "nj.nj1040.l10",
        "Qualified dependent children exemption",
        "dependent_children * $1,500",
        C_EXEMPTIONS,
        &[
            "us.dependents.total",
            "us.dependents.count",
            "us.person.*.relationship",
        ],
        move |ctx| {
            let (children, _) = count_dependent_children_and_other(ctx);
            mul_money_i64(dep_child, children)
        },
    )?;

    let other_dep = p.exemptions.other_dependent;
    money_node(
        g,
        "nj.nj1040.l11",
        "Other dependents exemption",
        "other_dependents * $1,500",
        C_EXEMPTIONS,
        &[
            "us.dependents.total",
            "us.dependents.count",
            "us.person.*.relationship",
        ],
        move |ctx| {
            let (_, other) = count_dependent_children_and_other(ctx);
            mul_money_i64(other_dep, other)
        },
    )?;

    let college = p.exemptions.dependent_college;
    money_node(
        g,
        "nj.nj1040.l12",
        "Dependents attending college exemption",
        "nj.dependents.college_count * $1,000",
        C_EXEMPTIONS,
        &["nj.dependents.college_count"],
        move |ctx| {
            mul_money_i64(
                college,
                ctx.get_integer("nj.dependents.college_count").max(0),
            )
        },
    )?;

    let p_13 = p.clone();
    money_node(
        g,
        "nj.nj1040.l13",
        "Total exemption amount",
        "sum(l6..l12) (prorated by months_resident / 12 for part-year residents)",
        C_EXEMPTIONS,
        &[
            "nj.nj1040.l6",
            "nj.nj1040.l7",
            "nj.nj1040.l8",
            "nj.nj1040.l9",
            "nj.nj1040.l10",
            "nj.nj1040.l11",
            "nj.nj1040.l12",
            "nj.residency",
            "nj.py.months_resident",
        ],
        move |ctx| {
            let total = ctx.get_money("nj.nj1040.l6")
                + ctx.get_money("nj.nj1040.l7")
                + ctx.get_money("nj.nj1040.l8")
                + ctx.get_money("nj.nj1040.l9")
                + ctx.get_money("nj.nj1040.l10")
                + ctx.get_money("nj.nj1040.l11")
                + ctx.get_money("nj.nj1040.l12");
            if ResidencyMode::from_ctx(ctx) == ResidencyMode::PartYearResident {
                prorate_by_months(total, part_year_months(ctx, &p_13), true)
            } else {
                total
            }
        },
    )
}

fn register_nj_income_and_exclusions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "nj.nj1040.l15",
        "Wages, salaries, tips, and other employee compensation",
        "Sum of W-2 Box 16 (when Box 15 == NJ and Box 16 present) or Box 1",
        C_INCOME,
        &["us.w2.*.box1", "us.w2.*.box15", "us.w2.*.box16"],
        |ctx| {
            let mut total = Money::ZERO;
            let mut bases: BTreeSet<String> = BTreeSet::new();
            for pat in ["us.w2.*.box1", "us.w2.*.box16"] {
                for (id, _) in ctx.query(pat) {
                    if let Some((base, _)) = id.rsplit_once('.') {
                        bases.insert(base.to_string());
                    }
                }
            }
            for base in bases {
                let is_nj = ctx
                    .get_str(&format!("{base}.box15"))
                    .is_some_and(|st| st.trim().eq_ignore_ascii_case("NJ"));
                let box16_id = format!("{base}.box16");
                let wages = if is_nj && !ctx.get(&box16_id).is_absent() {
                    ctx.get_money(&box16_id)
                } else {
                    ctx.get_money(&format!("{base}.box1"))
                };
                total += wages.non_negative();
            }
            total.round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l16a",
        "Taxable interest income",
        "sum(1099-INT.box1) + sum(1099-OID.box1) + nj.interest.non_nj_muni",
        C_INCOME,
        &[
            "us.1099-int.*.box1",
            "us.1099-oid.*.box1",
            "nj.interest.non_nj_muni",
        ],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box1")
                + ctx.sum_money("us.1099-oid.*.box1")
                + ctx.get_money("nj.interest.non_nj_muni").non_negative())
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l16b",
        "Tax-exempt interest income",
        "sum(1099-INT.box3) + nj.interest.nj_exempt",
        C_INCOME,
        &["us.1099-int.*.box3", "nj.interest.nj_exempt"],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3")
                + ctx.get_money("nj.interest.nj_exempt").non_negative())
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l17",
        "Dividends",
        "max(0, sum(1099-DIV.box1a) - sum(1099-DIV.box2a))",
        C_INCOME,
        &["us.1099-div.*.box1a", "us.1099-div.*.box2a"],
        |ctx| {
            (ctx.sum_money("us.1099-div.*.box1a") - ctx.sum_money("us.1099-div.*.box2a"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l18",
        "Net profits from business",
        "$0 in Tier 1 (Schedule NJ-BUS-1 guarded in nj.scope)",
        C_INCOME,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "nj.nj1040.l19",
        "Net gains or income from disposition of property",
        "max(0, us.schd.l7 + us.schd.l15) (or sum of 1099-DIV box 2a if Schedule D absent)",
        C_INCOME,
        &["us.schd.l7", "us.schd.l15", "us.1099-div.*.box2a"],
        |ctx| {
            if !ctx.get("us.schd.l15").is_absent() || !ctx.get("us.schd.l7").is_absent() {
                (ctx.get_money("us.schd.l7") + ctx.get_money("us.schd.l15"))
                    .non_negative()
                    .round_dollars()
            } else {
                ctx.sum_money("us.1099-div.*.box2a")
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l20a",
        "Taxable pensions, annuities, and IRA withdrawals",
        "max(0, sum(1099-R.box2a or box1) - nj.retirement.military_pension)",
        C_INCOME,
        &["us.1099-r.*.**", "nj.retirement.military_pension"],
        |ctx| {
            let mut total = Money::ZERO;
            for base in doc_bases(ctx, "1099-r") {
                let box2a_id = format!("{base}.box2a");
                let amt = if !ctx.get(&box2a_id).is_absent() {
                    ctx.get_money(&box2a_id)
                } else {
                    ctx.get_money(&format!("{base}.box1"))
                };
                total += amt.non_negative();
            }
            (total
                - ctx
                    .get_money("nj.retirement.military_pension")
                    .non_negative())
            .non_negative()
            .round_dollars()
        },
    )?;

    for (line, label) in [
        ("21", "Distributive share of partnership income"),
        ("22", "Net pro rata share of S corporation income"),
        (
            "23",
            "Net gains or income from rents, royalties, patents, and copyrights",
        ),
        ("24", "Net gambling winnings"),
        ("25", "Alimony and separate maintenance payments received"),
        ("26", "Other income"),
    ] {
        money_node(
            g,
            format!("nj.nj1040.l{line}"),
            label,
            "$0 in Tier 1",
            C_INCOME,
            &[],
            |_ctx| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "nj.nj1040.l27",
        "Total income",
        "l15 + l16a + l17 + l18 + l19 + l20a + l21 + l22 + l23 + l24 + l25 + l26",
        C_INCOME,
        &[
            "nj.nj1040.l15",
            "nj.nj1040.l16a",
            "nj.nj1040.l17",
            "nj.nj1040.l18",
            "nj.nj1040.l19",
            "nj.nj1040.l20a",
            "nj.nj1040.l21",
            "nj.nj1040.l22",
            "nj.nj1040.l23",
            "nj.nj1040.l24",
            "nj.nj1040.l25",
            "nj.nj1040.l26",
        ],
        |ctx| {
            [
                "nj.nj1040.l15",
                "nj.nj1040.l16a",
                "nj.nj1040.l17",
                "nj.nj1040.l18",
                "nj.nj1040.l19",
                "nj.nj1040.l20a",
                "nj.nj1040.l21",
                "nj.nj1040.l22",
                "nj.nj1040.l23",
                "nj.nj1040.l24",
                "nj.nj1040.l25",
                "nj.nj1040.l26",
            ]
            .iter()
            .map(|id| ctx.get_money(id))
            .sum()
        },
    )?;

    let pe_a = p.clone();
    money_node(
        g,
        "nj.nj1040.l28a",
        "Pension / retirement exclusion",
        "If l27 <= $150,000 and age >= 62 or disabled: min(eligible_l20a, chart_max(status, l27, pct_base = eligible_l20a; PY prorated <= $100k))",
        C_PENSION,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "nj.taxpayer.is_disabled",
            "nj.spouse.is_disabled",
            "nj.nj1040.l20a",
            "nj.nj1040.l27",
            "nj.residency",
            "nj.py.months_resident",
            "us.1099-r.*.**",
        ],
        move |ctx| compute_pension_exclusion_l28a(ctx, &pe_a),
    )?;

    let pe_b = p.clone();
    money_node(
        g,
        "nj.nj1040.l28b",
        "Other retirement income exclusion (Worksheet D / E)",
        "If l27 <= $150,000, age >= 62, and earned/business income <= $3,000: max(0, chart_max(status, l27, pct_base = l27; PY prorated <= $100k) - l28a)",
        C_PENSION,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "nj.nj1040.l15",
            "nj.nj1040.l18",
            "nj.nj1040.l21",
            "nj.nj1040.l22",
            "nj.nj1040.l27",
            "nj.nj1040.l28a",
            "nj.residency",
            "nj.py.months_resident",
        ],
        move |ctx| compute_other_retirement_l28b(ctx, &pe_b),
    )?;

    money_node(
        g,
        "nj.nj1040.l28c",
        "Total exclusion amount",
        "l28a + l28b",
        C_PENSION,
        &["nj.nj1040.l28a", "nj.nj1040.l28b"],
        |ctx| ctx.get_money("nj.nj1040.l28a") + ctx.get_money("nj.nj1040.l28b"),
    )?;

    money_node(
        g,
        "nj.nj1040.l29_full_year",
        "Full-year everywhere New Jersey gross income",
        "max(0, l27 - l28c)",
        C_PENSION,
        &["nj.nj1040.l27", "nj.nj1040.l28c"],
        |ctx| (ctx.get_money("nj.nj1040.l27") - ctx.get_money("nj.nj1040.l28c")).non_negative(),
    )?;

    let mut l29_deps: Vec<&str> = vec![
        "nj.residency",
        "nj.nj1040.l29_full_year",
        "nj.py.resident_gross_income",
    ];
    l29_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "nj.nj1040.l29",
        "New Jersey gross income",
        "Full-year l29_full_year; for part-year residents, nj.py.resident_gross_income (or sum_state_w2_wages(NJ) if non-NJ W-2 present, else l29_full_year)",
        C_PARTYEAR,
        &l29_deps,
        |ctx| {
            if ResidencyMode::from_ctx(ctx) == ResidencyMode::PartYearResident {
                if !ctx.get("nj.py.resident_gross_income").is_absent() {
                    return ctx
                        .get_money("nj.py.resident_gross_income")
                        .non_negative()
                        .round_dollars();
                }
                let has_non_nj_w2 = ctx.query("us.w2.*.box15").into_iter().any(|(_, v)| {
                    v.as_str().is_some_and(|st| {
                        let trimmed = st.trim();
                        !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("NJ")
                    })
                });
                if has_non_nj_w2 {
                    return sum_state_w2_wages(ctx, "NJ").non_negative().round_dollars();
                }
            }
            ctx.get_money("nj.nj1040.l29_full_year")
        },
    )
}

fn register_nj_nonresident(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "nj.nj1040nr.l29a",
        "Nonresident gross income (Column A — everywhere)",
        "nj.nj1040nr.l29a_override if present, else nj.nj1040.l29 ($0 if not nonresident)",
        C_NR,
        &["nj.residency", "nj.nj1040nr.l29a_override", "nj.nj1040.l29"],
        |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Money::ZERO;
            }
            if !ctx.get("nj.nj1040nr.l29a_override").is_absent() {
                ctx.get_money("nj.nj1040nr.l29a_override")
                    .non_negative()
                    .round_dollars()
            } else {
                ctx.get_money("nj.nj1040.l29")
            }
        },
    )?;

    let mut l29b_deps: Vec<&str> = vec![
        "nj.residency",
        "nj.nr.domicile_state",
        "nj.nr.nj_wages",
        "nj.nr.nj_other_income",
    ];
    l29b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    let p_nr_wages = p.clone();
    money_node(
        g,
        "nj.nj1040nr.l29b",
        "Nonresident New Jersey-source gross income (Column B)",
        "nj_wages (default $0 if PA reciprocity else sum_state_w2_wages(NJ)) + nj_other_income",
        C_NR,
        &l29b_deps,
        move |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Money::ZERO;
            }
            let nj_wages = if !ctx.get("nj.nr.nj_wages").is_absent() {
                ctx.get_money("nj.nr.nj_wages")
                    .non_negative()
                    .round_dollars()
            } else {
                let domicile = ctx.get_str("nj.nr.domicile_state").unwrap_or("").trim();
                let reciprocal = !domicile.is_empty()
                    && (is_wage_reciprocal("nj", domicile)
                        || p_nr_wages
                            .nonresident
                            .reciprocal_wage_states
                            .iter()
                            .any(|s| s.eq_ignore_ascii_case(domicile)));
                if reciprocal {
                    Money::ZERO
                } else {
                    sum_state_w2_wages(ctx, "NJ").non_negative().round_dollars()
                }
            };
            let nj_other = ctx
                .get_money("nj.nr.nj_other_income")
                .non_negative()
                .round_dollars();
            (nj_wages + nj_other).non_negative().round_dollars()
        },
    )?;

    let med_rate_nr = p.medical_deduction.agi_floor_rate;
    money_node(
        g,
        "nj.nj1040nr.l39",
        "Nonresident everywhere taxable income",
        "max(0, l29a - (l30 + medical_deduction_nr))",
        C_NR,
        &[
            "nj.residency",
            "nj.nj1040nr.l29a",
            "nj.nj1040.l30",
            "nj.medical_expenses",
            "us.scha.l1",
        ],
        move |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Money::ZERO;
            }
            let l29a = ctx.get_money("nj.nj1040nr.l29a");
            let expenses = if !ctx.get("nj.medical_expenses").is_absent() {
                ctx.get_money("nj.medical_expenses")
            } else {
                ctx.get_money("us.scha.l1")
            }
            .non_negative();
            let med_floor = l29a.mul_rate_dollars(med_rate_nr);
            let l31_nr = (expenses - med_floor).non_negative().round_dollars();
            let l38_nr = ctx.get_money("nj.nj1040.l30") + l31_nr;
            (l29a - l38_nr).non_negative()
        },
    )?;

    let p_nr40 = p.clone();
    money_node(
        g,
        "nj.nj1040nr.l40",
        "Nonresident base tax on everywhere taxable income",
        "$0 if l29a <= filing threshold, else Table A/B(l39)",
        C_NR,
        &[
            "nj.residency",
            "us.filing_status",
            "nj.nj1040nr.l29a",
            "nj.nj1040nr.l39",
        ],
        move |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let l29a = ctx.get_money("nj.nj1040nr.l29a");
            if l29a <= p_nr40.filing_threshold.for_status(status) {
                return Money::ZERO;
            }
            let ti = ctx.get_money("nj.nj1040nr.l39");
            compute_nj_tax(&p_nr40, status, ti)
        },
    )?;

    let p_nr41 = p.clone();
    rate_node(
        g,
        "nj.nj1040nr.l41",
        "Nonresident New Jersey income percentage",
        "round_places(l29b / l29a, 4) uncapped above 1.0000 (0.0000 if l29b <= 0 or l29a <= 0)",
        C_NR,
        &["nj.residency", "nj.nj1040nr.l29b", "nj.nj1040nr.l29a"],
        move |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Rate::ZERO;
            }
            compute_apportionment_ratio(
                ctx.get_money("nj.nj1040nr.l29b"),
                ctx.get_money("nj.nj1040nr.l29a"),
                ApportionmentRatioConfig {
                    decimal_places: p_nr41.nonresident.nr_ratio_decimal_places,
                    cap_at_one: p_nr41.nonresident.nr_ratio_cap_at_one,
                },
            )
        },
    )?;

    money_node(
        g,
        "nj.nj1040nr.l42",
        "Nonresident New Jersey tax",
        "round_dollars(l40 * l41)",
        C_NR,
        &["nj.residency", "nj.nj1040nr.l40", "nj.nj1040nr.l41"],
        |ctx| {
            if ResidencyMode::from_ctx(ctx) != ResidencyMode::Nonresident {
                return Money::ZERO;
            }
            let l40 = ctx.get_money("nj.nj1040nr.l40");
            let l41 = ctx.get_rate("nj.nj1040nr.l41").unwrap_or(Rate::ZERO);
            tax_base_then_prorate(l40, l41, true)
        },
    )
}

fn register_nj_deductions_tax_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "nj.nj1040.l30",
        "Total exemption amount",
        "nj.nj1040.l13 (prorated for part-year residents)",
        C_NJ1040,
        &["nj.nj1040.l13"],
        |ctx| ctx.get_money("nj.nj1040.l13"),
    )?;

    let med_rate = p.medical_deduction.agi_floor_rate;
    money_node(
        g,
        "nj.nj1040.l31",
        "Medical expenses deduction",
        "max(0, medical_expenses - 2% * nj.nj1040.l29)",
        C_MEDICAL,
        &["nj.medical_expenses", "us.scha.l1", "nj.nj1040.l29"],
        move |ctx| {
            let expenses = if !ctx.get("nj.medical_expenses").is_absent() {
                ctx.get_money("nj.medical_expenses")
            } else {
                ctx.get_money("us.scha.l1")
            }
            .non_negative();
            let floor = ctx.get_money("nj.nj1040.l29").mul_rate_dollars(med_rate);
            (expenses - floor).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l38",
        "Total exemptions and deductions",
        "l30 + l31",
        C_NJ1040,
        &["nj.nj1040.l30", "nj.nj1040.l31"],
        |ctx| ctx.get_money("nj.nj1040.l30") + ctx.get_money("nj.nj1040.l31"),
    )?;

    money_node(
        g,
        "nj.nj1040.l39",
        "Taxable income before property tax deduction",
        "max(0, l29 - l38)",
        C_NJ1040,
        &["nj.nj1040.l29", "nj.nj1040.l38"],
        |ctx| (ctx.get_money("nj.nj1040.l29") - ctx.get_money("nj.nj1040.l38")).non_negative(),
    )?;

    let prop_coj_deps: &[&str] = &[
        "nj.residency",
        "nj.py.months_resident",
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.taxpayer.is_blind",
        "us.spouse.is_blind",
        "nj.taxpayer.is_disabled",
        "nj.spouse.is_disabled",
        "nj.nj1040.l29_full_year",
        "nj.nj1040.l29",
        "nj.nj1040.l39",
        "nj.property_tax.residency_type",
        "nj.property_tax.taxes_paid",
        "nj.property_tax.rent_paid",
        "nj.property_tax.mfs_same_home",
        "nj.other_state_credit_claimed",
        "nj.ostc.other_state",
        "nj.ostc.qualifying_income",
        "nj.ostc.tax_paid",
        "nj.ostc.is_local_wage_tax",
        "nj.ostc.non_wage_income",
    ];

    let p_40a = p.clone();
    money_node(
        g,
        "nj.nj1040.l40a",
        "Total property taxes (or 18% of rent) paid",
        "taxes_paid + 18% * rent_paid (halved if MFS same home) when full-year income > filing threshold and resident/part-year",
        C_PROPTAX,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_40a).l40a,
    )?;

    let p_41 = p.clone();
    money_node(
        g,
        "nj.nj1040.l41",
        "Property tax deduction",
        "Worksheet H / Worksheet I: min(l40a, $15,000/$7,500) when net savings >= prorated $50/$25 credit ($0 for nonresidents)",
        C_PROPTAX,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_41).l41_deduction,
    )?;

    let p_coj3 = p.clone();
    rate_node(
        g,
        "nj.coj.l3",
        "Schedule NJ-COJ maximum credit ratio",
        "clamp_unit(round_places(min(l1, l2) / l2, 6))",
        C_COJ,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_coj3).coj_ratio,
    )?;

    let p_coja = p.clone();
    money_node(
        g,
        "nj.coj.col_a.l9",
        "Schedule NJ-COJ credit (Column A — with property tax deduction)",
        "min(box_9a, round_dollars(tax(max(0, l39 - prop_ded)) * coj_l3), tax_A)",
        C_COJ,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_coja).col_a_coj,
    )?;

    let p_cojb = p.clone();
    money_node(
        g,
        "nj.coj.col_b.l9",
        "Schedule NJ-COJ credit (Column B — without property tax deduction)",
        "min(box_9a, round_dollars(tax(l39) * coj_l3), tax_B)",
        C_COJ,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_cojb).col_b_coj,
    )?;

    let p_wsi4 = p.clone();
    money_node(
        g,
        "nj.worksheet_i.l4",
        "Worksheet I net tax savings of property tax deduction",
        "(tax_B - coj_B) - (tax_A - coj_A)",
        C_COJ,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_wsi4).worksheet_i_l4,
    )?;

    money_node(
        g,
        "nj.nj1040.l42",
        "New Jersey taxable income",
        "max(0, l39 - l41)",
        C_NJ1040,
        &["nj.nj1040.l39", "nj.nj1040.l41"],
        |ctx| (ctx.get_money("nj.nj1040.l39") - ctx.get_money("nj.nj1040.l41")).non_negative(),
    )?;

    let p_43 = p.clone();
    money_node(
        g,
        "nj.nj1040.l43",
        "Tax on New Jersey taxable income",
        "2026 NJ Tax Table ($50-bin midpoint below $100,000) or Table A/B Rate Schedules ($100,000+)",
        C_TAX,
        &["us.filing_status", "nj.nj1040.l42"],
        move |ctx| {
            let ti = ctx.get_money("nj.nj1040.l42");
            compute_nj_tax(&p_43, FilingStatus::from_ctx(ctx), ti)
        },
    )?;

    let p_44 = p.clone();
    money_node(
        g,
        "nj.nj1040.l44",
        "Credit for income taxes paid to other jurisdictions",
        "Schedule NJ-COJ credit from selected Worksheet I column ($0 if nonresident, <= threshold, or disallowed PA state wage tax)",
        C_COJ,
        prop_coj_deps,
        move |ctx| {
            let res = evaluate_prop_tax_and_coj(ctx, &p_44);
            if res.disallowed_nonresident_coj {
                ctx.emit_error(
                    "Nonresidents filing Form NJ-1040NR cannot claim the Schedule NJ-COJ credit for taxes paid to other jurisdictions (Form NJ-1040 Line 44).",
                    vec![
                        "nj.nj1040.l44".into(),
                        "nj.other_state_credit_claimed".into(),
                    ],
                    Some(C_COJ.into()),
                );
            } else if res.disallowed_pa_wage_coj {
                ctx.emit_error(
                    "Schedule NJ-COJ credit is disallowed for Pennsylvania state personal income tax on wages under the PA/NJ Reciprocal Agreement (set nj.ostc.is_local_wage_tax = true for Philadelphia/municipal wage tax or nj.ostc.non_wage_income = true for non-wage PA income).",
                    vec!["nj.nj1040.l44".into(), "nj.ostc.other_state".into()],
                    Some(C_COJ.into()),
                );
            }
            res.l44_coj
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l45",
        "Balance of tax",
        "max(0, l43 - l44)",
        C_NJ1040,
        &["nj.nj1040.l43", "nj.nj1040.l44"],
        |ctx| (ctx.get_money("nj.nj1040.l43") - ctx.get_money("nj.nj1040.l44")).non_negative(),
    )?;

    money_node(
        g,
        "nj.nj1040.l50",
        "Balance of tax after credits",
        "nj.nj1040.l45",
        C_NJ1040,
        &["nj.nj1040.l45"],
        |ctx| ctx.get_money("nj.nj1040.l45"),
    )?;

    let ft_54 = p.filing_threshold.clone();
    money_node(
        g,
        "nj.nj1040.l54",
        "Total tax due",
        "$0 if full-year everywhere income <= filing threshold ($10,000/$20,000); else nj.nj1040nr.l42 for nonresidents or nj.nj1040.l50 for residents/part-year",
        C_PAYMENTS,
        &[
            "nj.residency",
            "us.filing_status",
            "nj.nj1040.l29_full_year",
            "nj.nj1040.l50",
            "nj.nj1040nr.l29a",
            "nj.nj1040nr.l42",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let threshold = ft_54.for_status(status);
            if ResidencyMode::from_ctx(ctx) == ResidencyMode::Nonresident {
                if ctx.get_money("nj.nj1040nr.l29a") <= threshold {
                    Money::ZERO
                } else {
                    ctx.get_money("nj.nj1040nr.l42")
                }
            } else if ctx.get_money("nj.nj1040.l29_full_year") <= threshold {
                Money::ZERO
            } else {
                ctx.get_money("nj.nj1040.l50")
            }
        },
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "nj.nj1040.l55",
        "Total New Jersey income tax withheld",
        "sum_state_w2_withholding(NJ) + sum_state_1099_withholding(NJ)",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "NJ") + sum_state_1099_withholding(ctx, "NJ"))
                .round_dollars()
        },
    )?;

    let p_56 = p.clone();
    money_node(
        g,
        "nj.nj1040.l56",
        "Property tax credit",
        "Worksheet H / Worksheet I: $50 ($25 MFS same home, prorated for part-year) when eligible and deduction not taken ($0 for nonresidents)",
        C_PROPTAX,
        prop_coj_deps,
        move |ctx| evaluate_prop_tax_and_coj(ctx, &p_56).l56_credit,
    )?;

    money_node(
        g,
        "nj.nj1040.l57",
        "New Jersey estimated payments and credit from 2025 return",
        "nj.estimated_payments",
        C_PAYMENTS,
        &["nj.estimated_payments"],
        |ctx| {
            ctx.get_money("nj.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l66",
        "Total withholdings, credits, and payments",
        "l55 + l56 + l57",
        C_PAYMENTS,
        &["nj.nj1040.l55", "nj.nj1040.l56", "nj.nj1040.l57"],
        |ctx| {
            ctx.get_money("nj.nj1040.l55")
                + ctx.get_money("nj.nj1040.l56")
                + ctx.get_money("nj.nj1040.l57")
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l67",
        "Tax you owe",
        "max(0, l54 - l66)",
        C_PAYMENTS,
        &["nj.nj1040.l54", "nj.nj1040.l66"],
        |ctx| (ctx.get_money("nj.nj1040.l54") - ctx.get_money("nj.nj1040.l66")).non_negative(),
    )?;

    money_node(
        g,
        "nj.nj1040.l68",
        "Overpayment",
        "max(0, l66 - l54)",
        C_PAYMENTS,
        &["nj.nj1040.l66", "nj.nj1040.l54"],
        |ctx| (ctx.get_money("nj.nj1040.l66") - ctx.get_money("nj.nj1040.l54")).non_negative(),
    )?;

    money_node(
        g,
        "nj.nj1040.l78",
        "Total adjustments to tax due/overpayment amount",
        "$0 in Tier 1",
        C_NJ1040,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "nj.nj1040.l79",
        "Balance due",
        "l67 + l78 if l67 > 0 else $0",
        C_NJ1040,
        &["nj.nj1040.l67", "nj.nj1040.l78"],
        |ctx| {
            let l67 = ctx.get_money("nj.nj1040.l67");
            if l67 > Money::ZERO {
                l67 + ctx.get_money("nj.nj1040.l78")
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l80",
        "Refund amount",
        "max(0, l68 - l78) if l68 > 0 else $0",
        C_NJ1040,
        &["nj.nj1040.l68", "nj.nj1040.l78"],
        |ctx| {
            let l68 = ctx.get_money("nj.nj1040.l68");
            if l68 > Money::ZERO {
                (l68 - ctx.get_money("nj.nj1040.l78")).non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "nj.summary.agi",
        "New Jersey Gross Income",
        "nj.nj1040nr.l29a for nonresidents, else nj.nj1040.l29",
        C_NJ1040,
        &["nj.residency", "nj.nj1040.l29", "nj.nj1040nr.l29a"],
        |ctx| {
            if ResidencyMode::from_ctx(ctx) == ResidencyMode::Nonresident {
                ctx.get_money("nj.nj1040nr.l29a")
            } else {
                ctx.get_money("nj.nj1040.l29")
            }
        },
    )?;

    money_node(
        g,
        "nj.summary.total_tax",
        "New Jersey total tax",
        "nj.nj1040.l54",
        C_PAYMENTS,
        &["nj.nj1040.l54"],
        |ctx| ctx.get_money("nj.nj1040.l54"),
    )?;

    money_node(
        g,
        "nj.summary.refund_or_owed",
        "New Jersey refund or amount owed",
        "nj.nj1040.l66 - nj.nj1040.l54",
        C_PAYMENTS,
        &["nj.nj1040.l66", "nj.nj1040.l54"],
        |ctx| ctx.get_money("nj.nj1040.l66") - ctx.get_money("nj.nj1040.l54"),
    )
}

fn register_nj_scope(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let eitc_cite = p.nj_eitc.source.clone();
    let ctc_cite = p.nj_child_tax_credit.source.clone();
    let ctc_max_ti = p.nj_child_tax_credit.max_taxable_income;
    let ctc_max_age = p.nj_child_tax_credit.max_child_age_dec31;

    node(
        g,
        "nj.scope",
        "New Jersey Tier 1 & Tier 2 scope gate",
        "Validates residency mode, dual-status part-year guard, NJEITC, NJ CTC, Child & Dependent Care Credit, business income, health coverage, and unsupported flags",
        C_NJ1040,
        &[
            "nj.residency",
            "nj.py.has_nonresident_nj_income",
            "nj.health_coverage.uninsured",
            "nj.unsupported.*",
            "nj.nj1040.l15",
            "nj.nj1040.l18",
            "nj.nj1040.l20a",
            "nj.nj1040.l21",
            "nj.nj1040.l22",
            "nj.nj1040.l27",
            "nj.nj1040.l42",
            "nj.taxpayer.is_disabled",
            "nj.spouse.is_disabled",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l27a",
            "us.dependents.total",
            "us.dependents.count",
            "us.person.*.dob",
            "us.f2441.l11",
            "us.schc.l31",
            "us.sch1.l5",
            "us.schf.l34",
        ],
        move |ctx| {
            let mut in_scope = true;
            let mut emitted: BTreeSet<String> = BTreeSet::new();
            let res_mode = ResidencyMode::from_ctx(ctx);

            if res_mode == ResidencyMode::Unsupported {
                let res = ctx.get_str("nj.residency").unwrap_or("");
                in_scope = false;
                emitted.insert("nj.nonresident_part_year".into());
                ctx.emit_unsupported(
                    format!(
                        "Unrecognized New Jersey residency status {res:?} is outside supported scope"
                    ),
                    vec!["nj.nonresident_part_year".into()],
                    Some("nj-dot.nj1040i.2025 p.7; nj-dot.nj1040nri.2025".into()),
                );
            }

            if res_mode == ResidencyMode::PartYearResident
                && ctx.get_bool("nj.py.has_nonresident_nj_income")
            {
                in_scope = false;
                emitted.insert("nj.py_dual_return".into());
                ctx.emit_unsupported(
                    "Part-year New Jersey residents with NJ-source income during the nonresident period require both Form NJ-1040 and Form NJ-1040NR (outside Tier 2 scope)",
                    vec!["nj.py_dual_return".into()],
                    Some("nj-dot.nj1040i.2025 p.7".into()),
                );
            }

            if ctx.get_bool("nj.health_coverage.uninsured") {
                in_scope = false;
                emitted.insert("nj.shared_responsibility_payment".into());
                ctx.emit_unsupported(
                    "New Jersey Shared Responsibility Payment (Form NJ-1040 Lines 53a-53c) is outside Tier 1 scope",
                    vec!["nj.shared_responsibility_payment".into()],
                    Some("nj-dot.nj1040.2025 p.3 Lines 53a-53c".into()),
                );
            }

            let status = FilingStatus::from_ctx(ctx);

            if res_mode != ResidencyMode::Nonresident
                && ctx.get_money("us.f1040.l27a") > Money::ZERO
            {
                in_scope = false;
                emitted.insert("nj.eitc".into());
                ctx.emit_unsupported(
                    "New Jersey Earned Income Tax Credit (Form NJ-1040 Line 58) is outside Tier 1 scope",
                    vec!["nj.eitc".into()],
                    Some(eitc_cite.clone()),
                );
            }

            let l42 = ctx.get_money("nj.nj1040.l42");
            let has_young_dep = dependent_total(ctx) > 0
                && ctx.query("us.person.*.dob").into_iter().any(|(_, v)| {
                    v.as_date()
                        .is_some_and(|dob| (0..=ctc_max_age).contains(&dob.age_on(2026, 12, 31)))
                });
            if res_mode != ResidencyMode::Nonresident
                && status != FilingStatus::Mfs
                && l42 <= ctc_max_ti
                && has_young_dep
            {
                in_scope = false;
                emitted.insert("nj.child_tax_credit".into());
                ctx.emit_unsupported(
                    "New Jersey Child Tax Credit (Form NJ-1040 Line 65, qualifying child age <= 5 and taxable income <= $80,000) is outside Tier 1 scope",
                    vec!["nj.child_tax_credit".into()],
                    Some(ctc_cite.clone()),
                );
            }

            if res_mode != ResidencyMode::Nonresident
                && status != FilingStatus::Mfs
                && l42 <= Money::from_dollars(150_000)
                && ctx.get_money("us.f2441.l11") > Money::ZERO
            {
                in_scope = false;
                emitted.insert("nj.child_dependent_care_credit".into());
                ctx.emit_unsupported(
                    "New Jersey Child and Dependent Care Credit (Form NJ-1040 Line 64, Worksheet J) is outside Tier 1 scope",
                    vec!["nj.child_dependent_care_credit".into()],
                    Some("nj-dot.nj1040i.2025 Line 64 Worksheet J".into()),
                );
            }

            if ctx.get_money("us.schc.l31") != Money::ZERO
                || ctx.get_money("us.sch1.l5") != Money::ZERO
                || ctx.get_money("us.schf.l34") != Money::ZERO
            {
                in_scope = false;
                emitted.insert("nj.business_income".into());
                ctx.emit_unsupported(
                    "New Jersey Schedule NJ-BUS-1/2 business, rental, and pass-through income/losses are outside Tier 1 scope",
                    vec!["nj.business_income".into()],
                    Some("nj-dot.nj1040i.2025 Lines 18, 21-23".into()),
                );
            }

            for (key, val) in ctx.query("nj.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    let mapped = map_unsupported_id(key);
                    if emitted.insert(mapped.clone()) {
                        ctx.emit_unsupported(
                            format!("{mapped} is outside supported New Jersey Tier 1 scope"),
                            vec![mapped],
                            Some(C_NJ1040.into()),
                        );
                    }
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// New Jersey TY2026 [`StateModule`] (`Form NJ-1040`, `Form NJ-1040NR`, `Schedule NJ-COJ`).
#[derive(Debug, Clone, Copy, Default)]
pub struct NewJersey2026;

impl StateModule for NewJersey2026 {
    fn state_code(&self) -> &str {
        "nj"
    }

    fn display_name(&self) -> &str {
        "New Jersey"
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
        Some("nj.nj1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "nj.nj1040",
                "Form NJ-1040 — New Jersey Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "nj.nj1040nr",
                "Form NJ-1040NR — New Jersey Nonresident Income Tax Return",
            ),
            StateFormMeta::new(
                "nj.coj",
                "Schedule NJ-COJ — Credit for Income or Wage Taxes Paid to Other Jurisdiction",
            ),
            StateFormMeta::new(
                "nj.sch_njdop",
                "Schedule NJ-DOP — Net Gains or Income From Disposition of Property",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("nj.summary.total_tax".into()),
            refund_or_owed_line: Some("nj.summary.refund_or_owed".into()),
            agi_line: Some("nj.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // TY2026 paper PDF export is disabled pending 2026 AcroForm field-map verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // Mailing addresses verified against nj-dot.nj1040i.2026 pp.49, 53.
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let balance_due = m("nj.nj1040.l79") > Money::ZERO || m("nj.nj1040.l67") > Money::ZERO;
        let mailing_address = if balance_due {
            vec![
                "State of New Jersey".to_string(),
                "Division of Taxation".to_string(),
                "Revenue Processing Center - Payments".to_string(),
                "PO Box 111".to_string(),
                "Trenton NJ 08645-0111".to_string(),
            ]
        } else {
            vec![
                "State of New Jersey".to_string(),
                "Division of Taxation".to_string(),
                "Revenue Processing Center - Refunds".to_string(),
                "PO Box 555".to_string(),
                "Trenton NJ 08647-0555".to_string(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form NJ-1040 PDF export is disabled pending 2026 AcroForm field-map verification.".to_string(),
            "Enclose W-2, W-2G, and 1099 forms showing New Jersey income tax withheld.".to_string(),
            "Mailing addresses verified against 2026 Form NJ-1040 Instructions pp.49, 53 (nj-dot.nj1040i.2026).".to_string(),
        ];
        if balance_due {
            attachments.push(
                "Make check payable to \"State of New Jersey - TGI\" and enclose Form NJ-1040-V."
                    .to_string(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        graph.register_batch(|g| {
            register_nj_exemptions(g, p)?;
            register_nj_income_and_exclusions(g, p)?;
            register_nj_nonresident(g, p)?;
            register_nj_deductions_tax_and_summary(g, p)?;
            register_nj_scope(g, p)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "nj", "New Jersey", C_NJ1040, false);
        register_tier2_ostc_interview(registry, "nj", "New Jersey", C_COJ);

        for (fact, kind, label, help, cite) in [
            (
                "nj.taxpayer.is_veteran",
                QuestionKind::Bool,
                "Taxpayer is an honorably discharged U.S. military veteran",
                "Qualifies for the $6,000 New Jersey veteran exemption (Form NJ-1040 Line 9).",
                C_EXEMPTIONS,
            ),
            (
                "nj.spouse.is_veteran",
                QuestionKind::Bool,
                "Spouse is an honorably discharged U.S. military veteran",
                "Qualifies for an additional $6,000 New Jersey veteran exemption on a joint return.",
                C_EXEMPTIONS,
            ),
            (
                "nj.taxpayer.is_disabled",
                QuestionKind::Bool,
                "Taxpayer was permanently and totally disabled on Dec 31, 2026",
                "Qualifies for the $1,000 blind/disabled exemption (Line 8).",
                C_EXEMPTIONS,
            ),
            (
                "nj.spouse.is_disabled",
                QuestionKind::Bool,
                "Spouse was permanently and totally disabled on Dec 31, 2026",
                "Qualifies for an additional $1,000 blind/disabled exemption on a joint return.",
                C_EXEMPTIONS,
            ),
            (
                "nj.dependents.college_count",
                QuestionKind::Count,
                "Dependents under age 22 attending college full-time",
                "Qualifies for an additional $1,000 exemption per qualifying college dependent (Line 12).",
                C_EXEMPTIONS,
            ),
            (
                "nj.interest.non_nj_muni",
                QuestionKind::Money,
                "Non-New Jersey municipal/state bond interest",
                "Tax-exempt federally but taxable on Form NJ-1040 Line 16a.",
                C_INCOME,
            ),
            (
                "nj.interest.nj_exempt",
                QuestionKind::Money,
                "New Jersey municipal/state bond interest",
                "Exempt from New Jersey tax; reported on Line 16b.",
                C_INCOME,
            ),
            (
                "nj.retirement.military_pension",
                QuestionKind::Money,
                "Exempt U.S. military pension / survivor benefits included on 1099-R",
                "U.S. military pensions and survivor benefits are excluded from NJ Line 20a.",
                C_INCOME,
            ),
            (
                "nj.medical_expenses",
                QuestionKind::Money,
                "Unreimbursed medical and dental expenses (NJ override)",
                "Optional override for NJ Worksheet F medical deduction (> 2% of NJ Gross Income); defaults to Schedule A Line 1.",
                C_MEDICAL,
            ),
            (
                "nj.property_tax.taxes_paid",
                QuestionKind::Money,
                "New Jersey property taxes paid on principal residence",
                "Used for Worksheet H / Worksheet I Property Tax Deduction ($15,000 cap) or Credit ($50).",
                C_PROPTAX,
            ),
            (
                "nj.property_tax.rent_paid",
                QuestionKind::Money,
                "New Jersey rent paid on principal residence",
                "18% of rent paid is treated as property taxes for Worksheet H / Worksheet I.",
                C_PROPTAX,
            ),
            (
                "nj.property_tax.mfs_same_home",
                QuestionKind::Bool,
                "Married Filing Separately maintaining the same principal residence",
                "Halves the Property Tax Deduction cap ($7,500) and Credit ($25) per Worksheet H / Worksheet I.",
                C_PROPTAX,
            ),
            (
                "nj.health_coverage.uninsured",
                QuestionKind::Bool,
                "Did any household member lack minimum essential health coverage in 2026?",
                "If true, triggers NJ Shared Responsibility Payment boundary (Lines 53a-53c).",
                C_NJ1040,
            ),
            (
                "nj.nr.domicile_state",
                QuestionKind::Text,
                "Nonresident domicile state code (Form NJ-1040NR)",
                "Two-letter USPS state code of domicile; Pennsylvania residents are exempt from NJ tax on NJ W-2 wages under PA/NJ reciprocity.",
                C_NR,
            ),
            (
                "nj.nr.nj_wages",
                QuestionKind::Money,
                "New Jersey-source W-2 wages override (Form NJ-1040NR Line 15 Col B)",
                "Optional override; defaults to $0 for PA residents or sum of NJ W-2 Box 16 wages.",
                C_NR,
            ),
            (
                "nj.nr.nj_other_income",
                QuestionKind::Money,
                "New Jersey-source non-wage income (Form NJ-1040NR Lines 16-26 Col B)",
                "NJ-source interest, dividends, capital gains, or other taxable non-wage income.",
                C_NR,
            ),
            (
                "nj.nj1040nr.l29a_override",
                QuestionKind::Money,
                "Everywhere gross income override (Form NJ-1040NR Line 29 Col A)",
                "Optional override for NJ-1040NR Column A everywhere gross income; defaults to nj.nj1040.l29.",
                C_NR,
            ),
            (
                "nj.py.months_resident",
                QuestionKind::Count,
                "Months of New Jersey residence during 2026 (1-12)",
                "Used to prorate part-year NJ exemptions and the Property Tax Credit (15+ days counts as 1 month).",
                C_PARTYEAR,
            ),
            (
                "nj.py.resident_gross_income",
                QuestionKind::Money,
                "New Jersey gross income earned while a NJ resident (part-year override)",
                "Optional override; defaults to NJ W-2 wages when non-NJ W-2s are present, or full everywhere income.",
                C_PARTYEAR,
            ),
            (
                "nj.py.has_nonresident_nj_income",
                QuestionKind::Bool,
                "Did you also have New Jersey-source income while a nonresident during 2026?",
                "Requires filing both part-year Form NJ-1040 and Form NJ-1040NR (outside Tier 2 scope).",
                C_PARTYEAR,
            ),
            (
                "nj.ostc.non_wage_income",
                QuestionKind::Bool,
                "Other-state tax credit is on non-wage income (Schedule NJ-COJ)",
                "Allows Schedule NJ-COJ credit on Pennsylvania non-wage income not covered by PA/NJ wage reciprocity.",
                C_COJ,
            ),
            (
                "nj.ostc.is_local_wage_tax",
                QuestionKind::Bool,
                "Other-state tax paid is a municipal/local wage tax (e.g., Philadelphia Wage Tax)",
                "Philadelphia and eligible municipal wage taxes qualify for Schedule NJ-COJ credit even for PA wages.",
                C_COJ,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "nj", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }

        registry.register_question(
            QuestionDef::new(
                "nj.property_tax.residency_type",
                QuestionKind::Choice,
                "nj",
                "New Jersey principal residence homeowner/tenant status",
            )
            .with_choices(vec![
                Choice::new("none", "Neither homeowner nor tenant"),
                Choice::new("homeowner", "Homeowner"),
                Choice::new("tenant", "Tenant (renter)"),
                Choice::new("both", "Both homeowner and tenant during 2026"),
            ])
            .with_citation(C_PROPTAX),
        );
    }
}

/// Builds the New Jersey TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NewJersey2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Severity};

    fn setup_nj_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn params_load_and_verify_ty2026_values() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.tax_brackets.mfj.len(), 8);
        assert_eq!(p.filing_threshold.single, Money::from_dollars(10_000));
        assert_eq!(p.filing_threshold.mfj, Money::from_dollars(20_000));
        assert_eq!(
            p.pension_exclusion.income_cliff,
            Money::from_dollars(150_000)
        );
        assert_eq!(
            p.pension_exclusion.tier1_cap.mfj,
            Money::from_dollars(100_000)
        );
        assert_eq!(
            p.nj_child_tax_credit.tier1_amount,
            Money::from_dollars(1_250)
        );
        assert_eq!(p.nj_child_tax_credit.tier5_amount, Money::from_dollars(250));
        assert_eq!(p.nonresident.nr_ratio_decimal_places, 4);
        assert!(!p.nonresident.nr_ratio_cap_at_one);
        assert_eq!(p.part_year.months_in_year, 12);
        assert_eq!(p.schedule_coj.ratio_decimal_places, 6);
        assert!(p.schedule_coj.cap_at_one);
        assert!(p.schedule_coj.round_credit_to_dollars);
        let bad = PARAMS_TOML.replace("income_cliff", "cliff_limit");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn forms_and_tier2_interview_questions_registered() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"nj.nj1040".to_string()));
        assert!(form_ids.contains(&"nj.nj1040nr".to_string()));
        assert!(form_ids.contains(&"nj.coj".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "nj.ostc.other_state",
            "nj.ostc.qualifying_income",
            "nj.ostc.tax_paid",
            "nj.ostc.non_wage_income",
            "nj.ostc.is_local_wage_tax",
            "nj.nr.domicile_state",
            "nj.nr.nj_wages",
            "nj.nr.nj_other_income",
            "nj.nj1040nr.l29a_override",
            "nj.py.months_resident",
            "nj.py.resident_gross_income",
            "nj.py.has_nonresident_nj_income",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }
    }

    #[test]
    fn tax_table_under_100k_and_pension_exclusion_work() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("nj.nj1040", &Graph::new()), Some(false));

        let p = Params::load();
        // Verify printed 2026 NJ Tax Table rows (nj-dot.nj1040i.2026 pp.54, 59, 62)
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(39_875)),
            Money::from_dollars(713)
        );
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Mfj, Money::from_dollars(39_875)),
            Money::from_dollars(628)
        );
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(53_500)),
            Money::from_dollars(1_465)
        );
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(59_680)),
            Money::from_dollars(1_805)
        );
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(99_000)),
            Money::from_dollars(4_182)
        );

        let mut g = setup_nj_graph();
        g.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1988, 5, 1)));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(65_000)));
        g.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(65_000)));

        // No Info or Unsupported diagnostic below $100k now that 2026 Tax Table is verified
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Info | Severity::Unsupported))
        );

        // Age 62+ with $10,000 pension/IRA income and l27 = $75,000 <= $100,000 -> full $10,000 l28a exclusion
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 5, 1)));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(10_000)),
        );
        assert_eq!(
            g.get_value("nj.nj1040.l28a").as_money(),
            Some(Money::from_dollars(10_000))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Above $150,000 cliff -> $0 pension exclusion
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(160_000)));
        assert_eq!(g.get_value("nj.nj1040.l28a").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn pension_exclusion_uses_l20a_for_l28a_l27_for_l28b_and_prorates_part_year() {
        // 1. MFJ age 65, l27 = $110,000 ($90k wages + $20k 1099-R l20a) -> l28a = $10,000 (50% * $20k), l28b = $0
        let mut g1 = setup_nj_graph();
        g1.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g1.set_value("us.filing_status", Value::Enum("mfj".into()));
        g1.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 6, 1)));
        g1.set_value("us.spouse.dob", Value::Date(Date::new(1961, 8, 1)));
        g1.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(90_000)));
        g1.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g1.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(90_000)));
        g1.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(20_000)),
        );
        assert_eq!(
            g1.get_value("nj.nj1040.l27").as_money(),
            Some(Money::from_dollars(110_000))
        );
        assert_eq!(
            g1.get_value("nj.nj1040.l28a").as_money(),
            Some(Money::from_dollars(10_000))
        );
        assert_eq!(g1.get_value("nj.nj1040.l28b").as_money(), Some(Money::ZERO));

        // 2. MFJ age 65, l27 = $110,000 ($0 wages + $20k 1099-R l20a + $90k interest)
        //    -> l28a = $10,000 (50% * $20k), l28b = $45,000 (50% * $110k - $10k), l28c = $55,000
        let mut g2 = setup_nj_graph();
        g2.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 6, 1)));
        g2.set_value("us.spouse.dob", Value::Date(Date::new(1961, 8, 1)));
        g2.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(20_000)),
        );
        g2.set_value(
            "us.1099-int.0.box1",
            Value::Money(Money::from_dollars(90_000)),
        );
        assert_eq!(
            g2.get_value("nj.nj1040.l27").as_money(),
            Some(Money::from_dollars(110_000))
        );
        assert_eq!(
            g2.get_value("nj.nj1040.l28a").as_money(),
            Some(Money::from_dollars(10_000))
        );
        assert_eq!(
            g2.get_value("nj.nj1040.l28b").as_money(),
            Some(Money::from_dollars(45_000))
        );
        assert_eq!(
            g2.get_value("nj.nj1040.l28c").as_money(),
            Some(Money::from_dollars(55_000))
        );

        // 3. Single age 65, l27 = $130,000 ($100k wages + $30k 1099-R l20a) -> l28a = $5,625 (18.75% * $30k)
        let mut g3 = setup_nj_graph();
        g3.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 6, 1)));
        g3.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g3.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g3.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(100_000)));
        g3.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(30_000)),
        );
        assert_eq!(
            g3.get_value("nj.nj1040.l27").as_money(),
            Some(Money::from_dollars(130_000))
        );
        assert_eq!(
            g3.get_value("nj.nj1040.l28a").as_money(),
            Some(Money::from_dollars(5_625))
        );

        // 4. Part-year resident (6 months), MFJ age 65, l27 = $80,000 ($80k 1099-R)
        //    -> l28a = $50,000 (6/12 * $100k)
        let mut g4 = setup_nj_graph();
        g4.set_value("nj.residency", Value::Enum("part_year_resident".into()));
        g4.set_value("nj.py.months_resident", Value::Integer(6));
        g4.set_value("us.filing_status", Value::Enum("mfj".into()));
        g4.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 6, 1)));
        g4.set_value("us.spouse.dob", Value::Date(Date::new(1961, 8, 1)));
        g4.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(80_000)),
        );
        assert_eq!(
            g4.get_value("nj.nj1040.l28a").as_money(),
            Some(Money::from_dollars(50_000))
        );
    }

    #[test]
    fn worked_example_1_nonresident_tx_w2_zero_nj_tax() {
        let mut g = setup_nj_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nj.residency", Value::Enum("nonresident".into()));
        g.set_value("nj.nr.domicile_state", Value::Text("TX".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(100_000)));

        assert_eq!(
            g.get_value("nj.nj1040nr.l29b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g.get_value("nj.nj1040nr.l41").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("nj.nj1040nr.l42").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("nj.nj1040.l54").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("nj.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn worked_example_2_nonresident_60k_of_100k() {
        let mut g = setup_nj_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nj.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g.set_value(
            "us.1099-int.0.box1",
            Value::Money(Money::from_dollars(40_000)),
        );

        assert_eq!(
            g.get_value("nj.nj1040nr.l29a").as_money(),
            Some(Money::from_dollars(100_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l29b").as_money(),
            Some(Money::from_dollars(60_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l39").as_money(),
            Some(Money::from_dollars(99_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l40").as_money(),
            Some(Money::from_dollars(4_182))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l41").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l42").as_money(),
            Some(Money::from_dollars(2_509))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l54").as_money(),
            Some(Money::from_dollars(2_509))
        );
        assert_eq!(
            g.get_value("nj.summary.total_tax").as_money(),
            Some(Money::from_dollars(2_509))
        );
        // Nonresidents get no resident property tax deduction/credit, and <$100k now uses the 2026 NJ Tax Table (no Info fallback)
        assert_eq!(g.get_value("nj.nj1040.l41").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("nj.nj1040.l56").as_money(), Some(Money::ZERO));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Info
                    && d.ids.iter().any(|id| id == "nj.nj1040.l43"))
        );
    }

    #[test]
    fn worked_example_3_nonresident_ratio_above_100_percent() {
        let mut g = setup_nj_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nj.residency", Value::Enum("nonresident".into()));
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(40_000)));
        g.set_value(
            "nj.nr.nj_other_income",
            Value::Money(Money::from_dollars(50_000)),
        );

        assert_eq!(
            g.get_value("nj.nj1040nr.l29a").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l29b").as_money(),
            Some(Money::from_dollars(50_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l39").as_money(),
            Some(Money::from_dollars(39_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l40").as_money(),
            Some(Money::from_dollars(683))
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l41").as_rate(),
            Some(Rate::decimal("1.2500").unwrap())
        );
        assert_eq!(
            g.get_value("nj.nj1040nr.l42").as_money(),
            Some(Money::from_dollars(854))
        );
        assert_eq!(
            g.get_value("nj.summary.total_tax").as_money(),
            Some(Money::from_dollars(854))
        );

        // Also works via explicit nj.nj1040nr.l29a_override
        let mut g2 = setup_nj_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("nj.residency", Value::Enum("nonresident".into()));
        g2.set_value(
            "nj.nj1040nr.l29a_override",
            Value::Money(Money::from_dollars(40_000)),
        );
        g2.set_value(
            "nj.nr.nj_other_income",
            Value::Money(Money::from_dollars(50_000)),
        );
        assert_eq!(
            g2.get_value("nj.nj1040nr.l41").as_rate(),
            Some(Rate::decimal("1.2500").unwrap())
        );
        assert_eq!(
            g2.get_value("nj.nj1040nr.l42").as_money(),
            Some(Money::from_dollars(854))
        );
    }

    #[test]
    fn worked_example_4_part_year_6_months_and_dual_return_guard() {
        let mut g = setup_nj_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nj.residency", Value::Enum("part_year_resident".into()));
        g.set_value("nj.py.months_resident", Value::Integer(6));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g.set_value(
            "nj.property_tax.residency_type",
            Value::Enum("homeowner".into()),
        );
        g.set_value(
            "nj.property_tax.taxes_paid",
            Value::Money(Money::from_dollars(6_000)),
        );

        assert_eq!(
            g.get_value("nj.nj1040.l13").as_money(),
            Some(Money::from_dollars(500))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l30").as_money(),
            Some(Money::from_dollars(500))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l41").as_money(),
            Some(Money::from_dollars(6_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l42").as_money(),
            Some(Money::from_dollars(53_500))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l54").as_money(),
            Some(Money::from_dollars(1_465))
        );
        assert_eq!(g.get_value("nj.nj1040.l56").as_money(), Some(Money::ZERO));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        // Non-NJ W-2 present -> resident gross income defaults to NJ W-2 wages while threshold checks full-year income
        g.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(30_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(30_000)));
        assert_eq!(
            g.get_value("nj.nj1040.l29_full_year").as_money(),
            Some(Money::from_dollars(90_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l29").as_money(),
            Some(Money::from_dollars(60_000))
        );

        // Part-year resident with nonresident NJ-source income triggers nj.py_dual_return Unsupported
        g.set_value("nj.py.has_nonresident_nj_income", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "nj.py_dual_return")
        }));
    }

    #[test]
    fn worked_example_5_schedule_coj_and_worksheet_i_ny() {
        let mut g = setup_nj_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(80_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(80_000)));
        g.set_value(
            "nj.property_tax.residency_type",
            Value::Enum("homeowner".into()),
        );
        g.set_value(
            "nj.property_tax.taxes_paid",
            Value::Money(Money::from_dollars(12_000)),
        );
        g.set_value("nj.other_state_credit_claimed", Value::Bool(true));
        g.set_value("nj.ostc.other_state", Value::Text("NY".into()));
        g.set_value(
            "nj.ostc.qualifying_income",
            Value::Money(Money::from_dollars(80_000)),
        );
        g.set_value("nj.ostc.tax_paid", Value::Money(Money::from_dollars(4_500)));

        assert_eq!(
            g.get_value("nj.coj.l3").as_rate(),
            Some(Rate::decimal("0.666667").unwrap())
        );
        assert_eq!(
            g.get_value("nj.coj.col_a.l9").as_money(),
            Some(Money::from_dollars(3_127))
        );
        assert_eq!(
            g.get_value("nj.coj.col_b.l9").as_money(),
            Some(Money::from_dollars(3_636))
        );
        assert_eq!(
            g.get_value("nj.worksheet_i.l4").as_money(),
            Some(Money::from_dollars(255))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l41").as_money(),
            Some(Money::from_dollars(12_000))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l43").as_money(),
            Some(Money::from_dollars(4_690))
        );
        assert_eq!(
            g.get_value("nj.nj1040.l44").as_money(),
            Some(Money::from_dollars(3_127))
        );
        assert_eq!(g.get_value("nj.nj1040.l56").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("nj.nj1040.l54").as_money(),
            Some(Money::from_dollars(1_563))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn pa_reciprocity_coj_errors_and_unrecognized_residency() {
        // 1. PA nonresident in NJ -> NJ wages exempt ($0), NJ non-wage income still taxed
        let mut g_nr = setup_nj_graph();
        g_nr.set_value("us.filing_status", Value::Enum("single".into()));
        g_nr.set_value("nj.residency", Value::Enum("nonresident".into()));
        g_nr.set_value("nj.nr.domicile_state", Value::Text("PA".into()));
        g_nr.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(80_000)));
        g_nr.set_value("us.w2.0.box15", Value::Text("NJ".into()));
        g_nr.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(80_000)));
        assert_eq!(
            g_nr.get_value("nj.nj1040nr.l29b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nr.get_value("nj.nj1040nr.l42").as_money(),
            Some(Money::ZERO)
        );

        // Nonresident claiming COJ emits Severity::Error
        g_nr.set_value("nj.other_state_credit_claimed", Value::Bool(true));
        g_nr.set_value("nj.ostc.other_state", Value::Text("NY".into()));
        g_nr.set_value(
            "nj.ostc.qualifying_income",
            Value::Money(Money::from_dollars(20_000)),
        );
        g_nr.set_value("nj.ostc.tax_paid", Value::Money(Money::from_dollars(1_000)));
        assert!(
            g_nr.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error
                    && d.ids.iter().any(|id| id == "nj.nj1040.l44"))
        );

        // 2. NJ resident claiming PA state PIT on wages emits Error ($0); Philadelphia local wage tax is allowed
        let mut g_pa = setup_nj_graph();
        g_pa.set_value("us.filing_status", Value::Enum("single".into()));
        g_pa.set_value("nj.residency", Value::Enum("full_year_resident".into()));
        g_pa.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(120_000)));
        g_pa.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g_pa.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(120_000)));
        g_pa.set_value("nj.other_state_credit_claimed", Value::Bool(true));
        g_pa.set_value("nj.ostc.other_state", Value::Text("PA".into()));
        g_pa.set_value(
            "nj.ostc.qualifying_income",
            Value::Money(Money::from_dollars(120_000)),
        );
        g_pa.set_value("nj.ostc.tax_paid", Value::Money(Money::from_dollars(4_000)));
        assert_eq!(
            g_pa.get_value("nj.nj1040.l44").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            g_pa.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error
                    && d.ids.iter().any(|id| id == "nj.nj1040.l44"))
        );

        g_pa.set_value("nj.ostc.is_local_wage_tax", Value::Bool(true));
        assert!(
            !g_pa
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
        assert_eq!(
            g_pa.get_value("nj.nj1040.l44").as_money(),
            Some(Money::from_dollars(4_000))
        );

        // 3. Unrecognized nj.residency emits Unsupported
        let mut g_bad = setup_nj_graph();
        g_bad.set_value("nj.residency", Value::Enum("alien_visitor".into()));
        assert!(g_bad.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "nj.nonresident_part_year")
        }));
    }
}
