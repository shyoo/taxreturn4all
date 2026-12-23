//! Pennsylvania tax year 2026 module (`Form PA-40`, `Schedule SP`, & `Schedule G-L`).
//!
//! Tier 1 full-year resident core (`research/specs/2026/pa/resident.md`) and Tier 2 part-year,
//! nonresident, reciprocity, and Schedule G-L expansion (`research/specs/2026/pa/phase2.md`):
//! - Eight enumerated classes of PA income (`PA-40` Lines 1c–8) with strict non-offsetting loss
//!   isolation (`Line 9` sums only positive class amounts; no cross-class or spousal loss offset,
//!   no standard deduction, no personal exemptions).
//! - Part-year & nonresident direct 8-class allocation (`pa.pynr.*` overrides, nonresident
//!   exemption for non-business intangible interest/dividends, and `IN / MD / NJ / OH / VA / WV`
//!   interstate wage reciprocity on W-2 compensation).
//! - U.S. government obligation interest (`1099-INT` Box 3 / `1099-OID` Box 8) is exempt on Line 2
//!   and included in Schedule SP Eligibility Income.
//! - Mutual fund capital gain distributions (`1099-DIV` Box 2a) are classified on Line 3
//!   (Dividends) and excluded from Line 5 (Schedule D).
//! - Social Security benefits and eligible retirement distributions (`1099-R` Codes 7, 3, 4) are
//!   100% exempt from both `PA-40` and `Schedule SP`.
//! - Flat `3.07%` tax (`Line 12`), `Schedule SP` Special Tax Forgiveness (`Line 21`, Tables 1 & 2,
//!   with PY/NR worldwide eligibility confirmation gate), and `Schedule G-L` Resident Credit
//!   (`Line 22`, blocking nonresident claims, reciprocal wage states, foreign taxes, and local
//!   political-subdivision taxes).
//! - Explicit TY2026 `Unsupported` boundary for the Working Pennsylvanians Tax Credit (`pa.wptc`,
//!   10% of federal EITC `us.f1040.l27a > $0` pending 2026 PA-40 instructions).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_rate_ostc, eval_flat_tax, is_wage_reciprocal, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Pennsylvania TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/pa.toml");

const PA_RETURN_CITE: &str = "2026 REV-413 (I) (pa-dor.rev413i.2026); 2026 REV-414 (I) (pa-dor.rev414i.2026); PA PIT Guide Overview (pa-dor.pit-guide-overview.2026); PA-40/PA-40 IN (2025) baseline";
const PA_SP_CITE: &str = "PA PIT Guide Tax Forgiveness (pa-dor.pit-guide-forgiveness.2026); 2026 REV-414 (I) Line 5 (pa-dor.rev414i.2026)";
const PA_WPTC_CITE: &str = "PA DOR Working Pennsylvanians Tax Credit (pa-dor.wptc.2026)";
const PA_SCHGL_CITE: &str = "PA PIT Guide Deductions & Credits pp.3-4 (pa-dor.pit-guide-deductions-credits.2025); PA-40 IN (2025) pp.11, 22 (pa-dor.pa40in.2025)";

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
    pub estimated_tax_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub wptc_rate: Rate,
    pub pa_able_annual_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleGlParams {
    pub source: String,
    pub round_credit_to_dollars: bool,
}

/// Verified TY2026 Pennsylvania tax parameters from `params/pa.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub deductions_and_exemptions: DeductionsAndExemptionsParams,
    pub income_classes: IncomeClassesParams,
    pub tax_forgiveness: TaxForgivenessParams,
    pub other_deductions: OtherDeductionsParams,
    pub schedule_gl: ScheduleGlParams,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaResidency {
    FullYearResident,
    PartYearResident,
    Nonresident,
}

