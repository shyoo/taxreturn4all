//! Pennsylvania tax year 2025 module (`Form PA-40` & `Schedule SP`).
//!
//! Tier 1 full-year resident core:
//! - Eight enumerated classes of PA income (`PA-40` Lines 1c–8) with strict non-offsetting loss
//!   isolation (`Line 9` sums only positive class amounts; no cross-class or spousal loss offset,
//!   no standard deduction, no personal exemptions).
//! - U.S. government obligation interest (`1099-INT` Box 3 / `1099-OID` Box 8) is exempt on Line 2
//!   and included in Schedule SP Eligibility Income.
//! - Mutual fund capital gain distributions (`1099-DIV` Box 2a) are classified on Line 3
//!   (Dividends) and excluded from Line 5 (Schedule D).
//! - Social Security benefits and eligible retirement distributions (`1099-R` Codes 7, 3, 4) are
//!   100% exempt from both `PA-40` and `Schedule SP`.
//! - Flat `3.07%` tax (`Line 12`) and `Schedule SP` Special Tax Forgiveness (`Line 21`, Tables 1 & 2).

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

/// The Pennsylvania TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/pa.toml");

const PA_RETURN_CITE: &str =
    "PA-40 (2025) pp.1-2 (pa-dor.pa40.2025); PA-40 IN (2025) pp.4, 8-24 (pa-dor.pa40in.2025)";
