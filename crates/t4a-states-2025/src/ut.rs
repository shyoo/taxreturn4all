//! Utah tax year 2025 module (`Form TC-40`, `TC-40A`, `TC-40W`).
//!
//! Tier 1 full-year resident core:
//! - Federal AGI starting point (`TC-40` Line 4), state tax refund subtraction (`Line 7`),
//!   U.S. government obligation interest subtraction (`TC-40A` Part 2 Code `71`, `Line 8`), and
//!   non-Utah municipal bond interest addition (`TC-40A` Part 1 Code `57`, `Line 5`).
//! - TY2025 `4.5%` flat tax (`Line 10`, enacted by `H.B. 106` retrospective to Jan. 1, 2025).
//! - Taxpayer Tax Credit (`Lines 11–20`): `$2,111` per qualifying dependent (doubled to `$4,222`
//!   for dependents born in 2025 via `Line 2c`) plus federal standard/itemized deduction minus
//!   Schedule A state income tax, `6%` initial credit phased out at `1.3%` above filing-status
//!   base thresholds.
//! - Qualified Exempt Taxpayer check (`Line 21`, including federal `Schedule 1-A Line 37` senior
//!   enhanced deduction).
//! - Core nonrefundable credits (`Code AH` Social Security Benefits Credit, `Code 18` Age-1952
//!   Retirement Credit, `Code AJ` Military Retirement Credit, `Code AT` Child Tax Credit under
//!   age 6, `Code AM` 20% Utah EITC) and Utah withholding (`Line 33` / `TC-40W`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS,
    deserialize_percent_rate, eval_flat_tax, register_tier1_resident_interview,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
};

/// The Utah TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ut.toml");

