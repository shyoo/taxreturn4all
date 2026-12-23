//! New Jersey TY2025 individual income tax module (`nj` — Form NJ-1040).
//!
//! Implements Tier 1 full-year resident core for New Jersey Form NJ-1040
//! (`StateTaxRegime::Progressive`, Table A & Table B progressive brackets + `< $100,000` `$50`-bin
//! Tax Table) per `research/specs/2025/nj/resident.md` and `params/nj.toml`:
//! - Regular, Senior (65+), Blind/Disabled, Veteran, Dependent, and College exemptions (Lines 6–13)
//! - W-2 wages, taxable interest (excluding U.S. Treasury/Savings Bonds), non-NJ municipal bonds,
//!   ordinary dividends, Schedule NJ-DOP capital gains (floored at `$0`), and pensions/IRAs
//! - Lines 28a/28b Pension & Other Retirement Income Exclusions (`$150,000` cliff)
//! - Worksheet F medical expenses (`> 2%` NJ Gross Income)
//! - Worksheet G/H Property Tax Deduction (`$15,000` / `$7,500` MFS same home) vs. refundable
//!   Property Tax Credit (`$50` / `$25` MFS same home), including senior/blind/disabled low-income
//!   credit eligibility
//! - NJ W-2 / 1099 / W-2G withholding (`Box 15 == "NJ"`) and NJ estimated payments
//! - Explicit `Unsupported` scope gates (`nj.scope`) for nonresident/part-year returns, Schedule
//!   NJ-COJ, NJEITC, NJ Child Tax Credit, NJ Child & Dependent Care Credit, business/pass-through
//!   income, shared responsibility payment, and `nj.unsupported.*` flags.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim New Jersey TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nj.toml");

const C_NJ1040: &str = "nj-dot.nj1040.2025; nj-dot.nj1040i.2025 pp.3, 6-15, 20-31, 41-44";
const C_EXEMPTIONS: &str = "nj-dot.nj1040.2025 p.1 Lines 6-13; nj-dot.nj1040i.2025 pp.6-7";
const C_INCOME: &str = "nj-dot.nj1040i.2025 pp.8-15, 19, Lines 15-27";
const C_PENSION: &str = "nj-dot.nj1040i.2025 pp.20-21, Lines 28a-28c and Worksheet D";
const C_MEDICAL: &str = "nj-dot.nj1040i.2025 p.23, Line 31 and Worksheet F";
const C_PROPTAX: &str = "nj-dot.nj1040i.2025 pp.25-30, 41, Lines 40a, 41, 56 and Worksheet H";
const C_TAX: &str = "nj-dot.nj1040i.2025 pp.31, 54-63, Line 43, Tax Table, Table A & Table B";
const C_PAYMENTS: &str = "nj-dot.nj1040i.2025 pp.41-44, Lines 55-68";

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

/// Verified TY2025 New Jersey tax parameters from `params/nj.toml`.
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

fn age_on_dec31_2025(ctx: &EvalContext, person: &str) -> Option<i32> {
    ctx.get_date(&format!("us.{person}.dob"))
        .map(|dob| dob.age_on(2025, 12, 31))
}

fn is_senior_65_plus(ctx: &EvalContext, person: &str) -> bool {
    age_on_dec31_2025(ctx, person).is_some_and(|age| age >= 65)
}

fn is_blind_or_disabled(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_bool(&format!("us.{person}.is_blind"))
        || ctx.get_bool(&format!("nj.{person}.is_disabled"))
}

fn is_age_62_or_disabled(ctx: &EvalContext, person: &str, min_age: i32) -> bool {
    age_on_dec31_2025(ctx, person).is_some_and(|age| age >= min_age)
        || ctx.get_bool(&format!("nj.{person}.is_disabled"))
}

