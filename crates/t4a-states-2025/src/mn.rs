//! Minnesota tax year 2025 module (`mn` — Form M1, Schedules M1M, M1DQC,
//! M1CWFC, NIIT, and M1W).
//!
//! Implements TY2025 Minnesota full-year resident individual income tax per
//! `research/specs/2025/mn/resident.md` and `crates/t4a-states-2025/params/mn.toml`:
//! - Federal AGI starting point (`Form M1` line 1)
//! - Minnesota Standard Deduction (`$14,950`/`$29,900`/`$22,500`, age 65+/blind
//!   additions `$2,000`/`$1,550`, dependent limitation, Worksheets A/B `3%`/`10%`
//!   phaseout up to `80%`)
//! - Dependent Exemptions (`$5,200` per dependent on `Schedule M1DQC` with AGI phaseout)
//! - `Form M1` line 6 state tax refund subtraction & `Schedule M1M` additions/subtractions
//!   (line 1 non-MN municipal interest, line 12 Social Security Subtraction using
//!   Simplified & Alternative Methods, line 14 U.S. government bond interest)
//! - TY2025 Tax Tables (`< $86,800`, `$100` midpoint bins) and Tax Rate Schedules
//!   (`>= $86,800`; `5.35%`/`6.80%`/`7.85%`/`9.85%`)
//! - `Schedule NIIT` (`1%` Net Investment Income Tax over `$1,000,000`)
//! - `Schedule M1CWFC` (Child Tax Credit `$1,750`/child + Working Family Credit `4%`
//!   up to `$9,480` + Qualifying Older Child tiers, without advance CTC)
//! - Minnesota `W-2`/`1099`/`W-2G` withholding (`Schedule M1W`) and estimated payments
//! - Explicit `Unsupported` scope gates (`mn.scope`) for `Schedule M1NR` (`mn.residency`),
//!   `Schedule M1CR`/`M1RCR` (`mn.other_state_credit`), `Schedule M1SA` (`mn.itemized_deductions`),
//!   `Schedule M1NC` (`mn.m1nc`), MN AMT (`mn.amt`), advance CTC (`mn.ctc_advance`),
//!   Class 2a NIIT (`mn.niit.class2a`), `M1MA`/`M1RENT`, unsplit municipal interest
//!   (`mn.muni_interest`), and `mn.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Minnesota TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/mn.toml");

const TAX_YEAR: i32 = 2025;

const CITE_M1: &str = "mn-dor.m1.2025; mn-dor.m1-inst.2025 pp.6-21";
const CITE_M1M: &str = "mn-dor.m1m.2025; mn-dor.m1-inst.2025 p.15; mn-leg.stat-290-0132.2025";
const CITE_STD_DED: &str = "mn-dor.m1-inst.2025 pp.4, 12-14 (Line 4 & Worksheets A/B)";
const CITE_M1DQC: &str = "mn-dor.m1dqc.2025; mn-dor.m1-inst.2025 pp.4, 14 (Line 5)";
const CITE_TAX: &str =
    "mn-dor.m1-inst.2025 pp.16, 32-39; mn-leg.stat-290-06.2025 (Minn. Stat. §290.06 subd. 2c)";
const CITE_NIIT: &str =
    "mn-dor.niit.2025 pp.1-4; mn-dor.m1-inst.2025 pp.16-17; mn-leg.stat-290-033.2025";
