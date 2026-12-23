//! Utah tax year 2026 module (`Form TC-40`, `TC-40_A`, `TC-40_B`, `TC-40_S`, `TC-150`, `TC-40_W`).
//!
//! Tier 1 full-year resident core and Tier 2 PY/NR + OSTC expansion on the redesigned 2026
//! `Form TC-40` per `research/specs/2026/ut/resident.md`, `research/specs/2026/ut/phase2.md`,
//! and `params/ut.toml`:
//! - Federal AGI starting point (`TC-40` Line 2), non-Utah municipal bond interest addition
//!   (`TC-40_A` Part 5 `AD007PT`, Line 3), state tax refund subtraction (Line 5), and U.S.
//!   government obligation interest subtraction (`TC-40_A` Part 6 `SU001PT`, Line 6).
//! - TY2026 `4.45%` flat tax (`Line 8`, `S.B. 60`).
//! - Taxpayer Tax Credit (`Lines 9-18`): `$2,167` per qualifying dependent (doubled to `$4,334`
//!   for dependents born in 2026 via `Line 1c`) plus federal standard/itemized deduction minus
//!   Schedule A state income tax, `6%` initial credit phased out at `1.3%` above `$18,696` /
//!   `$28,045` / `$37,392`.
//! - Redesigned Line 19 Qualified Exempt Taxpayer (`H.B. 60` (2025)): compares Utah taxable income
//!   (`TC-40` Line 7) against 2026 federal base standard deduction (`$16,100`/`$24,150`/`$32,200`)
//!   plus `us.sch1a.l37`.
//! - `TC-150` / `TC-40_A` Part 1 apportionable nonrefundable credits (`AN005PT` Social Security
//!   Benefits Credit at `4.45%`, `AN003PT` Retirement Credit born `<= 1952-12-31`, `AN004PT`
//!   Military Retirement Credit at `4.45%`, `AN002PT` Utah Child Tax Credit with raised
//!   `$30,500`/`$49,000`/`$61,000` thresholds per `H.B. 290`, `AN001PT` 20% Utah EITC) and Utah
//!   withholding (`Line 30a` / `TC-40_W`).
//! - Form `TC-40_B` (`ut.tc40b.*`): part-year / nonresident 4-decimal apportionment (`Line 39`
//!   clamped `[0.0000, 1.0000]`) applied to `Line 40 = max(0, l20 - l21)` -> `Line 41` ->
//!   `TC-40 Line 22`.
//! - Form `TC-40_S` (`ut.tc40s.*` / `NN008PT`): full-year and qualifying part-year resident
//!   credit for income tax paid to another U.S. state, D.C., or U.S. possession using a 4-decimal
//!   ratio capped at `1.0000` -> `TC-40 Line 23` (nonresidents excluded with `Error`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_tax, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Utah TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ut.toml");

const UT_RATIO_DECIMAL_PLACES: u32 = 4;

const UT_RETURN_CITE: &str = "UT TC-40 (2026 FINAL) (ut-stc.tc40.2026); UT TC-40 Instructions (2026 Draft) (ut-stc.tc40inst.2026)";
const UT_TC40B_CITE: &str = "UT TC-40_B (2026 FINAL) (ut-stc.tc40.2026); UT TC-40 Instructions (2026 Draft) pp.26-28 (ut-stc.tc40inst.2026)";
const UT_TC40S_CITE: &str = "UT TC-40_S (2026 FINAL) (ut-stc.tc40.2026); UT TC-40 Instructions (2026 Draft) pp.18-19 (ut-stc.tc40inst.2026)";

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

/// Verified TY2026 Utah tax parameters from `params/ut.toml`.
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
    born_in_2026: i64,
    under_age_6: i64,
}

fn count_qualifying_child_ages(ctx: &EvalContext, max_age_exclusive: i32) -> DependentAgeCounts {
    let filing_status = ctx.get_str("us.filing_status").unwrap_or("single");
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (filing_status == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return DependentAgeCounts {
            born_in_2026: 0,
            under_age_6: 0,
        };
    }

    let mut born_in_2026 = 0i64;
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

        let age = dob.age_on(2026, 12, 31);
        if age < 17 && dob.year == 2026 {
            born_in_2026 += 1;
        }
        if age < max_age_exclusive {
            under_age_6 += 1;
        }
    }

    DependentAgeCounts {
        born_in_2026,
        under_age_6,
    }
}

