//! Ohio tax year 2025 module (`oh` — Form IT 1040, Schedule of Adjustments,
//! and Schedule of Credits).
//!
//! Implements TY2025 Ohio full-year resident individual income tax per
//! `research/specs/2025/oh/resident.md` and `crates/t4a-states-2025/params/oh.toml`:
//! - Federal AGI starting point (`IT 1040` line 1)
//! - Schedule of Adjustments (`oh.schadj.*`): non-Ohio municipal bond interest
//!   addition, state/local tax refund subtraction, 100% Social Security
//!   subtraction, U.S. government obligation interest subtraction
//! - Ohio MAGI and tiered personal/dependent exemptions (`$2,400`/`$2,150`/`$1,900`,
//!   eliminated at MAGI `>= $750,000`)
//! - TY2025 H.B. 96 nonbusiness progressive tax schedule (`0%`, `$342 + 2.750%`,
//!   `$2,394.32 + 3.125%` top rate over `$100,000`)
//! - Schedule of Credits (`oh.schcr.*`): `$20` exemption credit (`MAGI less exemptions < $30,000`),
//!   Retirement Income Credit (Table 2, `$0–$200`), `$50` Senior Citizen Credit,
//!   Joint Filing Credit (`20%/15%/10%/5%`, max `$650`), and `30%` nonrefundable Ohio EIC
//! - Ohio W-2 / 1099 / W-2G withholding and estimated payments
//! - Explicit `Unsupported` scope gates (`oh.scope`) for school district / municipal
//!   income taxes (`oh.local_tax_applicable` / `SD 100`), part-year/nonresident
//!   returns (`oh.residency`), Resident Credit (`oh.resident_credit`), Schedule of
//!   Business Income (`oh.business_income`), unsplit municipal interest
//!   (`oh.muni_interest`), and `oh.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    register_tier1_resident_interview, sum_state_1099_withholding, sum_state_w2_withholding,
};

/// The Ohio TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/oh.toml");

const TAX_YEAR: i32 = 2025;

const CITE_IT1040: &str = "oh-tax.it1040-bundle.2025; oh-tax.it1040-booklet.2025 pp.15-18";
const CITE_SCHADJ: &str = "oh-tax.it1040-bundle.2025 (Schedule of Adjustments); oh-tax.it1040-booklet.2025 pp.19-25; oh-leg.orc-5747-01.2025";
const CITE_EXEMPTIONS: &str =
    "oh-tax.it1040-booklet.2025 pp.8, 16-17, 40; oh-leg.orc-5747-025.2025";
const CITE_TAX: &str = "oh-tax.it1040-booklet.2025 p.18; oh-leg.orc-5747-02.2025 (ORC §5747.02(A)(3)(b), 2025 H.B. 96)";
const CITE_CREDITS: &str = "oh-tax.it1040-bundle.2025 (Schedule of Credits); oh-tax.it1040-booklet.2025 pp.28-30, 44; oh-leg.orc-5747-022.2025; oh-leg.orc-5747-05.2025";
const CITE_PAYMENTS: &str =
    "oh-tax.it1040-bundle.2025 (IT 1040 lines 14-26, Sch. WH); oh-tax.it1040-booklet.2025 p.17";
const CITE_SCOPE: &str =
    "oh-tax.it1040-booklet.2025 pp.13, 16, 19, 26-27, 33, 56-57; oh-tax.sd100-bundle.2025";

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

/// Verified TY2025 Ohio tax parameters from `params/oh.toml`.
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

/// Ohio TY2025 [`StateModule`] implementing Form IT 1040, Schedule of Adjustments,
/// and Schedule of Credits.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ohio2025;

impl StateModule for Ohio2025 {
    fn state_code(&self) -> &str {
        "oh"
    }