const UT_RETURN_CITE: &str = "UT TC-40 (2025) p.1 (ut-stc.tc40.2025); UT TC-40 Instructions (2025) pp.7-24 (ut-stc.tc40inst.2025)";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatusMoney {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl ByStatusMoney {
    pub fn for_status(&self, status: &str) -> Money {
        match status {
            "mfj" => self.mfj,
            "mfs" => self.mfs,
            "hoh" => self.hoh,
            "qss" => self.qss,
            _ => self.single,
        }
    }
}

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
pub struct TaxpayerTaxCreditParams {
    pub source: String,
    pub dependent_exemption: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub credit_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub phaseout_base: ByStatusMoney,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseStdDeductionParams {
    pub single: Money,
    pub mfj: Money,
    pub hoh: Money,
    pub qss: Money,
    pub mfs_spouse_not_itemizing: Money,
    pub mfs_spouse_itemizing: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifiedExemptTaxpayerParams {
    pub source: String,
    pub base_std_deduction: BaseStdDeductionParams,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecurityCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub threshold: ByStatusMoney,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementCreditParams {
    pub source: String,
    pub born_on_or_before: Date,
    pub max_per_person: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub threshold: ByStatusMoney,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilitaryRetirementCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildTaxCreditParams {
    pub source: String,
    pub amount_per_child: Money,
    pub max_age_exclusive: i32,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub threshold: ByStatusMoney,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UtahEitcParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub federal_eitc_pct: Rate,
}

/// Verified TY2025 Utah tax parameters from `params/ut.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub taxpayer_tax_credit: TaxpayerTaxCreditParams,
    pub qualified_exempt_taxpayer: QualifiedExemptTaxpayerParams,
    pub social_security_credit: SocialSecurityCreditParams,
    pub retirement_credit: RetirementCreditParams,
    pub military_retirement_credit: MilitaryRetirementCreditParams,
    pub child_tax_credit: ChildTaxCreditParams,
    pub utah_eitc: UtahEitcParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ut.toml"))
    }
}

struct DependentAgeCounts {
    born_in_2025: i64,
    under_age_6: i64,
}

fn count_qualifying_child_ages(ctx: &EvalContext, max_age_exclusive: i32) -> DependentAgeCounts {
    let filing_status = ctx.get_str("us.filing_status").unwrap_or("single");
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (filing_status == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return DependentAgeCounts {
            born_in_2025: 0,
            under_age_6: 0,
        };
    }

    let mut born_in_2025 = 0i64;
    let mut under_age_6 = 0i64;

    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |field: &str| ctx.get_str(&format!("{prefix}{field}"));
        let b = |field: &str| ctx.get_bool(&format!("{prefix}{field}"));
        let n = |field: &str| ctx.get_integer(&format!("{prefix}{field}"));

        if b("custodial_parent_released_claim") || b("multiple_support_agreement") {
            continue;
        }
        let child_rel = matches!(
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
        if !child_rel {
            continue;
        }
        let credit_citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien")
        );
        if !credit_citizen || !b("ssn_valid_for_employment") {
            continue;
        }
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        if !joint || b("provided_over_half_own_support") {
            continue;
        }
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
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
        if !residency {
            continue;
        }
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (filing_status == "mfj" && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        if !younger && !b("is_permanently_totally_disabled") {
            continue;
        }

        let age = dob.age_on(2025, 12, 31);
        if age < 17 && dob.year == 2025 {
            born_in_2025 += 1;
        }
        if age < max_age_exclusive {
            under_age_6 += 1;
        }
    }

    DependentAgeCounts {
        born_in_2025,
        under_age_6,
    }
}

fn register_page1_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let return_cite = Citation::new(UT_RETURN_CITE);
    let tax_cite = Citation::new(params.flat_tax.source.clone());
    let ttc_cite = Citation::new(params.taxpayer_tax_credit.source.clone());
    let exempt_cite = Citation::new(params.qualified_exempt_taxpayer.source.clone());

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l0.residency_tp",
        "Primary taxpayer full-year Utah resident indicator (Y/N)",
        "\"Y\" if ut.residency is full_year_resident or unset, else \"N\"",
        vec![return_cite.clone()],
        vec!["ut.residency".into()],
        |ctx| {
            let code = match ctx.get_str("ut.residency") {
                None | Some("" | "full_year_resident") => "Y",
                Some(_) => "N",
            };
            Value::Text(code.into())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l1.code",
        "Form TC-40 Line 1 filing status code",
        "1 = Single, 2 = MFJ, 3 = MFS, 4 = HOH, 5 = QSS",
        vec![return_cite.clone()],
        vec!["us.filing_status".into()],
        |ctx| {
            let code = match ctx.get_str("us.filing_status") {
                Some("mfj") => "2",
                Some("mfs") => "3",
                Some("hoh") => "4",
                Some("qss") => "5",
                _ => "1",
            };
            Value::Text(code.into())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l2a",
        "Qualifying dependents age 16 and under",
        "Count of IRC § 24 qualifying dependents under age 17 (us.dependents.ctc_count)",
        vec![return_cite.clone()],
        vec!["us.dependents.ctc_count".into()],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.ctc_count")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l2b",
        "Other qualifying dependents",
        "Other qualifying dependents (us.dependents.odc_count)",
        vec![return_cite.clone()],
        vec!["us.dependents.odc_count".into()],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.odc_count")),
    ))?;

    let max_ctc_age = params.child_tax_credit.max_age_exclusive;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l2c",
        "Qualifying dependents born in 2025",
        "Count of Line 2a qualifying dependents born in calendar year 2025 (doubles exemption)",
        vec![return_cite.clone()],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.person.*.**".into(),
        ],
        move |ctx| Value::Integer(count_qualifying_child_ages(ctx, max_ctc_age).born_in_2025),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l2d",
        "Total qualifying dependent exemptions",
        "ut.tc40.l2a + ut.tc40.l2b + ut.tc40.l2c",
        vec![return_cite.clone()],
        vec![
            "ut.tc40.l2a".into(),
            "ut.tc40.l2b".into(),
            "ut.tc40.l2c".into(),
        ],
        |ctx| {
            Value::Integer(
                ctx.get_integer("ut.tc40.l2a")
                    + ctx.get_integer("ut.tc40.l2b")
                    + ctx.get_integer("ut.tc40.l2c"),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l4",
        "Federal adjusted gross income",
        "Federal Form 1040 Line 11a/11b rounded to whole dollars",
        vec![return_cite.clone()],
        vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
        |ctx| {
            let fagi = if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            };
            Value::Money(fagi.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l5",
        "Additions to income (TC-40A Part 1)",
        "Non-Utah municipal bond interest (Code 57)",
        vec![return_cite.clone()],
        vec!["ut.muni_interest_non_ut".into()],
        |ctx| {
            Value::Money(
                ctx.get_money("ut.muni_interest_non_ut")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l6",
        "Total Utah income",
        "ut.tc40.l4 + ut.tc40.l5",
        vec![return_cite.clone()],
        vec!["ut.tc40.l4".into(), "ut.tc40.l5".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l4") + ctx.get_money("ut.tc40.l5")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l7",
        "State tax refund included on federal return",
        "us.sch1.l1 rounded to whole dollars",
        vec![return_cite.clone()],
        vec!["us.sch1.l1".into()],
        |ctx| Value::Money(ctx.get_money("us.sch1.l1").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l8",
        "Subtractions from income (TC-40A Part 2)",
        "Interest from U.S. government obligations (Code 71: 1099-INT Box 3 + 1099-OID Box 8)",
        vec![return_cite],
        vec!["us.1099-int.*.box3".into(), "us.1099-oid.*.box8".into()],
        |ctx| {
            let sub = ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8");
            Value::Money(sub.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l9",
        "Utah taxable income or loss",
        "ut.tc40.l6 - (ut.tc40.l7 + ut.tc40.l8)",
        vec![tax_cite.clone()],
        vec![
            "ut.tc40.l6".into(),
            "ut.tc40.l7".into(),
            "ut.tc40.l8".into(),
        ],
        |ctx| {
            Value::Money(
                ctx.get_money("ut.tc40.l6")
                    - (ctx.get_money("ut.tc40.l7") + ctx.get_money("ut.tc40.l8")),
            )
        },
    ))?;

    let flat_rate = params.flat_tax.rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l10",
        "Utah income tax before credits (4.5%)",
        "max(0, ut.tc40.l9) * 4.5% rounded to nearest whole dollar",
        vec![tax_cite],
        vec!["ut.tc40.l9".into()],
        move |ctx| {
            let tax = eval_flat_tax(ctx.get_money("ut.tc40.l9"), flat_rate).round_dollars();
            Value::Money(tax)
        },
    ))?;

    let dep_exemption = params.taxpayer_tax_credit.dependent_exemption;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l11",
        "Utah personal exemption",
        "ut.tc40.l2d * $2,111",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l2d".into()],
        move |ctx| {
            let count = ctx.get_integer("ut.tc40.l2d").max(0);
            Value::Money(Money::from_cents(dep_exemption.cents() * count))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l12",
        "Federal standard or itemized deductions",
        "us.f1040.l12e rounded to whole dollars",
        vec![ttc_cite.clone()],
        vec!["us.f1040.l12e".into()],
        |ctx| {
            Value::Money(
                ctx.get_money("us.f1040.l12e")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l13",
        "Total Utah exemptions and federal deductions",
        "ut.tc40.l11 + ut.tc40.l12",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l11".into(), "ut.tc40.l12".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l11") + ctx.get_money("ut.tc40.l12")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l14",
        "State income tax included in federal Schedule A",
        "If federal itemized without sales tax election, max(0, us.scha.l5e - us.scha.l5b - us.scha.l5c); else $0",
        vec![ttc_cite.clone()],
        vec![
            "us.f1040.itemizes".into(),
            "us.scha.sales_tax_election".into(),
            "us.scha.l5e".into(),
            "us.scha.l5b".into(),
            "us.scha.l5c".into(),
        ],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") && !ctx.get_bool("us.scha.sales_tax_election") {
                let state_tax = (ctx.get_money("us.scha.l5e")
                    - ctx.get_money("us.scha.l5b")
                    - ctx.get_money("us.scha.l5c"))
                .non_negative()
                .round_dollars();
                Value::Money(state_tax)
            } else {
                Value::Money(Money::ZERO)
            }
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l15",
        "Net exemptions and federal deductions",
        "max(0, ut.tc40.l13 - ut.tc40.l14)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l13".into(), "ut.tc40.l14".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l13") - ctx.get_money("ut.tc40.l14")).non_negative(),
            )
        },
    ))?;

    let ttc_rate = params.taxpayer_tax_credit.credit_rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l16",
        "Initial taxpayer tax credit before phase-out",
        "ut.tc40.l15 * 6% rounded to whole dollars",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l15".into()],
        move |ctx| Value::Money(ctx.get_money("ut.tc40.l15").mul_rate_dollars(ttc_rate)),
    ))?;

    let phaseout_base = params.taxpayer_tax_credit.phaseout_base.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l17",
        "Taxpayer tax credit base phase-out threshold",
        "Filing-status base phase-out amount ($18,213 / $27,320 / $36,426)",
        vec![ttc_cite.clone()],
        vec!["us.filing_status".into()],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            Value::Money(phaseout_base.for_status(fs))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l18",
        "Income subject to taxpayer tax credit phase-out",
        "max(0, ut.tc40.l9 - ut.tc40.l17)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l9".into(), "ut.tc40.l17".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l9") - ctx.get_money("ut.tc40.l17")).non_negative(),
            )
        },
    ))?;

    let ttc_phaseout_rate = params.taxpayer_tax_credit.phaseout_rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l19",
        "Taxpayer tax credit phase-out amount",
        "ut.tc40.l18 * 1.3% rounded to whole dollars",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l18".into()],
        move |ctx| {
            Value::Money(
                ctx.get_money("ut.tc40.l18")
                    .mul_rate_dollars(ttc_phaseout_rate),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l20",
        "Utah taxpayer tax credit",
        "max(0, ut.tc40.l16 - ut.tc40.l19)",
        vec![ttc_cite],
        vec!["ut.tc40.l16".into(), "ut.tc40.l19".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l16") - ctx.get_money("ut.tc40.l19")).non_negative(),
            )
        },
    ))?;

    let base_std = params.qualified_exempt_taxpayer.base_std_deduction.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l21",
        "Qualified exempt taxpayer",
        "True if Federal AGI <= federal base standard deduction (excluding age/blind extra amounts) + Schedule 1-A Line 37 senior enhanced deduction",
        vec![exempt_cite.clone()],
        vec![
            "ut.tc40.l4".into(),
            "us.filing_status".into(),
            "us.spouse.itemizes_separate".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.f1040.ws.std_ded_dep.l4a".into(),
            "us.sch1a.l37".into(),
        ],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (fs == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            let fed_base = if fs == "mfs" && ctx.get_bool("us.spouse.itemizes_separate") {
                base_std.mfs_spouse_itemizing
            } else if is_dep {
                ctx.get_money("us.f1040.ws.std_ded_dep.l4a")
            } else {
                match fs {
                    "mfj" => base_std.mfj,
                    "hoh" => base_std.hoh,
                    "qss" => base_std.qss,
                    "mfs" => base_std.mfs_spouse_not_itemizing,
                    _ => base_std.single,
                }
            };
            let threshold = fed_base + ctx.get_money("us.sch1a.l37").non_negative();
            Value::Bool(ctx.get_money("ut.tc40.l4") <= threshold)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l22",
        "Utah income tax",
        "$0 if Qualified Exempt Taxpayer (Line 21); else max(0, ut.tc40.l10 - ut.tc40.l20)",
        vec![exempt_cite],
        vec![
            "ut.tc40.l21".into(),
            "ut.tc40.l10".into(),
            "ut.tc40.l20".into(),
        ],
        |ctx| {
            if ctx.get_bool("ut.tc40.l21") {
                Value::Money(Money::ZERO)
            } else {
                Value::Money(
                    (ctx.get_money("ut.tc40.l10") - ctx.get_money("ut.tc40.l20")).non_negative(),
                )
            }
        },
    ))?;

    Ok(())
}