fn is_triggered_unsupported(val: &Value) -> bool {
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
        match ctx.get_str("ut.residency").map(str::trim) {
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

struct OstcEligibility {
    residency: Residency,
    local_or_foreign_flag: bool,
    foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ut.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("ut.ostc.is_local_or_foreign");
        let foreign_code = other_upper == "FOREIGN";
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "UT"
        );
        Self {
            residency,
            local_or_foreign_flag,
            foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.local_or_foreign_flag
            || self.foreign_code
            || self.no_tax_jurisdiction
    }
}

fn register_part2_and_tax_credit_rules(
    graph: &mut Graph,
    params: &Params,
) -> Result<(), GraphError> {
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
        "ut.tc40.l0.filing_status",
        "Form TC-40 filing status code",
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

    // Redesigned 2026 TC-40 Part 2 Lines 1a-1c, 1
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l1a",
        "Qualifying dependents age 16 and under",
        "Count of IRC § 24 qualifying dependents under age 17 (us.dependents.ctc_count)",
        vec![return_cite.clone()],
        vec!["us.dependents.ctc_count".into()],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.ctc_count")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l1b",
        "Other qualifying dependents",
        "Other qualifying dependents (us.dependents.odc_count)",
        vec![return_cite.clone()],
        vec!["us.dependents.odc_count".into()],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.odc_count")),
    ))?;

    let max_ctc_age = params.child_tax_credit.max_age_exclusive;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l1c",
        "Qualifying dependents born in 2026",
        "Count of Line 1a qualifying dependents born in calendar year 2026 (doubles exemption)",
        vec![return_cite.clone()],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.person.*.**".into(),
        ],
        move |ctx| Value::Integer(count_qualifying_child_ages(ctx, max_ctc_age).born_in_2026),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l1",
        "Total qualifying dependents",
        "ut.tc40.l1a + ut.tc40.l1b + ut.tc40.l1c",
        vec![return_cite.clone()],
        vec![
            "ut.tc40.l1a".into(),
            "ut.tc40.l1b".into(),
            "ut.tc40.l1c".into(),
        ],
        |ctx| {
            Value::Integer(
                ctx.get_integer("ut.tc40.l1a")
                    + ctx.get_integer("ut.tc40.l1b")
                    + ctx.get_integer("ut.tc40.l1c"),
            )
        },
    ))?;

    // Lines 2-8: FAGI, TC-40_A Part 5/6 adjustments, Utah taxable income, 4.45% flat tax
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l2",
        "Federal adjusted gross income",
        "Federal Form 1040 Line 11a (fallback 11b) rounded to whole dollars",
        vec![return_cite.clone()],
        vec!["us.f1040.l11a".into(), "us.f1040.l11b".into()],
        |ctx| {
            let fagi = if !ctx.get("us.f1040.l11a").is_absent() {
                ctx.get_money("us.f1040.l11a")
            } else {
                ctx.get_money("us.f1040.l11b")
            };
            Value::Money(fagi.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l3",
        "Additions to income (TC-40_A Part 5)",
        "Non-Utah municipal bond interest (Code AD007PT)",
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
        "ut.tc40.l4",
        "Total income",
        "ut.tc40.l2 + ut.tc40.l3",
        vec![return_cite.clone()],
        vec!["ut.tc40.l2".into(), "ut.tc40.l3".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l2") + ctx.get_money("ut.tc40.l3")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l5",
        "State tax refund included on federal return",
        "us.sch1.l1 rounded to whole dollars",
        vec![return_cite.clone()],
        vec!["us.sch1.l1".into()],
        |ctx| Value::Money(ctx.get_money("us.sch1.l1").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l6",
        "Subtractions from income (TC-40_A Part 6)",
        "Interest from U.S. government obligations (Code SU001PT: 1099-INT Box 3 + 1099-OID Box 8)",
        vec![return_cite],
        vec!["us.1099-int.*.box3".into(), "us.1099-oid.*.box8".into()],
        |ctx| {
            let sub = ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8");
            Value::Money(sub.non_negative().round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l7",
        "Utah taxable income or loss",
        "ut.tc40.l4 - (ut.tc40.l5 + ut.tc40.l6)",
        vec![tax_cite.clone()],
        vec![
            "ut.tc40.l4".into(),
            "ut.tc40.l5".into(),
            "ut.tc40.l6".into(),
        ],
        |ctx| {
            Value::Money(
                ctx.get_money("ut.tc40.l4")
                    - (ctx.get_money("ut.tc40.l5") + ctx.get_money("ut.tc40.l6")),
            )
        },
    ))?;

    let flat_over = params.flat_tax.over;
    let flat_rate = params.flat_tax.rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l8",
        "Utah tax (4.45%)",
        "round_dollars(max(0, ut.tc40.l7) * 4.45%)",
        vec![tax_cite],
        vec!["ut.tc40.l7".into()],
        move |ctx| {
            let taxable = (ctx.get_money("ut.tc40.l7") - flat_over).non_negative();
            Value::Money(eval_flat_tax(taxable, flat_rate).round_dollars())
        },
    ))?;

    // Lines 9-18: Taxpayer Tax Credit
    let dep_exemption = params.taxpayer_tax_credit.dependent_exemption;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l9",
        "Utah personal exemption",
        "ut.tc40.l1 * $2,167",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l1".into()],
        move |ctx| {
            let count = ctx.get_integer("ut.tc40.l1").max(0);
            Value::Money(Money::from_cents(dep_exemption.cents() * count))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l10",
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
        "ut.tc40.l11",
        "Total exemptions and std/itemized deductions",
        "ut.tc40.l9 + ut.tc40.l10",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l9".into(), "ut.tc40.l10".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l9") + ctx.get_money("ut.tc40.l10")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l12",
        "State income tax in federal Schedule A",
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
        "ut.tc40.l13",
        "Total exemptions and federal deductions",
        "max(0, ut.tc40.l11 - ut.tc40.l12)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l11".into(), "ut.tc40.l12".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l11") - ctx.get_money("ut.tc40.l12")).non_negative(),
            )
        },
    ))?;

    let ttc_rate = params.taxpayer_tax_credit.credit_rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l14",
        "Initial credit before phase-out",
        "round_dollars(ut.tc40.l13 * 6%)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l13".into()],
        move |ctx| Value::Money(ctx.get_money("ut.tc40.l13").mul_rate_dollars(ttc_rate)),
    ))?;

    let phaseout_base = params.taxpayer_tax_credit.phaseout_base.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l15",
        "Base phase-out amount",
        "Filing-status base phase-out threshold ($18,696 / $28,045 / $37,392)",
        vec![ttc_cite.clone()],
        vec!["us.filing_status".into()],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            Value::Money(phaseout_base.for_status(fs))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l16",
        "Income subject to phase-out",
        "max(0, ut.tc40.l7 - ut.tc40.l15)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l7".into(), "ut.tc40.l15".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l7") - ctx.get_money("ut.tc40.l15")).non_negative(),
            )
        },
    ))?;

    let ttc_phaseout_rate = params.taxpayer_tax_credit.phaseout_rate;
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l17",
        "Phase-out amount",
        "round_dollars(ut.tc40.l16 * 1.3%)",
        vec![ttc_cite.clone()],
        vec!["ut.tc40.l16".into()],
        move |ctx| {
            Value::Money(
                ctx.get_money("ut.tc40.l16")
                    .mul_rate_dollars(ttc_phaseout_rate),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l18",
        "Taxpayer tax credit",
        "max(0, ut.tc40.l14 - ut.tc40.l17)",
        vec![ttc_cite],
        vec!["ut.tc40.l14".into(), "ut.tc40.l17".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l14") - ctx.get_money("ut.tc40.l17")).non_negative(),
            )
        },
    ))?;

    // Lines 19-20: H.B. 60 (2025) Qualified Exempt Taxpayer comparing Line 7 against fed base std ded + sch1a.l37
    let base_std = params.qualified_exempt_taxpayer.base_std_deduction.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l19",
        "Qualified exempt taxpayer",
        "True if Utah taxable income (Line 7) <= federal base standard deduction + Schedule 1-A Line 37 senior deduction",
        vec![exempt_cite.clone()],
        vec![
            "ut.tc40.l7".into(),
            "us.filing_status".into(),
            "us.spouse.itemizes_separate".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.std_deduction.total".into(),
            "us.std_deduction.additional".into(),
            "us.sch1a.l37".into(),
        ],
        move |ctx| {
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (fs == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            let fed_base = if fs == "mfs" && ctx.get_bool("us.spouse.itemizes_separate") {
                base_std.mfs_spouse_itemizing
            } else if is_dep {
                (ctx.get_money("us.std_deduction.total")
                    - ctx.get_money("us.std_deduction.additional"))
                .non_negative()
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
            Value::Bool(ctx.get_money("ut.tc40.l7") <= threshold)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l20",
        "Utah income tax",
        "$0 if Qualified Exempt Taxpayer (Line 19); else max(0, ut.tc40.l8 - ut.tc40.l18)",
        vec![exempt_cite],
        vec![
            "ut.tc40.l19".into(),
            "ut.tc40.l8".into(),
            "ut.tc40.l18".into(),
        ],
        |ctx| {
            if ctx.get_bool("ut.tc40.l19") {
                Value::Money(Money::ZERO)
            } else {
                Value::Money(
                    (ctx.get_money("ut.tc40.l8") - ctx.get_money("ut.tc40.l18")).non_negative(),
                )
            }
        },
    ))?;

    Ok(())
}

