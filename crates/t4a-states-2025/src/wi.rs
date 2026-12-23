//! Wisconsin tax year 2025 module (`wi` — Form 1, Schedule SB, Schedule 2, full-year resident Tier 1).
//!
//! Implements the verified TY2025 Wisconsin full-year resident individual income tax rules from
//! `research/specs/2025/wi/resident.md` and `crates/t4a-states-2025/params/wi.toml`:
//! - Federal AGI (`us.f1040.l11a`) starting point (`Form 1` line 1)
//! - Schedule SB subtractions: U.S. government interest (`line 2`), Social Security 100% (`line 4`),
//!   30% net long-term capital gain exclusion (`line 5`), and **2025 Wis. Act 15** age 67+ retirement
//!   income subtraction up to `$24,000`/`$48,000` (`line 16`) with statutory credit forfeiture
//! - Sliding-scale 2025 Standard Deduction (`Form 1` line 8, `$500`-bucket midpoints + dependent cap)
//! - Personal/dependent (`$700`) and age 65+ (`$250`) exemptions (`Form 1` lines 10a–10c)
//! - **2025 Wis. Act 15** expanded `4.40%` brackets via 2025 Tax Table (`< $100,000`) &
//!   Tax Computation Worksheet (`>= $100,000`) (`Form 1` line 12)
//! - School Property Tax Credit (`lines 16a–16b`), Married Couple Credit (`line 18` / Schedule 2),
//!   Wisconsin Earned Income Credit (`line 30`, `4%`/`11%`/`34%`), and WI withholding (`line 28`)
//! - Explicit `Unsupported` scope gates (`wi.scope`) for non-full-year residency, other-state tax
//!   credit (`wi.other_state_credit_claimed`), Schedule I/AD/short-term LTCG offset, and `wi.unsupported.*`.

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

/// The Wisconsin TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/wi.toml");

const CITE_FORM1: &str = "wi-dor.form1.2025; wi-dor.form1-inst.2025 pp.3, 12-27";
const CITE_TAX: &str =
    "wi-leg.act15.2025 §§223, 226, 227; wi-dor.form1-inst.2025 pp.38-44 (Tax Table & Worksheet)";
const CITE_STD_DED: &str =
    "wi-dor.form1-inst.2025 pp.15, 35-37 (2025 Standard Deduction Table & Worksheet)";
const CITE_SCH_SB: &str = "wi-dor.sch-sb.2025; wi-dor.sch-sb-inst.2025 pp.1-2, 7-8";
const CITE_ACT15_RET: &str =
    "wi-leg.act15.2025 §220 (Wis. Stat. §71.05(6)(b)54m); wi-dor.sch-sb-inst.2025 p.7";
const CITE_SPTC: &str = "wi-dor.form1-inst.2025 pp.18-20, Lines 16a-16b";
const CITE_MCC: &str = "wi-dor.form1.2025 p.4 (Schedule 2); wi-dor.form1-inst.2025 pp.20-21";
const CITE_EIC: &str = "wi-dor.form1-inst.2025 pp.26-27, Line 30";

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

/// Verified TY2025 Wisconsin tax parameters from `params/wi.toml`.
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

/// Computes Form 1 line 12 using the 2025 Tax Table (`< $100,000`) and
/// 2025 Tax Computation Worksheet (`>= $100,000`) reflecting 2025 Wis. Act 15 brackets.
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

/// Wisconsin TY2025 [`StateModule`] (`Form 1` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Wisconsin2025;

impl StateModule for Wisconsin2025 {
    fn state_code(&self) -> &str {
        "wi"
    }