const CITE_M1CWFC: &str = "mn-dor.m1cwfc.2025 pp.1-6; mn-dor.m1-inst.2025 pp.18-19";
const CITE_PAYMENTS: &str = "mn-dor.m1w.2025; mn-dor.m1-inst.2025 pp.18-21";
const CITE_SCOPE: &str =
    "mn-dor.m1-inst.2025 pp.3-7, 12, 16-17; mn-dor.m1sa.2025; mn-dor.m1nr.2025; mn-dor.m1cr.2025";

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
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBracketsParams {
    fn for_status(&self, status: FilingStatus) -> &[Bracket] {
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
pub struct TaxTableParams {
    pub source: String,
    pub use_table_below: Money,
    pub first_nonzero_at: Money,
    pub first_interval_midpoint: Money,
    pub interval_width: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NiitParams {
    pub source: String,
    pub note: String,
    pub threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub basic: ByStatus<Money>,
    pub additional_age_or_blind: ByStatus<Money>,
    pub dependent_min: Money,
    pub dependent_earned_threshold: Money,
    pub dependent_earned_add: Money,
    pub dependent_cap_base: Money,
    pub phaseout_start_other: Money,
    pub phaseout_start_mfs: Money,
    pub phaseout_step1_cap_other: Money,
    pub phaseout_step1_cap_mfs: Money,
    pub phaseout_step1_agi_other: Money,
    pub phaseout_step1_agi_mfs: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_step1_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_step2_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_max_reduction_rate: Rate,
    pub phaseout_full_cap_agi: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentExemptionsParams {
    pub source: String,
    pub amount_per_dependent: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_max_excess_other: Money,
    pub phaseout_max_excess_mfs: Money,
    pub phaseout_step_other: Money,
    pub phaseout_step_mfs: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_reduction_per_step_pct: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecuritySubtractionParams {
    pub source: String,
    pub simplified_threshold: ByStatus<Money>,
    pub simplified_step_other: Money,
    pub simplified_step_mfs: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub simplified_reduction_per_step_pct: Rate,
    pub alternative_threshold: ByStatus<Money>,
    pub alternative_max_subtraction: ByStatus<Money>,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub alternative_phaseout_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildAndWorkingFamilyCreditsParams {
    pub source: String,
    pub investment_income_limit: Money,
    pub wfc_earned_cap: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub wfc_earned_rate: Rate,
    pub older_child_1: Money,
    pub older_child_2: Money,
    pub older_child_3_plus: Money,
    pub ctc_per_qualifying_child: Money,
    pub phaseout_threshold_mfj: Money,
    pub phaseout_threshold_other: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate_older_only: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate_default: Rate,
}

/// Verified TY2025 Minnesota tax parameters from `params/mn.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub net_investment_income_tax: NiitParams,
    pub standard_deduction: StandardDeductionParams,
    pub dependent_exemptions: DependentExemptionsParams,
    pub social_security_subtraction: SocialSecuritySubtractionParams,
    pub child_and_working_family_credits: ChildAndWorkingFamilyCreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/mn.toml"))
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

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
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

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-int") {
        let gross = ctx.get_money(&format!("{base}.box3")).non_negative();
        let premium = ctx.get_money(&format!("{base}.box12")).non_negative();
        let net_of_premium = ctx.get_bool(&format!("{base}.is_interest_net_of_premium"));
        let elected = ctx.get_bool(&format!("{base}.is_amortization_elected"));
        let adjusted = if !premium.is_zero() && !net_of_premium && elected {
            (gross - premium).non_negative()
        } else {
            gross
        };
        let prior = ctx
            .get_money(&format!("{base}.previously_reported_interest"))
            .non_negative();
        total += (adjusted - prior).non_negative();
    }
    total
}

fn is_age_65_by_jan1_2026(ctx: &EvalContext, person: &str) -> bool {
    let Some(dob) = ctx.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    let cutoff = Date::from_ymd(1961, 1, 2).expect("valid date");
    dob < cutoff
}

fn compute_standard_deduction(ctx: &EvalContext, p: &StandardDeductionParams) -> Money {
    let status = FilingStatus::from_ctx(ctx);
    if status == FilingStatus::Mfs
        && (ctx.get_bool("mn.spouse_itemizes") || ctx.get_bool("us.spouse.itemizes_separate"))
    {
        return Money::ZERO;
    }

    let basic = *p.basic.get(status);
    let include_spouse = status == FilingStatus::Mfj
        || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
    let age_blind_boxes = i64::from(is_age_65_by_jan1_2026(ctx, "taxpayer"))
        + i64::from(ctx.get_bool("us.taxpayer.is_blind"))
        + if include_spouse {
            i64::from(is_age_65_by_jan1_2026(ctx, "spouse"))
                + i64::from(ctx.get_bool("us.spouse.is_blind"))
        } else {
            0
        };
    let per_box = *p.additional_age_or_blind.get(status);
    let additional = Money::from_cents(age_blind_boxes * per_box.cents());

    let is_dependent = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
    let unreduced = if is_dependent {
        let earned = ctx
            .get_money("us.f1040.ws.std_ded_dep.earned_income")
            .non_negative();
        let base_dep = (earned + p.dependent_earned_add)
            .max(p.dependent_min)
            .min(p.dependent_cap_base);
        (base_dep + additional).min(basic + additional)
    } else {
        basic + additional
    };

    let agi = ctx.get_money("mn.m1.l1");
    let start = if status == FilingStatus::Mfs {
        p.phaseout_start_mfs
    } else {
        p.phaseout_start_other
    };
    if agi <= start {
        return unreduced;
    }

    let step1_cap = if status == FilingStatus::Mfs {
        p.phaseout_step1_cap_mfs
    } else {
        p.phaseout_step1_cap_other
    };
    let excess = (agi - start).non_negative();
    let step1 = excess.min(step1_cap).mul_rate(p.phaseout_step1_rate);
    let step2 = (excess - step1_cap)
        .non_negative()
        .mul_rate(p.phaseout_step2_rate);
    let max_red = unreduced.mul_rate(p.phaseout_max_reduction_rate);
    let reduction = (step1 + step2).min(max_red).round_dollars();
    (unreduced - reduction).non_negative()
}

fn compute_dependent_exemptions(ctx: &EvalContext, p: &DependentExemptionsParams) -> Money {
    let status = FilingStatus::from_ctx(ctx);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return Money::ZERO;
    }
    let count = ctx.get_integer("us.dependents.count").max(0);
    if count == 0 {
        return Money::ZERO;
    }
    let gross = Money::from_cents(count * p.amount_per_dependent.cents());
    let agi = ctx.get_money("mn.m1.l1");
    let thresh = *p.phaseout_threshold.get(status);
    if agi <= thresh {
        return gross;
    }
    let excess = agi - thresh;
    let max_excess = if status == FilingStatus::Mfs {
        p.phaseout_max_excess_mfs
    } else {
        p.phaseout_max_excess_other
    };
    if excess > max_excess {
        return Money::ZERO;
    }
    let step = if status == FilingStatus::Mfs {
        p.phaseout_step_mfs
    } else {
        p.phaseout_step_other
    };
    let steps = (excess.cents() + step.cents() - 1) / step.cents();
    let pct_per_step = p.phaseout_reduction_per_step_pct;
    let total_rate = (pct_per_step * Rate::new(i128::from(steps), 1)).clamp_unit();
    let reduction = gross.mul_rate(total_rate).round_dollars();
    (gross - reduction).non_negative()
}

fn compute_ss_subtraction(ctx: &EvalContext, p: &SocialSecuritySubtractionParams) -> Money {
    let taxable_ss = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    if taxable_ss.is_zero() {
        return Money::ZERO;
    }

    let status = FilingStatus::from_ctx(ctx);
    let agi = ctx.get_money("mn.m1.l1");
    let full_thresh = *p.simplified_threshold.get(status);
    if agi <= full_thresh {
        return taxable_ss;
    }

    // Simplified Method
    let step = if status == FilingStatus::Mfs {
        p.simplified_step_mfs
    } else {
        p.simplified_step_other
    };
    let excess = (agi - full_thresh).non_negative();
    let steps = ((excess.cents() + step.cents() - 1) / step.cents()).min(10);
    let red_rate =
        (p.simplified_reduction_per_step_pct * Rate::new(i128::from(steps), 1)).clamp_unit();
    let simplified = (taxable_ss - taxable_ss.mul_rate(red_rate).round_dollars()).non_negative();

    // Alternative Method
    let total_ss = ctx.get_money("us.f1040.l6a").non_negative();
    let half_ss = total_ss.mul_rate(Rate::new(1, 2));
    let other_adj = (ctx.get_money("us.sch1.l26") - ctx.get_money("us.sch1.l21")).non_negative();
    let provisional =
        (ctx.get_money("us.f1040.l9") - taxable_ss + half_ss + ctx.get_money("us.f1040.l2a")
            - other_adj)
            .non_negative();
    let alt_thresh = *p.alternative_threshold.get(status);
    let alt_max = *p.alternative_max_subtraction.get(status);
    let alt_red = (provisional - alt_thresh)
        .non_negative()
        .mul_rate(p.alternative_phaseout_rate)
        .round_dollars();
    let alternative = (alt_max - alt_red).non_negative().min(taxable_ss);

    simplified.max(alternative).round_dollars()
}

fn eval_mn_tax(taxable: Money, status: FilingStatus, params: &Params) -> Money {
    let taxable = taxable.non_negative().round_dollars();
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = params.tax_brackets.for_status(status);
    if taxable < params.tax_table.use_table_below {
        if taxable < params.tax_table.first_nonzero_at {
            return Money::ZERO;
        }
        let midpoint = if taxable < params.tax_table.interval_width {
            params.tax_table.first_interval_midpoint
        } else {
            let dollars = taxable.cents() / 100;
            let width = params.tax_table.interval_width.cents() / 100;
            let bucket_start = (dollars / width) * width;
            Money::from_dollars(bucket_start + width / 2)
        };
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(taxable, brackets).round_dollars()
    }
}

/// Counts Schedule M1DQC qualifying children under 18 and qualifying older children (`>= 18`).
fn count_m1dqc_qualifying_children(ctx: &EvalContext) -> (i64, i64) {
    let explicit_u18 = !ctx.get("mn.m1dqc.qualifying_children_under_18").is_absent();
    let explicit_older = !ctx.get("mn.m1dqc.qualifying_older_children").is_absent();
    if explicit_u18 || explicit_older {
        return (
            ctx.get_integer("mn.m1dqc.qualifying_children_under_18")
                .max(0),
            ctx.get_integer("mn.m1dqc.qualifying_older_children").max(0),
        );
    }

    let status = FilingStatus::from_ctx(ctx);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return (0, 0);
    }

    let mut under_18 = 0i64;
    let mut older = 0i64;
    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |field: &str| ctx.get_str(&format!("{prefix}{field}"));
        let b = |field: &str| ctx.get_bool(&format!("{prefix}{field}"));
        let n = |field: &str| ctx.get_integer(&format!("{prefix}{field}"));

        let is_child_rel = matches!(
            s("relationship"),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "foster_child"
                    | "brother"
                    | "sister"
                    | "half_sibling"
                    | "step_sibling"
                    | "grandchild"
                    | "niece"
                    | "nephew"
            )
        );
        if !is_child_rel {
            continue;
        }
        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien")
        );
        let joint_ok = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        let residency = if let Some(v) = ctx
            .get(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
            .as_bool()
        {
            v
        } else if b("residency_birth_death_exception_confirmed") {
            true
        } else {
            n("months_lived_with_taxpayer") > 6
        };
        if !citizen || !joint_ok || !residency || b("provided_over_half_own_support") {
            continue;
        }
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
        let age = dob.age_on(TAX_YEAR, 12, 31);
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (status == FilingStatus::Mfj
                && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let disabled = b("is_permanently_totally_disabled");

        if age < 18 && (younger || disabled) {
            if b("ssn_valid_for_employment") || b("has_valid_tin") {
                under_18 += 1;
            }
        } else if (disabled || (younger && (age < 19 || (age < 24 && b("is_full_time_student")))))
            && (b("ssn_valid_for_employment") || b("has_valid_tin"))
        {
            older += 1;
        }
    }
    (under_18, older)
}

fn is_age_19_to_64(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| {
            let age = dob.age_on(TAX_YEAR, 12, 31);
            (19..=64).contains(&age)
        })
}