impl PaResidency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("pa.residency") {
            Some("part_year_resident") => Self::PartYearResident,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYearResident,
        }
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
    for (id, val) in ctx.query(&format!("{base}.box12.*.code")) {
        if val
            .as_str()
            .is_some_and(|code| matches!(code.trim(), "D" | "E" | "G"))
        {
            let slot_prefix = id.trim_end_matches(".code");
            total += ctx.get_money(&format!("{slot_prefix}.amount"));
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
        let age = dob.age_on(2026, 12, 31);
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

fn pa_source_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = sum_state_w2_wages(ctx, "PA");
    for base in doc_bases(ctx, "w2") {
        let is_pa = ctx
            .get_str(&format!("{base}.box15"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("PA"));
        if is_pa && ctx.get(&format!("{base}.box16")).is_absent() {
            total += ctx.get_money(&format!("{base}.box1")) + w2_box12_pa_deferrals(ctx, &base);
        }
    }
    total
}

fn resident_total_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = pa_source_w2_wages(ctx);
    for base in doc_bases(ctx, "w2") {
        let is_pa = ctx
            .get_str(&format!("{base}.box15"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("PA"));
        if !is_pa {
            total += ctx.get_money(&format!("{base}.box1")) + w2_box12_pa_deferrals(ctx, &base);
        }
    }
    total
}

fn class_value_by_residency(
    ctx: &EvalContext,
    pynr_fact: &str,
    allow_nonresident: bool,
    allow_negative: bool,
    full_year: impl FnOnce(&EvalContext) -> Money,
) -> Money {
    let raw = match PaResidency::from_ctx(ctx) {
        PaResidency::FullYearResident => full_year(ctx),
        PaResidency::PartYearResident => {
            if !ctx.get(pynr_fact).is_absent() {
                ctx.get_money(pynr_fact)
            } else {
                full_year(ctx)
            }
        }
        PaResidency::Nonresident => {
            if allow_nonresident {
                ctx.get_money(pynr_fact)
            } else {
                Money::ZERO
            }
        }
    };
    let clamped = if allow_negative {
        raw
    } else {
        raw.non_negative()
    };
    clamped.round_dollars()
}

fn register_income_class_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let ic_cite = Citation::new(params.income_classes.source.clone());

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l1a",
        "Gross compensation",
        "PA-taxable W-2 and other compensation (resident: Box 16 for PA W-2s or Box 1 + 401k/403b/457 deferrals; PY/NR: pa.pynr.wages override, reciprocal domicile $0, or PA W-2s)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.wages".into(),
            "pa.nr.domicile_state".into(),
            "us.w2.*.**".into(),
            "us.household_employee_wages".into(),
            "us.tips_not_on_w2".into(),
            "us.other_earned_income".into(),
        ],
        |ctx| {
            let total = match PaResidency::from_ctx(ctx) {
                PaResidency::FullYearResident => {
                    resident_total_w2_wages(ctx)
                        + ctx.get_money("us.household_employee_wages")
                        + ctx.get_money("us.tips_not_on_w2")
                        + ctx.get_money("us.other_earned_income")
                }
                PaResidency::PartYearResident => {
                    if !ctx.get("pa.pynr.wages").is_absent() {
                        ctx.get_money("pa.pynr.wages")
                    } else {
                        pa_source_w2_wages(ctx)
                    }
                }
                PaResidency::Nonresident => {
                    if !ctx.get("pa.pynr.wages").is_absent() {
                        ctx.get_money("pa.pynr.wages")
                    } else if ctx
                        .get_str("pa.nr.domicile_state")
                        .is_some_and(|st| is_wage_reciprocal("pa", st))
                    {
                        Money::ZERO
                    } else {
                        pa_source_w2_wages(ctx)
                    }
                }
            };
            Value::Money(total.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l1b",
        "Unreimbursed employee business expenses",
        "Schedule UE employee business expenses ($0 in Tier 1/2; non-zero triggers Unsupported)",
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
        "Taxable interest + non-PA municipal bond interest (excludes U.S. government obligations on 1099-INT Box 3 / 1099-OID Box 8; $0 for nonresidents; PY uses pa.pynr.interest if set)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.interest".into(),
            "us.1099-int.*.box1".into(),
            "us.1099-oid.*.box1".into(),
            "us.1099-oid.*.box2".into(),
            "pa.muni_interest_non_pa".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.interest",
                false,
                false,
                |c| {
                    c.sum_money("us.1099-int.*.box1")
                        + c.sum_money("us.1099-oid.*.box1")
                        + c.sum_money("us.1099-oid.*.box2")
                        + c.get_money("pa.muni_interest_non_pa").non_negative()
                },
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l3",
        "Dividend and capital gains distributions income (Schedule B)",
        "1099-DIV Box 1a ordinary dividends plus Box 2a mutual fund capital gain distributions ($0 for nonresidents; PY uses pa.pynr.dividends if set)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.dividends".into(),
            "us.1099-div.*.box1a".into(),
            "us.1099-div.*.box2a".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.dividends",
                false,
                false,
                |c| c.sum_money("us.1099-div.*.box1a") + c.sum_money("us.1099-div.*.box2a"),
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l4",
        "Net income or loss from business, profession, or farm",
        "Schedule C and Schedule F net income or loss (losses isolated to Line 4; PY/NR uses pa.pynr.business_net)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.business_net".into(),
            "us.sch1.l3".into(),
            "us.sch1.l6".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.business_net",
                true,
                true,
                |c| c.get_money("us.sch1.l3") + c.get_money("us.sch1.l6"),
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l5",
        "Net gain or loss from sale, exchange, or disposition of property (Schedule D)",
        "Net property disposition gain/loss excluding 1099-DIV Box 2a distributions and federal capital loss carryovers (PY/NR uses pa.pynr.property_gain)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.property_gain".into(),
            "us.schd.l16".into(),
            "us.schd.l13".into(),
            "us.schd.l6".into(),
            "us.schd.l14".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.property_gain",
                true,
                true,
                |c| {
                    c.get_money("us.schd.l16")
                        - c.get_money("us.schd.l13")
                        - c.get_money("us.schd.l6")
                        - c.get_money("us.schd.l14")
                },
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l6",
        "Net income or loss from rents, royalties, patents, and copyrights",
        "Schedule E net income or loss (losses isolated to Line 6; PY/NR uses pa.pynr.rents_royalties)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.rents_royalties".into(),
            "us.sch1.l5".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.rents_royalties",
                true,
                true,
                |c| c.get_money("us.sch1.l5"),
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l7",
        "Estate or trust income (Schedule J)",
        "Positive Pennsylvania estate or trust income ($0 if absent; PY/NR uses pa.pynr.estate_trust)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.estate_trust".into(),
            "pa.estate_trust_income".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.estate_trust",
                true,
                false,
                |c| c.get_money("pa.estate_trust_income"),
            ))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l8",
        "Gambling and lottery winnings (Schedule T)",
        "Net non-PA-lottery gambling and lottery winnings (>= $0; PY/NR uses pa.pynr.gambling)",
        vec![ic_cite.clone()],
        vec![
            "pa.residency".into(),
            "pa.pynr.gambling".into(),
            "us.sch1.l8b".into(),
        ],
        |ctx| {
            Value::Money(class_value_by_residency(
                ctx,
                "pa.pynr.gambling",
                true,
                false,
                |c| c.get_money("us.sch1.l8b"),
            ))
        },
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

    let schgl_cite = Citation::new(params.schedule_gl.source.clone());
    let round_gl = params.schedule_gl.round_credit_to_dollars;
    graph.register_derived(DerivedNodeDef::new(
        "pa.schgl.limit",
        "Schedule G-L PA rate limit",
        "round_dollars(max(0, pa.ostc.qualifying_income) * 3.07%)",
        vec![schgl_cite.clone()],
        vec![
            "pa.other_state_credit_claimed".into(),
            "pa.ostc.qualifying_income".into(),
        ],
        move |ctx| {
            if !ctx.get_bool("pa.other_state_credit_claimed") {
                return Value::Money(Money::ZERO);
            }
            let qual = ctx.get_money("pa.ostc.qualifying_income").non_negative();
            if qual.is_zero() || flat_rate <= Rate::ZERO {
                return Value::Money(Money::ZERO);
            }
            let limit = if round_gl {
                qual.mul_rate_dollars(flat_rate).non_negative()
            } else {
                qual.mul_rate(flat_rate).non_negative()
            };
            Value::Money(limit)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "pa.pa40.l22",
        "Resident credit (Schedule G-L)",
        "min(pa.ostc.tax_paid, pa.schgl.limit, pa.pa40.l12); $0 if nonresident, reciprocal-state wages, foreign tax, or local political-subdivision tax",
        vec![schgl_cite],
        vec![
            "pa.other_state_credit_claimed".into(),
            "pa.residency".into(),
            "pa.ostc.other_state".into(),
            "pa.ostc.qualifying_income".into(),
            "pa.ostc.tax_paid".into(),
            "pa.ostc.non_wage_income".into(),
            "pa.ostc.is_foreign_or_local".into(),
            "pa.pa40.l12".into(),
        ],
        move |ctx| {
            if !ctx.get_bool("pa.other_state_credit_claimed") {
                return Value::Money(Money::ZERO);
            }

            let residency = PaResidency::from_ctx(ctx);
            let other_state = ctx.get_str("pa.ostc.other_state").unwrap_or("").trim();
            let is_foreign_or_local = ctx.get_bool("pa.ostc.is_foreign_or_local")
                || other_state.eq_ignore_ascii_case("FOREIGN");
            let is_reciprocal_wage = !other_state.is_empty()
                && is_wage_reciprocal("pa", other_state)
                && !ctx.get_bool("pa.ostc.non_wage_income");

            let mut blocked = false;
            if residency == PaResidency::Nonresident {
                ctx.emit_error(
                    "Pennsylvania Schedule G-L Resident Credit is only available to full-year or part-year residents; nonresidents cannot claim Line 22.",
                    vec!["pa.pa40.l22".into(), "pa.residency".into()],
                    Some(PA_SCHGL_CITE.into()),
                );
                blocked = true;
            }
            if is_foreign_or_local {
                ctx.emit_error(
                    "Pennsylvania Schedule G-L allows no credit for taxes paid to a foreign country or to a political subdivision (city, county, or municipal tax) of another state.",
                    vec!["pa.pa40.l22".into(), "pa.ostc.is_foreign_or_local".into()],
                    Some(PA_SCHGL_CITE.into()),
                );
                blocked = true;
            }
            if is_reciprocal_wage {
                ctx.emit_error(
                    format!(
                        "Pennsylvania has an interstate wage reciprocity agreement with {other_state}; Schedule G-L credit is disallowed for wage taxes unless pa.ostc.non_wage_income is true."
                    ),
                    vec!["pa.pa40.l22".into(), "pa.ostc.other_state".into()],
                    Some(PA_SCHGL_CITE.into()),
                );
                blocked = true;
            }
            if blocked {
                return Value::Money(Money::ZERO);
            }

            let ostc = eval_flat_rate_ostc(
                ctx.get_money("pa.ostc.qualifying_income").non_negative(),
                flat_rate,
                ctx.get_money("pa.pa40.l12").non_negative(),
                ctx.get_money("pa.ostc.tax_paid").non_negative(),
                round_gl,
            );
            Value::Money(ostc.credit)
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
        vec![return_cite],
        vec!["pa.pa40.l29".into()],
        |ctx| Value::Money(ctx.get_money("pa.pa40.l29")),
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
        "Pennsylvania Tier 2 scope guard",
        "Flags unrecognized residency, PY/NR Schedule SP without worldwide confirmation, Working Pennsylvanians Tax Credit (pa.wptc), early 1099-R without basis, Schedule UE/O/DC, nonconforming depreciation, spousal loss split, and pa.unsupported.*",
        vec![
            Citation::new(PA_RETURN_CITE),
            Citation::new(PA_SP_CITE),
            Citation::new(PA_WPTC_CITE),
        ],
        vec![
            "pa.residency".into(),
            "pa.pa40.l12".into(),
            "pa.pa40sp.l15".into(),
            "pa.sp.worldwide_eligibility_confirmed".into(),
            "pa.local_tax_applicable".into(),
            "pa.unreimbursed_employee_expenses".into(),
            "pa.schedule_o_deductions".into(),
            "pa.schedule_dc_claimed".into(),
            "pa.wptc.opt_out".into(),
            "pa.unsupported.*".into(),
            "us.f1040.l27a".into(),
            "us.1099-r.*.**".into(),
            "us.f2106.l10".into(),
            "us.f4562.required".into(),
            "us.f4562.l22".into(),
            "us.filing_status".into(),
            "us.1099-b.*.**".into(),
        ],
        move |ctx| {
            if let Some(res) = ctx.get_str("pa.residency")
                && !matches!(
                    res,
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                ctx.emit_unsupported(
                    format!("Pennsylvania residency status {res:?} is unrecognized"),
                    vec!["pa.residency".into()],
                    Some(PA_RETURN_CITE.into()),
                );
            }
            let residency = PaResidency::from_ctx(ctx);
            let sp_rate = ctx.get_rate("pa.pa40sp.l15").unwrap_or(Rate::ZERO);
            if matches!(
                residency,
                PaResidency::PartYearResident | PaResidency::Nonresident
            ) && ctx.get_money("pa.pa40.l12") > Money::ZERO
                && sp_rate > Rate::ZERO
                && !ctx.get_bool("pa.sp.worldwide_eligibility_confirmed")
            {
                ctx.emit_unsupported(
                    "Pennsylvania Schedule SP Tax Forgiveness on part-year or nonresident returns depends on worldwide eligibility income received inside and outside PA; confirm worldwide eligibility before claiming.",
                    vec!["pa.schedule_sp_pynr".into()],
                    Some(PA_SP_CITE.into()),
                );
            }
            if ctx.get_money("us.f1040.l27a") > Money::ZERO && !ctx.get_bool("pa.wptc.opt_out") {
                ctx.emit_unsupported(
                    "Working Pennsylvanians Tax Credit (10% of federal EITC, enacted Nov. 12, 2025) is outside Tier 2 scope pending 2026 PA-40 line instructions and cap confirmation",
                    vec!["pa.wptc".into()],
                    Some(PA_WPTC_CITE.into()),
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

/// Pennsylvania TY2026 [`StateModule`] (`Form PA-40`, `Schedule SP`, & `Schedule G-L`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Pennsylvania2026;

impl StateModule for Pennsylvania2026 {
    fn state_code(&self) -> &str {
        "pa"
    }

    fn display_name(&self) -> &str {
        "Pennsylvania"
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
            StateFormMeta::new(
                "pa.schgl",
                "PA-40 Schedule G-L — Resident Credit for Taxes Paid to Other States",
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
        register_tier2_ostc_interview(registry, "pa", "Pennsylvania", PA_SCHGL_CITE);

        let is_nonresident =
            |g: &Graph| g.get_value("pa.residency").as_str() == Some("nonresident");
        let is_part_year =
            |g: &Graph| g.get_value("pa.residency").as_str() == Some("part_year_resident");
        let is_pynr = |g: &Graph| {
            matches!(
                g.get_value("pa.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        };
        let is_ostc_claimed =
            |g: &Graph| g.get_value("pa.other_state_credit_claimed").as_bool() == Some(true);

        registry.register_question(
            QuestionDef::new(
                "pa.nr.domicile_state",
                QuestionKind::Text,
                "pa",
                "Nonresident domicile state (two-letter USPS code)",
            )
            .with_help("Residents of IN, MD, NJ, OH, VA, and WV are exempt from PA tax on W-2 compensation under interstate wage reciprocity agreements.")
            .with_condition(is_nonresident)
            .with_citation(PA_SCHGL_CITE),
        );

        for (fact, label, py_only) in [
            (
                "pa.pynr.wages",
                "PA-source or PA-period W-2 compensation override (PA-40 Line 1a)",
                false,
            ),
            (
                "pa.pynr.interest",
                "PA-resident-period interest income (PA-40 Line 2)",
                true,
            ),
            (
                "pa.pynr.dividends",
                "PA-resident-period dividend income (PA-40 Line 3)",
                true,
            ),
            (
                "pa.pynr.business_net",
                "PA-source or PA-period net business/farm income or loss (PA-40 Line 4)",
                false,
            ),
            (
                "pa.pynr.property_gain",
                "PA-source or PA-period net gain or loss from property (PA-40 Line 5)",
                false,
            ),
            (
                "pa.pynr.rents_royalties",
                "PA-source or PA-period rents, royalties, patents, and copyrights (PA-40 Line 6)",
                false,
            ),
            (
                "pa.pynr.estate_trust",
                "PA-source or PA-period estate or trust income (PA-40 Line 7)",
                false,
            ),
            (
                "pa.pynr.gambling",
                "PA-source or PA-period gambling and lottery winnings (PA-40 Line 8)",
                false,
            ),
        ] {
            let q = QuestionDef::new(fact, QuestionKind::Money, "pa", label)
                .with_citation(PA_RETURN_CITE);
            let q = if py_only {
                q.with_condition(is_part_year)
            } else {
                q.with_condition(is_pynr)
            };
            registry.register_question(q);
        }

        registry.register_question(
            QuestionDef::new(
                "pa.ostc.non_wage_income",
                QuestionKind::Bool,
                "pa",
                "Other-state income in reciprocal state is non-wage income (e.g., business or rental)",
            )
            .with_help("Schedule G-L disallows wage taxes paid to IN, MD, NJ, OH, VA, or WV unless the income is non-wage income.")
            .with_condition(is_ostc_claimed)
            .with_citation(PA_SCHGL_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.ostc.is_foreign_or_local",
                QuestionKind::Bool,
                "pa",
                "Tax was paid to a foreign country or local political subdivision (city/county/municipal)",
            )
            .with_help("Pennsylvania Schedule G-L allows no credit for foreign taxes or local/municipal taxes of another state.")
            .with_condition(is_ostc_claimed)
            .with_citation(PA_SCHGL_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "pa.sp.worldwide_eligibility_confirmed",
                QuestionKind::Bool,
                "pa",
                "Confirmed worldwide Schedule SP eligibility income for part-year or nonresident return",
            )
            .with_help("Part-year and nonresident Schedule SP Tax Forgiveness requires worldwide eligibility income received both inside and outside PA.")
            .with_condition(is_pynr)
            .with_citation(PA_SP_CITE),
        );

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

        registry.register_question(
            QuestionDef::new(
                "pa.wptc.opt_out",
                QuestionKind::Bool,
                "pa",
                "Opt out of Working Pennsylvanians Tax Credit",
            )
            .with_citation(PA_WPTC_CITE),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("pa.summary.total_tax".into()),
            refund_or_owed_line: Some("pa.summary.refund_or_owed".into()),
            agi_line: Some("pa.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 PA-40 / PA-40 IN release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // PA-40 IN (2025) p. 26 mailing addresses carried for TY2026 pre-filing.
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
                "TY2026 paper Form PA-40 PDF export is disabled pending 2026 PA-40 / PA-40 IN release.".into(),
                "Attach legible copies of all Form(s) W-2 and 1099 showing Pennsylvania income tax withheld.".into(),
                "Mailing addresses carried from PA-40 IN (2025) p. 26 pending 2026 PA-40 IN.".into(),
            ],
        })
    }
}

/// Builds the Pennsylvania TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Pennsylvania2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_pa_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    fn assert_no_error_or_unsupported(g: &Graph) {
        let bad: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            .collect();
        assert!(bad.is_empty(), "unexpected Error/Unsupported: {bad:#?}");
    }

    #[test]
    fn params_load_and_verify_ty2026_values() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("3.07").unwrap());
        assert_eq!(p.other_deductions.estimated_tax_threshold, d(14_000));
        assert_eq!(p.other_deductions.wptc_rate, Rate::percent("10").unwrap());
        assert!(p.schedule_gl.round_credit_to_dollars);
        let bad = PARAMS_TOML.replace("step_amount", "step_size");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn metadata_and_interview_include_tier2_forms_and_questions() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        let forms = m.forms();
        assert!(forms.iter().any(|f| {
            f.id == "pa.schgl"
                && f.label == "PA-40 Schedule G-L — Resident Credit for Taxes Paid to Other States"
        }));
        for form in &forms {
            assert_eq!(m.form_required(&form.id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "pa.residency",
            "pa.nr.domicile_state",
            "pa.pynr.wages",
            "pa.pynr.interest",
            "pa.pynr.dividends",
            "pa.pynr.business_net",
            "pa.pynr.property_gain",
            "pa.pynr.rents_royalties",
            "pa.pynr.estate_trust",
            "pa.pynr.gambling",
            "pa.ostc.other_state",
            "pa.ostc.qualifying_income",
            "pa.ostc.tax_paid",
            "pa.ostc.non_wage_income",
            "pa.ostc.is_foreign_or_local",
            "pa.sp.worldwide_eligibility_confirmed",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }
    }

    #[test]
    fn wptc_boundary_triggers_unsupported_when_fed_eitc_nonzero() {
        let mut g = setup_pa_graph();
        g.set_value("pa.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l27a", Value::Money(d(500)));

        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "pa.wptc")
        }));
    }

    #[test]
    fn worked_example_1_nonresident_tx_w2_zero_tax() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l1c").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("pa.pa40.l9").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("pa.pa40.l12").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn worked_example_2_nonresident_pa_w2_and_fl_interest() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(50_000)));
        g.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
        g.set_value("us.w2.0.box17", Value::Money(d(1_535)));
        g.set_value("us.1099-int.0.box1", Value::Money(d(10_000)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l1c").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("pa.pa40.l2").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("pa.pa40.l9").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("pa.pa40.l12").as_money(), Some(d(1_535)));
        assert_eq!(g.get_value("pa.pa40.l13").as_money(), Some(d(1_535)));
        assert_eq!(g.get_value("pa.pa40.l29").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn worked_example_3_nonresident_reciprocity_nj_full_refund() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("nonresident".into()));
        g.set_value("pa.nr.domicile_state", Value::Text("NJ".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box17", Value::Money(d(1_842)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l1c").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("pa.pa40.l12").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("pa.pa40.l13").as_money(), Some(d(1_842)));
        assert_eq!(g.get_value("pa.pa40.l30").as_money(), Some(d(1_842)));
    }

    #[test]
    fn worked_example_4_resident_schedule_gl_ny_credit() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        g.set_value("pa.other_state_credit_claimed", Value::Bool(true));
        g.set_value("pa.ostc.other_state", Value::Text("NY".into()));
        g.set_value("pa.ostc.qualifying_income", Value::Money(d(60_000)));
        g.set_value("pa.ostc.tax_paid", Value::Money(d(3_500)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l9").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("pa.pa40.l12").as_money(), Some(d(3_070)));
        assert_eq!(g.get_value("pa.schgl.limit").as_money(), Some(d(1_842)));
        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(d(1_842)));
        assert_eq!(
            g.get_value("pa.summary.total_tax").as_money(),
            Some(d(1_228))
        );
    }

    #[test]
    fn worked_example_5_and_schedule_gl_blocks() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(50_000)));
        g.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(50_000)));
        g.set_value("us.w2.1.box15", Value::Text("NJ".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(50_000)));
        g.set_value("pa.other_state_credit_claimed", Value::Bool(true));
        g.set_value("pa.ostc.other_state", Value::Text("NJ".into()));
        g.set_value("pa.ostc.qualifying_income", Value::Money(d(50_000)));
        g.set_value("pa.ostc.tax_paid", Value::Money(d(2_000)));
        g.recompute_all();

        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "pa.ostc.other_state")
        }));

        // Non-wage income in reciprocal state is allowed.
        g.set_value("pa.ostc.non_wage_income", Value::Bool(true));
        g.recompute_all();
        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(d(1_535)));

        // Political subdivision / foreign tax is blocked.
        g.set_value("pa.ostc.is_foreign_or_local", Value::Bool(true));
        g.recompute_all();
        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "pa.ostc.is_foreign_or_local")
        }));

        g.set_value("pa.ostc.is_foreign_or_local", Value::Bool(false));
        g.set_value("pa.ostc.other_state", Value::Text("FOREIGN".into()));
        g.recompute_all();
        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        // Nonresident claiming Schedule G-L is blocked.
        g.set_value("pa.residency", Value::Enum("nonresident".into()));
        g.set_value("pa.ostc.other_state", Value::Text("NY".into()));
        g.recompute_all();
        assert_eq!(g.get_value("pa.pa40.l22").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "pa.residency")
        }));
    }

    #[test]
    fn part_year_box12_fallback_pynr_overrides_and_scope_guards() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("part_year_resident".into()));
        // PA W-2 without Box 16 uses Box 1 + Box 12 D/E/G deferrals; non-PA W-2 excluded.
        g.set_value("us.w2.0.box1", Value::Money(d(30_000)));
        g.set_value("us.w2.0.box12a.code", Value::Text("D".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(d(2_000)));
        g.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g.set_value("us.w2.1.box1", Value::Money(d(20_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(20_000)));
        g.set_value("pa.pynr.interest", Value::Money(d(500)));
        g.set_value("pa.pynr.business_net", Value::Money(d(-3_000)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l1c").as_money(), Some(d(32_000)));
        assert_eq!(g.get_value("pa.pa40.l2").as_money(), Some(d(500)));
        assert_eq!(g.get_value("pa.pa40.l4").as_money(), Some(d(-3_000)));
        assert_eq!(g.get_value("pa.pa40.l9").as_money(), Some(d(32_500)));
        assert_eq!(g.get_value("pa.pa40.l12").as_money(), Some(d(998)));

        // Low-income PY/NR with positive l12 and l15 > 0 triggers pa.schedule_sp_pynr until confirmed.
        g.set_value("pa.pynr.wages", Value::Money(d(5_000)));
        g.set_value("pa.pynr.interest", Value::Money(Money::ZERO));
        g.recompute_all();
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "pa.schedule_sp_pynr")
        }));

        g.set_value("pa.sp.worldwide_eligibility_confirmed", Value::Bool(true));
        g.recompute_all();
        assert_no_error_or_unsupported(&g);

        // Unrecognized residency emits Unsupported.
        g.set_value("pa.residency", Value::Enum("diplomat".into()));
        g.recompute_all();
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "pa.residency")
        }));
    }

    #[test]
    fn w2_overflow_box12_deferral_included_in_pa_gross_comp() {
        let mut g = setup_pa_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("pa.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(50_000)));
        g.set_value("us.w2.0.box15", Value::Text("NY".into()));
        g.set_value("us.w2.0.box12a.code", Value::Text("D".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(d(2_000)));
        g.set_value("us.w2.0.box12.4.code", Value::Text("E".into()));
        g.set_value("us.w2.0.box12.4.amount", Value::Money(d(1_500)));
        g.recompute_all();

        assert_no_error_or_unsupported(&g);
        assert_eq!(g.get_value("pa.pa40.l1a").as_money(), Some(d(53_500)));
    }
}