fn register_credits_and_payments_rules(
    graph: &mut Graph,
    params: &Params,
) -> Result<(), GraphError> {
    let return_cite = Citation::new(UT_RETURN_CITE);
    let ss_cite = Citation::new(params.social_security_credit.source.clone());
    let ret_cite = Citation::new(params.retirement_credit.source.clone());
    let mil_cite = Citation::new(params.military_retirement_credit.source.clone());
    let ctc_cite = Citation::new(params.child_tax_credit.source.clone());
    let eitc_cite = Citation::new(params.utah_eitc.source.clone());

    let ss_params = params.social_security_credit.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.an005",
        "Social Security benefits credit (TC-150 / TC-40_A AN005PT)",
        "max(0, round_dollars(us.f1040.l6b * 4.45%) - round_dollars(max(0, (l4 - l3 + us.f1040.l2a) - ss_thresh) * 2.5%))",
        vec![ss_cite],
        vec![
            "us.filing_status".into(),
            "us.f1040.l6b".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l4".into(),
            "ut.tc40.l3".into(),
        ],
        move |ctx| {
            let ss_taxable = ctx.get_money("us.f1040.l6b").non_negative();
            if ss_taxable.is_zero() {
                return Value::Money(Money::ZERO);
            }
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let gross_credit = ss_taxable.mul_rate_dollars(ss_params.rate);
            let magi = (ctx.get_money("ut.tc40.l4") - ctx.get_money("ut.tc40.l3")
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
        "ut.tc40a.an003",
        "Retirement credit (TC-150 / TC-40_A AN003PT)",
        "For taxpayers born on or before 1952-12-31: max(0, ($450 * qualifying spouses) - round_dollars(max(0, (l4 - l3 + us.f1040.l2a) - ret_thresh) * 2.5%))",
        vec![ret_cite],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l4".into(),
            "ut.tc40.l3".into(),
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
            let magi = (ctx.get_money("ut.tc40.l4") - ctx.get_money("ut.tc40.l3")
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
        "ut.tc40a.an004",
        "Military retirement credit (TC-150 / TC-40_A AN004PT)",
        "round_dollars(ut.military_retirement_pay * 4.45%)",
        vec![mil_cite],
        vec!["ut.military_retirement_pay".into()],
        move |ctx| {
            let mil = ctx.get_money("ut.military_retirement_pay").non_negative();
            Value::Money(mil.mul_rate_dollars(mil_rate))
        },
    ))?;

    let ctc_params = params.child_tax_credit.clone();
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.an002",
        "Utah child tax credit (TC-150 / TC-40_A AN002PT)",
        "$1,000 per qualifying child age <= 5 phased out at 10% above $30,500/$49,000/$61,000",
        vec![ctc_cite],
        vec![
            "us.filing_status".into(),
            "us.taxpayer.can_be_claimed_as_dependent".into(),
            "us.spouse.can_be_claimed_as_dependent".into(),
            "us.taxpayer.dob".into(),
            "us.spouse.dob".into(),
            "us.person.*.**".into(),
            "us.f1040.l2a".into(),
            "ut.tc40.l4".into(),
            "ut.tc40.l3".into(),
        ],
        move |ctx| {
            let children_under_6 =
                count_qualifying_child_ages(ctx, ctc_params.max_age_exclusive).under_age_6;
            if children_under_6 == 0 {
                return Value::Money(Money::ZERO);
            }
            let fs = ctx.get_str("us.filing_status").unwrap_or("single");
            let base = Money::from_cents(ctc_params.amount_per_child.cents() * children_under_6);
            let magi = (ctx.get_money("ut.tc40.l4") - ctx.get_money("ut.tc40.l3")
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
    let mut an001_deps = vec!["us.f1040.l27a".to_string()];
    an001_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40a.an001",
        "Utah earned income tax credit (TC-150 / TC-40_A AN001PT)",
        "20% of Federal EITC (us.f1040.l27a), capped at Utah W-2 wages",
        vec![eitc_cite],
        an001_deps,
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
        "ut.tc40.l21",
        "Total apportionable nonrefundable credits (TC-40_A Part 1)",
        "max(AN003PT, AN005PT + AN004PT) + AN002PT + AN001PT",
        vec![return_cite.clone()],
        vec![
            "ut.tc40a.an003".into(),
            "ut.tc40a.an005".into(),
            "ut.tc40a.an004".into(),
            "ut.tc40a.an002".into(),
            "ut.tc40a.an001".into(),
        ],
        |ctx| {
            let senior_ret = ctx
                .get_money("ut.tc40a.an003")
                .max(ctx.get_money("ut.tc40a.an005") + ctx.get_money("ut.tc40a.an004"));
            let total =
                senior_ret + ctx.get_money("ut.tc40a.an002") + ctx.get_money("ut.tc40a.an001");
            Value::Money(total)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l22",
        "Utah tax before nonapportionable credits",
        "Resident: max(0, ut.tc40.l20 - ut.tc40.l21); PY/NR: ut.tc40b.l41",
        vec![return_cite.clone()],
        vec![
            "ut.residency".into(),
            "ut.tc40b.l40".into(),
            "ut.tc40b.l41".into(),
        ],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                Value::Money(ctx.get_money("ut.tc40b.l41"))
            } else {
                Value::Money(ctx.get_money("ut.tc40b.l40"))
            }
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l23",
        "Nonapportionable nonrefundable credits (TC-40_A Part 3)",
        "ut.tc40s.l7 (Form TC-40_S / NN008PT credit for income tax paid to another state)",
        vec![return_cite.clone()],
        vec!["ut.tc40s.l7".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40s.l7")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l24",
        "Tax after nonapportionable credits",
        "max(0, ut.tc40.l22 - ut.tc40.l23)",
        vec![return_cite.clone()],
        vec!["ut.tc40.l22".into(), "ut.tc40.l23".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l22") - ctx.get_money("ut.tc40.l23")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l28",
        "Utah use tax",
        "ut.use_tax (default $0)",
        vec![return_cite.clone()],
        vec!["ut.use_tax".into()],
        |ctx| Value::Money(ctx.get_money("ut.use_tax").non_negative().round_dollars()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l29",
        "Total tax, use tax, and additions to tax",
        "ut.tc40.l24 + ut.tc40.l28",
        vec![return_cite.clone()],
        vec!["ut.tc40.l24".into(), "ut.tc40.l28".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l24") + ctx.get_money("ut.tc40.l28")),
    ))?;

    let mut l30a_deps = Vec::new();
    l30a_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    l30a_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l30a",
        "Utah income tax withheld (TC-40_W Part 1)",
        "Sum of UT-tagged W-2 Box 17 and 1099/W-2G state tax withheld",
        vec![return_cite.clone()],
        l30a_deps,
        |ctx| {
            let wh = sum_state_w2_withholding(ctx, "UT") + sum_state_1099_withholding(ctx, "UT");
            Value::Money(wh.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l30b",
        "Pass-through entity withholding",
        "$0 in Tier 1 (ut.pte_withholding emits Unsupported)",
        vec![return_cite.clone()],
        vec![],
        |_ctx| Value::Money(Money::ZERO),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l31",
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
        "ut.tc40.l35",
        "Total withholding and refundable credits",
        "ut.tc40.l30a + ut.tc40.l30b + ut.tc40.l31",
        vec![return_cite.clone()],
        vec![
            "ut.tc40.l30a".into(),
            "ut.tc40.l30b".into(),
            "ut.tc40.l31".into(),
        ],
        |ctx| {
            Value::Money(
                ctx.get_money("ut.tc40.l30a")
                    + ctx.get_money("ut.tc40.l30b")
                    + ctx.get_money("ut.tc40.l31"),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l36",
        "Tax due",
        "max(0, ut.tc40.l29 - ut.tc40.l35)",
        vec![return_cite.clone()],
        vec!["ut.tc40.l29".into(), "ut.tc40.l35".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l29") - ctx.get_money("ut.tc40.l35")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l38",
        "Total due",
        "ut.tc40.l36",
        vec![return_cite.clone()],
        vec!["ut.tc40.l36".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l36")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40.l39",
        "Refund",
        "max(0, ut.tc40.l35 - ut.tc40.l29)",
        vec![return_cite],
        vec!["ut.tc40.l35".into(), "ut.tc40.l29".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l35") - ctx.get_money("ut.tc40.l29")).non_negative(),
            )
        },
    ))?;

    Ok(())
}

fn register_tc40b_rules(graph: &mut Graph) -> Result<(), GraphError> {
    let tc40b_cite = Citation::new(UT_TC40B_CITE);

    let mut l38a_deps = vec![
        "ut.residency".to_string(),
        "ut.tc40b.ut_wages".to_string(),
        "ut.tc40b.ut_other_income".to_string(),
        "us.f1040.l1z".to_string(),
    ];
    l38a_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40b.l38a",
        "Utah total income (TC-40_B Line 38 Col A)",
        "For PY/NR: round_dollars(ut.tc40b.ut_wages + ut.tc40b.ut_other_income) ($0 for FY)",
        vec![tc40b_cite.clone()],
        l38a_deps,
        |ctx| {
            let res = Residency::from_ctx(ctx);
            if !res.is_py_or_nr() {
                return Value::Money(Money::ZERO);
            }
            let ut_wages = if !ctx.get("ut.tc40b.ut_wages").is_absent() {
                ctx.get_money("ut.tc40b.ut_wages").non_negative()
            } else {
                match res {
                    Residency::FullYear => Money::ZERO,
                    Residency::Nonresident => sum_state_w2_wages(ctx, "UT").non_negative(),
                    Residency::PartYear => {
                        if has_any_w2_state_code(ctx) {
                            sum_state_w2_wages(ctx, "UT").non_negative()
                        } else {
                            ctx.get_money("us.f1040.l1z").non_negative()
                        }
                    }
                }
            };
            let total = ut_wages + ctx.get_money("ut.tc40b.ut_other_income");
            Value::Money(total.round_dollars())
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40b.l38b",
        "Total income (TC-40_B Line 38 Col B)",
        "ut.tc40.l7",
        vec![tc40b_cite.clone()],
        vec!["ut.tc40.l7".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l7")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40b.l39",
        "Utah apportionment decimal (TC-40_B Line 39)",
        "For PY/NR: clamp_unit(round_4(ut.tc40b.l38a / ut.tc40b.l38b)) (0.0000 if l38a <= 0 or l38b <= 0; 1.0000 for FY)",
        vec![tc40b_cite.clone()],
        vec![
            "ut.residency".into(),
            "ut.tc40b.l38a".into(),
            "ut.tc40b.l38b".into(),
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Rate(Rate::ONE);
            }
            let ratio = compute_apportionment_ratio(
                ctx.get_money("ut.tc40b.l38a"),
                ctx.get_money("ut.tc40b.l38b"),
                ApportionmentRatioConfig {
                    decimal_places: UT_RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40b.l40",
        "Net tax before apportionment (TC-40_B Line 40)",
        "max(0, ut.tc40.l20 - ut.tc40.l21)",
        vec![tc40b_cite.clone()],
        vec!["ut.tc40.l20".into(), "ut.tc40.l21".into()],
        |ctx| {
            Value::Money(
                (ctx.get_money("ut.tc40.l20") - ctx.get_money("ut.tc40.l21")).non_negative(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40b.l41",
        "Apportioned Utah tax (TC-40_B Line 41)",
        "For PY/NR: round_dollars(ut.tc40b.l40 * ut.tc40b.l39) ($0 for FY)",
        vec![tc40b_cite],
        vec![
            "ut.residency".into(),
            "ut.tc40b.l40".into(),
            "ut.tc40b.l39".into(),
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Money(Money::ZERO);
            }
            let ratio = ctx.get_rate("ut.tc40b.l39").unwrap_or(Rate::ZERO);
            Value::Money(prorate_by_ratio(ctx.get_money("ut.tc40b.l40"), ratio, true))
        },
    ))?;

    Ok(())
}

fn register_tc40s_rules(graph: &mut Graph) -> Result<(), GraphError> {
    let tc40s_cite = Citation::new(UT_TC40S_CITE);

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l2",
        "Federal adjusted gross income (TC-40_S Line 2)",
        "max(0, ut.tc40.l2)",
        vec![tc40s_cite.clone()],
        vec!["ut.tc40.l2".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l2").non_negative()),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l1",
        "FAGI taxed by both Utah and other state (TC-40_S Line 1)",
        "Eligible FY/PY: min(max(0, ut.ostc.qualifying_income), max(0, ut.tc40s.l2)) ($0 if NR or ineligible)",
        vec![tc40s_cite.clone()],
        vec![
            "ut.residency".into(),
            "ut.other_state_credit_claimed".into(),
            "ut.ostc.other_state".into(),
            "ut.ostc.is_local_or_foreign".into(),
            "ut.ostc.qualifying_income".into(),
            "ut.tc40s.l2".into(),
        ],
        |ctx| {
            if !ctx.get_bool("ut.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Value::Money(Money::ZERO);
            }
            Value::Money(
                ctx.get_money("ut.ostc.qualifying_income")
                    .non_negative()
                    .round_dollars()
                    .min(ctx.get_money("ut.tc40s.l2")),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l3",
        "Other-state ratio (TC-40_S Line 3)",
        "clamp_unit(round_4(ut.tc40s.l1 / ut.tc40s.l2)) (0.0000 if l1 == 0 || l2 == 0)",
        vec![tc40s_cite.clone()],
        vec!["ut.tc40s.l1".into(), "ut.tc40s.l2".into()],
        |ctx| {
            let ratio = compute_apportionment_ratio(
                ctx.get_money("ut.tc40s.l1"),
                ctx.get_money("ut.tc40s.l2"),
                ApportionmentRatioConfig {
                    decimal_places: UT_RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l4",
        "Utah income tax base (TC-40_S Line 4)",
        "FY: ut.tc40.l20; PY: ut.tc40b.l41 ($0 for NR)",
        vec![tc40s_cite.clone()],
        vec![
            "ut.residency".into(),
            "ut.tc40.l20".into(),
            "ut.tc40b.l41".into(),
        ],
        |ctx| {
            let base = match Residency::from_ctx(ctx) {
                Residency::FullYear => ctx.get_money("ut.tc40.l20").non_negative(),
                Residency::PartYear => ctx.get_money("ut.tc40b.l41").non_negative(),
                Residency::Nonresident => Money::ZERO,
            };
            Value::Money(base)
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l5",
        "Credit limitation (TC-40_S Line 5)",
        "round_dollars(ut.tc40s.l4 * ut.tc40s.l3)",
        vec![tc40s_cite.clone()],
        vec!["ut.tc40s.l4".into(), "ut.tc40s.l3".into()],
        |ctx| {
            let ratio = ctx.get_rate("ut.tc40s.l3").unwrap_or(Rate::ZERO);
            Value::Money(prorate_by_ratio(ctx.get_money("ut.tc40s.l4"), ratio, true))
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l6",
        "Income tax paid to other state (TC-40_S Line 6)",
        "max(0, ut.ostc.tax_paid) ($0 if NR or ineligible)",
        vec![tc40s_cite.clone()],
        vec![
            "ut.residency".into(),
            "ut.other_state_credit_claimed".into(),
            "ut.ostc.other_state".into(),
            "ut.ostc.is_local_or_foreign".into(),
            "ut.ostc.tax_paid".into(),
        ],
        |ctx| {
            if !ctx.get_bool("ut.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Value::Money(Money::ZERO);
            }
            Value::Money(
                ctx.get_money("ut.ostc.tax_paid")
                    .non_negative()
                    .round_dollars(),
            )
        },
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.tc40s.l7",
        "Allowable TC-40_S credit (NN008PT)",
        "min(ut.tc40s.l5, ut.tc40s.l6, ut.tc40.l22) ($0 with Error if Nonresident or ineligible tax)",
        vec![tc40s_cite],
        vec![
            "ut.residency".into(),
            "ut.other_state_credit_claimed".into(),
            "ut.ostc.other_state".into(),
            "ut.ostc.is_local_or_foreign".into(),
            "ut.tc40s.l5".into(),
            "ut.tc40s.l6".into(),
            "ut.tc40.l22".into(),
        ],
        |ctx| {
            if !ctx.get_bool("ut.other_state_credit_claimed") {
                return Value::Money(Money::ZERO);
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.residency == Residency::Nonresident {
                ctx.emit_error(
                    "Utah Form TC-40_S credit for income tax paid to another state is only available to full-year and part-year residents, not nonresidents",
                    vec![
                        "ut.other_state_credit_claimed".into(),
                        "ut.residency".into(),
                    ],
                    Some(UT_TC40S_CITE.into()),
                );
            }
            if elig.local_or_foreign_flag || elig.foreign_code {
                let mut ids = vec!["ut.other_state_credit_claimed".into()];
                if elig.local_or_foreign_flag {
                    ids.push("ut.ostc.is_local_or_foreign".into());
                }
                if elig.foreign_code {
                    ids.push("ut.ostc.other_state".into());
                }
                ctx.emit_error(
                    "Utah Form TC-40_S allows income taxes paid to another U.S. state, D.C., or U.S. possession only, not local, sales, or foreign taxes",
                    ids,
                    Some(UT_TC40S_CITE.into()),
                );
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "Utah Form TC-40_S does not allow a credit for {} because it does not impose a qualifying individual income tax",
                        elig.other_state
                    ),
                    vec![
                        "ut.ostc.other_state".into(),
                        "ut.other_state_credit_claimed".into(),
                    ],
                    Some(UT_TC40S_CITE.into()),
                );
            }
            if elig.is_blocked() {
                return Value::Money(Money::ZERO);
            }
            let l5 = ctx.get_money("ut.tc40s.l5");
            let l6 = ctx.get_money("ut.tc40s.l6");
            let l22 = ctx.get_money("ut.tc40.l22").non_negative();
            Value::Money(l5.min(l6).min(l22).non_negative())
        },
    ))?;

    Ok(())
}

fn register_summary_and_scope_rules(graph: &mut Graph) -> Result<(), GraphError> {
    let return_cite = Citation::new(UT_RETURN_CITE);

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.agi",
        "Utah Federal AGI",
        "TC-40 Line 2 Federal Adjusted Gross Income",
        vec![return_cite.clone()],
        vec!["ut.tc40.l2".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l2")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.total_tax",
        "Utah total tax",
        "TC-40 Line 29 total tax, use tax, and additions to tax",
        vec![return_cite.clone()],
        vec!["ut.tc40.l29".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l29")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.summary.refund_or_owed",
        "Utah refund (+) or amount owed (-)",
        "ut.tc40.l35 - ut.tc40.l29",
        vec![return_cite.clone()],
        vec!["ut.tc40.l35".into(), "ut.tc40.l29".into()],
        |ctx| Value::Money(ctx.get_money("ut.tc40.l35") - ctx.get_money("ut.tc40.l29")),
    ))?;

    graph.register_derived(DerivedNodeDef::new(
        "ut.scope",
        "Utah Tier 2 scope guard",
        "Validates residency values and guards mixed spousal residency, unmodeled TC-40_A codes, PTE withholding, married-couple split, and ut.unsupported.*",
        vec![return_cite],
        vec![
            "ut.residency".into(),
            "ut.nr.mixed_spousal_residency".into(),
            "ut.tc40a.other_additions".into(),
            "ut.tc40a.other_subtractions".into(),
            "ut.tc40a.other_credits".into(),
            "ut.pte_withholding".into(),
            "ut.married_couple_split".into(),
            "ut.unsupported.*".into(),
        ],
        |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("ut.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                ctx.emit_unsupported(
                    format!("Unrecognized Utah residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                    vec!["ut.residency".into()],
                    Some(UT_RETURN_CITE.into()),
                );
                in_scope = false;
            }
            if ctx.get_bool("ut.nr.mixed_spousal_residency") {
                ctx.emit_unsupported(
                    "Utah Form TC-40_B joint return with mixed-residency spouses is outside Tier 2 scope",
                    vec!["ut.nr.mixed_spousal_residency".into()],
                    Some(UT_TC40B_CITE.into()),
                );
                in_scope = false;
            }
            if ctx.get_bool("ut.married_couple_split") {
                ctx.emit_unsupported(
                    "Utah Special Instructions married-couple split is outside Tier 2 scope",
                    vec!["ut.married_couple_split".into()],
                    Some(UT_RETURN_CITE.into()),
                );
                in_scope = false;
            }
            for (fact_id, desc) in [
                (
                    "ut.tc40a.other_additions",
                    "Unmodeled TC-40_A Part 5 additions to income",
                ),
                (
                    "ut.tc40a.other_subtractions",
                    "Unmodeled TC-40_A Part 6 subtractions from income",
                ),
                (
                    "ut.tc40a.other_credits",
                    "Unmodeled TC-40_A credits (my529, adoption, etc.)",
                ),
                (
                    "ut.pte_withholding",
                    "Pass-through entity withholding (TC-40 Line 30b)",
                ),
            ] {
                if !ctx.get_money(fact_id).is_zero() {
                    ctx.emit_unsupported(
                        format!("{desc} ({fact_id}) are outside Tier 2 scope"),
                        vec![fact_id.into()],
                        Some(UT_RETURN_CITE.into()),
                    );
                    in_scope = false;
                }
            }
            for (key, val) in ctx.query("ut.unsupported.*") {
                if is_triggered_unsupported(val) {
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Utah Tier 2 scope"),
                        vec![key.to_string()],
                        Some(UT_RETURN_CITE.into()),
                    );
                    in_scope = false;
                }
            }
            Value::Bool(in_scope)
        },
    ))?;

    Ok(())
}

/// Utah TY2026 [`StateModule`] (`Form TC-40`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Utah2026;

impl StateModule for Utah2026 {
    fn state_code(&self) -> &str {
        "ut"
    }

    fn display_name(&self) -> &str {
        "Utah"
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
        Some("ut.tc40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ut.tc40", "Form TC-40 — Utah Individual Income Tax Return"),
            StateFormMeta::new("ut.tc40a", "Schedule TC-40_A — Supplemental Schedule"),
            StateFormMeta::new(
                "ut.tc40b",
                "Form TC-40_B — Non and Part-Year Resident Schedule",
            ),
            StateFormMeta::new(
                "ut.tc40s",
                "Form TC-40_S — Credit for Income Tax Paid to Another State",
            ),
            StateFormMeta::new(
                "ut.tc150",
                "Schedule TC-150 — Credits, Recaptures and Use Tax Worksheets",
            ),
            StateFormMeta::new(
                "ut.tc40w",
                "Schedule TC-40_W — Utah Withholding Tax Schedule",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();
        graph.register_batch(|g| {
            register_part2_and_tax_credit_rules(g, params)?;
            register_credits_and_payments_rules(g, params)?;
            register_tc40b_rules(g)?;
            register_tc40s_rules(g)?;
            register_summary_and_scope_rules(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ut", "Utah", UT_RETURN_CITE, false);
        register_tier2_ostc_interview(registry, "ut", "Utah", UT_TC40S_CITE);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ut.residency").as_str().map(str::trim),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ut.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ut.nr.mixed_spousal_residency",
                QuestionKind::Bool,
                "ut",
                "Filing jointly with differing spousal Utah residency statuses",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing Married Filing Jointly where spouses have different Utah residency statuses requiring special Form TC-40_B allocation.")
            .with_condition(is_pynr_mfj)
            .with_citation(UT_TC40B_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.tc40b.ut_wages",
                QuestionKind::Money,
                "ut",
                "Utah-sourced wages (Form TC-40_B Line 1 Col A)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Utah-sourced W-2 wages; defaults to UT W-2 wages (or total wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(UT_TC40B_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.tc40b.ut_other_income",
                QuestionKind::Money,
                "ut",
                "Utah-sourced non-wage income net of UT additions and subtractions (TC-40_B Col A)",
            )
            .with_topic("state_nonresident")
            .with_help("Utah-sourced interest, dividends, capital gains, business/rental income, and Utah-resident-period non-wage income net of Utah-allocated adjustments, subtractions, and additions.")
            .with_condition(is_pynr)
            .with_citation(UT_TC40B_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ut.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ut",
                "Tax was local, sales, or paid to a foreign country",
            )
            .with_topic("state_credits")
            .with_help("Utah Form TC-40_S applies only to income taxes paid to another U.S. state, Washington, D.C., or a U.S. possession.")
            .with_condition(is_ostc_claimed)
            .with_citation(UT_TC40S_CITE),
        );

        for (fact, kind, label) in [
            (
                "ut.muni_interest_non_ut",
                QuestionKind::Money,
                "Non-Utah municipal bond interest (TC-40_A Part 5 Code AD007PT)",
            ),
            (
                "ut.military_retirement_pay",
                QuestionKind::Money,
                "Taxable military retirement pay included in federal AGI (TC-150 AN004PT)",
            ),
            (
                "ut.use_tax",
                QuestionKind::Money,
                "Utah consumer use tax (TC-40 Line 28)",
            ),
            (
                "ut.tc40a.other_additions",
                QuestionKind::Money,
                "Other Utah additions to income (TC-40_A Part 5)",
            ),
            (
                "ut.tc40a.other_subtractions",
                QuestionKind::Money,
                "Other Utah subtractions from income (TC-40_A Part 6)",
            ),
            (
                "ut.tc40a.other_credits",
                QuestionKind::Money,
                "Other Utah tax credits (TC-40_A / TC-150)",
            ),
            (
                "ut.pte_withholding",
                QuestionKind::Money,
                "Utah pass-through entity withholding (TC-40 Line 30b)",
            ),
            (
                "ut.married_couple_split",
                QuestionKind::Bool,
                "Using Special Instructions married-couple split on TC-40",
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ut", label).with_citation(UT_RETURN_CITE),
            );
        }
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ut.summary.total_tax".into()),
            refund_or_owed_line: Some("ut.summary.refund_or_owed".into()),
            agi_line: Some("ut.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending final 2026 TC-40 instructions.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ut.tc40.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ut-stc.tc40inst.2025 p.13 carried pending final 2026 TC-40 instructions.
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
        let mut attachments = vec![
            "TY2026 paper Form TC-40 PDF export is disabled pending final 2026 Utah STC instructions."
                .into(),
            "Keep Forms W-2 and 1099 with your records; do not attach them to Form TC-40.".into(),
            "Mailing addresses carried from ut-stc.tc40inst.2025 pending final 2026 instructions."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, enclose payment and payment coupon TC-547."
                    .into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }
}

/// Builds the Utah TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Utah2026)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_load_and_verify_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("4.45").unwrap());
        assert_eq!(
            p.taxpayer_tax_credit.dependent_exemption,
            Money::from_dollars(2_167)
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.single,
            Money::from_dollars(18_696)
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.hoh,
            Money::from_dollars(28_045)
        );
        assert_eq!(
            p.taxpayer_tax_credit.phaseout_base.mfj,
            Money::from_dollars(37_392)
        );
        assert_eq!(
            p.qualified_exempt_taxpayer.base_std_deduction.single,
            Money::from_dollars(16_100)
        );
        assert_eq!(
            p.qualified_exempt_taxpayer.base_std_deduction.mfj,
            Money::from_dollars(32_200)
        );
        assert_eq!(
            p.child_tax_credit.threshold.mfs,
            Money::from_dollars(30_500)
        );
        assert_eq!(
            p.child_tax_credit.threshold.single,
            Money::from_dollars(49_000)
        );
        assert_eq!(
            p.child_tax_credit.threshold.mfj,
            Money::from_dollars(61_000)
        );

        let bad = PARAMS_TOML.replace("dependent_exemption", "dep_exempt");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn hb60_qualified_exempt_compares_line7_utah_taxable_income() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("ut.tc40", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(18_000)));
        g.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(3_000)),
        );

        // FAGI is $18,000 > $16,100, but Line 7 Utah taxable income is $15,000 <= $16,100!
        assert_eq!(
            g.get_value("ut.tc40.l7").as_money(),
            Some(Money::from_dollars(15_000))
        );
        assert_eq!(g.get_value("ut.tc40.l19").as_bool(), Some(true));
        assert_eq!(g.get_value("ut.tc40.l20").as_money(), Some(Money::ZERO));
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ut_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for id in [
            "ut.tc40", "ut.tc40a", "ut.tc40b", "ut.tc40s", "ut.tc150", "ut.tc40w",
        ] {
            assert!(
                form_ids.contains(&id.to_string()),
                "missing form {id} in {form_ids:?}"
            );
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ut.residency",
            "ut.nr.mixed_spousal_residency",
            "ut.tc40b.ut_wages",
            "ut.tc40b.ut_other_income",
            "ut.other_state_credit_claimed",
            "ut.ostc.other_state",
            "ut.ostc.qualifying_income",
            "ut.ostc.tax_paid",
            "ut.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_ut_graph();
        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ut.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ut"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ut.tc40b.ut_wages"));
        assert!(!fy_facts.contains(&"ut.tc40b.ut_other_income"));
        assert!(!fy_facts.contains(&"ut.nr.mixed_spousal_residency"));
        assert!(!fy_facts.contains(&"ut.ostc.is_local_or_foreign"));

        g.set_value("ut.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("ut"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ut.tc40b.ut_wages"));
        assert!(nr_facts.contains(&"ut.tc40b.ut_other_income"));
        assert!(nr_facts.contains(&"ut.nr.mixed_spousal_residency"));
        for q in &nr_page.questions {
            if matches!(
                q.fact.as_str(),
                "ut.tc40b.ut_wages" | "ut.tc40b.ut_other_income" | "ut.nr.mixed_spousal_residency"
            ) {
                assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
            }
        }

        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ut.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("ut"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"ut.ostc.other_state"));
        assert!(ostc_facts.contains(&"ut.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"ut.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"ut.ostc.is_local_or_foreign"));
        for q in &ostc_page.questions {
            if q.fact.starts_with("ut.ostc.") {
                assert_eq!(q.topic.as_deref(), Some("state_credits"));
            }
        }
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_ut_source() {
        let mut g = setup_ut_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ut.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.l12e", Value::Money(d(16_100)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g.get_value("ut.tc40b.l38a").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ut.tc40b.l38b").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("ut.tc40b.l39").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ut.tc40b.l41").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ut.tc40.l22").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ut.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(!g.get_diagnostics().iter().any(|diag| matches!(
            diag.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )));
    }

    #[test]
    fn phase2_worked_example_2_nonresident_40k_ut_60k_tx() {
        let mut g = setup_ut_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ut.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.l12e", Value::Money(d(16_100)));
        g.set_value("us.w2.0.box15", Value::Text("UT".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box17", Value::Money(d(1_800)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));

        assert_eq!(g.get_value("ut.tc40.l8").as_money(), Some(d(4_450)));
        assert_eq!(g.get_value("ut.tc40.l18").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ut.tc40b.l38a").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("ut.tc40b.l38b").as_money(), Some(d(100_000)));
        assert_eq!(
            g.get_value("ut.tc40b.l39").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("ut.tc40b.l40").as_money(), Some(d(4_450)));
        assert_eq!(g.get_value("ut.tc40b.l41").as_money(), Some(d(1_780)));
        assert_eq!(g.get_value("ut.tc40.l22").as_money(), Some(d(1_780)));
        assert_eq!(
            g.get_value("ut.summary.total_tax").as_money(),
            Some(d(1_780))
        );
        assert_eq!(
            g.get_value("ut.summary.refund_or_owed").as_money(),
            Some(d(20))
        );
        assert!(!g.get_diagnostics().iter().any(|diag| matches!(
            diag.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )));
    }

    #[test]
    fn phase2_worked_example_3_part_year_ostc_co() {
        let mut g = setup_ut_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ut.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.l12e", Value::Money(d(16_100)));
        g.set_value("us.w2.0.box15", Value::Text("UT".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(25_000)));
        g.set_value("us.w2.1.box15", Value::Text("CO".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(15_000)));
        g.set_value("us.w2.2.box15", Value::Text("AZ".into()));
        g.set_value("us.w2.2.box16", Value::Money(d(60_000)));
        g.set_value("ut.tc40b.ut_wages", Value::Money(d(40_000)));
        g.set_value("ut.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ut.ostc.other_state", Value::Text("CO".into()));
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(15_000)));
        g.set_value("ut.ostc.tax_paid", Value::Money(d(700)));

        assert_eq!(
            g.get_value("ut.tc40b.l39").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("ut.tc40b.l41").as_money(), Some(d(1_780)));
        assert_eq!(
            g.get_value("ut.tc40s.l3").as_rate(),
            Some(Rate::decimal("0.1500").unwrap())
        );
        assert_eq!(g.get_value("ut.tc40s.l4").as_money(), Some(d(1_780)));
        assert_eq!(g.get_value("ut.tc40s.l5").as_money(), Some(d(267)));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(d(267)));
        assert_eq!(g.get_value("ut.tc40.l23").as_money(), Some(d(267)));
        assert_eq!(g.get_value("ut.tc40.l24").as_money(), Some(d(1_513)));
        assert_eq!(
            g.get_value("ut.summary.total_tax").as_money(),
            Some(d(1_513))
        );
        assert!(!g.get_diagnostics().iter().any(|diag| matches!(
            diag.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )));
    }

    #[test]
    fn phase2_worked_example_4_full_year_ostc_ny_and_4dec_rounding() {
        let mut g = setup_ut_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.l12e", Value::Money(d(16_100)));
        g.set_value("us.w2.0.box15", Value::Text("UT".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("ut.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ut.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ut.ostc.tax_paid", Value::Money(d(3_000)));

        assert_eq!(g.get_value("ut.tc40.l7").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("ut.tc40.l20").as_money(), Some(d(4_450)));
        assert_eq!(g.get_value("ut.tc40b.l39").as_rate(), Some(Rate::ONE));
        assert_eq!(
            g.get_value("ut.tc40s.l3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("ut.tc40s.l4").as_money(), Some(d(4_450)));
        assert_eq!(g.get_value("ut.tc40s.l5").as_money(), Some(d(1_780)));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(d(1_780)));
        assert_eq!(g.get_value("ut.tc40.l23").as_money(), Some(d(1_780)));
        assert_eq!(g.get_value("ut.tc40.l24").as_money(), Some(d(2_670)));
        assert_eq!(
            g.get_value("ut.summary.total_tax").as_money(),
            Some(d(2_670))
        );
        assert!(!g.get_diagnostics().iter().any(|diag| matches!(
            diag.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )));

        // 4-decimal ROUND_HALF_UP check: 20,000 / 30,000 -> 0.6667 (capped at 1.0000 if >=)
        g.set_value("us.f1040.l11a", Value::Money(d(30_000)));
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(20_000)));
        assert_eq!(
            g.get_value("ut.tc40s.l3").as_rate(),
            Some(Rate::new(6667, 10_000))
        );

        // Qualifying income exceeding FAGI caps ratio at 1.0000
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(45_000)));
        assert_eq!(g.get_value("ut.tc40s.l1").as_money(), Some(d(30_000)));
        assert_eq!(g.get_value("ut.tc40s.l3").as_rate(), Some(Rate::ONE));

        // Apportionable credits (l21) subtract before TC-40_B l39 multiplication, and cap TC-40_S l7 at l22
        g.set_value("ut.f1040_reset", Value::Absent); // no-op
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(90_000)));
        g.set_value("ut.ostc.tax_paid", Value::Money(d(5_000)));
        g.set_value("ut.military_retirement_pay", Value::Money(d(20_000)));
        // AN004 = round(20,000 * 4.45%) = $890; l20 = $4,450; l22 = $3,560
        // l4 = $4,450, l3 = 0.9000 -> l5 = $4,005, capped at l22 = $3,560 -> l24 = $0
        assert_eq!(g.get_value("ut.tc40.l21").as_money(), Some(d(890)));
        assert_eq!(g.get_value("ut.tc40.l22").as_money(), Some(d(3_560)));
        assert_eq!(g.get_value("ut.tc40s.l5").as_money(), Some(d(4_005)));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(d(3_560)));
        assert_eq!(g.get_value("ut.tc40.l24").as_money(), Some(Money::ZERO));

        // Part-year/Nonresident subtracts l21 in TC-40_B Line 40 before Line 39 apportionment
        g.set_value("ut.other_state_credit_claimed", Value::Bool(false));
        g.set_value("ut.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        // l40 = 4,450 - 890 = 3,560; l39 = 0.4000 -> l41 = round(3,560 * 0.4000) = 1,424
        assert_eq!(g.get_value("ut.tc40b.l40").as_money(), Some(d(3_560)));
        assert_eq!(g.get_value("ut.tc40b.l41").as_money(), Some(d(1_424)));
        assert_eq!(g.get_value("ut.tc40.l22").as_money(), Some(d(1_424)));
    }

    #[test]
    fn tc40b_and_tc40s_error_unsupported_and_scope_guards() {
        let mut g = setup_ut_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.l12e", Value::Money(d(16_100)));
        g.set_value("ut.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ut.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ut.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ut.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming TC-40_S emits Error + $0
        g.set_value("ut.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ut.tc40.l23").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == t4a_graph::Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ut.other_state_credit_claimed")
        }));

        // Local/foreign flag emits Error + $0
        g.set_value("ut.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ut.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == t4a_graph::Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ut.ostc.is_local_or_foreign")
        }));

        // FOREIGN code emits Error + $0
        g.set_value("ut.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("ut.ostc.other_state", Value::Text("FOREIGN".into()));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == t4a_graph::Severity::Error
                && diag.ids.iter().any(|id| id == "ut.ostc.other_state")
        }));

        // No-income-tax state (TX) and self (UT) emit Error + $0
        for bad_state in ["TX", "UT"] {
            g.set_value("ut.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == t4a_graph::Severity::Error
                    && diag.ids.iter().any(|id| id == "ut.ostc.other_state")
            }));
        }

        // U.S. possession (PR) IS allowed on Utah Form TC-40_S
        g.set_value("ut.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("ut.tc40s.l7").as_money(), Some(d(1_780)));
        assert!(!g.get_diagnostics().iter().any(|diag| matches!(
            diag.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )));

        // Mixed spousal residency triggers Unsupported in ut.scope
        g.set_value("ut.nr.mixed_spousal_residency", Value::Bool(true));
        assert_eq!(g.get_value("ut.scope").as_bool(), Some(false));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == t4a_graph::Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ut.nr.mixed_spousal_residency")
        }));
        g.set_value("ut.nr.mixed_spousal_residency", Value::Bool(false));

        // Preserved Tier 1 ut.scope gates
        for fact_id in [
            "ut.tc40a.other_additions",
            "ut.tc40a.other_subtractions",
            "ut.tc40a.other_credits",
            "ut.pte_withholding",
        ] {
            g.set_value(fact_id, Value::Money(d(100)));
            assert_eq!(g.get_value("ut.scope").as_bool(), Some(false));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == t4a_graph::Severity::Unsupported
                    && diag.ids.iter().any(|id| id == fact_id)
            }));
            g.set_value(fact_id, Value::Money(Money::ZERO));
        }

        g.set_value("ut.married_couple_split", Value::Bool(true));
        assert_eq!(g.get_value("ut.scope").as_bool(), Some(false));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == t4a_graph::Severity::Unsupported
                && diag.ids.iter().any(|id| id == "ut.married_couple_split")
        }));
        g.set_value("ut.married_couple_split", Value::Bool(false));

        // Part-year default ut_wages falls back to us.f1040.l1z when no W-2 state codes exist,
        // and TC-40_B l39 caps at 1.0000 and floors at 0.0000
        let mut g_py = setup_ut_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("ut.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l1z", Value::Money(d(45_000)));
        g_py.set_value("us.f1040.l11a", Value::Money(d(40_000)));
        assert_eq!(g_py.get_value("ut.tc40b.l38a").as_money(), Some(d(45_000)));
        assert_eq!(g_py.get_value("ut.tc40b.l38b").as_money(), Some(d(40_000)));
        assert_eq!(g_py.get_value("ut.tc40b.l39").as_rate(), Some(Rate::ONE));

        g_py.set_value("ut.tc40b.ut_other_income", Value::Money(d(-50_000)));
        assert_eq!(g_py.get_value("ut.tc40b.l38a").as_money(), Some(d(-5_000)));
        assert_eq!(g_py.get_value("ut.tc40b.l39").as_rate(), Some(Rate::ZERO));

        // Incremental toggle parity
        g_py.set_value("ut.tc40b.ut_other_income", Value::Money(Money::ZERO));
        g_py.set_value("ut.tc40b.ut_wages", Value::Money(d(20_000)));
        for res in [
            "full_year_resident",
            "part_year_resident",
            "nonresident",
            "full_year_resident",
        ] {
            g_py.set_value("ut.residency", Value::Enum(res.into()));
            let mut g_full = g_py.clone();
            g_full.recompute_all();
            assert_eq!(
                g_py.get_value("ut.tc40.l22"),
                g_full.get_value("ut.tc40.l22")
            );
            assert_eq!(
                g_py.get_value("ut.summary.total_tax"),
                g_full.get_value("ut.summary.total_tax")
            );
        }
    }

    #[test]
    fn ut_fixtures_match_expected_outputs_and_boundaries() {
        use std::collections::BTreeSet;
        use std::fs;
        use std::path::Path;
        use t4a_graph::Severity;
        use t4a_model::Scenario;

        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("states")
            .join("2026")
            .join("ut");

        let mut files: Vec<_> = fs::read_dir(&dir)
            .expect("ut fixtures dir")
            .filter_map(|e| {
                let p = e.ok()?.path();
                (p.extension().and_then(|ext| ext.to_str()) == Some("toml")).then_some(p)
            })
            .collect();
        files.sort();
        assert!(
            files.len() >= 8,
            "expected >= 8 ut fixtures, found {}",
            files.len()
        );

        let (base_graph, base_interview) = crate::cached_fed_state_graph("ut", module().as_ref());

        for path in files {
            let src = fs::read_to_string(&path).unwrap();
            let scenario = Scenario::from_toml_str(&src)
                .unwrap_or_else(|e| panic!("invalid {}: {e}", path.display()));
            let mut g = base_graph.clone();
            scenario.populate_graph(&mut g);

            let mut diags = g.get_diagnostics();
            let facts = scenario.to_graph_facts();
            diags.extend(base_interview.unread_fact_errors(&g, facts.keys()));

            let errors: Vec<_> = diags
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .collect();
            assert!(
                errors.is_empty(),
                "{}: unexpected Severity::Error: {errors:#?}",
                path.display()
            );

            let actual_unsup: BTreeSet<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.iter().cloned())
                .collect();
            let expected_unsup: BTreeSet<String> =
                scenario.meta.expected_unsupported.iter().cloned().collect();
            assert_eq!(
                actual_unsup,
                expected_unsup,
                "{}: unsupported mismatch",
                path.display()
            );

            for (line_id, expected_str) in &scenario.expected {
                let actual = match g.get_value(line_id) {
                    Value::Absent => "<absent>".to_string(),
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
                    Value::Rate(r) => format!("{r:?}"),
                };
                assert_eq!(
                    &actual,
                    expected_str,
                    "{}: mismatch at {line_id}",
                    path.display()
                );
            }
        }
    }
}
