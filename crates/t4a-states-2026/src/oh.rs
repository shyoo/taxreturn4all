//! Ohio tax year 2026 module (`oh` — Form IT 1040, Schedule of Adjustments,
//! Schedule of Credits, Form IT NRC, and Form IT RC).
//!
//! Implements Tier 1 and Tier 2 Ohio individual income tax per
//! `research/specs/2026/oh/resident.md`, `research/specs/2026/oh/phase2.md`, and
//! `crates/t4a-states-2026/params/oh.toml`:
//! - Federal AGI starting point (`IT 1040` line 1: `us.f1040.l11b`, fallback `us.f1040.l11a`)
//! - Schedule of Adjustments (`oh.schadj.*`): non-Ohio municipal bond interest
//!   addition, `IN / KY / MI / PA / WV` nonresident reciprocity wage deduction (`line 14`),
//!   state/local tax refund subtraction, 100% Social Security subtraction, and
//!   U.S. government obligation interest subtraction
//! - Ohio MAGI and frozen TY2025–TY2026 personal/dependent exemptions
//!   (`$2,400`/`$2,150`/`$1,900` per H.B. 96 `§ 757.120(A)`), eliminated when
//!   `oh.magi.l3 >= $500,000` (`ORC § 5747.025`)
//! - TY2026 H.B. 96 flat `2.75%` nonbusiness schedule (`$0 <= $26,050`,
//!   `$332.00 + 2.75%` over `$26,050`, `ORC § 5747.02(A)(3)(c)`)
//! - Schedule of Credits (`oh.schcr.*`): Retirement Income Credit (Table 2,
//!   `$0–$200`), `$50` Senior Citizen Credit (`dob <= 1961-12-31`, `oh.magi.l5 < $100,000`),
//!   `$20` Exemption Credit (`oh.magi.l5 < $30,000`), Joint Filing Credit (`20%/15%/10%/5%`
//!   by `oh.magi.l5`, max `$650`, when `oh.magi.l3 < $500,000` per `ORC § 5747.05(E)(2)`),
//!   `30%` nonrefundable Ohio EIC (`ORC § 5747.71`), Nonresident Credit (`Form IT NRC` /
//!   `oh.schcr.l38`, 4-decimal truncated ratio), and Resident Credit (`Form IT RC` /
//!   `oh.schcr.l39`, 4-decimal truncated ratio, blocking nonresidents, reciprocal wages,
//!   local/foreign/territory taxes, and no-income-tax jurisdictions)
//! - Ohio W-2 / 1099 / W-2G withholding and estimated payments
//! - Explicit `Unsupported` scope gates for school district / municipal income
//!   taxes (`oh.local_tax`), mixed-residency joint spouses (`oh.nr.joint_resident_spouse`),
//!   Schedule of Business Income (`oh.business_income`), unsplit municipal interest
//!   (`oh.muni_interest`), lump-sum credits (`oh.lump_sum_credit`), and `oh.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio_truncated, deserialize_percent_rate,
    eval_proportional_ostc_truncated, is_wage_reciprocal, prorate_by_ratio,
    register_tier1_resident_interview, register_tier2_ostc_interview, sum_state_1099_withholding,
    sum_state_w2_wages, sum_state_w2_withholding,
};

/// The Ohio TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/oh.toml");

const TAX_YEAR: i32 = 2026;