    fn display_name(&self) -> &str {
        "Ohio"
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
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("oh.summary.total_tax".into()),
            refund_or_owed_line: Some("oh.summary.refund_or_owed".into()),
            agi_line: Some("oh.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "it1040" | "oh.it1040" => Some(true),
            "schadj" | "oh.schadj" => {
                Some(m("oh.it1040.l2a") > Money::ZERO || m("oh.it1040.l2b") > Money::ZERO)
            }
            "schcr" | "oh.schcr" => Some(m("oh.it1040.l9") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("oh.it1040.l20")
            .as_money()
            .unwrap_or(Money::ZERO);
        // oh-tax.it1040-booklet.2025 pp.2, 5-6 ("Where Do I Mail My Return?") & oh-tax.it1040-bundle.2025 p.2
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
            "Assemble Ohio IT 1040 (pp.1-2), Schedule of Adjustments, Credits, Dependents, and Withholding.".into(),
            "Do not staple or paper clip pages together.".into(),
            "Attach copies of Forms W-2, W-2G, and 1099 showing Ohio income tax withheld.".into(),
            "Sign and date Ohio IT 1040 page 2 in black ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Ohio Treasurer of State\" and enclose Ohio Universal Payment Coupon (OUPC).".into(),
            );
            attachments.push(
                "Write the tax year, \"IT 1040\", and the last 4 digits of your SSN on the payment memo line.".into(),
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
                "oh.schadj.l13 + oh.schadj.l15 + oh.schadj.l16 + oh.schadj.l26",
                CITE_SCHADJ,
                &[
                    "oh.schadj.l13",
                    "oh.schadj.l15",
                    "oh.schadj.l16",
                    "oh.schadj.l26",
                ],
                |ctx| {
                    ctx.get_money("oh.schadj.l13")
                        + ctx.get_money("oh.schadj.l15")
                        + ctx.get_money("oh.schadj.l16")
                        + ctx.get_money("oh.schadj.l26")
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
                "l4_count * ($2,400 / $2,150 / $1,900 by MAGI; $0 if MAGI >= $750,000)",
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
                "TY2025 H.B. 96 schedule ($0 <= $26,050; $342 + 2.75% up to $100,000; $2,394.32 + 3.125% over $100,000)",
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
                "$50 if MAGI less exemptions < $100,000, age >= 65 on Dec 31, 2025, and no prior lump sum distribution credit",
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
                "min($650, tier_rate * oh.schcr.l11) if MFJ, MAGI < $750,000, and both spouses have >= $500 qualifying income",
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
                "30% * us.f1040.l27a",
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
                "oh.schcr.l40",
                "Total nonrefundable credits",
                "oh.schcr.l10 + oh.schcr.l36",
                CITE_CREDITS,
                &["oh.schcr.l10", "oh.schcr.l36"],
                |ctx| ctx.get_money("oh.schcr.l10") + ctx.get_money("oh.schcr.l36"),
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

            // Additional IT 1040 form header/printed-line nodes for PDF output
            for (suffix, match_val) in [
                ("resident", "full_year_resident"),
                ("part_year", "part_year_resident"),
                ("nonresident", "nonresident"),
            ] {
                node(
                    g,
                    format!("oh.it1040.l0.residency.tp.{suffix}"),
                    format!("Primary taxpayer residency checkbox: {suffix}"),
                    format!("oh.residency == {match_val}"),
                    CITE_IT1040,
                    &["oh.residency"],
                    move |ctx| {
                        let actual = ctx.get_str("oh.residency").unwrap_or("full_year_resident");
                        let actual = if actual.is_empty() {
                            "full_year_resident"
                        } else {
                            actual
                        };
                        Value::Bool(actual == match_val)
                    },
                )?;
                node(
                    g,
                    format!("oh.it1040.l0.residency.sp.{suffix}"),
                    format!("Spouse residency checkbox (if MFJ): {suffix}"),
                    format!("us.filing_status == \"mfj\" && oh.residency == {match_val}"),
                    CITE_IT1040,
                    &["us.filing_status", "oh.residency"],
                    move |ctx| {
                        let is_mfj = ctx.get_str("us.filing_status") == Some("mfj");
                        let actual = ctx.get_str("oh.residency").unwrap_or("full_year_resident");
                        let actual = if actual.is_empty() {
                            "full_year_resident"
                        } else {
                            actual
                        };
                        Value::Bool(is_mfj && actual == match_val)
                    },
                )?;
            }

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
                "oh.it1040.l0.claimed_as_dependent",
                "Someone else can claim you (or spouse if MFJ) as a dependent",
                "us.taxpayer.can_be_claimed_as_dependent || (mfj && us.spouse.can_be_claimed_as_dependent)",
                CITE_IT1040,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    let is_mfj = ctx.get_str("us.filing_status") == Some("mfj");
                    Value::Bool(
                        ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                            || (is_mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent")),
                    )
                },
            )?;
            node(
                g,
                "oh.it1040.l1.negative",
                "Line 1 minus sign indicator",
                "\"-\" if oh.it1040.l1 < 0, else \"\"",
                CITE_IT1040,
                &["oh.it1040.l1"],
                |ctx| {
                    Value::Text(if ctx.get_money("oh.it1040.l1") < Money::ZERO {
                        "-".into()
                    } else {
                        String::new()
                    })
                },
            )?;
            node(
                g,
                "oh.it1040.l3.negative",
                "Line 3 minus sign indicator",
                "\"-\" if oh.it1040.l3 < 0, else \"\"",
                CITE_IT1040,
                &["oh.it1040.l3"],
                |ctx| {
                    Value::Text(if ctx.get_money("oh.it1040.l3") < Money::ZERO {
                        "-".into()
                    } else {
                        String::new()
                    })
                },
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
            money_node(
                g,
                "oh.it1040.l7a",
                "Amount from line 7 on page 1",
                "oh.it1040.l7",
                CITE_IT1040,
                &["oh.it1040.l7"],
                |ctx| ctx.get_money("oh.it1040.l7"),
            )?;
            money_node(
                g,
                "oh.it1040.l11",
                "Interest penalty on underpayment of estimated tax",
                "$0 in Tier 1",
                CITE_IT1040,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "oh.it1040.l12",
                "Use tax due",
                "$0 in Tier 1",
                CITE_IT1040,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "oh.it1040.l16",
                "Refundable credits (Schedule of Credits line 47)",
                "$0 in Tier 1",
                CITE_IT1040,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "oh.it1040.l19",
                "Total payments on 2025 IT 1040 page 2 line 19",
                "oh.it1040.l17",
                CITE_PAYMENTS,
                &["oh.it1040.l17"],
                |ctx| ctx.get_money("oh.it1040.l17"),
            )?;
            money_node(
                g,
                "oh.it1040.l21",
                "Interest and penalty due on late filing or late payment",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "oh.it1040.l22",
                "Total amount due",
                "oh.it1040.l20 + oh.it1040.l21",
                CITE_PAYMENTS,
                &["oh.it1040.l20", "oh.it1040.l21"],
                |ctx| ctx.get_money("oh.it1040.l20") + ctx.get_money("oh.it1040.l21"),
            )?;
            money_node(
                g,
                "oh.it1040.l24",
                "Portion of overpayment credited to next year",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "oh.it1040.l25g",
                "Total charitable fund donations from overpayment",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                &[],
                |_ctx| Money::ZERO,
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

            // Tier 1 Scope Gate
            node(
                g,
                "oh.scope",
                "Ohio Tier 1 scope validation",
                "Enforces full-year resident IT 1040 scope and rejects school district/municipal taxes, IT RC, IT BUS, unsplit municipal interest, and oh.unsupported.* flags",
                CITE_SCOPE,
                &[
                    "oh.residency",
                    "oh.local_tax_applicable",
                    "oh.other_state_credit_claimed",
                    "oh.non_ohio_muni_interest",
                    "oh.ohio_muni_interest",
                    "oh.business_income.*",
                    "oh.unsupported.*",
                    "us.w2.*.**",
                    "us.f1040.l2a",
                    "us.sch1.l3",
                    "us.sch1.l5",
                    "us.sch1.l6",
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("oh.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Ohio returns (Form IT NRC) are outside Tier 1 scope",
                            vec!["oh.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("oh.local_tax_applicable") || is_ohio_local_w2_triggered(ctx) {
                        ctx.emit_unsupported(
                            "Ohio School District Income Tax (Form SD 100) and municipal income taxes (RITA/CCA) are outside Tier 1 scope",
                            vec!["oh.local_tax_applicable".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("oh.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Ohio Resident Credit for income taxes paid to another state (Form IT RC) is outside Tier 1 scope",
                            vec!["oh.resident_credit".into()],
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
                            "Ohio Schedule of Business Income (Form IT BUS / Business Income Deduction) is outside Tier 1 scope",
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

                    for (key, _) in ctx.query("oh.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Ohio Tier 1 scope"),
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
        register_tier1_resident_interview(registry, "oh", "Ohio", CITE_IT1040, true);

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
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "oh", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Ohio TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Ohio2025)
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
        m.register_rules(&mut graph).expect("oh register_rules");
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
        assert_eq!(
            p.nonbusiness_tax_brackets.zero_threshold,
            Money::from_dollars(26_050)
        );
        assert_eq!(p.nonbusiness_tax_brackets.schedule.len(), 3);
        assert_eq!(
            p.nonbusiness_tax_brackets.schedule[2].rate,
            Rate::percent("3.125").unwrap()
        );
        assert_eq!(p.exemptions.tier1_amount, Money::from_dollars(2_400));
        assert_eq!(p.exemptions.tier2_amount, Money::from_dollars(2_150));
        assert_eq!(p.exemptions.tier3_amount, Money::from_dollars(1_900));
        assert_eq!(p.joint_filing_credit.max_credit, Money::from_dollars(650));

        let bad = PARAMS_TOML.replace("zero_threshold", "zero_thresh");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn booklet_p18_tax_calculation_example() {
        let p = Params::load();
        assert_eq!(
            eval_nonbusiness_tax(Money::from_dollars(68_050), &p.nonbusiness_tax_brackets),
            Money::from_dollars(1_497)
        );
        assert_eq!(
            eval_nonbusiness_tax(Money::from_dollars(26_050), &p.nonbusiness_tax_brackets),
            Money::ZERO
        );
        assert_eq!(
            eval_nonbusiness_tax(Money::from_dollars(26_051), &p.nonbusiness_tax_brackets),
            Money::from_dollars(342)
        );
        assert_eq!(
            eval_nonbusiness_tax(Money::from_dollars(100_000), &p.nonbusiness_tax_brackets),
            Money::from_dollars(2_376)
        );
        assert_eq!(
            eval_nonbusiness_tax(Money::from_dollars(100_001), &p.nonbusiness_tax_brackets),
            Money::from_dollars(2_394)
        );
    }

    #[test]
    fn fixture_single_w2_withholding() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-single-w2-withholding.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_joint_credit() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-mfj-dependents-joint-credit.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_social_security_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-senior-social-security-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_interest() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-investor-treasury-interest.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_exemption_elim() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-high-earner-exemption-elim.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_school_district_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/oh/oh-school-district-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["oh.local_tax_applicable".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