fn count_dependent_children_and_other(ctx: &EvalContext) -> (i64, i64) {
    let total_deps = ctx.get_integer("us.dependents.count").max(0);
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

fn pension_chart_max(p: &PensionExclusionParams, status: FilingStatus, l27: Money) -> Money {
    if l27 > p.income_cliff {
        return Money::ZERO;
    }
    if l27 <= p.tier1_max_income {
        p.tier1_cap.for_status(status)
    } else if l27 <= p.tier2_max_income {
        l27.mul_rate_dollars(p.tier2_rate.for_status(status))
    } else {
        l27.mul_rate_dollars(p.tier3_rate.for_status(status))
    }
}

fn compute_pension_exclusion_l28a(ctx: &EvalContext, p: &PensionExclusionParams) -> Money {
    let l27 = ctx.get_money("nj.nj1040.l27");
    if l27 > p.income_cliff {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    let tp_ok = is_age_62_or_disabled(ctx, "taxpayer", p.min_age);
    let sp_ok = status == FilingStatus::Mfj && is_age_62_or_disabled(ctx, "spouse", p.min_age);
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

    let cap = pension_chart_max(p, status, l27);
    eligible_l20a.min(cap).non_negative().round_dollars()
}

fn compute_other_retirement_l28b(ctx: &EvalContext, p: &PensionExclusionParams) -> Money {
    let l27 = ctx.get_money("nj.nj1040.l27");
    if l27 > p.income_cliff {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    let tp_age62 = age_on_dec31_2025(ctx, "taxpayer").is_some_and(|a| a >= p.min_age);
    let sp_age62 = status == FilingStatus::Mfj
        && age_on_dec31_2025(ctx, "spouse").is_some_and(|a| a >= p.min_age);
    if !tp_age62 && !sp_age62 {
        return Money::ZERO;
    }
    let earned_business = ctx.get_money("nj.nj1040.l15")
        + ctx.get_money("nj.nj1040.l18")
        + ctx.get_money("nj.nj1040.l21")
        + ctx.get_money("nj.nj1040.l22");
    if earned_business > p.other_retirement_earned_income_limit {
        return Money::ZERO;
    }
    let l28a = ctx.get_money("nj.nj1040.l28a");
    let max_excl = pension_chart_max(p, status, l27);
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

fn property_tax_choice(ctx: &EvalContext, p: &Params) -> (Money, Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    let l29 = ctx.get_money("nj.nj1040.l29");
    let l39 = ctx.get_money("nj.nj1040.l39");
    let (eligible_type, raw) = raw_property_tax_paid(ctx, &p.property_tax);
    if !eligible_type {
        return (Money::ZERO, Money::ZERO, Money::ZERO);
    }

    let mfs_same = status == FilingStatus::Mfs && ctx.get_bool("nj.property_tax.mfs_same_home");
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
    let credit_amt = if mfs_same {
        p.property_tax.credit_amount_mfs_same_home
    } else {
        p.property_tax.credit_amount_default
    };

    let threshold = p.filing_threshold.for_status(status);
    if l29 <= threshold {
        let senior_or_bd = is_senior_65_plus(ctx, "taxpayer")
            || is_blind_or_disabled(ctx, "taxpayer")
            || (status == FilingStatus::Mfj
                && (is_senior_65_plus(ctx, "spouse") || is_blind_or_disabled(ctx, "spouse")));
        let credit = if senior_or_bd {
            credit_amt
        } else {
            Money::ZERO
        };
        return (Money::ZERO, Money::ZERO, credit);
    }

    let l40a = effective_paid;
    let ded = l40a.min(max_ded);
    let tax_without = compute_nj_tax(p, status, l39);
    let tax_with = compute_nj_tax(p, status, (l39 - ded).non_negative());
    let savings = (tax_without - tax_with).non_negative();

    if ded > Money::ZERO && savings >= credit_amt {
        (l40a, ded, Money::ZERO)
    } else {
        (l40a, Money::ZERO, credit_amt)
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
        "count(taxpayer/spouse age >= 65 on 12/31/2025) * $1,000",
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
        &["us.dependents.count", "us.person.*.relationship"],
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
        &["us.dependents.count", "us.person.*.relationship"],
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

    money_node(
        g,
        "nj.nj1040.l13",
        "Total exemption amount",
        "l6 + l7 + l8 + l9 + l10 + l11 + l12",
        C_EXEMPTIONS,
        &[
            "nj.nj1040.l6",
            "nj.nj1040.l7",
            "nj.nj1040.l8",
            "nj.nj1040.l9",
            "nj.nj1040.l10",
            "nj.nj1040.l11",
            "nj.nj1040.l12",
        ],
        |ctx| {
            ctx.get_money("nj.nj1040.l6")
                + ctx.get_money("nj.nj1040.l7")
                + ctx.get_money("nj.nj1040.l8")
                + ctx.get_money("nj.nj1040.l9")
                + ctx.get_money("nj.nj1040.l10")
                + ctx.get_money("nj.nj1040.l11")
                + ctx.get_money("nj.nj1040.l12")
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

    let pe_a = p.pension_exclusion.clone();
    money_node(
        g,
        "nj.nj1040.l28a",
        "Pension / retirement exclusion",
        "If l27 <= $150,000 and age >= 62 or disabled: min(eligible_l20a, chart_max(status, l27))",
        C_PENSION,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "nj.taxpayer.is_disabled",
            "nj.spouse.is_disabled",
            "nj.nj1040.l20a",
            "nj.nj1040.l27",
            "us.1099-r.*.**",
        ],
        move |ctx| compute_pension_exclusion_l28a(ctx, &pe_a),
    )?;

    let pe_b = p.pension_exclusion.clone();
    money_node(
        g,
        "nj.nj1040.l28b",
        "Other retirement income exclusion (Worksheet D)",
        "If l27 <= $150,000, age >= 62, and earned/business income <= $3,000: max(0, chart_max - l28a)",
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
        "nj.nj1040.l29",
        "New Jersey gross income",
        "max(0, l27 - l28c)",
        C_PENSION,
        &["nj.nj1040.l27", "nj.nj1040.l28c"],
        |ctx| (ctx.get_money("nj.nj1040.l27") - ctx.get_money("nj.nj1040.l28c")).non_negative(),
    )
}

fn register_nj_deductions_tax_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "nj.nj1040.l30",
        "Total exemption amount",
        "nj.nj1040.l13 (full-year resident)",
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

    let prop_deps: &[&str] = &[
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.taxpayer.is_blind",
        "us.spouse.is_blind",
        "nj.taxpayer.is_disabled",
        "nj.spouse.is_disabled",
        "nj.nj1040.l29",
        "nj.nj1040.l39",
        "nj.property_tax.residency_type",
        "nj.property_tax.taxes_paid",
        "nj.property_tax.rent_paid",
        "nj.property_tax.mfs_same_home",
    ];

    let p_40a = p.clone();
    money_node(
        g,
        "nj.nj1040.l40a",
        "Total property taxes (or 18% of rent) paid",
        "taxes_paid + 18% * rent_paid (halved if MFS same home) when l29 > filing threshold",
        C_PROPTAX,
        prop_deps,
        move |ctx| property_tax_choice(ctx, &p_40a).0,
    )?;

    let p_41 = p.clone();
    money_node(
        g,
        "nj.nj1040.l41",
        "Property tax deduction",
        "Worksheet H: min(l40a, $15,000/$7,500) when tax savings >= $50/$25 credit",
        C_PROPTAX,
        prop_deps,
        move |ctx| property_tax_choice(ctx, &p_41).1,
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
        "Tax Table ($50 bins) if l42 < $100,000, else Table A/B progressive brackets",
        C_TAX,
        &["us.filing_status", "nj.nj1040.l42"],
        move |ctx| {
            compute_nj_tax(
                &p_43,
                FilingStatus::from_ctx(ctx),
                ctx.get_money("nj.nj1040.l42"),
            )
        },
    )?;

    money_node(
        g,
        "nj.nj1040.l44",
        "Credit for income taxes paid to other jurisdictions",
        "$0 in Tier 1 (nj.other_state_credit_claimed guarded in nj.scope)",
        C_NJ1040,
        &[],
        |_ctx| Money::ZERO,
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

    money_node(
        g,
        "nj.nj1040.l54",
        "Total tax due",
        "nj.nj1040.l50",
        C_PAYMENTS,
        &["nj.nj1040.l50"],
        |ctx| ctx.get_money("nj.nj1040.l50"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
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
        "Worksheet H: $50 ($25 MFS same home) when eligible and deduction not taken",
        C_PROPTAX,
        prop_deps,
        move |ctx| property_tax_choice(ctx, &p_56).2,
    )?;

    money_node(
        g,
        "nj.nj1040.l57",
        "New Jersey estimated payments and credit from 2024 return",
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
        "nj.summary.agi",
        "New Jersey Gross Income",
        "nj.nj1040.l29",
        C_NJ1040,
        &["nj.nj1040.l29"],
        |ctx| ctx.get_money("nj.nj1040.l29"),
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

fn register_two_digit_count_boxes(
    g: &mut Graph,
    base_id: &str,
    label: &str,
    deps: &'static [&'static str],
    count_fn: fn(&EvalContext) -> i64,
) -> Result<(), GraphError> {
    node(
        g,
        format!("{base_id}.d0"),
        format!("{label} tens digit"),
        "count / 10 (blank when < 10)",
        C_EXEMPTIONS,
        deps,
        move |ctx| {
            let n = count_fn(ctx).clamp(0, 99);
            let s = if n >= 10 {
                (n / 10).to_string()
            } else {
                String::new()
            };
            Value::Text(s)
        },
    )?;
    node(
        g,
        format!("{base_id}.d1"),
        format!("{label} ones digit"),
        "count % 10",
        C_EXEMPTIONS,
        deps,
        move |ctx| {
            let n = count_fn(ctx).clamp(0, 99);
            Value::Text((n % 10).to_string())
        },
    )
}

fn register_nj_digit_boxes(
    g: &mut Graph,
    line: &str,
    num_dollar_boxes: usize,
    blank_when_zero: bool,
) -> Result<(), GraphError> {
    let base = format!("nj.nj1040.{line}");
    let deps_slice: Vec<String> = vec![base.clone()];
    for idx in 0..num_dollar_boxes {
        let src = base.clone();
        g.register_derived(DerivedNodeDef::new(
            format!("{base}.d{idx}"),
            format!("NJ-1040 {line} dollar digit {idx}"),
            format!("Digit box {idx} of {base}"),
            vec![Citation::new(C_NJ1040)],
            deps_slice.clone(),
            move |ctx| {
                let val = ctx.get_money(&src).non_negative();
                if blank_when_zero && val.is_zero() {
                    return Value::Text(String::new());
                }
                let dollars = val.cents() / 100;
                let s = dollars.to_string();
                let ch = if s.len() <= num_dollar_boxes {
                    let start = num_dollar_boxes - s.len();
                    if idx < start {
                        return Value::Text(String::new());
                    }
                    s.as_bytes()[idx - start]
                } else {
                    let offset = s.len() - num_dollar_boxes;
                    s.as_bytes()[offset + idx]
                };
                Value::Text((ch as char).to_string())
            },
        ))?;
    }
    for (suffix, divisor) in [("c0", 10_i64), ("c1", 1_i64)] {
        let src = base.clone();
        g.register_derived(DerivedNodeDef::new(
            format!("{base}.{suffix}"),
            format!("NJ-1040 {line} cents {suffix}"),
            format!("Cents digit {suffix} of {base}"),
            vec![Citation::new(C_NJ1040)],
            deps_slice.clone(),
            move |ctx| {
                let val = ctx.get_money(&src).non_negative();
                if blank_when_zero && val.is_zero() {
                    return Value::Text(String::new());
                }
                let cents = val.cents() % 100;
                Value::Text(((cents / divisor) % 10).to_string())
            },
        ))?;
    }
    Ok(())
}

fn register_nj_printed_fields(g: &mut Graph) -> Result<(), GraphError> {
    for (suffix, status) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            format!("nj.nj1040.l0.filing.{suffix}"),
            format!("NJ-1040 filing status checkbox ({suffix})"),
            format!("us.filing_status == {suffix}"),
            C_NJ1040,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    node(
        g,
        "nj.nj1040.l6.self",
        "Line 6 regular exemption checkbox (yourself)",
        "true",
        C_EXEMPTIONS,
        &[],
        |_| Value::Bool(true),
    )?;
    node(
        g,
        "nj.nj1040.l6.spouse",
        "Line 6 regular exemption checkbox (spouse/CU partner)",
        "us.filing_status == mfj",
        C_EXEMPTIONS,
        &["us.filing_status"],
        |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == FilingStatus::Mfj),
    )?;
    node(
        g,
        "nj.nj1040.l6.count",
        "Line 6 regular exemption count",
        "2 if MFJ else 1",
        C_EXEMPTIONS,
        &["us.filing_status"],
        |ctx| {
            let n = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                "2"
            } else {
                "1"
            };
            Value::Text(n.to_string())
        },
    )?;

    node(
        g,
        "nj.nj1040.l7.self",
        "Line 7 age 65+ checkbox (yourself)",
        "taxpayer age >= 65 on 12/31/2025",
        C_EXEMPTIONS,
        &["us.taxpayer.dob"],
        |ctx| Value::Bool(is_senior_65_plus(ctx, "taxpayer")),
    )?;
    node(
        g,
        "nj.nj1040.l7.spouse",
        "Line 7 age 65+ checkbox (spouse/CU partner)",
        "MFJ && spouse age >= 65 on 12/31/2025",
        C_EXEMPTIONS,
        &["us.filing_status", "us.spouse.dob"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && is_senior_65_plus(ctx, "spouse"),
            )
        },
    )?;
    node(
        g,
        "nj.nj1040.l7.count",
        "Line 7 age 65+ exemption count",
        "l7.self + l7.spouse",
        C_EXEMPTIONS,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        |ctx| {
            let n = i64::from(is_senior_65_plus(ctx, "taxpayer"))
                + i64::from(
                    FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                        && is_senior_65_plus(ctx, "spouse"),
                );
            Value::Text(n.to_string())
        },
    )?;

    let l8_deps = &[
        "us.filing_status",
        "us.taxpayer.is_blind",
        "us.spouse.is_blind",
        "nj.taxpayer.is_disabled",
        "nj.spouse.is_disabled",
    ];
    node(
        g,
        "nj.nj1040.l8.self",
        "Line 8 blind or disabled checkbox (yourself)",
        "taxpayer blind or disabled",
        C_EXEMPTIONS,
        &["us.taxpayer.is_blind", "nj.taxpayer.is_disabled"],
        |ctx| Value::Bool(is_blind_or_disabled(ctx, "taxpayer")),
    )?;
    node(
        g,
        "nj.nj1040.l8.spouse",
        "Line 8 blind or disabled checkbox (spouse/CU partner)",
        "MFJ && spouse blind or disabled",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.spouse.is_blind",
            "nj.spouse.is_disabled",
        ],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && is_blind_or_disabled(ctx, "spouse"),
            )
        },
    )?;
    node(
        g,
        "nj.nj1040.l8.count",
        "Line 8 blind or disabled exemption count",
        "l8.self + l8.spouse",
        C_EXEMPTIONS,
        l8_deps,
        |ctx| {
            let n = i64::from(is_blind_or_disabled(ctx, "taxpayer"))
                + i64::from(
                    FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                        && is_blind_or_disabled(ctx, "spouse"),
                );
            Value::Text(n.to_string())
        },
    )?;

    node(
        g,
        "nj.nj1040.l9.self",
        "Line 9 veteran checkbox (yourself)",
        "nj.taxpayer.is_veteran",
        C_EXEMPTIONS,
        &["nj.taxpayer.is_veteran"],
        |ctx| Value::Bool(ctx.get_bool("nj.taxpayer.is_veteran")),
    )?;
    node(
        g,
        "nj.nj1040.l9.spouse",
        "Line 9 veteran checkbox (spouse/CU partner)",
        "MFJ && nj.spouse.is_veteran",
        C_EXEMPTIONS,
        &["us.filing_status", "nj.spouse.is_veteran"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx.get_bool("nj.spouse.is_veteran"),
            )
        },
    )?;
    node(
        g,
        "nj.nj1040.l9.count",
        "Line 9 veteran exemption count",
        "l9.self + l9.spouse",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "nj.taxpayer.is_veteran",
            "nj.spouse.is_veteran",
        ],
        |ctx| {
            let n = i64::from(ctx.get_bool("nj.taxpayer.is_veteran"))
                + i64::from(
                    FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                        && ctx.get_bool("nj.spouse.is_veteran"),
                );
            Value::Text(n.to_string())
        },
    )?;

    register_two_digit_count_boxes(
        g,
        "nj.nj1040.l10.count",
        "Line 10 dependent children count",
        &["us.dependents.count", "us.person.*.relationship"],
        |ctx| count_dependent_children_and_other(ctx).0,
    )?;
    register_two_digit_count_boxes(
        g,
        "nj.nj1040.l11.count",
        "Line 11 other dependents count",
        &["us.dependents.count", "us.person.*.relationship"],
        |ctx| count_dependent_children_and_other(ctx).1,
    )?;
    register_two_digit_count_boxes(
        g,
        "nj.nj1040.l12.count",
        "Line 12 dependents attending college count",
        &["nj.dependents.college_count"],
        |ctx| ctx.get_integer("nj.dependents.college_count").max(0),
    )?;

    for res in ["homeowner", "tenant", "both"] {
        node(
            g,
            format!("nj.nj1040.l40b.{res}"),
            format!("Line 40b residency status checkbox ({res})"),
            format!("(l40a > 0 || l56 > 0) && nj.property_tax.residency_type == {res}"),
            C_PROPTAX,
            &[
                "nj.property_tax.residency_type",
                "nj.nj1040.l40a",
                "nj.nj1040.l56",
            ],
            move |ctx| {
                let active = ctx.get_money("nj.nj1040.l40a") > Money::ZERO
                    || ctx.get_money("nj.nj1040.l56") > Money::ZERO;
                Value::Bool(active && ctx.get_str("nj.property_tax.residency_type") == Some(res))
            },
        )?;
    }

    money_node(
        g,
        "nj.nj1040.l78",
        "Total adjustments to tax due/overpayment amount (Lines 69-77)",
        "$0 (Tier 1 scope: no carryover, contributions, or penalties)",
        C_NJ1040,
        &[],
        |_| Money::ZERO,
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

    for (line, n_dollars, blank_zero) in [
        ("l13", 5, false),
        ("l15", 8, false),
        ("l16a", 8, false),
        ("l16b", 7, false),
        ("l17", 8, false),
        ("l18", 8, false),
        ("l19", 8, false),
        ("l20a", 8, false),
        ("l21", 8, false),
        ("l22", 8, false),
        ("l23", 8, false),
        ("l24", 8, false),
        ("l25", 8, false),
        ("l26", 8, false),
        ("l27", 9, false),
        ("l28a", 6, false),
        ("l28b", 6, false),
        ("l28c", 6, false),
        ("l29", 9, false),
        ("l30", 6, false),
        ("l31", 6, false),
        ("l38", 7, false),
        ("l39", 9, false),
        ("l40a", 8, false),
        ("l41", 5, false),
        ("l42", 9, false),
        ("l43", 8, false),
        ("l44", 8, false),
        ("l45", 8, false),
        ("l50", 8, false),
        ("l54", 8, false),
        ("l55", 8, false),
        ("l56", 2, false),
        ("l57", 8, false),
        ("l66", 8, false),
        ("l67", 8, true),
        ("l68", 8, true),
        ("l78", 8, false),
        ("l79", 8, true),
        ("l80", 8, true),
    ] {
        register_nj_digit_boxes(g, line, n_dollars, blank_zero)?;
    }

    Ok(())
}

fn register_nj_scope(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let eitc_cite = p.nj_eitc.source.clone();
    let ctc_cite = p.nj_child_tax_credit.source.clone();
    let ctc_max_ti = p.nj_child_tax_credit.max_taxable_income;
    let ctc_max_age = p.nj_child_tax_credit.max_child_age_dec31;

    node(
        g,
        "nj.scope",
        "New Jersey Tier 1 full-year resident scope gate",
        "Validates full-year residency, Schedule NJ-COJ, NJEITC, NJ CTC, Child & Dependent Care Credit, business income, health coverage, and unsupported flags",
        C_NJ1040,
        &[
            "nj.residency",
            "nj.other_state_credit_claimed",
            "nj.health_coverage.uninsured",
            "nj.unsupported.*",
            "nj.nj1040.l42",
            "us.filing_status",
            "us.f1040.l27a",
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

            if let Some(res) = ctx.get_str("nj.residency")
                && res != "full_year_resident"
            {
                in_scope = false;
                emitted.insert("nj.nonresident_part_year".into());
                ctx.emit_unsupported(
                    "Part-year and nonresident New Jersey returns (Form NJ-1040NR) are outside Tier 1 scope",
                    vec!["nj.nonresident_part_year".into()],
                    Some("nj-dot.nj1040nr.2025; nj-dot.nj1040nri.2025".into()),
                );
            }

            if ctx.get_bool("nj.other_state_credit_claimed") {
                in_scope = false;
                emitted.insert("nj.other_state_credit".into());
                ctx.emit_unsupported(
                    "New Jersey Schedule NJ-COJ credit for taxes paid to other jurisdictions (Line 44) is outside Tier 1 scope",
                    vec!["nj.other_state_credit".into()],
                    Some("nj-dot.schedulenjcoj.2025; nj-dot.nj1040i.2025 p.31".into()),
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

            if ctx.get_money("us.f1040.l27a") > Money::ZERO {
                in_scope = false;
                emitted.insert("nj.eitc".into());
                ctx.emit_unsupported(
                    "New Jersey Earned Income Tax Credit (Form NJ-1040 Line 58) is outside Tier 1 scope",
                    vec!["nj.eitc".into()],
                    Some(eitc_cite.clone()),
                );
            }

            let status = FilingStatus::from_ctx(ctx);
            let l42 = ctx.get_money("nj.nj1040.l42");
            let has_young_dep = ctx.get_integer("us.dependents.count") > 0
                && ctx.query("us.person.*.dob").into_iter().any(|(_, v)| {
                    v.as_date()
                        .is_some_and(|dob| (0..=ctc_max_age).contains(&dob.age_on(2025, 12, 31)))
                });
            if status != FilingStatus::Mfs && l42 <= ctc_max_ti && has_young_dep {
                in_scope = false;
                emitted.insert("nj.child_tax_credit".into());
                ctx.emit_unsupported(
                    "New Jersey Child Tax Credit (Form NJ-1040 Line 65, qualifying child age <= 5 and taxable income <= $80,000) is outside Tier 1 scope",
                    vec!["nj.child_tax_credit".into()],
                    Some(ctc_cite.clone()),
                );
            }

            if status != FilingStatus::Mfs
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

/// New Jersey TY2025 [`StateModule`] (`Form NJ-1040`).
#[derive(Debug, Clone, Copy, Default)]
pub struct NewJersey2025;

impl StateModule for NewJersey2025 {
    fn state_code(&self) -> &str {
        "nj"
    }

    fn display_name(&self) -> &str {
        "New Jersey"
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

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "nj1040" | "nj.nj1040" => Some(true),
            "sch_njdop" | "nj.sch_njdop" => Some(m("nj.nj1040.l19") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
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
            "Sign and date Form NJ-1040 page 4 in blue or black ink (both spouses must sign if filing jointly).".to_string(),
            "Enclose W-2, W-2G, and 1099 forms showing New Jersey income tax withheld.".to_string(),
        ];
        if m("nj.nj1040.l19") > Money::ZERO {
            attachments.push(
                "Enclose Schedule NJ-DOP for net gains or income from disposition of property."
                    .to_string(),
            );
        }
        if balance_due {
            attachments.push(
                "Make check payable to \"State of New Jersey - TGI\", write your SSN(s) on it, and enclose with Form NJ-1040-V."
                    .to_string(),
            );
        }
        attachments.push(
            "Do not staple, paper-clip, or tape any forms, schedules, W-2s, or payment together."
                .to_string(),
        );
        attachments.push(
            "Source: nj-dot.nj1040i.2025 pp.46-47 (PDF pp.48-49); nj-dot.nj1040.2025 p.4."
                .to_string(),
        );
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
            register_nj_deductions_tax_and_summary(g, p)?;
            register_nj_printed_fields(g)?;
            register_nj_scope(g, p)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "nj", "New Jersey", C_NJ1040, false);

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
                "Taxpayer was permanently and totally disabled on Dec 31, 2025",
                "Qualifies for the $1,000 blind/disabled exemption (Line 8) and pension exclusion (Line 28a).",
                C_EXEMPTIONS,
            ),
            (
                "nj.spouse.is_disabled",
                QuestionKind::Bool,
                "Spouse was permanently and totally disabled on Dec 31, 2025",
                "Qualifies for an additional $1,000 blind/disabled exemption and pension exclusion on a joint return.",
                C_EXEMPTIONS,
            ),
            (
                "nj.dependents.college_count",
                QuestionKind::Count,
                "Dependents under age 22 attending college full-time",
                "Number of qualifying dependent children attending college full-time ($1,000 exemption each, Line 12).",
                C_EXEMPTIONS,
            ),
            (
                "nj.interest.non_nj_muni",
                QuestionKind::Money,
                "Non-New Jersey state and municipal bond interest",
                "Tax-exempt interest from obligations of states or political subdivisions outside New Jersey (taxable on Line 16a).",
                C_INCOME,
            ),
            (
                "nj.interest.nj_exempt",
                QuestionKind::Money,
                "New Jersey municipal bond and qualified investment fund interest",
                "Interest exempt from New Jersey Gross Income Tax reported for information on Line 16b.",
                C_INCOME,
            ),
            (
                "nj.retirement.military_pension",
                QuestionKind::Money,
                "U.S. military pension or survivor benefits included on Form 1099-R",
                "Exempt from New Jersey Gross Income Tax (subtracted from Line 20a).",
                C_INCOME,
            ),
            (
                "nj.medical_expenses",
                QuestionKind::Money,
                "New Jersey unreimbursed medical and dental expenses",
                "Optional override for NJ-allowable medical expenses (defaults to federal Schedule A Line 1 if omitted).",
                C_MEDICAL,
            ),
            (
                "nj.property_tax.taxes_paid",
                QuestionKind::Money,
                "2025 New Jersey property taxes paid on principal residence",
                "Total property taxes paid during 2025 on your New Jersey main home (Worksheet G/H).",
                C_PROPTAX,
            ),
            (
                "nj.property_tax.rent_paid",
                QuestionKind::Money,
                "2025 New Jersey rent paid on principal residence",
                "Total rent paid during 2025 on your New Jersey principal residence (18% qualifies as property taxes).",
                C_PROPTAX,
            ),
            (
                "nj.property_tax.mfs_same_home",
                QuestionKind::Bool,
                "Married filing separately spouses maintaining the same NJ home",
                "Halves the $15,000 property tax deduction cap to $7,500 and the $50 credit to $25.",
                C_PROPTAX,
            ),
            (
                "nj.health_coverage.uninsured",
                QuestionKind::Bool,
                "Any household member without health coverage in 2025",
                "Leave unchecked if covered all year; checking triggers the NJ Shared Responsibility Payment boundary.",
                C_NJ1040,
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
                "New Jersey principal residence homeowner or tenant status",
            )
            .with_choices(vec![
                Choice::new("none", "Neither homeowner nor tenant"),
                Choice::new("homeowner", "Homeowner"),
                Choice::new("tenant", "Tenant"),
                Choice::new("both", "Both homeowner and tenant during 2025"),
            ])
            .with_citation(C_PROPTAX),
        );
    }
}

/// Builds the New Jersey TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NewJersey2025)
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
        m.register_rules(&mut graph).expect("nj register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.tax_brackets.mfj.len(), 8);
        assert_eq!(p.tax_table.use_table_below, Money::from_dollars(100_000));
        assert_eq!(
            p.property_tax.max_deduction_default,
            Money::from_dollars(15_000)
        );
        assert_eq!(
            p.pension_exclusion.income_cliff,
            Money::from_dollars(150_000)
        );

        let bad = PARAMS_TOML.replace("bin_size", "bucket_size");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_rate_schedule_transition() {
        let p = Params::load();
        // $59,680 -> bin $59,650-$59,700 (midpoint $59,675) -> $1,805
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(59_680)),
            Money::from_dollars(1_805)
        );
        // $99,950-$100,000 boundary -> $4,242 -> $4,244 (Single)
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(99_999)),
            Money::from_dollars(4_242)
        );
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(4_244)
        );
        // Table B $79,950-$80,000 -> $1,644
        assert_eq!(
            compute_nj_tax(p, FilingStatus::Mfj, Money::from_dollars(79_975)),
            Money::from_dollars(1_644)
        );
    }

    #[test]
    fn fixture_single_w2_renter() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-single-w2-renter.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_homeowner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-mfj-dependents-homeowner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_pension_exclusion_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-senior-pension-exclusion-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_pension_cliff_capgains() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-high-earner-pension-cliff-capgains.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_other_state_credit_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-other-state-credit-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["nj.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_child_tax_credit_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nj/nj-child-tax-credit-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["nj.child_tax_credit".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
