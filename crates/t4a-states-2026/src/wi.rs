//! Wisconsin tax year 2026 module (`wi` — Form 1, Form 1NPR, Schedule SB, Schedule 2,
//! and Schedule OS).
//!
//! Implements the verified TY2026 Wisconsin individual income tax rules from
//! `research/specs/2026/wi/resident.md`, `research/specs/2026/wi/phase2.md`, and
//! `crates/t4a-states-2026/params/wi.toml`:
//! - Federal AGI (`us.f1040.l11b`, fallback `us.f1040.l11a`) starting point (`Form 1` line 1)
//! - Schedule SB subtractions: taxable state/municipal refund (`line 1`), U.S. government interest
//!   (`line 2`), Social Security 100% (`line 4`), 30% net long-term capital gain exclusion (`line 5`),
//!   and Act 15 age 67+ retirement income subtraction up to `$24,000`/`$48,000` (`line 16`,
//!   `dob < 1960-01-02`) with statutory credit forfeiture
//! - Indexed sliding-scale 2026 Standard Deduction (`Form 1` line 8, `$500`-bucket midpoints + dependent cap)
//! - Personal/dependent (`$700`) and age 65+ (`$250`, `dob < 1962-01-02`) exemptions (`Form 1` lines 10a–10c)
//! - Indexed 2026 brackets via 2026 Tax Table (`< $100,000`) & Tax Computation Worksheet
//!   (`>= $100,000`) (`Form 1` line 12)
//! - Form 1NPR (`wi.form1npr.*`) for nonresidents and part-year residents: `IL/IN/KY/MI` wage
//!   reciprocity exclusion, `"larger of Col B or Col A"` tax base (`line 33`), `Col A` standard
//!   deduction (`line 34c`), dependent proration rule, unprorated exemptions (`line 36c`),
//!   4-decimal WI/Federal ratio capped at `1.0000` (`line 32`, `1.0000` when `l30 == 0 || l31 == 0`),
//!   prorated tax (`line 39`), and prorated School Property Tax Credit (`line 44c`)
//! - Schedule OS (`wi.schos.*`) Credit for Net Tax Paid to Another State for full-year and
//!   part-year residents, skipping `line 34` proportional cap for `MN`, `IA`, `IL`, and `MI`,
//!   blocking reciprocal-state wages (`IL/IN/KY/MI`), enforcing Act 15 `Schedule SB line 16`
//!   credit prohibition, and blocking nonresidents & local/PR/territory taxes
//! - Renumbered `Lines 16–47` (new `Line 15` Stillborn Child Credit): School Property Tax Credit
//!   (`lines 17a–17b`), Married Couple Credit (`line 19` / Schedule 2), Wisconsin Earned Income
//!   Credit (`line 31`, `4%`/`11%`/`34%`, full-year residents only), and WI withholding (`line 29`)
//! - Explicit `Unsupported` scope gates (`wi.scope`) for `wi.nr.joint_mixed_residency`,
//!   Schedule I/AD/CR/Stillborn/short-term LTCG offset, and `wi.unsupported.*`.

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
    eval_brackets, is_wage_reciprocal, is_wi_uncapped_ostc_state,
    register_tier1_resident_interview, register_tier2_ostc_interview, sum_state_1099_withholding,
    sum_state_w2_wages, sum_state_w2_withholding,
};

/// The Wisconsin TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/wi.toml");

const CITE_FORM1: &str = "wi-dor.form1.2026 pp.1-3; wi-dor.form1-inst.2026 pp.3, 12-27";
const CITE_FORM1NPR: &str =
    "wi-dor.form1npr.2026 pp.1-3; wi-dor.form1npr-inst.2026 pp.4, 17-27, 49, 56";
const CITE_SCHOS: &str = "wi-dor.sch-os.2026 p.1; wi-dor.sch-os-inst.2026 pp.1, 4, 6";
const CITE_TAX: &str =
    "wi-dor.form1-inst.2026 pp.38-44 (2026 Tax Table & Worksheet); wi-dor.form1npr-inst.2026 p.57";
const CITE_STD_DED: &str =
    "wi-dor.form1-inst.2026 pp.15, 35-37 (2026 Standard Deduction Table & Worksheet)";
const CITE_SCH_SB: &str = "wi-dor.sch-sb.2026 p.1; wi-dor.sch-sb-inst.2026 pp.1-2, 7";
const CITE_ACT15_RET: &str =
    "wi-dor.sch-sb.2026 Line 16; wi-dor.sch-sb-inst.2026 p.7; wi-dor.form1-inst.2026 p.3";
const CITE_SPTC: &str = "wi-dor.form1.2026 p.2 Lines 17a-17b; wi-dor.form1-inst.2026 pp.18-20";
const CITE_MCC: &str =
    "wi-dor.form1.2026 p.2 Line 19, p.4 (Schedule 2); wi-dor.form1-inst.2026 p.21";
const CITE_EIC: &str = "wi-dor.form1.2026 p.2 Line 31; wi-dor.form1-inst.2026 pp.26-27";