fn register_page2_rules(graph: &mut Graph, params: &Params) -> Result<(), GraphError> {
    let return_cite = Citation::new(UT_RETURN_CITE);
    let ss_cite = Citation::new(params.social_security_credit.source.clone());
    let ret_cite = Citation::new(params.retirement_credit.source.clone());
    let mil_cite = Citation::new(params.military_retirement_credit.source.clone());
    let ctc_cite = Citation::new(params.child_tax_credit.source.clone());
    let eitc_cite = Citation::new(params.utah_eitc.source.clone());

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l23",
        "Utah tax from Page 1",
        "Copies ut.tc40.l22",
        vec![return_cite.clone()],
        vec!["ut.tc40.l22".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l22")),
    ))?;

    let ss_params = params.social_security_credit.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.ah",
        "Social Security benefits credit (TC-40A Code AH)",
        "max(0, us.f1040.l6b * 4.5% - max(0, (l9 - code57 + us.f1040.l2a) - ss_thresh) * 2.5%)",
        vec![ss_cite],
        vec![
            "us.filing_status".into(),
            "us.f1040.l6b".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l9".into(),
            "ut.tc40.l5".into(),
        ],
        move |ctx| {
            let ss_taxable = ctx.get_money("us.f1040.l6b").non_negative();
            if ss_taxable.is_zero() {
                return Value::Money(Money::ZERO);
            }
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let gross_credit = ss_taxable.mul_rate_dollars(ss_params.rate);
            let magi = (ctx.get_money("ut.tc40.l9") - ctx.get_money("ut.tc40.l5")
                + ctx.get_money("us.f1040.l2a"))
            .non_negative();
            let thresh = ss_params.threshold.for_status(fs);
            let reduction = (magi - thresh)
                .non_negative()
                .mul_rate_dollars(ss_params.phaseout_rate);
            Value::Money((gross_credit - reduction).non_negative())
        },
    ))?;

    let ret_params = params.retirement_credit.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.c18",
        "Retirement credit (TC-40A Code 18)",
        "For taxpayers born on or before 1952-12-31: max(0, ($450 * qualifying spouses) - max(0, MAGI - ret_thresh) * 2.5%)",
        vec![ret_cite],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l6".into(),
            "ut.tc40.l5".into(),
        ],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let tp_qual = ctx
                .get_date("us.taxpayer.dob")
                .is_some_and(|d| d <= ret_params.born_on_or_before);
            let sp_qual = fs == "mfj"
                && ctx
                    .get_date("us.spouse.dob")
                    .is_some_and(|d| d <= ret_params.born_on_or_before);
            let qual_count = i64::from(tp_qual) + i64::from(sp_qual);
            if qual_count == 0 {
                return Value::Money(Money::ZERO);
            }
            let base = Money::from_cents(ret_params.max_per_person.cents() * qual_count);
            let magi = (ctx.get_money("ut.tc40.l6") - ctx.get_money("ut.tc40.l5")
                + ctx.get_money("us.f1040.l2a"))
            .non_negative();
            let thresh = ret_params.threshold.for_status(fs);
            let reduction = (magi - thresh)
                .non_negative()
                .mul_rate_dollars(ret_params.phaseout_rate);
            Value::Money((base - reduction).non_negative())
        },
    ))?;

    let mil_rate = params.military_retirement_credit.rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.aj",
        "Military retirement credit (TC-40A Code AJ)",
        "ut.military_retirement_pay * 4.5% rounded to whole dollars",
        vec![mil_cite],
        vec!["ut.military_retirement_pay".into()],
        move |ctx| {
            let mil = ctx.get_money("ut.military_retirement_pay").non_negative();
            Value::Money(mil.mul_rate_dollars(mil_rate))
        },
    ))?;

    let ctc_params = params.child_tax_credit.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.at",
        "Utah child tax credit (TC-40A Code AT)",
        "$1,000 per qualifying child under age 6 phased out at 10% above filing-status threshold",
        vec![ctc_cite],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.person.*.**".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l6".into(),
            "ut.tc40.l5".into(),
        ],
        move |ctx| {
            let children_under_6 =
                count_qualifying_child_ages(ctx, ctc_params.max_age_exclusive).under_age_6;
            if children_under_6 == 0 {
                return Value::Money(Money::ZERO);
            }
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let base = Money::from_cents(ctc_params.amount_per_child.cents() * children_under_6);
            let magi = (ctx.get_money("ut.tc40.l6") - ctx.get_money("ut.tc40.l5")
                + ctx.get_money("us.f1040.l2a"))
            .non_negative();
            let thresh = ctc_params.threshold.for_status(fs);
            let reduction = (magi - thresh)
                .non_negative()
                .mul_rate_dollars(ctc_params.phaseout_rate);
            Value::Money((base - reduction).non_negative())
        },
    ))?;

    let eitc_pct = params.utah_eitc.federal_eitc_pct;
    let mut am_deps = vec!["us.f1040.l27a".to_string()];
    am_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.am",
        "Utah earned income tax credit (TC-40A Code AM)",
        "20% of Federal EITC (us.f1040.l27a), capped at Utah W-2 wages",
        vec![eitc_cite],
        am_deps,
        move |ctx| {
            let fed_eitc = ctx.get_money("us.f1040.l27a").non_negative();
            let ut_wages = sum_state_w2_wages(ctx, "UT").non_negative();
            if fed_eitc.is_zero() || ut_wages.is_zero() {
                Value::Money(Money::ZERO)
            } else {
                Value::Money(fed_eitc.mul_rate_dollars(eitc_pct).min(ut_wages))
            }
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l24",
        "Total apportionable nonrefundable credits (TC-40A Part 3)",
        "max(Code 18, Code AH + Code AJ) + Code AT + Code AM",
        vec![return_cite.clone()],
        vec![
            "ut.tc40a.c18".into(),
            "ut.tc40a.ah".into(),
            "ut.tc40a.aj".into(),
            "ut.tc40a.at".into(),
            "ut.tc40a.am".into(),
        ],
        |ctx| {
            let senior_ret = ctx
                .get_money("ut.tc40a.c18")
                .max(ctx.get_money("ut.tc40a.ah") + ctx.get_money("ut.tc40a.aj"));
            let total = senior_ret + ctx.get_money("ut.tc40a.at") + ctx.get_money("ut.tc40a.am");
            Value::Money(total)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l25",
        "Utah tax after apportionable credits",
        "max(0, ut.tc40.l23 - ut.tc40.l24)",
        vec![return_cite.clone()],
        vec!["ut.tc40.l23".into(), "ut.tc40.l24".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l23") - ctx.get_money("ut.tc40.l24")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l26",
        "Nonapportionable nonrefundable credits (TC-40A Part 4)",
        "TC-40S credit for income tax paid to another state ($0 in Tier 1; ut.other_state_credit_claimed emits Unsupported)",
        vec![return_cite.clone()],
        vec!["ut.other_state_credit_claimed".into()],
        |ctx| {
            let _ = ctx.get_bool("ut.other_state_credit_claimed");
            Value::Money(Money::ZERO)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l27",
        "Utah tax after nonapportionable credits",
        "max(0, ut.tc40.l25 - ut.tc40.l26)",
        vec![return_cite.clone()],
        vec!["ut.tc40.l25".into(), "ut.tc40.l26".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l25") - ctx.get_money("ut.tc40.l26")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l31",
        "Utah use tax",
        "ut.use_tax (default $0)",
        vec![return_cite.clone()],
        vec!["ut.use_tax".into()],
        |ctx| Value::Money(ctx.get_money("ut.use_tax").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l32",
        "Total Utah tax, use tax, and additions to tax",
        "ut.tc40.l27 + ut.tc40.l31",
        vec![return_cite.clone()],
        vec!["ut.tc40.l27".into(), "ut.tc40.l31".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l27") + ctx.get_money("ut.tc40.l31")),
    ))?;

    let mut l33_deps = Vec::new();
    l33_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    l33_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l33",
        "Total Utah tax withheld (TC-40W)",
        "Sum of UT-tagged W-2 Box 17 and 1099/W-2G state tax withheld",
        vec![return_cite.clone()],
        l33_deps,
        |ctx| {
            let wh = sum_state_w2_withholding(ctx, "UT") + sum_state_1099_withholding(ctx, "UT");
            Value::Money(wh.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l34",
        "Utah prepayments and prior-year refund applied",
        "ut.estimated_payments",
        vec![return_cite.clone()],
        vec!["ut.estimated_payments".into()],
        |ctx| {
            Value::Money(
                ctx.get_money("ut.estimated_payments")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l38",
        "Total Utah withholding and refundable credits",
        "ut.tc40.l33 + ut.tc40.l34",
        vec![return_cite.clone()],
        vec!["ut.tc40.l33".into(), "ut.tc40.l34".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l33") + ctx.get_money("ut.tc40.l34")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l39",
        "Utah tax due",
        "max(0, ut.tc40.l32 - ut.tc40.l38)",
        vec![return_cite.clone()],
        vec!["ut.tc40.l32".into(), "ut.tc40.l38".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l32") - ctx.get_money("ut.tc40.l38")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l41",
        "Utah total due",
        "ut.tc40.l39",
        vec![return_cite.clone()],
        vec!["ut.tc40.l39".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l39")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l42",
        "Utah refund",
        "max(0, ut.tc40.l38 - ut.tc40.l32)",
        vec![return_cite],
        vec!["ut.tc40.l38".into(), "ut.tc40.l32".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l38") - ctx.get_money("ut.tc40.l32")).non_negative(),
            )
        },
    ))?;

    Ok(())
}

fn register_summary_and_scope_rules(graph: &mut Graph) -> Result<(), GraphError> {
    let return_cite = Citation::new(UT_RETURN_CITE);

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.agi",
        "Utah Federal AGI",
        "TC-40 Line 4 Federal Adjusted Gross Income",
        vec![return_cite.clone()],
        vec!["ut.tc40.l4".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l4")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.total_tax",
        "Utah total tax",
        "TC-40 Line 32 total tax, use tax, and additions to tax",
        vec![return_cite.clone()],
        vec!["ut.tc40.l32".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l32")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.refund_or_owed",
        "Utah refund (+) or amount owed (-)",
        "ut.tc40.l38 - ut.tc40.l32",
        vec![return_cite.clone()],
        vec!["ut.tc40.l38".into(), "ut.tc40.l32".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l38") - ctx.get_money("ut.tc40.l32")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.scope",
        "Utah Tier 1 scope guard",
        "Flags part-year/nonresident returns (TC-40B), TC-40S other-state credit, unmodeled TC-40A adjustments/credits, and ut.unsupported.*",
        vec![return_cite],
        vec![
            "ut.residency".into(),
            "ut.other_state_credit_claimed".into(),
            "ut.tc40a.other_additions".into(),
            "ut.tc40a.other_subtractions".into(),
            "ut.tc40a.other_credits".into(),
            "ut.unsupported.*".into(),
        ],
        |ctx| {
            if let Some(res) = ctx.get_str("ut.residency")
                && res != "full_year_resident"
            {
                ctx.emit_unsupported(
                    format!("Utah residency status {res:?} (Form TC-40B) is outside Tier 1 full-year resident scope"),
                    vec!["ut.residency".into()],
                    Some(UT_RETURN_CITE.into()),
                );
            }
            if ctx.get_bool("ut.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "Utah credit for income tax paid to another state (Form TC-40S / Code AP, Line 26) is outside Tier 1 scope",
                    vec!["ut.other_state_credit".into()],
                    Some(UT_RETURN_CITE.into()),
                );
            }
            for (fact_id, desc) in [
                (
                    "ut.tc40a.other_additions",
                    "Unmodeled TC-40A Part 1 additions to income",
                ),
                (
                    "ut.tc40a.other_subtractions",
                    "Unmodeled TC-40A Part 2 subtractions from income",
                ),
                (
                    "ut.tc40a.other_credits",
                    "Unmodeled TC-40A Parts 3–5 credits (my529, adoption, pass-through, etc.)",
                ),
            ] {
                if !ctx.get_money(fact_id).is_zero() {
                    ctx.emit_unsupported(
                        format!("{desc} ({fact_id}) are outside Tier 1 scope"),
                        vec![fact_id.into()],
                        Some(UT_RETURN_CITE.into()),
                    );
                }
            }
            for (key, _) in ctx.query("ut.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported Utah Tier 1 scope"),
                    vec![key.to_string()],
                    Some(UT_RETURN_CITE.into()),
                );
            }
            Value::Bool(true)
        },
    ))?;

    Ok(())
}

/// Utah TY2025 [`StateModule`] (`Form TC-40`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Utah2025;

impl StateModule for Utah2025 {
    fn state_code(&self) -> &str {
        "ut"
    }

    fn display_name(&self) -> &str {
        "Utah"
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
        Some("tc40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("tc40", "Form TC-40 — Utah Individual Income Tax Return"),
            StateFormMeta::new("tc40a", "Schedule TC-40A — Supplemental Schedule"),
            StateFormMeta::new("tc40w", "Schedule TC-40W — Utah Withholding Tax Schedule"),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();
        graph.register_batch(|g| {
            register_page1_rules(g, params)?;
            register_page2_rules(g, params)?;
            register_summary_and_scope_rules(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ut", "Utah", UT_RETURN_CITE, false);

        registry.register_question(
            QuestionDef::new(
                "ut.muni_interest_non_ut",
                QuestionKind::Money,
                "ut",
                "Non-Utah municipal bond interest (TC-40A Part 1 Code 57)",
            )
            .with_help("Interest on municipal or state obligations issued outside Utah (not exempt under Utah law) is added back to income.")
            .with_citation(UT_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.military_retirement_pay",
                QuestionKind::Money,
                "ut",
                "Taxable military retirement pay included in federal AGI (TC-40A Code AJ)",
            )
            .with_citation(UT_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.use_tax",
                QuestionKind::Money,
                "ut",
                "Utah consumer use tax (TC-40 Line 31)",
            )
            .with_citation(UT_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.tc40a.other_additions",
                QuestionKind::Money,
                "ut",
                "Other Utah additions to income (TC-40A Part 1)",
            )
            .with_citation(UT_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.tc40a.other_subtractions",
                QuestionKind::Money,
                "ut",
                "Other Utah subtractions from income (TC-40A Part 2)",
            )
            .with_citation(UT_RETURN_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.tc40a.other_credits",
                QuestionKind::Money,
                "ut",
                "Other Utah tax credits (TC-40A Parts 3–5)",
            )
            .with_citation(UT_RETURN_CITE),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ut.summary.total_tax".into()),
            refund_or_owed_line: Some("ut.summary.refund_or_owed".into()),
            agi_line: Some("ut.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "tc40" | "ut.tc40" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ut.tc40.l39")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ut-stc.tc40inst.2025 p.13 ("Paper Returns", PDF p.15) & p.1 (PDF p.3)
        let mailing_address = if due > Money::ZERO {
            vec![
                "Utah State Tax Commission".into(),
                "210 N 1950 W".into(),
                "Salt Lake City, UT 84134-0266".into(),
            ]
        } else {
            vec![
                "Utah State Tax Commission".into(),
                "210 N 1950 W".into(),
                "Salt Lake City, UT 84134-0260".into(),
            ]
        };
        // ut-stc.tc40inst.2025 pp.13, 15 (PDF pp.15, 17)
        let mut attachments = vec![
            "Keep Forms W-2 and 1099 with your records; do not attach them to Form TC-40.".into(),
            "Attach required schedules (such as TC-40A or TC-40W); submit Form TC-40 page 3 only if entries appear on it.".into(),
            "Sign and date Form TC-40 page 2 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, enclose payment and payment coupon TC-547 (or pay online at tap.utah.gov).".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }
}

/// Builds the Utah TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Utah2025)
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
        m.register_rules(&mut graph).expect("ut register_rules");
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
            let val = graph.get_value(line_id);
            if let Some(actual_i) = val.as_integer() {
                let expected_i: i64 = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad int {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    actual_i, expected_i,
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            } else {
                let expected_money: Money = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    val.as_money(),
                    Some(expected_money),
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            }
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("4.5").unwrap());
        assert_eq!(
            p.taxpayer_tax_credit.dependent_exemption,
            Money::from_dollars(2_111)
        );
        assert_eq!(
            p.taxpayer_tax_credit.credit_rate,
            Rate::percent("6").unwrap()
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_rate,
            Rate::percent("1.3").unwrap()
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.single,
            Money::from_dollars(18_213)
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.hoh,
            Money::from_dollars(27_320)
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.mfj,
            Money::from_dollars(36_426)
        );
        assert_eq!(
            p.retirement_credit.born_on_or_before,
            Date::new(1952, 12, 31)
        );
        assert_eq!(p.retirement_credit.max_per_person, Money::from_dollars(450));
        assert_eq!(p.child_tax_credit.max_age_exclusive, 6);
        assert_eq!(
            p.child_tax_credit.amount_per_child,
            Money::from_dollars(1_000)
        );
        assert_eq!(p.utah_eitc.federal_eitc_pct, Rate::percent("20").unwrap());

        let bad = PARAMS_TOML.replace("dependent_exemption", "dep_exempt");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn born_in_2025_doubles_dependent_exemption_and_triggers_ctc() {
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).unwrap();
        let m = module();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        graph.set_value("us.filing_status", Value::Enum("mfj".into()));
        graph.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 5, 1)));
        graph.set_value("us.spouse.dob", Value::Date(Date::new(1991, 6, 1)));
        graph.set_value("us.person.0.relationship", Value::Enum("son".into()));
        graph.set_value("us.person.0.dob", Value::Date(Date::new(2025, 3, 15)));
        graph.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        graph.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        graph.set_value(
            "us.person.0.residency_birth_death_exception_confirmed",
            Value::Bool(true),
        );
        graph.set_value("ut.residency", Value::Enum("full_year_resident".into()));

        assert_eq!(graph.get_value("ut.tc40.l2a").as_integer(), Some(1));
        assert_eq!(graph.get_value("ut.tc40.l2c").as_integer(), Some(1));
        assert_eq!(graph.get_value("ut.tc40.l2d").as_integer(), Some(2));
        assert_eq!(
            graph.get_value("ut.tc40.l11").as_money(),
            Some(Money::from_dollars(4_222))
        );
        assert_eq!(
            graph.get_value("ut.tc40a.at").as_money(),
            Some(Money::from_dollars(1_000))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ut/ut-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ut/ut-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_social_security() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ut/ut-senior-social-security.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ut/ut-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ut/ut-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ut.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected errors: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