fn has_nonzero_query_entry(ctx: &EvalContext, pattern: &str) -> bool {
    ctx.query(pattern).into_iter().any(|(_, v)| match v {
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty(),
        Value::Date(_) | Value::Absent => false,
    })
}

/// Minnesota TY2025 [`StateModule`] implementing Form M1 and Schedules M1M,
/// M1DQC, M1CWFC, NIIT, and M1W.
#[derive(Debug, Clone, Copy, Default)]
pub struct Minnesota2025;

impl StateModule for Minnesota2025 {
    fn state_code(&self) -> &str {
        "mn"
    }

    fn display_name(&self) -> &str {
        "Minnesota"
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
        Some("mn.m1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("mn.m1", "Form M1 — Minnesota Individual Income Tax"),
            StateFormMeta::new("mn.m1m", "Schedule M1M — Income Additions and Subtractions"),
            StateFormMeta::new(
                "mn.m1dqc",
                "Schedule M1DQC — Dependents and Qualifying Children",
            ),
            StateFormMeta::new(
                "mn.m1cwfc",
                "Schedule M1CWFC — Minnesota Child and Working Family Credits",
            ),
            StateFormMeta::new("mn.niit", "Schedule NIIT — Net Investment Income Tax"),
            StateFormMeta::new("mn.m1w", "Schedule M1W — Minnesota Income Tax Withheld"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("mn.summary.total_tax".into()),
            refund_or_owed_line: Some("mn.summary.refund_or_owed".into()),
            agi_line: Some("mn.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "m1" | "mn.m1" => Some(true),
            "m1m" | "mn.m1m" => {
                Some(m("mn.m1m.l10") > Money::ZERO || m("mn.m1m.l40") > Money::ZERO)
            }
            "niit" | "mn.niit" => Some(m("mn.niit.l15") > Money::ZERO),
            "m1cwfc" | "mn.m1cwfc" => Some(m("mn.m1cwfc.l15") > Money::ZERO),
            "m1w" | "mn.m1w" => Some(m("mn.m1.l20") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mn.m1.l26")
            .as_money()
            .unwrap_or(Money::ZERO);
        // mn-dor.m1-inst.2025 pp.9-10, 22 ("Where do I file paper returns?"); mn-dor.m1.2025 p.2
        let mailing_address = vec![
            "Minnesota Department of Revenue".into(),
            "Mail Station 0010".into(),
            "600 N. Robert St.".into(),
            "St. Paul, MN 55146-0010".into(),
        ];
        let mut attachments = vec![
            "Include Form M1, all required Minnesota schedules, and a complete copy of your 2025 federal return and schedules.".into(),
            "Do not staple or tape enclosures; keep Forms W-2 and 1099 with your records.".into(),
            "Sign and date Form M1 page 2 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Pay tax due electronically at revenue.state.mn.us or generate a payment voucher and mail payment separately from Form M1.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();
        graph.register_batch(|g| {
            // Form M1 header filing-status checkboxes and federal reference boxes A, D, E, F
            for (suffix, status_key, label) in [
                ("single", "single", "Single"),
                ("mfj", "mfj", "Married Filing Jointly"),
                ("mfs", "mfs", "Married Filing Separately"),
                ("hoh", "hoh", "Head of Household"),
                ("qss", "qss", "Qualifying Surviving Spouse"),
            ] {
                node(
                    g,
                    format!("mn.m1.l0.filing.{suffix}"),
                    format!("Form M1 filing status checkbox: {label}"),
                    format!("FilingStatus == {status_key}"),
                    CITE_M1,
                    &["us.filing_status"],
                    move |ctx| {
                        let actual = match FilingStatus::from_ctx(ctx) {
                            FilingStatus::Single => "single",
                            FilingStatus::Mfj => "mfj",
                            FilingStatus::Mfs => "mfs",
                            FilingStatus::Hoh => "hoh",
                            FilingStatus::Qss => "qss",
                        };
                        Value::Bool(actual == status_key)
                    },
                )?;
            }
            money_node(
                g,
                "mn.m1.l0.fed_wages",
                "Federal wages, salaries, tips, etc. (Form M1 Box A)",
                "us.f1040.l1z rounded to whole dollars",
                CITE_M1,
                &["us.f1040.l1z"],
                |ctx| ctx.get_money("us.f1040.l1z").round_dollars(),
            )?;
            money_node(
                g,
                "mn.m1.l0.fed_taxable_income",
                "Federal taxable income (Form M1 Box D)",
                "us.f1040.l15 rounded to whole dollars",
                CITE_M1,
                &["us.f1040.l15"],
                |ctx| ctx.get_money("us.f1040.l15").round_dollars(),
            )?;
            money_node(
                g,
                "mn.m1.l0.ss_benefits",
                "Federal Social Security benefits (Form M1 Box E)",
                "us.f1040.l6a rounded to whole dollars",
                CITE_M1,
                &["us.f1040.l6a"],
                |ctx| ctx.get_money("us.f1040.l6a").non_negative().round_dollars(),
            )?;
            money_node(
                g,
                "mn.m1.l0.taxable_ss",
                "Federal taxable Social Security benefits (Form M1 Box F)",
                "us.f1040.l6b rounded to whole dollars",
                CITE_M1,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            // Form M1 Line 1: Federal AGI
            money_node(
                g,
                "mn.m1.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                CITE_M1,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            // Schedule M1M: Additions & Subtractions
            money_node(
                g,
                "mn.m1m.l1",
                "Non-Minnesota municipal bond interest",
                "mn.non_mn_muni_interest if present, or max(0, us.f1040.l2a - mn.mn_muni_interest) if mn.mn_muni_interest present, else $0",
                CITE_M1M,
                &[
                    "mn.non_mn_muni_interest",
                    "mn.mn_muni_interest",
                    "us.f1040.l2a",
                ],
                |ctx| {
                    if !ctx.get("mn.non_mn_muni_interest").is_absent() {
                        ctx.get_money("mn.non_mn_muni_interest")
                            .non_negative()
                            .round_dollars()
                    } else if !ctx.get("mn.mn_muni_interest").is_absent() {
                        (ctx.get_money("us.f1040.l2a") - ctx.get_money("mn.mn_muni_interest"))
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mn.m1m.l10",
                "Total Schedule M1M additions",
                "mn.m1m.l1",
                CITE_M1M,
                &["mn.m1m.l1"],
                |ctx| ctx.get_money("mn.m1m.l1"),
            )?;

            let ss_params = params.social_security_subtraction.clone();
            money_node(
                g,
                "mn.m1m.l12",
                "Social Security benefit subtraction",
                "100% of us.f1040.l6b below full threshold, else max(Simplified Method, Alternative Method)",
                ss_params.source.clone(),
                &[
                    "mn.m1.l1",
                    "us.filing_status",
                    "us.f1040.l6a",
                    "us.f1040.l6b",
                    "us.f1040.l9",
                    "us.f1040.l2a",
                    "us.sch1.l21",
                    "us.sch1.l26",
                ],
                move |ctx| compute_ss_subtraction(ctx, &ss_params),
            )?;

            money_node(
                g,
                "mn.m1m.l14",
                "Net interest from U.S. government obligations",
                "sum(us.1099-int.*.box3)",
                CITE_M1M,
                &["us.1099-int.*.**"],
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "mn.m1m.l40",
                "Total Schedule M1M subtractions",
                "mn.m1m.l12 + mn.m1m.l14",
                CITE_M1M,
                &["mn.m1m.l12", "mn.m1m.l14"],
                |ctx| ctx.get_money("mn.m1m.l12") + ctx.get_money("mn.m1m.l14"),
            )?;

            // Form M1 Lines 2-9
            money_node(
                g,
                "mn.m1.l2",
                "Additions to income",
                "mn.m1m.l10",
                CITE_M1,
                &["mn.m1m.l10"],
                |ctx| ctx.get_money("mn.m1m.l10"),
            )?;

            money_node(
                g,
                "mn.m1.l3",
                "Minnesota income subtotal",
                "mn.m1.l1 + mn.m1.l2",
                CITE_M1,
                &["mn.m1.l1", "mn.m1.l2"],
                |ctx| ctx.get_money("mn.m1.l1") + ctx.get_money("mn.m1.l2"),
            )?;

            let std_params = params.standard_deduction.clone();
            money_node(
                g,
                "mn.m1.l4",
                "Minnesota standard deduction",
                "Basic + age 65+/blind additions, capped if dependent, reduced by Worksheets A/B above $238,950 ($119,475 MFS)",
                CITE_STD_DED,
                &[
                    "us.filing_status",
                    "mn.m1.l1",
                    "mn.spouse_itemizes",
                    "us.spouse.itemizes_separate",
                    "us.spouse.mfs_no_income_not_dependent",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.f1040.ws.std_ded_dep.earned_income",
                ],
                move |ctx| compute_standard_deduction(ctx, &std_params),
            )?;

            let dep_params = params.dependent_exemptions.clone();
            money_node(
                g,
                "mn.m1.l5",
                "Minnesota dependent exemptions (Schedule M1DQC)",
                "$5,200 per dependent with AGI phaseout",
                CITE_M1DQC,
                &[
                    "us.filing_status",
                    "mn.m1.l1",
                    "us.dependents.count",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                move |ctx| compute_dependent_exemptions(ctx, &dep_params),
            )?;

            money_node(
                g,
                "mn.m1.l6",
                "State income tax refund subtraction",
                "us.sch1.l1",
                CITE_M1,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "mn.m1.l7",
                "Subtractions from Schedule M1M",
                "mn.m1m.l40",
                CITE_M1,
                &["mn.m1m.l40"],
                |ctx| ctx.get_money("mn.m1m.l40"),
            )?;

            money_node(
                g,
                "mn.m1.l8",
                "Total subtractions from income",
                "mn.m1.l4 + mn.m1.l5 + mn.m1.l6 + mn.m1.l7",
                CITE_M1,
                &["mn.m1.l4", "mn.m1.l5", "mn.m1.l6", "mn.m1.l7"],
                |ctx| {
                    ctx.get_money("mn.m1.l4")
                        + ctx.get_money("mn.m1.l5")
                        + ctx.get_money("mn.m1.l6")
                        + ctx.get_money("mn.m1.l7")
                },
            )?;

            money_node(
                g,
                "mn.m1.l9",
                "Minnesota taxable income",
                "max(0, mn.m1.l3 - mn.m1.l8)",
                CITE_M1,
                &["mn.m1.l3", "mn.m1.l8"],
                |ctx| (ctx.get_money("mn.m1.l3") - ctx.get_money("mn.m1.l8")).non_negative(),
            )?;

            // Form M1 Line 10: Tax from 2025 Tax Table (< $86,800) or Tax Rate Schedules (>= $86,800)
            let p_tax = params.clone();
            money_node(
                g,
                "mn.m1.l10",
                "Tax from table or rate schedules",
                "2025 Tax Table ($100 midpoint bins) if mn.m1.l9 < $86,800; else Tax Rate Schedule (5.35%/6.80%/7.85%/9.85%)",
                CITE_TAX,
                &["mn.m1.l9", "us.filing_status"],
                move |ctx| {
                    eval_mn_tax(
                        ctx.get_money("mn.m1.l9"),
                        FilingStatus::from_ctx(ctx),
                        &p_tax,
                    )
                },
            )?;

            // Schedule NIIT: Net Investment Income Tax (1% over $1,000,000)
            money_node(
                g,
                "mn.niit.l1",
                "Federal Form 8960 total investment income",
                "us.f8960.l8",
                CITE_NIIT,
                &["us.f8960.l8"],
                |ctx| ctx.get_money("us.f8960.l8").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "mn.niit.l3",
                "U.S. government bond interest and dividends",
                "mn.m1m.l14",
                CITE_NIIT,
                &["mn.m1m.l14"],
                |ctx| ctx.get_money("mn.m1m.l14"),
            )?;

            money_node(
                g,
                "mn.niit.l5",
                "Total Minnesota investment income",
                "max(0, mn.niit.l1 - mn.niit.l3)",
                CITE_NIIT,
                &["mn.niit.l1", "mn.niit.l3"],
                |ctx| (ctx.get_money("mn.niit.l1") - ctx.get_money("mn.niit.l3")).non_negative(),
            )?;

            money_node(
                g,
                "mn.niit.l8",
                "Total Minnesota investment deductions",
                "us.f8960.l11",
                CITE_NIIT,
                &["us.f8960.l11"],
                |ctx| ctx.get_money("us.f8960.l11").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "mn.niit.l9",
                "Minnesota net investment income",
                "max(0, mn.niit.l5 - mn.niit.l8)",
                CITE_NIIT,
                &["mn.niit.l5", "mn.niit.l8"],
                |ctx| (ctx.get_money("mn.niit.l5") - ctx.get_money("mn.niit.l8")).non_negative(),
            )?;

            let niit = params.net_investment_income_tax.clone();
            let niit_thresh = niit.threshold;
            money_node(
                g,
                "mn.niit.l11",
                "Minnesota net investment income over $1,000,000",
                "max(0, mn.niit.l9 - $1,000,000)",
                niit.source.clone(),
                &["mn.niit.l9"],
                move |ctx| (ctx.get_money("mn.niit.l9") - niit_thresh).non_negative(),
            )?;

            let niit_rate = niit.rate;
            money_node(
                g,
                "mn.niit.l12",
                "Tentative 1% Minnesota NIIT",
                "mn.niit.l11 * 1%",
                niit.source.clone(),
                &["mn.niit.l11"],
                move |ctx| {
                    ctx.get_money("mn.niit.l11")
                        .mul_rate(niit_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.niit.l15",
                "Minnesota Net Investment Income Tax",
                "mn.niit.l12 (full-year resident allocation 1.00000)",
                CITE_NIIT,
                &["mn.niit.l12"],
                |ctx| ctx.get_money("mn.niit.l12"),
            )?;

            // Form M1 Lines 11-19
            money_node(
                g,
                "mn.m1.l11",
                "Minnesota alternative minimum tax",
                "$0 in Tier 1 (AMT triggers Unsupported mn.amt)",
                CITE_M1,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "mn.m1.l12",
                "Regular tax plus AMT",
                "mn.m1.l10 + mn.m1.l11",
                CITE_M1,
                &["mn.m1.l10", "mn.m1.l11"],
                |ctx| ctx.get_money("mn.m1.l10") + ctx.get_money("mn.m1.l11"),
            )?;

            money_node(
                g,
                "mn.m1.l13",
                "Resident tax before other taxes",
                "mn.m1.l12",
                CITE_M1,
                &["mn.m1.l12"],
                |ctx| ctx.get_money("mn.m1.l12"),
            )?;

            money_node(
                g,
                "mn.m1.l14a",
                "Other taxes (Schedule NIIT)",
                "mn.niit.l15",
                CITE_M1,
                &["mn.niit.l15"],
                |ctx| ctx.get_money("mn.niit.l15"),
            )?;

            money_node(
                g,
                "mn.m1.l14b",
                "Repayment of advance Child Tax Credit",
                "$0 in Tier 1 (advance CTC triggers Unsupported mn.ctc_advance)",
                CITE_M1,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "mn.m1.l15",
                "Tax before nonrefundable credits",
                "mn.m1.l13 + mn.m1.l14a + mn.m1.l14b",
                CITE_M1,
                &["mn.m1.l13", "mn.m1.l14a", "mn.m1.l14b"],
                |ctx| {
                    ctx.get_money("mn.m1.l13")
                        + ctx.get_money("mn.m1.l14a")
                        + ctx.get_money("mn.m1.l14b")
                },
            )?;

            money_node(
                g,
                "mn.m1.l16",
                "Nonrefundable credits (Schedule M1C)",
                "$0 in Tier 1",
                CITE_M1,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "mn.m1.l17",
                "Tax after nonrefundable credits",
                "max(0, mn.m1.l15 - mn.m1.l16)",
                CITE_M1,
                &["mn.m1.l15", "mn.m1.l16"],
                |ctx| (ctx.get_money("mn.m1.l15") - ctx.get_money("mn.m1.l16")).non_negative(),
            )?;

            money_node(
                g,
                "mn.m1.l19",
                "Total Minnesota tax and donations",
                "mn.m1.l17",
                CITE_M1,
                &["mn.m1.l17"],
                |ctx| ctx.get_money("mn.m1.l17"),
            )?;

            // Schedule M1CWFC: Child & Working Family Credits
            let cwfc = params.child_and_working_family_credits.clone();

            money_node(
                g,
                "mn.m1cwfc.l1",
                "M1CWFC adjusted gross income",
                "mn.m1.l1",
                CITE_M1CWFC,
                &["mn.m1.l1"],
                |ctx| ctx.get_money("mn.m1.l1"),
            )?;

            money_node(
                g,
                "mn.m1cwfc.l2",
                "M1CWFC earned income",
                "max(0, us.f1040.l1z + us.sch1.l3 + us.sch1.l6 - us.sch1.l15)",
                CITE_M1CWFC,
                &["us.f1040.l1z", "us.sch1.l3", "us.sch1.l6", "us.sch1.l15"],
                |ctx| {
                    (ctx.get_money("us.f1040.l1z")
                        + ctx.get_money("us.sch1.l3")
                        + ctx.get_money("us.sch1.l6")
                        - ctx.get_money("us.sch1.l15"))
                    .non_negative()
                    .round_dollars()
                },
            )?;

            let wfc_cap = cwfc.wfc_earned_cap;
            money_node(
                g,
                "mn.m1cwfc.l3",
                "Capped M1CWFC earned income",
                "min(mn.m1cwfc.l2, $9,480)",
                CITE_M1CWFC,
                &["mn.m1cwfc.l2"],
                move |ctx| ctx.get_money("mn.m1cwfc.l2").min(wfc_cap),
            )?;

            let wfc_rate = cwfc.wfc_earned_rate;
            money_node(
                g,
                "mn.m1cwfc.l4",
                "Basic Working Family Credit (4%)",
                "mn.m1cwfc.l3 * 4%",
                CITE_M1CWFC,
                &["mn.m1cwfc.l3"],
                move |ctx| {
                    ctx.get_money("mn.m1cwfc.l3")
                        .mul_rate(wfc_rate)
                        .round_dollars()
                },
            )?;

            let older_1 = cwfc.older_child_1;
            let older_2 = cwfc.older_child_2;
            let older_3_plus = cwfc.older_child_3_plus;
            let cwfc_child_deps = [
                "us.person.*.**",
                "us.filing_status",
                "us.taxpayer.dob",
                "us.spouse.dob",
                "us.taxpayer.can_be_claimed_as_dependent",
                "us.spouse.can_be_claimed_as_dependent",
                "mn.m1dqc.qualifying_children_under_18",
                "mn.m1dqc.qualifying_older_children",
            ];
            money_node(
                g,
                "mn.m1cwfc.l5",
                "Working Family Credit for qualifying older children",
                "$0 (0), $1,000 (1), $2,270 (2), $2,710 (3+)",
                CITE_M1CWFC,
                &cwfc_child_deps,
                move |ctx| {
                    let (_, older) = count_m1dqc_qualifying_children(ctx);
                    match older {
                        0 => Money::ZERO,
                        1 => older_1,
                        2 => older_2,
                        _ => older_3_plus,
                    }
                },
            )?;

            let ctc_per = cwfc.ctc_per_qualifying_child;
            money_node(
                g,
                "mn.m1cwfc.l8",
                "Minnesota Child Tax Credit ($1,750 per child under 18)",
                "qualifying_children_under_18 * $1,750",
                CITE_M1CWFC,
                &cwfc_child_deps,
                move |ctx| {
                    let (under_18, _) = count_m1dqc_qualifying_children(ctx);
                    Money::from_cents(under_18 * ctc_per.cents())
                },
            )?;

            money_node(
                g,
                "mn.m1cwfc.l9",
                "Combined Child and Working Family Credits before phaseout",
                "mn.m1cwfc.l4 + mn.m1cwfc.l5 + mn.m1cwfc.l8",
                CITE_M1CWFC,
                &["mn.m1cwfc.l4", "mn.m1cwfc.l5", "mn.m1cwfc.l8"],
                |ctx| {
                    ctx.get_money("mn.m1cwfc.l4")
                        + ctx.get_money("mn.m1cwfc.l5")
                        + ctx.get_money("mn.m1cwfc.l8")
                },
            )?;

            let thresh_mfj = cwfc.phaseout_threshold_mfj;
            let thresh_other = cwfc.phaseout_threshold_other;
            money_node(
                g,
                "mn.m1cwfc.l11",
                "M1CWFC phaseout threshold",
                "$37,910 if MFJ, else $31,950",
                CITE_M1CWFC,
                &["us.filing_status"],
                move |ctx| {
                    if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        thresh_mfj
                    } else {
                        thresh_other
                    }
                },
            )?;

            let rate_older = cwfc.phaseout_rate_older_only;
            let rate_default = cwfc.phaseout_rate_default;
            money_node(
                g,
                "mn.m1cwfc.l14",
                "M1CWFC phaseout reduction",
                "max(0, max(l1, l2) - l11) * (9% if older-children-only WFC, else 12%)",
                CITE_M1CWFC,
                &[
                    "mn.m1cwfc.l1",
                    "mn.m1cwfc.l2",
                    "mn.m1cwfc.l5",
                    "mn.m1cwfc.l8",
                    "mn.m1cwfc.l11",
                ],
                move |ctx| {
                    let base = ctx.get_money("mn.m1cwfc.l1").max(ctx.get_money("mn.m1cwfc.l2"));
                    let thresh = ctx.get_money("mn.m1cwfc.l11");
                    let rate = if ctx.get_money("mn.m1cwfc.l5") > Money::ZERO
                        && ctx.get_money("mn.m1cwfc.l8").is_zero()
                    {
                        rate_older
                    } else {
                        rate_default
                    };
                    (base - thresh).non_negative().mul_rate(rate).round_dollars()
                },
            )?;

            let inv_limit = cwfc.investment_income_limit;
            money_node(
                g,
                "mn.m1cwfc.l15",
                "Net Minnesota Child and Working Family Credit",
                "max(0, l9 - l14) if eligible (not MFS, not dependent, investment income <= $11,950, age 19-64 if no children)",
                CITE_M1CWFC,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.eic.investment_income",
                    "us.person.*.**",
                    "mn.m1dqc.qualifying_children_under_18",
                    "mn.m1dqc.qualifying_older_children",
                    "mn.m1cwfc.l9",
                    "mn.m1cwfc.l14",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    if status == FilingStatus::Mfs
                        || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                        || (status == FilingStatus::Mfj
                            && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                        || ctx.get_money("us.eic.investment_income") > inv_limit
                    {
                        return Money::ZERO;
                    }
                    let (under_18, older) = count_m1dqc_qualifying_children(ctx);
                    if under_18 == 0 && older == 0 {
                        let age_ok = is_age_19_to_64(ctx, "taxpayer")
                            || (status == FilingStatus::Mfj && is_age_19_to_64(ctx, "spouse"));
                        if !age_ok {
                            return Money::ZERO;
                        }
                    }
                    (ctx.get_money("mn.m1cwfc.l9") - ctx.get_money("mn.m1cwfc.l14")).non_negative()
                },
            )?;

            // Payments & Refund / Amount Owed (Form M1 lines 20-26)
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "mn.m1.l20",
                "Minnesota income tax withheld (Schedule M1W)",
                "sum of W-2 box 17 and 1099/W-2G MN state withholding",
                CITE_PAYMENTS,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "MN") + sum_state_1099_withholding(ctx, "MN"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1.l21",
                "Minnesota estimated tax and extension payments",
                "mn.estimated_payments",
                CITE_PAYMENTS,
                &["mn.estimated_payments"],
                |ctx| {
                    ctx.get_money("mn.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1.l22",
                "Refundable credits (Schedule M1REF / M1CWFC)",
                "mn.m1cwfc.l15",
                CITE_PAYMENTS,
                &["mn.m1cwfc.l15"],
                |ctx| ctx.get_money("mn.m1cwfc.l15"),
            )?;

            money_node(
                g,
                "mn.m1.l23",
                "Total Minnesota payments and refundable credits",
                "mn.m1.l20 + mn.m1.l21 + mn.m1.l22",
                CITE_PAYMENTS,
                &["mn.m1.l20", "mn.m1.l21", "mn.m1.l22"],
                |ctx| {
                    ctx.get_money("mn.m1.l20")
                        + ctx.get_money("mn.m1.l21")
                        + ctx.get_money("mn.m1.l22")
                },
            )?;

            money_node(
                g,
                "mn.m1.l24",
                "Minnesota refund",
                "max(0, mn.m1.l23 - mn.m1.l19)",
                CITE_PAYMENTS,
                &["mn.m1.l23", "mn.m1.l19"],
                |ctx| (ctx.get_money("mn.m1.l23") - ctx.get_money("mn.m1.l19")).non_negative(),
            )?;

            money_node(
                g,
                "mn.m1.l26",
                "Minnesota amount you owe",
                "max(0, mn.m1.l19 - mn.m1.l23)",
                CITE_PAYMENTS,
                &["mn.m1.l19", "mn.m1.l23"],
                |ctx| (ctx.get_money("mn.m1.l19") - ctx.get_money("mn.m1.l23")).non_negative(),
            )?;

            // Summary Nodes
            money_node(
                g,
                "mn.summary.agi",
                "Minnesota Federal AGI reference",
                "mn.m1.l1",
                CITE_M1,
                &["mn.m1.l1"],
                |ctx| ctx.get_money("mn.m1.l1"),
            )?;

            money_node(
                g,
                "mn.summary.total_tax",
                "Total Minnesota individual income tax",
                "mn.m1.l19",
                CITE_M1,
                &["mn.m1.l19"],
                |ctx| ctx.get_money("mn.m1.l19"),
            )?;

            money_node(
                g,
                "mn.summary.refund_or_owed",
                "Minnesota refund or amount owed",
                "mn.m1.l23 - mn.m1.l19",
                CITE_PAYMENTS,
                &["mn.m1.l23", "mn.m1.l19"],
                |ctx| ctx.get_money("mn.m1.l23") - ctx.get_money("mn.m1.l19"),
            )?;

            // Tier 1 Scope Gate
            node(
                g,
                "mn.scope",
                "Minnesota Tier 1 scope validation",
                "Enforces full-year resident Form M1 scope and rejects M1NR, M1CR, M1SA, M1NC, MN AMT, advance CTC, Class 2a NIIT, M1MA/M1RENT, unsplit municipal interest, and mn.unsupported.* flags",
                CITE_SCOPE,
                &[
                    "mn.residency",
                    "mn.other_state_credit_claimed",
                    "mn.itemizes",
                    "mn.non_mn_muni_interest",
                    "mn.mn_muni_interest",
                    "mn.niit.class2a_gain",
                    "mn.niit.class2a_ded",
                    "mn.ctc_advance_received",
                    "mn.ctc_advance_elect",
                    "mn.m1nc.*",
                    "mn.amt.*",
                    "mn.m1ma.*",
                    "mn.m1rent.*",
                    "mn.unsupported.*",
                    "us.f1040.l2a",
                    "us.f6251.l11",
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("mn.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Minnesota returns (Schedule M1NR) are outside Tier 1 scope",
                            vec!["mn.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("mn.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Minnesota credit for income tax paid to another state (Schedule M1CR / M1RCR) is outside Tier 1 scope",
                            vec!["mn.other_state_credit".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("mn.itemizes") {
                        ctx.emit_unsupported(
                            "Minnesota itemized deductions (Schedule M1SA) are outside Tier 1 scope",
                            vec!["mn.itemized_deductions".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("mn.non_mn_muni_interest").is_absent()
                        && ctx.get("mn.mn_muni_interest").is_absent()
                    {
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) must be split between Minnesota and non-Minnesota municipal bonds on Schedule M1M line 1",
                            vec!["mn.muni_interest".into()],
                            Some(CITE_M1M.into()),
                        );
                    }

                    if ctx.get_money("us.f6251.l11") > Money::ZERO
                        || has_nonzero_query_entry(ctx, "mn.amt.*")
                    {
                        ctx.emit_unsupported(
                            "Minnesota Alternative Minimum Tax (Schedule M1MT) is outside Tier 1 scope",
                            vec!["mn.amt".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("mn.ctc_advance_received") > Money::ZERO
                        || ctx.get_bool("mn.ctc_advance_elect")
                    {
                        ctx.emit_unsupported(
                            "Minnesota advance Child Tax Credit reconciliation or election (Schedule M1CWFC Sections 2-3) is outside Tier 1 scope",
                            vec!["mn.ctc_advance".into()],
                            Some(CITE_M1CWFC.into()),
                        );
                    }

                    if ctx.get_money("mn.niit.class2a_gain") > Money::ZERO
                        || ctx.get_money("mn.niit.class2a_ded") > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Minnesota NIIT Class 2a agricultural land exclusion (Schedule NIIT lines 2 and 7) is outside Tier 1 scope",
                            vec!["mn.niit.class2a".into()],
                            Some(CITE_NIIT.into()),
                        );
                    }

                    if has_nonzero_query_entry(ctx, "mn.m1nc.*") {
                        ctx.emit_unsupported(
                            "Minnesota federal conformity adjustments (Schedule M1NC) are outside Tier 1 scope",
                            vec!["mn.m1nc".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if has_nonzero_query_entry(ctx, "mn.m1ma.*") {
                        ctx.emit_unsupported(
                            "Minnesota Marriage Credit (Schedule M1MA) is outside Tier 1 scope",
                            vec!["mn.m1ma".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if has_nonzero_query_entry(ctx, "mn.m1rent.*") {
                        ctx.emit_unsupported(
                            "Minnesota Renter's Credit (Schedule M1RENT) is outside Tier 1 scope",
                            vec!["mn.m1rent".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    for (key, _) in ctx.query("mn.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Minnesota Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "mn", "Minnesota", CITE_M1, false);

        for (fact, kind, label, help, cite) in [
            (
                "mn.itemizes",
                QuestionKind::Bool,
                "Elect Minnesota itemized deductions (Schedule M1SA)",
                "Check if you elect to itemize deductions on Minnesota Schedule M1SA instead of taking the Minnesota standard deduction.",
                CITE_STD_DED,
            ),
            (
                "mn.spouse_itemizes",
                QuestionKind::Bool,
                "Married filing separately: spouse itemizes deductions",
                "If Married Filing Separately and your spouse itemizes deductions on their Minnesota return, your Minnesota standard deduction is $0.",
                CITE_STD_DED,
            ),
            (
                "mn.non_mn_muni_interest",
                QuestionKind::Money,
                "Non-Minnesota municipal bond interest",
                "Tax-exempt interest from obligations of states or local governments outside Minnesota included in Form 1040 line 2a (Schedule M1M line 1).",
                CITE_M1M,
            ),
            (
                "mn.mn_muni_interest",
                QuestionKind::Money,
                "Minnesota municipal bond interest",
                "Tax-exempt interest from Minnesota state or local government obligations included in Form 1040 line 2a (exempt from Minnesota income tax).",
                CITE_M1M,
            ),
            (
                "mn.niit.class2a_gain",
                QuestionKind::Money,
                "Class 2a agricultural land net gain (Schedule NIIT line 2)",
                "Net gain from the sale of Class 2a agricultural land included in federal Form 8960 investment income.",
                CITE_NIIT,
            ),
            (
                "mn.niit.class2a_ded",
                QuestionKind::Money,
                "Class 2a agricultural land deductions (Schedule NIIT line 7)",
                "Investment expenses attributable to Class 2a agricultural land gains on Schedule NIIT line 7.",
                CITE_NIIT,
            ),
            (
                "mn.ctc_advance_received",
                QuestionKind::Money,
                "Advance 2025 Minnesota Child Tax Credit payments received",
                "Total advance Minnesota Child Tax Credit payments received during 2025 (Schedule M1CWFC Section 2).",
                CITE_M1CWFC,
            ),
            (
                "mn.ctc_advance_elect",
                QuestionKind::Bool,
                "Elect 2026 advance Minnesota Child Tax Credit payments",
                "Check if you elect to receive advance payments of your 2026 Minnesota Child Tax Credit (Schedule M1CWFC Section 3).",
                CITE_M1CWFC,
            ),
            (
                "mn.m1dqc.qualifying_children_under_18",
                QuestionKind::Count,
                "Override qualifying children under age 18 (Schedule M1DQC row 10)",
                "Optional override for number of qualifying children under age 18 for the Minnesota Child Tax Credit.",
                CITE_M1DQC,
            ),
            (
                "mn.m1dqc.qualifying_older_children",
                QuestionKind::Count,
                "Override qualifying older children (Schedule M1DQC row 11)",
                "Optional override for number of qualifying older children (age 18, 19-23 student, or disabled) for the Minnesota Working Family Credit.",
                CITE_M1DQC,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "mn", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Minnesota TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Minnesota2025)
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
        m.register_rules(&mut graph).expect("mn register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 4);
        assert_eq!(p.tax_table.use_table_below, Money::from_dollars(86_800));
        assert_eq!(
            p.standard_deduction.basic.single,
            Money::from_dollars(14_950)
        );
        assert_eq!(p.standard_deduction.basic.mfj, Money::from_dollars(29_900));
        assert_eq!(
            p.dependent_exemptions.amount_per_dependent,
            Money::from_dollars(5_200)
        );
        assert_eq!(
            p.net_investment_income_tax.threshold,
            Money::from_dollars(1_000_000)
        );
        assert_eq!(
            p.child_and_working_family_credits.ctc_per_qualifying_child,
            Money::from_dollars(1_750)
        );

        let bad = PARAMS_TOML.replace("use_table_below", "table_cutoff");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_rate_schedule_spot_checks() {
        let p = Params::load();
        assert_eq!(
            eval_mn_tax(Money::from_dollars(19), FilingStatus::Single, p),
            Money::ZERO
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(60_050), FilingStatus::Single, p),
            Money::from_dollars(3_611)
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(11_700), FilingStatus::Mfj, p),
            Money::from_dollars(629)
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(27_000), FilingStatus::Mfj, p),
            Money::from_dollars(1_447)
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(130_050), FilingStatus::Single, p),
            Money::from_dollars(8_613)
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(1_797_010), FilingStatus::Single, p),
            Money::from_dollars(171_437)
        );
    }

    #[test]
    fn fixture_single_w2_tax_table() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-single-w2-tax-table.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_ctc_wfc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-mfj-dependents-ctc-wfc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_social_security_subtraction() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-senior-social-security-subtraction.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_interest_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-investor-treasury-interest-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_niit_phaseout() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-high-earner-niit-phaseout.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_itemized_m1sa_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mn/mn-itemized-m1sa-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["mn.itemized_deductions".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
