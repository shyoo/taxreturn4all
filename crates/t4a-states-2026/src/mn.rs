//! Minnesota tax year 2026 module (`mn` — Form M1, Schedules M1M, M1NR,
//! M1CR, M1C, M1DQC, M1CWFC, NIIT, and M1W).
//!
//! Implements TY2026 Minnesota Tier 1 & Tier 2 individual income tax per
//! `research/specs/2026/mn/resident.md`, `research/specs/2026/mn/phase2.md`,
//! and `research/sources/mn-2026.toml`:
//! - Federal AGI starting point (`Form M1` line 1 = `us.f1040.l11a`), so federal
//!   Schedule 1-A deductions (`us.f1040.l13b`) and IRC § 170(p) non-itemizer
//!   charitable deduction (`us.f1040.charity_non_itemizer`) do not pass through
//! - Minnesota Standard Deduction (`$15,300`/`$30,600`/`$23,000`, age 65+/blind
//!   additions `$2,000`/`$1,600` for `dob < 1962-01-02`, dependent limitation
//!   `max($1,300, earned + $350)`, Worksheets A/B `3%`/`10%` phaseout from
//!   `$244,400`/`$337,800` (`$122,200`/`$168,900` MFS) up to `80%` cap at
//!   `$1,107,750`)
//! - Dependent Exemptions (`$5,300` per dependent on `Schedule M1DQC` row 6 with
//!   TY2026 AGI phaseouts `$244,500`/`$366,700`/`$183,350`/`$305,600`)
//! - `Form M1` line 6 state tax refund subtraction & renumbered `Schedule M1M`
//!   additions/subtractions (`l1` non-MN muni bond interest, `l2` non-MN muni
//!   fund dividends, `l12` total additions, `l13` charitable subtraction with
//!   2026 Minn. Laws ch. 128 `1%` FAGI floor before `$500`, `l14` Social Security
//!   subtraction `$110,780`/`$86,410`/`$55,390` + Alternative Method, `l16` U.S.
//!   government bond interest, `l43` total subtractions)
//! - TY2026 Tax Tables (`< $90,000`, `$100` midpoint bins with `[0, 20) -> $0`
//!   and `[20, 100) -> $50` midpoint) and Tax Rate Schedules (`>= $90,000`;
//!   `5.35%`/`6.80%`/`7.85%`/`9.85%`)
//! - `Schedule M1NR` part-year resident and nonresident apportionment (`l15_a`,
//!   `l15_b`, `$15,300` MN gross income floor on `l28`, `l29`, 5-decimal `l30`
//!   ratio capped at `1.00000`, `l31`, `l32` -> `mn.m1.l13`), plus `MI`/`ND`
//!   nonresident wage reciprocity (no MN–WI reciprocity)
//! - `Schedule M1CR` full-year and part-year resident credit for income tax paid
//!   to another state (`l1..l11`, 5-decimal ratios capped at `1.00000` ->
//!   `mn.m1c.l3` -> `mn.m1c.l19` -> `mn.m1.l16`), blocking `MI`/`ND` wages and
//!   local/foreign/nonresident claims and redirecting `"WI"` to `Schedule M1RCR`
//! - `Schedule NIIT` (`1%` Net Investment Income Tax over `$1,000,000`)
//! - `Schedule M1CWFC` (`$1,800` Child Tax Credit + Working Family Credit `4%`
//!   up to `$9,690` max `$388` + Qualifying Older Child `$1,020`/`$2,330`/`$2,770`,
//!   `$38,770` MFJ vs `$32,680` all others incl. QSS, `$12,200` investment limit;
//!   `$0` for nonresidents, PY proration guarded if `l15 > $0` and `l30 < 1.00000`)
//!   and `Schedule M1DQC` row alignment (`row 6` dependents, `row 11` `<18`, `row 12` older)
//! - Minnesota `W-2`/`1099`/`W-2G` withholding (`Schedule M1W`) and estimated payments
//! - Explicit `Unsupported` scope gates (`mn.scope`) for `Schedule M1RCR` (`mn.m1rcr_wi`),
//!   Canadian Form 1116 OSTC (`mn.m1cr.canadian`), mixed-residency joint returns
//!   (`mn.nr.joint_mixed_residency`), `Schedule M1SA` (`mn.itemized_deductions`),
//!   `Schedule M1NC` (`mn.m1nc`), MN AMT (`mn.amt`), advance CTC (`mn.ctc_advance`),
//!   Class 2a NIIT (`mn.niit.class2a`), unmodeled `M1M` Ch. 128 lines (`mn.m1m`),
//!   `M1MA`/`M1C` other lines/`M1RENT`/`M1REF`, unsplit municipal interest (`mn.muni_interest`),
//!   and `mn.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_brackets, is_wage_reciprocal, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Minnesota TY2026 parameter definition, verbatim TOML.
pub const PARAMS_TOML: &str = r#"# Minnesota State parameters for tax year 2026 (returns filed in 2027).
#
# Every group carries `source`: citations into documents registered in
# research/sources/mn-2026.toml.
# Amounts are dollar strings (parsed into Money); rates are percent strings ("5.35" = 5.35%).

[tax_brackets]
source = "mn-dor.it-alg.2026 pp.1-2; mn-dor.inflation-adj.2026; mn-dor.m1-inst.2026 p.39; mn-leg.stat-290-06.2026"
note = "Taxable income < $90,000 uses the 2026 Tax Table ($100 midpoint bins); >= $90,000 uses the Tax Rate Schedules. MFS 7.85% threshold is $96,740 per it-algorithm-26.pdf p.2 and inflation-adjusted-amounts-2026.pdf (m1-inst-26_2.pdf p.39 misprints 96,470)."
single = [
    { over = "0", rate = "5.35" },
    { over = "33310", rate = "6.80" },
    { over = "109430", rate = "7.85" },
    { over = "203150", rate = "9.85" },
]
mfj = [
    { over = "0", rate = "5.35" },
    { over = "48700", rate = "6.80" },
    { over = "193480", rate = "7.85" },
    { over = "337930", rate = "9.85" },
]
mfs = [
    { over = "0", rate = "5.35" },
    { over = "24350", rate = "6.80" },
    { over = "96740", rate = "7.85" },
    { over = "168965", rate = "9.85" },
]
hoh = [
    { over = "0", rate = "5.35" },
    { over = "41010", rate = "6.80" },
    { over = "164800", rate = "7.85" },
    { over = "270060", rate = "9.85" },
]
qss = [
    { over = "0", rate = "5.35" },
    { over = "48700", rate = "6.80" },
    { over = "193480", rate = "7.85" },
    { over = "337930", rate = "9.85" },
]

[tax_table]
source = "mn-dor.it-alg.2026 pp.1-2; mn-dor.m1-inst.2026 pp.16, 32-39"
use_table_below = "90000"
first_nonzero_at = "20"
first_interval_midpoint = "50"
interval_width = "100"

[net_investment_income_tax]
source = "mn-dor.niit.2026 pp.1-3; mn-dor.m1-inst.2026 pp.16-17; mn-leg.stat-290-033.2026"
note = "1% tax on Minnesota net investment income exceeding $1,000,000 (unindexed)."
threshold = "1000000"
rate = "1"

[standard_deduction]
source = "mn-dor.m1-inst.2026 pp.3, 12-14; mn-dor.inflation-adj.2026; mn-leg.stat-290-0123.2026"
basic = { single = "15300", mfj = "30600", mfs = "15300", hoh = "23000", qss = "30600" }
additional_age_or_blind = { single = "2000", mfj = "1600", mfs = "1600", hoh = "2000", qss = "1600" }
dependent_min = "1300"
dependent_earned_threshold = "950"
dependent_earned_add = "350"
dependent_cap_base = "15300"
phaseout_start_other = "244400"
phaseout_start_mfs = "122200"
phaseout_step1_cap_other = "93400"
phaseout_step1_cap_mfs = "46700"
phaseout_step1_agi_other = "337800"
phaseout_step1_agi_mfs = "168900"
phaseout_step1_rate = "3"
phaseout_step2_rate = "10"
phaseout_max_reduction_rate = "80"
phaseout_full_cap_agi = "1107750"

[dependent_exemptions]
source = "mn-dor.m1-inst.2026 p.14; mn-dor.inflation-adj.2026; mn-dor.m1dqc.2026 pp.1-2; mn-leg.stat-290-0121.2026"
amount_per_dependent = "5300"
phaseout_threshold = { single = "244500", mfj = "366700", mfs = "183350", hoh = "305600", qss = "366700" }
phaseout_max_excess_other = "122500"
phaseout_max_excess_mfs = "61250"
phaseout_step_other = "2500"
phaseout_step_mfs = "1250"
phaseout_reduction_per_step_pct = "2"

[charitable_subtraction]
source = "mn-dor.m1m.2026 pp.1, 4; mn-leg.ch128.2026; mn-leg.stat-290-0132.2026"
agi_floor_rate = "1"
threshold = "500"
rate = "50"

[social_security_subtraction]
source = "mn-dor.m1m.2026 pp.1, 4-5; mn-dor.inflation-adj.2026; mn-leg.stat-290-0132.2026"
simplified_threshold = { single = "86410", mfj = "110780", mfs = "55390", hoh = "86410", qss = "110780" }
simplified_step_other = "4000"
simplified_step_mfs = "2000"
simplified_reduction_per_step_pct = "10"
alternative_threshold = { single = "69250", mfj = "88630", mfs = "44315", hoh = "69250", qss = "88630" }
alternative_max_subtraction = { single = "4560", mfj = "5840", mfs = "2920", hoh = "4560", qss = "5840" }
alternative_phaseout_rate = "20"

[child_and_working_family_credits]
source = "mn-dor.m1cwfc.2026 pp.1-6; mn-dor.inflation-adj.2026; mn-leg.stat-290-0661.2026; mn-leg.stat-290-0671.2026"
investment_income_limit = "12200"
wfc_earned_cap = "9690"
wfc_earned_rate = "4"
older_child_1 = "1020"
older_child_2 = "2330"
older_child_3_plus = "2770"
ctc_per_qualifying_child = "1800"
phaseout_threshold_mfj = "38770"
phaseout_threshold_other = "32680"
phaseout_rate_older_only = "9"
phaseout_rate_default = "12"

[apportionment]
source = "mn-dor.m1nr.2026 pp.2-4; mn-dor.m1cr.2026 Lines 3, 9"
gross_income_floor = "15300"
ratio_decimal_places = 5
"#;

const TAX_YEAR: i32 = 2026;

const CITE_M1: &str = "mn-dor.m1.2026; mn-dor.m1-inst.2026 pp.6-21; mn-leg.ch128.2026";
const CITE_M1M: &str = "mn-dor.m1m.2026 pp.1-6; mn-dor.m1-inst.2026 p.15; mn-dor.form-changes.2026 pp.7-8; mn-dor.tax-law-changes.2026; mn-leg.stat-290-0132.2026; mn-leg.ch128.2026";
const CITE_M1NR: &str =
    "mn-dor.m1nr.2026 pp.1-6; mn-dor.m1.2026 Lines 13, 13a, 13b; mn-dor.m1-inst.2026 p.8";
const CITE_M1CR: &str = "mn-dor.m1cr.2026 pp.1-3; mn-dor.m1c.2026 Lines 3, 19; mn-dor.m1.2026 Line 16; mn-leg.stat-290-06.2026";
const CITE_STD_DED: &str =
    "mn-dor.m1-inst.2026 pp.3, 12-14; mn-dor.inflation-adj.2026; mn-leg.stat-290-0123.2026";
const CITE_M1DQC: &str = "mn-dor.m1dqc.2026 pp.1-2; mn-dor.m1-inst.2026 p.14; mn-dor.inflation-adj.2026; mn-leg.stat-290-0121.2026";
const CITE_TAX: &str = "mn-dor.it-alg.2026 pp.1-2; mn-dor.m1-inst.2026 pp.16, 32-39; mn-dor.inflation-adj.2026; mn-dor.rates.2026; mn-leg.stat-290-06.2026";
const CITE_NIIT: &str =
    "mn-dor.niit.2026 pp.1-3; mn-dor.m1-inst.2026 pp.16-17; mn-leg.stat-290-033.2026";
const CITE_M1CWFC: &str = "mn-dor.m1cwfc.2026 pp.1-6; mn-dor.m1-inst.2026 pp.18-19; mn-dor.inflation-adj.2026; mn-leg.stat-290-0661.2026; mn-leg.stat-290-0671.2026";
const CITE_PAYMENTS: &str =
    "mn-dor.m1w.2026; mn-dor.m1ref.2026; mn-dor.m1.2026 p.2; mn-dor.m1-inst.2026 pp.18-21";