const CITE_IT1040: &str = "oh-leg.orc-5747-02.2026; oh-leg.hb96-analysis.2026 pp.456-459; oh-tax.it1040-booklet.2025 pp.15-18 baseline";
const CITE_SCHADJ: &str = "oh-leg.orc-5747-01.2025; oh-leg.hb96-analysis.2026 p.446; oh-tax.it1040-booklet.2025 pp.19-25 baseline";
const CITE_EXEMPTIONS: &str = "oh-leg.orc-5747-025.2026; oh-leg.hb96-analysis.2026 p.457 (Section 757.120(A)); oh-tax.it1040-booklet.2025 pp.16-17 baseline";
const CITE_TAX: &str = "oh-leg.orc-5747-02.2026 (ORC § 5747.02(A)(3)(c)); oh-leg.hb96-analysis.2026 p.456; oh-tax.wht-pct.2026";
const CITE_CREDITS: &str = "oh-leg.orc-5747-05.2026; oh-leg.orc-5747-022.2026; oh-leg.orc-5747-055.2026; oh-leg.orc-5747-71.2026; oh-tax.it1040-booklet.2025 pp.28-33 baseline";
const CITE_ITNRC: &str = "oh-tax.itnrc.2025; oh-tax.it1040-booklet.2025 pp.20, 35; oh-tax.it1040-bundle.2025 Sch CR Line 38; oh-leg.orc-5747-05.2026";
const CITE_ITRC: &str = "oh-tax.itrc.2025; oh-tax.it1040-booklet.2025 p.40; oh-tax.it1040-bundle.2025 Sch CR Line 39; oh-leg.orc-5747-05.2026";
const CITE_PAYMENTS: &str = "oh-tax.it1040-bundle.2025 (IT 1040 lines 14-26, Sch. WH); oh-tax.it1040-booklet.2025 p.17 baseline";
const CITE_SCOPE: &str = "oh-leg.hb96-analysis.2026 pp.446, 456-463; oh-tax.it1040-booklet.2025 pp.13, 16, 19, 26-28, 33, 56-57 baseline; oh-tax.itnrc.2025 p.1";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonbusinessScheduleEntry {
    pub over: Money,
    pub up_to: Option<Money>,
    pub base: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonbusinessTaxBracketsParams {
    pub source: String,
    pub note: String,
    pub zero_threshold: Money,
    pub schedule: Vec<NonbusinessScheduleEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatusMoney {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessIncomeTaxParams {
    pub source: String,
    pub note: String,
    pub deduction_cap: ByStatusMoney,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub flat_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub tier1_max_magi: Money,
    pub tier1_amount: Money,
    pub tier2_max_magi: Money,
    pub tier2_amount: Money,
    pub tier3_max_magi_exclusive: Money,
    pub tier3_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionCreditParams {
    pub source: String,
    pub note: String,
    pub magi_less_exemptions_exclusive: Money,
    pub amount_per_exemption: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointFilingTier {
    pub max_magi_less_exemptions: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointFilingCreditParams {
    pub source: String,
    pub note: String,
    pub min_qualifying_income_per_spouse: Money,
    pub max_magi_exclusive: Money,
    pub max_credit: Money,
    pub tiers: Vec<JointFilingTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementTier {
    pub min_income: Money,
    pub max_income: Option<Money>,
    pub credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementIncomeCreditParams {
    pub source: String,
    pub note: String,
    pub max_magi_less_exemptions_exclusive: Money,
    pub tiers: Vec<RetirementTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeniorCitizenCreditParams {
    pub source: String,
    pub note: String,
    pub max_magi_less_exemptions_exclusive: Money,
    pub credit: Money,
    pub senior_age: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarnedIncomeCreditParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub percent_of_federal_eic: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportionmentParams {
    pub source: String,
    pub note: String,
    pub ratio_decimal_places: u32,
    pub truncate_without_rounding: bool,
    pub cap_at_one: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReciprocityParams {
    pub source: String,
    pub note: String,
    pub wage_reciprocity_states: Vec<String>,
}

/// Verified TY2026 Ohio tax parameters from `params/oh.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub nonbusiness_tax_brackets: NonbusinessTaxBracketsParams,
    pub business_income_tax: BusinessIncomeTaxParams,
    pub exemptions: ExemptionsParams,
    pub exemption_credit: ExemptionCreditParams,
    pub joint_filing_credit: JointFilingCreditParams,
    pub retirement_income_credit: RetirementIncomeCreditParams,
    pub senior_citizen_credit: SeniorCitizenCreditParams,
    pub earned_income_credit: EarnedIncomeCreditParams,
    pub apportionment: ApportionmentParams,
    pub reciprocity: ReciprocityParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/oh.toml"))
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

fn spouse_qualifying_income(ctx: &EvalContext, person: &str) -> Money {
    let override_id = format!("oh.{person}.qualifying_income");
    if !ctx.get(&override_id).is_absent() {
        return ctx.get_money(&override_id).non_negative();
    }

    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person {
            total += ctx.get_money(&format!("{base}.box1")).non_negative();
        }
    }
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7" | "S") {
                total += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }
    total
}

fn eval_nonbusiness_tax(taxable: Money, params: &NonbusinessTaxBracketsParams) -> Money {
    if taxable <= params.zero_threshold {
        return Money::ZERO;
    }
    for entry in &params.schedule {
        if taxable > entry.over && entry.up_to.is_none_or(|u| taxable <= u) {
            return (entry.base + (taxable - entry.over).mul_rate(entry.rate)).round_dollars();
        }
    }
    Money::ZERO
}

fn is_age_at_least(ctx: &EvalContext, dob_id: &str, min_age: i32) -> bool {
    ctx.get_date(dob_id)
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn is_ohio_local_w2_triggered(ctx: &EvalContext) -> bool {
    for base in doc_bases(ctx, "w2") {
        let state = ctx.get_str(&format!("{base}.box15")).unwrap_or("").trim();
        if !state.is_empty() && !state.eq_ignore_ascii_case("OH") {
            continue;
        }
        let has_local_tax = !ctx.get_money(&format!("{base}.box19")).is_zero();
        let has_locality = ctx
            .get_str(&format!("{base}.box20"))
            .is_some_and(|s| !s.trim().is_empty());
        if has_local_tax || has_locality {
            return true;
        }
    }
    false
}

fn is_active_unsupported_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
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
        match ctx.get_str("oh.residency") {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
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

struct ItrcEligibility {
    nonresident: bool,
    local_or_foreign_flag: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    reciprocal_wage: bool,
    other_state: String,
}

impl ItrcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("oh.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let nonresident = Residency::from_ctx(ctx) == Residency::Nonresident;
        let local_or_foreign_flag = ctx.get_bool("oh.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "OH"
        );
        let reciprocal_wage = !other_state.is_empty()
            && is_wage_reciprocal("oh", &other_state)
            && !ctx.get_bool("oh.ostc.non_wage_income");
        Self {
            nonresident,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            reciprocal_wage,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.nonresident
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
            || self.reciprocal_wage
    }
}

/// Ohio TY2026 [`StateModule`] implementing Form IT 1040, Schedule of Adjustments,
/// Schedule of Credits, Form IT NRC, and Form IT RC.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ohio2026;

impl StateModule for Ohio2026 {
    fn state_code(&self) -> &str {
        "oh"
    }

    fn display_name(&self) -> &str {
        "Ohio"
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
        Some("oh.it1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "oh.it1040",
                "Form IT 1040 — Ohio Individual Income Tax Return",
            ),
            StateFormMeta::new("oh.schadj", "Ohio Schedule of Adjustments"),
            StateFormMeta::new("oh.schcr", "Ohio Schedule of Credits"),
            StateFormMeta::new(
                "oh.itnrc",
                "Form IT NRC — Ohio Nonresident Credit Calculation",
            ),
            StateFormMeta::new("oh.itrc", "Form IT RC — Ohio Resident Credit Calculation"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("oh.summary.total_tax".into()),
            refund_or_owed_line: Some("oh.summary.refund_or_owed".into()),
            agi_line: Some("oh.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 IT 1040 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("oh.it1040.l20")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses carried from oh-tax.it1040-booklet.2025 pp.2, 5-6 pending 2026 IT 1040 release.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Ohio Department of Taxation".into(),
                "P.O. Box 2057".into(),
                "Columbus, OH 43270-2057".into(),
            ]
        } else {
            vec![
                "Ohio Department of Taxation".into(),
                "P.O. Box 2679".into(),
                "Columbus, OH 43270-2679".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Ohio IT 1040 PDF export is disabled pending 2026 OH-Tax form release."
                .into(),
            "Attach copies of Forms W-2, W-2G, and 1099 showing Ohio income tax withheld.".into(),
            "Mailing addresses carried from oh-tax.it1040-booklet.2025 pending 2026 IT 1040."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Ohio Treasurer of State\" and enclose Ohio Universal Payment Coupon (OUPC).".into(),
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
            // Form IT 1040 Line 1: Federal AGI
            money_node(
                g,
                "oh.it1040.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                CITE_IT1040,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            // Schedule of Adjustments (Additions & Deductions)
            money_node(
                g,
                "oh.schadj.l1",
                "Non-Ohio state and local municipal interest and dividends",
                "oh.non_ohio_muni_interest if present, or max(0, us.f1040.l2a - oh.ohio_muni_interest) if oh.ohio_muni_interest present, else $0",
                CITE_SCHADJ,
                &[
                    "oh.non_ohio_muni_interest",
                    "oh.ohio_muni_interest",
                    "us.f1040.l2a",
                ],
                |ctx| {
                    if !ctx.get("oh.non_ohio_muni_interest").is_absent() {
                        ctx.get_money("oh.non_ohio_muni_interest")
                            .non_negative()
                            .round_dollars()
                    } else if !ctx.get("oh.ohio_muni_interest").is_absent() {
                        (ctx.get_money("us.f1040.l2a") - ctx.get_money("oh.ohio_muni_interest"))
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "oh.schadj.l12",
                "Total Schedule of Adjustments additions",
                "oh.schadj.l1",
                CITE_SCHADJ,
                &["oh.schadj.l1"],
                |ctx| ctx.get_money("oh.schadj.l1"),
            )?;

            money_node(
                g,
                "oh.schadj.l13",
                "Business income deduction",
                "$0 in Tier 1 (business income emits Unsupported oh.business_income)",
                CITE_SCHADJ,
                &[],
                |_ctx| Money::ZERO,
            )?;

            let mut l14_deps = vec![
                "oh.residency",
                "oh.nr.domicile_state",
                "oh.schadj.l14_reciprocity_wages",
            ];
            l14_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "oh.schadj.l14",
                "Compensation earned in Ohio while resident of a reciprocity state",
                "oh.schadj.l14_reciprocity_wages if provided; else sum_state_w2_wages(\"OH\") when nonresident with IN/KY/MI/PA/WV domicile; else $0",
                CITE_SCHADJ,
                &l14_deps,
                |ctx| {
                    if !ctx.get("oh.schadj.l14_reciprocity_wages").is_absent() {
                        return ctx
                            .get_money("oh.schadj.l14_reciprocity_wages")
                            .non_negative()
                            .round_dollars();
                    }
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        && ctx
                            .get_str("oh.nr.domicile_state")
                            .is_some_and(|dom| is_wage_reciprocal("oh", dom))
                    {
                        sum_state_w2_wages(ctx, "OH")
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "oh.schadj.l15",
                "State and local income tax refunds",
                "us.sch1.l1",
                CITE_SCHADJ,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "oh.schadj.l16",
                "Taxable Social Security benefits deduction",
                "us.f1040.l6b",
                CITE_SCHADJ,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "oh.schadj.l26",
                "Exempt federal interest and dividends",
                "sum(us.1099-int.*.box3)",
                CITE_SCHADJ,
                &["us.1099-int.*.**"],
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "oh.schadj.l47",
                "Total Schedule of Adjustments deductions",
                "oh.schadj.l13 + oh.schadj.l14 + oh.schadj.l15 + oh.schadj.l16 + oh.schadj.l26",
                CITE_SCHADJ,
                &[
                    "oh.schadj.l13",
                    "oh.schadj.l14",
                    "oh.schadj.l15",
                    "oh.schadj.l16",
                    "oh.schadj.l26",
                ],
                |ctx| {
                    (ctx.get_money("oh.schadj.l13")
                        + ctx.get_money("oh.schadj.l14")
                        + ctx.get_money("oh.schadj.l15")
                        + ctx.get_money("oh.schadj.l16")
                        + ctx.get_money("oh.schadj.l26"))
                    .non_negative()
                },
            )?;

            // IT 1040 Lines 2a, 2b, 3 & MAGI Worksheet
            money_node(
                g,
                "oh.it1040.l2a",
                "Ohio Schedule of Adjustments additions",
                "oh.schadj.l12",
                CITE_IT1040,
                &["oh.schadj.l12"],
                |ctx| ctx.get_money("oh.schadj.l12"),
            )?;

            money_node(
                g,
                "oh.it1040.l2b",
                "Ohio Schedule of Adjustments deductions",
                "oh.schadj.l47",
                CITE_IT1040,
                &["oh.schadj.l47"],
                |ctx| ctx.get_money("oh.schadj.l47"),
            )?;

            money_node(
                g,
                "oh.it1040.l3",
                "Ohio adjusted gross income",
                "oh.it1040.l1 + oh.it1040.l2a - oh.it1040.l2b",
                CITE_IT1040,
                &["oh.it1040.l1", "oh.it1040.l2a", "oh.it1040.l2b"],
                |ctx| {
                    ctx.get_money("oh.it1040.l1") + ctx.get_money("oh.it1040.l2a")
                        - ctx.get_money("oh.it1040.l2b")
                },
            )?;

            money_node(
                g,
                "oh.magi.l3",
                "Ohio Modified Adjusted Gross Income (MAGI)",
                "oh.it1040.l3 + oh.schadj.l13",
                CITE_EXEMPTIONS,
                &["oh.it1040.l3", "oh.schadj.l13"],
                |ctx| ctx.get_money("oh.it1040.l3") + ctx.get_money("oh.schadj.l13"),
            )?;

            // Personal & Dependent Exemptions
            node(
                g,
                "oh.it1040.l4_count",
                "Number of Ohio personal and dependent exemptions",
                "Taxpayer (1 if not dependent) + spouse if MFJ (1 if not dependent) + dependents",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.dependents.total",
                    "us.dependents.count",
                    "oh.dependents.count",
                ],
                |ctx| {
                    let is_mfj = ctx.get_str("us.filing_status") == Some("mfj");
                    let tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let sp = i64::from(
                        is_mfj && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    let deps = if !ctx.get("oh.dependents.count").is_absent() {
                        ctx.get_integer("oh.dependents.count").max(0)
                    } else if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    };
                    Value::Integer(tp + sp + deps)
                },
            )?;

            let ex = params.exemptions.clone();
            money_node(
                g,
                "oh.it1040.l4",
                "Ohio personal and dependent exemption amount",
                "l4_count * ($2,400 / $2,150 / $1,900 by MAGI; $0 if MAGI >= $500,000)",
                ex.source.clone(),
                &["oh.magi.l3", "oh.it1040.l4_count"],
                move |ctx| {
                    let magi = ctx.get_money("oh.magi.l3");
                    let count = ctx.get_integer("oh.it1040.l4_count").max(0);
                    if magi >= ex.tier3_max_magi_exclusive || count == 0 {
                        return Money::ZERO;
                    }
                    let per_ex = if magi <= ex.tier1_max_magi {
                        ex.tier1_amount
                    } else if magi <= ex.tier2_max_magi {
                        ex.tier2_amount
                    } else {
                        ex.tier3_amount
                    };
                    Money::from_cents(count * per_ex.cents())
                },
            )?;

            money_node(
                g,
                "oh.magi.l5",
                "Ohio MAGI less exemptions",
                "max(0, oh.magi.l3 - oh.it1040.l4)",
                CITE_EXEMPTIONS,
                &["oh.magi.l3", "oh.it1040.l4"],
                |ctx| {
                    (ctx.get_money("oh.magi.l3") - ctx.get_money("oh.it1040.l4")).non_negative()
                },
            )?;

            // IT 1040 Lines 5-8c
            money_node(
                g,
                "oh.it1040.l5",
                "Ohio income tax base",
                "max(0, oh.it1040.l3 - oh.it1040.l4)",
                CITE_IT1040,
                &["oh.it1040.l3", "oh.it1040.l4"],
                |ctx| {
                    (ctx.get_money("oh.it1040.l3") - ctx.get_money("oh.it1040.l4")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l6",
                "Taxable business income",
                "$0 in Tier 1",
                CITE_IT1040,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "oh.it1040.l7",
                "Taxable nonbusiness income",
                "max(0, oh.it1040.l5 - oh.it1040.l6)",
                CITE_IT1040,
                &["oh.it1040.l5", "oh.it1040.l6"],
                |ctx| {
                    (ctx.get_money("oh.it1040.l5") - ctx.get_money("oh.it1040.l6")).non_negative()
                },
            )?;

            let nb = params.nonbusiness_tax_brackets.clone();
            money_node(
                g,
                "oh.it1040.l8a",
                "Nonbusiness income tax liability",
                "TY2026 H.B. 96 schedule ($0 <= $26,050; $332.00 + 2.75% over $26,050)",
                CITE_TAX,
                &["oh.it1040.l7"],
                move |ctx| eval_nonbusiness_tax(ctx.get_money("oh.it1040.l7"), &nb),
            )?;

            money_node(
                g,
                "oh.it1040.l8b",
                "Business income tax liability",
                "$0 in Tier 1",
                CITE_IT1040,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "oh.it1040.l8c",
                "Income tax liability before credits",
                "oh.it1040.l8a + oh.it1040.l8b",
                CITE_IT1040,
                &["oh.it1040.l8a", "oh.it1040.l8b"],
                |ctx| ctx.get_money("oh.it1040.l8a") + ctx.get_money("oh.it1040.l8b"),
            )?;

            // Schedule of Credits
            money_node(
                g,
                "oh.schcr.l1",
                "Tax liability before credits",
                "oh.it1040.l8c",
                CITE_CREDITS,
                &["oh.it1040.l8c"],
                |ctx| ctx.get_money("oh.it1040.l8c"),
            )?;

            let ret_cr = params.retirement_income_credit.clone();
            money_node(
                g,
                "oh.schcr.l2",
                "Retirement income credit",
                "Table 2 credit ($0-$200) if MAGI less exemptions < $100,000 and no prior lump sum credit",
                ret_cr.source.clone(),
                &[
                    "oh.magi.l5",
                    "oh.lump_sum_retirement_previously_claimed",
                    "us.f1040.l4b",
                    "us.f1040.l5b",
                ],
                move |ctx| {
                    if ctx.get_money("oh.magi.l5") >= ret_cr.max_magi_less_exemptions_exclusive
                        || ctx.get_bool("oh.lump_sum_retirement_previously_claimed")
                    {
                        return Money::ZERO;
                    }
                    let eligible_ret = (ctx.get_money("us.f1040.l4b").non_negative()
                        + ctx.get_money("us.f1040.l5b").non_negative())
                    .round_dollars();
                    for tier in &ret_cr.tiers {
                        if eligible_ret >= tier.min_income
                            && tier.max_income.is_none_or(|m| eligible_ret <= m)
                        {
                            return tier.credit;
                        }
                    }
                    Money::ZERO
                },
            )?;

            let sr_cr = params.senior_citizen_credit.clone();
            money_node(
                g,
                "oh.schcr.l4",
                "Senior citizen credit",
                "$50 if MAGI less exemptions < $100,000, age >= 65 on Dec 31, 2026 (dob <= 1961-12-31), and no prior lump sum distribution credit",
                sr_cr.source.clone(),
                &[
                    "oh.magi.l5",
                    "oh.lump_sum_distribution_previously_claimed",
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                ],
                move |ctx| {
                    if ctx.get_money("oh.magi.l5") >= sr_cr.max_magi_less_exemptions_exclusive
                        || ctx.get_bool("oh.lump_sum_distribution_previously_claimed")
                    {
                        return Money::ZERO;
                    }
                    let is_mfj = ctx.get_str("us.filing_status") == Some("mfj");
                    let eligible = is_age_at_least(ctx, "us.taxpayer.dob", sr_cr.senior_age)
                        || (is_mfj && is_age_at_least(ctx, "us.spouse.dob", sr_cr.senior_age));
                    if eligible { sr_cr.credit } else { Money::ZERO }
                },
            )?;

            let ex_cr = params.exemption_credit.clone();
            money_node(
                g,
                "oh.schcr.l9",
                "Exemption credit",
                "$20 * oh.it1040.l4_count if MAGI less exemptions < $30,000",
                ex_cr.source.clone(),
                &["oh.magi.l5", "oh.it1040.l4_count"],
                move |ctx| {
                    if ctx.get_money("oh.magi.l5") >= ex_cr.magi_less_exemptions_exclusive {
                        return Money::ZERO;
                    }
                    let count = ctx.get_integer("oh.it1040.l4_count").max(0);
                    Money::from_cents(count * ex_cr.amount_per_exemption.cents())
                },
            )?;

            money_node(
                g,
                "oh.schcr.l10",
                "Subtotal credits (lines 2-9)",
                "oh.schcr.l2 + oh.schcr.l4 + oh.schcr.l9",
                CITE_CREDITS,
                &["oh.schcr.l2", "oh.schcr.l4", "oh.schcr.l9"],
                |ctx| {
                    ctx.get_money("oh.schcr.l2")
                        + ctx.get_money("oh.schcr.l4")
                        + ctx.get_money("oh.schcr.l9")
                },
            )?;

            money_node(
                g,
                "oh.schcr.l11",
                "Tax less lines 2-9 credits",
                "max(0, oh.schcr.l1 - oh.schcr.l10)",
                CITE_CREDITS,
                &["oh.schcr.l1", "oh.schcr.l10"],
                |ctx| {
                    (ctx.get_money("oh.schcr.l1") - ctx.get_money("oh.schcr.l10")).non_negative()
                },
            )?;

            let jfc = params.joint_filing_credit.clone();
            money_node(
                g,
                "oh.schcr.l12",
                "Joint filing credit",
                "min($650, tier_rate * oh.schcr.l11) by oh.magi.l5 if MFJ, oh.magi.l3 < $500,000, and both spouses have >= $500 qualifying income",
                jfc.source.clone(),
                &[
                    "us.filing_status",
                    "oh.magi.l3",
                    "oh.magi.l5",
                    "oh.schcr.l11",
                    "oh.taxpayer.qualifying_income",
                    "oh.spouse.qualifying_income",
                    "us.w2.*.**",
                    "us.1099-r.*.**",
                ],
                move |ctx| {
                    if ctx.get_str("us.filing_status") != Some("mfj")
                        || ctx.get_money("oh.magi.l3") >= jfc.max_magi_exclusive
                    {
                        return Money::ZERO;
                    }
                    let tp_inc = spouse_qualifying_income(ctx, "taxpayer");
                    let sp_inc = spouse_qualifying_income(ctx, "spouse");
                    if tp_inc < jfc.min_qualifying_income_per_spouse
                        || sp_inc < jfc.min_qualifying_income_per_spouse
                    {
                        return Money::ZERO;
                    }
                    let magi_less_ex = ctx.get_money("oh.magi.l5");
                    let rate = jfc
                        .tiers
                        .iter()
                        .find(|t| magi_less_ex <= t.max_magi_less_exemptions)
                        .map_or(Rate::ZERO, |t| t.rate);
                    ctx.get_money("oh.schcr.l11")
                        .mul_rate(rate)
                        .round_dollars()
                        .min(jfc.max_credit)
                },
            )?;

            let eic_rate = params.earned_income_credit.percent_of_federal_eic;
            money_node(
                g,
                "oh.schcr.l13",
                "Ohio earned income credit",
                "30% * us.f1040.l27a (nonrefundable; capped only by remaining tax via l40 / ORC § 5747.98)",
                params.earned_income_credit.source.clone(),
                &["us.f1040.l27a"],
                move |ctx| {
                    ctx.get_money("us.f1040.l27a")
                        .non_negative()
                        .mul_rate(eic_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.schcr.l36",
                "Total additional credits",
                "oh.schcr.l12 + oh.schcr.l13",
                CITE_CREDITS,
                &["oh.schcr.l12", "oh.schcr.l13"],
                |ctx| ctx.get_money("oh.schcr.l12") + ctx.get_money("oh.schcr.l13"),
            )?;

            money_node(
                g,
                "oh.schcr.l37",
                "Tax less additional credits",
                "max(0, oh.schcr.l11 - oh.schcr.l36)",
                CITE_ITNRC,
                &["oh.schcr.l11", "oh.schcr.l36"],
                |ctx| {
                    (ctx.get_money("oh.schcr.l11") - ctx.get_money("oh.schcr.l36")).non_negative()
                },
            )?;

            // Form IT NRC (Nonresident / Part-Year Resident Credit)
            let mut itnrc_l1_deps = vec![
                "oh.residency",
                "oh.nr.domicile_state",
                "oh.itnrc.oh_wages",
                "oh.it1040.l1",
                "oh.schadj.l14",
            ];
            itnrc_l1_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "oh.itnrc.l1",
                "Ohio-sourced nonbusiness compensation (Form IT NRC Line 1 Col B)",
                "Nonresident: oh.itnrc.oh_wages (default $0 if reciprocal domicile else sum OH W-2 wages); Part-year: oh.itnrc.oh_wages (default sum OH W-2 wages, or l1 - schadj.l14 when no W-2 state codes); Full-year: $0",
                CITE_ITNRC,
                &itnrc_l1_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    if !ctx.get("oh.itnrc.oh_wages").is_absent() {
                        return ctx
                            .get_money("oh.itnrc.oh_wages")
                            .non_negative()
                            .round_dollars();
                    }
                    match res {
                        Residency::FullYear => Money::ZERO,
                        Residency::Nonresident => {
                            if ctx
                                .get_str("oh.nr.domicile_state")
                                .is_some_and(|dom| is_wage_reciprocal("oh", dom))
                            {
                                Money::ZERO
                            } else {
                                sum_state_w2_wages(ctx, "OH")
                                    .non_negative()
                                    .round_dollars()
                            }
                        }
                        Residency::PartYear => {
                            if has_any_w2_state_code(ctx) {
                                sum_state_w2_wages(ctx, "OH")
                                    .non_negative()
                                    .round_dollars()
                            } else {
                                (ctx.get_money("oh.it1040.l1") - ctx.get_money("oh.schadj.l14"))
                                    .non_negative()
                                    .round_dollars()
                            }
                        }
                    }
                },
            )?;

            money_node(
                g,
                "oh.itnrc.l9",
                "Form IT NRC Part A Ohio total (Col B, signed)",
                "oh.itnrc.l1 + oh.itnrc.oh_other_part_a for PY/NR ($0 for full-year)",
                CITE_ITNRC,
                &["oh.residency", "oh.itnrc.l1", "oh.itnrc.oh_other_part_a"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("oh.itnrc.l1") + ctx.get_money("oh.itnrc.oh_other_part_a"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.itnrc.l15",
                "Form IT NRC Part B resident-period nonbusiness total (Col B, signed)",
                "oh.itnrc.oh_part_b_resident_income for part-year ($0 for full-year or nonresident)",
                CITE_ITNRC,
                &["oh.residency", "oh.itnrc.oh_part_b_resident_income"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    ctx.get_money("oh.itnrc.oh_part_b_resident_income")
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.itnrc.l16",
                "Ohio Adjusted Gross Income (Form IT NRC Line 16)",
                "oh.it1040.l3",
                CITE_ITNRC,
                &["oh.it1040.l3"],
                |ctx| ctx.get_money("oh.it1040.l3"),
            )?;

            money_node(
                g,
                "oh.itnrc.l17",
                "Total income allocated and apportioned to Ohio",
                "max(0, oh.itnrc.l9 + oh.itnrc.l15)",
                CITE_ITNRC,
                &["oh.residency", "oh.itnrc.l9", "oh.itnrc.l15"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("oh.itnrc.l9") + ctx.get_money("oh.itnrc.l15")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.itnrc.l18",
                "Nonresident portion of Ohio Adjusted Gross Income",
                "max(0, oh.itnrc.l16 - oh.itnrc.l17) for PY/NR ($0 for full-year)",
                CITE_ITNRC,
                &["oh.residency", "oh.itnrc.l16", "oh.itnrc.l17"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("oh.itnrc.l16") - ctx.get_money("oh.itnrc.l17")).non_negative()
                },
            )?;

            let ratio_places = params.apportionment.ratio_decimal_places;
            let ratio_cap = params.apportionment.cap_at_one;
            node(
                g,
                "oh.itnrc.l19",
                "Nonresident allocation decimal (4 decimals truncated without rounding)",
                "clamp_unit(trunc_4(oh.itnrc.l18 / oh.itnrc.l16))",
                CITE_ITNRC,
                &["oh.residency", "oh.itnrc.l16", "oh.itnrc.l18"],
                move |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    let ratio = compute_apportionment_ratio_truncated(
                        ctx.get_money("oh.itnrc.l18"),
                        ctx.get_money("oh.itnrc.l16"),
                        ApportionmentRatioConfig {
                            decimal_places: ratio_places,
                            cap_at_one: ratio_cap,
                        },
                    );
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "oh.itnrc.l20",
                "Ohio nonresident credit (Form IT NRC Line 20)",
                "round_dollars(oh.schcr.l37 * oh.itnrc.l19) for PY/NR ($0 for full-year)",
                CITE_ITNRC,
                &["oh.residency", "oh.schcr.l37", "oh.itnrc.l19"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("oh.itnrc.l19").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("oh.schcr.l37"), ratio, true)
                },
            )?;

            money_node(
                g,
                "oh.schcr.l38",
                "Nonresident credit (Schedule of Credits Line 38)",
                "oh.itnrc.l20",
                CITE_ITNRC,
                &["oh.itnrc.l20"],
                |ctx| ctx.get_money("oh.itnrc.l20"),
            )?;

            // Form IT RC (Resident Credit for Income Taxes Paid to Another State or DC)
            money_node(
                g,
                "oh.itrc.l3",
                "Ohio Adjusted Gross Income (Form IT RC Line 3)",
                "oh.it1040.l3",
                CITE_ITRC,
                &["oh.it1040.l3"],
                |ctx| ctx.get_money("oh.it1040.l3"),
            )?;

            money_node(
                g,
                "oh.itrc.l1",
                "Resident Credit Column A qualifying income",
                "min(oh.itrc.l3, max(0, oh.ostc.qualifying_income)) if eligible and tax_paid > $0",
                CITE_ITRC,
                &[
                    "oh.residency",
                    "oh.other_state_credit_claimed",
                    "oh.ostc.other_state",
                    "oh.ostc.non_wage_income",
                    "oh.ostc.is_local_or_foreign",
                    "oh.ostc.qualifying_income",
                    "oh.ostc.tax_paid",
                    "oh.itrc.l3",
                ],
                |ctx| {
                    if !ctx.get_bool("oh.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    if ItrcEligibility::from_ctx(ctx).is_blocked() {
                        return Money::ZERO;
                    }
                    let tax_paid = ctx
                        .get_money("oh.ostc.tax_paid")
                        .non_negative()
                        .round_dollars();
                    if tax_paid <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let qual = ctx
                        .get_money("oh.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars();
                    qual.min(ctx.get_money("oh.itrc.l3").non_negative())
                },
            )?;

            money_node(
                g,
                "oh.itrc.l2",
                "Income tax paid to another state or D.C.",
                "max(0, oh.ostc.tax_paid) if eligible",
                CITE_ITRC,
                &[
                    "oh.residency",
                    "oh.other_state_credit_claimed",
                    "oh.ostc.other_state",
                    "oh.ostc.non_wage_income",
                    "oh.ostc.is_local_or_foreign",
                    "oh.ostc.tax_paid",
                ],
                |ctx| {
                    if !ctx.get_bool("oh.other_state_credit_claimed")
                        || ItrcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("oh.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            node(
                g,
                "oh.itrc.l4",
                "Resident Credit decimal (4 decimals truncated without rounding)",
                "clamp_unit(trunc_4(oh.itrc.l1 / oh.itrc.l3))",
                CITE_ITRC,
                &["oh.itrc.l1", "oh.itrc.l3"],
                move |ctx| {
                    let ratio = compute_apportionment_ratio_truncated(
                        ctx.get_money("oh.itrc.l1"),
                        ctx.get_money("oh.itrc.l3"),
                        ApportionmentRatioConfig {
                            decimal_places: ratio_places,
                            cap_at_one: ratio_cap,
                        },
                    );
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "oh.itrc.l5",
                "Ohio tax after Schedule of Credits Line 38",
                "max(0, oh.schcr.l37 - oh.schcr.l38)",
                CITE_ITRC,
                &["oh.schcr.l37", "oh.schcr.l38"],
                |ctx| {
                    (ctx.get_money("oh.schcr.l37") - ctx.get_money("oh.schcr.l38")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.itrc.l6",
                "Proportional Ohio Resident Credit limit",
                "round_dollars(oh.itrc.l5 * oh.itrc.l4)",
                CITE_ITRC,
                &[
                    "oh.residency",
                    "oh.other_state_credit_claimed",
                    "oh.ostc.other_state",
                    "oh.ostc.non_wage_income",
                    "oh.ostc.is_local_or_foreign",
                    "oh.itrc.l4",
                    "oh.itrc.l5",
                ],
                |ctx| {
                    if !ctx.get_bool("oh.other_state_credit_claimed")
                        || ItrcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("oh.itrc.l4").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("oh.itrc.l5"), ratio, true)
                },
            )?;

            money_node(
                g,
                "oh.itrc.l7",
                "Ohio resident credit (Form IT RC Line 7)",
                "min(oh.itrc.l2, oh.itrc.l6, oh.itrc.l5); $0 with Error if nonresident, reciprocal wages, local/foreign/territory, or no-tax state",
                CITE_ITRC,
                &[
                    "oh.residency",
                    "oh.other_state_credit_claimed",
                    "oh.ostc.other_state",
                    "oh.ostc.non_wage_income",
                    "oh.ostc.is_local_or_foreign",
                    "oh.itrc.l1",
                    "oh.itrc.l2",
                    "oh.itrc.l3",
                    "oh.itrc.l5",
                ],
                move |ctx| {
                    if !ctx.get_bool("oh.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = ItrcEligibility::from_ctx(ctx);
                    if elig.nonresident {
                        ctx.emit_error(
                            "Ohio Resident Credit (Form IT RC) is only available to full-year and part-year Ohio residents, not nonresidents",
                            vec![
                                "oh.other_state_credit_claimed".into(),
                                "oh.residency".into(),
                            ],
                            Some(CITE_ITRC.into()),
                        );
                    }
                    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["oh.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("oh.ostc.is_local_or_foreign".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("oh.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Ohio Form IT RC applies only to income taxes paid to another U.S. state or D.C., not local, municipal, foreign, or U.S. territory taxes",
                            ids,
                            Some(CITE_ITRC.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Ohio Form IT RC does not allow a resident credit for {} because it does not impose a broad-based individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "oh.ostc.other_state".into(),
                                "oh.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_ITRC.into()),
                        );
                    }
                    if elig.reciprocal_wage {
                        ctx.emit_error(
                            format!(
                                "Ohio has a wage reciprocity agreement with {}; Form IT RC credit is disallowed for wages unless oh.ostc.non_wage_income is true",
                                elig.other_state
                            ),
                            vec![
                                "oh.ostc.other_state".into(),
                                "oh.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_ITRC.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }

                    let ostc = eval_proportional_ostc_truncated(
                        ctx.get_money("oh.itrc.l1"),
                        ctx.get_money("oh.itrc.l3"),
                        ctx.get_money("oh.itrc.l5"),
                        ctx.get_money("oh.itrc.l2"),
                        OstcRatioConfig {
                            decimal_places: ratio_places,
                            round_credit_to_dollars: true,
                        },
                    );
                    ostc.credit.round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.schcr.l39",
                "Resident credit (Schedule of Credits Line 39)",
                "oh.itrc.l7",
                CITE_ITRC,
                &["oh.itrc.l7"],
                |ctx| ctx.get_money("oh.itrc.l7"),
            )?;

            money_node(
                g,
                "oh.schcr.l40",
                "Total nonrefundable credits",
                "min(oh.schcr.l1, oh.schcr.l10 + oh.schcr.l36 + oh.schcr.l38 + oh.schcr.l39)",
                CITE_CREDITS,
                &[
                    "oh.schcr.l1",
                    "oh.schcr.l10",
                    "oh.schcr.l36",
                    "oh.schcr.l38",
                    "oh.schcr.l39",
                ],
                |ctx| {
                    (ctx.get_money("oh.schcr.l10")
                        + ctx.get_money("oh.schcr.l36")
                        + ctx.get_money("oh.schcr.l38")
                        + ctx.get_money("oh.schcr.l39"))
                    .min(ctx.get_money("oh.schcr.l1"))
                },
            )?;

            // IT 1040 Lines 9-26
            money_node(
                g,
                "oh.it1040.l9",
                "Ohio nonrefundable credits",
                "oh.schcr.l40",
                CITE_IT1040,
                &["oh.schcr.l40"],
                |ctx| ctx.get_money("oh.schcr.l40"),
            )?;

            money_node(
                g,
                "oh.it1040.l10",
                "Tax liability after nonrefundable credits",
                "max(0, oh.it1040.l8c - oh.it1040.l9)",
                CITE_IT1040,
                &["oh.it1040.l8c", "oh.it1040.l9"],
                |ctx| {
                    (ctx.get_money("oh.it1040.l8c") - ctx.get_money("oh.it1040.l9")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l13",
                "Total Ohio tax liability",
                "oh.it1040.l10",
                CITE_IT1040,
                &["oh.it1040.l10"],
                |ctx| ctx.get_money("oh.it1040.l10"),
            )?;

            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "oh.it1040.l14",
                "Ohio income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G OH state withholding",
                CITE_PAYMENTS,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "OH") + sum_state_1099_withholding(ctx, "OH"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l15",
                "Estimated and extension payments",
                "oh.estimated_payments",
                CITE_PAYMENTS,
                &["oh.estimated_payments"],
                |ctx| {
                    ctx.get_money("oh.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l17",
                "Total Ohio tax payments",
                "oh.it1040.l14 + oh.it1040.l15",
                CITE_PAYMENTS,
                &["oh.it1040.l14", "oh.it1040.l15"],
                |ctx| ctx.get_money("oh.it1040.l14") + ctx.get_money("oh.it1040.l15"),
            )?;

            money_node(
                g,
                "oh.it1040.l20",
                "Ohio tax due",
                "max(0, oh.it1040.l13 - oh.it1040.l17)",
                CITE_PAYMENTS,
                &["oh.it1040.l13", "oh.it1040.l17"],
                |ctx| {
                    (ctx.get_money("oh.it1040.l13") - ctx.get_money("oh.it1040.l17")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l23",
                "Ohio overpayment",
                "max(0, oh.it1040.l17 - oh.it1040.l13)",
                CITE_PAYMENTS,
                &["oh.it1040.l17", "oh.it1040.l13"],
                |ctx| {
                    (ctx.get_money("oh.it1040.l17") - ctx.get_money("oh.it1040.l13")).non_negative()
                },
            )?;

            money_node(
                g,
                "oh.it1040.l26",
                "Ohio refund",
                "oh.it1040.l23",
                CITE_PAYMENTS,
                &["oh.it1040.l23"],
                |ctx| ctx.get_money("oh.it1040.l23"),
            )?;

            // Additional IT 1040 header / structural nodes
            node(
                g,
                "oh.it1040.l0.filing.single_hoh_qss",
                "Filing status checkbox: Single, Head of household, or Qualifying surviving spouse",
                "us.filing_status in [single, hoh, qss]",
                CITE_IT1040,
                &["us.filing_status"],
                |ctx| {
                    let st = ctx.get_str("us.filing_status").unwrap_or("single");
                    Value::Bool(matches!(st, "" | "single" | "hoh" | "qss"))
                },
            )?;
            node(
                g,
                "oh.it1040.l0.filing.mfj",
                "Filing status checkbox: Married filing jointly",
                "us.filing_status == \"mfj\"",
                CITE_IT1040,
                &["us.filing_status"],
                |ctx| Value::Bool(ctx.get_str("us.filing_status") == Some("mfj")),
            )?;
            node(
                g,
                "oh.it1040.l0.filing.mfs",
                "Filing status checkbox: Married filing separately",
                "us.filing_status == \"mfs\"",
                CITE_IT1040,
                &["us.filing_status"],
                |ctx| Value::Bool(ctx.get_str("us.filing_status") == Some("mfs")),
            )?;
            node(
                g,
                "oh.it1040.l4.count",
                "Number of Ohio personal and dependent exemptions (printed line alias)",
                "oh.it1040.l4_count",
                CITE_EXEMPTIONS,
                &["oh.it1040.l4_count"],
                |ctx| Value::Integer(ctx.get_integer("oh.it1040.l4_count")),
            )?;

            // Summary Nodes
            money_node(
                g,
                "oh.summary.agi",
                "Ohio adjusted gross income",
                "oh.it1040.l3",
                CITE_IT1040,
                &["oh.it1040.l3"],
                |ctx| ctx.get_money("oh.it1040.l3"),
            )?;

            money_node(
                g,
                "oh.summary.total_tax",
                "Total Ohio individual income tax",
                "oh.it1040.l13",
                CITE_IT1040,
                &["oh.it1040.l13"],
                |ctx| ctx.get_money("oh.it1040.l13"),
            )?;

            money_node(
                g,
                "oh.summary.refund_or_owed",
                "Ohio refund or amount owed",
                "oh.it1040.l17 - oh.it1040.l13",
                CITE_PAYMENTS,
                &["oh.it1040.l17", "oh.it1040.l13"],
                |ctx| ctx.get_money("oh.it1040.l17") - ctx.get_money("oh.it1040.l13"),
            )?;

            // Tier 2 Scope Gate
            node(
                g,
                "oh.scope",
                "Ohio Tier 2 scope validation",
                "Enforces supported Ohio residency values and rejects mixed-residency joint spouse IT NRC, school district/municipal taxes, IT BUS, unsplit municipal interest, lump-sum credits, and oh.unsupported.* flags",
                CITE_SCOPE,
                &[
                    "oh.residency",
                    "oh.nr.joint_resident_spouse",
                    "oh.local_tax_applicable",
                    "oh.non_ohio_muni_interest",
                    "oh.ohio_muni_interest",
                    "oh.business_income.*",
                    "oh.lump_sum_credit_claimed",
                    "oh.unsupported.*",
                    "us.w2.*.**",
                    "us.f1040.l2a",
                    "us.sch1.l3",
                    "us.sch1.l5",
                    "us.sch1.l6",
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("oh.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            "Unrecognized Ohio residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["oh.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("oh.nr.joint_resident_spouse")
                        && ctx
                            .get_str("oh.residency")
                            .is_some_and(|res| !res.trim().is_empty() && res != "full_year_resident")
                    {
                        ctx.emit_unsupported(
                            "Ohio Form IT NRC joint return with one full-year Ohio resident spouse and one part-year/nonresident spouse is outside Tier 2 scope",
                            vec!["oh.nr.joint_resident_spouse".into()],
                            Some(CITE_ITNRC.into()),
                        );
                    }

                    if ctx.get_bool("oh.local_tax_applicable") || is_ohio_local_w2_triggered(ctx) {
                        ctx.emit_unsupported(
                            "Ohio School District Income Tax (Form SD 100) and municipal income taxes (RITA/CCA) are outside Tier 2 scope",
                            vec!["oh.local_tax".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    let has_business = !ctx.get_money("us.sch1.l3").is_zero()
                        || !ctx.get_money("us.sch1.l5").is_zero()
                        || !ctx.get_money("us.sch1.l6").is_zero()
                        || ctx.query("oh.business_income.*").iter().any(|(_, v)| {
                            v.as_bool() == Some(true)
                                || v.as_money().is_some_and(|m| !m.is_zero())
                        });
                    if has_business {
                        ctx.emit_unsupported(
                            "Ohio Schedule of Business Income (Form IT BUS / Business Income Deduction) is outside Tier 2 scope",
                            vec!["oh.business_income".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("oh.non_ohio_muni_interest").is_absent()
                        && ctx.get("oh.ohio_muni_interest").is_absent()
                    {
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) must be split between Ohio and non-Ohio municipal bonds on Schedule of Adjustments line 1",
                            vec!["oh.muni_interest".into()],
                            Some(CITE_SCHADJ.into()),
                        );
                    }

                    if ctx.get_bool("oh.lump_sum_credit_claimed") {
                        ctx.emit_unsupported(
                            "Ohio lump-sum retirement and distribution credits are outside Tier 2 scope",
                            vec!["oh.lump_sum_credit".into()],
                            Some(CITE_CREDITS.into()),
                        );
                    }

                    for (key, val) in ctx.query("oh.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Ohio Tier 2 scope"),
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
        register_tier1_resident_interview(registry, "oh", "Ohio", CITE_IT1040, true);
        register_tier2_ostc_interview(registry, "oh", "Ohio", CITE_ITRC);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("oh.residency").as_str() == Some("nonresident")
        }
        fn is_part_year(g: &Graph) -> bool {
            g.get_value("oh.residency").as_str() == Some("part_year_resident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("oh.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("oh.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "oh.nr.domicile_state",
                QuestionKind::Text,
                "oh",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS postal code of your domicile state (triggers IN/KY/MI/PA/WV wage reciprocity on Schedule of Adjustments line 14 when set).")
            .with_condition(is_nonresident)
            .with_citation(CITE_ITNRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.nr.joint_resident_spouse",
                QuestionKind::Bool,
                "oh",
                "Filing jointly with one full-year Ohio resident spouse",
            )
            .with_help("Check if filing Married Filing Jointly where one spouse is a full-year Ohio resident and the other is a part-year resident or nonresident.")
            .with_condition(|g| {
                is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
            })
            .with_citation(CITE_ITNRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.schadj.l14_reciprocity_wages",
                QuestionKind::Money,
                "oh",
                "Ohio wages earned while resident of IN, KY, MI, PA, or WV (Schedule of Adjustments line 14)",
            )
            .with_help("Optional override for Ohio compensation eligible for the interstate reciprocity deduction; defaults to Ohio W-2 wages for nonresidents domiciled in IN, KY, MI, PA, or WV.")
            .with_condition(is_pynr)
            .with_citation(CITE_SCHADJ),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.itnrc.oh_wages",
                QuestionKind::Money,
                "oh",
                "Ohio-sourced nonbusiness compensation (Form IT NRC Line 1 Col B)",
            )
            .with_help("Override for Ohio-sourced W-2 wages in Column B; defaults to Ohio W-2 wages ($0 for nonresidents with IN/KY/MI/PA/WV reciprocity).")
            .with_condition(is_pynr)
            .with_citation(CITE_ITNRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.itnrc.oh_other_part_a",
                QuestionKind::Money,
                "oh",
                "Net Part A Ohio-sourced nonbusiness income/adjustments (Form IT NRC Lines 2-8 Col B)",
            )
            .with_help("Net Ohio-sourced nonbusiness capital gains, rents/royalties, lottery/gaming winnings, and Ohio Part A additions/deductions excluding Line 1 wages.")
            .with_condition(is_pynr)
            .with_citation(CITE_ITNRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.itnrc.oh_part_b_resident_income",
                QuestionKind::Money,
                "oh",
                "Part B Ohio-resident-period nonbusiness income (Form IT NRC Lines 10-14 Col B)",
            )
            .with_help("Net resident-period interest, dividends, taxable pensions, unemployment, and other nonbusiness income minus resident-period federal deductions (part-year residents only).")
            .with_condition(is_part_year)
            .with_citation(CITE_ITNRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.ostc.non_wage_income",
                QuestionKind::Bool,
                "oh",
                "Other-state income from IN, KY, MI, PA, or WV is non-wage income",
            )
            .with_help("Ohio Form IT RC disallows resident credits on W-2 compensation earned in IN, KY, MI, PA, or WV unless the taxed income is non-wage income.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_ITRC),
        );

        registry.register_question(
            QuestionDef::new(
                "oh.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "oh",
                "Tax was paid to a city, local jurisdiction, foreign country/province, or U.S. territory",
            )
            .with_help("Ohio Form IT RC applies only to individual income taxes paid to another U.S. state or Washington, D.C., not local, foreign, or territory taxes.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_ITRC),
        );

        for (fact, kind, label, help, cite) in [
            (
                "oh.non_ohio_muni_interest",
                QuestionKind::Money,
                "Non-Ohio state or municipal bond interest",
                "Tax-exempt interest from obligations of states or local governments other than Ohio included in Form 1040 line 2a (Schedule of Adjustments line 1).",
                CITE_SCHADJ,
            ),
            (
                "oh.ohio_muni_interest",
                QuestionKind::Money,
                "Ohio state or municipal bond interest",
                "Tax-exempt interest from Ohio state or local government obligations included in Form 1040 line 2a (exempt from Ohio income tax).",
                CITE_SCHADJ,
            ),
            (
                "oh.dependents.count",
                QuestionKind::Count,
                "Override number of Ohio dependent exemptions",
                "Optional override for qualifying dependents claimed on Ohio IT 1040 line 4; defaults to federal dependents count.",
                CITE_EXEMPTIONS,
            ),
            (
                "oh.taxpayer.qualifying_income",
                QuestionKind::Money,
                "Taxpayer Ohio qualifying income override (Joint Filing Credit)",
                "Optional override for taxpayer qualifying income included in Ohio AGI for the Joint Filing Credit.",
                CITE_CREDITS,
            ),
            (
                "oh.spouse.qualifying_income",
                QuestionKind::Money,
                "Spouse Ohio qualifying income override (Joint Filing Credit)",
                "Optional override for spouse qualifying income included in Ohio AGI for the Joint Filing Credit.",
                CITE_CREDITS,
            ),
            (
                "oh.lump_sum_retirement_previously_claimed",
                QuestionKind::Bool,
                "Previously claimed Ohio lump sum retirement credit",
                "Check if you previously claimed the Ohio lump sum retirement credit on a prior year's return.",
                CITE_CREDITS,
            ),
            (
                "oh.lump_sum_distribution_previously_claimed",
                QuestionKind::Bool,
                "Previously claimed Ohio lump sum distribution credit",
                "Check if you previously claimed the Ohio lump sum distribution credit on a prior year's return.",
                CITE_CREDITS,
            ),
            (
                "oh.lump_sum_credit_claimed",
                QuestionKind::Bool,
                "Claiming Ohio lump sum retirement or distribution credit in 2026",
                "Check if claiming an Ohio lump sum retirement or distribution credit for TY2026.",
                CITE_CREDITS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "oh", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Ohio TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Ohio2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("oh", module().as_ref());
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
            let val = graph.get_value(line_id);
            let actual = match val {
                Value::Money(m) => {
                    if m.cents() % 100 == 0 {
                        (m.cents() / 100).to_string()
                    } else {
                        m.to_string()
                    }
                }
                Value::Integer(i) => i.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Text(s) | Value::Enum(s) => s.clone(),
                Value::Date(d) => d.to_string(),
                other => format!("{other:?}"),
            };
            assert_eq!(
                &actual, expected_str,
                "line {line_id} mismatch in {} (val={val:?})",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_verify_ty2026_hb96_updates() {
        let p = Params::load();
        assert_eq!(
            p.nonbusiness_tax_brackets.zero_threshold,
            Money::from_dollars(26_050)
        );
        assert_eq!(p.nonbusiness_tax_brackets.schedule.len(), 2);
        assert_eq!(
            p.nonbusiness_tax_brackets.schedule[1].base,
            Money::from_dollars(332)
        );
        assert_eq!(
            p.nonbusiness_tax_brackets.schedule[1].rate,
            Rate::percent("2.750").unwrap()
        );
        assert_eq!(p.exemptions.tier1_amount, Money::from_dollars(2_400));
        assert_eq!(p.exemptions.tier2_amount, Money::from_dollars(2_150));
        assert_eq!(p.exemptions.tier3_amount, Money::from_dollars(1_900));
        assert_eq!(
            p.exemptions.tier3_max_magi_exclusive,
            Money::from_dollars(500_000)
        );
        assert_eq!(
            p.joint_filing_credit.max_magi_exclusive,
            Money::from_dollars(500_000)
        );
        assert_eq!(p.joint_filing_credit.max_credit, Money::from_dollars(650));
        assert_eq!(p.apportionment.ratio_decimal_places, 4);
        assert!(p.apportionment.truncate_without_rounding);
        assert!(p.apportionment.cap_at_one);
        assert_eq!(
            p.reciprocity.wage_reciprocity_states,
            vec!["in", "ky", "mi", "pa", "wv"]
        );

        let bad = PARAMS_TOML.replace("zero_threshold", "zero_thresh");
        assert!(Params::parse(&bad).is_err());
        let bad_app = PARAMS_TOML.replace("truncate_without_rounding", "truncate_bad");
        assert!(Params::parse(&bad_app).is_err());
    }

    #[test]
    fn ty2026_worked_examples_and_500k_cliff() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("oh.it1040", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Example 1: Single, $65,000 FAGI, $1,500 withholding -> $1,344 tax, +$156 refund
        g.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(65_000)));
        g.set_value("us.w2.0.box15", Value::Text("OH".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_500)));
        assert_eq!(
            g.get_value("oh.it1040.l4").as_money(),
            Some(Money::from_dollars(2_150))
        );
        assert_eq!(
            g.get_value("oh.summary.total_tax").as_money(),
            Some(Money::from_dollars(1_344))
        );
        assert_eq!(
            g.get_value("oh.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(156))
        );

        // Example 3: High-earner MFJ, $260k + $260k = $520,000, 2 dependents -> $500k cliff eliminates ex & JFC -> $13,916
        let mut g_high = Graph::new();
        m.register_rules(&mut g_high).unwrap();
        g_high.recompute_all();
        g_high.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g_high.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_high.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(520_000)));
        g_high.set_value("us.dependents.total", Value::Integer(2));
        g_high.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g_high.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(260_000)));
        g_high.set_value("us.w2.1.owner", Value::Text("spouse".into()));
        g_high.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(260_000)));
        assert_eq!(
            g_high.get_value("oh.it1040.l4").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_high.get_value("oh.schcr.l12").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_high.get_value("oh.summary.total_tax").as_money(),
            Some(Money::from_dollars(13_916))
        );

        // Example 4: Senior Single (dob 1960-06-15, age 66 in 2026), $31k wages -> $402 - $70 = $332
        let mut g_sr = Graph::new();
        m.register_rules(&mut g_sr).unwrap();
        g_sr.recompute_all();
        g_sr.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g_sr.set_value("us.filing_status", Value::Enum("single".into()));
        g_sr.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 6, 15)));
        g_sr.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(31_000)));
        assert_eq!(
            g_sr.get_value("oh.schcr.l4").as_money(),
            Some(Money::from_dollars(50))
        );
        assert_eq!(
            g_sr.get_value("oh.schcr.l9").as_money(),
            Some(Money::from_dollars(20))
        );
        assert_eq!(
            g_sr.get_value("oh.summary.total_tax").as_money(),
            Some(Money::from_dollars(332))
        );

        // 30% uncapped EIC (ORC § 5747.71): $5,000 federal EIC -> $1,500 OH EIC capped at tax liability
        g_sr.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(5_000)));
        assert_eq!(
            g_sr.get_value("oh.schcr.l13").as_money(),
            Some(Money::from_dollars(1_500))
        );
        assert_eq!(
            g_sr.get_value("oh.schcr.l40").as_money(),
            Some(Money::from_dollars(402))
        );
        assert_eq!(
            g_sr.get_value("oh.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn oh_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/oh/oh-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-mfj-joint-credit.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-high-earner-500k-cliff.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-senior-credits.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-local-tax-boundary.toml"),
                vec!["oh.local_tax".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-nonresident-reciprocity-mi.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/oh/oh-resident-itrc-ny.toml"),
                vec![],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            assert_eq!(
                unsup, expected_unsup,
                "unsupported mismatch in {}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_oh_graph() -> Graph {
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
        assert!(form_ids.contains(&"oh.schcr".to_string()));
        assert!(form_ids.contains(&"oh.itnrc".to_string()));
        assert!(form_ids.contains(&"oh.itrc".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "oh.residency",
            "oh.nr.domicile_state",
            "oh.nr.joint_resident_spouse",
            "oh.schadj.l14_reciprocity_wages",
            "oh.itnrc.oh_wages",
            "oh.itnrc.oh_other_part_a",
            "oh.itnrc.oh_part_b_resident_income",
            "oh.other_state_credit_claimed",
            "oh.ostc.other_state",
            "oh.ostc.qualifying_income",
            "oh.ostc.tax_paid",
            "oh.ostc.non_wage_income",
            "oh.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        // Verify conditional interview visibility
        let mut g = setup_oh_graph();
        g.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g.set_value("oh.other_state_credit_claimed", Value::Bool(false));
        let page_fy = reg.get_page(Some("oh"), &g).unwrap();
        let fy_facts: Vec<&str> = page_fy.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"oh.nr.domicile_state"));
        assert!(!fy_facts.contains(&"oh.itnrc.oh_part_b_resident_income"));
        assert!(!fy_facts.contains(&"oh.ostc.non_wage_income"));

        g.set_value("oh.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let page_nr = reg.get_page(Some("oh"), &g).unwrap();
        let nr_facts: Vec<&str> = page_nr.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"oh.nr.domicile_state"));
        assert!(nr_facts.contains(&"oh.nr.joint_resident_spouse"));
        assert!(nr_facts.contains(&"oh.itnrc.oh_wages"));
        assert!(!nr_facts.contains(&"oh.itnrc.oh_part_b_resident_income"));

        g.set_value("oh.residency", Value::Enum("part_year_resident".into()));
        g.set_value("oh.other_state_credit_claimed", Value::Bool(true));
        let page_py = reg.get_page(Some("oh"), &g).unwrap();
        let py_facts: Vec<&str> = page_py.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!py_facts.contains(&"oh.nr.domicile_state"));
        assert!(py_facts.contains(&"oh.itnrc.oh_part_b_resident_income"));
        assert!(py_facts.contains(&"oh.ostc.non_wage_income"));
        assert!(py_facts.contains(&"oh.ostc.is_local_or_foreign"));
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_oh_source() {
        let mut g = setup_oh_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("oh.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(65_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(65_000)));

        assert_eq!(g.get_value("oh.it1040.l3").as_money(), Some(d(65_000)));
        assert_eq!(g.get_value("oh.it1040.l4").as_money(), Some(d(2_150)));
        assert_eq!(g.get_value("oh.it1040.l8c").as_money(), Some(d(1_344)));
        assert_eq!(g.get_value("oh.itnrc.l17").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("oh.itnrc.l19").as_rate(), Some(Rate::ONE));
        assert_eq!(g.get_value("oh.schcr.l38").as_money(), Some(d(1_344)));
        assert_eq!(
            g.get_value("oh.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_2_nonresident_mixed_tx_and_oh_w2() {
        let mut g = setup_oh_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("oh.residency", Value::Enum("nonresident".into()));
        g.set_value("oh.nr.domicile_state", Value::Text("TX".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("OH".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert_eq!(g.get_value("oh.it1040.l3").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("oh.it1040.l4").as_money(), Some(d(1_900)));
        assert_eq!(g.get_value("oh.it1040.l7").as_money(), Some(d(98_100)));
        assert_eq!(g.get_value("oh.it1040.l8c").as_money(), Some(d(2_313)));
        assert_eq!(g.get_value("oh.itnrc.l17").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("oh.itnrc.l18").as_money(), Some(d(60_000)));
        assert_eq!(
            g.get_value("oh.itnrc.l19").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(g.get_value("oh.schcr.l38").as_money(), Some(d(1_388)));
        assert_eq!(g.get_value("oh.summary.total_tax").as_money(), Some(d(925)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_3_nonresident_reciprocity_mi_and_all_five_states() {
        for dom in ["IN", "KY", "MI", "PA", "WV"] {
            let mut g = setup_oh_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("oh.residency", Value::Enum("nonresident".into()));
            g.set_value("oh.nr.domicile_state", Value::Text(dom.into()));
            g.set_value("us.f1040.l11b", Value::Money(d(65_000)));
            g.set_value("us.w2.0.box15", Value::Text("OH".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
            g.set_value("us.w2.1.box15", Value::Text(dom.into()));
            g.set_value("us.w2.1.box16", Value::Money(d(25_000)));

            assert_eq!(g.get_value("oh.schadj.l14").as_money(), Some(d(40_000)));
            assert_eq!(g.get_value("oh.schadj.l47").as_money(), Some(d(40_000)));
            assert_eq!(g.get_value("oh.it1040.l3").as_money(), Some(d(25_000)));
            assert_eq!(g.get_value("oh.it1040.l7").as_money(), Some(d(22_600)));
            assert_eq!(g.get_value("oh.it1040.l8c").as_money(), Some(Money::ZERO));
            assert_eq!(g.get_value("oh.itnrc.l1").as_money(), Some(Money::ZERO));
            assert_eq!(
                g.get_value("oh.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );
        }

        // Explicit oh.schadj.l14_reciprocity_wages override applies even if domicile_state unset
        let mut g_ovr = setup_oh_graph();
        g_ovr.set_value("us.filing_status", Value::Enum("single".into()));
        g_ovr.set_value("oh.residency", Value::Enum("nonresident".into()));
        g_ovr.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        g_ovr.set_value("oh.schadj.l14_reciprocity_wages", Value::Money(d(30_000)));
        assert_eq!(g_ovr.get_value("oh.schadj.l14").as_money(), Some(d(30_000)));
        assert_eq!(g_ovr.get_value("oh.it1040.l3").as_money(), Some(d(50_000)));
    }

    #[test]
    fn phase2_worked_example_4_resident_itrc_ny_and_four_decimal_truncation() {
        let mut g = setup_oh_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g.set_value("oh.other_state_credit_claimed", Value::Bool(true));
        g.set_value("oh.ostc.other_state", Value::Text("NY".into()));
        g.set_value("oh.ostc.qualifying_income", Value::Money(d(20_000)));
        g.set_value("oh.ostc.tax_paid", Value::Money(d(900)));

        assert_eq!(g.get_value("oh.it1040.l3").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("oh.it1040.l4").as_money(), Some(d(2_150)));
        assert_eq!(g.get_value("oh.it1040.l7").as_money(), Some(d(57_850)));
        assert_eq!(g.get_value("oh.it1040.l8c").as_money(), Some(d(1_207)));
        assert_eq!(
            g.get_value("oh.itrc.l4").as_rate(),
            Some(Rate::new(3333, 10_000))
        );
        assert_eq!(g.get_value("oh.itrc.l6").as_money(), Some(d(402)));
        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(d(402)));
        assert_eq!(g.get_value("oh.schcr.l39").as_money(), Some(d(402)));
        assert_eq!(g.get_value("oh.summary.total_tax").as_money(), Some(d(805)));

        // 4-decimal truncation without rounding: 20,000 / 30,000 -> 0.6666 (NOT 0.6667!)
        let mut g_trunc = setup_oh_graph();
        g_trunc.set_value("us.filing_status", Value::Enum("single".into()));
        g_trunc.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g_trunc.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g_trunc.set_value("oh.other_state_credit_claimed", Value::Bool(true));
        g_trunc.set_value("oh.ostc.other_state", Value::Text("NY".into()));
        g_trunc.set_value("oh.ostc.qualifying_income", Value::Money(d(20_000)));
        g_trunc.set_value("oh.ostc.tax_paid", Value::Money(d(900)));
        assert_eq!(
            g_trunc.get_value("oh.itrc.l4").as_rate(),
            Some(Rate::new(6666, 10_000))
        );

        // Same 4-decimal truncation on IT NRC Line 19: 20,000 / 30,000 -> 0.6666 (NOT 0.6667!)
        let mut g_nrc = setup_oh_graph();
        g_nrc.set_value("us.filing_status", Value::Enum("single".into()));
        g_nrc.set_value("oh.residency", Value::Enum("nonresident".into()));
        g_nrc.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g_nrc.set_value("us.w2.0.box15", Value::Text("OH".into()));
        g_nrc.set_value("us.w2.0.box16", Value::Money(d(10_000)));
        g_nrc.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_nrc.set_value("us.w2.1.box16", Value::Money(d(20_000)));
        assert_eq!(g_nrc.get_value("oh.itnrc.l18").as_money(), Some(d(20_000)));
        assert_eq!(g_nrc.get_value("oh.itnrc.l16").as_money(), Some(d(30_000)));
        assert_eq!(
            g_nrc.get_value("oh.itnrc.l19").as_rate(),
            Some(Rate::new(6666, 10_000))
        );
    }

    #[test]
    fn itrc_reciprocity_local_foreign_no_tax_and_nonresident_guards() {
        // Reciprocal state wages (MI) blocked with Error + $0 until non_wage_income = true
        let mut g = setup_oh_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g.set_value("oh.other_state_credit_claimed", Value::Bool(true));
        g.set_value("oh.ostc.other_state", Value::Text("MI".into()));
        g.set_value("oh.ostc.qualifying_income", Value::Money(d(20_000)));
        g.set_value("oh.ostc.tax_paid", Value::Money(d(900)));

        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("oh.schcr.l39").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "oh.ostc.other_state")
        }));

        g.set_value("oh.ostc.non_wage_income", Value::Bool(true));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );
        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(d(402)));
        assert_eq!(g.get_value("oh.summary.total_tax").as_money(), Some(d(805)));

        // is_local_or_foreign = true emits Error + $0
        g.set_value("oh.ostc.other_state", Value::Text("NY".into()));
        g.set_value("oh.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "oh.ostc.is_local_or_foreign")
        }));

        // No-tax state (TX) emits Error + $0
        g.set_value("oh.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("oh.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "oh.ostc.other_state")
        }));

        // Nonresident claiming Form IT RC emits Error + $0
        g.set_value("oh.residency", Value::Enum("nonresident".into()));
        g.set_value("oh.ostc.other_state", Value::Text("NY".into()));
        assert_eq!(g.get_value("oh.itrc.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "oh.other_state_credit_claimed")
        }));
    }

    #[test]
    fn joint_resident_spouse_unsupported_and_part_year_mixed_return() {
        // joint_resident_spouse = true on PY/NR emits Unsupported oh.nr.joint_resident_spouse
        let mut g_joint = setup_oh_graph();
        g_joint.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_joint.set_value("oh.residency", Value::Enum("part_year_resident".into()));
        g_joint.set_value("oh.nr.joint_resident_spouse", Value::Bool(true));
        assert!(g_joint.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "oh.nr.joint_resident_spouse")
        }));

        // Full-year resident with flag does not emit Unsupported
        g_joint.set_value("oh.residency", Value::Enum("full_year_resident".into()));
        assert!(
            !g_joint
                .get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported)
        );

        // Part-year mixed return: OH W-2 $30k + NY W-2 $20k + Part B resident interest $10k (FAGI $60k)
        let mut g_py = setup_oh_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("oh.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g_py.set_value("us.w2.0.box15", Value::Text("OH".into()));
        g_py.set_value("us.w2.0.box16", Value::Money(d(30_000)));
        g_py.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_py.set_value("us.w2.1.box16", Value::Money(d(20_000)));
        g_py.set_value(
            "oh.itnrc.oh_part_b_resident_income",
            Value::Money(d(10_000)),
        );
        assert_eq!(g_py.get_value("oh.itnrc.l1").as_money(), Some(d(30_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l15").as_money(), Some(d(10_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l17").as_money(), Some(d(40_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l18").as_money(), Some(d(20_000)));
        assert_eq!(
            g_py.get_value("oh.itnrc.l19").as_rate(),
            Some(Rate::new(3333, 10_000))
        );
        // IT 1040 l8c = $1,207; NR credit = round(1207 * 0.3333) = $402; total tax = $805
        assert_eq!(g_py.get_value("oh.schcr.l38").as_money(), Some(d(402)));
        assert_eq!(
            g_py.get_value("oh.summary.total_tax").as_money(),
            Some(d(805))
        );

        // Signed Part A / Part B losses offset before non-negative floor on l17
        g_py.set_value("oh.itnrc.oh_other_part_a", Value::Money(d(-5_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l9").as_money(), Some(d(25_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l17").as_money(), Some(d(35_000)));
        g_py.set_value("oh.itnrc.oh_other_part_a", Value::Money(d(-45_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l9").as_money(), Some(d(-15_000)));
        assert_eq!(g_py.get_value("oh.itnrc.l17").as_money(), Some(Money::ZERO));

        // PY fallback when NO W-2 has state code: defaults oh.itnrc.l1 to (l1 - schadj.l14).non_negative()
        let mut g_py_nostate = setup_oh_graph();
        g_py_nostate.set_value("us.filing_status", Value::Enum("single".into()));
        g_py_nostate.set_value("oh.residency", Value::Enum("part_year_resident".into()));
        g_py_nostate.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        assert_eq!(
            g_py_nostate.get_value("oh.itnrc.l1").as_money(),
            Some(d(50_000))
        );
    }
}
