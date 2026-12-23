//! Iowa tax year 2025 module (`Form IA 1040` and `Schedule 1`).
//!
//! Implements Tier 1 full-year resident Iowa individual income tax (`3.8%` flat rate on
//! `ia.ia1040.l4` starting from Federal Taxable Income, `SF 2442` / `Iowa Code § 422.5(1)(a)`)
//! with IA 1040 Schedule 1 modifications (U.S. government interest, Social Security, age 55+
//! qualifying retirement income exclusion), Step 3 exemption credits, and mandatory `Unsupported`
//! boundary guards for School District/EMS Surtax (`ia.school_district_surtax`), part-year or
//! nonresident returns (`ia.nonresident`), out-of-state tax credit (`ia.other_state_credit`), and
//! low-income alternate tax / tax reduction worksheet (`ia.alternate_tax`).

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

/// The Iowa TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ia.toml");

const IA1040_CITE: &str = "ia-dor.ia1040.2025; ia-dor.ia1040-instructions.2025 pp.3, 9-10";
const IA1040_SCH1_CITE: &str = "ia-dor.ia1040.2025 Schedule 1; ia-dor.ia1040-instructions.2025 pp.64-68; ia-leg.code-422-7.2025";
const IA1040_STEP3_CITE: &str =
    "ia-dor.ia1040.2025 Step 3; ia-dor.ia1040-instructions.2025 p.8; ia-leg.code-422-12.2025";
const IA1040_PMT_CITE: &str =
    "ia-dor.ia1040.2025 lines 28-37; ia-dor.ia1040-instructions.2025 pp.53-55";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub starting_point: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionCreditsParams {
    pub source: String,
    pub personal_single_mfs_qss: Money,
    pub personal_mfj_hoh: Money,
    pub age_65_or_blind_each: Money,
    pub dependent_each: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub social_security_exempt: bool,
    pub us_govt_interest_exempt: bool,
    pub retirement_exclusion_age_min: i32,
    pub retirement_exclusion_full: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowIncomeThresholdsParams {
    pub source: String,
    pub single_mfs: Money,
    pub single_mfs_65_plus: Money,
    pub mfj_hoh_qss: Money,
    pub mfj_hoh_qss_65_plus: Money,
    pub dependent_filer_single: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub alternate_tax_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalSurtaxParams {
    pub source: String,
    pub tier1_supported: bool,
}

/// Verified TY2025 Iowa tax parameters from `params/ia.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub exemption_credits: ExemptionCreditsParams,
    pub modifications: ModificationsParams,
    pub low_income_thresholds: LowIncomeThresholdsParams,
    pub local_surtax: LocalSurtaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ia.toml"))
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

fn filing_status<'a>(ctx: &'a EvalContext<'_>) -> &'a str {
    ctx.get_str("us.filing_status").unwrap_or("single")
}

/// Iowa Step 3b checks age 65+ on or before January 1, 2026 (`dob <= 1961-01-01`).
fn is_age_65_by_jan1_2026(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2026, 1, 1) >= 65)
}

fn federal_agi(ctx: &EvalContext) -> Money {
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

fn qualifies_for_retirement_exclusion(
    ctx: &EvalContext,
    person: &str,
    age_min: i32,
    is_surviving_spouse: bool,
) -> bool {
    let age_ok = ctx
        .get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2025, 12, 31) >= age_min);
    let disabled = ctx.get_bool(&format!("us.{person}.is_disabled"));
    age_ok || disabled || is_surviving_spouse
}

fn compute_retirement_exclusion(ctx: &EvalContext, age_min: i32) -> Money {
    let is_mfj = filing_status(ctx) == "mfj";
    let surviving_spouse =
        ctx.get_bool("ia.taxpayer.is_surviving_spouse") || filing_status(ctx) == "qss";

    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        if code.to_ascii_uppercase().contains('D') {
            continue;
        }
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        let eligible = match owner {
            "taxpayer" => {
                qualifies_for_retirement_exclusion(ctx, "taxpayer", age_min, surviving_spouse)
            }
            "spouse" if is_mfj => {
                qualifies_for_retirement_exclusion(ctx, "spouse", age_min, surviving_spouse)
            }
            _ => false,
        };
        if eligible {
            total += ctx.get_money(&format!("{base}.box2a")).non_negative();
        }
    }
    total += ctx.get_money("ia.rrb_benefits").non_negative();
    total.round_dollars()
}