const CITE_SCOPE: &str = "mn-dor.m1.2026; mn-dor.m1-inst.2026 pp.3-7, 12, 16-19; mn-dor.m1m.2026; mn-dor.m1c.2026; mn-dor.m1sa.2026; mn-dor.m1nr.2026; mn-dor.m1cr.2026; mn-dor.m1nc.2026; mn-dor.m1ref.2026; mn-leg.ch128.2026";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("mn.residency") {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn has_w2_state_codes(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, v)| v.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn capped_apportionment_ratio(num: Money, den: Money, decimal_places: u32) -> Rate {
    if num <= Money::ZERO {
        Rate::ZERO
    } else if num >= den {
        Rate::ONE
    } else {
        compute_apportionment_ratio(
            num,
            den,
            ApportionmentRatioConfig {
                decimal_places,
                cap_at_one: true,
            },
        )
    }
}

fn is_m1cr_wi_redirect(ctx: &EvalContext) -> bool {
    ctx.get_bool("mn.other_state_credit_claimed")
        && Residency::from_ctx(ctx) != Residency::Nonresident
        && ctx
            .get_str("mn.ostc.other_state")
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("WI"))
}

fn is_m1cr_reciprocal_wage_blocked(ctx: &EvalContext) -> bool {
    ctx.get_bool("mn.other_state_credit_claimed")
        && ctx
            .get_str("mn.ostc.other_state")
            .is_some_and(|st| is_wage_reciprocal("mn", st))
        && !ctx.get_bool("mn.ostc.non_wage_income")
}

fn is_m1cr_eligible(ctx: &EvalContext) -> bool {
    ctx.get_bool("mn.other_state_credit_claimed")
        && Residency::from_ctx(ctx) != Residency::Nonresident
        && !is_m1cr_wi_redirect(ctx)
        && !ctx.get_bool("mn.ostc.is_canadian_province")
        && !ctx.get_bool("mn.ostc.is_local_or_foreign")
        && !is_m1cr_reciprocal_wage_blocked(ctx)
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
pub struct CharitableSubtractionParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub agi_floor_rate: Rate,
    pub threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportionmentParams {
    pub source: String,
    pub gross_income_floor: Money,
    pub ratio_decimal_places: u32,
}

/// Verified TY2026 Minnesota tax parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub net_investment_income_tax: NiitParams,
    pub standard_deduction: StandardDeductionParams,
    pub dependent_exemptions: DependentExemptionsParams,
    pub charitable_subtraction: CharitableSubtractionParams,
    pub social_security_subtraction: SocialSecuritySubtractionParams,
    pub child_and_working_family_credits: ChildAndWorkingFamilyCreditsParams,
    pub apportionment: ApportionmentParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid TY2026 MN params"))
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

fn int_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> i64 + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Integer(compute(ctx))
    })
}

/// Form M1 line 1 starts at Federal AGI (`Form 1040, line 11a`), excluding
/// below-the-line federal Schedule 1-A deductions (`us.f1040.l13b`) and IRC § 170(p).
fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11a").is_absent() {
        ctx.get_money("us.f1040.l11a")
    } else {
        ctx.get_money("us.f1040.l11b")
    }
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    let status = FilingStatus::from_ctx(ctx);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return 0;
    }
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn dependent_earned_income(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.ws.std_ded_dep.earned_income").is_absent() {
        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
            .non_negative()
    } else {
        let wages = if !ctx.get("us.f1040.l1z").is_absent() {
            ctx.get_money("us.f1040.l1z")
        } else {
            ctx.get_money("us.documents.wages")
        };
        (wages + ctx.get_money("us.sch1.l3") + ctx.get_money("us.sch1.l6")
            - ctx.get_money("us.sch1.l15"))
        .non_negative()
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
    if total.is_zero() && !ctx.get("mn.us_bond_interest").is_absent() {
        ctx.get_money("mn.us_bond_interest").non_negative()
    } else {
        total
    }
}