const PA_SP_CITE: &str = "PA-40 Schedule SP (2025) pp.1-6 (pa-dor.pa40-schsp.2025); PA-40 IN (2025) p.39 (pa-dor.pa40in.2025)";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub over: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeductionsAndExemptionsParams {
    pub source: String,
    pub standard_deduction: Money,
    pub personal_exemption: Money,
    pub dependent_exemption: Money,
    pub filing_threshold: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomeClassesParams {
    pub source: String,
    pub num_classes: u8,
    pub cross_class_loss_offset: bool,
    pub spousal_loss_offset: bool,
    pub capital_loss_carryover: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eligible_retirement_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxForgivenessParams {
    pub source: String,
    pub unmarried_base_100_pct: Money,
    pub married_base_100_pct: Money,
    pub per_dependent_child: Money,
    pub step_amount: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub step_reduction_pct: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub min_forgiveness_pct: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub max_forgiveness_pct: Rate,
    pub max_table_dependents: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherDeductionsParams {
    pub source: String,
    pub pa_able_annual_limit: Money,
}

/// Verified TY2025 Pennsylvania tax parameters from `params/pa.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub deductions_and_exemptions: DeductionsAndExemptionsParams,
    pub income_classes: IncomeClassesParams,
    pub tax_forgiveness: TaxForgivenessParams,
    pub other_deductions: OtherDeductionsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/pa.toml"))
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

fn w2_box12_pa_deferrals(ctx: &EvalContext, base: &str) -> Money {
    let mut total = Money::ZERO;
    for slot in ["a", "b", "c", "d"] {
        if ctx
            .get_str(&format!("{base}.box12{slot}.code"))
            .is_some_and(|code| matches!(code.trim(), "D" | "E" | "G"))
        {
            total += ctx.get_money(&format!("{base}.box12{slot}.amount"));
        }
    }
    total
}

fn count_schedule_sp_dependent_children(ctx: &EvalContext) -> i64 {
    let filing_status = ctx.get_str("us.filing_status").unwrap_or("single");
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (filing_status == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return 0;
    }

    let mut count = 0i64;
    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let rel = ctx.get_str(id);
        if !matches!(
            rel,
            Some("son" | "daughter" | "stepchild" | "foster_child" | "grandchild")
        ) {
            continue;
        }
        let s = |field: &str| ctx.get_str(&format!("{prefix}{field}"));
        let b = |field: &str| ctx.get_bool(&format!("{prefix}{field}"));
        let n = |field: &str| ctx.get_integer(&format!("{prefix}{field}"));

        if b("custodial_parent_released_claim") || b("multiple_support_agreement") {
            continue;
        }
        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
        );
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
        let age = dob.age_on(2025, 12, 31);
        let residency = if let Some(val) = ctx
            .get(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
            .as_bool()
        {
            val
        } else if b("residency_birth_death_exception_confirmed") {
            true
        } else {
            n("months_lived_with_taxpayer") > 6
        };
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (filing_status == "mfj" && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age_test = b("is_permanently_totally_disabled")
            || (younger && (age < 19 || (age < 24 && b("is_full_time_student"))));

        if citizen && joint && residency && age_test && !b("provided_over_half_own_support") {
            count += 1;
        }
    }
    count
}

fn schedule_sp_forgiveness_rate(
    elig_income: Money,
    num_children: i64,
    married: bool,
    params: &TaxForgivenessParams,
) -> Rate {
    let base = if married {
        params.married_base_100_pct
    } else {
        params.unmarried_base_100_pct
    };
    let children_add = Money::from_cents(params.per_dependent_child.cents() * num_children.max(0));
    let threshold_100 = base + children_add;
    if elig_income <= threshold_100 {
        return params.max_forgiveness_pct;
    }

    let excess_cents = elig_income.cents() - threshold_100.cents();
    let step_cents = params.step_amount.cents();
    if step_cents <= 0 {
        return Rate::ZERO;
    }
    let steps = (excess_cents + step_cents - 1) / step_cents;
    let reduction = Rate::new(i128::from(steps), 1) * params.step_reduction_pct;
    let max_r = params.max_forgiveness_pct;
    let pct = Rate::new(
        max_r.numerator() * reduction.denominator() - reduction.numerator() * max_r.denominator(),
        max_r.denominator() * reduction.denominator(),
    );
    if pct < params.min_forgiveness_pct {
        Rate::ZERO
    } else {
        pct
    }
}

fn register_income_class_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let ic_cite = Citation::new(params.income_classes.source.clone());

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l1a",
        "Gross compensation",
        "PA-taxable W-2 and other compensation (uses Box 16 for PA W-2s; Box 1 plus 401k/403b/457 deferrals otherwise)",
        vec![ic_cite.clone()],
        vec![
            "us.w2.*.**".into(),
            "us.household_employee_wages".into(),
            "us.tips_not_on_w2".into(),
            "us.other_earned_income".into(),
        ],
        |ctx| {
            let mut total = Money::ZERO;
            for base in doc_bases(ctx, "w2") {
                let is_pa = ctx
                    .get_str(&format!("{base}.box15"))
                    .is_some_and(|st| st.trim().eq_ignore_ascii_case("PA"));
                if is_pa && !ctx.get(&format!("{base}.box16")).is_absent() {
                    total += ctx.get_money(&format!("{base}.box16"));
                } else {
                    total += ctx.get_money(&format!("{base}.box1"))
                        + w2_box12_pa_deferrals(ctx, &base);
                }
            }
            total += ctx.get_money("us.household_employee_wages")
                + ctx.get_money("us.tips_not_on_w2")
                + ctx.get_money("us.other_earned_income");
            Value::Money(total.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l1b",
        "Unreimbursed employee business expenses",
        "Schedule UE employee business expenses ($0 in Tier 1; non-zero triggers Unsupported)",
        vec![ic_cite.clone()],
        vec!["pa.unreimbursed_employee_expenses".into()],
        |ctx| {
            let _ = ctx.get_money("pa.unreimbursed_employee_expenses");
            Value::Money(Money::ZERO)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l1c",
        "Net compensation",
        "pa.pa40.l1a - pa.pa40.l1b",
        vec![ic_cite.clone()],
        vec!["pa.pa40.l1a".into(), "pa.pa40.l1b".into()],
        |ctx| {
            let net = (ctx.get_money("pa.pa40.l1a") - ctx.get_money("pa.pa40.l1b")).non_negative();
            Value::Money(net.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l2",
        "Interest income (Schedule A)",
        "Taxable interest + non-PA municipal bond interest (excludes U.S. government obligations on 1099-INT Box 3 / 1099-OID Box 8)",
        vec![ic_cite.clone()],
        vec![
            "us.1099-int.*.box1".into(),
            "us.1099-oid.*.box1".into(),
            "us.1099-oid.*.box2".into(),
            "pa.muni_interest_non_pa".into(),
        ],
        |ctx| {
            let total = ctx.sum_money("us.1099-int.*.box1")
                + ctx.sum_money("us.1099-oid.*.box1")
                + ctx.sum_money("us.1099-oid.*.box2")
                + ctx.get_money("pa.muni_interest_non_pa").non_negative();
            Value::Money(total.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l3",
        "Dividend and capital gains distributions income (Schedule B)",
        "1099-DIV Box 1a ordinary dividends plus Box 2a mutual fund capital gain distributions",
        vec![ic_cite.clone()],
        vec!["us.1099-div.*.box1a".into(), "us.1099-div.*.box2a".into()],
        |ctx| {
            let total = ctx.sum_money("us.1099-div.*.box1a") + ctx.sum_money("us.1099-div.*.box2a");
            Value::Money(total.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l4",
        "Net income or loss from business, profession, or farm",
        "Schedule C and Schedule F net income or loss (losses isolated to Line 4)",
        vec![ic_cite.clone()],
        vec!["us.sch1.l3".into(), "us.sch1.l6".into()],
        |ctx| {
            let net = ctx.get_money("us.sch1.l3") + ctx.get_money("us.sch1.l6");
            Value::Money(net.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l5",
        "Net gain or loss from sale, exchange, or disposition of property (Schedule D)",
        "Net property disposition gain/loss excluding 1099-DIV Box 2a distributions and federal capital loss carryovers",
        vec![ic_cite.clone()],
        vec![
            "us.schd.l16".into(),
            "us.schd.l13".into(),
            "us.schd.l6".into(),
            "us.schd.l14".into(),
        ],
        |ctx| {
            let net = ctx.get_money("us.schd.l16")
                - ctx.get_money("us.schd.l13")
                - ctx.get_money("us.schd.l6")
                - ctx.get_money("us.schd.l14");
            Value::Money(net.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l6",
        "Net income or loss from rents, royalties, patents, and copyrights",
        "Schedule E net income or loss (losses isolated to Line 6)",
        vec![ic_cite.clone()],
        vec!["us.sch1.l5".into()],
        |ctx| Value::Money(ctx.get_money("us.sch1.l5").round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l7",
        "Estate or trust income (Schedule J)",
        "Positive Pennsylvania estate or trust income ($0 if absent)",
        vec![ic_cite.clone()],
        vec!["pa.estate_trust_income".into()],
        |ctx| {
            Value::Money(
                ctx.get_money("pa.estate_trust_income")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l8",
        "Gambling and lottery winnings (Schedule T)",
        "Net non-PA-lottery gambling and lottery winnings (>= $0)",
        vec![ic_cite.clone()],
        vec!["us.sch1.l8b".into()],
        |ctx| Value::Money(ctx.get_money("us.sch1.l8b").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l9",
        "Total PA taxable income",
        "Sum of positive amounts across Lines 1c–8 (losses in Lines 4–6 cannot offset other classes)",
        vec![ic_cite],
        vec![
            "pa.pa40.l1c".into(),
            "pa.pa40.l2".into(),
            "pa.pa40.l3".into(),
            "pa.pa40.l4".into(),
            "pa.pa40.l5".into(),
            "pa.pa40.l6".into(),
            "pa.pa40.l7".into(),
            "pa.pa40.l8".into(),
        ],
        |ctx| {
            let total = ctx.get_money("pa.pa40.l1c").non_negative()
                + ctx.get_money("pa.pa40.l2").non_negative()
                + ctx.get_money("pa.pa40.l3").non_negative()
                + ctx.get_money("pa.pa40.l4").non_negative()
                + ctx.get_money("pa.pa40.l5").non_negative()
                + ctx.get_money("pa.pa40.l6").non_negative()
                + ctx.get_money("pa.pa40.l7").non_negative()
                + ctx.get_money("pa.pa40.l8").non_negative();
            Value::Money(total.round_dollars())
        },
    ))?;

    Ok(())
}

fn register_tax_and_sp_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let return_cite = Citation::new(PA_RETURN_CITE);
    let tax_cite = Citation::new(params.flat_tax.source.clone());
    let ded_cite = Citation::new(params.deductions_and_exemptions.source.clone());
    let sp_cite = Citation::new(params.tax_forgiveness.source.clone());
    let other_ded_cite = Citation::new(params.other_deductions.source.clone());

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l10",
        "Other deductions (Schedule O)",
        "Schedule O deductions ($0 in Tier 1; non-zero triggers Unsupported)",
        vec![other_ded_cite],
        vec!["pa.schedule_o_deductions".into()],
        |ctx| {
            let _ = ctx.get_money("pa.schedule_o_deductions");
            Value::Money(Money::ZERO)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l11",
        "Adjusted PA taxable income",
        "max(0, pa.pa40.l9 - pa.pa40.l10)",
        vec![ded_cite],
        vec!["pa.pa40.l9".into(), "pa.pa40.l10".into()],
        |ctx| {
            let adj = (ctx.get_money("pa.pa40.l9") - ctx.get_money("pa.pa40.l10")).non_negative();
            Value::Money(adj.round_dollars())
        },
    ))?;

    let flat_rate = params.flat_tax.rate;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l12",
        "PA tax liability",
        "pa.pa40.l11 * 3.07% rounded to nearest whole dollar",
        vec![tax_cite],
        vec!["pa.pa40.l11".into()],
        move |ctx| {
            let tax = eval_flat_tax(ctx.get_money("pa.pa40.l11"), flat_rate).round_dollars();
            Value::Money(tax)
        },
    ))?;

    let mut l13_deps = Vec::new();
    l13_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    l13_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l13",
        "Total PA tax withheld",
        "Sum of PA-tagged W-2 Box 17 and 1099/W-2G state tax withheld",
        vec![return_cite.clone()],
        l13_deps,
        |ctx| {
            let wh = sum_state_w2_withholding(ctx, "PA") + sum_state_1099_withholding(ctx, "PA");
            Value::Money(wh.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l18",
        "Total estimated payments and credits",
        "pa.estimated_payments (PA-40 Lines 14–16)",
        vec![return_cite.clone()],
        vec!["pa.estimated_payments".into()],
        |ctx| {
            Value::Money(
                ctx.get_money("pa.estimated_payments")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l19b",
        "Schedule SP dependent children",
        "Count of federal dependent children qualifying for Schedule SP Section II",
        vec![sp_cite.clone()],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.person.*.**".into(),
        ],
        |ctx| Value::Integer(count_schedule_sp_dependent_children(ctx)),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40sp.l11",
        "Schedule SP total eligibility income",
        "PA-40 Line 9 + U.S. obligation interest + tax-exempt interest + nontaxable Schedule SP items (excludes SS and eligible retirement)",
        vec![sp_cite.clone()],
        vec![
            "pa.pa40.l9".into(),
            "us.1099-int.*.box3".into(),
            "us.1099-oid.*.box8".into(),
            "us.f1040.l2a".into(),
            "us.filing_status".into(),
            "pa.sp.*".into(),
        ],
        |ctx| {
            let mut total = ctx.get_money("pa.pa40.l9")
                + ctx.sum_money("us.1099-int.*.box3")
                + ctx.sum_money("us.1099-oid.*.box8")
                + ctx.get_money("us.f1040.l2a").non_negative();

            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            for (id, val) in ctx.query("pa.sp.*") {
                if id == "pa.sp.parent_qualifies" {
                    continue;
                }
                if id == "pa.sp.spouse_eligibility_income" && fs != "mfs" {
                    continue;
                }
                if let Some(m) = val.as_money() {
                    total += m.non_negative();
                }
            }
            Value::Money(total.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l20",
        "Schedule SP eligibility income",
        "Copies pa.pa40sp.l11",
        vec![sp_cite.clone()],
        vec!["pa.pa40sp.l11".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40sp.l11")),
    ))?;

    let sp_params = params.tax_forgiveness.clone();
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40sp.l15",
        "Schedule SP tax forgiveness percentage",
        "Lookup in Schedule SP Table 1 (unmarried) or Table 2 (married) by dependent children and eligibility income",
        vec![sp_cite.clone()],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "pa.sp.parent_qualifies".into(),
            "pa.pa40.l19b".into(),
            "pa.pa40sp.l11".into(),
        ],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let dep_disqualified = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (fs == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            if dep_disqualified && !ctx.get_bool("pa.sp.parent_qualifies") {
                return Value::Rate(Rate::ZERO);
            }
            let married = matches!(fs, "mfj" | "mfs");
            let children = ctx.get_integer("pa.pa40.l19b");
            let elig = ctx.get_money("pa.pa40sp.l11");
            Value::Rate(schedule_sp_forgiveness_rate(
                elig, children, married, &sp_params,
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l22",
        "Resident credit (Schedule G-L)",
        "Credit for taxes paid to other states ($0 in Tier 1; pa.other_state_credit_claimed emits Unsupported)",
        vec![return_cite.clone()],
        vec!["pa.other_state_credit_claimed".into()],
        |ctx| {
            let _ = ctx.get_bool("pa.other_state_credit_claimed");
            Value::Money(Money::ZERO)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l23",
        "Other restricted and dependent care credits",
        "Schedule DC / restricted credits ($0 in Tier 1)",
        vec![return_cite.clone()],
        vec!["pa.schedule_dc_claimed".into()],
        |ctx| {
            let _ = ctx.get_bool("pa.schedule_dc_claimed");
            Value::Money(Money::ZERO)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40sp.l16",
        "Schedule SP tax forgiveness credit",
        "(pa.pa40.l12 - pa.pa40.l22) * pa.pa40sp.l15",
        vec![sp_cite.clone()],
        vec![
            "pa.pa40.l12".into(),
            "pa.pa40.l22".into(),
            "pa.pa40sp.l15".into(),
        ],
        |ctx| {
            let base = (ctx.get_money("pa.pa40.l12") - ctx.get_money("pa.pa40.l22")).non_negative();
            let rate = ctx.get_rate("pa.pa40sp.l15").unwrap_or(Rate::ZERO);
            Value::Money(base.mul_rate_dollars(rate))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l21",
        "Tax forgiveness credit",
        "Copies pa.pa40sp.l16",
        vec![sp_cite],
        vec!["pa.pa40sp.l16".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40sp.l16")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l24",
        "Total payments and credits",
        "l13 + l18 + l21 + l22 + l23",
        vec![return_cite.clone()],
        vec![
            "pa.pa40.l13".into(),
            "pa.pa40.l18".into(),
            "pa.pa40.l21".into(),
            "pa.pa40.l22".into(),
            "pa.pa40.l23".into(),
        ],
        |ctx| {
            let total = ctx.get_money("pa.pa40.l13")
                + ctx.get_money("pa.pa40.l18")
                + ctx.get_money("pa.pa40.l21")
                + ctx.get_money("pa.pa40.l22")
                + ctx.get_money("pa.pa40.l23");
            Value::Money(total)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l25",
        "PA consumer use tax",
        "pa.use_tax (default $0)",
        vec![return_cite.clone()],
        vec!["pa.use_tax".into()],
        |ctx| Value::Money(ctx.get_money("pa.use_tax").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l26",
        "PA tax due",
        "max(0, (l12 + l25) - l24)",
        vec![return_cite.clone()],
        vec![
            "pa.pa40.l12".into(),
            "pa.pa40.l25".into(),
            "pa.pa40.l24".into(),
        ],
        |ctx| {
            let due = ((ctx.get_money("pa.pa40.l12") + ctx.get_money("pa.pa40.l25"))
                - ctx.get_money("pa.pa40.l24"))
            .non_negative();
            Value::Money(due)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l29",
        "PA overpayment",
        "max(0, l24 - (l12 + l25))",
        vec![return_cite.clone()],
        vec![
            "pa.pa40.l24".into(),
            "pa.pa40.l12".into(),
            "pa.pa40.l25".into(),
        ],
        |ctx| {
            let over = (ctx.get_money("pa.pa40.l24")
                - (ctx.get_money("pa.pa40.l12") + ctx.get_money("pa.pa40.l25")))
            .non_negative();
            Value::Money(over)
        },
    ))?;

    // Derived PDF checkboxes & display lines for Form PA-40.
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l27",
        "Penalties and interest",
        "$0 in Tier 1",
        vec![return_cite.clone()],
        vec![],
        |_ctx| Value::Money(Money::ZERO),
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l28",
        "PA total payment",
        "pa.pa40.l26 + pa.pa40.l27",
        vec![return_cite.clone()],
        vec!["pa.pa40.l26".into(), "pa.pa40.l27".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40.l26") + ctx.get_money("pa.pa40.l27")),
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l30",
        "PA refund",
        "pa.pa40.l29",
        vec![return_cite.clone()],
        vec!["pa.pa40.l29".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40.l29")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.residency.resident",
        "PA resident oval",
        "PA-40 Residency Status R (Full-Year Resident)",
        vec![return_cite.clone()],
        vec!["pa.residency".into()],
        |ctx| {
            Value::Bool(matches!(
                ctx.get_str("pa.residency"),
                None | Some("" | "full_year_resident")
            ))
        },
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.residency.nonresident",
        "PA nonresident oval",
        "PA-40 Residency Status N (Nonresident)",
        vec![return_cite.clone()],
        vec!["pa.residency".into()],
        |ctx| Value::Bool(ctx.get_str("pa.residency") == Some("nonresident")),
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.residency.part_year",
        "PA part-year resident oval",
        "PA-40 Residency Status P (Part-Year Resident)",
        vec![return_cite.clone()],
        vec!["pa.residency".into()],
        |ctx| {
            Value::Bool(matches!(
                ctx.get_str("pa.residency"),
                Some("part_year" | "part_year_resident")
            ))
        },
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.filing.single",
        "PA filing status Single oval",
        "PA-40 Filing Status S (Single / HOH / QSS)",
        vec![return_cite.clone()],
        vec!["us.filing_status".into()],
        |ctx| {
            Value::Bool(!matches!(
                ctx.get_str("us.filing_status"),
                Some("mfj" | "mfs")
            ))
        },
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.filing.mfj",
        "PA filing status Married Filing Jointly oval",
        "PA-40 Filing Status J (Married, Filing Jointly)",
        vec![return_cite.clone()],
        vec!["us.filing_status".into()],
        |ctx| Value::Bool(ctx.get_str("us.filing_status") == Some("mfj")),
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l0.filing.mfs",
        "PA filing status Married Filing Separately oval",
        "PA-40 Filing Status M (Married, Filing Separately)",
        vec![return_cite.clone()],
        vec!["us.filing_status".into()],
        |ctx| Value::Bool(ctx.get_str("us.filing_status") == Some("mfs")),
    ))?;
    for (loss_id, line_id, label) in [
        ("pa.pa40.l4.loss", "pa.pa40.l4", "PA-40 Line 4 Loss oval"),
        ("pa.pa40.l5.loss", "pa.pa40.l5", "PA-40 Line 5 Loss oval"),
        ("pa.pa40.l6.loss", "pa.pa40.l6", "PA-40 Line 6 Loss oval"),
    ] {
        let line = line_id.to_string();
        graph.register_derived(DerivedNodeDef::new(
            loss_id,
            label,
            "PA-40 loss oval filled when class net amount < $0",
            vec![return_cite.clone()],
            vec![line_id.into()],
            move |ctx| Value::Bool(ctx.get_money(&line) < Money::ZERO),
        ))?;
    }
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l19a.unmarried",
        "Schedule SP unmarried/separated oval",
        "PA-40 Line 19a Unmarried/Separated when Schedule SP forgiveness > 0%",
        vec![return_cite.clone()],
        vec!["pa.pa40sp.l15".into(), "us.filing_status".into()],
        |ctx| {
            let pct = ctx.get_rate("pa.pa40sp.l15").unwrap_or(Rate::ZERO);
            let married = matches!(ctx.get_str("us.filing_status"), Some("mfj" | "mfs"));
            Value::Bool(pct > Rate::ZERO && !married)
        },
    ))?;
    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l19a.married",
        "Schedule SP married oval",
        "PA-40 Line 19a Married when Schedule SP forgiveness > 0%",
        vec![return_cite],
        vec!["pa.pa40sp.l15".into(), "us.filing_status".into()],
        |ctx| {
            let pct = ctx.get_rate("pa.pa40sp.l15").unwrap_or(Rate::ZERO);
            let married = matches!(ctx.get_str("us.filing_status"), Some("mfj" | "mfs"));
            Value::Bool(pct > Rate::ZERO && married)
        },
    ))?;

    Ok(())
}

fn register_summary_and_scope_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let return_cite = Citation::new(PA_RETURN_CITE);
    let ic_cite_str = params.income_classes.source.clone();

    graph.register_derived(DerivedNodeDef::new(
        "pa.summary.agi",
        "Pennsylvania total PA taxable income",
        "PA-40 Line 9 Total PA Taxable Income (PA does not use Federal AGI)",
        vec![return_cite.clone()],
        vec!["pa.pa40.l9".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40.l9")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.summary.total_tax",
        "Pennsylvania net tax after Schedule SP forgiveness",
        "max(0, l12 - l21 - l22 - l23) + l25",
        vec![return_cite.clone()],
        vec![
            "pa.pa40.l12".into(),
            "pa.pa40.l21".into(),
            "pa.pa40.l22".into(),
            "pa.pa40.l23".into(),
            "pa.pa40.l25".into(),
        ],
        |ctx| {
            let tax = (ctx.get_money("pa.pa40.l12")
                - ctx.get_money("pa.pa40.l21")
                - ctx.get_money("pa.pa40.l22")
                - ctx.get_money("pa.pa40.l23"))
            .non_negative()
                + ctx.get_money("pa.pa40.l25");
            Value::Money(tax)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.summary.refund_or_owed",
        "Pennsylvania refund (+) or amount owed (-)",
        "pa.pa40.l24 - (pa.pa40.l12 + pa.pa40.l25)",
        vec![return_cite],
        vec![
            "pa.pa40.l24".into(),
            "pa.pa40.l12".into(),
            "pa.pa40.l25".into(),
        ],
        |ctx| {
            let bal = ctx.get_money("pa.pa40.l24")
                - (ctx.get_money("pa.pa40.l12") + ctx.get_money("pa.pa40.l25"));
            Value::Money(bal)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.scope",
        "Pennsylvania Tier 1 scope guard",
        "Flags part-year/nonresident returns, Schedule G-L credit, early 1099-R without basis, Schedule UE/O/DC, nonconforming depreciation, and pa.unsupported.*",
        vec![Citation::new(PA_RETURN_CITE)],
        vec![
            "pa.residency".into(),
            "pa.other_state_credit_claimed".into(),
            "pa.local_tax_applicable".into(),
            "pa.unreimbursed_employee_expenses".into(),
            "pa.schedule_o_deductions".into(),
            "pa.schedule_dc_claimed".into(),
            "pa.unsupported.*".into(),
            "us.1099-r.*.**".into(),
            "us.f2106.l10".into(),
            "us.f4562.required".into(),
            "us.f4562.l22".into(),
            "us.filing_status".into(),
            "us.1099-b.*.**".into(),
        ],
        move |ctx| {
            if let Some(res) = ctx.get_str("pa.residency")
                && res != "full_year_resident"
            {
                ctx.emit_unsupported(
                    format!("Pennsylvania residency status {res:?} is outside Tier 1 full-year resident scope"),
                    vec!["pa.residency".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if ctx.get_bool("pa.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "Pennsylvania Resident Credit (PA Schedule G-L, Line 22) is outside Tier 1 scope",
                    vec!["pa.other_state_credit".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if ctx.get_bool("pa.local_tax_applicable") {
                ctx.emit_info(
                    "Pennsylvania local Earned Income Tax (EIT) and Local Services Tax (LST) are filed separately with the local tax collector, not on Form PA-40.",
                    vec!["pa.local_tax_applicable".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if !ctx.get_money("pa.unreimbursed_employee_expenses").is_zero()
                || !ctx.get_money("us.f2106.l10").is_zero()
            {
                ctx.emit_unsupported(
                    "Pennsylvania Schedule UE unreimbursed employee business expenses (Line 1b) are outside Tier 1 scope",
                    vec!["pa.schedule_ue".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if !ctx.get_money("pa.schedule_o_deductions").is_zero() {
                ctx.emit_unsupported(
                    "Pennsylvania Schedule O deductions (PA 529 / PA ABLE / HSA, Line 10) are outside Tier 1 scope",
                    vec!["pa.schedule_o".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if ctx.get_bool("pa.schedule_dc_claimed") {
                ctx.emit_unsupported(
                    "Pennsylvania Schedule DC Child and Dependent Care Enhancement Credit (Line 23) is outside Tier 1 scope",
                    vec!["pa.schedule_dc".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            if ctx.get_bool("us.f4562.required") || !ctx.get_money("us.f4562.l22").is_zero() {
                ctx.emit_unsupported(
                    "Pennsylvania depreciation / Section 179 adjustments (Form 4562 nonconformity) are outside Tier 1 scope",
                    vec!["pa.depreciation_nonconformity".into()],
                    Some(ic_cite_str.clone()),
                );
            }
            for base in doc_bases(ctx, "1099-r") {
                let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
                let amt = ctx
                    .get_money(&format!("{base}.box1"))
                    .max(ctx.get_money(&format!("{base}.box2a")));
                if !amt.is_zero()
                    && !code.is_empty()
                    && !matches!(code, "7" | "7B" | "3" | "4" | "G" | "H")
                {
                    ctx.emit_unsupported(
                        format!("Early or non-standard Form 1099-R distribution (code {code:?}) requires PA cost-recovery basis outside Tier 1 scope"),
                        vec!["pa.retirement_early_distribution".into()],
                        Some(ic_cite_str.clone()),
                    );
                }
            }
            if ctx.get_str("us.filing_status") == Some("mfj") {
                let mut tp_net = Money::ZERO;
                let mut sp_net = Money::ZERO;
                for base in doc_bases(ctx, "1099-b") {
                    let net = ctx.get_money(&format!("{base}.box1d"))
                        - ctx.get_money(&format!("{base}.box1e"))
                        + ctx.get_money(&format!("{base}.box1g"));
                    if ctx.get_str(&format!("{base}.owner")) == Some("spouse") {
                        sp_net += net;
                    } else {
                        tp_net += net;
                    }
                }
                if (tp_net > Money::ZERO && sp_net < Money::ZERO)
                    || (tp_net < Money::ZERO && sp_net > Money::ZERO)
                {
                    ctx.emit_unsupported(
                        "Joint return has opposing-sign capital gains and losses across spouses; PA prohibits spousal loss offsets",
                        vec!["pa.spousal_class_loss_split".into()],
                        Some(ic_cite_str.clone()),
                    );
                }
            }
            for (key, _) in ctx.query("pa.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported Pennsylvania Tier 1 scope"),
                    vec![key.to_string()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            Value::Bool(true)
        },
    ))?;

    Ok(())
}

/// Pennsylvania TY2025 [`StateModule`] (`Form PA-40` & `Schedule SP`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Pennsylvania2025;

impl StateModule for Pennsylvania2025 {
    fn state_code(&self) -> &str {
        "pa"
    }

    fn display_name(&self) -> &str {
        "Pennsylvania"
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
        Some("pa40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("pa40", "Form PA-40 — Pennsylvania Income Tax Return"),
            StateFormMeta::new("pa40sp", "Schedule SP — Special Tax Forgiveness"),
            StateFormMeta::new("pa40a", "Schedule A — Interest Income"),
            StateFormMeta::new(
                "pa40b",
                "Schedule B — Dividend and Capital Gains Distributions Income",
            ),
            StateFormMeta::new(
                "pa40d",
                "Schedule D — Sale, Exchange or Disposition of Property",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();
        graph.register_batch(|g| {
            register_income_class_rules(g, params)?;
            register_tax_and_sp_rules(g, params)?;
            register_summary_and_scope_rules(g, params)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "pa", "Pennsylvania", PA_RETURN_CITE, true);

        registry.register_question(
            QuestionDef::new(
                "pa.muni_interest_non_pa",
                QuestionKind::Money,
                "pa",
                "Non-Pennsylvania municipal bond interest (PA-40 Line 2)",
            )
            .with_help("Interest from municipal bonds issued by states other than Pennsylvania is taxable in PA.")
            .with_citation(PA_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.estate_trust_income",
                QuestionKind::Money,
                "pa",
                "Estate or trust income (PA-40 Line 7 / Schedule J)",
            )
            .with_citation(PA_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.use_tax",
                QuestionKind::Money,
                "pa",
                "Pennsylvania consumer use tax (PA-40 Line 25)",
            )
            .with_citation(PA_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.sp.spouse_eligibility_income",
                QuestionKind::Money,
                "pa",
                "Spouse Schedule SP eligibility income (Married Filing Separately)",
            )
            .with_help("Married taxpayers claiming Schedule SP Tax Forgiveness must include both spouses' eligibility income even when filing separately.")
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfs"))
            .with_citation(PA_SP_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.sp.parent_qualifies",
                QuestionKind::Bool,
                "pa",
                "Parent claiming you as a dependent also qualifies for Schedule SP Tax Forgiveness",
            )
            .with_condition(|g| {
                g.get_value("us.taxpayer.can_be_claimed_as_dependent")
                    .as_bool()
                    == Some(true)
            })
            .with_citation(PA_SP_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.unreimbursed_employee_expenses",
                QuestionKind::Money,
                "pa",
                "Unreimbursed employee business expenses (PA Schedule UE)",
            )
            .with_citation(PA_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.schedule_o_deductions",
                QuestionKind::Money,
                "pa",
                "PA 529, PA ABLE, or HSA contributions (PA Schedule O, Line 10)",
            )
            .with_citation(PA_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.schedule_dc_claimed",
                QuestionKind::Bool,
                "pa",
                "Claiming PA Child and Dependent Care Enhancement Credit (Schedule DC)",
            )
            .with_citation(PA_RETURN_CITE),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("pa.summary.total_tax".into()),
            refund_or_owed_line: Some("pa.summary.refund_or_owed".into()),
            agi_line: Some("pa.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "pa40" | "pa.pa40" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // PA-40 IN (2025) p. 26 (pa-dor.pa40in.2025): Original and Amended Return Mailing Instructions.
        let due = graph
            .get_value("pa.pa40.l28")
            .as_money()
            .unwrap_or(Money::ZERO);
        let overpaid = graph
            .get_value("pa.pa40.l29")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "PA Dept of Revenue".into(),
                "Payment Enclosed".into(),
                "1 Revenue Place".into(),
                "Harrisburg PA 17129-0001".into(),
            ]
        } else if overpaid > Money::ZERO {
            vec![
                "PA Dept of Revenue".into(),
                "Refund or Credit Requested".into(),
                "3 Revenue Place".into(),
                "Harrisburg PA 17129-0003".into(),
            ]
        } else {
            vec![
                "PA Dept of Revenue".into(),
                "No Payment or No Refund".into(),
                "2 Revenue Place".into(),
                "Harrisburg PA 17129-0002".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "Attach legible copies of all Form(s) W-2 and 1099 showing Pennsylvania income tax withheld.".into(),
                "Attach PA Schedule SP if claiming Tax Forgiveness Credit (Line 21).".into(),
                "Sign and date Form PA-40 page 2 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }
}

/// Builds the Pennsylvania TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Pennsylvania2025)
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
        m.register_rules(&mut graph).expect("pa register_rules");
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
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("3.07").unwrap());
        assert_eq!(p.deductions_and_exemptions.standard_deduction, Money::ZERO);
        assert_eq!(
            p.deductions_and_exemptions.filing_threshold,
            Money::from_dollars(33)
        );
        assert_eq!(p.income_classes.num_classes, 8);
        assert!(!p.income_classes.cross_class_loss_offset);
        assert!(!p.income_classes.spousal_loss_offset);
        assert!(!p.income_classes.capital_loss_carryover);
        assert_eq!(
            p.tax_forgiveness.unmarried_base_100_pct,
            Money::from_dollars(6_500)
        );
        assert_eq!(
            p.tax_forgiveness.married_base_100_pct,
            Money::from_dollars(13_000)
        );
        assert_eq!(
            p.tax_forgiveness.per_dependent_child,
            Money::from_dollars(9_500)
        );
        assert_eq!(p.tax_forgiveness.step_amount, Money::from_dollars(250));
        assert_eq!(
            p.other_deductions.pa_able_annual_limit,
            Money::from_dollars(19_000)
        );

        let bad = PARAMS_TOML.replace("step_amount", "step_size");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn schedule_sp_table_boundaries_match_spec() {
        let sp = &Params::load().tax_forgiveness;
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(6_500), 0, false, sp),
            Rate::percent("100").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(6_501), 0, false, sp),
            Rate::percent("90").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(7_000), 0, false, sp),
            Rate::percent("80").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(8_750), 0, false, sp),
            Rate::percent("10").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(8_751), 0, false, sp),
            Rate::ZERO
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(32_000), 2, true, sp),
            Rate::percent("100").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(34_250), 2, true, sp),
            Rate::percent("10").unwrap()
        );
        assert_eq!(
            schedule_sp_forgiveness_rate(Money::from_dollars(34_251), 2, true, sp),
            Rate::ZERO
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pa/pa-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pa/pa-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_forgiveness() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pa/pa-senior-retirement-forgiveness.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_loss_isolation() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pa/pa-investor-treasury-loss-isolation.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pa/pa-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["pa.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected errors: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
