//! Massachusetts TY2025 individual income tax module (`ma` — Form 1, Schedules B, D, and
//! 4% Surtax).
//!
//! Implements Tier 1 full-year resident core for Massachusetts Form 1 (`StateTaxRegime::Flat`,
//! 5.0% Part B/A/C base rate, 8.5% Part A short-term capital gains, and 4% Fair Share Surtax
//! above `$1,083,150`) per `research/specs/2025/ma/resident.md` and `params/ma.toml`:
//! - Personal (`$4,400`/`$6,800`/`$8,800`), dependent (`$1,000`), age 65+ (`$700`), and
//!   blindness (`$2,200`) exemptions with Schedule B / Schedule D excess exemption overflow
//! - Wages (`box16` if MA public pension employee `box16 > box1`, else `box1`), pensions/annuities
//!   (Social Security and exempt govt/military pensions excluded), and 100% taxable MA bank interest
//! - Form 1 Lines 11a/11b FICA/Medicare deduction (`$2,000` cap per spouse) and Line 14 rental
//!   deduction (50% capped at `$4,000` / `$2,000` MFS)
//! - Schedule B non-MA bank interest, dividends, U.S. government obligation exclusion, `$2,000`
//!   capital loss offset, and `8.5%` STCG; Schedule D `5.0%` LTCG
//! - Form 1 Line 22 `(lo, hi]` `$50`-bin Tax Table (`$9 < l21 <= $24,000`) and flat `5%` (`> $24,000`)
//! - No Tax Status (Line 27), Limited Income Credit (Line 29), 4% Surtax (Line 28b), and
//!   refundable Child and Family Tax Credit (`$440`, Line 46)
//! - Explicit `Unsupported` scope gates (`ma.scope`) for nonresident/part-year returns, Schedule OJC,
//!   MA EITC, Senior Circuit Breaker, business income, 12% collectibles, health care penalty
//!   (`mcc_full_year == false`), and `ma.unsupported.*` flags.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim Massachusetts TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/ma.toml");

const C_FORM1: &str = "ma-dor.form1.2025; ma-dor.form1i.2025 pp.3-6, 9-17";
const C_EXEMPT: &str = "ma-dor.form1.2025 p.1 Lines 2a-2g; ma-dor.form1i.2025 p.10";
const C_PART_B: &str = "ma-dor.form1.2025 p.2 Lines 3-21; ma-dor.form1i.2025 pp.10-12";
const C_SCHB: &str = "ma-dor.schb.2025; ma-dor.form1i.2025 pp.24-27; ma-leg.mgl-c62-s4.2025";
const C_SCHD: &str = "ma-dor.schd.2025; ma-dor.form1i.2025 pp.27-29; ma-leg.mgl-c62-s4.2025";
const C_TAX: &str = "ma-dor.form1i.2025 pp.12-14, 38, Lines 22-32; ma-leg.mgl-c62-s4.2025";
const C_SURTAX: &str = "ma-dor.sch4surtax.2025; ma-dor.form1i.2025 pp.3, 14, Line 28b";
const C_CREDITS: &str =
    "ma-dor.form1.2025 pp.3-4 Lines 37-55; ma-dor.form1i.2025 pp.16-17; ma-leg.mgl-c62-s6.2025";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MaStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
}