fn is_age_65_by_jan1_2027(ctx: &EvalContext, person: &str) -> bool {
    let Some(dob) = ctx.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    let cutoff = Date::from_ymd(1962, 1, 2).expect("valid date");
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
    let age_blind_boxes = i64::from(is_age_65_by_jan1_2027(ctx, "taxpayer"))
        + i64::from(ctx.get_bool("us.taxpayer.is_blind"))
        + if include_spouse {
            i64::from(is_age_65_by_jan1_2027(ctx, "spouse"))
                + i64::from(ctx.get_bool("us.spouse.is_blind"))
        } else {
            0
        };
    let per_box = *p.additional_age_or_blind.get(status);
    let additional = Money::from_cents(age_blind_boxes * per_box.cents());

    let is_dependent = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
    let unreduced = if is_dependent {
        let earned = dependent_earned_income(ctx);
        let base_dep = if earned > p.dependent_earned_threshold {
            earned + p.dependent_earned_add
        } else {
            p.dependent_min
        }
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
    if agi > p.phaseout_full_cap_agi {
        let reduction = unreduced
            .mul_rate(p.phaseout_max_reduction_rate)
            .round_dollars();
        return (unreduced - reduction).non_negative();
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
    let count = dependent_count(ctx);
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
    let total_rate =
        (p.phaseout_reduction_per_step_pct * Rate::new(i128::from(steps), 1)).clamp_unit();
    let reduction = gross.mul_rate(total_rate).round_dollars();
    (gross - reduction).non_negative()
}

fn compute_charitable_subtraction(ctx: &EvalContext, p: &CharitableSubtractionParams) -> Money {
    if ctx.get_bool("mn.itemizes") {
        return Money::ZERO;
    }
    let eligible = ctx
        .get_money("mn.m1m.charitable_contributions")
        .non_negative()
        .round_dollars();
    if eligible.is_zero() {
        return Money::ZERO;
    }
    // 2026 Minn. Laws ch. 128: subtract 1% of FAGI first, then 50% of excess over $500.
    let fagi_floor = ctx
        .get_money("mn.m1.l1")
        .non_negative()
        .mul_rate(p.agi_floor_rate)
        .round_dollars();
    let after_floor = (eligible - fagi_floor).non_negative();
    let over_threshold = (after_floor - p.threshold).non_negative();
    over_threshold.mul_rate(p.rate).round_dollars()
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

    // Simplified Method (Schedule M1M Worksheet for line 14, steps 1-8)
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

    // Alternative Method (Schedule M1M Worksheet for line 14, steps 9-28)
    let total_ss = ctx.get_money("us.f1040.l6a").non_negative();
    let half_ss = total_ss.mul_rate(Rate::new(1, 2)).round_dollars();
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

/// Counts Schedule M1DQC qualifying children under 18 (row 11) and qualifying older children (row 12).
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
        let disabled = b("is_permanently_totally_disabled") || b("is_permanently_disabled");

        let valid_tin =
            b("ssn_valid_for_employment") || b("ssn_valid_for_eic") || b("has_valid_tin");
        if !valid_tin {
            continue;
        }
        if age < 18 && (younger || disabled) {
            under_18 += 1;
        } else if disabled || (younger && (age < 19 || (age < 24 && b("is_full_time_student")))) {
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

fn value_is_active(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => {
            let t = s.trim();
            !t.is_empty()
                && !t.eq_ignore_ascii_case("false")
                && t.parse::<Money>().map_or(true, |m| !m.is_zero())
        }
        Value::Date(_) => true,
        Value::Absent => false,
    }
}

fn has_nonzero_query_entry(ctx: &EvalContext, pattern: &str) -> bool {
    ctx.query(pattern)
        .into_iter()
        .any(|(_, v)| value_is_active(v))
}

/// Minnesota TY2026 [`StateModule`] implementing Form M1 and Schedules M1M,
/// M1DQC, M1CWFC, NIIT, and M1W.
#[derive(Debug, Clone, Copy, Default)]
pub struct Minnesota2026;

impl StateModule for Minnesota2026 {
    fn state_code(&self) -> &str {
        "mn"
    }

    fn display_name(&self) -> &str {
        "Minnesota"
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
        Some("mn.m1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("mn.m1", "Form M1 — Minnesota Individual Income Tax"),
            StateFormMeta::new("mn.m1m", "Schedule M1M — Income Additions and Subtractions"),
            StateFormMeta::new(
                "mn.m1nr",
                "Schedule M1NR — Nonresidents / Part-Year Residents",
            ),
            StateFormMeta::new(
                "mn.m1cr",
                "Schedule M1CR — Credit for Income Tax Paid to Another State",
            ),
            StateFormMeta::new("mn.m1c", "Schedule M1C — Other Nonrefundable Credits"),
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 MN-DOR template verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mn.m1.l26")
            .as_money()
            .unwrap_or(Money::ZERO);
        // mn-dor.m1-inst.2026 pp.9-10, 22; mn-dor.m1.2026 p.2
        let mailing_address = vec![
            "Minnesota Department of Revenue".into(),
            "Mail Station 0010".into(),
            "600 N. Robert St.".into(),
            "St. Paul, MN 55146-0010".into(),
        ];
        let mut attachments = vec![
            "TY2026 paper Form M1 PDF export is disabled pending 2026 MN-DOR template verification.".into(),
            "Include Form M1, all required Minnesota schedules, and a complete copy of your 2026 federal return and schedules.".into(),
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

            // Form M1 Line 1: Federal AGI (Form 1040 line 11a)
            money_node(
                g,
                "mn.m1.l1",
                "Federal adjusted gross income",
                "us.f1040.l11a (fallback us.f1040.l11b), excluding below-AGI Schedule 1-A deductions",
                CITE_M1,
                &["us.f1040.l11a", "us.f1040.l11b"],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            // Schedule M1M (TY2026 renumbered): Additions & Subtractions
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
                "mn.m1m.l2",
                "Non-Minnesota municipal bond mutual fund dividends",
                "mn.non_mn_muni_fund_dividends rounded to whole dollars",
                CITE_M1M,
                &["mn.non_mn_muni_fund_dividends"],
                |ctx| {
                    ctx.get_money("mn.non_mn_muni_fund_dividends")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1m.l12",
                "Total Schedule M1M additions",
                "mn.m1m.l1 + mn.m1m.l2",
                CITE_M1M,
                &["mn.m1m.l1", "mn.m1m.l2"],
                |ctx| ctx.get_money("mn.m1m.l1") + ctx.get_money("mn.m1m.l2"),
            )?;

            let char_params = params.charitable_subtraction.clone();
            money_node(
                g,
                "mn.m1m.l13",
                "Charitable contribution subtraction (1% FAGI floor before $500)",
                "50% of max(0, eligible_charitable - round(1% * mn.m1.l1) - $500) when not itemizing",
                char_params.source.clone(),
                &[
                    "mn.itemizes",
                    "mn.m1.l1",
                    "mn.m1m.charitable_contributions",
                ],
                move |ctx| compute_charitable_subtraction(ctx, &char_params),
            )?;

            let ss_params = params.social_security_subtraction.clone();
            money_node(
                g,
                "mn.m1m.l14",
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
                "mn.m1m.l16",
                "Net interest from U.S. government obligations",
                "sum(us.1099-int.*.box3) (fallback mn.us_bond_interest)",
                CITE_M1M,
                &["us.1099-int.*.**", "mn.us_bond_interest"],
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "mn.m1m.l43",
                "Total Schedule M1M subtractions",
                "mn.m1m.l13 + mn.m1m.l14 + mn.m1m.l16",
                CITE_M1M,
                &["mn.m1m.l13", "mn.m1m.l14", "mn.m1m.l16"],
                |ctx| {
                    ctx.get_money("mn.m1m.l13")
                        + ctx.get_money("mn.m1m.l14")
                        + ctx.get_money("mn.m1m.l16")
                },
            )?;

            // Schedule M1DQC row alignment (rows 6, 11, 12)
            int_node(
                g,
                "mn.m1dqc.row6",
                "Schedule M1DQC row 6: Dependent count",
                "us.dependents.total (fallback us.dependents.count) if taxpayer/spouse not a dependent",
                CITE_M1DQC,
                &[
                    "us.filing_status",
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                dependent_count,
            )?;

            let dqc_child_deps = [
                "us.person.*.**",
                "us.filing_status",
                "us.taxpayer.dob",
                "us.spouse.dob",
                "us.taxpayer.can_be_claimed_as_dependent",
                "us.spouse.can_be_claimed_as_dependent",
                "mn.m1dqc.qualifying_children_under_18",
                "mn.m1dqc.qualifying_older_children",
            ];
            int_node(
                g,
                "mn.m1dqc.row11",
                "Schedule M1DQC row 11: Qualifying children under age 18",
                "Count of qualifying children under 18 for Minnesota Child Tax Credit",
                CITE_M1DQC,
                &dqc_child_deps,
                |ctx| count_m1dqc_qualifying_children(ctx).0,
            )?;

            int_node(
                g,
                "mn.m1dqc.row12",
                "Schedule M1DQC row 12: Qualifying older children",
                "Count of qualifying older children for Minnesota Working Family Credit",
                CITE_M1DQC,
                &dqc_child_deps,
                |ctx| count_m1dqc_qualifying_children(ctx).1,
            )?;

            // Form M1 Lines 2-9
            money_node(
                g,
                "mn.m1.l2",
                "Additions to income",
                "mn.m1m.l12",
                CITE_M1,
                &["mn.m1m.l12"],
                |ctx| ctx.get_money("mn.m1m.l12"),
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
                "Basic + age 65+/blind additions, capped if dependent, reduced by Worksheets A/B above $244,400 ($122,200 MFS) up to 80% at $1,107,750",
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
                    "us.f1040.l1z",
                    "us.documents.wages",
                    "us.sch1.l3",
                    "us.sch1.l6",
                    "us.sch1.l15",
                ],
                move |ctx| compute_standard_deduction(ctx, &std_params),
            )?;

            let dep_params = params.dependent_exemptions.clone();
            money_node(
                g,
                "mn.m1.l5",
                "Minnesota dependent exemptions (Schedule M1DQC)",
                "$5,300 per dependent with TY2026 AGI phaseout",
                CITE_M1DQC,
                &[
                    "us.filing_status",
                    "mn.m1.l1",
                    "us.dependents.total",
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
                "mn.m1m.l43",
                CITE_M1,
                &["mn.m1m.l43"],
                |ctx| ctx.get_money("mn.m1m.l43"),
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

            // Form M1 Line 10: Tax from 2026 Tax Table (< $90,000) or Tax Rate Schedules (>= $90,000)
            let p_tax = params.clone();
            money_node(
                g,
                "mn.m1.l10",
                "Tax from table or rate schedules",
                "2026 Tax Table ($100 midpoint bins) if mn.m1.l9 < $90,000; else Tax Rate Schedule (5.35%/6.80%/7.85%/9.85%)",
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
                "us.f8960.l8 if present, else us.f1040.l2b + us.f1040.l3b + us.f1040.l7a + us.f8960.other_nii",
                CITE_NIIT,
                &[
                    "us.f8960.l8",
                    "us.f1040.l2b",
                    "us.f1040.l3b",
                    "us.f1040.l7a",
                    "us.f8960.other_nii",
                ],
                |ctx| {
                    if !ctx.get("us.f8960.l8").is_absent() {
                        ctx.get_money("us.f8960.l8").non_negative().round_dollars()
                    } else {
                        (ctx.get_money("us.f1040.l2b").non_negative()
                            + ctx.get_money("us.f1040.l3b").non_negative()
                            + ctx.get_money("us.f1040.l7a").non_negative()
                            + ctx.get_money("us.f8960.other_nii").non_negative())
                        .round_dollars()
                    }
                },
            )?;

            money_node(
                g,
                "mn.niit.l3",
                "U.S. government bond interest and dividends",
                "min(mn.niit.l1, mn.m1m.l16)",
                CITE_NIIT,
                &["mn.niit.l1", "mn.m1m.l16"],
                |ctx| ctx.get_money("mn.m1m.l16").min(ctx.get_money("mn.niit.l1")),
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
                "us.f8960.l11 if present, else us.f8960.investment_expenses",
                CITE_NIIT,
                &["us.f8960.l11", "us.f8960.investment_expenses"],
                |ctx| {
                    if !ctx.get("us.f8960.l11").is_absent() {
                        ctx.get_money("us.f8960.l11").non_negative().round_dollars()
                    } else {
                        ctx.get_money("us.f8960.investment_expenses")
                            .non_negative()
                            .round_dollars()
                    }
                },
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

            // Schedule M1NR (Nonresidents and Part-Year Residents)
            let gross_floor = params.apportionment.gross_income_floor;
            let ratio_places = params.apportionment.ratio_decimal_places;

            money_node(
                g,
                "mn.m1nr.l15_a",
                "Total income Column A (Schedule M1NR line 15A)",
                "round_dollars(us.f1040.l9 + mn.m1m.l1 + mn.m1m.l2)",
                CITE_M1NR,
                &["us.f1040.l9", "mn.m1.l1", "mn.m1m.l1", "mn.m1m.l2"],
                |ctx| {
                    let fed_total = if !ctx.get("us.f1040.l9").is_absent() {
                        ctx.get_money("us.f1040.l9")
                    } else {
                        ctx.get_money("mn.m1.l1")
                    };
                    (fed_total + ctx.get_money("mn.m1m.l1") + ctx.get_money("mn.m1m.l2"))
                        .round_dollars()
                },
            )?;

            let mut m1nr_l15b_deps = vec![
                "mn.residency",
                "mn.nr.domicile_state",
                "mn.m1nr.mn_wages",
                "mn.m1nr.mn_other_income",
                "us.f1040.l1z",
            ];
            m1nr_l15b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "mn.m1nr.l15_b",
                "Minnesota gross income Column B (Schedule M1NR line 15B)",
                "For PY/NR: max(0, MN wages (zeroed for MI/ND nonresidents) + mn.m1nr.mn_other_income); $0 for full-year residents",
                CITE_M1NR,
                &m1nr_l15b_deps,
                |ctx| {
                    let residency = Residency::from_ctx(ctx);
                    if !residency.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let mn_wages = if !ctx.get("mn.m1nr.mn_wages").is_absent() {
                        ctx.get_money("mn.m1nr.mn_wages").non_negative()
                    } else if residency == Residency::Nonresident
                        && ctx
                            .get_str("mn.nr.domicile_state")
                            .is_some_and(|st| is_wage_reciprocal("mn", st))
                    {
                        Money::ZERO
                    } else {
                        let w2_mn = sum_state_w2_wages(ctx, "MN").non_negative();
                        if residency == Residency::PartYear && !has_w2_state_codes(ctx) {
                            ctx.get_money("us.f1040.l1z").non_negative()
                        } else {
                            w2_mn
                        }
                    };
                    (mn_wages + ctx.get_money("mn.m1nr.mn_other_income"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1nr.l28",
                "Minnesota portion of income (Schedule M1NR line 28)",
                "For PY/NR: $0 if mn.m1nr.l15_b < $15,300; else max(0, mn.m1nr.l15_b - mn.m1nr.mn_subtractions)",
                CITE_M1NR,
                &["mn.residency", "mn.m1nr.l15_b", "mn.m1nr.mn_subtractions"],
                move |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let gross = ctx.get_money("mn.m1nr.l15_b");
                    if gross < gross_floor {
                        Money::ZERO
                    } else {
                        (gross - ctx.get_money("mn.m1nr.mn_subtractions"))
                            .non_negative()
                            .round_dollars()
                    }
                },
            )?;

            money_node(
                g,
                "mn.m1nr.l29",
                "Adjusted total income (Schedule M1NR line 29)",
                "If mn.m1nr.l15_b < $15,300: mn.m1nr.l15_a; else max(0, mn.m1.l1 + mn.m1m.l1 + mn.m1m.l2 - mn.m1m.l16)",
                CITE_M1NR,
                &[
                    "mn.m1nr.l15_b",
                    "mn.m1nr.l15_a",
                    "mn.m1.l1",
                    "mn.m1m.l1",
                    "mn.m1m.l2",
                    "mn.m1m.l16",
                ],
                move |ctx| {
                    if ctx.get_money("mn.m1nr.l15_b") < gross_floor {
                        ctx.get_money("mn.m1nr.l15_a").non_negative().round_dollars()
                    } else {
                        (ctx.get_money("mn.m1.l1")
                            + ctx.get_money("mn.m1m.l1")
                            + ctx.get_money("mn.m1m.l2")
                            - ctx.get_money("mn.m1m.l16"))
                        .non_negative()
                        .round_dollars()
                    }
                },
            )?;

            node(
                g,
                "mn.m1nr.l30",
                "Minnesota allocation decimal (Schedule M1NR line 30)",
                "For PY/NR: clamp_unit(round_5(mn.m1nr.l28 / mn.m1nr.l29)); 0.00000 for full-year residents",
                CITE_M1NR,
                &["mn.residency", "mn.m1nr.l28", "mn.m1nr.l29"],
                move |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    Value::Rate(capped_apportionment_ratio(
                        ctx.get_money("mn.m1nr.l28"),
                        ctx.get_money("mn.m1nr.l29"),
                        ratio_places,
                    ))
                },
            )?;

            money_node(
                g,
                "mn.m1nr.l31",
                "Unapportioned Minnesota tax (Schedule M1NR line 31)",
                "mn.m1.l12",
                CITE_M1NR,
                &["mn.m1.l12"],
                |ctx| ctx.get_money("mn.m1.l12").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "mn.m1nr.l32",
                "Apportioned Minnesota tax (Schedule M1NR line 32)",
                "For PY/NR: round_dollars(mn.m1nr.l31 * mn.m1nr.l30); $0 for full-year residents",
                CITE_M1NR,
                &["mn.residency", "mn.m1nr.l31", "mn.m1nr.l30"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("mn.m1nr.l30").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("mn.m1nr.l31"), ratio, true)
                },
            )?;

            money_node(
                g,
                "mn.m1.l13a",
                "Minnesota portion of income (Form M1 line 13a)",
                "PY/NR: mn.m1nr.l28; full-year resident: $0",
                CITE_M1NR,
                &["mn.residency", "mn.m1nr.l28"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mn.m1nr.l28")
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mn.m1.l13b",
                "Total income (Form M1 line 13b)",
                "PY/NR: mn.m1nr.l29; full-year resident: $0",
                CITE_M1NR,
                &["mn.residency", "mn.m1nr.l29"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mn.m1nr.l29")
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mn.m1.l13",
                "Minnesota income tax before other taxes (Form M1 line 13)",
                "Full-year resident: mn.m1.l12; PY/NR: mn.m1nr.l32",
                CITE_M1,
                &["mn.residency", "mn.m1.l12", "mn.m1nr.l32"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mn.m1nr.l32")
                    } else {
                        ctx.get_money("mn.m1.l12")
                    }
                },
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

            // Schedule M1CR: Credit for Income Tax Paid to Another State & Schedule M1C
            money_node(
                g,
                "mn.m1cr.l2",
                "Minnesota OSTC income denominator (Schedule M1CR line 2)",
                "Full-year: max(0, mn.m1.l1 + mn.m1m.l1 + mn.m1m.l2 - mn.m1m.l16); part-year: mn.m1nr.l28; nonresident: $0",
                CITE_M1CR,
                &[
                    "mn.residency",
                    "mn.m1.l1",
                    "mn.m1m.l1",
                    "mn.m1m.l2",
                    "mn.m1m.l16",
                    "mn.m1nr.l28",
                ],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => (ctx.get_money("mn.m1.l1")
                        + ctx.get_money("mn.m1m.l1")
                        + ctx.get_money("mn.m1m.l2")
                        - ctx.get_money("mn.m1m.l16"))
                    .non_negative()
                    .round_dollars(),
                    Residency::PartYear => ctx.get_money("mn.m1nr.l28").non_negative().round_dollars(),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l1",
                "MN-resident income taxed by other state (Schedule M1CR line 1)",
                "Eligible mn.ostc.qualifying_income capped to mn.m1cr.l2 ($0 if ineligible or blocked)",
                CITE_M1CR,
                &[
                    "mn.residency",
                    "mn.other_state_credit_claimed",
                    "mn.ostc.other_state",
                    "mn.ostc.non_wage_income",
                    "mn.ostc.is_canadian_province",
                    "mn.ostc.is_local_or_foreign",
                    "mn.ostc.qualifying_income",
                    "mn.m1cr.l2",
                ],
                |ctx| {
                    if !is_m1cr_eligible(ctx) {
                        return Money::ZERO;
                    }
                    ctx.get_money("mn.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("mn.m1cr.l2"))
                },
            )?;

            node(
                g,
                "mn.m1cr.l3",
                "Minnesota OSTC income ratio (Schedule M1CR line 3)",
                "clamp_unit(round_5(mn.m1cr.l1 / mn.m1cr.l2))",
                CITE_M1CR,
                &["mn.m1cr.l1", "mn.m1cr.l2"],
                move |ctx| {
                    Value::Rate(capped_apportionment_ratio(
                        ctx.get_money("mn.m1cr.l1"),
                        ctx.get_money("mn.m1cr.l2"),
                        ratio_places,
                    ))
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l4",
                "Minnesota tax after prior credits (Schedule M1CR line 4)",
                "max(0, mn.m1.l13 - prior M1C credits)",
                CITE_M1CR,
                &["mn.m1.l13"],
                |ctx| ctx.get_money("mn.m1.l13").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "mn.m1cr.l5",
                "Minnesota proportional OSTC cap (Schedule M1CR line 5)",
                "round_dollars(mn.m1cr.l4 * mn.m1cr.l3)",
                CITE_M1CR,
                &["mn.m1cr.l4", "mn.m1cr.l3"],
                |ctx| {
                    let ratio = ctx.get_rate("mn.m1cr.l3").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("mn.m1cr.l4"), ratio, true)
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l6",
                "Other state income tax paid (Schedule M1CR line 6)",
                "max(0, mn.ostc.tax_paid) when eligible; else $0",
                CITE_M1CR,
                &[
                    "mn.residency",
                    "mn.other_state_credit_claimed",
                    "mn.ostc.other_state",
                    "mn.ostc.non_wage_income",
                    "mn.ostc.is_canadian_province",
                    "mn.ostc.is_local_or_foreign",
                    "mn.ostc.tax_paid",
                ],
                |ctx| {
                    if !is_m1cr_eligible(ctx) {
                        return Money::ZERO;
                    }
                    ctx.get_money("mn.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l7",
                "Full-year allowable Schedule M1CR credit (line 7)",
                "Full-year resident: min(mn.m1cr.l5, mn.m1cr.l6, mn.m1cr.l4); $0 for PY/NR",
                CITE_M1CR,
                &["mn.residency", "mn.m1cr.l5", "mn.m1cr.l6", "mn.m1cr.l4"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::FullYear {
                        return Money::ZERO;
                    }
                    ctx.get_money("mn.m1cr.l5")
                        .min(ctx.get_money("mn.m1cr.l6"))
                        .min(ctx.get_money("mn.m1cr.l4"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l8",
                "Part-year total income taxed by other state (Schedule M1CR line 8)",
                "Part-year resident: mn.ostc.other_state_total_income (fallback mn.ostc.qualifying_income if omitted/zero); $0 for FY/NR",
                CITE_M1CR,
                &[
                    "mn.residency",
                    "mn.other_state_credit_claimed",
                    "mn.ostc.other_state",
                    "mn.ostc.non_wage_income",
                    "mn.ostc.is_canadian_province",
                    "mn.ostc.is_local_or_foreign",
                    "mn.ostc.other_state_total_income",
                    "mn.ostc.qualifying_income",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear || !is_m1cr_eligible(ctx) {
                        return Money::ZERO;
                    }
                    let total = ctx
                        .get_money("mn.ostc.other_state_total_income")
                        .non_negative()
                        .round_dollars();
                    if total > Money::ZERO {
                        total
                    } else {
                        ctx.get_money("mn.ostc.qualifying_income")
                            .non_negative()
                            .round_dollars()
                    }
                },
            )?;

            node(
                g,
                "mn.m1cr.l9",
                "Part-year other state income ratio (Schedule M1CR line 9)",
                "Part-year resident: clamp_unit(round_5(mn.m1cr.l1 / mn.m1cr.l8)); 0.00000 for FY/NR",
                CITE_M1CR,
                &["mn.residency", "mn.m1cr.l1", "mn.m1cr.l8"],
                move |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Value::Rate(Rate::ZERO);
                    }
                    Value::Rate(capped_apportionment_ratio(
                        ctx.get_money("mn.m1cr.l1"),
                        ctx.get_money("mn.m1cr.l8"),
                        ratio_places,
                    ))
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l10",
                "Part-year other state tax on MN-resident income (Schedule M1CR line 10)",
                "Part-year resident: round_dollars(mn.m1cr.l6 * mn.m1cr.l9); $0 for FY/NR",
                CITE_M1CR,
                &["mn.residency", "mn.m1cr.l6", "mn.m1cr.l9"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("mn.m1cr.l9").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("mn.m1cr.l6"), ratio, true)
                },
            )?;

            money_node(
                g,
                "mn.m1cr.l11",
                "Part-year allowable Schedule M1CR credit (line 11)",
                "Part-year resident: min(mn.m1cr.l5, mn.m1cr.l10, mn.m1cr.l4); $0 for FY/NR",
                CITE_M1CR,
                &["mn.residency", "mn.m1cr.l5", "mn.m1cr.l10", "mn.m1cr.l4"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    ctx.get_money("mn.m1cr.l5")
                        .min(ctx.get_money("mn.m1cr.l10"))
                        .min(ctx.get_money("mn.m1cr.l4"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "mn.m1c.l3",
                "Credit for taxes paid to another state (Schedule M1C line 3)",
                "Full-year: mn.m1cr.l7; part-year: mn.m1cr.l11; $0 (with Error if claimed) for nonresidents, local/foreign taxes, or MI/ND wages",
                CITE_M1CR,
                &[
                    "mn.residency",
                    "mn.other_state_credit_claimed",
                    "mn.ostc.other_state",
                    "mn.ostc.non_wage_income",
                    "mn.ostc.is_canadian_province",
                    "mn.ostc.is_local_or_foreign",
                    "mn.m1cr.l7",
                    "mn.m1cr.l11",
                ],
                |ctx| {
                    if !ctx.get_bool("mn.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let residency = Residency::from_ctx(ctx);
                    if residency == Residency::Nonresident {
                        ctx.emit_error(
                            "Minnesota Credit for Income Tax Paid to Another State (Schedule M1CR) is only available to full-year and part-year Minnesota residents, not nonresidents",
                            vec![
                                "mn.other_state_credit_claimed".into(),
                                "mn.residency".into(),
                            ],
                            Some(CITE_M1CR.into()),
                        );
                        return Money::ZERO;
                    }
                    if is_m1cr_wi_redirect(ctx) || ctx.get_bool("mn.ostc.is_canadian_province") {
                        return Money::ZERO;
                    }
                    if ctx.get_bool("mn.ostc.is_local_or_foreign") {
                        ctx.emit_error(
                            "Minnesota Schedule M1CR does not allow a credit for taxes paid to a local government, national government, or U.S. territory",
                            vec![
                                "mn.ostc.is_local_or_foreign".into(),
                                "mn.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_M1CR.into()),
                        );
                        return Money::ZERO;
                    }
                    if is_m1cr_reciprocal_wage_blocked(ctx) {
                        ctx.emit_error(
                            "Minnesota Schedule M1CR does not allow a credit for income taxes paid to Michigan (MI) or North Dakota (ND) on wage/personal-service income covered by reciprocity (unless income is non-wage)",
                            vec![
                                "mn.ostc.other_state".into(),
                                "mn.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_M1CR.into()),
                        );
                        return Money::ZERO;
                    }
                    match residency {
                        Residency::FullYear => ctx.get_money("mn.m1cr.l7"),
                        Residency::PartYear => ctx.get_money("mn.m1cr.l11"),
                        Residency::Nonresident => Money::ZERO,
                    }
                },
            )?;

            money_node(
                g,
                "mn.m1c.l19",
                "Total nonrefundable credits (Schedule M1C line 19)",
                "mn.m1c.l3",
                CITE_M1CR,
                &["mn.m1c.l3"],
                |ctx| ctx.get_money("mn.m1c.l3"),
            )?;

            money_node(
                g,
                "mn.m1.l16",
                "Nonrefundable credits (Schedule M1C)",
                "mn.m1c.l19",
                CITE_M1,
                &["mn.m1c.l19"],
                |ctx| ctx.get_money("mn.m1c.l19"),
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
                "mn.m1.l18",
                "Nongame Wildlife Fund contribution",
                "mn.wildlife_fund_contribution",
                CITE_M1,
                &["mn.wildlife_fund_contribution"],
                |ctx| {
                    ctx.get_money("mn.wildlife_fund_contribution")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mn.m1.l19",
                "Total Minnesota tax and donations",
                "mn.m1.l17 + mn.m1.l18",
                CITE_M1,
                &["mn.m1.l17", "mn.m1.l18"],
                |ctx| ctx.get_money("mn.m1.l17") + ctx.get_money("mn.m1.l18"),
            )?;

            // Schedule M1CWFC: Child & Working Family Credits (TY2026)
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
                &[
                    "us.f1040.l1z",
                    "us.documents.wages",
                    "us.eic.earned_income",
                    "us.sch1.l3",
                    "us.sch1.l6",
                    "us.sch1.l15",
                ],
                |ctx| {
                    if !ctx.get("us.f1040.l1z").is_absent() {
                        (ctx.get_money("us.f1040.l1z")
                            + ctx.get_money("us.sch1.l3")
                            + ctx.get_money("us.sch1.l6")
                            - ctx.get_money("us.sch1.l15"))
                        .non_negative()
                        .round_dollars()
                    } else if !ctx.get("us.eic.earned_income").is_absent() {
                        ctx.get_money("us.eic.earned_income")
                            .non_negative()
                            .round_dollars()
                    } else {
                        (ctx.get_money("us.documents.wages")
                            + ctx.get_money("us.sch1.l3")
                            + ctx.get_money("us.sch1.l6")
                            - ctx.get_money("us.sch1.l15"))
                        .non_negative()
                        .round_dollars()
                    }
                },
            )?;

            let wfc_cap = cwfc.wfc_earned_cap;
            money_node(
                g,
                "mn.m1cwfc.l3",
                "Capped M1CWFC earned income",
                "min(mn.m1cwfc.l2, $9,690)",
                CITE_M1CWFC,
                &["mn.m1cwfc.l2"],
                move |ctx| ctx.get_money("mn.m1cwfc.l2").min(wfc_cap),
            )?;

            let wfc_rate = cwfc.wfc_earned_rate;
            money_node(
                g,
                "mn.m1cwfc.l4",
                "Basic Working Family Credit (4%, max $388)",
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
            money_node(
                g,
                "mn.m1cwfc.l5",
                "Working Family Credit for qualifying older children (M1DQC row 12)",
                "$0 (0), $1,020 (1), $2,330 (2), $2,770 (3+)",
                CITE_M1CWFC,
                &["mn.m1dqc.row12"],
                move |ctx| match ctx.get_integer("mn.m1dqc.row12").max(0) {
                    0 => Money::ZERO,
                    1 => older_1,
                    2 => older_2,
                    _ => older_3_plus,
                },
            )?;

            money_node(
                g,
                "mn.m1cwfc.l6",
                "Total Working Family Credit before phaseout",
                "mn.m1cwfc.l4 + mn.m1cwfc.l5",
                CITE_M1CWFC,
                &["mn.m1cwfc.l4", "mn.m1cwfc.l5"],
                |ctx| ctx.get_money("mn.m1cwfc.l4") + ctx.get_money("mn.m1cwfc.l5"),
            )?;

            int_node(
                g,
                "mn.m1cwfc.l7",
                "Qualifying children under 18 (M1DQC row 11)",
                "mn.m1dqc.row11",
                CITE_M1CWFC,
                &["mn.m1dqc.row11"],
                |ctx| ctx.get_integer("mn.m1dqc.row11").max(0),
            )?;

            let ctc_per = cwfc.ctc_per_qualifying_child;
            money_node(
                g,
                "mn.m1cwfc.l8",
                "Minnesota Child Tax Credit ($1,800 per child under 18)",
                "mn.m1cwfc.l7 * $1,800",
                CITE_M1CWFC,
                &["mn.m1cwfc.l7"],
                move |ctx| {
                    Money::from_cents(ctx.get_integer("mn.m1cwfc.l7").max(0) * ctc_per.cents())
                },
            )?;

            money_node(
                g,
                "mn.m1cwfc.l9",
                "Combined Child and Working Family Credits before phaseout",
                "mn.m1cwfc.l6 + mn.m1cwfc.l8",
                CITE_M1CWFC,
                &["mn.m1cwfc.l6", "mn.m1cwfc.l8"],
                |ctx| ctx.get_money("mn.m1cwfc.l6") + ctx.get_money("mn.m1cwfc.l8"),
            )?;

            money_node(
                g,
                "mn.m1cwfc.l10",
                "M1CWFC phaseout income (greater of FAGI or earned income)",
                "max(mn.m1cwfc.l1, mn.m1cwfc.l2)",
                CITE_M1CWFC,
                &["mn.m1cwfc.l1", "mn.m1cwfc.l2"],
                |ctx| ctx.get_money("mn.m1cwfc.l1").max(ctx.get_money("mn.m1cwfc.l2")),
            )?;

            let thresh_mfj = cwfc.phaseout_threshold_mfj;
            let thresh_other = cwfc.phaseout_threshold_other;
            money_node(
                g,
                "mn.m1cwfc.l11",
                "M1CWFC phaseout threshold",
                "$38,770 if MFJ, else $32,680 (Single, HoH, QSS, eligible separated MFS)",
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
                "max(0, mn.m1cwfc.l10 - mn.m1cwfc.l11) * (9% if older-children-only WFC, else 12%)",
                CITE_M1CWFC,
                &[
                    "mn.m1cwfc.l5",
                    "mn.m1cwfc.l8",
                    "mn.m1cwfc.l10",
                    "mn.m1cwfc.l11",
                ],
                move |ctx| {
                    let base = ctx.get_money("mn.m1cwfc.l10");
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
                "max(0, l9 - l14) if eligible (not ineligible MFS, not dependent, not EIC-banned, investment income <= $12,200, age 19-64 & US home if no children)",
                CITE_M1CWFC,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.eic.investment_income",
                    "us.eic.prior_disallowance",
                    "us.eic.nonresident_alien",
                    "us.main_home_in_us_over_half_year",
                    "us.mfs.lived_apart_last_6_months",
                    "us.spouse.lived_apart_all_year",
                    "us.married.lived_apart_all_year",
                    "mn.mfs_cwfc_separated_exception",
                    "mn.m1dqc.row11",
                    "mn.m1dqc.row12",
                    "mn.m1cwfc.l9",
                    "mn.m1cwfc.l14",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let under_18 = ctx.get_integer("mn.m1dqc.row11").max(0);
                    let older = ctx.get_integer("mn.m1dqc.row12").max(0);
                    if status == FilingStatus::Mfs {
                        let separated = ctx.get_bool("mn.mfs_cwfc_separated_exception")
                            || ctx.get_bool("us.mfs.lived_apart_last_6_months")
                            || ctx.get_bool("us.spouse.lived_apart_all_year")
                            || ctx.get_bool("us.married.lived_apart_all_year");
                        if !(separated && (under_18 + older > 0)) {
                            return Money::ZERO;
                        }
                    }
                    if matches!(
                        ctx.get_str("us.eic.prior_disallowance"),
                        Some("2_year" | "10_year")
                    ) || ctx.get_bool("us.eic.nonresident_alien")
                        || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                        || (status == FilingStatus::Mfj
                            && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                        || ctx.get_money("us.eic.investment_income") > inv_limit
                    {
                        return Money::ZERO;
                    }
                    if under_18 == 0 && older == 0 {
                        let age_ok = is_age_19_to_64(ctx, "taxpayer")
                            || (status == FilingStatus::Mfj && is_age_19_to_64(ctx, "spouse"));
                        let us_home_ok =
                            ctx.get("us.main_home_in_us_over_half_year").as_bool() != Some(false);
                        if !age_ok || !us_home_ok {
                            return Money::ZERO;
                        }
                    }
                    (ctx.get_money("mn.m1cwfc.l9") - ctx.get_money("mn.m1cwfc.l14")).non_negative()
                },
            )?;

            money_node(
                g,
                "mn.m1cwfc.l16",
                "Allowable Minnesota Child and Working Family Credit (after residency)",
                "Full-year: mn.m1cwfc.l15; nonresident: $0; part-year: mn.m1cwfc.l15 if $0 or mn.m1nr.l30 == 1.00000, else Unsupported mn.m1cwfc_pynr",
                CITE_M1CWFC,
                &["mn.residency", "mn.m1cwfc.l15", "mn.m1nr.l30"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("mn.m1cwfc.l15"),
                    Residency::Nonresident => Money::ZERO,
                    Residency::PartYear => {
                        let l15 = ctx.get_money("mn.m1cwfc.l15");
                        if l15 > Money::ZERO
                            && ctx.get_rate("mn.m1nr.l30").unwrap_or(Rate::ZERO) < Rate::ONE
                        {
                            ctx.emit_unsupported(
                                "Minnesota part-year resident Schedule M1CWFC proration worksheet (line 16) is outside Tier 2 scope",
                                vec!["mn.m1cwfc_pynr".into()],
                                Some(CITE_M1CWFC.into()),
                            );
                            Money::ZERO
                        } else {
                            l15
                        }
                    }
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
                "mn.m1cwfc.l16",
                CITE_PAYMENTS,
                &["mn.m1cwfc.l16"],
                |ctx| ctx.get_money("mn.m1cwfc.l16"),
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

            // Tier 1 & Tier 2 Scope Gate
            node(
                g,
                "mn.scope",
                "Minnesota Tier 2 scope validation",
                "Enforces Form M1 / Schedule M1NR / Schedule M1CR scope and rejects unrecognized residency, mixed-residency joint returns, WI Schedule M1RCR, Canadian Form 1116 OSTC, M1SA, M1NC, MN AMT, advance CTC, Class 2a NIIT, unmodeled M1M Ch.128 items, M1C other credits/M1MA/M1RENT/M1REF, unsplit municipal interest, and mn.unsupported.* flags",
                CITE_SCOPE,
                &[
                    "mn.residency",
                    "mn.nr.joint_mixed_residency",
                    "mn.other_state_credit_claimed",
                    "mn.ostc.other_state",
                    "mn.ostc.is_canadian_province",
                    "mn.itemizes",
                    "mn.non_mn_muni_interest",
                    "mn.mn_muni_interest",
                    "mn.niit.class2a_gain",
                    "mn.niit.class2a_ded",
                    "mn.ctc_advance_received",
                    "mn.ctc_advance_elect",
                    "mn.m1m.l6.input",
                    "mn.m1m.l7.input",
                    "mn.m1m.l8.input",
                    "mn.m1m.l9.input",
                    "mn.m1m.l11.input",
                    "mn.m1m.l13.input",
                    "mn.m1m.l35.input",
                    "mn.m1m.l40.input",
                    "mn.m1m.l42.input",
                    "mn.m1m.other.*",
                    "mn.m1nc.*",
                    "mn.amt.*",
                    "mn.m1c.*",
                    "mn.m1ma.*",
                    "mn.m1rent.*",
                    "mn.m1ref.*",
                    "mn.unsupported.*",
                    "us.f1040.l2a",
                    "us.f6251.l11",
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("mn.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Unrecognized Minnesota residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["mn.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if Residency::from_ctx(ctx).is_py_or_nr()
                        && ctx.get_bool("mn.nr.joint_mixed_residency")
                    {
                        ctx.emit_unsupported(
                            "Minnesota mixed-residency MFJ joint return allocation (Schedule M1NR) is outside Tier 2 scope",
                            vec!["mn.nr.joint_mixed_residency".into()],
                            Some(CITE_M1NR.into()),
                        );
                    }

                    if is_m1cr_wi_redirect(ctx) {
                        ctx.emit_unsupported(
                            "Minnesota credit for income tax paid to Wisconsin uses Schedule M1RCR rather than Schedule M1CR and is outside Tier 2 scope",
                            vec!["mn.m1rcr_wi".into()],
                            Some(CITE_M1CR.into()),
                        );
                    }

                    if ctx.get_bool("mn.other_state_credit_claimed")
                        && Residency::from_ctx(ctx) != Residency::Nonresident
                        && ctx.get_bool("mn.ostc.is_canadian_province")
                    {
                        ctx.emit_unsupported(
                            "Minnesota Schedule M1CR credit for income tax paid to a Canadian province or territory (Form 1116 Line 6 worksheet) is outside Tier 2 scope",
                            vec!["mn.m1cr.canadian".into()],
                            Some(CITE_M1CR.into()),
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

                    for (fact, msg) in [
                        (
                            "mn.m1m.l6.input",
                            "Schedule M1M line 6 (529 K-12 / credentialing distribution add-back) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l7.input",
                            "Schedule M1M line 7 (disallowed educational assistance > $5,250) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l8.input",
                            "Schedule M1M line 8 (armed services hazardous duty pay add-back) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l9.input",
                            "Schedule M1M line 9 (excess qualified transportation fringe benefits > $335/mo) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l11.input",
                            "Schedule M1M line 11 (Schedule M1NC positive adjustment) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l13.input",
                            "Schedule M1M line 13 manual override is outside Tier 1 scope (use mn.m1m.charitable_contributions)",
                        ),
                        (
                            "mn.m1m.l35.input",
                            "Schedule M1M line 35 (critical access dental loan assistance subtraction) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l40.input",
                            "Schedule M1M line 40 (Nursing Facility Workforce Wage Supplement subtraction) is outside Tier 1 scope",
                        ),
                        (
                            "mn.m1m.l42.input",
                            "Schedule M1M line 42 (Schedule M1NC negative adjustment) is outside Tier 1 scope",
                        ),
                    ] {
                        if ctx.get_money(fact) > Money::ZERO {
                            ctx.emit_unsupported(
                                msg,
                                vec!["mn.m1m".into()],
                                Some(CITE_M1M.into()),
                            );
                        }
                    }

                    if has_nonzero_query_entry(ctx, "mn.m1m.other.*") {
                        ctx.emit_unsupported(
                            "Other Schedule M1M additions or subtractions are outside Tier 1 scope",
                            vec!["mn.m1m".into()],
                            Some(CITE_M1M.into()),
                        );
                    }

                    if has_nonzero_query_entry(ctx, "mn.m1nc.*") {
                        ctx.emit_unsupported(
                            "Minnesota post-May 27, 2026 federal adjustments (Schedule M1NC) are outside Tier 1 scope",
                            vec!["mn.m1nc".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.query("mn.m1c.*").into_iter().any(|(k, v)| {
                        k != "mn.m1c.l3" && k != "mn.m1c.l19" && value_is_active(v)
                    }) {
                        ctx.emit_unsupported(
                            "Other Minnesota nonrefundable credits (Schedule M1C beyond Schedule M1CR line 3) are outside Tier 2 scope",
                            vec!["mn.m1c".into()],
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

                    if has_nonzero_query_entry(ctx, "mn.m1ref.*") {
                        ctx.emit_unsupported(
                            "Other Minnesota refundable credits (Schedule M1REF beyond M1CWFC) are outside Tier 1 scope",
                            vec!["mn.m1ref".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    for (key, val) in ctx.query("mn.unsupported.*") {
                        if value_is_active(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Minnesota Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.into()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "mn", "Minnesota", CITE_M1, false);
        register_tier2_ostc_interview(registry, "mn", "Minnesota", CITE_M1CR);

        registry.register_question(
            QuestionDef::new(
                "mn.ostc.other_state_total_income",
                QuestionKind::Money,
                "mn",
                "Total income taxed by other state before deductions (Schedule M1CR line 8)",
            )
            .with_help("Part-year residents only: total income shown on the other state's return before deductions and exemptions.")
            .with_condition(|g| {
                g.get_value("mn.other_state_credit_claimed").as_bool() == Some(true)
                    && g.get_value("mn.residency").as_str() == Some("part_year_resident")
            })
            .with_citation(CITE_M1CR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.ostc.non_wage_income",
                QuestionKind::Bool,
                "mn",
                "Other-state income from MI or ND is non-wage income exempt from reciprocity",
            )
            .with_help("Minnesota has wage reciprocity with Michigan and North Dakota; only non-wage income from MI or ND qualifies for Schedule M1CR.")
            .with_condition(|g| g.get_value("mn.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_M1CR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.ostc.is_canadian_province",
                QuestionKind::Bool,
                "mn",
                "Claiming Schedule M1CR credit for income tax paid to a Canadian province or territory",
            )
            .with_help("Canadian provincial/territorial tax credits require the federal Form 1116 Line 6 worksheet.")
            .with_condition(|g| g.get_value("mn.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_M1CR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "mn",
                "Other-state tax was paid to a local government, national government, or U.S. territory",
            )
            .with_help("Local government income taxes, national income taxes, and U.S. territory taxes do not qualify for Minnesota Schedule M1CR.")
            .with_condition(|g| g.get_value("mn.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_M1CR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.nr.domicile_state",
                QuestionKind::Text,
                "mn",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS code of your domicile state (triggers Michigan or North Dakota wage reciprocity when set to MI or ND; Minnesota has no reciprocity with Wisconsin).")
            .with_condition(|g| g.get_value("mn.residency").as_str() == Some("nonresident"))
            .with_citation(CITE_M1NR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "mn",
                "Married filing jointly with different Minnesota residency statuses",
            )
            .with_help("Check if filing a joint return where spouses have mixed residency requiring manual split override.")
            .with_condition(|g| {
                matches!(
                    g.get_value("mn.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_M1NR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.m1nr.mn_wages",
                QuestionKind::Money,
                "mn",
                "Minnesota-allocated wages (Schedule M1NR line 1 Col B)",
            )
            .with_help("Override for Minnesota-portion wages; defaults to W-2s with Box 15 = MN (zeroed for MI/ND nonresidents).")
            .with_condition(|g| {
                matches!(
                    g.get_value("mn.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_M1NR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.m1nr.mn_other_income",
                QuestionKind::Money,
                "mn",
                "Gross Minnesota non-wage income and M1NR additions (Schedule M1NR lines 2-14 Col B)",
            )
            .with_help("Gross Minnesota-source interest, dividends, business, capital gain, rental, or other non-wage income before Line 27 subtractions.")
            .with_condition(|g| {
                matches!(
                    g.get_value("mn.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_M1NR),
        );

        registry.register_question(
            QuestionDef::new(
                "mn.m1nr.mn_subtractions",
                QuestionKind::Money,
                "mn",
                "Minnesota federal adjustments and subtractions (Schedule M1NR line 27 Col B)",
            )
            .with_help("Minnesota-allocated adjustments and subtractions from Schedule M1NR lines 16-26 Col B.")
            .with_condition(|g| {
                matches!(
                    g.get_value("mn.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_M1NR),
        );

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
                "Non-Minnesota municipal bond interest (Schedule M1M line 1)",
                "Tax-exempt interest from obligations of states or local governments outside Minnesota included in Form 1040 line 2a.",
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
                "mn.non_mn_muni_fund_dividends",
                QuestionKind::Money,
                "Non-Minnesota municipal mutual fund dividends (Schedule M1M line 2)",
                "Non-Minnesota portion (or full amount if < 95% MN bonds) of tax-exempt mutual fund dividends.",
                CITE_M1M,
            ),
            (
                "mn.m1m.charitable_contributions",
                QuestionKind::Money,
                "Eligible non-itemizer charitable contributions (Schedule M1M line 13)",
                "Eligible 2026 charitable contributions for non-itemizers (50% of excess after 1% FAGI floor and $500 threshold).",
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
                "Advance 2026 Minnesota Child Tax Credit payments received",
                "Total advance Minnesota Child Tax Credit payments received during 2026 (Schedule M1CWFC Section 2).",
                CITE_M1CWFC,
            ),
            (
                "mn.ctc_advance_elect",
                QuestionKind::Bool,
                "Elect 2027 advance Minnesota Child Tax Credit payments",
                "Check if you elect to receive advance payments of your 2027 Minnesota Child Tax Credit (Schedule M1CWFC Section 3).",
                CITE_M1CWFC,
            ),
            (
                "mn.mfs_cwfc_separated_exception",
                QuestionKind::Bool,
                "MFS separated-with-qualifying-child exception for M1CWFC",
                "Check if Married Filing Separately and eligible under the statutory separated-spouse exception with a qualifying child.",
                CITE_M1CWFC,
            ),
            (
                "mn.wildlife_fund_contribution",
                QuestionKind::Money,
                "Nongame Wildlife Fund contribution (Form M1 line 18)",
                "Optional voluntary contribution to the Minnesota Nongame Wildlife Fund.",
                CITE_M1,
            ),
            (
                "mn.m1dqc.qualifying_children_under_18",
                QuestionKind::Count,
                "Override qualifying children under age 18 (Schedule M1DQC row 11)",
                "Optional override for number of qualifying children under age 18 for the Minnesota Child Tax Credit.",
                CITE_M1DQC,
            ),
            (
                "mn.m1dqc.qualifying_older_children",
                QuestionKind::Count,
                "Override qualifying older children (Schedule M1DQC row 12)",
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

/// Builds the Minnesota TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Minnesota2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("mn", module().as_ref());
        scenario.populate_graph(&mut graph);

        let mut diags: Vec<Diagnostic> = graph
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity != Severity::Info)
            .collect();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id == e || id.starts_with(&format!("{e}.")))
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

    fn new_fed_mn_graph() -> (Graph, InterviewRegistry) {
        crate::cached_fed_state_graph("mn", module().as_ref())
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 4);
        assert_eq!(p.tax_brackets.mfs[2].over, Money::from_dollars(96_740));
        assert_eq!(p.tax_table.use_table_below, Money::from_dollars(90_000));
        assert_eq!(
            p.standard_deduction.basic.single,
            Money::from_dollars(15_300)
        );
        assert_eq!(p.standard_deduction.basic.mfj, Money::from_dollars(30_600));
        assert_eq!(p.standard_deduction.basic.hoh, Money::from_dollars(23_000));
        assert_eq!(
            p.standard_deduction.phaseout_start_other,
            Money::from_dollars(244_400)
        );
        assert_eq!(
            p.standard_deduction.phaseout_full_cap_agi,
            Money::from_dollars(1_107_750)
        );
        assert_eq!(
            p.dependent_exemptions.amount_per_dependent,
            Money::from_dollars(5_300)
        );
        assert_eq!(
            p.net_investment_income_tax.threshold,
            Money::from_dollars(1_000_000)
        );
        assert_eq!(
            p.child_and_working_family_credits.ctc_per_qualifying_child,
            Money::from_dollars(1_800)
        );
        assert_eq!(
            p.child_and_working_family_credits.wfc_earned_cap,
            Money::from_dollars(9_690)
        );
        assert_eq!(
            p.child_and_working_family_credits.investment_income_limit,
            Money::from_dollars(12_200)
        );

        let bad = PARAMS_TOML.replace("use_table_below", "table_cutoff");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_cutoff_at_90000_and_mfs_96740_bracket() {
        let p = Params::load();
        assert_eq!(
            eval_mn_tax(Money::from_dollars(19), FilingStatus::Single, p),
            Money::ZERO
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(50), FilingStatus::Single, p),
            Money::from_dollars(3)
        );
        // Below $90,000 uses [89,900, 90,000) midpoint $89,950:
        // $1,782.09 + ($89,950 - $33,310) * 6.80% = $5,633.61 -> $5,634
        assert_eq!(
            eval_mn_tax(Money::from_dollars(89_900), FilingStatus::Single, p),
            Money::from_dollars(5_634)
        );
        assert_eq!(
            eval_mn_tax(Money::from_dollars(89_999), FilingStatus::Single, p),
            Money::from_dollars(5_634)
        );
        // Exactly $90,000 uses Tax Rate Schedule: $1,782.09 + ($90,000 - $33,310) * 6.80% = $5,637.01 -> $5,637
        assert_eq!(
            eval_mn_tax(Money::from_dollars(90_000), FilingStatus::Single, p),
            Money::from_dollars(5_637)
        );
        // MFS $96,740 bracket boundary (not editorial typo 96,470):
        // $24,350 * 5.35% + ($96,740 - $24,350) * 6.80% = $1,302.73 + $4,922.52 = $6,225.25 -> $6,225
        assert_eq!(
            eval_mn_tax(Money::from_dollars(96_740), FilingStatus::Mfs, p),
            Money::from_dollars(6_225)
        );
        // Above $96,740 uses 7.85%, e.g. $106,740 -> $6,225.25 + $785.00 = $7,010.25 -> $7,010
        assert_eq!(
            eval_mn_tax(Money::from_dollars(106_740), FilingStatus::Mfs, p),
            Money::from_dollars(7_010)
        );
        // QSS matches MFJ tax schedule
        assert_eq!(
            eval_mn_tax(Money::from_dollars(90_000), FilingStatus::Qss, p),
            eval_mn_tax(Money::from_dollars(90_000), FilingStatus::Mfj, p)
        );
    }

    #[test]
    fn worked_examples_from_spec_section_6() {
        let m = module();

        // Example 1: Single, FAGI = $78,000, non-MN muni = $1,200, US bonds = $800, wh = $4,000
        let mut g1 = Graph::new();
        m.register_rules(&mut g1).unwrap();
        g1.recompute_all();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(78_000)));
        g1.set_value("us.f1040.l2a", Value::Money(Money::from_dollars(1_200)));
        g1.set_value(
            "mn.non_mn_muni_interest",
            Value::Money(Money::from_dollars(1_200)),
        );
        g1.set_value("us.1099-int.0.box3", Value::Money(Money::from_dollars(800)));
        g1.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g1.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_000)));
        assert_eq!(
            g1.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(63_100))
        );
        assert_eq!(
            g1.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(3_811))
        );
        assert_eq!(
            g1.get_value("mn.m1.l24").as_money(),
            Some(Money::from_dollars(189))
        );

        // Example 2: MFJ high earner FAGI = $375,000, 2 deps, $50k US Treasury, Form 8960 l8 = $1,250,000
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(375_000)));
        g2.set_value("us.dependents.total", Value::Integer(2));
        g2.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(50_000)),
        );
        g2.set_value("us.f8960.l8", Value::Money(Money::from_dollars(1_250_000)));
        g2.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g2.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(20_000)));
        assert_eq!(
            g2.get_value("mn.m1.l4").as_money(),
            Some(Money::from_dollars(24_078))
        );
        assert_eq!(
            g2.get_value("mn.m1.l5").as_money(),
            Some(Money::from_dollars(9_752))
        );
        assert_eq!(
            g2.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(291_170))
        );
        assert_eq!(
            g2.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(20_119))
        );
        assert_eq!(
            g2.get_value("mn.niit.l15").as_money(),
            Some(Money::from_dollars(2_000))
        );
        assert_eq!(
            g2.get_value("mn.m1.l26").as_money(),
            Some(Money::from_dollars(2_119))
        );

        // Example 3: Single dependent filer, FAGI = $9,200, earned = $8,500, wh = $300
        let mut g3 = Graph::new();
        m.register_rules(&mut g3).unwrap();
        g3.recompute_all();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g3.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(9_200)));
        g3.set_value(
            "us.f1040.ws.std_ded_dep.earned_income",
            Value::Money(Money::from_dollars(8_500)),
        );
        g3.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g3.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(300)));
        assert_eq!(
            g3.get_value("mn.m1.l4").as_money(),
            Some(Money::from_dollars(8_850))
        );
        assert_eq!(g3.get_value("mn.m1.l5").as_money(), Some(Money::ZERO));
        assert_eq!(
            g3.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(350))
        );
        assert_eq!(
            g3.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(19))
        );
        assert_eq!(
            g3.get_value("mn.m1.l24").as_money(),
            Some(Money::from_dollars(281))
        );

        // Example 4: HoH, FAGI = $58,000, earned = $38,000, SS = $20,000 ($17k taxable), 1 <18 + 1 older
        let mut g4 = Graph::new();
        m.register_rules(&mut g4).unwrap();
        g4.recompute_all();
        g4.set_value("us.filing_status", Value::Enum("hoh".into()));
        g4.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(58_000)));
        g4.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(38_000)));
        g4.set_value("us.f1040.l6a", Value::Money(Money::from_dollars(20_000)));
        g4.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(17_000)));
        g4.set_value("us.dependents.total", Value::Integer(2));
        g4.set_value("mn.m1dqc.qualifying_children_under_18", Value::Integer(1));
        g4.set_value("mn.m1dqc.qualifying_older_children", Value::Integer(1));
        g4.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g4.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(800)));
        assert_eq!(
            g4.get_value("mn.m1m.l14").as_money(),
            Some(Money::from_dollars(17_000))
        );
        assert_eq!(
            g4.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(7_400))
        );
        assert_eq!(
            g4.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(399))
        );
        assert_eq!(
            g4.get_value("mn.m1cwfc.l15").as_money(),
            Some(Money::from_dollars(170))
        );
        assert_eq!(
            g4.get_value("mn.m1.l24").as_money(),
            Some(Money::from_dollars(571))
        );

        // Example 5: Single age 66, 2 older children only (9% phaseout rate)
        let mut g5 = Graph::new();
        m.register_rules(&mut g5).unwrap();
        g5.recompute_all();
        g5.set_value("us.filing_status", Value::Enum("single".into()));
        g5.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 5, 1)));
        g5.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(45_000)));
        g5.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(15_000)));
        g5.set_value("us.dependents.total", Value::Integer(2));
        g5.set_value("mn.m1dqc.qualifying_children_under_18", Value::Integer(0));
        g5.set_value("mn.m1dqc.qualifying_older_children", Value::Integer(2));
        g5.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g5.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_000)));
        assert_eq!(
            g5.get_value("mn.m1.l4").as_money(),
            Some(Money::from_dollars(17_300))
        );
        assert_eq!(
            g5.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(17_100))
        );
        assert_eq!(
            g5.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(918))
        );
        assert_eq!(
            g5.get_value("mn.m1cwfc.l15").as_money(),
            Some(Money::from_dollars(1_609))
        );
        assert_eq!(
            g5.get_value("mn.m1.l24").as_money(),
            Some(Money::from_dollars(1_691))
        );

        // Example 6: MFJ ultra-high earner above $1,107,750 (Worksheet B 80% cap)
        let mut g6 = Graph::new();
        m.register_rules(&mut g6).unwrap();
        g6.recompute_all();
        g6.set_value("us.filing_status", Value::Enum("mfj".into()));
        g6.set_value(
            "us.f1040.l11a",
            Value::Money(Money::from_dollars(1_200_000)),
        );
        g6.set_value("us.dependents.total", Value::Integer(2));
        g6.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g6.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(100_000)));
        assert_eq!(
            g6.get_value("mn.m1.l4").as_money(),
            Some(Money::from_dollars(6_120))
        );
        assert_eq!(g6.get_value("mn.m1.l5").as_money(), Some(Money::ZERO));
        assert_eq!(
            g6.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(1_193_880))
        );
        assert_eq!(
            g6.get_value("mn.m1.l10").as_money(),
            Some(Money::from_dollars(108_101))
        );
        assert_eq!(
            g6.get_value("mn.m1.l26").as_money(),
            Some(Money::from_dollars(8_101))
        );
    }

    #[test]
    fn m1m_renumbering_charitable_floor_and_ss_alternative_method() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(90_000)));
        g.set_value("us.f1040.l9", Value::Money(Money::from_dollars(90_000)));
        g.set_value("us.f1040.l6a", Value::Money(Money::from_dollars(20_000)));
        g.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(17_000)));
        g.set_value(
            "mn.non_mn_muni_interest",
            Value::Money(Money::from_dollars(500)),
        );
        g.set_value(
            "mn.non_mn_muni_fund_dividends",
            Value::Money(Money::from_dollars(300)),
        );
        g.set_value(
            "mn.m1m.charitable_contributions",
            Value::Money(Money::from_dollars(2_000)),
        );
        g.set_value("us.1099-int.0.box3", Value::Money(Money::from_dollars(400)));

        // M1M l12 = $500 + $300 = $800
        assert_eq!(
            g.get_value("mn.m1m.l12").as_money(),
            Some(Money::from_dollars(800))
        );
        // M1M l13: eligible $2,000 - 1%($90,000)=$900 -> $1,100 - $500 = $600 * 50% = $300
        assert_eq!(
            g.get_value("mn.m1m.l13").as_money(),
            Some(Money::from_dollars(300))
        );
        // M1M l14: Single AGI $90,000 > $86,410:
        // Simplified = 1 step (10%) -> $17,000 - $1,700 = $15,300
        // Provisional = ($90,000 - $17,000) + $10,000 = $83,000 -> Alt = $4,560 - 20%*($83,000 - $69,250) = $1,810
        assert_eq!(
            g.get_value("mn.m1m.l14").as_money(),
            Some(Money::from_dollars(15_300))
        );
        // M1M l16 = $400
        assert_eq!(
            g.get_value("mn.m1m.l16").as_money(),
            Some(Money::from_dollars(400))
        );
        // M1M l43 = $300 + $15,300 + $400 = $16,000
        assert_eq!(
            g.get_value("mn.m1m.l43").as_money(),
            Some(Money::from_dollars(16_000))
        );
    }

    #[test]
    fn qss_m1cwfc_uses_32680_and_fed_sch1a_does_not_passthrough() {
        let (mut g, _) = new_fed_mn_graph();
        g.set_value("us.filing_status", Value::Enum("qss".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("widowed".into()),
        );
        g.set_value("us.qss.spouse_died_year", Value::Integer(2024));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1986, 4, 15)));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g.set_value("us.person.0.dob", Value::Date(Date::new(2018, 3, 1)));
        g.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value(
            "us.person.0.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );
        g.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(42_000)));
        g.set_value("us.w2.0.box12a.code", Value::Text("TT".into()));
        g.set_value(
            "us.w2.0.box12a.amount",
            Value::Money(Money::from_dollars(6_000)),
        );
        g.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(42_000)));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_200)));

        // Federal Schedule 1-A overtime deduction ($6,000) reduces federal l15, NOT federal l11a / MN l1
        assert_eq!(
            g.get_value("us.sch1a.l21").as_money(),
            Some(Money::from_dollars(6_000))
        );
        assert_eq!(
            g.get_value("us.f1040.l11a").as_money(),
            Some(Money::from_dollars(42_000))
        );
        assert_eq!(
            g.get_value("mn.m1.l1").as_money(),
            Some(Money::from_dollars(42_000))
        );
        // QSS gets $30,600 std ded + $5,300 dep exemption -> taxable $6,100
        assert_eq!(
            g.get_value("mn.m1.l4").as_money(),
            Some(Money::from_dollars(30_600))
        );
        assert_eq!(
            g.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(6_100))
        );
        // QSS uses $32,680 (not $38,770) on M1CWFC line 11
        assert_eq!(
            g.get_value("mn.m1cwfc.l11").as_money(),
            Some(Money::from_dollars(32_680))
        );
        // ($388 + $1,800) - round(($42,000 - $32,680) * 12%) = $2,188 - $1,118 = $1,070
        assert_eq!(
            g.get_value("mn.m1cwfc.l15").as_money(),
            Some(Money::from_dollars(1_070))
        );
    }

    #[test]
    fn conformance_suite_equivalent_checks_for_mn_2026() {
        let m = module();

        // Check 1 & 2: Metadata, forms, summary lines, citation integrity, zero cycles
        let meta = m.metadata();
        assert_eq!(meta.code, "mn");
        assert_eq!(meta.tax_year, 2026);
        assert_eq!(meta.regime, StateTaxRegime::Progressive);
        assert_eq!(meta.primary_form, "mn.m1");
        assert!(meta.forms.iter().any(|f| f.id == "mn.m1"));
        assert!(meta.forms.iter().any(|f| f.id == "mn.m1nr"));
        assert!(meta.forms.iter().any(|f| f.id == "mn.m1cr"));
        assert!(meta.forms.iter().any(|f| f.id == "mn.m1c"));
        assert_eq!(m.form_required("mn.m1", &Graph::new()), Some(false));

        let (mut g, _) = new_fed_mn_graph();
        g.rebuild_topo_order().expect("no cycles");
        for (id, def) in g.derived_defs() {
            if id.starts_with("mn.") {
                assert!(!def.label.trim().is_empty(), "empty label on {id}");
                assert!(!def.citations.is_empty(), "missing citations on {id}");
                assert!(
                    def.citations.iter().all(|c| !c.text.trim().is_empty()),
                    "empty citation on {id}"
                );
            }
        }
        let cfg = m.summary_config();
        let total_tax_line = cfg.total_tax_line.as_deref().unwrap();
        let refund_line = cfg.refund_or_owed_line.as_deref().unwrap();
        let agi_line = cfg.agi_line.as_deref().unwrap();

        // Check 3: Zero-income baseline Single & MFJ
        for status in ["single", "mfj"] {
            let (mut gz, _) = new_fed_mn_graph();
            gz.set_value("us.filing_status", Value::Enum(status.into()));
            gz.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
            gz.set_value("us.eic.opt_out", Value::Bool(true));
            if status == "mfj" {
                gz.set_value("us.spouse.dob", Value::Date(Date::new(1986, 7, 20)));
            }
            gz.set_value("mn.residency", Value::Enum("full_year_resident".into()));
            let bad: Vec<_> = gz
                .get_diagnostics()
                .into_iter()
                .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
                .collect();
            assert!(bad.is_empty(), "({status}) zero income diags: {bad:?}");
            assert_eq!(gz.get_value(agi_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(total_tax_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(refund_line).as_money(), Some(Money::ZERO));
        }

        // Check 4: Incremental vs cold recompute_all parity
        let (mut g_inc, _) = new_fed_mn_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.taxpayer.dob", Value::Date(Date::new(1988, 5, 1)));
        g_inc.set_value("us.eic.opt_out", Value::Bool(true));
        g_inc.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g_inc.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(90_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(90_000)));
        g_inc.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_500)));
        let mut g_full = g_inc.clone();
        g_full.recompute_all();
        assert_eq!(g_inc.get_value(agi_line), g_full.get_value(agi_line));
        assert_eq!(
            g_inc.get_value(total_tax_line),
            g_full.get_value(total_tax_line)
        );
        assert_eq!(g_inc.get_value(refund_line), g_full.get_value(refund_line));

        // Check 5: Withholding linearity & "ZZ" state isolation
        let tax_before = g_inc.get_value(total_tax_line).as_money().unwrap();
        let refund_before = g_inc.get_value(refund_line).as_money().unwrap();
        g_inc.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.1.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.1.box15", Value::Text("MN".into()));
        g_inc.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_234)));
        assert_eq!(g_inc.get_value(total_tax_line).as_money(), Some(tax_before));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(1_234))
        );
        g_inc.set_value("us.w2.2.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.2.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.2.box15", Value::Text("ZZ".into()));
        g_inc.set_value("us.w2.2.box17", Value::Money(Money::from_dollars(999)));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(1_234))
        );

        // Check 6: 20-point income monotonicity ($0..$1,000,000) for Single & MFJ
        let pts = [
            0, 5_000, 10_000, 15_000, 20_000, 25_000, 35_000, 50_000, 65_000, 80_000, 100_000,
            125_000, 150_000, 200_000, 250_000, 350_000, 500_000, 650_000, 800_000, 1_000_000,
        ];
        for status in ["single", "mfj"] {
            let mut prev = Money::ZERO;
            for wages in pts {
                let (mut gm, _) = new_fed_mn_graph();
                gm.set_value("us.filing_status", Value::Enum(status.into()));
                gm.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
                gm.set_value("us.eic.opt_out", Value::Bool(true));
                if status == "mfj" {
                    gm.set_value("us.spouse.dob", Value::Date(Date::new(1986, 7, 20)));
                }
                gm.set_value("mn.residency", Value::Enum("full_year_resident".into()));
                if wages > 0 {
                    gm.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
                    gm.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(wages)));
                    gm.set_value("us.w2.0.box15", Value::Text("MN".into()));
                    gm.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(wages)));
                }
                let tax = gm.get_value(total_tax_line).as_money().unwrap();
                assert!(
                    tax >= prev,
                    "({status}) non-monotonic at {wages}: {tax} < {prev}"
                );
                prev = tax;
            }
        }

        // Check 8: Tier-2 residency & OSTC are supported; Tier-2 & Tier-1 scope gates emit Unsupported
        let (mut gs, _) = new_fed_mn_graph();
        gs.set_value("mn.residency", Value::Enum("part_year_resident".into()));
        gs.set_value("mn.nr.joint_mixed_residency", Value::Bool(true));
        gs.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        gs.set_value("mn.ostc.other_state", Value::Text("WI".into()));
        gs.set_value("mn.m1m.l7.input", Value::Money(Money::from_dollars(500)));
        gs.set_value("mn.m1nc.l1", Value::Money(Money::from_dollars(100)));
        gs.set_value("mn.unsupported.test", Value::Text("1".into()));
        let unsup_ids: Vec<String> = gs
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected_id in [
            "mn.nr.joint_mixed_residency",
            "mn.m1rcr_wi",
            "mn.m1m",
            "mn.m1nc",
            "mn.unsupported.test",
        ] {
            assert!(
                unsup_ids.iter().any(|id| id == expected_id),
                "missing unsupported id {expected_id} in {unsup_ids:?}"
            );
        }

        // Unrecognized residency and Canadian OSTC also emit Unsupported
        let (mut gs2, _) = new_fed_mn_graph();
        gs2.set_value("mn.residency", Value::Enum("alien_unknown".into()));
        gs2.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        gs2.set_value("mn.ostc.is_canadian_province", Value::Bool(true));
        let unsup_ids2: Vec<String> = gs2
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        assert!(unsup_ids2.iter().any(|id| id == "mn.residency"));
        assert!(unsup_ids2.iter().any(|id| id == "mn.m1cr.canadian"));
    }

    #[test]
    fn phase2_worked_examples_m1nr_m1cr_and_reciprocity() {
        // Worked Example 1: MN Nonresident (zero MN source, TX W-2 $100,000)
        let (mut g1, _) = new_fed_mn_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 4, 15)));
        g1.set_value("us.eic.opt_out", Value::Bool(true));
        g1.set_value("mn.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g1.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(100_000)));
        assert_eq!(
            g1.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(84_700))
        );
        assert_eq!(
            g1.get_value("mn.m1.l12").as_money(),
            Some(Money::from_dollars(5_280))
        );
        assert_eq!(g1.get_value("mn.m1nr.l28").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("mn.m1nr.l30").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("mn.m1.l13").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("mn.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: MN Nonresident (mixed TX $60k + MN $40k, $1,500 MN withheld)
        let (mut g2, _) = new_fed_mn_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 4, 15)));
        g2.set_value("us.eic.opt_out", Value::Bool(true));
        g2.set_value("mn.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g2.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g2.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g2.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(40_000)));
        g2.set_value("us.w2.1.box15", Value::Text("MN".into()));
        g2.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_500)));
        assert_eq!(
            g2.get_value("mn.m1.l9").as_money(),
            Some(Money::from_dollars(84_700))
        );
        assert_eq!(
            g2.get_value("mn.m1.l12").as_money(),
            Some(Money::from_dollars(5_280))
        );
        assert_eq!(
            g2.get_value("mn.m1nr.l28").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert_eq!(
            g2.get_value("mn.m1nr.l29").as_money(),
            Some(Money::from_dollars(100_000))
        );
        assert_eq!(
            g2.get_value("mn.m1nr.l30").as_rate(),
            Some(Rate::decimal("0.40000").unwrap())
        );
        assert_eq!(
            g2.get_value("mn.m1.l13").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g2.get_value("mn.summary.total_tax").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g2.get_value("mn.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(-612))
        );

        // Worked Example 3: MN Nonresident Reciprocity (MI & ND reciprocal, WI NOT reciprocal)
        for reciprocal_domicile in ["MI", "ND"] {
            let (mut g3, _) = new_fed_mn_graph();
            g3.set_value("us.filing_status", Value::Enum("single".into()));
            g3.set_value("us.taxpayer.dob", Value::Date(Date::new(1989, 8, 22)));
            g3.set_value("us.eic.opt_out", Value::Bool(true));
            g3.set_value("mn.residency", Value::Enum("nonresident".into()));
            g3.set_value(
                "mn.nr.domicile_state",
                Value::Text(reciprocal_domicile.into()),
            );
            g3.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g3.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(40_000)));
            g3.set_value("us.w2.0.box15", Value::Text("MN".into()));
            g3.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(40_000)));
            g3.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_200)));
            g3.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
            g3.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(25_000)));
            g3.set_value("us.w2.1.box15", Value::Text(reciprocal_domicile.into()));
            g3.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(25_000)));
            assert_eq!(g3.get_value("mn.m1nr.l15_b").as_money(), Some(Money::ZERO));
            assert_eq!(g3.get_value("mn.m1nr.l28").as_money(), Some(Money::ZERO));
            assert_eq!(g3.get_value("mn.m1nr.l30").as_rate(), Some(Rate::ZERO));
            assert_eq!(g3.get_value("mn.m1.l13").as_money(), Some(Money::ZERO));
            assert_eq!(
                g3.get_value("mn.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );
            assert_eq!(
                g3.get_value("mn.summary.refund_or_owed").as_money(),
                Some(Money::from_dollars(1_200))
            );
        }

        // WI has NO wage reciprocity with MN (terminated 2010)
        let (mut g_wi, _) = new_fed_mn_graph();
        g_wi.set_value("us.filing_status", Value::Enum("single".into()));
        g_wi.set_value("us.taxpayer.dob", Value::Date(Date::new(1989, 8, 22)));
        g_wi.set_value("us.eic.opt_out", Value::Bool(true));
        g_wi.set_value("mn.residency", Value::Enum("nonresident".into()));
        g_wi.set_value("mn.nr.domicile_state", Value::Text("WI".into()));
        g_wi.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_wi.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(40_000)));
        g_wi.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g_wi.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(40_000)));
        assert_eq!(
            g_wi.get_value("mn.m1nr.l15_b").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert!(g_wi.get_value("mn.summary.total_tax").as_money().unwrap() > Money::ZERO);

        // Worked Example 4: MN Resident Schedule M1CR (NY $40k, tax paid $2,500, FAGI $100k)
        let (mut g4, _) = new_fed_mn_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("us.taxpayer.dob", Value::Date(Date::new(1986, 3, 11)));
        g4.set_value("us.eic.opt_out", Value::Bool(true));
        g4.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g4.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
        g4.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g4.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g4.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g4.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(40_000)));
        g4.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g4.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(40_000)));
        g4.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("mn.ostc.other_state", Value::Text("NY".into()));
        g4.set_value(
            "mn.ostc.qualifying_income",
            Value::Money(Money::from_dollars(40_000)),
        );
        g4.set_value("mn.ostc.tax_paid", Value::Money(Money::from_dollars(2_500)));
        assert_eq!(
            g4.get_value("mn.m1.l13").as_money(),
            Some(Money::from_dollars(5_280))
        );
        assert_eq!(
            g4.get_value("mn.m1cr.l3").as_rate(),
            Some(Rate::decimal("0.40000").unwrap())
        );
        assert_eq!(
            g4.get_value("mn.m1cr.l5").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g4.get_value("mn.m1cr.l7").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g4.get_value("mn.m1c.l3").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g4.get_value("mn.m1c.l19").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g4.get_value("mn.m1.l16").as_money(),
            Some(Money::from_dollars(2_112))
        );
        assert_eq!(
            g4.get_value("mn.summary.total_tax").as_money(),
            Some(Money::from_dollars(3_168))
        );
    }

    #[test]
    fn phase2_m1nr_floor_part_year_m1cr_and_m1cwfc_rules() {
        // 1. $15,300 minimum MN gross income floor on M1NR Line 28
        let (mut g_below, _) = new_fed_mn_graph();
        g_below.set_value("us.filing_status", Value::Enum("single".into()));
        g_below.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 1, 1)));
        g_below.set_value("us.eic.opt_out", Value::Bool(true));
        g_below.set_value("mn.residency", Value::Enum("nonresident".into()));
        g_below.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_below.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(15_299)));
        g_below.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g_below.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(15_299)));
        g_below.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_below.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(34_701)));
        g_below.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g_below.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(34_701)));
        assert_eq!(
            g_below.get_value("mn.m1nr.l15_b").as_money(),
            Some(Money::from_dollars(15_299))
        );
        assert_eq!(
            g_below.get_value("mn.m1nr.l28").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g_below.get_value("mn.m1nr.l30").as_rate(), Some(Rate::ZERO));
        assert_eq!(
            g_below.get_value("mn.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        g_below.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(15_300)));
        assert_eq!(
            g_below.get_value("mn.m1nr.l28").as_money(),
            Some(Money::from_dollars(15_300))
        );
        assert!(
            g_below
                .get_value("mn.summary.total_tax")
                .as_money()
                .unwrap()
                > Money::ZERO
        );

        // 2. Part-Year Resident Schedule M1CR (lines 8-11, 5-decimal ratio)
        let (mut g_py, _) = new_fed_mn_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("us.taxpayer.dob", Value::Date(Date::new(1988, 5, 1)));
        g_py.set_value("us.eic.opt_out", Value::Bool(true));
        g_py.set_value("mn.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_py.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
        g_py.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g_py.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g_py.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_py.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(40_000)));
        g_py.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_py.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(40_000)));
        g_py.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g_py.set_value("mn.ostc.other_state", Value::Text("NY".into()));
        g_py.set_value(
            "mn.ostc.qualifying_income",
            Value::Money(Money::from_dollars(20_000)),
        );
        g_py.set_value(
            "mn.ostc.other_state_total_income",
            Value::Money(Money::from_dollars(50_000)),
        );
        g_py.set_value("mn.ostc.tax_paid", Value::Money(Money::from_dollars(2_500)));
        // M1NR: 60k / 100k = 0.60000 -> M1 l13 = round(5280 * 0.6) = 3168
        assert_eq!(
            g_py.get_value("mn.m1.l13").as_money(),
            Some(Money::from_dollars(3_168))
        );
        // M1CR: l1=20k, l2=60k -> l3=0.33333 -> l5=round(3168 * 0.33333)=1056
        // PY l8=50k -> l9=0.40000 -> l10=round(2500 * 0.4)=1000 -> l11=min(1056,1000,3168)=1000
        assert_eq!(
            g_py.get_value("mn.m1cr.l3").as_rate(),
            Some(Rate::decimal("0.33333").unwrap())
        );
        assert_eq!(
            g_py.get_value("mn.m1cr.l5").as_money(),
            Some(Money::from_dollars(1_056))
        );
        assert_eq!(
            g_py.get_value("mn.m1cr.l9").as_rate(),
            Some(Rate::decimal("0.40000").unwrap())
        );
        assert_eq!(
            g_py.get_value("mn.m1cr.l10").as_money(),
            Some(Money::from_dollars(1_000))
        );
        assert_eq!(
            g_py.get_value("mn.m1cr.l11").as_money(),
            Some(Money::from_dollars(1_000))
        );
        assert_eq!(
            g_py.get_value("mn.m1c.l3").as_money(),
            Some(Money::from_dollars(1_000))
        );
        assert_eq!(
            g_py.get_value("mn.summary.total_tax").as_money(),
            Some(Money::from_dollars(2_168))
        );

        // 3. M1CWFC: Nonresident gets $0 (not Unsupported); PY with l15 > 0 and l30 < 1.00000 emits Unsupported
        let (mut g_cwfc, _) = new_fed_mn_graph();
        g_cwfc.set_value("us.filing_status", Value::Enum("single".into()));
        g_cwfc.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 1, 1)));
        g_cwfc.set_value("us.eic.opt_out", Value::Bool(true));
        g_cwfc.set_value("mn.residency", Value::Enum("nonresident".into()));
        g_cwfc.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_cwfc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(20_000)));
        g_cwfc.set_value("us.w2.0.box15", Value::Text("MN".into()));
        g_cwfc.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(20_000)));
        g_cwfc.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_cwfc.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(10_000)));
        g_cwfc.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g_cwfc.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(10_000)));
        assert!(g_cwfc.get_value("mn.m1cwfc.l15").as_money().unwrap() > Money::ZERO);
        assert_eq!(
            g_cwfc.get_value("mn.m1cwfc.l16").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g_cwfc
                .get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        g_cwfc.set_value("mn.residency", Value::Enum("part_year_resident".into()));
        assert!(
            g_cwfc
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "mn.m1cwfc_pynr"))
        );
    }

    #[test]
    fn phase2_m1cr_error_and_unsupported_guards() {
        // 1. MI / ND wages blocked on M1CR (Error & $0); non-wage income allowed
        for st in ["MI", "ND"] {
            let (mut g, _) = new_fed_mn_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 1, 1)));
            g.set_value("us.eic.opt_out", Value::Bool(true));
            g.set_value("mn.residency", Value::Enum("full_year_resident".into()));
            g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(80_000)));
            g.set_value("us.w2.0.box15", Value::Text("MN".into()));
            g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(80_000)));
            g.set_value("mn.other_state_credit_claimed", Value::Bool(true));
            g.set_value("mn.ostc.other_state", Value::Text(st.into()));
            g.set_value(
                "mn.ostc.qualifying_income",
                Value::Money(Money::from_dollars(20_000)),
            );
            g.set_value("mn.ostc.tax_paid", Value::Money(Money::from_dollars(850)));
            assert_eq!(g.get_value("mn.m1c.l3").as_money(), Some(Money::ZERO));
            assert!(
                g.get_diagnostics()
                    .iter()
                    .any(|d| d.severity == Severity::Error),
                "expected Error for {st} wage M1CR claim"
            );

            g.set_value("mn.ostc.non_wage_income", Value::Bool(true));
            assert!(g.get_value("mn.m1c.l3").as_money().unwrap() > Money::ZERO);
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // 2. Nonresident & local/foreign taxes -> Error & $0
        let (mut g_nr, _) = new_fed_mn_graph();
        g_nr.set_value("mn.residency", Value::Enum("nonresident".into()));
        g_nr.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g_nr.set_value("mn.ostc.other_state", Value::Text("NY".into()));
        g_nr.set_value(
            "mn.ostc.qualifying_income",
            Value::Money(Money::from_dollars(20_000)),
        );
        g_nr.set_value("mn.ostc.tax_paid", Value::Money(Money::from_dollars(1_000)));
        assert_eq!(g_nr.get_value("mn.m1c.l3").as_money(), Some(Money::ZERO));
        assert!(
            g_nr.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );

        let (mut g_loc, _) = new_fed_mn_graph();
        g_loc.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g_loc.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_loc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(80_000)));
        g_loc.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g_loc.set_value("mn.ostc.other_state", Value::Text("NY".into()));
        g_loc.set_value("mn.ostc.is_local_or_foreign", Value::Bool(true));
        g_loc.set_value(
            "mn.ostc.qualifying_income",
            Value::Money(Money::from_dollars(20_000)),
        );
        g_loc.set_value("mn.ostc.tax_paid", Value::Money(Money::from_dollars(1_000)));
        assert_eq!(g_loc.get_value("mn.m1c.l3").as_money(), Some(Money::ZERO));
        assert!(
            g_loc
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );

        // 3. WI -> Unsupported(mn.m1rcr_wi) & $0; Canadian province -> Unsupported(mn.m1cr.canadian) & $0
        let (mut g_wi, _) = new_fed_mn_graph();
        g_wi.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g_wi.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g_wi.set_value("mn.ostc.other_state", Value::Text("WI".into()));
        assert_eq!(g_wi.get_value("mn.m1c.l3").as_money(), Some(Money::ZERO));
        assert!(
            g_wi.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "mn.m1rcr_wi"))
        );

        let (mut g_ca, _) = new_fed_mn_graph();
        g_ca.set_value("mn.residency", Value::Enum("full_year_resident".into()));
        g_ca.set_value("mn.other_state_credit_claimed", Value::Bool(true));
        g_ca.set_value("mn.ostc.other_state", Value::Text("ON".into()));
        g_ca.set_value("mn.ostc.is_canadian_province", Value::Bool(true));
        assert_eq!(g_ca.get_value("mn.m1c.l3").as_money(), Some(Money::ZERO));
        assert!(
            g_ca.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "mn.m1cr.canadian"))
        );
    }

    #[test]
    fn fixture_mn_nonresident_mixed_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-nonresident-mixed-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_nonresident_reciprocity_mi() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-nonresident-reciprocity-mi.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_resident_ostc_ny() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-resident-ostc-ny.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_single_w2_tax_table() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-single-w2-tax-table.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_mfj_dependents_ctc_wfc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-mfj-dependents-ctc-wfc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_hoh_ss_ctc_wfc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-hoh-ss-ctc-wfc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_high_earner_niit_phaseout() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-high-earner-niit-phaseout.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_qss_sch1a_m1cwfc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-qss-sch1a-m1cwfc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mn_itemized_m1sa_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/mn/mn-itemized-m1sa-boundary.toml"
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