const TREASURY_INT_DEPS: &[&str] = &[
    "us.1099-int.*.box3",
    "us.1099-int.*.box12",
    "us.1099-int.*.is_interest_net_of_premium",
    "us.1099-int.*.is_amortization_elected",
    "us.1099-int.*.previously_reported_interest",
];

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
    pub note: String,
    pub use_table_below: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdDedBoundedParams {
    pub max: Money,
    pub phaseout_start: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub phaseout_end: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdDedHohParams {
    pub max: Money,
    pub phaseout_start: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub floor_at_single: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub dependent_min: Money,
    pub dependent_earned_add: Money,
    pub table_step: Money,
    pub single: StdDedBoundedParams,
    pub mfj: StdDedBoundedParams,
    pub mfs: StdDedBoundedParams,
    pub hoh: StdDedHohParams,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal_and_dependent: Money,
    pub senior_65_plus: Money,
    pub aged_born_before: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementAct15Params {
    pub source: String,
    pub note: String,
    pub min_age: i32,
    pub born_before: String,
    pub max_per_eligible_spouse: Money,
    pub max_mfj_both_eligible: Money,
    pub restricts_credits: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementLowIncomeParams {
    pub source: String,
    pub min_age: i32,
    pub born_before: String,
    pub max_per_eligible_spouse: Money,
    pub agi_limit_single_hoh: Money,
    pub agi_limit_mfj_mfs_combined: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainExclusionParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub general_ltcg_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub farm_asset_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolPropertyTaxCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rent_heat_included_pct: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rent_heat_not_included_pct: Rate,
    pub max_credit: Money,
    pub max_credit_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarriedCoupleCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub max_qualified_earned_income: Money,
    pub max_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarnedIncomeCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub one_child_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub two_children_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub three_or_more_rate: Rate,
}

/// Verified TY2026 Wisconsin tax parameters from `params/wi.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub retirement_subtraction_act15: RetirementAct15Params,
    pub retirement_subtraction_low_income: RetirementLowIncomeParams,
    pub capital_gain_exclusion: CapitalGainExclusionParams,
    pub school_property_tax_credit: SchoolPropertyTaxCreditParams,
    pub married_couple_credit: MarriedCoupleCreditParams,
    pub earned_income_credit: EarnedIncomeCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/wi.toml"))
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

fn is_born_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob < cutoff)
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut bases = BTreeSet::new();
    for (id, _) in ctx.query("us.1099-int.*.box3") {
        if let Some(base) = id.strip_suffix(".box3") {
            bases.insert(base.to_string());
        }
    }
    let mut total = Money::ZERO;
    for base in bases {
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

fn eval_bounded_std_ded(tier: &StdDedBoundedParams, step: Money, wi_income: Money) -> Money {
    if wi_income < tier.phaseout_start {
        return tier.max;
    }
    if wi_income >= tier.phaseout_end {
        return Money::ZERO;
    }
    let step_d = step.whole_dollars().unwrap_or(500);
    let inc_d = wi_income.round_dollars().whole_dollars().unwrap_or(0);
    let start_d = tier.phaseout_start.whole_dollars().unwrap_or(0);
    let end_d = tier.phaseout_end.whole_dollars().unwrap_or(0);

    let bucket_lo = ((inc_d / step_d) * step_d).max(start_d);
    let bucket_hi = (((inc_d / step_d) + 1) * step_d).min(end_d);
    let mid = Money::from_cents((bucket_lo + bucket_hi) * 100 / 2);

    (tier.max - (mid - tier.phaseout_start).mul_rate(tier.phaseout_rate))
        .non_negative()
        .round_dollars()
}

fn compute_wi_std_deduction(
    sd: &StandardDeductionParams,
    status: FilingStatus,
    wi_income: Money,
    is_dependent: bool,
    earned_income: Money,
) -> Money {
    let table_amt = match status {
        FilingStatus::Single => eval_bounded_std_ded(&sd.single, sd.table_step, wi_income),
        FilingStatus::Mfj => eval_bounded_std_ded(&sd.mfj, sd.table_step, wi_income),
        FilingStatus::Mfs => eval_bounded_std_ded(&sd.mfs, sd.table_step, wi_income),
        FilingStatus::Hoh | FilingStatus::Qss => {
            let single_amt = eval_bounded_std_ded(&sd.single, sd.table_step, wi_income);
            if wi_income < sd.hoh.phaseout_start {
                sd.hoh.max
            } else {
                let step_d = sd.table_step.whole_dollars().unwrap_or(500);
                let inc_d = wi_income.round_dollars().whole_dollars().unwrap_or(0);
                let start_d = sd.hoh.phaseout_start.whole_dollars().unwrap_or(0);
                let bucket_lo = ((inc_d / step_d) * step_d).max(start_d);
                let bucket_hi = ((inc_d / step_d) + 1) * step_d;
                let mid = Money::from_cents((bucket_lo + bucket_hi) * 100 / 2);
                let hoh_amt = (sd.hoh.max
                    - (mid - sd.hoh.phaseout_start).mul_rate(sd.hoh.phaseout_rate))
                .non_negative()
                .round_dollars();
                if sd.hoh.floor_at_single {
                    hoh_amt.max(single_amt)
                } else {
                    hoh_amt
                }
            }
        }
    };

    if is_dependent {
        let dep_cap = sd
            .dependent_min
            .max(earned_income + sd.dependent_earned_add);
        table_amt.min(dep_cap).round_dollars()
    } else {
        table_amt
    }
}

/// Computes Form 1 line 12 using the 2026 Tax Table (`< $100,000`) and
/// 2026 Tax Computation Worksheet (`>= $100,000`).
fn compute_wi_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    if ti < params.tax_table.use_table_below {
        let dollars = ti.whole_dollars().unwrap_or(0);
        let mid = if dollars < 20 {
            Money::from_dollars(10)
        } else if dollars < 40 {
            Money::from_dollars(30)
        } else if dollars < 100 {
            Money::from_dollars(70)
        } else {
            let bucket_lo = (dollars / 100) * 100;
            Money::from_dollars(bucket_lo + 50)
        };
        eval_brackets(mid, brackets).round_dollars()
    } else {
        eval_brackets(ti, brackets).round_dollars()
    }
}

fn sptc_max_credit(ctx: &EvalContext, p: &SchoolPropertyTaxCreditParams) -> Money {
    let status = FilingStatus::from_ctx(ctx);
    let is_married_hoh = status == FilingStatus::Hoh
        && ctx.get_str("us.taxpayer.marital_status_dec31") == Some("married");
    if status == FilingStatus::Mfs || is_married_hoh {
        p.max_credit_mfs
    } else {
        p.max_credit
    }
}

fn renter_sptc_component(rent: Money, rent_pct: Rate, credit_rate: Rate) -> Money {
    if rent <= Money::ZERO {
        return Money::ZERO;
    }
    let dollars = rent.round_dollars().whole_dollars().unwrap_or(0);
    let lo = (dollars / 100) * 100;
    let mid = Money::from_dollars(lo + 50);
    mid.mul_rate_dollars(rent_pct * credit_rate)
}

fn homeowner_sptc_component(prop_tax: Money, credit_rate: Rate) -> Money {
    if prop_tax <= Money::ZERO {
        return Money::ZERO;
    }
    let dollars = prop_tax.round_dollars().whole_dollars().unwrap_or(0);
    let lo = (dollars / 25) * 25;
    let mid = Money::from_cents(lo * 100 + 1_250);
    mid.mul_rate_dollars(credit_rate)
}

fn spouse_w2_wages(ctx: &EvalContext, target_owner: &str) -> Money {
    let mut total = Money::ZERO;
    for (id, value) in ctx.query("us.w2.*.box1") {
        let Some(prefix) = id.strip_suffix(".box1") else {
            continue;
        };
        let owner = ctx
            .get_str(&format!("{prefix}.owner"))
            .unwrap_or("taxpayer");
        if owner == target_owner {
            total += value.as_money().unwrap_or(Money::ZERO).non_negative();
        }
    }
    total
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("wi.residency").unwrap_or("").trim() {
            "part_year_resident" => Self::PartYear,
            "nonresident" => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn dependent_earned_income(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.ws.std_ded_dep.earned_income").is_absent() {
        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
    } else {
        ctx.sum_money("us.w2.*.box1")
    }
    .non_negative()
}

fn dependent_1npr_zeroes_tax(ctx: &EvalContext, l34c: Money, l32: Rate, l30: Money) -> bool {
    ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") && l34c.mul_rate_dollars(l32) > l30
}

struct SchOsEligibility {
    nonresident: bool,
    act15_restricted: bool,
    local_or_territory_flag: bool,
    territory_or_foreign_code: bool,
    reciprocal_wage: bool,
    other_state: String,
}

impl SchOsEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("wi.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let nonresident = Residency::from_ctx(ctx) == Residency::Nonresident;
        let act15_restricted = ctx.get_money("wi.schsb.l16") > Money::ZERO;
        let local_or_territory_flag = ctx.get_bool("wi.ostc.is_local_or_territory");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let reciprocal_wage = !other_state.is_empty()
            && is_wage_reciprocal("wi", &other_state)
            && !ctx.get_bool("wi.ostc.non_wage_income");
        Self {
            nonresident,
            act15_restricted,
            local_or_territory_flag,
            territory_or_foreign_code,
            reciprocal_wage,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.nonresident
            || self.act15_restricted
            || self.local_or_territory_flag
            || self.territory_or_foreign_code
            || self.reciprocal_wage
    }
}

/// Wisconsin TY2026 [`StateModule`] (`Form 1`, `Form 1NPR`, `Schedule SB`, `Schedule 2`, `Schedule OS`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Wisconsin2026;

impl StateModule for Wisconsin2026 {
    fn state_code(&self) -> &str {
        "wi"
    }

    fn display_name(&self) -> &str {
        "Wisconsin"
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
        Some("wi.form1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "wi.form1",
                "Form 1 — Wisconsin Income Tax (Full-Year Residents)",
            ),
            StateFormMeta::new(
                "wi.form1npr",
                "Form 1NPR — Nonresident and Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new("wi.schsb", "Schedule SB — Subtractions from Income"),
            StateFormMeta::new("wi.sch2", "Schedule 2 — Married Couple Credit"),
            StateFormMeta::new(
                "wi.schos",
                "Schedule OS — Credit for Net Tax Paid to Another State",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("wi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("wi.summary.refund_or_owed".to_string()),
            agi_line: Some("wi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 1 template verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("wi.form1.l46")
            .as_money()
            .unwrap_or(Money::ZERO);
        // wi-dor.form1-inst.2026 pp.5-6, 32 ("Assembling Your Return", "Where to File")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Wisconsin Department of Revenue".into(),
                "PO Box 268".into(),
                "Madison, WI 53790-0001".into(),
            ]
        } else {
            vec![
                "Wisconsin Department of Revenue".into(),
                "PO Box 59".into(),
                "Madison, WI 53785-0001".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 1 PDF export is disabled pending 2026 WI-DOR template verification.".into(),
            "Assemble all 5 pages of Form 1 in numerical order; do not staple.".into(),
            "Paper clip WI schedules, W-2/1099 statements, and a complete copy of federal Form 1040 behind Form 1.".into(),
            "Sign and date Form 1 page 3 in black ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Wisconsin Department of Revenue\" and write your SSN on it.".into(),
            );
            attachments.push(
                "Paper clip your payment to the front of Form 1 (or pay electronically via My Tax Account).".into(),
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
            // Income & Modifications (Form 1 lines 1-7, Schedule SB)
            money_node(
                g,
                "wi.form1.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b (fallback us.f1040.l11a) rounded to whole dollars",
                CITE_FORM1,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| {
                    let val = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    val.round_dollars()
                },
            )?;

            money_node(
                g,
                "wi.form1.l2",
                "Adjustments from Schedule I",
                "$0 in Tier 1 (Unsupported if supplied)",
                CITE_FORM1,
                &["wi.form1.l2.input"],
                |ctx| {
                    let _ = ctx.get_money("wi.form1.l2.input");
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "wi.form1.l3",
                "Federal AGI for Wisconsin purposes",
                "wi.form1.l1 + wi.form1.l2",
                CITE_FORM1,
                &["wi.form1.l1", "wi.form1.l2"],
                |ctx| ctx.get_money("wi.form1.l1") + ctx.get_money("wi.form1.l2"),
            )?;

            money_node(
                g,
                "wi.form1.l4",
                "Additions from Schedule AD",
                "$0 in Tier 1 (Unsupported if supplied)",
                CITE_FORM1,
                &["wi.form1.l4.input"],
                |ctx| {
                    let _ = ctx.get_money("wi.form1.l4.input");
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "wi.form1.l5",
                "Subtotal before Wisconsin subtractions",
                "wi.form1.l3 + wi.form1.l4",
                CITE_FORM1,
                &["wi.form1.l3", "wi.form1.l4"],
                |ctx| ctx.get_money("wi.form1.l3") + ctx.get_money("wi.form1.l4"),
            )?;

            money_node(
                g,
                "wi.schsb.l1",
                "State and municipal income tax refund",
                "us.sch1.l1 rounded to whole dollars",
                CITE_SCH_SB,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "wi.schsb.l2",
                "United States government interest",
                "sum(us.1099-int.*.box3) net of amortizable bond premium if elected",
                CITE_SCH_SB,
                TREASURY_INT_DEPS,
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "wi.schsb.l4",
                "Social Security adjustment",
                "us.f1040.l6b",
                CITE_SCH_SB,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            let cg_cite = p.capital_gain_exclusion.source.clone();
            money_node(
                g,
                "wi.schsb.l5",
                "Capital gain/loss subtraction (30% LTCG exclusion)",
                "round(min(us.schd.l15, us.schd.l16) * 30%) when both > 0",
                cg_cite,
                &["us.schd.l15", "us.schd.l16"],
                |ctx| {
                    let l15 = ctx.get_money("us.schd.l15");
                    if l15 <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let base = if !ctx.get("us.schd.l16").is_absent() {
                        let l16 = ctx.get_money("us.schd.l16");
                        if l16 <= Money::ZERO {
                            return Money::ZERO;
                        }
                        l15.min(l16)
                    } else {
                        l15
                    };
                    base.mul_rate_dollars(Params::load().capital_gain_exclusion.general_ltcg_rate)
                },
            )?;

            money_node(
                g,
                "wi.schsb.l16",
                "Retirement income subtraction (2025 Wis. Act 15, age 67+)",
                "Up to $24,000 ($48,000 MFJ both 67+) of us.f1040.l4b + us.f1040.l5b; restricts credits",
                CITE_ACT15_RET,
                &[
                    "wi.claim_act15_retirement_subtraction",
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.f1040.l4b",
                    "us.f1040.l5b",
                ],
                |ctx| {
                    let elected = ctx
                        .get("wi.claim_act15_retirement_subtraction")
                        .as_bool()
                        .unwrap_or(true);
                    if !elected {
                        return Money::ZERO;
                    }
                    let act15 = &Params::load().retirement_subtraction_act15;
                    let status = FilingStatus::from_ctx(ctx);
                    let tp_elig = is_born_before(ctx, "us.taxpayer.dob", &act15.born_before);
                    let sp_elig = status == FilingStatus::Mfj
                        && is_born_before(ctx, "us.spouse.dob", &act15.born_before);
                    let cap = if tp_elig && sp_elig {
                        act15.max_mfj_both_eligible
                    } else if tp_elig || sp_elig {
                        act15.max_per_eligible_spouse
                    } else {
                        return Money::ZERO;
                    };
                    let qual_ret = (ctx.get_money("us.f1040.l4b").non_negative()
                        + ctx.get_money("us.f1040.l5b").non_negative())
                    .round_dollars();
                    qual_ret.min(cap)
                },
            )?;

            money_node(
                g,
                "wi.form1.l6",
                "Total subtractions from Schedule SB",
                "wi.schsb.l1 + wi.schsb.l2 + wi.schsb.l4 + wi.schsb.l5 + wi.schsb.l16",
                CITE_SCH_SB,
                &[
                    "wi.schsb.l1",
                    "wi.schsb.l2",
                    "wi.schsb.l4",
                    "wi.schsb.l5",
                    "wi.schsb.l16",
                ],
                |ctx| {
                    ctx.get_money("wi.schsb.l1")
                        + ctx.get_money("wi.schsb.l2")
                        + ctx.get_money("wi.schsb.l4")
                        + ctx.get_money("wi.schsb.l5")
                        + ctx.get_money("wi.schsb.l16")
                },
            )?;

            money_node(
                g,
                "wi.form1.l7",
                "Wisconsin income",
                "wi.form1.l5 - wi.form1.l6",
                CITE_FORM1,
                &["wi.form1.l5", "wi.form1.l6"],
                |ctx| ctx.get_money("wi.form1.l5") - ctx.get_money("wi.form1.l6"),
            )?;

            // Deductions, Exemptions & Tax (Form 1 lines 8-12)
            money_node(
                g,
                "wi.form1.l8",
                "Wisconsin standard deduction",
                "2026 Standard Deduction Table sliding-scale formula (and dependent cap)",
                CITE_STD_DED,
                &[
                    "us.filing_status",
                    "wi.form1.l7",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.f1040.ws.std_ded_dep.earned_income",
                    "us.w2.*.box1",
                ],
                |ctx| {
                    let sd = &Params::load().standard_deduction;
                    let status = FilingStatus::from_ctx(ctx);
                    let wi_income = ctx.get_money("wi.form1.l7");
                    let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
                    let earned = dependent_earned_income(ctx);
                    compute_wi_std_deduction(sd, status, wi_income, is_dep, earned)
                },
            )?;

            money_node(
                g,
                "wi.form1.l9",
                "Income after standard deduction",
                "max(0, wi.form1.l7 - wi.form1.l8)",
                CITE_FORM1,
                &["wi.form1.l7", "wi.form1.l8"],
                |ctx| (ctx.get_money("wi.form1.l7") - ctx.get_money("wi.form1.l8")).non_negative(),
            )?;

            let ex_cite = p.exemptions.source.clone();
            money_node(
                g,
                "wi.form1.l10a",
                "Personal and dependent exemptions",
                "(personal_count + dependent_count) * $700",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "wi.dependents.count",
                    "us.dependents.total",
                    "us.dependents.count",
                ],
                |ctx| {
                    let ex = &Params::load().exemptions;
                    let status = FilingStatus::from_ctx(ctx);
                    let tp_count = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let sp_count = if status == FilingStatus::Mfj {
                        i64::from(!ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                    } else {
                        0
                    };
                    let dep_count = if !ctx.get("wi.dependents.count").is_absent() {
                        ctx.get_integer("wi.dependents.count").max(0)
                    } else if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    };
                    Money::from_cents(
                        ex.personal_and_dependent.cents() * (tp_count + sp_count + dep_count),
                    )
                },
            )?;

            money_node(
                g,
                "wi.form1.l10b",
                "Age 65 or older exemptions",
                "$250 per eligible non-dependent taxpayer/spouse age 65+",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                ],
                |ctx| {
                    let ex = &Params::load().exemptions;
                    let status = FilingStatus::from_ctx(ctx);
                    let tp_65 = !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                        && is_born_before(ctx, "us.taxpayer.dob", &ex.aged_born_before);
                    let sp_65 = status == FilingStatus::Mfj
                        && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
                        && is_born_before(ctx, "us.spouse.dob", &ex.aged_born_before);
                    let count = i64::from(tp_65) + i64::from(sp_65);
                    Money::from_cents(ex.senior_65_plus.cents() * count)
                },
            )?;

            money_node(
                g,
                "wi.form1.l10c",
                "Total exemptions",
                "wi.form1.l10a + wi.form1.l10b",
                ex_cite,
                &["wi.form1.l10a", "wi.form1.l10b"],
                |ctx| ctx.get_money("wi.form1.l10a") + ctx.get_money("wi.form1.l10b"),
            )?;

            money_node(
                g,
                "wi.form1.l11",
                "Wisconsin taxable income",
                "max(0, wi.form1.l9 - wi.form1.l10c)",
                CITE_FORM1,
                &["wi.form1.l9", "wi.form1.l10c"],
                |ctx| (ctx.get_money("wi.form1.l9") - ctx.get_money("wi.form1.l10c")).non_negative(),
            )?;

            // Form 1NPR (Nonresident & Part-Year Resident lines 1b, 30-39)
            let mut npr_wages_deps = vec![
                "wi.residency",
                "wi.nr.domicile_state",
                "wi.form1npr.wi_wages",
                "us.f1040.l1z",
                "us.f1040.l1a",
                "us.w2.*.box1",
            ];
            npr_wages_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "wi.form1npr.l1b",
                "Wisconsin wages (Form 1NPR Line 1 Col B)",
                "Override wi.form1npr.wi_wages; NR defaults $0 if IL/IN/KY/MI domicile else WI W-2 wages; PY defaults WI W-2 wages (fallback us.f1040.l1z if no W-2 state codes)",
                CITE_FORM1NPR,
                &npr_wages_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    if !ctx.get("wi.form1npr.wi_wages").is_absent() {
                        return ctx
                            .get_money("wi.form1npr.wi_wages")
                            .non_negative()
                            .round_dollars();
                    }
                    match res {
                        Residency::FullYear => Money::ZERO,
                        Residency::Nonresident => {
                            if ctx
                                .get_str("wi.nr.domicile_state")
                                .is_some_and(|dom| is_wage_reciprocal("wi", dom))
                            {
                                Money::ZERO
                            } else {
                                sum_state_w2_wages(ctx, "WI")
                                    .non_negative()
                                    .round_dollars()
                            }
                        }
                        Residency::PartYear => {
                            if has_any_w2_state_code(ctx) {
                                sum_state_w2_wages(ctx, "WI")
                                    .non_negative()
                                    .round_dollars()
                            } else if !ctx.get("us.f1040.l1z").is_absent() {
                                ctx.get_money("us.f1040.l1z")
                                    .non_negative()
                                    .round_dollars()
                            } else if !ctx.get("us.f1040.l1a").is_absent() {
                                ctx.get_money("us.f1040.l1a")
                                    .non_negative()
                                    .round_dollars()
                            } else {
                                ctx.sum_money("us.w2.*.box1")
                                    .non_negative()
                                    .round_dollars()
                            }
                        }
                    }
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l30",
                "Wisconsin income (Form 1NPR Line 30 Col B)",
                "max(0, wi.form1npr.wi_wages + wi.form1npr.wi_other_income) for PY/NR ($0 for full-year)",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "wi.form1npr.l1b",
                    "wi.form1npr.wi_other_income",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("wi.form1npr.l1b")
                        + ctx.get_money("wi.form1npr.wi_other_income").round_dollars())
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l31",
                "Federal income (Form 1NPR Line 31 Col A)",
                "max(0, wi.form1.l5) for PY/NR ($0 for full-year)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1.l5"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.form1.l5").non_negative().round_dollars()
                },
            )?;

            node(
                g,
                "wi.form1npr.l32",
                "Wisconsin ratio (Form 1NPR Line 32)",
                "1.0000 if l30 == 0 || l31 == 0; else clamp_unit(round_4(l30 / l31))",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1npr.l30", "wi.form1npr.l31"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l30 = ctx.get_money("wi.form1npr.l30");
                    let l31 = ctx.get_money("wi.form1npr.l31");
                    if l30 == Money::ZERO || l31 == Money::ZERO {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(compute_apportionment_ratio(
                        l30,
                        l31,
                        ApportionmentRatioConfig {
                            decimal_places: 4,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l33",
                "Tax computation base (Form 1NPR Line 33)",
                "$0 if l30 <= 0; else max(l30, l31)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1npr.l30", "wi.form1npr.l31"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let l30 = ctx.get_money("wi.form1npr.l30");
                    if l30 <= Money::ZERO {
                        return Money::ZERO;
                    }
                    l30.max(ctx.get_money("wi.form1npr.l31"))
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l34c",
                "Wisconsin standard deduction (Form 1NPR Line 34c)",
                "Standard deduction sliding-scale evaluated on Federal income wi.form1npr.l31",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "us.filing_status",
                    "wi.form1npr.l31",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.f1040.ws.std_ded_dep.earned_income",
                    "us.w2.*.box1",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let sd = &Params::load().standard_deduction;
                    let status = FilingStatus::from_ctx(ctx);
                    let fed_income = ctx.get_money("wi.form1npr.l31");
                    let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
                    let earned = dependent_earned_income(ctx);
                    compute_wi_std_deduction(sd, status, fed_income, is_dep, earned)
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l35",
                "Income after standard deduction (Form 1NPR Line 35)",
                "$0 if dependent && l34c * l32 > l30; else max(0, l33 - l34c)",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "wi.form1npr.l30",
                    "wi.form1npr.l32",
                    "wi.form1npr.l33",
                    "wi.form1npr.l34c",
                    "us.taxpayer.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let l30 = ctx.get_money("wi.form1npr.l30");
                    let l32 = ctx.get_rate("wi.form1npr.l32").unwrap_or(Rate::ZERO);
                    let l34c = ctx.get_money("wi.form1npr.l34c");
                    if dependent_1npr_zeroes_tax(ctx, l34c, l32, l30) {
                        return Money::ZERO;
                    }
                    (ctx.get_money("wi.form1npr.l33") - l34c).non_negative()
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l36c",
                "Exemptions (Form 1NPR Line 36c)",
                "wi.form1.l10c unprorated ($0 for full-year)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1.l10c"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.form1.l10c")
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l37",
                "Taxable income (Form 1NPR Line 37)",
                "max(0, wi.form1npr.l35 - wi.form1npr.l36c)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1npr.l35", "wi.form1npr.l36c"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("wi.form1npr.l35") - ctx.get_money("wi.form1npr.l36c"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l38",
                "Unprorated tax (Form 1NPR Line 38)",
                "compute_wi_tax(status, wi.form1npr.l37) ($0 if l30 <= 0 or dependent rule triggers)",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "us.filing_status",
                    "wi.form1npr.l30",
                    "wi.form1npr.l32",
                    "wi.form1npr.l34c",
                    "wi.form1npr.l37",
                    "us.taxpayer.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let l30 = ctx.get_money("wi.form1npr.l30");
                    let l32 = ctx.get_rate("wi.form1npr.l32").unwrap_or(Rate::ZERO);
                    let l34c = ctx.get_money("wi.form1npr.l34c");
                    if l30 <= Money::ZERO || dependent_1npr_zeroes_tax(ctx, l34c, l32, l30) {
                        return Money::ZERO;
                    }
                    let status = FilingStatus::from_ctx(ctx);
                    compute_wi_tax(Params::load(), status, ctx.get_money("wi.form1npr.l37"))
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l39",
                "Prorated Wisconsin tax (Form 1NPR Line 39)",
                "round_dollars(wi.form1npr.l38 * wi.form1npr.l32) ($0 for full-year)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1npr.l38", "wi.form1npr.l32"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let l32 = ctx.get_rate("wi.form1npr.l32").unwrap_or(Rate::ZERO);
                    ctx.get_money("wi.form1npr.l38")
                        .mul_rate_dollars(l32)
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "wi.form1.l12",
                "Wisconsin tax",
                "Full-year: 2026 Tax Table/Worksheet on wi.form1.l11; PY/NR: wi.form1npr.l39",
                CITE_TAX,
                &[
                    "wi.residency",
                    "us.filing_status",
                    "wi.form1.l11",
                    "wi.form1npr.l39",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("wi.form1npr.l39")
                    } else {
                        let status = FilingStatus::from_ctx(ctx);
                        let ti = ctx.get_money("wi.form1.l11");
                        compute_wi_tax(Params::load(), status, ti)
                    }
                },
            )?;

            // Credits, Payments & Refund (Form 1 lines 13-46, Schedule 2 — shifted for Line 15 Stillborn)
            for (line, label, input) in [
                ("l13", "Itemized deduction credit", "wi.form1.l13.input"),
                ("l14", "Child and dependent care credit (Schedule WI-2441)", "wi.form1.l14.input"),
                ("l15", "Stillborn child credit", "wi.form1.l15.input"),
                ("l16", "Blind worker credit", "wi.form1.l16.input"),
            ] {
                let inp = input.to_string();
                money_node(
                    g,
                    format!("wi.form1.{line}"),
                    label,
                    "$0 in Tier 1 (Unsupported if claimed)",
                    CITE_FORM1,
                    &[input],
                    move |ctx| {
                        let _ = ctx.get_money(&inp);
                        Money::ZERO
                    },
                )?;
            }

            money_node(
                g,
                "wi.form1.l17a",
                "Renter's school property tax credit",
                "$0 if wi.schsb.l16 > 0; else min(max_credit, $100-bucket rent credit)",
                CITE_SPTC,
                &[
                    "wi.schsb.l16",
                    "us.filing_status",
                    "us.taxpayer.marital_status_dec31",
                    "wi.rent_paid_heat_included",
                    "wi.rent_paid_heat_not_included",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO {
                        return Money::ZERO;
                    }
                    let sp = &Params::load().school_property_tax_credit;
                    let max_c = sptc_max_credit(ctx, sp);
                    let c_incl = renter_sptc_component(
                        ctx.get_money("wi.rent_paid_heat_included").non_negative(),
                        sp.rent_heat_included_pct,
                        sp.rate,
                    );
                    let c_not_incl = renter_sptc_component(
                        ctx.get_money("wi.rent_paid_heat_not_included")
                            .non_negative(),
                        sp.rent_heat_not_included_pct,
                        sp.rate,
                    );
                    (c_incl + c_not_incl).min(max_c)
                },
            )?;

            money_node(
                g,
                "wi.form1.l17b",
                "Homeowner's school property tax credit",
                "$0 if wi.schsb.l16 > 0; else min(max_credit - l17a, $25-bucket property tax credit)",
                CITE_SPTC,
                &[
                    "wi.schsb.l16",
                    "wi.form1.l17a",
                    "us.filing_status",
                    "us.taxpayer.marital_status_dec31",
                    "wi.property_taxes_paid",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO {
                        return Money::ZERO;
                    }
                    let sp = &Params::load().school_property_tax_credit;
                    let max_c = sptc_max_credit(ctx, sp);
                    let remaining = (max_c - ctx.get_money("wi.form1.l17a")).non_negative();
                    let raw = homeowner_sptc_component(
                        ctx.get_money("wi.property_taxes_paid").non_negative(),
                        sp.rate,
                    );
                    raw.min(remaining)
                },
            )?;

            money_node(
                g,
                "wi.form1.l18",
                "Working families tax credit",
                "$0 (no credit allowable per Form 1 Instructions)",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "wi.form1.l19",
                "Married couple credit (Schedule 2)",
                "$0 if wi.schsb.l16 > 0 or not MFJ; else round(min(tp_earned, sp_earned, $16,000) * 3%)",
                CITE_MCC,
                &[
                    "wi.schsb.l16",
                    "us.filing_status",
                    "us.w2.*.box1",
                    "us.w2.*.owner",
                    "us.schse.taxpayer.l3",
                    "us.schse.taxpayer.l13",
                    "us.schse.spouse.l3",
                    "us.schse.spouse.l13",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO
                        || FilingStatus::from_ctx(ctx) != FilingStatus::Mfj
                    {
                        return Money::ZERO;
                    }
                    let tp_se = (ctx.get_money("us.schse.taxpayer.l3")
                        - ctx.get_money("us.schse.taxpayer.l13"))
                    .non_negative();
                    let sp_se = (ctx.get_money("us.schse.spouse.l3")
                        - ctx.get_money("us.schse.spouse.l13"))
                    .non_negative();
                    let tp_earned = spouse_w2_wages(ctx, "taxpayer") + tp_se;
                    let sp_earned = spouse_w2_wages(ctx, "spouse") + sp_se;

                    let mcc = &Params::load().married_couple_credit;
                    let qualified = tp_earned
                        .min(sp_earned)
                        .min(mcc.max_qualified_earned_income);
                    qualified.mul_rate_dollars(mcc.rate).min(mcc.max_credit)
                },
            )?;

            money_node(
                g,
                "wi.form1.l20",
                "Nonrefundable credits from Schedule CR",
                "$0 in Tier 1 (Unsupported if claimed)",
                CITE_FORM1,
                &["wi.form1.l20.input"],
                |ctx| {
                    let _ = ctx.get_money("wi.form1.l20.input");
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l44c",
                "Prorated school property tax credit (Form 1NPR Line 44c)",
                "$0 if full-year or wi.schsb.l16 > 0; else round_dollars((l17a + l17b) * l32)",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "wi.schsb.l16",
                    "wi.form1.l17a",
                    "wi.form1.l17b",
                    "wi.form1npr.l32",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr()
                        || ctx.get_money("wi.schsb.l16") > Money::ZERO
                    {
                        return Money::ZERO;
                    }
                    let l32 = ctx.get_rate("wi.form1npr.l32").unwrap_or(Rate::ZERO);
                    (ctx.get_money("wi.form1.l17a") + ctx.get_money("wi.form1.l17b"))
                        .mul_rate_dollars(l32)
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l45",
                "Form 1NPR Lines 40-44c credits subtotal",
                "l13 + l14 + l15 + l16 + l44c for PY/NR ($0 for full-year or wi.schsb.l16 > 0)",
                CITE_FORM1NPR,
                &[
                    "wi.residency",
                    "wi.schsb.l16",
                    "wi.form1.l13",
                    "wi.form1.l14",
                    "wi.form1.l15",
                    "wi.form1.l16",
                    "wi.form1npr.l44c",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr()
                        || ctx.get_money("wi.schsb.l16") > Money::ZERO
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.form1.l13")
                        + ctx.get_money("wi.form1.l14")
                        + ctx.get_money("wi.form1.l15")
                        + ctx.get_money("wi.form1.l16")
                        + ctx.get_money("wi.form1npr.l44c")
                },
            )?;

            money_node(
                g,
                "wi.form1npr.l46",
                "Form 1NPR Line 46 tax after lines 40-44c credits",
                "max(0, wi.form1npr.l39 - wi.form1npr.l45)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1npr.l39", "wi.form1npr.l45"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("wi.form1npr.l39") - ctx.get_money("wi.form1npr.l45"))
                        .non_negative()
                },
            )?;

            // Schedule OS (Credit for Net Tax Paid to Another State)
            let schos_elig_deps: &[&str] = &[
                "wi.residency",
                "wi.other_state_credit_claimed",
                "wi.ostc.other_state",
                "wi.ostc.non_wage_income",
                "wi.ostc.is_local_or_territory",
                "wi.schsb.l16",
            ];
            let mut schos_l19_deps = schos_elig_deps.to_vec();
            schos_l19_deps.push("wi.ostc.qualifying_income");
            money_node(
                g,
                "wi.schos.l19",
                "Income taxable to both Wisconsin and other state (Sch OS Line 19)",
                "max(0, wi.ostc.qualifying_income) when claimed and eligible",
                CITE_SCHOS,
                &schos_l19_deps,
                |ctx| {
                    if !ctx.get_bool("wi.other_state_credit_claimed")
                        || SchOsEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let mut schos_l20_deps = schos_elig_deps.to_vec();
            schos_l20_deps.extend_from_slice(&["wi.ostc.other_state_total_income", "wi.schos.l19"]);
            money_node(
                g,
                "wi.schos.l20",
                "Total income taxed by other state (Sch OS Line 20)",
                "wi.ostc.other_state_total_income if > 0; else wi.schos.l19",
                CITE_SCHOS,
                &schos_l20_deps,
                |ctx| {
                    if !ctx.get_bool("wi.other_state_credit_claimed")
                        || SchOsEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    let total = ctx
                        .get_money("wi.ostc.other_state_total_income")
                        .non_negative()
                        .round_dollars();
                    if total > Money::ZERO {
                        total
                    } else {
                        ctx.get_money("wi.schos.l19")
                    }
                },
            )?;

            node(
                g,
                "wi.schos.l21",
                "Other-state share decimal (Sch OS Line 21)",
                "clamp_unit(round_4(wi.schos.l19 / wi.schos.l20))",
                CITE_SCHOS,
                &["wi.schos.l19", "wi.schos.l20"],
                |ctx| {
                    Value::Rate(compute_apportionment_ratio(
                        ctx.get_money("wi.schos.l19"),
                        ctx.get_money("wi.schos.l20"),
                        ApportionmentRatioConfig {
                            decimal_places: 4,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            let mut schos_l22_deps = schos_elig_deps.to_vec();
            schos_l22_deps.push("wi.ostc.tax_paid");
            money_node(
                g,
                "wi.schos.l22",
                "Net tax paid to other state (Sch OS Line 22)",
                "max(0, wi.ostc.tax_paid) when claimed and eligible",
                CITE_SCHOS,
                &schos_l22_deps,
                |ctx| {
                    if !ctx.get_bool("wi.other_state_credit_claimed")
                        || SchOsEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "wi.schos.l23",
                "Attributable other-state net tax (Sch OS Line 23)",
                "round_dollars(wi.schos.l22 * wi.schos.l21)",
                CITE_SCHOS,
                &["wi.schos.l22", "wi.schos.l21"],
                |ctx| {
                    let l21 = ctx.get_rate("wi.schos.l21").unwrap_or(Rate::ZERO);
                    ctx.get_money("wi.schos.l22")
                        .mul_rate_dollars(l21)
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "wi.schos.l30",
                "Income taxable to both Wisconsin and other state (Sch OS Line 30)",
                "wi.schos.l19",
                CITE_SCHOS,
                &["wi.schos.l19"],
                |ctx| ctx.get_money("wi.schos.l19"),
            )?;

            money_node(
                g,
                "wi.schos.l31",
                "Wisconsin income (Sch OS Line 31)",
                "Full-year: wi.form1.l7; Part-year: wi.form1npr.l30; Nonresident: $0",
                CITE_SCHOS,
                &["wi.residency", "wi.form1.l7", "wi.form1npr.l30"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("wi.form1.l7").non_negative(),
                    Residency::PartYear => ctx.get_money("wi.form1npr.l30").non_negative(),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            node(
                g,
                "wi.schos.l32",
                "Wisconsin share decimal (Sch OS Line 32)",
                "clamp_unit(round_4(wi.schos.l30 / wi.schos.l31))",
                CITE_SCHOS,
                &["wi.schos.l30", "wi.schos.l31"],
                |ctx| {
                    Value::Rate(compute_apportionment_ratio(
                        ctx.get_money("wi.schos.l30"),
                        ctx.get_money("wi.schos.l31"),
                        ApportionmentRatioConfig {
                            decimal_places: 4,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "wi.schos.l33",
                "Wisconsin net tax before Schedule OS (Sch OS Line 33)",
                "Full-year: max(0, form1.l12 - sum(l13..l20)); PY/NR: max(0, l46 - (l47 + l48 + l49))",
                CITE_SCHOS,
                &[
                    "wi.residency",
                    "wi.form1.l12",
                    "wi.form1.l13",
                    "wi.form1.l14",
                    "wi.form1.l15",
                    "wi.form1.l16",
                    "wi.form1.l17a",
                    "wi.form1.l17b",
                    "wi.form1.l18",
                    "wi.form1.l19",
                    "wi.form1.l20",
                    "wi.form1npr.l46",
                ],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => {
                        let credits_before_os = ctx.get_money("wi.form1.l13")
                            + ctx.get_money("wi.form1.l14")
                            + ctx.get_money("wi.form1.l15")
                            + ctx.get_money("wi.form1.l16")
                            + ctx.get_money("wi.form1.l17a")
                            + ctx.get_money("wi.form1.l17b")
                            + ctx.get_money("wi.form1.l18")
                            + ctx.get_money("wi.form1.l19")
                            + ctx.get_money("wi.form1.l20");
                        (ctx.get_money("wi.form1.l12") - credits_before_os).non_negative()
                    }
                    Residency::PartYear | Residency::Nonresident => {
                        let l46 = ctx.get_money("wi.form1npr.l46");
                        let later_credits = ctx.get_money("wi.form1.l18")
                            + ctx.get_money("wi.form1.l19")
                            + ctx.get_money("wi.form1.l20");
                        (l46 - later_credits).non_negative()
                    }
                },
            )?;

            money_node(
                g,
                "wi.schos.l34",
                "Wisconsin proportional tax limit (Sch OS Line 34)",
                "round_dollars(wi.schos.l33 * wi.schos.l32) ($0 / skipped for MN, IA, IL, MI)",
                CITE_SCHOS,
                &[
                    "wi.other_state_credit_claimed",
                    "wi.ostc.other_state",
                    "wi.schos.l33",
                    "wi.schos.l32",
                ],
                |ctx| {
                    if !ctx.get_bool("wi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let other_state = ctx.get_str("wi.ostc.other_state").unwrap_or("");
                    if is_wi_uncapped_ostc_state(other_state) {
                        return Money::ZERO;
                    }
                    let l32 = ctx.get_rate("wi.schos.l32").unwrap_or(Rate::ZERO);
                    ctx.get_money("wi.schos.l33")
                        .mul_rate_dollars(l32)
                        .non_negative()
                },
            )?;

            let mut schos_l38_deps = schos_elig_deps.to_vec();
            schos_l38_deps.extend_from_slice(&["wi.schos.l23", "wi.schos.l33", "wi.schos.l34"]);
            money_node(
                g,
                "wi.schos.l38",
                "Allowable Schedule OS credit before total tax cap (Sch OS Line 38)",
                "MN/IA/IL/MI: min(l23, l33); other states: min(l23, l34, l33); $0 with Error if nonresident, Act 15 l16 > 0, local/PR/territory, or IL/IN/KY/MI wages",
                CITE_SCHOS,
                &schos_l38_deps,
                |ctx| {
                    if !ctx.get_bool("wi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = SchOsEligibility::from_ctx(ctx);
                    if elig.nonresident {
                        ctx.emit_error(
                            "Wisconsin Schedule OS (Credit for Net Tax Paid to Another State) is only available to full-year and part-year Wisconsin residents, not nonresidents",
                            vec![
                                "wi.other_state_credit_claimed".into(),
                                "wi.residency".into(),
                            ],
                            Some(CITE_SCHOS.into()),
                        );
                    }
                    if elig.act15_restricted {
                        ctx.emit_error(
                            "2025 Wis. Act 15 age 67+ retirement income subtraction (Schedule SB Line 16) prohibits claiming Schedule OS credit on Form 1 Line 21 / Form 1NPR Line 50",
                            vec![
                                "wi.other_state_credit_claimed".into(),
                                "wi.schsb.l16".into(),
                            ],
                            Some(CITE_ACT15_RET.into()),
                        );
                    }
                    if elig.local_or_territory_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["wi.other_state_credit_claimed".into()];
                        if elig.local_or_territory_flag {
                            ids.push("wi.ostc.is_local_or_territory".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("wi.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Wisconsin Schedule OS applies only to net income taxes paid to another U.S. state or D.C., not local, municipal, Puerto Rico, or U.S. territory taxes",
                            ids,
                            Some(CITE_SCHOS.into()),
                        );
                    }
                    if elig.reciprocal_wage {
                        ctx.emit_error(
                            format!(
                                "Wisconsin has wage reciprocity with {}; Schedule OS credit is disallowed for wages unless wi.ostc.non_wage_income is true",
                                elig.other_state
                            ),
                            vec![
                                "wi.ostc.other_state".into(),
                                "wi.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_SCHOS.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    let l23 = ctx.get_money("wi.schos.l23");
                    let l33 = ctx.get_money("wi.schos.l33");
                    if is_wi_uncapped_ostc_state(&elig.other_state) {
                        l23.min(l33).non_negative()
                    } else {
                        l23.min(ctx.get_money("wi.schos.l34"))
                            .min(l33)
                            .non_negative()
                    }
                },
            )?;

            money_node(
                g,
                "wi.schos.l41",
                "Allowable credit for net tax paid to another state (Sch OS Line 41)",
                "wi.schos.l38",
                CITE_SCHOS,
                &["wi.schos.l38"],
                |ctx| ctx.get_money("wi.schos.l38"),
            )?;

            money_node(
                g,
                "wi.form1npr.l50",
                "Credit for net tax paid to another state (Form 1NPR Line 50)",
                "wi.schos.l41 for PY/NR ($0 for full-year)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.schos.l41"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.schos.l41")
                },
            )?;

            money_node(
                g,
                "wi.form1.l21",
                "Credit for net tax paid to another state (Schedule OS)",
                "wi.schos.l41",
                CITE_SCHOS,
                &["wi.schos.l41"],
                |ctx| ctx.get_money("wi.schos.l41"),
            )?;

            money_node(
                g,
                "wi.form1.l22",
                "Total nonrefundable credits",
                "0 if wi.schsb.l16 > 0; else SPTC (l17a + l17b or 1NPR l44c) + l19 + l21",
                CITE_FORM1,
                &[
                    "wi.residency",
                    "wi.schsb.l16",
                    "wi.form1.l17a",
                    "wi.form1.l17b",
                    "wi.form1.l19",
                    "wi.form1.l21",
                    "wi.form1npr.l44c",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO {
                        return Money::ZERO;
                    }
                    let sptc = if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("wi.form1npr.l44c")
                    } else {
                        ctx.get_money("wi.form1.l17a") + ctx.get_money("wi.form1.l17b")
                    };
                    sptc + ctx.get_money("wi.form1.l19") + ctx.get_money("wi.form1.l21")
                },
            )?;

            money_node(
                g,
                "wi.form1.l23",
                "Net Wisconsin tax",
                "max(0, wi.form1.l12 - wi.form1.l22)",
                CITE_FORM1,
                &["wi.form1.l12", "wi.form1.l22"],
                |ctx| (ctx.get_money("wi.form1.l12") - ctx.get_money("wi.form1.l22")).non_negative(),
            )?;

            money_node(
                g,
                "wi.form1npr.l52",
                "Net Wisconsin tax (Form 1NPR Line 52)",
                "wi.form1.l23 for PY/NR ($0 for full-year)",
                CITE_FORM1NPR,
                &["wi.residency", "wi.form1.l23"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.form1.l23")
                },
            )?;

            for (line, label, input) in [
                ("l26", "Penalties on retirement plans / IRAs", "wi.form1.l26.input"),
                ("l27", "Economic development surcharge / other penalties", "wi.form1.l27.input"),
            ] {
                let inp = input.to_string();
                money_node(
                    g,
                    format!("wi.form1.{line}"),
                    label,
                    "$0 in Tier 1 (Unsupported if claimed)",
                    CITE_FORM1,
                    &[input],
                    move |ctx| {
                        let _ = ctx.get_money(&inp);
                        Money::ZERO
                    },
                )?;
            }

            money_node(
                g,
                "wi.form1.l28",
                "Total tax and additions",
                "wi.form1.l23 + wi.sales_use_tax_due",
                CITE_FORM1,
                &["wi.form1.l23", "wi.sales_use_tax_due"],
                |ctx| {
                    ctx.get_money("wi.form1.l23")
                        + ctx
                            .get_money("wi.sales_use_tax_due")
                            .non_negative()
                            .round_dollars()
                },
            )?;

            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "wi.form1.l29",
                "Wisconsin income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G Wisconsin state withholding",
                CITE_FORM1,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "WI") + sum_state_1099_withholding(ctx, "WI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "wi.form1.l30",
                "2026 estimated tax payments and 2025 refund applied",
                "wi.estimated_payments",
                CITE_FORM1,
                &["wi.estimated_payments"],
                |ctx| {
                    ctx.get_money("wi.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "wi.form1.l31",
                "Wisconsin earned income credit",
                "$0 if PY/NR, wi.schsb.l16 > 0, MFS, or 0 children; else round(us.f1040.l27a * 4%/11%/34%)",
                CITE_EIC,
                &[
                    "wi.residency",
                    "wi.schsb.l16",
                    "us.filing_status",
                    "us.eic.opt_out",
                    "us.eic.n_children",
                    "us.f1040.l27a",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr()
                        || ctx.get_money("wi.schsb.l16") > Money::ZERO
                        || FilingStatus::from_ctx(ctx) == FilingStatus::Mfs
                        || ctx.get_bool("us.eic.opt_out")
                    {
                        return Money::ZERO;
                    }
                    let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
                    if fed_eic.is_zero() {
                        return Money::ZERO;
                    }
                    let eic_p = &Params::load().earned_income_credit;
                    let rate = match ctx.get_integer("us.eic.n_children") {
                        n if n <= 0 => return Money::ZERO,
                        1 => eic_p.one_child_rate,
                        2 => eic_p.two_children_rate,
                        _ => eic_p.three_or_more_rate,
                    };
                    fed_eic.mul_rate_dollars(rate)
                },
            )?;

            for (line, label, input) in [
                ("l32", "Farmland preservation credit", "wi.form1.l32.input"),
                ("l33", "Repayment credit", "wi.form1.l33.input"),
                ("l34", "Homestead credit (Schedule H)", "wi.form1.l34.input"),
                ("l35", "Veterans and surviving spouses property tax credit", "wi.form1.l35.input"),
                ("l36", "Refundable credits from Schedule CR", "wi.form1.l36.input"),
            ] {
                let inp = input.to_string();
                money_node(
                    g,
                    format!("wi.form1.{line}"),
                    label,
                    "$0 in Tier 1 (Unsupported if claimed)",
                    CITE_FORM1,
                    &[input],
                    move |ctx| {
                        let _ = ctx.get_money(&inp);
                        Money::ZERO
                    },
                )?;
            }

            money_node(
                g,
                "wi.form1.l38",
                "Total payments and refundable credits",
                "wi.form1.l29 + wi.form1.l30 + wi.form1.l31",
                CITE_FORM1,
                &["wi.form1.l29", "wi.form1.l30", "wi.form1.l31"],
                |ctx| {
                    ctx.get_money("wi.form1.l29")
                        + ctx.get_money("wi.form1.l30")
                        + ctx.get_money("wi.form1.l31")
                },
            )?;

            money_node(
                g,
                "wi.form1.l41",
                "Amount you overpaid",
                "max(0, wi.form1.l38 - wi.form1.l28)",
                CITE_FORM1,
                &["wi.form1.l38", "wi.form1.l28"],
                |ctx| (ctx.get_money("wi.form1.l38") - ctx.get_money("wi.form1.l28")).non_negative(),
            )?;

            money_node(
                g,
                "wi.form1.l44",
                "Amount you owe",
                "max(0, wi.form1.l28 - wi.form1.l38)",
                CITE_FORM1,
                &["wi.form1.l28", "wi.form1.l38"],
                |ctx| (ctx.get_money("wi.form1.l28") - ctx.get_money("wi.form1.l38")).non_negative(),
            )?;

            // Printed form checkboxes, counts, Schedule 2, and settlement lines
            for (id, label, target) in [
                ("wi.form1.l0.filing.single", "Filing status: Single", FilingStatus::Single),
                ("wi.form1.l0.filing.mfj", "Filing status: Married filing joint return", FilingStatus::Mfj),
                ("wi.form1.l0.filing.mfs", "Filing status: Married filing separate return", FilingStatus::Mfs),
            ] {
                node(
                    g,
                    id,
                    label,
                    "true if us.filing_status matches",
                    CITE_FORM1,
                    &["us.filing_status"],
                    move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == target),
                )?;
            }
            node(
                g,
                "wi.form1.l0.filing.hoh_not_married",
                "Filing status: Head of household, not married",
                "(HOH or QSS) && marital_status_dec31 != married",
                CITE_FORM1,
                &["us.filing_status", "us.taxpayer.marital_status_dec31"],
                |ctx| {
                    let s = FilingStatus::from_ctx(ctx);
                    let married = ctx.get_str("us.taxpayer.marital_status_dec31") == Some("married");
                    Value::Bool(
                        s == FilingStatus::Qss || (s == FilingStatus::Hoh && !married),
                    )
                },
            )?;
            node(
                g,
                "wi.form1.l0.filing.hoh_married",
                "Filing status: Head of household, married",
                "HOH && marital_status_dec31 == married",
                CITE_FORM1,
                &["us.filing_status", "us.taxpayer.marital_status_dec31"],
                |ctx| {
                    Value::Bool(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Hoh
                            && ctx.get_str("us.taxpayer.marital_status_dec31") == Some("married"),
                    )
                },
            )?;

            money_node(
                g,
                "wi.form1.l3.wages",
                "Form W-2 wages included in line 3",
                "us.f1040.l1a if present, else sum(us.w2.*.box1)",
                CITE_FORM1,
                &["us.f1040.l1a", "us.w2.*.box1"],
                |ctx| {
                    if !ctx.get("us.f1040.l1a").is_absent() {
                        ctx.get_money("us.f1040.l1a").non_negative().round_dollars()
                    } else {
                        ctx.query("us.w2.*.box1")
                            .into_iter()
                            .map(|(_, v)| v.as_money().unwrap_or(Money::ZERO))
                            .sum::<Money>()
                            .non_negative()
                            .round_dollars()
                    }
                },
            )?;

            node(
                g,
                "wi.form1.l8.claimed_as_dependent",
                "Line 8a dependent checkbox",
                "us.taxpayer.can_be_claimed_as_dependent",
                CITE_STD_DED,
                &["us.taxpayer.can_be_claimed_as_dependent"],
                |ctx| Value::Bool(ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
            )?;

            node(
                g,
                "wi.form1.l10a.count",
                "Number of personal and dependent exemptions",
                "tp + sp (if MFJ) + dependents",
                CITE_FORM1,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "wi.dependents.count",
                    "us.dependents.total",
                    "us.dependents.count",
                ],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let sp = if status == FilingStatus::Mfj {
                        i64::from(!ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                    } else {
                        0
                    };
                    let deps = if !ctx.get("wi.dependents.count").is_absent() {
                        ctx.get_integer("wi.dependents.count").max(0)
                    } else if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    };
                    Value::Integer(tp + sp + deps)
                },
            )?;
            node(
                g,
                "wi.form1.l10b.you",
                "Line 10b Age 65 or older: You",
                "!dependent && born before 1962-01-02",
                CITE_FORM1,
                &["us.taxpayer.can_be_claimed_as_dependent", "us.taxpayer.dob"],
                |ctx| {
                    let ex = &Params::load().exemptions;
                    Value::Bool(
                        !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                            && is_born_before(ctx, "us.taxpayer.dob", &ex.aged_born_before),
                    )
                },
            )?;
            node(
                g,
                "wi.form1.l10b.spouse",
                "Line 10b Age 65 or older: Spouse",
                "MFJ && !dependent && spouse born before 1962-01-02",
                CITE_FORM1,
                &[
                    "us.filing_status",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.spouse.dob",
                ],
                |ctx| {
                    let ex = &Params::load().exemptions;
                    Value::Bool(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
                            && is_born_before(ctx, "us.spouse.dob", &ex.aged_born_before),
                    )
                },
            )?;
            node(
                g,
                "wi.form1.l10b.count",
                "Line 10b age 65+ exemption count",
                "(you ? 1 : 0) + (spouse ? 1 : 0)",
                CITE_FORM1,
                &["wi.form1.l10b.you", "wi.form1.l10b.spouse"],
                |ctx| {
                    Value::Integer(
                        i64::from(ctx.get_bool("wi.form1.l10b.you"))
                            + i64::from(ctx.get_bool("wi.form1.l10b.spouse")),
                    )
                },
            )?;

            money_node(
                g,
                "wi.form1.l17a.rent_heat_included",
                "Rent paid with heat included",
                "wi.rent_paid_heat_included",
                CITE_SPTC,
                &["wi.rent_paid_heat_included"],
                |ctx| {
                    ctx.get_money("wi.rent_paid_heat_included")
                        .non_negative()
                        .round_dollars()
                },
            )?;
            money_node(
                g,
                "wi.form1.l17a.rent_heat_not_included",
                "Rent paid without heat included",
                "wi.rent_paid_heat_not_included",
                CITE_SPTC,
                &["wi.rent_paid_heat_not_included"],
                |ctx| {
                    ctx.get_money("wi.rent_paid_heat_not_included")
                        .non_negative()
                        .round_dollars()
                },
            )?;
            money_node(
                g,
                "wi.form1.l17b.property_taxes",
                "Property taxes paid on home",
                "wi.property_taxes_paid",
                CITE_SPTC,
                &["wi.property_taxes_paid"],
                |ctx| {
                    ctx.get_money("wi.property_taxes_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Schedule 2 (Page 4) lines
            let sch2_deps: &[&str] = &[
                "wi.schsb.l16",
                "us.filing_status",
                "us.w2.*.box1",
                "us.w2.*.owner",
                "us.schse.taxpayer.l3",
                "us.schse.taxpayer.l13",
                "us.schse.spouse.l3",
                "us.schse.spouse.l13",
            ];
            for (id, label, owner, kind) in [
                ("wi.form1.l19.sch2_l1_a", "Sch 2 Line 1 Col A: Taxpayer taxable wages", "taxpayer", 1),
                ("wi.form1.l19.sch2_l1_b", "Sch 2 Line 1 Col B: Spouse taxable wages", "spouse", 1),
                ("wi.form1.l19.sch2_l2_a", "Sch 2 Line 2 Col A: Taxpayer net SE profit", "taxpayer", 2),
                ("wi.form1.l19.sch2_l2_b", "Sch 2 Line 2 Col B: Spouse net SE profit", "spouse", 2),
                ("wi.form1.l19.sch2_l3_a", "Sch 2 Line 3 Col A: Taxpayer earned income", "taxpayer", 3),
                ("wi.form1.l19.sch2_l3_b", "Sch 2 Line 3 Col B: Spouse earned income", "spouse", 3),
                ("wi.form1.l19.sch2_l4_a", "Sch 2 Line 4 Col A: Taxpayer adjustments", "taxpayer", 4),
                ("wi.form1.l19.sch2_l4_b", "Sch 2 Line 4 Col B: Spouse adjustments", "spouse", 4),
                ("wi.form1.l19.sch2_l5_a", "Sch 2 Line 5 Col A: Taxpayer qualified earned income", "taxpayer", 5),
                ("wi.form1.l19.sch2_l5_b", "Sch 2 Line 5 Col B: Spouse qualified earned income", "spouse", 5),
            ] {
                money_node(
                    g,
                    id,
                    label,
                    "Schedule 2 worksheet line",
                    CITE_MCC,
                    sch2_deps,
                    move |ctx| {
                        if ctx.get_money("wi.schsb.l16") > Money::ZERO
                            || FilingStatus::from_ctx(ctx) != FilingStatus::Mfj
                        {
                            return Money::ZERO;
                        }
                        let wages = spouse_w2_wages(ctx, owner).round_dollars();
                        let se = ctx
                            .get_money(&format!("us.schse.{owner}.l3"))
                            .round_dollars();
                        let adj = ctx
                            .get_money(&format!("us.schse.{owner}.l13"))
                            .non_negative()
                            .round_dollars();
                        match kind {
                            1 => wages,
                            2 => se,
                            3 => wages + se,
                            4 => adj,
                            _ => (wages + se - adj).non_negative(),
                        }
                    },
                )?;
            }
            money_node(
                g,
                "wi.form1.l19.sch2_l6",
                "Sch 2 Line 6: Smaller of Col A or B, capped at $16,000",
                "min(sch2_l5_a, sch2_l5_b, $16,000)",
                CITE_MCC,
                &["wi.form1.l19.sch2_l5_a", "wi.form1.l19.sch2_l5_b"],
                |ctx| {
                    let cap = Params::load().married_couple_credit.max_qualified_earned_income;
                    ctx.get_money("wi.form1.l19.sch2_l5_a")
                        .min(ctx.get_money("wi.form1.l19.sch2_l5_b"))
                        .min(cap)
                },
            )?;
            money_node(
                g,
                "wi.form1.l19.sch2_l8",
                "Sch 2 Line 8: Married couple credit",
                "wi.form1.l19",
                CITE_MCC,
                &["wi.form1.l19"],
                |ctx| ctx.get_money("wi.form1.l19"),
            )?;

            money_node(
                g,
                "wi.form1.l24",
                "Sales and use tax due",
                "wi.sales_use_tax_due",
                CITE_FORM1,
                &["wi.sales_use_tax_due"],
                |ctx| {
                    ctx.get_money("wi.sales_use_tax_due")
                        .non_negative()
                        .round_dollars()
                },
            )?;
            node(
                g,
                "wi.form1.l24.no_use_tax",
                "Line 24 checkbox: no sales or use tax due",
                "wi.form1.l24 == 0",
                CITE_FORM1,
                &["wi.form1.l24"],
                |ctx| Value::Bool(ctx.get_money("wi.form1.l24").is_zero()),
            )?;
            money_node(
                g,
                "wi.form1.l25",
                "Donations (Schedule 3 Part I)",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l25.sch3",
                "Schedule 3 total donations",
                "wi.form1.l25",
                CITE_FORM1,
                &["wi.form1.l25"],
                |ctx| ctx.get_money("wi.form1.l25"),
            )?;

            node(
                g,
                "wi.form1.l31.n_children",
                "Line 31 qualifying children count",
                "min(3, us.eic.n_children) if wi.form1.l31 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l31", "us.eic.n_children"],
                |ctx| {
                    if ctx.get_money("wi.form1.l31") <= Money::ZERO {
                        return Value::Text(String::new());
                    }
                    let n = ctx.get_integer("us.eic.n_children").clamp(1, 3);
                    Value::Text(n.to_string())
                },
            )?;
            node(
                g,
                "wi.form1.l31.fed_eic",
                "Line 31 federal EIC amount",
                "round(us.f1040.l27a) if wi.form1.l31 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l31", "us.f1040.l27a"],
                |ctx| {
                    if ctx.get_money("wi.form1.l31") <= Money::ZERO {
                        return Value::Text(String::new());
                    }
                    let d = ctx
                        .get_money("us.f1040.l27a")
                        .non_negative()
                        .round_dollars()
                        .whole_dollars()
                        .unwrap_or(0);
                    Value::Text(d.to_string())
                },
            )?;
            node(
                g,
                "wi.form1.l31.rate_pct",
                "Line 31 Wisconsin EIC percentage",
                "4 / 11 / 34 based on qualifying children if wi.form1.l31 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l31", "us.eic.n_children"],
                |ctx| {
                    if ctx.get_money("wi.form1.l31") <= Money::ZERO {
                        return Value::Text(String::new());
                    }
                    let pct = match ctx.get_integer("us.eic.n_children") {
                        1 => "4",
                        2 => "11",
                        _ => "34",
                    };
                    Value::Text(pct.to_string())
                },
            )?;

            money_node(
                g,
                "wi.form1.l40",
                "Net payments (line 38 minus line 39)",
                "wi.form1.l38",
                CITE_FORM1,
                &["wi.form1.l38"],
                |ctx| ctx.get_money("wi.form1.l38"),
            )?;
            money_node(
                g,
                "wi.form1.l42",
                "Amount of line 41 refunded to you",
                "wi.form1.l41",
                CITE_FORM1,
                &["wi.form1.l41"],
                |ctx| ctx.get_money("wi.form1.l41"),
            )?;
            money_node(
                g,
                "wi.form1.l43",
                "Amount of line 41 applied to 2027 estimated tax",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l45",
                "Underpayment interest (Schedule U)",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l46",
                "Amount you owe",
                "wi.form1.l44 + wi.form1.l45",
                CITE_FORM1,
                &["wi.form1.l44", "wi.form1.l45"],
                |ctx| ctx.get_money("wi.form1.l44") + ctx.get_money("wi.form1.l45"),
            )?;

            // Summary adapter lines
            money_node(
                g,
                "wi.summary.agi",
                "Wisconsin income (Form 1 line 7 / Form 1NPR line 30)",
                "wi.form1npr.l30 for PY/NR; wi.form1.l7 for full-year",
                CITE_FORM1,
                &["wi.residency", "wi.form1.l7", "wi.form1npr.l30"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("wi.form1npr.l30")
                    } else {
                        ctx.get_money("wi.form1.l7")
                    }
                },
            )?;

            money_node(
                g,
                "wi.summary.taxable_income",
                "Wisconsin taxable income",
                "wi.form1npr.l37 for PY/NR; wi.form1.l11 for full-year",
                CITE_FORM1,
                &["wi.residency", "wi.form1.l11", "wi.form1npr.l37"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("wi.form1npr.l37")
                    } else {
                        ctx.get_money("wi.form1.l11")
                    }
                },
            )?;

            money_node(
                g,
                "wi.summary.total_tax",
                "Wisconsin net tax and additions",
                "wi.form1.l28",
                CITE_FORM1,
                &["wi.form1.l28"],
                |ctx| ctx.get_money("wi.form1.l28"),
            )?;

            money_node(
                g,
                "wi.summary.refund_or_owed",
                "Wisconsin refund (+) or amount owed (-)",
                "wi.form1.l38 - wi.form1.l28",
                CITE_FORM1,
                &["wi.form1.l38", "wi.form1.l28"],
                |ctx| ctx.get_money("wi.form1.l38") - ctx.get_money("wi.form1.l28"),
            )?;

            // Scope gate
            node(
                g,
                "wi.scope",
                "Wisconsin Tier 2 scope validation",
                "Validates supported residency values, joint mixed-residency, spouse standard deduction exclusion, Schedule AD muni interest, short-term LTCG offset, out-of-scope line inputs, and wi.unsupported.*",
                CITE_FORM1,
                &[
                    "wi.residency",
                    "wi.nr.joint_mixed_residency",
                    "wi.spouse_can_claim_itemized_or_dependent",
                    "us.f1040.l2a",
                    "us.schd.l7",
                    "us.schd.l15",
                    "wi.form1.l2.input",
                    "wi.form1.l4.input",
                    "wi.form1.l13.input",
                    "wi.form1.l14.input",
                    "wi.form1.l15.input",
                    "wi.form1.l16.input",
                    "wi.form1.l20.input",
                    "wi.form1.l26.input",
                    "wi.form1.l27.input",
                    "wi.form1.l32.input",
                    "wi.form1.l33.input",
                    "wi.form1.l34.input",
                    "wi.form1.l35.input",
                    "wi.form1.l36.input",
                    "wi.unsupported.*",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("wi.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            "Unrecognized Wisconsin residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["wi.residency".to_string()],
                            Some(CITE_FORM1NPR.to_string()),
                        );
                    }

                    if ctx.get_bool("wi.nr.joint_mixed_residency") {
                        ctx.emit_unsupported(
                            "Wisconsin Form 1NPR joint return with mixed spouse domiciles or residency periods requires separate treatment outside Tier 2 scope",
                            vec!["wi.nr.joint_mixed_residency".to_string()],
                            Some(CITE_FORM1NPR.to_string()),
                        );
                    }

                    if ctx.get_bool("wi.spouse_can_claim_itemized_or_dependent") {
                        ctx.emit_unsupported(
                            "Wisconsin dependent-spouse / short-period standard deduction exclusion requires manual review outside Tier 1 scope",
                            vec!["wi.spouse_can_claim_itemized_or_dependent".to_string()],
                            Some(CITE_STD_DED.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Tax-exempt interest on Form 1040 line 2a may require a Wisconsin Schedule AD addition (non-WI municipal bonds) outside Tier 1 scope",
                            vec!["wi.form1.l4".to_string()],
                            Some(CITE_FORM1.to_string()),
                        );
                    }

                    if ctx.get_money("us.schd.l7") < Money::ZERO
                        && ctx.get_money("us.schd.l15") > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Wisconsin Schedule WD 30% LTCG exclusion with offsetting short-term capital loss is outside Tier 1 scope",
                            vec!["wi.schsb.l5".to_string()],
                            Some(CITE_SCH_SB.to_string()),
                        );
                    }

                    for (fact, diag_id, msg) in [
                        (
                            "wi.form1.l2.input",
                            "wi.form1.l2",
                            "Wisconsin Schedule I IRC nonconformity adjustments (Line 2) are outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l4.input",
                            "wi.form1.l4",
                            "Wisconsin Schedule AD additions (Line 4) are outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l13.input",
                            "wi.form1.l13",
                            "Wisconsin itemized deduction credit (Line 13) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l14.input",
                            "wi.form1.l14",
                            "Wisconsin child and dependent care credit (Schedule WI-2441, Line 14) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l15.input",
                            "wi.form1.l15",
                            "Wisconsin Stillborn Child Credit (Form 1 Line 15) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l16.input",
                            "wi.form1.l16",
                            "Wisconsin blind worker credit (Line 16) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l20.input",
                            "wi.form1.l20",
                            "Wisconsin Schedule CR nonrefundable credits (Line 20) are outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l26.input",
                            "wi.form1.l26",
                            "Wisconsin retirement plan / IRA penalties (Line 26) are outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l27.input",
                            "wi.form1.l27",
                            "Wisconsin economic development surcharge / other penalties (Line 27) are outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l32.input",
                            "wi.form1.l32",
                            "Wisconsin farmland preservation credit (Line 32) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l33.input",
                            "wi.form1.l33",
                            "Wisconsin repayment credit (Line 33) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l34.input",
                            "wi.form1.l34",
                            "Wisconsin Homestead credit (Schedule H, Line 34) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l35.input",
                            "wi.form1.l35",
                            "Wisconsin veterans property tax credit (Line 35) is outside Tier 1 scope",
                        ),
                        (
                            "wi.form1.l36.input",
                            "wi.form1.l36",
                            "Wisconsin Schedule CR refundable credits (Line 36) are outside Tier 1 scope",
                        ),
                    ] {
                        if ctx.get_money(fact) > Money::ZERO {
                            ctx.emit_unsupported(
                                msg,
                                vec![diag_id.to_string()],
                                Some(CITE_FORM1.to_string()),
                            );
                        }
                    }

                    for (key, val) in ctx.query("wi.unsupported.*") {
                        let active = if val.is_absent() {
                            false
                        } else if let Some(b) = val.as_bool() {
                            b
                        } else if let Some(m) = val.as_money() {
                            m > Money::ZERO
                        } else if let Some(i) = val.as_integer() {
                            i != 0
                        } else if let Some(s) = val.as_str() {
                            let t = s.trim();
                            !t.is_empty()
                                && !t.eq_ignore_ascii_case("false")
                                && t.parse::<Money>().map_or(true, |m| m > Money::ZERO)
                        } else {
                            true
                        };
                        if active {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Wisconsin Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_FORM1.to_string()),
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
        register_tier1_resident_interview(registry, "wi", "Wisconsin", CITE_FORM1, false);
        register_tier2_ostc_interview(registry, "wi", "Wisconsin", CITE_SCHOS);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("wi.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("wi.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_mfj_pynr(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("wi.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "wi.nr.domicile_state",
                QuestionKind::Text,
                "wi",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS postal code of your domicile state (IL, IN, KY, or MI triggers wage reciprocity exclusion on Form 1NPR Line 1 Col B).")
            .with_condition(is_nonresident)
            .with_citation(CITE_FORM1NPR),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "wi",
                "MFJ spouses have different domiciles or Wisconsin residency periods",
            )
            .with_help("Check if filing Married Filing Jointly where spouses require separate domicile or part-year residency treatment not supplied.")
            .with_condition(is_mfj_pynr)
            .with_citation(CITE_FORM1NPR),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.form1npr.wi_wages",
                QuestionKind::Money,
                "wi",
                "Wisconsin-allocated wages (Form 1NPR Line 1 Col B)",
            )
            .with_help("Override for Wisconsin-source W-2 wages in Column B; defaults to $0 for nonresidents domiciled in IL/IN/KY/MI, else Wisconsin W-2 wages.")
            .with_condition(is_pynr)
            .with_citation(CITE_FORM1NPR),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.form1npr.wi_other_income",
                QuestionKind::Money,
                "wi",
                "Other Wisconsin-allocated income net of adjustments (Form 1NPR Lines 2-15 minus 17-28 Col B)",
            )
            .with_help("Net non-wage income and Schedule M additions/subtractions allocated to Wisconsin on Form 1NPR Column B.")
            .with_condition(is_pynr)
            .with_citation(CITE_FORM1NPR),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.ostc.other_state_total_income",
                QuestionKind::Money,
                "wi",
                "Total income taxed by the other state (Schedule OS Line 20)",
            )
            .with_help("Total income taxed by the other state before standard/itemized deductions or exemptions; defaults to qualifying income when omitted or zero.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHOS),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.ostc.non_wage_income",
                QuestionKind::Bool,
                "wi",
                "Other-state income from IL, IN, KY, or MI is non-wage income",
            )
            .with_help("Wisconsin Schedule OS disallows credits on W-2 compensation earned in IL, IN, KY, or MI unless the taxed income is non-wage income (business, rental, real property).")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHOS),
        );

        registry.register_question(
            QuestionDef::new(
                "wi.ostc.is_local_or_territory",
                QuestionKind::Bool,
                "wi",
                "Tax was paid to a local government, Puerto Rico, or a U.S. territory",
            )
            .with_help("Wisconsin Schedule OS applies only to net income taxes paid to another U.S. state or Washington, D.C., not local, Puerto Rico, or territory taxes.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHOS),
        );

        for (fact, kind, label, help, cite) in [
            (
                "wi.rent_paid_heat_included",
                QuestionKind::Money,
                "Wisconsin rent paid in 2026 where heat was included",
                "Total rent paid for your principal Wisconsin dwelling where heat was included in rent (Form 1 line 17a).",
                CITE_SPTC,
            ),
            (
                "wi.rent_paid_heat_not_included",
                QuestionKind::Money,
                "Wisconsin rent paid in 2026 where heat was NOT included",
                "Total rent paid for your principal Wisconsin dwelling where heat was not included in rent (Form 1 line 17a).",
                CITE_SPTC,
            ),
            (
                "wi.property_taxes_paid",
                QuestionKind::Money,
                "2026 property taxes paid on Wisconsin home",
                "Property taxes paid in 2026 on your principal Wisconsin home (Form 1 line 17b).",
                CITE_SPTC,
            ),
            (
                "wi.claim_act15_retirement_subtraction",
                QuestionKind::Bool,
                "Elect Act 15 age 67+ retirement income subtraction (Schedule SB line 16)",
                "2025 Wis. Act 15 allows taxpayers age 67+ to subtract up to $24,000 ($48,000 MFJ both 67+) of qualifying retirement income, but prohibits claiming credits on Form 1 lines 13-21 and 31-36.",
                CITE_ACT15_RET,
            ),
            (
                "wi.dependents.count",
                QuestionKind::Count,
                "Wisconsin dependent count override",
                "Optional override for Form 1 line 10a; defaults to federal dependent count.",
                CITE_FORM1,
            ),
            (
                "wi.spouse_can_claim_itemized_or_dependent",
                QuestionKind::Bool,
                "Dependent-spouse or short-period / Form 4563 standard deduction exclusion applies",
                "Check if your spouse can claim you or a short-period/Form 4563 rule bars the Wisconsin standard deduction.",
                CITE_STD_DED,
            ),
            (
                "wi.sales_use_tax_due",
                QuestionKind::Money,
                "Wisconsin sales and use tax on untaxed out-of-state purchases",
                "Form 1 line 24 sales and use tax due on untaxed out-of-state purchases.",
                CITE_FORM1,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "wi", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Wisconsin TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Wisconsin2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("wi", module().as_ref());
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

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_table.use_table_below, Money::from_dollars(100_000));
        assert_eq!(p.standard_deduction.single.max, Money::from_dollars(13_960));
        assert_eq!(p.standard_deduction.mfj.max, Money::from_dollars(25_840));
        assert_eq!(p.standard_deduction.mfs.max, Money::from_dollars(12_280));
        assert_eq!(p.standard_deduction.hoh.max, Money::from_dollars(18_030));
        assert_eq!(
            p.exemptions.personal_and_dependent,
            Money::from_dollars(700)
        );
        assert_eq!(p.exemptions.senior_65_plus, Money::from_dollars(250));
        assert_eq!(
            p.retirement_subtraction_act15.max_per_eligible_spouse,
            Money::from_dollars(24_000)
        );
        assert_eq!(
            p.retirement_subtraction_act15.max_mfj_both_eligible,
            Money::from_dollars(48_000)
        );
        assert_eq!(p.married_couple_credit.max_credit, Money::from_dollars(480));
        assert_eq!(
            p.earned_income_credit.three_or_more_rate,
            Rate::percent("34").unwrap()
        );

        let bad = PARAMS_TOML.replace("use_table_below", "table_limit");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_worksheet_and_std_ded_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Single, Money::from_dollars(33_824)),
            Money::from_dollars(1_353)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Single, Money::from_dollars(99_950)),
            Money::from_dollars(4_694)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(4_696)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Mfj, Money::from_dollars(99_950)),
            Money::from_dollars(4_493)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Mfj, Money::from_dollars(100_000)),
            Money::from_dollars(4_495)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Qss, Money::from_dollars(33_824)),
            Money::from_dollars(1_353)
        );

        assert_eq!(
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Single,
                Money::from_dollars(45_000),
                false,
                Money::ZERO
            ),
            Money::from_dollars(10_944)
        );
        assert_eq!(
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Mfj,
                Money::from_dollars(120_000),
                false,
                Money::ZERO
            ),
            Money::from_dollars(7_800)
        );
        // Hoh floors at Single when high income phases out HOH below Single
        assert_eq!(
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Hoh,
                Money::from_dollars(100_000),
                false,
                Money::ZERO
            ),
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Single,
                Money::from_dollars(100_000),
                false,
                Money::ZERO
            )
        );
    }

    #[test]
    fn act15_retirement_subtraction_forfeits_credits() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1959, 4, 10)));
        g.set_value("us.f1040.l5b", Value::Money(Money::from_dollars(30_000)));
        g.set_value(
            "wi.rent_paid_heat_not_included",
            Value::Money(Money::from_dollars(12_000)),
        );
        g.set_value("wi.claim_act15_retirement_subtraction", Value::Bool(true));
        assert_eq!(
            g.get_value("wi.schsb.l16").as_money(),
            Some(Money::from_dollars(24_000))
        );
        assert_eq!(g.get_value("wi.form1.l17a").as_money(), Some(Money::ZERO));

        // Opting out of Act 15 restores School Property Tax Credit
        g.set_value("wi.claim_act15_retirement_subtraction", Value::Bool(false));
        assert_eq!(g.get_value("wi.schsb.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("wi.form1.l17a").as_money(),
            Some(Money::from_dollars(300))
        );
    }

    #[test]
    fn fixture_wi_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/wi/wi-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_mfj_dependents_mcc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/wi/wi-mfj-dependents-mcc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_senior_act15_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/wi/wi-senior-act15-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/wi/wi-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_stillborn_credit_l15_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/wi/wi-stillborn-credit-l15-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["wi.form1.l15".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn eic_sptc_mcc_and_scope_boundaries() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // WI EIC 4% / 11% / 34%, zero on MFS
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        g.set_value("us.eic.opt_out", Value::Bool(false));
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(1_000)));
        g.set_value("us.eic.n_children", Value::Integer(1));
        assert_eq!(
            g.get_value("wi.form1.l31").as_money(),
            Some(Money::from_dollars(40))
        );
        g.set_value("us.eic.n_children", Value::Integer(2));
        assert_eq!(
            g.get_value("wi.form1.l31").as_money(),
            Some(Money::from_dollars(110))
        );
        g.set_value("us.eic.n_children", Value::Integer(3));
        assert_eq!(
            g.get_value("wi.form1.l31").as_money(),
            Some(Money::from_dollars(340))
        );
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        assert_eq!(g.get_value("wi.form1.l31").as_money(), Some(Money::ZERO));

        // Combined renter + homeowner SPTC capped at $150 MFS
        g.set_value(
            "wi.rent_paid_heat_included",
            Value::Money(Money::from_dollars(4_000)),
        );
        g.set_value(
            "wi.property_taxes_paid",
            Value::Money(Money::from_dollars(1_000)),
        );
        assert_eq!(
            g.get_value("wi.form1.l17a").as_money(),
            Some(Money::from_dollars(97))
        );
        assert_eq!(
            g.get_value("wi.form1.l17b").as_money(),
            Some(Money::from_dollars(53))
        );

        // Married Couple Credit with taxpayer & spouse W-2 wages
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
        g.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(10_000)));
        assert_eq!(
            g.get_value("wi.form1.l19").as_money(),
            Some(Money::from_dollars(300))
        );

        // Scope boundaries & PY/NR EIC exclusion
        g.set_value("wi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        assert_eq!(g.get_value("wi.form1.l31").as_money(), Some(Money::ZERO));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("wi.nr.joint_mixed_residency", Value::Bool(true));
        g.set_value("us.f1040.l2a", Value::Money(Money::from_dollars(500)));
        g.set_value("us.schd.l7", Value::Money(Money::from_dollars(-1_000)));
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(5_000)));
        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        assert!(ids.contains(&"wi.nr.joint_mixed_residency".to_string()));
        assert!(ids.contains(&"wi.form1.l4".to_string()));
        assert!(ids.contains(&"wi.schsb.l5".to_string()));
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Wisconsin2026;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("form1", &g), Some(false));
        assert_eq!(m.form_required("wi.form1", &g), Some(false));
        assert_eq!(m.form_required("other", &g), Some(false));

        // Refund / zero due -> PO Box 59
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("WI".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(5_000)));
        let cover_ref = m.export_cover(&g).expect("export cover");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 59")),
            "expected refund address: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        // Balance due -> PO Box 268 + check instructions
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        let cover_due = m.export_cover(&g).expect("export cover");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 268")),
            "expected balance due address: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Wisconsin Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_wi_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"wi.form1".to_string()));
        assert!(form_ids.contains(&"wi.form1npr".to_string()));
        assert!(form_ids.contains(&"wi.schos".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "wi.residency",
            "wi.nr.domicile_state",
            "wi.nr.joint_mixed_residency",
            "wi.form1npr.wi_wages",
            "wi.form1npr.wi_other_income",
            "wi.other_state_credit_claimed",
            "wi.ostc.other_state",
            "wi.ostc.qualifying_income",
            "wi.ostc.other_state_total_income",
            "wi.ostc.tax_paid",
            "wi.ostc.non_wage_income",
            "wi.ostc.is_local_or_territory",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_wi_graph();
        g.set_value("wi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("wi.other_state_credit_claimed", Value::Bool(false));
        let page_fy = reg.get_page(Some("wi"), &g).unwrap();
        let fy_facts: Vec<&str> = page_fy.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"wi.nr.domicile_state"));
        assert!(!fy_facts.contains(&"wi.form1npr.wi_wages"));
        assert!(!fy_facts.contains(&"wi.ostc.non_wage_income"));

        g.set_value("wi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let page_nr = reg.get_page(Some("wi"), &g).unwrap();
        let nr_facts: Vec<&str> = page_nr.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"wi.nr.domicile_state"));
        assert!(nr_facts.contains(&"wi.nr.joint_mixed_residency"));
        assert!(nr_facts.contains(&"wi.form1npr.wi_wages"));

        g.set_value("wi.residency", Value::Enum("part_year_resident".into()));
        g.set_value("wi.other_state_credit_claimed", Value::Bool(true));
        let page_py = reg.get_page(Some("wi"), &g).unwrap();
        let py_facts: Vec<&str> = page_py.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!py_facts.contains(&"wi.nr.domicile_state"));
        assert!(py_facts.contains(&"wi.form1npr.wi_other_income"));
        assert!(py_facts.contains(&"wi.ostc.other_state_total_income"));
        assert!(py_facts.contains(&"wi.ostc.non_wage_income"));
        assert!(py_facts.contains(&"wi.ostc.is_local_or_territory"));
    }

    #[test]
    fn phase2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/wi/wi-nonresident-mixed-w2.toml"),
            include_str!("../../../fixtures/states/2026/wi/wi-nonresident-reciprocity-il.toml"),
            include_str!("../../../fixtures/states/2026/wi/wi-resident-ostc-ny.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                diags.is_empty(),
                "unexpected diagnostics in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_wi_source() {
        let mut g = setup_wi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("wi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g.get_value("wi.form1npr.l30").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wi.form1npr.l31").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("wi.form1npr.l32").as_rate(), Some(Rate::ONE));
        assert_eq!(g.get_value("wi.form1npr.l33").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wi.form1npr.l39").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wi.form1.l12").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("wi.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_2_nonresident_mixed_tx_and_wi_w2() {
        let mut g = setup_wi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("wi.residency", Value::Enum("nonresident".into()));
        g.set_value("wi.nr.domicile_state", Value::Text("TX".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("WI".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box17", Value::Money(d(1_500)));

        assert_eq!(g.get_value("wi.form1npr.l30").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("wi.form1npr.l31").as_money(), Some(d(100_000)));
        assert_eq!(
            g.get_value("wi.form1npr.l32").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("wi.form1npr.l33").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("wi.form1npr.l34c").as_money(), Some(d(4_344)));
        assert_eq!(g.get_value("wi.form1npr.l36c").as_money(), Some(d(700)));
        assert_eq!(g.get_value("wi.form1npr.l37").as_money(), Some(d(94_956)));
        assert_eq!(g.get_value("wi.form1npr.l38").as_money(), Some(d(4_429)));
        assert_eq!(g.get_value("wi.form1npr.l39").as_money(), Some(d(1_772)));
        assert_eq!(g.get_value("wi.form1.l12").as_money(), Some(d(1_772)));
        assert_eq!(
            g.get_value("wi.summary.total_tax").as_money(),
            Some(d(1_772))
        );
        assert_eq!(
            g.get_value("wi.summary.refund_or_owed").as_money(),
            Some(d(-272))
        );
    }

    #[test]
    fn phase2_worked_example_3_nonresident_reciprocity_and_non_reciprocal_neighbors() {
        for dom in ["IL", "IN", "KY", "MI"] {
            let mut g = setup_wi_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("wi.residency", Value::Enum("nonresident".into()));
            g.set_value("wi.nr.domicile_state", Value::Text(dom.into()));
            g.set_value("us.f1040.l11b", Value::Money(d(80_000)));
            g.set_value("us.w2.0.box15", Value::Text("WI".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
            g.set_value("us.w2.0.box17", Value::Money(d(1_600)));
            g.set_value("us.w2.1.box15", Value::Text(dom.into()));
            g.set_value("us.w2.1.box16", Value::Money(d(30_000)));

            assert_eq!(g.get_value("wi.form1npr.l30").as_money(), Some(Money::ZERO));
            assert_eq!(g.get_value("wi.form1npr.l32").as_rate(), Some(Rate::ONE));
            assert_eq!(g.get_value("wi.form1.l12").as_money(), Some(Money::ZERO));
            assert_eq!(
                g.get_value("wi.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );
            assert_eq!(
                g.get_value("wi.summary.refund_or_owed").as_money(),
                Some(d(1_600))
            );
        }

        // MN and IA do NOT have wage reciprocity with Wisconsin
        for dom in ["MN", "IA"] {
            let mut g = setup_wi_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("wi.residency", Value::Enum("nonresident".into()));
            g.set_value("wi.nr.domicile_state", Value::Text(dom.into()));
            g.set_value("us.f1040.l11b", Value::Money(d(80_000)));
            g.set_value("us.w2.0.box15", Value::Text("WI".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
            assert_eq!(g.get_value("wi.form1npr.l30").as_money(), Some(d(50_000)));
            assert!(g.get_value("wi.summary.total_tax").as_money().unwrap() > Money::ZERO);
        }
    }

    #[test]
    fn phase2_worked_example_4_resident_schedule_os_ny_and_uncapped_border_states() {
        let mut g = setup_wi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("wi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("wi.other_state_credit_claimed", Value::Bool(true));
        g.set_value("wi.ostc.other_state", Value::Text("NY".into()));
        g.set_value("wi.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("wi.ostc.tax_paid", Value::Money(d(2_500)));

        assert_eq!(g.get_value("wi.form1.l12").as_money(), Some(d(4_429)));
        assert_eq!(
            g.get_value("wi.schos.l32").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("wi.schos.l34").as_money(), Some(d(1_772)));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(1_772)));
        assert_eq!(g.get_value("wi.form1.l21").as_money(), Some(d(1_772)));
        assert_eq!(
            g.get_value("wi.summary.total_tax").as_money(),
            Some(d(2_657))
        );

        // Border states MN, IA, IL (non-wage), MI (non-wage) skip Line 34 proportional cap,
        // still capped at total WI net tax Line 33 ($4,429).
        for (st, non_wage) in [("MN", false), ("IA", false), ("IL", true), ("MI", true)] {
            g.set_value("wi.ostc.other_state", Value::Text(st.into()));
            g.set_value("wi.ostc.non_wage_income", Value::Bool(non_wage));
            g.set_value("wi.ostc.tax_paid", Value::Money(d(2_500)));
            assert_eq!(g.get_value("wi.schos.l34").as_money(), Some(Money::ZERO));
            assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(2_500)));
            assert_eq!(
                g.get_value("wi.summary.total_tax").as_money(),
                Some(d(1_929))
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| diag.severity == Severity::Error),
                "unexpected error for {st}"
            );

            // Exceeding total WI net tax caps at l33 ($4,429)
            g.set_value("wi.ostc.tax_paid", Value::Money(d(6_000)));
            assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(4_429)));
            assert_eq!(
                g.get_value("wi.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );
        }

        // IN (non-wage) is NOT in MN/IA/IL/MI so Line 34 proportional cap DOES apply
        g.set_value("wi.ostc.other_state", Value::Text("IN".into()));
        g.set_value("wi.ostc.non_wage_income", Value::Bool(true));
        g.set_value("wi.ostc.tax_paid", Value::Money(d(2_500)));
        assert_eq!(g.get_value("wi.schos.l34").as_money(), Some(d(1_772)));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(1_772)));

        // Other-state total income > qualifying income prorates l23 via l21
        g.set_value("wi.ostc.other_state", Value::Text("MN".into()));
        g.set_value("wi.ostc.non_wage_income", Value::Bool(false));
        g.set_value("wi.ostc.other_state_total_income", Value::Money(d(80_000)));
        g.set_value("wi.ostc.tax_paid", Value::Money(d(4_000)));
        assert_eq!(
            g.get_value("wi.schos.l21").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        assert_eq!(g.get_value("wi.schos.l23").as_money(), Some(d(2_000)));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(2_000)));
    }

    #[test]
    fn phase2_edge_cases_act15_reciprocity_sptc_eic_and_dependent_rule() {
        // 1. Act 15 default true with l16 == 0 (age < 67) does NOT block Schedule OS
        let mut g = setup_wi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 1, 15)));
        g.set_value("wi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("wi.claim_act15_retirement_subtraction", Value::Bool(true));
        g.set_value("wi.other_state_credit_claimed", Value::Bool(true));
        g.set_value("wi.ostc.other_state", Value::Text("NY".into()));
        g.set_value("wi.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("wi.ostc.tax_paid", Value::Money(d(2_500)));
        assert_eq!(g.get_value("wi.schsb.l16").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(1_772)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        // When age 67+ AND retirement income makes wi.schsb.l16 > 0, Schedule OS is prohibited
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1959, 4, 10)));
        g.set_value("us.f1040.l5b", Value::Money(d(20_000)));
        assert_eq!(g.get_value("wi.schsb.l16").as_money(), Some(d(20_000)));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error
                    && diag.ids.contains(&"wi.schsb.l16".to_string()))
        );

        // Opting out of Act 15 restores Schedule OS ($4,418 tax after $250 senior exemption * 0.4000 = $1,767)
        g.set_value("wi.claim_act15_retirement_subtraction", Value::Bool(false));
        assert_eq!(g.get_value("wi.schsb.l16").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wi.schos.l41").as_money(), Some(d(1_767)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        // 2. Reciprocal wages (IL/IN/KY/MI with !non_wage_income), nonresident, and PR/local emit Error & $0
        for state in ["IL", "IN", "KY", "MI"] {
            let mut g_rec = setup_wi_graph();
            g_rec.set_value("wi.residency", Value::Enum("full_year_resident".into()));
            g_rec.set_value("us.f1040.l11b", Value::Money(d(80_000)));
            g_rec.set_value("wi.other_state_credit_claimed", Value::Bool(true));
            g_rec.set_value("wi.ostc.other_state", Value::Text(state.into()));
            g_rec.set_value("wi.ostc.qualifying_income", Value::Money(d(30_000)));
            g_rec.set_value("wi.ostc.tax_paid", Value::Money(d(1_200)));
            assert_eq!(
                g_rec.get_value("wi.schos.l41").as_money(),
                Some(Money::ZERO)
            );
            assert!(
                g_rec
                    .get_diagnostics()
                    .iter()
                    .any(|diag| diag.severity == Severity::Error),
                "expected Error for reciprocal wages in {state}"
            );
        }

        let mut g_nr = setup_wi_graph();
        g_nr.set_value("wi.residency", Value::Enum("nonresident".into()));
        g_nr.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        g_nr.set_value("wi.form1npr.wi_wages", Value::Money(d(40_000)));
        g_nr.set_value("wi.other_state_credit_claimed", Value::Bool(true));
        g_nr.set_value("wi.ostc.other_state", Value::Text("NY".into()));
        g_nr.set_value("wi.ostc.qualifying_income", Value::Money(d(20_000)));
        g_nr.set_value("wi.ostc.tax_paid", Value::Money(d(800)));
        assert_eq!(g_nr.get_value("wi.schos.l41").as_money(), Some(Money::ZERO));
        assert!(
            g_nr.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        let mut g_pr = setup_wi_graph();
        g_pr.set_value("wi.residency", Value::Enum("full_year_resident".into()));
        g_pr.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        g_pr.set_value("wi.other_state_credit_claimed", Value::Bool(true));
        g_pr.set_value("wi.ostc.other_state", Value::Text("PR".into()));
        g_pr.set_value("wi.ostc.qualifying_income", Value::Money(d(20_000)));
        g_pr.set_value("wi.ostc.tax_paid", Value::Money(d(800)));
        assert_eq!(g_pr.get_value("wi.schos.l41").as_money(), Some(Money::ZERO));
        assert!(
            g_pr.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        // 3. Part-year resident: SPTC prorates by l32 on 1NPR l44c, WI EIC = $0, Schedule OS uses l46
        let mut g_py = setup_wi_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("wi.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_py.set_value("wi.form1npr.wi_wages", Value::Money(d(50_000)));
        g_py.set_value("wi.rent_paid_heat_not_included", Value::Money(d(12_000)));
        g_py.set_value("us.eic.opt_out", Value::Bool(false));
        g_py.set_value("us.eic.n_children", Value::Integer(2));
        g_py.set_value("us.f1040.l27a", Value::Money(d(3_000)));
        assert_eq!(
            g_py.get_value("wi.form1npr.l32").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        assert_eq!(g_py.get_value("wi.form1npr.l44c").as_money(), Some(d(150)));
        assert_eq!(g_py.get_value("wi.form1.l31").as_money(), Some(Money::ZERO));
        // l38 = 4429 -> l39 = 2215 -> l45 = 150 -> l46 = 2065 -> l23 = 2065
        assert_eq!(g_py.get_value("wi.form1npr.l39").as_money(), Some(d(2_215)));
        assert_eq!(g_py.get_value("wi.form1npr.l46").as_money(), Some(d(2_065)));
        assert_eq!(g_py.get_value("wi.schos.l33").as_money(), Some(d(2_065)));
        assert_eq!(g_py.get_value("wi.form1.l23").as_money(), Some(d(2_065)));

        // 4. Dependent 1NPR proration rule: dep_std_ded * l32 > l30 -> l35, l38, l39, l52 = $0
        let mut g_dep = setup_wi_graph();
        g_dep.set_value("us.filing_status", Value::Enum("single".into()));
        g_dep.set_value("wi.residency", Value::Enum("nonresident".into()));
        g_dep.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g_dep.set_value("us.f1040.l11b", Value::Money(d(5_000)));
        g_dep.set_value(
            "us.f1040.ws.std_ded_dep.earned_income",
            Value::Money(d(1_600)),
        );
        g_dep.set_value("wi.form1npr.wi_wages", Value::Money(d(600)));
        // l30 = 600, l31 = 5000 -> l32 = 0.1200; l34c = max(1350, 1600+450) = 2050
        // Note: l34c * l32 = 2050 * 0.12 = 246 <= 600; if l30 = 200, l32 = 0.0400 -> 2050 * 0.04 = 82 <= 200
        // Trigger dep_std_ded * l32 > l30 directly with l30 = 1000, l31 = 1500 (l32 = 0.6667, l34c = 2050 -> 1367 > 1000)
        g_dep.set_value("us.f1040.l11b", Value::Money(d(1_500)));
        g_dep.set_value("wi.form1npr.wi_wages", Value::Money(d(1_000)));
        assert_eq!(
            g_dep.get_value("wi.form1npr.l34c").as_money(),
            Some(d(2_050))
        );
        assert_eq!(
            g_dep.get_value("wi.form1npr.l35").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_dep.get_value("wi.form1npr.l38").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_dep.get_value("wi.form1npr.l39").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_dep.get_value("wi.form1npr.l52").as_money(),
            Some(Money::ZERO)
        );
    }
}