impl MaStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hoh,
            Some("qss") => {
                if ctx.get_integer("us.dependents.count") > 0 {
                    Self::Hoh
                } else {
                    Self::Single
                }
            }
            _ => Self::Single,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub exemption: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatesParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_b_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_b_optional_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_a_interest_dividends_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_a_short_term_gains_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_a_collectibles_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_a_collectibles_long_term_deduction_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub part_c_long_term_gains_rate: Rate,
    pub tax_table_below: Money,
    pub tax_table_min_income: Money,
    pub tax_table_bin_size: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurtaxParams {
    pub source: String,
    pub threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdParams {
    pub source: String,
    pub gross_income: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaStatusMoney {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
}

impl MaStatusMoney {
    fn for_status(&self, status: MaStatus) -> Money {
        match status {
            MaStatus::Single => self.single,
            MaStatus::Mfj => self.mfj,
            MaStatus::Mfs => self.mfs,
            MaStatus::Hoh => self.hoh,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal: MaStatusMoney,
    pub dependent: Money,
    pub age_65_plus: Money,
    pub blindness: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeductionsParams {
    pub source: String,
    pub fica_medicare_cap_per_spouse: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rental_rate: Rate,
    pub rental_max: MaStatusMoney,
    pub student_loan_interest_max: Money,
    pub commuter_floor_per_person: Money,
    pub commuter_max_per_person: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub college_tuition_agi_floor_rate: Rate,
    pub ma_529_max_single_mfs_hoh: Money,
    pub ma_529_max_mfj: Money,
    pub capital_loss_against_interest_dividends_max: Money,
    pub ma_bank_interest_exemption_repealed: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoTaxStatusParams {
    pub source: String,
    pub single: Money,
    pub mfj_base: Money,
    pub hoh_base: Money,
    pub per_dependent: Money,
}

impl NoTaxStatusParams {
    fn threshold(&self, status: MaStatus, dependents: i64) -> Option<Money> {
        let base = match status {
            MaStatus::Single => self.single,
            MaStatus::Mfj => self.mfj_base,
            MaStatus::Hoh => self.hoh_base,
            MaStatus::Mfs => return None,
        };
        Some(base + mul_money_i64(self.per_dependent, dependents.max(0)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitedIncomeCreditParams {
    pub source: String,
    pub single_max: Money,
    pub mfj_base_max: Money,
    pub hoh_base_max: Money,
    pub per_dependent_max: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub excess_rate: Rate,
}

impl LimitedIncomeCreditParams {
    fn max_agi(&self, status: MaStatus, dependents: i64) -> Option<Money> {
        let base = match status {
            MaStatus::Single => self.single_max,
            MaStatus::Mfj => self.mfj_base_max,
            MaStatus::Hoh => self.hoh_base_max,
            MaStatus::Mfs => return None,
        };
        Some(base + mul_money_i64(self.per_dependent_max, dependents.max(0)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildAndFamilyCreditParams {
    pub source: String,
    pub amount_per_qualifying_individual: Money,
    pub max_qualifying_child_age_dec31: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaEitcParams {
    pub source: String,
    pub tier1_supported: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub federal_eic_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeniorCircuitBreakerParams {
    pub source: String,
    pub tier1_supported: bool,
    pub max_credit: Money,
    pub max_assessed_value: Money,
    pub income_limit_single: Money,
    pub income_limit_hoh: Money,
    pub income_limit_mfj: Money,
}

/// Verified TY2025 Massachusetts tax parameters from `params/ma.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub rates: RatesParams,
    pub surtax: SurtaxParams,
    pub filing_threshold: FilingThresholdParams,
    pub exemptions: ExemptionsParams,
    pub deductions: DeductionsParams,
    pub no_tax_status: NoTaxStatusParams,
    pub limited_income_credit: LimitedIncomeCreditParams,
    pub child_and_family_credit: ChildAndFamilyCreditParams,
    pub ma_eitc: MaEitcParams,
    pub senior_circuit_breaker: SeniorCircuitBreakerParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ma.toml"))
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

fn is_age_65_before_2026(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2025, 12, 31) >= 65)
}

fn w2_fica_medicare_for_owner(ctx: &EvalContext, target_owner: &str, cap: Money) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == target_owner {
            total += ctx.get_money(&format!("{base}.box4")).non_negative()
                + ctx.get_money(&format!("{base}.box6")).non_negative();
        }
    }
    total.min(cap).round_dollars()
}

/// Computes Schedule B / Schedule D capital gain and loss netting:
/// Returns `(net_stcg_after_lt_loss, loss_offset_against_int_div, net_ltcg_after_st_loss)`.
fn net_capital_gains_and_losses(
    st: Money,
    lt: Money,
    int_div: Money,
    max_loss_offset: Money,
) -> (Money, Money, Money) {
    let int_div_pos = int_div.non_negative();
    if st >= Money::ZERO && lt >= Money::ZERO {
        (st, lt, Money::ZERO)
    } else if st < Money::ZERO && lt >= Money::ZERO {
        let st_loss = -st;
        let lt_after = (lt - st_loss).non_negative();
        let rem_loss = (st_loss - lt).non_negative();
        let offset = rem_loss.min(max_loss_offset).min(int_div_pos);
        (Money::ZERO, lt_after, offset)
    } else if st >= Money::ZERO && lt < Money::ZERO {
        let lt_loss = -lt;
        let st_after = (st - lt_loss).non_negative();
        let rem_loss = (lt_loss - st).non_negative();
        let offset = rem_loss.min(max_loss_offset).min(int_div_pos);
        (st_after, Money::ZERO, offset)
    } else {
        let combined_loss = (-st) + (-lt);
        let offset = combined_loss.min(max_loss_offset).min(int_div_pos);
        (Money::ZERO, Money::ZERO, offset)
    }
}

fn compute_line22_tax(p: &RatesParams, l21: Money) -> Money {
    if l21 <= p.tax_table_min_income {
        return Money::ZERO;
    }
    if l21 <= p.tax_table_below {
        let bin_cents = p.tax_table_bin_size.cents();
        let half_bin_cents = bin_cents / 2;
        let rounded_cents = l21.round_dollars().cents();
        // Tax Table (lo, hi] bins: floor((l21 - $1) / $50) * $50 + $25
        let bin_lo = ((rounded_cents - 100) / bin_cents) * bin_cents;
        let midpoint = Money::from_cents(bin_lo + half_bin_cents);
        eval_flat_tax(midpoint, p.part_b_rate).round_dollars()
    } else {
        eval_flat_tax(l21, p.part_b_rate).round_dollars()
    }
}

fn count_cfc_qualifying_individuals(ctx: &EvalContext, max_child_age: i32) -> i64 {
    if MaStatus::from_ctx(ctx) == MaStatus::Mfs {
        return 0;
    }
    if !ctx
        .get("ma.child_family_credit.qualifying_count")
        .is_absent()
    {
        return ctx
            .get_integer("ma.child_family_credit.qualifying_count")
            .max(0);
    }
    if ctx.get_integer("us.dependents.count") <= 0 {
        return 0;
    }
    let mut count = 0i64;
    for base in doc_bases_person(ctx) {
        let age = ctx
            .get_date(&format!("{base}.dob"))
            .map(|dob| dob.age_on(2025, 12, 31));
        let is_child_under_limit = age.is_some_and(|a| (0..=max_child_age).contains(&a));
        let is_senior_dep = age.is_some_and(|a| a >= 65);
        let is_disabled = ctx.get_bool(&format!("{base}.is_permanently_totally_disabled"))
            || ctx.get_bool(&format!("{base}.is_disabled"));
        if is_child_under_limit || is_senior_dep || is_disabled {
            count += 1;
        }
    }
    count
}

fn doc_bases_person(ctx: &EvalContext) -> BTreeSet<String> {
    ctx.query("us.person.*.**")
        .into_iter()
        .filter_map(|(id, _)| {
            let idx = id.split('.').nth(2)?;
            idx.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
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
        "ma.unsupported.eitc" => "ma.eitc".to_string(),
        "ma.unsupported.senior_circuit_breaker" => "ma.senior_circuit_breaker".to_string(),
        "ma.unsupported.business_income" => "ma.business_income".to_string(),
        "ma.unsupported.collectibles_gains" => "ma.collectibles_gains".to_string(),
        "ma.unsupported.use_tax" => "ma.use_tax".to_string(),
        "ma.unsupported.health_care_penalty" => "ma.health_care_penalty".to_string(),
        _ => key.to_string(),
    }
}

fn register_ma_exemptions_and_part_b(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let personal = p.exemptions.personal.clone();
    money_node(
        g,
        "ma.f1.l2a",
        "Personal exemptions",
        "$4,400 (Single/MFS), $6,800 (HOH), $8,800 (MFJ)",
        C_EXEMPT,
        &["us.filing_status", "us.dependents.count"],
        move |ctx| personal.for_status(MaStatus::from_ctx(ctx)),
    )?;

    let dep_amt = p.exemptions.dependent;
    money_node(
        g,
        "ma.f1.l2b",
        "Dependent exemptions",
        "us.dependents.count * $1,000",
        C_EXEMPT,
        &["us.dependents.count"],
        move |ctx| mul_money_i64(dep_amt, ctx.get_integer("us.dependents.count").max(0)),
    )?;

    let age65_amt = p.exemptions.age_65_plus;
    money_node(
        g,
        "ma.f1.l2c",
        "Age 65 or over before 2026 exemption",
        "count(taxpayer/spouse age >= 65) * $700",
        C_EXEMPT,
        &[
            "us.filing_status",
            "us.dependents.count",
            "us.taxpayer.dob",
            "us.spouse.dob",
        ],
        move |ctx| {
            let mut count = i64::from(is_age_65_before_2026(ctx, "taxpayer"));
            if MaStatus::from_ctx(ctx) == MaStatus::Mfj {
                count += i64::from(is_age_65_before_2026(ctx, "spouse"));
            }
            mul_money_i64(age65_amt, count)
        },
    )?;

    let blind_amt = p.exemptions.blindness;
    money_node(
        g,
        "ma.f1.l2d",
        "Blindness exemption",
        "count(taxpayer/spouse blind) * $2,200",
        C_EXEMPT,
        &[
            "us.filing_status",
            "us.dependents.count",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
        ],
        move |ctx| {
            let mut count = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
            if MaStatus::from_ctx(ctx) == MaStatus::Mfj {
                count += i64::from(ctx.get_bool("us.spouse.is_blind"));
            }
            mul_money_i64(blind_amt, count)
        },
    )?;

    money_node(
        g,
        "ma.f1.l2g",
        "Total exemptions",
        "l2a + l2b + l2c + l2d",
        C_EXEMPT,
        &["ma.f1.l2a", "ma.f1.l2b", "ma.f1.l2c", "ma.f1.l2d"],
        |ctx| {
            ctx.get_money("ma.f1.l2a")
                + ctx.get_money("ma.f1.l2b")
                + ctx.get_money("ma.f1.l2c")
                + ctx.get_money("ma.f1.l2d")
        },
    )?;

    money_node(
        g,
        "ma.f1.l3",
        "Wages, salaries, tips, and other employee compensation",
        "sum of W-2 Box 16 (if Box 15 == MA and Box 16 > Box 1) else Box 1",
        C_PART_B,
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
                let box1 = ctx.get_money(&format!("{base}.box1")).non_negative();
                let box16 = ctx.get_money(&format!("{base}.box16")).non_negative();
                let is_ma = ctx
                    .get_str(&format!("{base}.box15"))
                    .is_some_and(|st| st.trim().eq_ignore_ascii_case("MA"));
                let wages = if is_ma && box16 > box1 { box16 } else { box1 };
                total += wages;
            }
            total.round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l4",
        "Taxable pensions and annuities",
        "max(0, sum(1099-R.box2a or box1) - ma.retirement.exempt_gov_pension)",
        C_PART_B,
        &["us.1099-r.*.**", "ma.retirement.exempt_gov_pension"],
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
                    .get_money("ma.retirement.exempt_gov_pension")
                    .non_negative())
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l5",
        "Interest from Massachusetts banks",
        "100% of ma.bank_interest (TY2024 exemption repeal)",
        C_PART_B,
        &["ma.bank_interest"],
        |ctx| {
            ctx.get_money("ma.bank_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l10",
        "Total 5.0% income",
        "l3 + l4 + l5",
        C_PART_B,
        &["ma.f1.l3", "ma.f1.l4", "ma.f1.l5"],
        |ctx| ctx.get_money("ma.f1.l3") + ctx.get_money("ma.f1.l4") + ctx.get_money("ma.f1.l5"),
    )?;

    let fica_cap = p.deductions.fica_medicare_cap_per_spouse;
    money_node(
        g,
        "ma.f1.l11a",
        "Taxpayer FICA, Medicare, and MA retirement deduction",
        "min($2,000, taxpayer W-2 Box 4 + Box 6)",
        C_PART_B,
        &["us.w2.*.**"],
        move |ctx| w2_fica_medicare_for_owner(ctx, "taxpayer", fica_cap),
    )?;

    money_node(
        g,
        "ma.f1.l11b",
        "Spouse FICA, Medicare, and MA retirement deduction",
        "min($2,000, spouse W-2 Box 4 + Box 6) when MFJ",
        C_PART_B,
        &["us.filing_status", "us.dependents.count", "us.w2.*.**"],
        move |ctx| {
            if MaStatus::from_ctx(ctx) == MaStatus::Mfj {
                w2_fica_medicare_for_owner(ctx, "spouse", fica_cap)
            } else {
                Money::ZERO
            }
        },
    )?;

    let rental_rate = p.deductions.rental_rate;
    let rental_max = p.deductions.rental_max.clone();
    money_node(
        g,
        "ma.f1.l14",
        "Rental deduction",
        "min(50% * ma.rent_paid, $4,000/$2,000 MFS)",
        C_PART_B,
        &["us.filing_status", "us.dependents.count", "ma.rent_paid"],
        move |ctx| {
            let max = rental_max.for_status(MaStatus::from_ctx(ctx));
            ctx.get_money("ma.rent_paid")
                .non_negative()
                .mul_rate_dollars(rental_rate)
                .min(max)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l16",
        "Total Part B deductions",
        "l11a + l11b + l14",
        C_PART_B,
        &["ma.f1.l11a", "ma.f1.l11b", "ma.f1.l14"],
        |ctx| {
            ctx.get_money("ma.f1.l11a") + ctx.get_money("ma.f1.l11b") + ctx.get_money("ma.f1.l14")
        },
    )?;

    money_node(
        g,
        "ma.f1.l17",
        "5.0% income after deductions",
        "max(0, l10 - l16)",
        C_PART_B,
        &["ma.f1.l10", "ma.f1.l16"],
        |ctx| (ctx.get_money("ma.f1.l10") - ctx.get_money("ma.f1.l16")).non_negative(),
    )?;

    money_node(
        g,
        "ma.f1.l18",
        "Total exemption amount",
        "ma.f1.l2g",
        C_PART_B,
        &["ma.f1.l2g"],
        |ctx| ctx.get_money("ma.f1.l2g"),
    )?;

    money_node(
        g,
        "ma.f1.l19",
        "5.0% income after exemptions",
        "max(0, l17 - l18)",
        C_PART_B,
        &["ma.f1.l17", "ma.f1.l18"],
        |ctx| (ctx.get_money("ma.f1.l17") - ctx.get_money("ma.f1.l18")).non_negative(),
    )
}

fn register_ma_schb_and_schd(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ma.schb.l9",
        "Net non-MA-bank interest and dividends",
        "max(0, sum(1099-INT.box1) - ma.bank_interest) + sum(1099-OID.box1) + sum(1099-DIV.box1a) + ma.interest.non_ma_muni",
        C_SCHB,
        &[
            "us.1099-int.*.box1",
            "ma.bank_interest",
            "us.1099-oid.*.box1",
            "us.1099-div.*.box1a",
            "ma.interest.non_ma_muni",
        ],
        |ctx| {
            let non_ma_int = (ctx.sum_money("us.1099-int.*.box1")
                - ctx.get_money("ma.bank_interest").non_negative())
            .non_negative();
            (non_ma_int
                + ctx.sum_money("us.1099-oid.*.box1")
                + ctx.sum_money("us.1099-div.*.box1a")
                + ctx.get_money("ma.interest.non_ma_muni").non_negative())
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.schb.l19c",
        "Net short-term capital gains or losses",
        "us.schd.l7",
        C_SCHB,
        &["us.schd.l7"],
        |ctx| ctx.get_money("us.schd.l7").round_dollars(),
    )?;

    let loss_cap = p.deductions.capital_loss_against_interest_dividends_max;
    money_node(
        g,
        "ma.schb.l35",
        "Adjusted Schedule B interest, dividends, and short-term capital gains",
        "Net interest/dividends after up to $2,000 capital loss offset plus net STCG after LT loss offset",
        C_SCHB,
        &["ma.schb.l9", "ma.schb.l19c", "us.schd.l15"],
        move |ctx| {
            let l9 = ctx.get_money("ma.schb.l9");
            let st = ctx.get_money("ma.schb.l19c");
            let lt = ctx.get_money("us.schd.l15").round_dollars();
            let (st_after, _, offset) = net_capital_gains_and_losses(st, lt, l9, loss_cap);
            ((l9 - offset).non_negative() + st_after).round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.schb.l36",
        "Excess exemptions applied to Schedule B",
        "min(schb.l35, max(0, l18 - l17)) when not MFS, else $0",
        C_SCHB,
        &[
            "us.filing_status",
            "us.dependents.count",
            "ma.schb.l35",
            "ma.f1.l17",
            "ma.f1.l18",
        ],
        |ctx| {
            if MaStatus::from_ctx(ctx) == MaStatus::Mfs {
                return Money::ZERO;
            }
            let excess = (ctx.get_money("ma.f1.l18") - ctx.get_money("ma.f1.l17")).non_negative();
            ctx.get_money("ma.schb.l35").min(excess)
        },
    )?;

    money_node(
        g,
        "ma.schb.l37",
        "Schedule B taxable income",
        "max(0, schb.l35 - schb.l36)",
        C_SCHB,
        &["ma.schb.l35", "ma.schb.l36"],
        |ctx| (ctx.get_money("ma.schb.l35") - ctx.get_money("ma.schb.l36")).non_negative(),
    )?;

    money_node(
        g,
        "ma.schb.l38",
        "Interest and dividends carried to Form 1 Line 20",
        "min(schb.l9, schb.l37)",
        C_SCHB,
        &["ma.schb.l9", "ma.schb.l37"],
        |ctx| {
            ctx.get_money("ma.schb.l9")
                .min(ctx.get_money("ma.schb.l37"))
        },
    )?;

    money_node(
        g,
        "ma.schb.l39",
        "Taxable short-term capital gains (8.5%)",
        "max(0, schb.l37 - schb.l38)",
        C_SCHB,
        &["ma.schb.l37", "ma.schb.l38"],
        |ctx| (ctx.get_money("ma.schb.l37") - ctx.get_money("ma.schb.l38")).non_negative(),
    )?;

    money_node(
        g,
        "ma.schd.l19",
        "Net long-term capital gains after short-term loss offset",
        "max(0, us.schd.l15 - net_st_loss_offset)",
        C_SCHD,
        &["ma.schb.l9", "ma.schb.l19c", "us.schd.l15"],
        move |ctx| {
            let l9 = ctx.get_money("ma.schb.l9");
            let st = ctx.get_money("ma.schb.l19c");
            let lt = ctx.get_money("us.schd.l15").round_dollars();
            let (_, lt_after, _) = net_capital_gains_and_losses(st, lt, l9, loss_cap);
            lt_after.round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.schd.l20",
        "Excess exemptions applied to Schedule D",
        "min(schd.l19, max(0, max(0, l18 - l17) - schb.l36)) when not MFS, else $0",
        C_SCHD,
        &[
            "us.filing_status",
            "us.dependents.count",
            "ma.schd.l19",
            "ma.f1.l17",
            "ma.f1.l18",
            "ma.schb.l36",
        ],
        |ctx| {
            if MaStatus::from_ctx(ctx) == MaStatus::Mfs {
                return Money::ZERO;
            }
            let excess_after_b = ((ctx.get_money("ma.f1.l18") - ctx.get_money("ma.f1.l17"))
                .non_negative()
                - ctx.get_money("ma.schb.l36"))
            .non_negative();
            ctx.get_money("ma.schd.l19").min(excess_after_b)
        },
    )?;

    money_node(
        g,
        "ma.schd.l21",
        "Taxable long-term capital gains (5.0%)",
        "max(0, schd.l19 - schd.l20)",
        C_SCHD,
        &["ma.schd.l19", "ma.schd.l20"],
        |ctx| (ctx.get_money("ma.schd.l19") - ctx.get_money("ma.schd.l20")).non_negative(),
    )
}

fn register_ma_tax_credits_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ma.f1.l20",
        "Interest and dividend income",
        "ma.schb.l38",
        C_TAX,
        &["ma.schb.l38"],
        |ctx| ctx.get_money("ma.schb.l38"),
    )?;

    money_node(
        g,
        "ma.f1.l21",
        "Total taxable 5.0% income",
        "l19 + l20",
        C_TAX,
        &["ma.f1.l19", "ma.f1.l20"],
        |ctx| ctx.get_money("ma.f1.l19") + ctx.get_money("ma.f1.l20"),
    )?;

    let rates = p.rates.clone();
    money_node(
        g,
        "ma.f1.l22",
        "Tax on 5.0% income",
        "$0 if <= $9; (lo, hi] $50-bin Tax Table if <= $24,000; 5.0% if > $24,000",
        C_TAX,
        &["ma.f1.l21"],
        move |ctx| compute_line22_tax(&rates, ctx.get_money("ma.f1.l21")),
    )?;

    let stcg_rate = p.rates.part_a_short_term_gains_rate;
    money_node(
        g,
        "ma.f1.l23a",
        "Tax on 8.5% short-term capital gains",
        "ma.schb.l39 * 8.5%",
        C_TAX,
        &["ma.schb.l39"],
        move |ctx| eval_flat_tax(ctx.get_money("ma.schb.l39"), stcg_rate).round_dollars(),
    )?;

    money_node(
        g,
        "ma.f1.l23b",
        "Tax on 12% collectibles gains",
        "$0 in Tier 1 (collectibles guarded in ma.scope)",
        C_TAX,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "ma.f1.l23",
        "Total tax on Schedule B capital gains",
        "l23a + l23b",
        C_TAX,
        &["ma.f1.l23a", "ma.f1.l23b"],
        |ctx| ctx.get_money("ma.f1.l23a") + ctx.get_money("ma.f1.l23b"),
    )?;

    let ltcg_rate = p.rates.part_c_long_term_gains_rate;
    money_node(
        g,
        "ma.f1.l24",
        "Tax on long-term capital gains (5.0%)",
        "ma.schd.l21 * 5.0%",
        C_TAX,
        &["ma.schd.l21"],
        move |ctx| eval_flat_tax(ctx.get_money("ma.schd.l21"), ltcg_rate).round_dollars(),
    )?;

    money_node(
        g,
        "ma.f1.ws.agi.l7",
        "Massachusetts Adjusted Gross Income (Worksheet)",
        "l10 + max(0, schb.l35) + max(0, schd.l19)",
        C_TAX,
        &["ma.f1.l10", "ma.schb.l35", "ma.schd.l19"],
        |ctx| {
            ctx.get_money("ma.f1.l10")
                + ctx.get_money("ma.schb.l35").non_negative()
                + ctx.get_money("ma.schd.l19").non_negative()
        },
    )?;

    let nts = p.no_tax_status.clone();
    node(
        g,
        "ma.f1.l27",
        "No Tax Status indicator",
        "True if not MFS and MA AGI <= NTS threshold",
        C_TAX,
        &["us.filing_status", "us.dependents.count", "ma.f1.ws.agi.l7"],
        move |ctx| {
            let status = MaStatus::from_ctx(ctx);
            let deps = ctx.get_integer("us.dependents.count").max(0);
            let qualifies = nts
                .threshold(status, deps)
                .is_some_and(|limit| ctx.get_money("ma.f1.ws.agi.l7") <= limit);
            Value::Bool(qualifies)
        },
    )?;

    money_node(
        g,
        "ma.f1.l28a",
        "Income tax before 4% surtax",
        "$0 if No Tax Status (l27), else l22 + l23 + l24",
        C_TAX,
        &["ma.f1.l27", "ma.f1.l22", "ma.f1.l23", "ma.f1.l24"],
        |ctx| {
            if ctx.get_bool("ma.f1.l27") {
                Money::ZERO
            } else {
                ctx.get_money("ma.f1.l22") + ctx.get_money("ma.f1.l23") + ctx.get_money("ma.f1.l24")
            }
        },
    )?;

    money_node(
        g,
        "ma.sch4surtax.l4",
        "Combined taxable income for 4% surtax",
        "max(0, l19) + max(0, schb.l37) + max(0, schd.l21)",
        C_SURTAX,
        &["ma.f1.l19", "ma.schb.l37", "ma.schd.l21"],
        |ctx| {
            ctx.get_money("ma.f1.l19").non_negative()
                + ctx.get_money("ma.schb.l37").non_negative()
                + ctx.get_money("ma.schd.l21").non_negative()
        },
    )?;

    let surtax_thresh = p.surtax.threshold;
    let surtax_rate = p.surtax.rate;
    money_node(
        g,
        "ma.f1.l28b",
        "4% surtax on taxable income over $1,083,150",
        "max(0, sch4surtax.l4 - $1,083,150) * 4%",
        C_SURTAX,
        &["ma.sch4surtax.l4"],
        move |ctx| {
            let excess = (ctx.get_money("ma.sch4surtax.l4") - surtax_thresh).non_negative();
            eval_flat_tax(excess, surtax_rate).round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l28",
        "Total income tax",
        "l28a + l28b",
        C_TAX,
        &["ma.f1.l28a", "ma.f1.l28b"],
        |ctx| ctx.get_money("ma.f1.l28a") + ctx.get_money("ma.f1.l28b"),
    )?;

    let lic = p.limited_income_credit.clone();
    let nts_for_lic = p.no_tax_status.clone();
    money_node(
        g,
        "ma.f1.l29",
        "Limited Income Credit",
        "If eligible (not MFS, not NTS, MA AGI <= LIC max): max(0, l28 - 10% * (MA AGI - NTS threshold))",
        C_TAX,
        &[
            "us.filing_status",
            "us.dependents.count",
            "ma.f1.l27",
            "ma.f1.ws.agi.l7",
            "ma.f1.l28",
        ],
        move |ctx| {
            if ctx.get_bool("ma.f1.l27") {
                return Money::ZERO;
            }
            let status = MaStatus::from_ctx(ctx);
            let deps = ctx.get_integer("us.dependents.count").max(0);
            let agi = ctx.get_money("ma.f1.ws.agi.l7");
            let (Some(lic_max), Some(nts_thresh)) = (
                lic.max_agi(status, deps),
                nts_for_lic.threshold(status, deps),
            ) else {
                return Money::ZERO;
            };
            if agi > lic_max {
                return Money::ZERO;
            }
            let cap_tax =
                eval_flat_tax((agi - nts_thresh).non_negative(), lic.excess_rate).round_dollars();
            (ctx.get_money("ma.f1.l28") - cap_tax).non_negative()
        },
    )?;

    money_node(
        g,
        "ma.f1.l32",
        "Income tax after credits",
        "max(0, l28 - l29)",
        C_TAX,
        &["ma.f1.l28", "ma.f1.l29"],
        |ctx| (ctx.get_money("ma.f1.l28") - ctx.get_money("ma.f1.l29")).non_negative(),
    )?;

    money_node(
        g,
        "ma.f1.l37",
        "Total tax after credits, use tax, and health care penalty",
        "ma.f1.l32",
        C_CREDITS,
        &["ma.f1.l32"],
        |ctx| ctx.get_money("ma.f1.l32"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "ma.f1.l38",
        "Massachusetts income tax withheld",
        "sum_state_w2_withholding(MA) + sum_state_1099_withholding(MA)",
        C_CREDITS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "MA") + sum_state_1099_withholding(ctx, "MA"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ma.f1.l39",
        "2024 overpayment applied to 2025 estimated tax",
        "$0 in Tier 1 (included in ma.estimated_payments on Line 40)",
        C_CREDITS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "ma.f1.l40",
        "2025 Massachusetts estimated tax payments",
        "ma.estimated_payments",
        C_CREDITS,
        &["ma.estimated_payments"],
        |ctx| {
            ctx.get_money("ma.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    let cfc_amt = p.child_and_family_credit.amount_per_qualifying_individual;
    let cfc_age = p.child_and_family_credit.max_qualifying_child_age_dec31;
    money_node(
        g,
        "ma.f1.l46",
        "Child and Family Tax Credit",
        "qualifying_individuals * $440 (not allowed for MFS)",
        C_CREDITS,
        &[
            "us.filing_status",
            "ma.child_family_credit.qualifying_count",
            "us.dependents.count",
            "us.person.*.**",
        ],
        move |ctx| mul_money_i64(cfc_amt, count_cfc_qualifying_individuals(ctx, cfc_age)),
    )?;

    money_node(
        g,
        "ma.f1.l48",
        "Total refundable credits",
        "ma.f1.l46",
        C_CREDITS,
        &["ma.f1.l46"],
        |ctx| ctx.get_money("ma.f1.l46"),
    )?;

    money_node(
        g,
        "ma.f1.l51",
        "Total withholding, payments, and refundable credits",
        "l38 + l39 + l40 + l48",
        C_CREDITS,
        &["ma.f1.l38", "ma.f1.l39", "ma.f1.l40", "ma.f1.l48"],
        |ctx| {
            ctx.get_money("ma.f1.l38")
                + ctx.get_money("ma.f1.l39")
                + ctx.get_money("ma.f1.l40")
                + ctx.get_money("ma.f1.l48")
        },
    )?;

    money_node(
        g,
        "ma.f1.l52",
        "Overpayment",
        "max(0, l51 - l37)",
        C_CREDITS,
        &["ma.f1.l51", "ma.f1.l37"],
        |ctx| (ctx.get_money("ma.f1.l51") - ctx.get_money("ma.f1.l37")).non_negative(),
    )?;

    money_node(
        g,
        "ma.f1.l55",
        "Tax due",
        "max(0, l37 - l51)",
        C_CREDITS,
        &["ma.f1.l37", "ma.f1.l51"],
        |ctx| (ctx.get_money("ma.f1.l37") - ctx.get_money("ma.f1.l51")).non_negative(),
    )?;

    money_node(
        g,
        "ma.summary.agi",
        "Massachusetts AGI",
        "ma.f1.ws.agi.l7",
        C_TAX,
        &["ma.f1.ws.agi.l7"],
        |ctx| ctx.get_money("ma.f1.ws.agi.l7"),
    )?;

    money_node(
        g,
        "ma.summary.total_tax",
        "Massachusetts total tax",
        "ma.f1.l37",
        C_CREDITS,
        &["ma.f1.l37"],
        |ctx| ctx.get_money("ma.f1.l37"),
    )?;

    money_node(
        g,
        "ma.summary.refund_or_owed",
        "Massachusetts refund or amount owed",
        "ma.f1.l51 - ma.f1.l37",
        C_CREDITS,
        &["ma.f1.l51", "ma.f1.l37"],
        |ctx| ctx.get_money("ma.f1.l51") - ctx.get_money("ma.f1.l37"),
    )?;

    // Derived PDF checkbox, count, and split-line nodes for Form 1.
    money_node(
        g,
        "ma.f1.l0.fed_total_income",
        "Federal total income (Form 1040 Line 9)",
        "us.f1040.l9",
        C_FORM1,
        &["us.f1040.l9"],
        |ctx| ctx.get_money("us.f1040.l9").round_dollars(),
    )?;
    node(
        g,
        "ma.f1.l0.fed_total_income_loss",
        "Federal total income loss box",
        "us.f1040.l9 < 0",
        C_FORM1,
        &["ma.f1.l0.fed_total_income"],
        |ctx| Value::Bool(ctx.get_money("ma.f1.l0.fed_total_income") < Money::ZERO),
    )?;
    money_node(
        g,
        "ma.f1.l0.fed_agi",
        "Federal adjusted gross income (Form 1040 Line 11a)",
        "us.f1040.l11a",
        C_FORM1,
        &["us.f1040.l11a"],
        |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
    )?;
    node(
        g,
        "ma.f1.l0.fed_agi_loss",
        "Federal AGI loss box",
        "us.f1040.l11a < 0",
        C_FORM1,
        &["ma.f1.l0.fed_agi"],
        |ctx| Value::Bool(ctx.get_money("ma.f1.l0.fed_agi") < Money::ZERO),
    )?;

    for (id, label, target) in [
        ("ma.f1.l1.single", "Filing status: Single", MaStatus::Single),
        (
            "ma.f1.l1.mfj",
            "Filing status: Married filing jointly",
            MaStatus::Mfj,
        ),
        (
            "ma.f1.l1.mfs",
            "Filing status: Married filing separately",
            MaStatus::Mfs,
        ),
        (
            "ma.f1.l1.hoh",
            "Filing status: Head of household",
            MaStatus::Hoh,
        ),
    ] {
        node(
            g,
            id,
            label,
            "Form 1 Line 1 filing status oval",
            C_FORM1,
            &["us.filing_status", "us.dependents.count"],
            move |ctx| Value::Bool(MaStatus::from_ctx(ctx) == target),
        )?;
    }

    node(
        g,
        "ma.f1.l2b.count",
        "Number of dependents",
        "us.dependents.count",
        C_EXEMPT,
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;
    node(
        g,
        "ma.f1.l2c.taxpayer",
        "Taxpayer age 65 or over before 2026",
        "Taxpayer born before 1961-01-01",
        C_EXEMPT,
        &["us.taxpayer.dob"],
        |ctx| Value::Bool(is_age_65_before_2026(ctx, "taxpayer")),
    )?;
    node(
        g,
        "ma.f1.l2c.spouse",
        "Spouse age 65 or over before 2026",
        "Spouse born before 1961-01-01 (MFJ)",
        C_EXEMPT,
        &["us.filing_status", "us.spouse.dob"],
        |ctx| {
            Value::Bool(
                MaStatus::from_ctx(ctx) == MaStatus::Mfj && is_age_65_before_2026(ctx, "spouse"),
            )
        },
    )?;
    node(
        g,
        "ma.f1.l2c.count",
        "Count of age 65 or over exemptions",
        "l2c.taxpayer + l2c.spouse",
        C_EXEMPT,
        &["ma.f1.l2c.taxpayer", "ma.f1.l2c.spouse"],
        |ctx| {
            Value::Integer(
                i64::from(ctx.get_bool("ma.f1.l2c.taxpayer"))
                    + i64::from(ctx.get_bool("ma.f1.l2c.spouse")),
            )
        },
    )?;
    node(
        g,
        "ma.f1.l2d.taxpayer",
        "Taxpayer blindness exemption",
        "us.taxpayer.is_blind",
        C_EXEMPT,
        &["us.taxpayer.is_blind"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.is_blind")),
    )?;
    node(
        g,
        "ma.f1.l2d.spouse",
        "Spouse blindness exemption",
        "us.spouse.is_blind (MFJ)",
        C_EXEMPT,
        &["us.filing_status", "us.spouse.is_blind"],
        |ctx| {
            Value::Bool(
                MaStatus::from_ctx(ctx) == MaStatus::Mfj && ctx.get_bool("us.spouse.is_blind"),
            )
        },
    )?;
    node(
        g,
        "ma.f1.l2d.count",
        "Count of blindness exemptions",
        "l2d.taxpayer + l2d.spouse",
        C_EXEMPT,
        &["ma.f1.l2d.taxpayer", "ma.f1.l2d.spouse"],
        |ctx| {
            Value::Integer(
                i64::from(ctx.get_bool("ma.f1.l2d.taxpayer"))
                    + i64::from(ctx.get_bool("ma.f1.l2d.spouse")),
            )
        },
    )?;
    money_node(
        g,
        "ma.f1.l14a",
        "Qualified rent paid in 2025",
        "ma.rent_paid",
        C_PART_B,
        &["ma.rent_paid"],
        |ctx| ctx.get_money("ma.rent_paid").non_negative().round_dollars(),
    )?;
    money_node(
        g,
        "ma.f1.l23a.base",
        "8.5% Schedule B income",
        "ma.schb.l39",
        C_SCHB,
        &["ma.schb.l39"],
        |ctx| ctx.get_money("ma.schb.l39"),
    )?;
    money_node(
        g,
        "ma.f1.l38a",
        "Massachusetts tax withheld from W-2",
        "sum_state_w2_withholding(MA)",
        C_CREDITS,
        STATE_W2_WITHHOLDING_DEPS,
        |ctx| sum_state_w2_withholding(ctx, "MA").round_dollars(),
    )?;
    money_node(
        g,
        "ma.f1.l38b",
        "Massachusetts tax withheld from 1099/W-2G",
        "sum_state_1099_withholding(MA)",
        C_CREDITS,
        STATE_1099_WITHHOLDING_DEPS,
        |ctx| sum_state_1099_withholding(ctx, "MA").round_dollars(),
    )?;
    node(
        g,
        "ma.f1.l46a",
        "Child and Family Tax Credit qualifying dependents",
        "count_cfc_qualifying_individuals",
        C_CREDITS,
        &[
            "us.filing_status",
            "ma.child_family_credit.qualifying_count",
            "us.dependents.count",
            "us.person.*.**",
        ],
        move |ctx| Value::Integer(count_cfc_qualifying_individuals(ctx, cfc_age)),
    )?;
    money_node(
        g,
        "ma.f1.l46b",
        "Child and Family Tax Credit per qualifying individual",
        "$440 when qualifying count > 0",
        C_CREDITS,
        &["ma.f1.l46a"],
        move |ctx| {
            if ctx.get_integer("ma.f1.l46a") > 0 {
                cfc_amt
            } else {
                Money::ZERO
            }
        },
    )?;
    money_node(
        g,
        "ma.f1.l54",
        "Massachusetts refund",
        "ma.f1.l52",
        C_CREDITS,
        &["ma.f1.l52"],
        |ctx| ctx.get_money("ma.f1.l52"),
    )
}

fn register_ma_scope(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let eitc_cite = p.ma_eitc.source.clone();
    node(
        g,
        "ma.scope",
        "Massachusetts Tier 1 full-year resident scope gate",
        "Validates full-year residency, Schedule OJC, MA EITC, health care coverage, business income, 12% collectibles, and unsupported flags",
        C_FORM1,
        &[
            "ma.residency",
            "ma.other_state_credit_claimed",
            "ma.health_coverage.mcc_full_year",
            "ma.unsupported.*",
            "us.f1040.l27a",
            "us.schc.l31",
            "us.sch1.l5",
            "us.schf.l34",
            "us.schd.ws.rate28.l1",
            "us.schd.ws.rate28.l4",
        ],
        move |ctx| {
            let mut in_scope = true;
            let mut emitted: BTreeSet<String> = BTreeSet::new();

            if let Some(res) = ctx.get_str("ma.residency")
                && res != "full_year_resident"
            {
                in_scope = false;
                emitted.insert("ma.nonresident_part_year".into());
                ctx.emit_unsupported(
                    "Part-year and nonresident Massachusetts returns (Form 1-NR/PY) are outside Tier 1 scope",
                    vec!["ma.nonresident_part_year".into()],
                    Some("ma-dor.form1nrpyi.2025".into()),
                );
            }

            if ctx.get_bool("ma.other_state_credit_claimed") {
                in_scope = false;
                emitted.insert("ma.other_state_credit".into());
                ctx.emit_unsupported(
                    "Massachusetts Schedule OJC credit for income taxes paid to another jurisdiction (Line 30) is outside Tier 1 scope",
                    vec!["ma.other_state_credit".into()],
                    Some("ma-dor.schojc.2025; ma-dor.form1i.2025 pp.14-15".into()),
                );
            }

            if ctx.get("ma.health_coverage.mcc_full_year").as_bool() == Some(false) {
                in_scope = false;
                emitted.insert("ma.health_care_penalty".into());
                ctx.emit_unsupported(
                    "Massachusetts Schedule HC health care penalty (Form 1 Line 35) is outside Tier 1 scope",
                    vec!["ma.health_care_penalty".into()],
                    Some("ma-dor.form1i.2025 pp.3, 16, Line 35".into()),
                );
            }

            if ctx.get_money("us.f1040.l27a") > Money::ZERO {
                in_scope = false;
                emitted.insert("ma.eitc".into());
                ctx.emit_unsupported(
                    "Massachusetts Earned Income Credit (Form 1 Line 43) is outside Tier 1 scope",
                    vec!["ma.eitc".into()],
                    Some(eitc_cite.clone()),
                );
            }

            if ctx.get_money("us.schc.l31") != Money::ZERO
                || ctx.get_money("us.sch1.l5") != Money::ZERO
                || ctx.get_money("us.schf.l34") != Money::ZERO
            {
                in_scope = false;
                emitted.insert("ma.business_income".into());
                ctx.emit_unsupported(
                    "Massachusetts Schedule C/E/F business, rental, and pass-through income/losses are outside Tier 1 scope",
                    vec!["ma.business_income".into()],
                    Some(C_FORM1.into()),
                );
            }

            if ctx.get_money("us.schd.ws.rate28.l1") != Money::ZERO
                || ctx.get_money("us.schd.ws.rate28.l4") != Money::ZERO
            {
                in_scope = false;
                emitted.insert("ma.collectibles_gains".into());
                ctx.emit_unsupported(
                    "Massachusetts 12% collectibles capital gains (Schedule B Line 23b) are outside Tier 1 scope",
                    vec!["ma.collectibles_gains".into()],
                    Some(C_SCHB.into()),
                );
            }

            for (key, val) in ctx.query("ma.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    let mapped = map_unsupported_id(key);
                    if emitted.insert(mapped.clone()) {
                        ctx.emit_unsupported(
                            format!("{mapped} is outside supported Massachusetts Tier 1 scope"),
                            vec![mapped],
                            Some(C_FORM1.into()),
                        );
                    }
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Massachusetts TY2025 [`StateModule`] (`Form 1`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Massachusetts2025;

impl StateModule for Massachusetts2025 {
    fn state_code(&self) -> &str {
        "ma"
    }

    fn display_name(&self) -> &str {
        "Massachusetts"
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
        Some("ma.f1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ma.f1", "Form 1 — Massachusetts Resident Income Tax Return"),
            StateFormMeta::new(
                "ma.schb",
                "Schedule B — Interest, Dividends and Certain Capital Gains and Losses",
            ),
            StateFormMeta::new(
                "ma.schd",
                "Schedule D — Long-Term Capital Gains and Losses Excluding Collectibles",
            ),
            StateFormMeta::new(
                "ma.sch4surtax",
                "Schedule 4% Surtax — Additional Tax on Income Over $1,083,150",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ma.summary.total_tax".into()),
            refund_or_owed_line: Some("ma.summary.refund_or_owed".into()),
            agi_line: Some("ma.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f1" | "ma.f1" => Some(true),
            "schb" | "ma.schb" => {
                Some(m("ma.schb.l9") > Money::ZERO || m("ma.schb.l19c") != Money::ZERO)
            }
            "schd" | "ma.schd" => Some(m("ma.schd.l19") > Money::ZERO),
            "sch4surtax" | "ma.sch4surtax" => Some(m("ma.f1.l28b") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // ma-dor.form1i.2025 p. 20; ma-dor.form1.2025 p. 4 Lines 54-55: Form 1 mailing addresses.
        let due = graph
            .get_value("ma.f1.l55")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Massachusetts Department of Revenue".into(),
                "PO Box 7003".into(),
                "Boston, MA 02204-7003".into(),
            ]
        } else {
            vec![
                "Massachusetts Department of Revenue".into(),
                "PO Box 7000".into(),
                "Boston, MA 02204-7000".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "Enclose all Form(s) W-2, W-2G, and 1099 (with Schedule 62-WH) showing Massachusetts tax withheld.".into(),
                "Complete and enclose Schedule HC (Health Care Information) and Schedule DI if claiming dependents.".into(),
                "Sign and date Form 1 page 1 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        graph.register_batch(|g| {
            register_ma_exemptions_and_part_b(g, p)?;
            register_ma_schb_and_schd(g, p)?;
            register_ma_tax_credits_and_summary(g, p)?;
            register_ma_scope(g, p)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ma", "Massachusetts", C_FORM1, false);

        for (fact, kind, label, help, cite) in [
            (
                "ma.bank_interest",
                QuestionKind::Money,
                "Interest from Massachusetts banks",
                "Subset of Form 1099-INT Box 1 earned from Massachusetts banks (100% taxable on Form 1 Line 5 effective TY2024).",
                C_PART_B,
            ),
            (
                "ma.interest.non_ma_muni",
                QuestionKind::Money,
                "Non-Massachusetts state and municipal bond interest",
                "Interest from obligations of states or political subdivisions other than Massachusetts (taxable on Schedule B Line 3).",
                C_SCHB,
            ),
            (
                "ma.rent_paid",
                QuestionKind::Money,
                "2025 Massachusetts rent paid on principal residence",
                "Total rent paid for your Massachusetts principal residence in 2025 (50% deductible up to $4,000, or $2,000 MFS).",
                C_PART_B,
            ),
            (
                "ma.retirement.exempt_gov_pension",
                QuestionKind::Money,
                "Exempt contributory government or U.S. military pension on Form 1099-R",
                "Contributory U.S., Massachusetts, or military pension included on 1099-R that is exempt in Massachusetts.",
                C_PART_B,
            ),
            (
                "ma.child_family_credit.qualifying_count",
                QuestionKind::Count,
                "Child and Family Tax Credit qualifying individuals override",
                "Optional override count for Form 1 Line 46 ($440 per qualifying individual under age 13, disabled, or 65+ dependent).",
                C_CREDITS,
            ),
            (
                "ma.health_coverage.mcc_full_year",
                QuestionKind::Bool,
                "Maintained Massachusetts Minimum Creditable Coverage all year",
                "Leave checked (or blank) if covered all year; unchecking triggers the Schedule HC health care penalty boundary.",
                C_FORM1,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ma", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Massachusetts TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Massachusetts2025)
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
        m.register_rules(&mut graph).expect("ma register_rules");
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
        assert_eq!(p.flat_tax.rate, Rate::percent("5").unwrap());
        assert_eq!(
            p.rates.part_a_short_term_gains_rate,
            Rate::percent("8.5").unwrap()
        );
        assert_eq!(p.surtax.threshold, Money::from_dollars(1_083_150));
        assert_eq!(
            p.child_and_family_credit.amount_per_qualifying_individual,
            Money::from_dollars(440)
        );
        assert!(p.deductions.ma_bank_interest_exemption_repealed);

        let bad = PARAMS_TOML.replace("surtax", "millionaire_tax");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn line22_tax_table_boundaries_and_5pct_transition() {
        let rates = &Params::load().rates;
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(9)),
            Money::ZERO
        );
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(10)),
            Money::from_dollars(1)
        );
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(50)),
            Money::from_dollars(1)
        );
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(51)),
            Money::from_dollars(4)
        );
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(24_000)),
            Money::from_dollars(1_199)
        );
        assert_eq!(
            compute_line22_tax(rates, Money::from_dollars(24_001)),
            Money::from_dollars(1_200)
        );
    }

    #[test]
    fn fixture_single_w2_renter() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-single-w2-renter.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_cfc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-mfj-dependents-cfc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_treasury_exempt() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-senior-ss-treasury-exempt.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_stcg_ltcg_surtax() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-investor-stcg-ltcg-surtax.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_nonresident_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-nonresident-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ma.nonresident_part_year".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_other_state_credit_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ma/ma-other-state-credit-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ma.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