/// Iowa TY2025 [`StateModule`] (`Form IA 1040`).
#[derive(Debug, Clone, Default)]
pub struct Iowa2025;

impl StateModule for Iowa2025 {
    fn state_code(&self) -> &str {
        "ia"
    }

    fn display_name(&self) -> &str {
        "Iowa"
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
        Some("ia.ia1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ia.ia1040",
                "Form IA 1040 — Iowa Individual Income Tax Return",
            ),
            StateFormMeta::new("ia.sch1", "IA 1040 Schedule 1 — Iowa Modifications"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ia.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ia.summary.refund_or_owed".to_string()),
            agi_line: Some("ia.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "ia1040" | "ia.ia1040" => Some(true),
            "sch1" | "ia.sch1" => Some(m("ia.ia1040.l3") != Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ia.ia1040.l34")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ia-dor.ia1040-instructions.2025 p.95 ("Where to File")
        let mailing_address = vec![
            "Iowa Income Tax - Document Processing".into(),
            "P.O. Box 9187".into(),
            "Des Moines, IA 50306-9187".into(),
        ];
        let mut attachments = vec![
            "Attach copies of all W-2 and 1099 statements showing Iowa tax withheld.".into(),
            "Include IA 1040 Schedule 1 and a complete copy of federal Form 1040.".into(),
            "Sign and date Form IA 1040 page 6 (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Iowa Department of Revenue\" with your SSN on it.".into(),
            );
            attachments.push(
                "Enclose Form IA 1040V payment voucher loose in the envelope; do not staple payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        let rate = p.flat_tax.rate;
        let rate_cite = p.flat_tax.source.clone();
        let ec = p.exemption_credits.clone();
        let ret_age_min = p.modifications.retirement_exclusion_age_min;
        let low_inc = p.low_income_thresholds.clone();
        let surtax_cite = p.local_surtax.source.clone();

        graph.register_batch(|g| {
            // Lines 1a-1f, 2: Federal income, deductions, and FTI starting point
            money_node(
                g,
                "ia.ia1040.l1a",
                "Federal total income",
                "us.f1040.l9",
                IA1040_CITE,
                &["us.f1040.l9"],
                |ctx| ctx.get_money("us.f1040.l9").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1b",
                "Federal adjustments to income",
                "us.f1040.l10",
                IA1040_CITE,
                &["us.f1040.l10"],
                |ctx| ctx.get_money("us.f1040.l10").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1c",
                "Federal adjusted gross income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                IA1040_CITE,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| federal_agi(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1d",
                "Standard or itemized deductions",
                "us.f1040.l12e",
                IA1040_CITE,
                &["us.f1040.l12e"],
                |ctx| ctx.get_money("us.f1040.l12e").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1e",
                "Qualified business income deduction",
                "us.f1040.l13a",
                IA1040_CITE,
                &["us.f1040.l13a"],
                |ctx| ctx.get_money("us.f1040.l13a").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1f",
                "Enhanced Deduction for Seniors (Schedule 1-A line 37)",
                "us.sch1a.l37",
                IA1040_CITE,
                &["us.sch1a.l37"],
                |ctx| ctx.get_money("us.sch1a.l37").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l2",
                "Federal taxable income",
                "us.f1040.l15 if > 0, else us.f1040.l11a - l12e - l13a - l13b",
                IA1040_CITE,
                &[
                    "us.f1040.l15",
                    "us.f1040.l11b",
                    "us.f1040.l11a",
                    "us.f1040.l12e",
                    "us.f1040.l13a",
                    "us.f1040.l13b",
                ],
                |ctx| {
                    let l15 = ctx.get_money("us.f1040.l15");
                    if l15 > Money::ZERO {
                        l15.round_dollars()
                    } else {
                        (federal_agi(ctx)
                            - ctx.get_money("us.f1040.l12e")
                            - ctx.get_money("us.f1040.l13a")
                            - ctx.get_money("us.f1040.l13b"))
                        .round_dollars()
                    }
                },
            )?;

            // Schedule 1 modifications
            money_node(
                g,
                "ia.sch1.l1b",
                "U.S. government securities interest subtraction",
                "sum(us.1099-int.*.box3) net of us.schb.l3",
                IA1040_SCH1_CITE,
                &["us.1099-int.*.box3", "us.schb.l3"],
                |ctx| {
                    (ctx.sum_money("us.1099-int.*.box3") - ctx.get_money("us.schb.l3"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.sch1.l5b",
                "Social Security benefits subtraction",
                "us.f1040.l6b",
                IA1040_SCH1_CITE,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ia.sch1.l7b",
                "IRA/Pension/Railroad Retirement exclusion",
                "Qualifying 1099-R box 2a (excl. code D) for age 55+/disabled/surviving spouse + RRB",
                IA1040_SCH1_CITE,
                &[
                    "us.filing_status",
                    "us.1099-r.*.**",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_disabled",
                    "us.spouse.is_disabled",
                    "ia.taxpayer.is_surviving_spouse",
                    "ia.rrb_benefits",
                ],
                move |ctx| compute_retirement_exclusion(ctx, ret_age_min),
            )?;

            money_node(
                g,
                "ia.sch1.l21",
                "Net Iowa modifications",
                "-(ia.sch1.l1b + ia.sch1.l5b + ia.sch1.l7b)",
                IA1040_SCH1_CITE,
                &["ia.sch1.l1b", "ia.sch1.l5b", "ia.sch1.l7b"],
                |ctx| {
                    -(ctx.get_money("ia.sch1.l1b")
                        + ctx.get_money("ia.sch1.l5b")
                        + ctx.get_money("ia.sch1.l7b"))
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l3",
                "Net Iowa modifications",
                "ia.sch1.l21",
                IA1040_CITE,
                &["ia.sch1.l21"],
                |ctx| ctx.get_money("ia.sch1.l21"),
            )?;

            money_node(
                g,
                "ia.ia1040.l4",
                "Iowa taxable income",
                "ia.ia1040.l2 + ia.ia1040.l3",
                IA1040_CITE,
                &["ia.ia1040.l2", "ia.ia1040.l3"],
                |ctx| ctx.get_money("ia.ia1040.l2") + ctx.get_money("ia.ia1040.l3"),
            )?;

            money_node(
                g,
                "ia.ia1040.l5",
                "Iowa tax",
                "max(0, ia.ia1040.l4) * 3.8%",
                rate_cite,
                &["ia.ia1040.l4"],
                move |ctx| eval_flat_tax(ctx.get_money("ia.ia1040.l4"), rate).round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l6",
                "Iowa lump-sum tax",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l7",
                "Total tax",
                "ia.ia1040.l5 + ia.ia1040.l6",
                IA1040_CITE,
                &["ia.ia1040.l5", "ia.ia1040.l6"],
                |ctx| ctx.get_money("ia.ia1040.l5") + ctx.get_money("ia.ia1040.l6"),
            )?;

            // Step 3 exemption credits
            let p_single = ec.personal_single_mfs_qss;
            let p_mfj_hoh = ec.personal_mfj_hoh;
            money_node(
                g,
                "ia.step3.a",
                "Personal exemption credit",
                "$80 if mfj or hoh, else $40",
                IA1040_STEP3_CITE,
                &["us.filing_status"],
                move |ctx| {
                    if matches!(filing_status(ctx), "mfj" | "hoh") {
                        p_mfj_hoh
                    } else {
                        p_single
                    }
                },
            )?;

            let age_blind_each = ec.age_65_or_blind_each;
            money_node(
                g,
                "ia.step3.b",
                "Additional 65+ or blind exemption credit",
                "$20 * count of (age 65+ on/before Jan 1, 2026 or blind)",
                IA1040_STEP3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                ],
                move |ctx| {
                    let is_mfj = filing_status(ctx) == "mfj";
                    let count = i64::from(is_age_65_by_jan1_2026(ctx, "taxpayer"))
                        + i64::from(ctx.get_bool("us.taxpayer.is_blind"))
                        + if is_mfj {
                            i64::from(is_age_65_by_jan1_2026(ctx, "spouse"))
                                + i64::from(ctx.get_bool("us.spouse.is_blind"))
                        } else {
                            0
                        };
                    Money::from_cents(count * age_blind_each.cents())
                },
            )?;

            let dep_each = ec.dependent_each;
            money_node(
                g,
                "ia.step3.c",
                "Dependent exemption credit",
                "$40 * us.dependents.count",
                IA1040_STEP3_CITE,
                &["us.dependents.count"],
                move |ctx| {
                    let count = ctx.get_integer("us.dependents.count").max(0);
                    Money::from_cents(count * dep_each.cents())
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l8",
                "Total exemption credit",
                "ia.step3.a + ia.step3.b + ia.step3.c",
                IA1040_STEP3_CITE,
                &["ia.step3.a", "ia.step3.b", "ia.step3.c"],
                |ctx| {
                    ctx.get_money("ia.step3.a")
                        + ctx.get_money("ia.step3.b")
                        + ctx.get_money("ia.step3.c")
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l9",
                "Tuition and textbook credit",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l10",
                "Other nonrefundable Iowa credits",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l11",
                "Total Credits",
                "ia.ia1040.l8 + ia.ia1040.l9 + ia.ia1040.l10",
                IA1040_CITE,
                &["ia.ia1040.l8", "ia.ia1040.l9", "ia.ia1040.l10"],
                |ctx| {
                    ctx.get_money("ia.ia1040.l8")
                        + ctx.get_money("ia.ia1040.l9")
                        + ctx.get_money("ia.ia1040.l10")
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l12",
                "Balance after nonrefundable credits",
                "max(0, ia.ia1040.l7 - ia.ia1040.l11)",
                IA1040_CITE,
                &["ia.ia1040.l7", "ia.ia1040.l11"],
                |ctx| (ctx.get_money("ia.ia1040.l7") - ctx.get_money("ia.ia1040.l11")).non_negative(),
            )?;

            money_node(
                g,
                "ia.ia1040.l18",
                "Balance after out-of-state and IA 148 credits",
                "ia.ia1040.l12",
                IA1040_CITE,
                &["ia.ia1040.l12"],
                |ctx| ctx.get_money("ia.ia1040.l12"),
            )?;

            money_node(
                g,
                "ia.ia1040.l19",
                "School district / EMS surtax",
                "$0 when Tier 1 in scope (local surtax Unsupported)",
                surtax_cite.clone(),
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l20",
                "Total state tax and local surtax",
                "ia.ia1040.l18 + ia.ia1040.l19",
                IA1040_CITE,
                &["ia.ia1040.l18", "ia.ia1040.l19"],
                |ctx| ctx.get_money("ia.ia1040.l18") + ctx.get_money("ia.ia1040.l19"),
            )?;

            money_node(
                g,
                "ia.ia1040.l21",
                "Contributions",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l22",
                "Total state tax, local tax, and contributions",
                "ia.ia1040.l20 + ia.ia1040.l21",
                IA1040_CITE,
                &["ia.ia1040.l20", "ia.ia1040.l21"],
                |ctx| ctx.get_money("ia.ia1040.l20") + ctx.get_money("ia.ia1040.l21"),
            )?;

            // Payments & Balance
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ia.ia1040.l28",
                "Iowa income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G IA state withholding",
                IA1040_PMT_CITE,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "IA") + sum_state_1099_withholding(ctx, "IA"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l29",
                "Estimated and other payments",
                "ia.estimated_payments",
                IA1040_PMT_CITE,
                &["ia.estimated_payments"],
                |ctx| {
                    ctx.get_money("ia.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l30",
                "Total refundable credits and payments",
                "ia.ia1040.l28 + ia.ia1040.l29",
                IA1040_PMT_CITE,
                &["ia.ia1040.l28", "ia.ia1040.l29"],
                |ctx| ctx.get_money("ia.ia1040.l28") + ctx.get_money("ia.ia1040.l29"),
            )?;

            money_node(
                g,
                "ia.ia1040.l31a",
                "Amount overpaid",
                "max(0, ia.ia1040.l30 - ia.ia1040.l22)",
                IA1040_PMT_CITE,
                &["ia.ia1040.l30", "ia.ia1040.l22"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l30") - ctx.get_money("ia.ia1040.l22")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l32",
                "Amount refunded",
                "ia.ia1040.l31a",
                IA1040_PMT_CITE,
                &["ia.ia1040.l31a"],
                |ctx| ctx.get_money("ia.ia1040.l31a"),
            )?;

            money_node(
                g,
                "ia.ia1040.l34",
                "Amount of tax you owe",
                "max(0, ia.ia1040.l22 - ia.ia1040.l30)",
                IA1040_PMT_CITE,
                &["ia.ia1040.l22", "ia.ia1040.l30"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l22") - ctx.get_money("ia.ia1040.l30")).non_negative()
                },
            )?;

            // Summary nodes
            money_node(
                g,
                "ia.summary.agi",
                "Iowa Federal AGI reference",
                "ia.ia1040.l1c",
                IA1040_CITE,
                &["ia.ia1040.l1c"],
                |ctx| ctx.get_money("ia.ia1040.l1c"),
            )?;

            money_node(
                g,
                "ia.summary.taxable_income",
                "Iowa taxable income",
                "max(0, ia.ia1040.l4)",
                IA1040_CITE,
                &["ia.ia1040.l4"],
                |ctx| ctx.get_money("ia.ia1040.l4").non_negative(),
            )?;

            money_node(
                g,
                "ia.summary.total_tax",
                "Iowa total tax after credits",
                "ia.ia1040.l20",
                IA1040_CITE,
                &["ia.ia1040.l20"],
                |ctx| ctx.get_money("ia.ia1040.l20"),
            )?;

            money_node(
                g,
                "ia.summary.refund_or_owed",
                "Iowa refund or amount owed",
                "ia.ia1040.l30 - ia.ia1040.l22",
                IA1040_PMT_CITE,
                &["ia.ia1040.l30", "ia.ia1040.l22"],
                |ctx| ctx.get_money("ia.ia1040.l30") - ctx.get_money("ia.ia1040.l22"),
            )?;

            // Scope gate
            let low_inc_cite = low_inc.source.clone();
            node(
                g,
                "ia.scope",
                "Iowa Tier 1 scope validation",
                "Validates full-year resident status, surtax boundary, other-state credits, low-income alternate tax boundary, and unsupported flags",
                IA1040_CITE,
                &[
                    "ia.residency",
                    "ia.local_tax_applicable",
                    "ia.other_state_credit_claimed",
                    "ia.unsupported.*",
                    "ia.ia1040.l12",
                    "ia.ia1040.l4",
                    "ia.ia1040.l1d",
                    "ia.ia1040.l1e",
                    "ia.ia1040.l1f",
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.can_be_claimed_as_dependent",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("ia.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Iowa returns (Schedule IA 126) are outside Tier 1 scope",
                            vec!["ia.nonresident".to_string()],
                            Some(IA1040_CITE.to_string()),
                        );
                    }

                    if ctx.get_bool("ia.local_tax_applicable") {
                        ctx.emit_unsupported(
                            "Iowa School District Surtax and county EMS Surtax (IA 1040 line 19) are outside Tier 1 scope",
                            vec!["ia.school_district_surtax".to_string()],
                            Some(surtax_cite.clone()),
                        );
                    }

                    if ctx.get_bool("ia.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Iowa Schedule IA 130 out-of-state tax credit is outside Tier 1 scope",
                            vec!["ia.other_state_credit".to_string()],
                            Some("ia-dor.ia1040-instructions.2025 p.24".to_string()),
                        );
                    }

                    let reg_tax = ctx.get_money("ia.ia1040.l12");
                    if reg_tax > Money::ZERO {
                        let status = filing_status(ctx);
                        let is_65_plus = is_age_65_by_jan1_2026(ctx, "taxpayer")
                            || (status == "mfj" && is_age_65_by_jan1_2026(ctx, "spouse"));
                        let ia_net_for_alt = ctx.get_money("ia.ia1040.l4")
                            + ctx.get_money("ia.ia1040.l1d")
                            + ctx.get_money("ia.ia1040.l1e")
                            + ctx.get_money("ia.ia1040.l1f");

                        let dependent_exempt =
                            ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                                && ctx.get_money("ia.ia1040.l4") < low_inc.dependent_filer_single;

                        let alt_reduces_tax = if dependent_exempt {
                            true
                        } else if status == "single" {
                            let threshold = if is_65_plus {
                                low_inc.single_mfs_65_plus
                            } else {
                                low_inc.single_mfs
                            };
                            ia_net_for_alt <= threshold
                                || (ia_net_for_alt - threshold).non_negative() < reg_tax
                        } else {
                            let threshold = if status == "mfs" {
                                if is_65_plus {
                                    low_inc.single_mfs_65_plus
                                } else {
                                    low_inc.single_mfs
                                }
                            } else if is_65_plus {
                                low_inc.mfj_hoh_qss_65_plus
                            } else {
                                low_inc.mfj_hoh_qss
                            };
                            ia_net_for_alt <= threshold
                                || eval_flat_tax(
                                    (ia_net_for_alt - threshold).non_negative(),
                                    low_inc.alternate_tax_rate,
                                )
                                .round_dollars()
                                    < reg_tax
                        };

                        if alt_reduces_tax {
                            ctx.emit_unsupported(
                                "Iowa low-income exemption, Tax Reduction Worksheet, or 4.3% alternate tax may reduce tax and is outside Tier 1 scope",
                                vec!["ia.alternate_tax".to_string()],
                                Some(low_inc_cite.clone()),
                            );
                        }
                    }

                    for (key, _) in ctx.query("ia.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Iowa Tier 1 scope"),
                            vec![key.to_string()],
                            Some(IA1040_CITE.to_string()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ia", "Iowa", IA1040_CITE, true);
        registry.register_question(
            QuestionDef::new(
                "ia.taxpayer.is_surviving_spouse",
                QuestionKind::Bool,
                "ia",
                "Qualifying surviving spouse eligible for Iowa retirement income exclusion",
            )
            .with_citation(IA1040_SCH1_CITE),
        );
        registry.register_question(
            QuestionDef::new(
                "ia.rrb_benefits",
                QuestionKind::Money,
                "ia",
                "Taxable U.S. Railroad Retirement Board benefits included in federal taxable income",
            )
            .with_citation(IA1040_SCH1_CITE),
        );
    }
}

/// Builds the Iowa TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Iowa2025)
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
        m.register_rules(&mut graph).expect("ia register_rules");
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
        assert_eq!(p.flat_tax.rate, Rate::percent("3.8").unwrap());
        assert_eq!(
            p.exemption_credits.personal_single_mfs_qss,
            Money::from_dollars(40)
        );
        assert_eq!(
            p.exemption_credits.personal_mfj_hoh,
            Money::from_dollars(80)
        );
        assert_eq!(p.modifications.retirement_exclusion_age_min, 55);
        assert_eq!(
            p.low_income_thresholds.alternate_tax_rate,
            Rate::percent("4.3").unwrap()
        );
        assert!(!p.local_surtax.tier1_supported);

        let bad = PARAMS_TOML.replace("dependent_each", "dep_each");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ia/ia-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ia/ia-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ia/ia-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_interest() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ia/ia-investor-treasury-interest.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_surtax_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ia/ia-high-earner-surtax-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ia.school_district_surtax".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Iowa2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("ia1040", &g), Some(true));
        assert_eq!(m.form_required("ia.ia1040", &g), Some(true));
        assert_eq!(m.form_required("sch1", &g), Some(false));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("ia.ia1040.l34", Value::Money(Money::ZERO));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 9187")),
            "expected IA PO Box 9187: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("ia.ia1040.l34", Value::Money(Money::from_dollars(150)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 9187")),
            "expected IA PO Box 9187: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Iowa Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