    fn display_name(&self) -> &str {
        "Wisconsin"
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
        Some("wi.form1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "wi.form1",
                "Form 1 — Wisconsin Income Tax (Full-Year Residents)",
            ),
            StateFormMeta::new("wi.schsb", "Schedule SB — Subtractions from Income"),
            StateFormMeta::new("wi.sch2", "Schedule 2 — Married Couple Credit"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("wi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("wi.summary.refund_or_owed".to_string()),
            agi_line: Some("wi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "form1" | "wi.form1" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("wi.form1.l45")
            .as_money()
            .unwrap_or(Money::ZERO);
        // wi-dor.form1-inst.2025 pp.5-6, 32 ("Assembling Your Return", "Where to File")
        // & wi-dor.blank.form1.2025 p.3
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
                "us.f1040.l11a rounded to whole dollars",
                CITE_FORM1,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
            )?;

            money_node(
                g,
                "wi.form1.l2",
                "Adjustments from Schedule I",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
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
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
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
                "wi.schsb.l2 + wi.schsb.l4 + wi.schsb.l5 + wi.schsb.l16",
                CITE_SCH_SB,
                &[
                    "wi.schsb.l2",
                    "wi.schsb.l4",
                    "wi.schsb.l5",
                    "wi.schsb.l16",
                ],
                |ctx| {
                    ctx.get_money("wi.schsb.l2")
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
                "2025 Standard Deduction Table sliding-scale formula (and dependent cap)",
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
                    let earned = if !ctx
                        .get("us.f1040.ws.std_ded_dep.earned_income")
                        .is_absent()
                    {
                        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
                    } else {
                        ctx.sum_money("us.w2.*.box1")
                    }
                    .non_negative();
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

            money_node(
                g,
                "wi.form1.l12",
                "Wisconsin tax",
                "2025 Tax Table (< $100,000) or Tax Computation Worksheet (>= $100,000), Act 15 brackets",
                CITE_TAX,
                &["us.filing_status", "wi.form1.l11"],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("wi.form1.l11");
                    compute_wi_tax(Params::load(), status, ti)
                },
            )?;

            // Credits, Payments & Refund (Form 1 lines 16a-43, Schedule 2)
            money_node(
                g,
                "wi.form1.l16a",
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
                "wi.form1.l16b",
                "Homeowner's school property tax credit",
                "$0 if wi.schsb.l16 > 0; else min(max_credit - l16a, $25-bucket property tax credit)",
                CITE_SPTC,
                &[
                    "wi.schsb.l16",
                    "wi.form1.l16a",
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
                    let remaining = (max_c - ctx.get_money("wi.form1.l16a")).non_negative();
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
                "wi.form1.l21",
                "Total nonrefundable credits",
                "0 if wi.schsb.l16 > 0; else l16a + l16b + l18",
                CITE_FORM1,
                &[
                    "wi.schsb.l16",
                    "wi.form1.l16a",
                    "wi.form1.l16b",
                    "wi.form1.l18",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO {
                        return Money::ZERO;
                    }
                    ctx.get_money("wi.form1.l16a")
                        + ctx.get_money("wi.form1.l16b")
                        + ctx.get_money("wi.form1.l18")
                },
            )?;

            money_node(
                g,
                "wi.form1.l22",
                "Net Wisconsin tax",
                "max(0, wi.form1.l12 - wi.form1.l21)",
                CITE_FORM1,
                &["wi.form1.l12", "wi.form1.l21"],
                |ctx| (ctx.get_money("wi.form1.l12") - ctx.get_money("wi.form1.l21")).non_negative(),
            )?;

            money_node(
                g,
                "wi.form1.l27",
                "Total tax and additions",
                "wi.form1.l22 + wi.sales_use_tax_due",
                CITE_FORM1,
                &["wi.form1.l22", "wi.sales_use_tax_due"],
                |ctx| {
                    ctx.get_money("wi.form1.l22")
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
                "wi.form1.l28",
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
                "wi.form1.l29",
                "2025 estimated tax payments and 2024 refund applied",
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
                "wi.form1.l30",
                "Wisconsin earned income credit",
                "$0 if wi.schsb.l16 > 0, MFS, or 0 children; else round(us.f1040.l27a * 4%/11%/34%)",
                CITE_EIC,
                &[
                    "wi.schsb.l16",
                    "us.filing_status",
                    "us.eic.opt_out",
                    "us.eic.n_children",
                    "us.f1040.l27a",
                ],
                |ctx| {
                    if ctx.get_money("wi.schsb.l16") > Money::ZERO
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

            money_node(
                g,
                "wi.form1.l37",
                "Total payments and refundable credits",
                "wi.form1.l28 + wi.form1.l29 + wi.form1.l30",
                CITE_FORM1,
                &["wi.form1.l28", "wi.form1.l29", "wi.form1.l30"],
                |ctx| {
                    ctx.get_money("wi.form1.l28")
                        + ctx.get_money("wi.form1.l29")
                        + ctx.get_money("wi.form1.l30")
                },
            )?;

            money_node(
                g,
                "wi.form1.l40",
                "Amount you overpaid",
                "max(0, wi.form1.l37 - wi.form1.l27)",
                CITE_FORM1,
                &["wi.form1.l37", "wi.form1.l27"],
                |ctx| (ctx.get_money("wi.form1.l37") - ctx.get_money("wi.form1.l27")).non_negative(),
            )?;

            money_node(
                g,
                "wi.form1.l43",
                "Amount you owe",
                "max(0, wi.form1.l27 - wi.form1.l37)",
                CITE_FORM1,
                &["wi.form1.l27", "wi.form1.l37"],
                |ctx| (ctx.get_money("wi.form1.l27") - ctx.get_money("wi.form1.l37")).non_negative(),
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
                "!dependent && born before 1961-01-02",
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
                "MFJ && !dependent && spouse born before 1961-01-02",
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
                "wi.form1.l16a.rent_heat_included",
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
                "wi.form1.l16a.rent_heat_not_included",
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
                "wi.form1.l16b.property_taxes",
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
                ("wi.form1.l18.sch2_l1_a", "Sch 2 Line 1 Col A: Taxpayer taxable wages", "taxpayer", 1),
                ("wi.form1.l18.sch2_l1_b", "Sch 2 Line 1 Col B: Spouse taxable wages", "spouse", 1),
                ("wi.form1.l18.sch2_l2_a", "Sch 2 Line 2 Col A: Taxpayer net SE profit", "taxpayer", 2),
                ("wi.form1.l18.sch2_l2_b", "Sch 2 Line 2 Col B: Spouse net SE profit", "spouse", 2),
                ("wi.form1.l18.sch2_l3_a", "Sch 2 Line 3 Col A: Taxpayer earned income", "taxpayer", 3),
                ("wi.form1.l18.sch2_l3_b", "Sch 2 Line 3 Col B: Spouse earned income", "spouse", 3),
                ("wi.form1.l18.sch2_l4_a", "Sch 2 Line 4 Col A: Taxpayer adjustments", "taxpayer", 4),
                ("wi.form1.l18.sch2_l4_b", "Sch 2 Line 4 Col B: Spouse adjustments", "spouse", 4),
                ("wi.form1.l18.sch2_l5_a", "Sch 2 Line 5 Col A: Taxpayer qualified earned income", "taxpayer", 5),
                ("wi.form1.l18.sch2_l5_b", "Sch 2 Line 5 Col B: Spouse qualified earned income", "spouse", 5),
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
                "wi.form1.l18.sch2_l6",
                "Sch 2 Line 6: Smaller of Col A or B, capped at $16,000",
                "min(sch2_l5_a, sch2_l5_b, $16,000)",
                CITE_MCC,
                &["wi.form1.l18.sch2_l5_a", "wi.form1.l18.sch2_l5_b"],
                |ctx| {
                    let cap = Params::load().married_couple_credit.max_qualified_earned_income;
                    ctx.get_money("wi.form1.l18.sch2_l5_a")
                        .min(ctx.get_money("wi.form1.l18.sch2_l5_b"))
                        .min(cap)
                },
            )?;
            money_node(
                g,
                "wi.form1.l18.sch2_l8",
                "Sch 2 Line 8: Married couple credit",
                "wi.form1.l18",
                CITE_MCC,
                &["wi.form1.l18"],
                |ctx| ctx.get_money("wi.form1.l18"),
            )?;

            money_node(
                g,
                "wi.form1.l23",
                "Sales and use tax due",
                "$0 (certified none in Tier 1)",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            node(
                g,
                "wi.form1.l23.no_use_tax",
                "Line 23 checkbox: no sales or use tax due",
                "wi.form1.l23 == 0",
                CITE_FORM1,
                &["wi.form1.l23"],
                |ctx| Value::Bool(ctx.get_money("wi.form1.l23").is_zero()),
            )?;
            money_node(
                g,
                "wi.form1.l24",
                "Donations (Schedule 3 Part I)",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l24.sch3",
                "Schedule 3 total donations",
                "wi.form1.l24",
                CITE_FORM1,
                &["wi.form1.l24"],
                |ctx| ctx.get_money("wi.form1.l24"),
            )?;

            node(
                g,
                "wi.form1.l30.n_children",
                "Line 30 qualifying children count",
                "min(3, us.eic.n_children) if wi.form1.l30 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l30", "us.eic.n_children"],
                |ctx| {
                    if ctx.get_money("wi.form1.l30") <= Money::ZERO {
                        return Value::Text(String::new());
                    }
                    let n = ctx.get_integer("us.eic.n_children").clamp(1, 3);
                    Value::Text(n.to_string())
                },
            )?;
            node(
                g,
                "wi.form1.l30.fed_eic",
                "Line 30 federal EIC amount",
                "round(us.f1040.l27a) if wi.form1.l30 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l30", "us.f1040.l27a"],
                |ctx| {
                    if ctx.get_money("wi.form1.l30") <= Money::ZERO {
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
                "wi.form1.l30.rate_pct",
                "Line 30 Wisconsin EIC percentage",
                "4 / 11 / 34 based on qualifying children if wi.form1.l30 > 0, else \"\"",
                CITE_EIC,
                &["wi.form1.l30", "us.eic.n_children"],
                |ctx| {
                    if ctx.get_money("wi.form1.l30") <= Money::ZERO {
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
                "wi.form1.l39",
                "Net payments (line 37 minus line 38)",
                "wi.form1.l37",
                CITE_FORM1,
                &["wi.form1.l37"],
                |ctx| ctx.get_money("wi.form1.l37"),
            )?;
            money_node(
                g,
                "wi.form1.l41",
                "Amount of line 40 refunded to you",
                "wi.form1.l40",
                CITE_FORM1,
                &["wi.form1.l40"],
                |ctx| ctx.get_money("wi.form1.l40"),
            )?;
            money_node(
                g,
                "wi.form1.l42",
                "Amount of line 40 applied to 2026 estimated tax",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l44",
                "Underpayment interest (Schedule U)",
                "$0 in Tier 1",
                CITE_FORM1,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "wi.form1.l45",
                "Amount you owe",
                "wi.form1.l43 + wi.form1.l44",
                CITE_FORM1,
                &["wi.form1.l43", "wi.form1.l44"],
                |ctx| ctx.get_money("wi.form1.l43") + ctx.get_money("wi.form1.l44"),
            )?;

            // Summary adapter lines
            money_node(
                g,
                "wi.summary.agi",
                "Wisconsin income (Form 1 line 7)",
                "wi.form1.l7",
                CITE_FORM1,
                &["wi.form1.l7"],
                |ctx| ctx.get_money("wi.form1.l7"),
            )?;

            money_node(
                g,
                "wi.summary.taxable_income",
                "Wisconsin taxable income",
                "wi.form1.l11",
                CITE_FORM1,
                &["wi.form1.l11"],
                |ctx| ctx.get_money("wi.form1.l11"),
            )?;

            money_node(
                g,
                "wi.summary.total_tax",
                "Wisconsin net tax and additions",
                "wi.form1.l27",
                CITE_FORM1,
                &["wi.form1.l27"],
                |ctx| ctx.get_money("wi.form1.l27"),
            )?;

            money_node(
                g,
                "wi.summary.refund_or_owed",
                "Wisconsin refund (+) or amount owed (-)",
                "wi.form1.l37 - wi.form1.l27",
                CITE_FORM1,
                &["wi.form1.l37", "wi.form1.l27"],
                |ctx| ctx.get_money("wi.form1.l37") - ctx.get_money("wi.form1.l27"),
            )?;

            // Scope gate
            let os_cite = "wi-dor.sch-os-inst.2025 p.1; wi-dor.form1-inst.2025 p.22";
            node(
                g,
                "wi.scope",
                "Wisconsin Tier 1 scope validation",
                "Validates full-year residency, other-state tax credit, spouse standard deduction exclusion, Schedule AD muni interest, short-term LTCG offset, and wi.unsupported.*",
                CITE_FORM1,
                &[
                    "wi.residency",
                    "wi.other_state_credit_claimed",
                    "wi.spouse_can_claim_itemized_or_dependent",
                    "us.f1040.l2a",
                    "us.schd.l7",
                    "us.schd.l15",
                    "wi.unsupported.*",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("wi.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Wisconsin returns (Form 1NPR) are outside Tier 1 scope",
                            vec!["wi.residency".to_string()],
                            Some(CITE_FORM1.to_string()),
                        );
                    }

                    if ctx.get_bool("wi.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Wisconsin Credit for Net Income Tax Paid to Another State (Schedule OS / Form 1 line 20) is outside Tier 1 scope",
                            vec!["wi.other_state_credit_claimed".to_string()],
                            Some(os_cite.to_string()),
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

                    for (key, _) in ctx.query("wi.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Wisconsin Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_FORM1.to_string()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "wi", "Wisconsin", CITE_FORM1, false);

        for (fact, kind, label, help, cite) in [
            (
                "wi.rent_paid_heat_included",
                QuestionKind::Money,
                "Wisconsin rent paid in 2025 where heat was included",
                "Total rent paid for your principal Wisconsin dwelling where heat was included in rent (Form 1 line 16a).",
                CITE_SPTC,
            ),
            (
                "wi.rent_paid_heat_not_included",
                QuestionKind::Money,
                "Wisconsin rent paid in 2025 where heat was NOT included",
                "Total rent paid for your principal Wisconsin dwelling where heat was not included in rent (Form 1 line 16a).",
                CITE_SPTC,
            ),
            (
                "wi.property_taxes_paid",
                QuestionKind::Money,
                "2025 property taxes paid on Wisconsin home",
                "Property taxes paid in 2025 on your principal Wisconsin home (Form 1 line 16b).",
                CITE_SPTC,
            ),
            (
                "wi.claim_act15_retirement_subtraction",
                QuestionKind::Bool,
                "Elect Act 15 age 67+ retirement income subtraction (Schedule SB line 16)",
                "2025 Wis. Act 15 allows taxpayers age 67+ to subtract up to $24,000 ($48,000 MFJ both 67+) of qualifying retirement income, but prohibits claiming credits on Form 1 lines 13-20 and 30-35.",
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
                "Form 1 line 23 sales and use tax due on untaxed out-of-state purchases.",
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

/// Builds the Wisconsin TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Wisconsin2025)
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
        m.register_rules(&mut graph).expect("wi register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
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
        assert_eq!(p.standard_deduction.single.max, Money::from_dollars(13_560));
        assert_eq!(p.standard_deduction.mfj.max, Money::from_dollars(25_110));
        assert_eq!(p.standard_deduction.mfs.max, Money::from_dollars(11_930));
        assert_eq!(p.standard_deduction.hoh.max, Money::from_dollars(17_520));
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
            Money::from_dollars(1_357)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Single, Money::from_dollars(99_950)),
            Money::from_dollars(4_711)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(4_714)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Mfj, Money::from_dollars(99_950)),
            Money::from_dollars(4_515)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Mfj, Money::from_dollars(100_000)),
            Money::from_dollars(4_518)
        );
        assert_eq!(
            compute_wi_tax(p, FilingStatus::Qss, Money::from_dollars(33_824)),
            Money::from_dollars(1_357)
        );

        assert_eq!(
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Single,
                Money::from_dollars(45_000),
                false,
                Money::ZERO
            ),
            Money::from_dollars(10_476)
        );
        assert_eq!(
            compute_wi_std_deduction(
                &p.standard_deduction,
                FilingStatus::Mfj,
                Money::from_dollars(120_000),
                false,
                Money::ZERO
            ),
            Money::from_dollars(6_906)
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
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 4, 10)));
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
        assert_eq!(g.get_value("wi.form1.l16a").as_money(), Some(Money::ZERO));

        // Opting out of Act 15 restores School Property Tax Credit
        g.set_value("wi.claim_act15_retirement_subtraction", Value::Bool(false));
        assert_eq!(g.get_value("wi.schsb.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("wi.form1.l16a").as_money(),
            Some(Money::from_dollars(300))
        );
    }

    #[test]
    fn fixture_wi_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wi/wi-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_mfj_dependents_mcc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wi/wi-mfj-dependents-mcc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_senior_act15_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wi/wi-senior-act15-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wi/wi-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_wi_high_earner_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wi/wi-high-earner-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["wi.other_state_credit_claimed".to_string()]
        );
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
            g.get_value("wi.form1.l30").as_money(),
            Some(Money::from_dollars(40))
        );
        g.set_value("us.eic.n_children", Value::Integer(2));
        assert_eq!(
            g.get_value("wi.form1.l30").as_money(),
            Some(Money::from_dollars(110))
        );
        g.set_value("us.eic.n_children", Value::Integer(3));
        assert_eq!(
            g.get_value("wi.form1.l30").as_money(),
            Some(Money::from_dollars(340))
        );
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        assert_eq!(g.get_value("wi.form1.l30").as_money(), Some(Money::ZERO));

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
            g.get_value("wi.form1.l16a").as_money(),
            Some(Money::from_dollars(97))
        );
        assert_eq!(
            g.get_value("wi.form1.l16b").as_money(),
            Some(Money::from_dollars(53))
        );

        // Married Couple Credit with taxpayer & spouse W-2 wages
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
        g.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(10_000)));
        assert_eq!(
            g.get_value("wi.form1.l18").as_money(),
            Some(Money::from_dollars(300))
        );

        // Scope boundaries
        g.set_value("wi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l2a", Value::Money(Money::from_dollars(500)));
        g.set_value("us.schd.l7", Value::Money(Money::from_dollars(-1_000)));
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(5_000)));
        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        assert!(ids.contains(&"wi.residency".to_string()));
        assert!(ids.contains(&"wi.form1.l4".to_string()));
        assert!(ids.contains(&"wi.schsb.l5".to_string()));
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Wisconsin2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("form1", &g), Some(true));
        assert_eq!(m.form_required("wi.form1", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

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
}
