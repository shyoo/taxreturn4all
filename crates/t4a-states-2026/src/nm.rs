//! New Mexico TY2026 individual income tax module (`nm` — Form PIT-1, Schedule PIT-ADJ, Schedule PIT-RC).
//!
//! Implements Tier 1 full-year New Mexico resident core (`StateTaxRegime::Progressive`)
//! per `research/specs/2026/nm/resident.md` and `params/nm.toml`:
//! - Federal AGI starting point (`nm.pit1.l9` = `us.f1040.l11b`), Line 5 exemptions,
//!   Line 10 itemized SALT addback worksheet (`round_places(4)`), Line 12 conforming
//!   federal standard/itemized deduction, Line 13 Deduction for Certain Dependents
//!   (`$4,000 * max(0, dependents - 1)` for MFJ/HoH), and Line 14 Low- and Middle-Income
//!   Tax Exemption (up to `$2,500` per exemption, phased out by AGI)
//! - Schedule PIT-ADJ additions (Tier 1 `$0` + scope gate) and subtractions:
//!   U.S. government obligation interest (`l9`), RRB benefits (`l10`), Age 65+/Blind
//!   Table 1 exemption (`l13`), 2024 HB 252 general net capital gains deduction (`l16`,
//!   up to `$2,500` / `$1,250` MFS), `$3,000` 65+ medical care expense exemption (`l18`),
//!   taxable state/local tax refund subtraction (`l21`), and HB 163 Social Security
//!   income exemption (`l25` with `$100k / $150k / $75k` AGI cliffs)
//! - TY2026 HB 252 six-bracket progressive tax (`1.5% / 3.2% / 4.3% / 4.7% / 4.9% / 5.9%`)
//! - Schedule PIT-RC refundable credits: `$2,800` (`$1,400` MFS) 65+ Medical Care Credit
//!   (`l23`) and CPI-indexed Child Income Tax Credit Table 4 (`l25`, `$27–$656`/child
//!   under IRC § 152(c)), plus Working Families Tax Credit (`l25` = `25%` of federal EIC)
//! - NM W-2 / 1099 / W-2G withholding (`Box 15 == "NM"`), estimated & other payments,
//!   overpayment/refund/carryforward, and explicit `Unsupported` scope gates (`nm.scope`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim New Mexico TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nm.toml");

const TAX_YEAR: i32 = 2026;

const CITE_PIT1: &str = "nm-trd.pit1.2025 pp.1-2; nm-trd.pit1-ins.2025 pp.PIT-1-21 to PIT-1-33";
const CITE_SALT_WS: &str =
    "nm-trd.pit1.2025 p.1 Line 10; nm-trd.pit1-ins.2025 p.PIT-1-24 Line 10 Worksheet";
const CITE_CERTAIN_DEP: &str =
    "nm-trd.pit1.2025 p.1 Line 13; nm-trd.pit1-ins.2025 p.PIT-1-25 Line 13 Worksheet";
const CITE_LOW_MID: &str =
    "nm-trd.pit1.2025 p.1 Line 14; nm-trd.pit1-ins.2025 pp.PIT-1-25 to PIT-1-26 Worksheet";
const CITE_PITADJ: &str =
    "nm-trd.pit-adj.2025 Lines 1-28; nm-trd.pit-adj-ins.2025 pp.ADJ-1 to ADJ-8";
const CITE_CG: &str = "nm-trd.pit-adj.2025 Line 16; nm-trd.pit-adj-ins.2025 p.ADJ-5; nm-leg.hb252.2024 §8 (NMSA §7-2-34)";
const CITE_SS: &str = "nm-trd.pit-adj.2025 Line 25; nm-trd.pit-adj-ins.2025 p.ADJ-7 Table 2; nm-leg.hb163.2022 §7 (NMSA §7-2-5.13)";
const CITE_TAX: &str =
    "nm-leg.hb252.2024 §5 (NMSA §7-2-7); nm-trd.pit-trt.2025; nm-trd.pit1.2025 p.1 Lines 18-22";
const CITE_PITRC: &str = "nm-trd.pit-rc.2025 p.2 Lines 23-26; nm-trd.pit-rc-ins.2025 pp.RC-9 to RC-11 Table 4; nm-leg.hb163.2022 §5";
const CITE_CTC: &str = "nm-trd.child-tax-credit.2026 (NMSA § 7-2-18.34; published 2026-12-21); nm-trd.pit-rc.2025 p.2 Line 25; nm-trd.pit-rc-ins.2025 pp.RC-10 to RC-11 Table 4; nm-leg.hb163.2022 §5";
const CITE_WFTC: &str = "nm-trd.pit1.2025 p.2 Lines 25-25a; nm-trd.pit1-ins.2025 p.PIT-1-29";
const CITE_PAYMENTS: &str =
    "nm-trd.pit1.2025 p.2 Lines 27-42; nm-trd.pit1-ins.2025 pp.PIT-1-30 to PIT-1-33";
const CITE_SCOPE: &str = "nm-trd.pit1-ins.2025 pp.PIT-1-4, PIT-1-21 to 28; nm-trd.pit-b.2025; nm-trd.pit-cr.2025; nm-trd.pit-rc.2025";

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
    pub source: String,
    #[serde(default)]
    pub note: String,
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
pub struct CertainDependentsParams {
    pub source: String,
    pub note: String,
    pub per_additional_dependent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowMidPhaseoutTier {
    pub phaseout_start: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
    pub agi_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowMiddleIncomeParams {
    pub source: String,
    pub note: String,
    pub max_per_exemption: Money,
    pub single: LowMidPhaseoutTier,
    pub mfj: LowMidPhaseoutTier,
    pub mfs: LowMidPhaseoutTier,
    pub hoh: LowMidPhaseoutTier,
    pub qss: LowMidPhaseoutTier,
}

impl LowMiddleIncomeParams {
    fn for_status(&self, status: FilingStatus) -> &LowMidPhaseoutTier {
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
pub struct UpToTier {
    pub up_to: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Age65OrBlindParams {
    pub source: String,
    pub note: String,
    pub max_per_person: Money,
    pub single: Vec<UpToTier>,
    pub mfj: Vec<UpToTier>,
    pub mfs: Vec<UpToTier>,
    pub hoh: Vec<UpToTier>,
    pub qss: Vec<UpToTier>,
}

impl Age65OrBlindParams {
    fn for_status(&self, status: FilingStatus) -> &[UpToTier] {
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
pub struct MedicalCareParams {
    pub source: String,
    pub note: String,
    pub min_age: i32,
    pub expense_threshold: Money,
    pub exemption_amount: Money,
    pub refundable_credit: Money,
    pub refundable_credit_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsParams {
    pub source: String,
    pub note: String,
    pub general_cap: Money,
    pub general_cap_mfs: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub business_sale_rate: Rate,
    pub business_sale_cap: Money,
    pub business_sale_cap_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildTaxCreditParams {
    pub source: String,
    pub note: String,
    pub tiers: Vec<UpToTier>,
    pub over_350000: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WftcParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherAdjustmentsParams {
    pub source: String,
    pub armed_forces_retirement_max_per_retiree: Money,
    pub organ_donation_max: Money,
    pub organ_donation_max_mfs: Money,
    pub teacher_school_supplies_max: Money,
    pub min_automatic_refund: Money,
}

/// Verified TY2026 New Mexico tax parameters from `params/nm.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: ByStatus<Vec<Bracket>>,
    pub deduction_for_certain_dependents: CertainDependentsParams,
    pub low_middle_income_exemption: LowMiddleIncomeParams,
    pub age_65_or_blind_exemption: Age65OrBlindParams,
    pub medical_care_exemption: MedicalCareParams,
    pub capital_gains_deduction: CapitalGainsParams,
    pub social_security_exemption: ByStatus<Money>,
    pub child_tax_credit: ChildTaxCreditParams,
    pub working_families_tax_credit: WftcParams,
    pub other_adjustments: OtherAdjustmentsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/nm.toml"))
    }
}

fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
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
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Money(compute(ctx))
    })
}

fn dependents_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn is_age_at_least(ctx: &EvalContext, person: &str, min_age: i32) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn lookup_up_to_tier(agi: Money, tiers: &[UpToTier], fallback: Money) -> Money {
    for tier in tiers {
        if agi <= tier.up_to {
            return tier.amount;
        }
    }
    fallback
}

/// Counts IRC § 152(c) qualifying children from `us.person.*` for NM PIT-RC Line 25.
/// Unlike federal CTC (`< 17`), § 152(c) includes children under 19, full-time students
/// under 24, and permanently and totally disabled qualifying children of any age.
fn count_irc_152c_qualifying_children(ctx: &EvalContext) -> i64 {
    let status = FilingStatus::from_ctx(ctx);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status == FilingStatus::Mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return 0;
    }

    let mut count = 0i64;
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
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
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
        let age_ok = b("is_permanently_totally_disabled")
            || (younger && (age < 19 || (age < 24 && b("is_full_time_student"))));
        if age_ok {
            count += 1;
        }
    }
    count
}

fn is_nonzero_value(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty(),
        Value::Date(_) | Value::Absent => false,
    }
}

/// New Mexico TY2026 [`StateModule`] (Form PIT-1, Schedule PIT-ADJ, Schedule PIT-RC).
#[derive(Debug, Clone, Copy, Default)]
pub struct NewMexico2026;

impl StateModule for NewMexico2026 {
    fn state_code(&self) -> &str {
        "nm"
    }

    fn display_name(&self) -> &str {
        "New Mexico"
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
        Some("nm.pit1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "nm.pit1",
                "Form PIT-1 — New Mexico Personal Income Tax Return",
            ),
            StateFormMeta::new(
                "nm.pitadj",
                "Schedule PIT-ADJ — New Mexico Schedule of Additions, Deductions, and Exemptions",
            ),
            StateFormMeta::new(
                "nm.pitrc",
                "Schedule PIT-RC — New Mexico Rebate and Credit Schedule",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("nm.summary.total_tax".into()),
            refund_or_owed_line: Some("nm.summary.refund_or_owed".into()),
            agi_line: Some("nm.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // TY2026 paper PDF export is disabled pending 2026 Form PIT-1 release.
        Some(false)
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();
        graph.register_batch(|g| {
            register_pit1_income_and_deductions(g, params)?;
            register_pitadj(g, params)?;
            register_pit1_tax_and_pitrc(g, params)?;
            register_payments_and_summary(g, params)?;
            register_nm_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "nm", "New Mexico", CITE_PIT1, false);

        // Extend nm.residency choices to include first_year_resident per PIT-1 instructions.
        registry.register_question(
            QuestionDef::new(
                "nm.residency",
                QuestionKind::Choice,
                "nm",
                "New Mexico residency status",
            )
            .with_choices(vec![
                Choice::new("full_year_resident", "Full-year resident"),
                Choice::new("first_year_resident", "First-year resident"),
                Choice::new("part_year_resident", "Part-year resident"),
                Choice::new("nonresident", "Nonresident"),
            ])
            .with_citation(CITE_PIT1),
        );

        for (fact, kind, label, help, cite) in [
            (
                "nm.other_payments",
                QuestionKind::Money,
                "New Mexico extension and prior return payments (PIT-1 Line 31)",
                "Payments made with Form PIT-EXT or prior PIT-PV return payments.",
                CITE_PAYMENTS,
            ),
            (
                "nm.medical_expenses_65_plus",
                QuestionKind::Money,
                "Unreimbursed medical care expenses for age 65+ (PIT-ADJ Line 18 / PIT-RC Line 23)",
                "Qualifying unreimbursed and uncompensated medical care expenses when taxpayer or joint spouse is age 65 or older ($28,000+ qualifies).",
                CITE_PITRC,
            ),
            (
                "nm.rrb_benefits",
                QuestionKind::Money,
                "Taxable Railroad Retirement Act annuities and sick pay (PIT-ADJ Line 10)",
                "Taxable Railroad Retirement Board benefits included in Federal AGI.",
                CITE_PITADJ,
            ),
            (
                "nm.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Apply overpayment to 2027 New Mexico estimated tax (PIT-1 Line 41)",
                "Portion of your 2026 New Mexico overpayment to apply to 2027 estimated income tax.",
                CITE_PAYMENTS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "nm", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

fn register_pit1_income_and_deductions(
    g: &mut Graph,
    p: &'static Params,
) -> Result<(), GraphError> {
    node(
        g,
        "nm.pit1.l5",
        "Exemptions",
        "(0 if taxpayer dependent else 1) + (1 if mfj and not spouse dependent else 0) + us.dependents.total (fallback us.dependents.count)",
        CITE_PIT1,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.dependents.total",
            "us.dependents.count",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
            let sp = i64::from(
                status == FilingStatus::Mfj
                    && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
            );
            let deps = dependents_count(ctx);
            Value::Integer(tp + sp + deps)
        },
    )?;

    money_node(
        g,
        "nm.pit1.l9",
        "Federal adjusted gross income",
        "us.f1040.l11b",
        CITE_PIT1,
        &["us.f1040.l11b"],
        |ctx| ctx.get_money("us.f1040.l11b").round_dollars(),
    )?;

    money_node(
        g,
        "nm.pit1.l10",
        "Itemized state and local tax deduction addback",
        "min(round_dollars(us.scha.l5e * round_places(us.scha.l5a / us.scha.l5d, 4)), max(0, us.f1040.l12e - us.std_deduction.total)) if itemizing",
        CITE_SALT_WS,
        &[
            "us.f1040.itemizes",
            "us.scha.l5a",
            "us.scha.l5d",
            "us.scha.l5e",
            "us.f1040.l12e",
            "us.std_deduction.total",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let l5d = ctx.get_money("us.scha.l5d");
            if l5d <= Money::ZERO {
                return Money::ZERO;
            }
            let l5a = ctx.get_money("us.scha.l5a").non_negative();
            let ratio = l5a
                .ratio(l5d)
                .unwrap_or(Rate::ZERO)
                .round_places(4)
                .clamp_unit();
            let allocated_salt = ctx
                .get_money("us.scha.l5e")
                .non_negative()
                .mul_rate(ratio)
                .round_dollars();
            let excess_over_std = (ctx.get_money("us.f1040.l12e")
                - ctx.get_money("us.std_deduction.total"))
            .non_negative()
            .round_dollars();
            allocated_salt.min(excess_over_std).non_negative()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l12",
        "Federal standard or itemized deduction",
        "us.f1040.l12e",
        CITE_PIT1,
        &["us.f1040.l12e"],
        |ctx| {
            ctx.get_money("us.f1040.l12e")
                .non_negative()
                .round_dollars()
        },
    )?;

    node(
        g,
        "nm.pit1.l12a",
        "Itemized deduction indicator",
        "us.f1040.itemizes",
        CITE_PIT1,
        &["us.f1040.itemizes"],
        |ctx| Value::Bool(ctx.get_bool("us.f1040.itemizes")),
    )?;

    let per_add_dep = p.deduction_for_certain_dependents.per_additional_dependent;
    money_node(
        g,
        "nm.pit1.l13",
        "Deduction for certain dependents",
        "$4,000 * max(0, us.dependents.total (fallback us.dependents.count) - 1) for MFJ or HoH when not a dependent",
        CITE_CERTAIN_DEP,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.total",
            "us.dependents.count",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if !matches!(status, FilingStatus::Mfj | FilingStatus::Hoh)
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                return Money::ZERO;
            }
            let extra = (dependents_count(ctx) - 1).max(0);
            Money::from_cents(extra * per_add_dep.cents())
        },
    )?;

    let low_mid = &p.low_middle_income_exemption;
    money_node(
        g,
        "nm.pit1.l14",
        "New Mexico low- and middle-income tax exemption",
        "round_dollars(max(0, $2,500 - max(0, nm.pit1.l9 - phaseout_start) * phaseout_rate)) * nm.pit1.l5 if l9 <= agi_limit",
        CITE_LOW_MID,
        &["us.filing_status", "nm.pit1.l9", "nm.pit1.l5"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let agi = ctx.get_money("nm.pit1.l9");
            let tier = low_mid.for_status(status);
            if agi > tier.agi_limit {
                return Money::ZERO;
            }
            let exemptions = match ctx.get("nm.pit1.l5") {
                Value::Integer(n) => (*n).max(0),
                _ => 0,
            };
            if exemptions == 0 {
                return Money::ZERO;
            }
            let reduction = (agi - tier.phaseout_start)
                .non_negative()
                .mul_rate(tier.phaseout_rate);
            let per_exemption = (low_mid.max_per_exemption - reduction)
                .non_negative()
                .round_dollars();
            Money::from_cents(per_exemption.cents() * exemptions)
        },
    )?;

    Ok(())
}

fn register_pitadj(g: &mut Graph, p: &'static Params) -> Result<(), GraphError> {
    for (line, label) in [
        ("l1", "Federal tax-exempt interest addition (Tier 1 $0)"),
        (
            "l2",
            "Federal net operating loss carryover addition (Tier 1 $0)",
        ),
        (
            "l3",
            "Nonqualified 529 / education account distribution addition (Tier 1 $0)",
        ),
        (
            "l4",
            "Conservation land charitable deduction addback (Tier 1 $0)",
        ),
        ("l5", "Pass-through entity withholding addback (Tier 1 $0)"),
    ] {
        money_node(
            g,
            &format!("nm.pitadj.{line}"),
            label,
            "$0 in Tier 1",
            CITE_PITADJ,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "nm.pitadj.l6",
        "Total additions to federal adjusted gross income",
        "sum(nm.pitadj.l1..l5)",
        CITE_PITADJ,
        &[
            "nm.pitadj.l1",
            "nm.pitadj.l2",
            "nm.pitadj.l3",
            "nm.pitadj.l4",
            "nm.pitadj.l5",
        ],
        |ctx| {
            ["l1", "l2", "l3", "l4", "l5"]
                .iter()
                .map(|l| ctx.get_money(&format!("nm.pitadj.{l}")))
                .sum()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l11",
        "Total additions to federal adjusted gross income",
        "nm.pitadj.l6",
        CITE_PIT1,
        &["nm.pitadj.l6"],
        |ctx| ctx.get_money("nm.pitadj.l6"),
    )?;

    money_node(
        g,
        "nm.pitadj.l9",
        "Interest on U.S. government obligations",
        "sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)",
        CITE_PITADJ,
        &["us.1099-int.*.box3", "us.1099-oid.*.box8"],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nm.pitadj.l10",
        "Railroad Retirement Act annuities and sick pay",
        "nm.rrb_benefits",
        CITE_PITADJ,
        &["nm.rrb_benefits"],
        |ctx| {
            ctx.get_money("nm.rrb_benefits")
                .non_negative()
                .round_dollars()
        },
    )?;

    let age_blind = &p.age_65_or_blind_exemption;
    money_node(
        g,
        "nm.pitadj.l13",
        "Exemption for persons age 65 or older, or blind",
        "Table 1 amount per qualifying person (taxpayer/joint spouse 65+ or blind, max 1 per person)",
        CITE_PITADJ,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "nm.pit1.l9",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp_qual =
                is_age_at_least(ctx, "taxpayer", 65) || ctx.get_bool("us.taxpayer.is_blind");
            let sp_qual = status == FilingStatus::Mfj
                && (is_age_at_least(ctx, "spouse", 65) || ctx.get_bool("us.spouse.is_blind"));
            let qualifying_people = i64::from(tp_qual) + i64::from(sp_qual);
            if qualifying_people == 0 {
                return Money::ZERO;
            }
            let agi = ctx.get_money("nm.pit1.l9");
            let per_person = lookup_up_to_tier(agi, age_blind.for_status(status), Money::ZERO);
            Money::from_cents(per_person.cents() * qualifying_people)
        },
    )?;

    let cg = &p.capital_gains_deduction;
    money_node(
        g,
        "nm.pitadj.l16",
        "Net capital gains deduction",
        "min(max(0, min(us.schd.l15, us.schd.l16)) or us.f1040.l7a, $2,500 ($1,250 MFS))",
        CITE_CG,
        &[
            "us.filing_status",
            "us.schd.l15",
            "us.schd.l16",
            "us.f1040.l7a",
        ],
        move |ctx| {
            let schd_16 = ctx.get_money("us.schd.l16");
            let net_cg = if !schd_16.is_zero() || !ctx.get("us.schd.l16").is_absent() {
                ctx.get_money("us.schd.l15")
                    .non_negative()
                    .min(schd_16.non_negative())
            } else {
                ctx.get_money("us.f1040.l7a").non_negative()
            };
            let cap = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                cg.general_cap_mfs
            } else {
                cg.general_cap
            };
            net_cg.min(cap).round_dollars()
        },
    )?;

    let med = &p.medical_care_exemption;
    money_node(
        g,
        "nm.pitadj.l18",
        "Medical care expense exemption (age 65+)",
        "$3,000 if taxpayer or joint spouse age 65+ and nm.medical_expenses_65_plus >= $28,000",
        CITE_PITADJ,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "nm.medical_expenses_65_plus",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let eligible_age = is_age_at_least(ctx, "taxpayer", med.min_age)
                || (status == FilingStatus::Mfj && is_age_at_least(ctx, "spouse", med.min_age));
            if eligible_age && ctx.get_money("nm.medical_expenses_65_plus") >= med.expense_threshold
            {
                med.exemption_amount
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "nm.pitadj.l21",
        "Taxable state and local income tax refunds",
        "us.sch1.l1",
        CITE_PITADJ,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    let ss_limits = &p.social_security_exemption;
    money_node(
        g,
        "nm.pitadj.l25",
        "Exemption for Social Security income",
        "us.f1040.l6b if nm.pit1.l9 <= AGI limit ($100k Single / $150k MFJ,HoH,QSS / $75k MFS)",
        CITE_SS,
        &["us.filing_status", "nm.pit1.l9", "us.f1040.l6b"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let agi = ctx.get_money("nm.pit1.l9");
            if agi <= *ss_limits.get(status) {
                ctx.get_money("us.f1040.l6b").non_negative().round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "nm.pitadj.l28",
        "Total deductions and exemptions from federal income",
        "l9 + l10 + l13 + l16 + l18 + l21 + l25",
        CITE_PITADJ,
        &[
            "nm.pitadj.l9",
            "nm.pitadj.l10",
            "nm.pitadj.l13",
            "nm.pitadj.l16",
            "nm.pitadj.l18",
            "nm.pitadj.l21",
            "nm.pitadj.l25",
        ],
        |ctx| {
            ["l9", "l10", "l13", "l16", "l18", "l21", "l25"]
                .iter()
                .map(|l| ctx.get_money(&format!("nm.pitadj.{l}")))
                .sum()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l15",
        "Total deductions and exemptions",
        "nm.pitadj.l28",
        CITE_PIT1,
        &["nm.pitadj.l28"],
        |ctx| ctx.get_money("nm.pitadj.l28"),
    )?;

    Ok(())
}

fn register_pit1_tax_and_pitrc(g: &mut Graph, p: &'static Params) -> Result<(), GraphError> {
    money_node(
        g,
        "nm.pit1.l17",
        "New Mexico taxable income",
        "max(0, l9 + l10 + l11 - l12 - l13 - l14 - l15)",
        CITE_PIT1,
        &[
            "nm.pit1.l9",
            "nm.pit1.l10",
            "nm.pit1.l11",
            "nm.pit1.l12",
            "nm.pit1.l13",
            "nm.pit1.l14",
            "nm.pit1.l15",
        ],
        |ctx| {
            let taxable = ctx.get_money("nm.pit1.l9")
                + ctx.get_money("nm.pit1.l10")
                + ctx.get_money("nm.pit1.l11")
                - ctx.get_money("nm.pit1.l12")
                - ctx.get_money("nm.pit1.l13")
                - ctx.get_money("nm.pit1.l14")
                - ctx.get_money("nm.pit1.l15");
            taxable.non_negative().round_dollars()
        },
    )?;

    let brackets = &p.tax_brackets;
    money_node(
        g,
        "nm.pit1.l18",
        "New Mexico tax",
        "round_dollars(eval_brackets(nm.pit1.l17, us.filing_status))",
        CITE_TAX,
        &["nm.pit1.l17", "us.filing_status"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("nm.pit1.l17");
            eval_brackets(taxable, brackets.get(status)).round_dollars()
        },
    )?;

    node(
        g,
        "nm.pit1.l18a",
        "Tax source indicator",
        "\"R\" (Rate tables)",
        CITE_TAX,
        &[],
        |_| Value::Enum("R".into()),
    )?;

    for (line, label) in [
        (
            "l19",
            "Additional tax on lump-sum distributions (Form 4972, Tier 1 $0)",
        ),
        ("l20", "Credit for taxes paid to another state (Tier 1 $0)"),
        (
            "l21",
            "Business-related income tax credits applied (PIT-CR Line A, Tier 1 $0)",
        ),
    ] {
        money_node(
            g,
            &format!("nm.pit1.{line}"),
            label,
            "$0 in Tier 1",
            CITE_TAX,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "nm.pit1.l22",
        "Net New Mexico income tax",
        "max(0, l18 + l19 - l20 - l21)",
        CITE_TAX,
        &["nm.pit1.l18", "nm.pit1.l19", "nm.pit1.l20", "nm.pit1.l21"],
        |ctx| {
            (ctx.get_money("nm.pit1.l18") + ctx.get_money("nm.pit1.l19")
                - ctx.get_money("nm.pit1.l20")
                - ctx.get_money("nm.pit1.l21"))
            .non_negative()
        },
    )?;

    let med = &p.medical_care_exemption;
    money_node(
        g,
        "nm.pitrc.l23",
        "Refundable medical care credit for persons 65 or older",
        "$2,800 ($1,400 MFS) if not dependent, taxpayer/joint spouse 65+, and medical expenses >= $28,000",
        CITE_PITRC,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "nm.medical_expenses_65_plus",
        ],
        move |ctx| {
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let eligible_age = is_age_at_least(ctx, "taxpayer", med.min_age)
                || (status == FilingStatus::Mfj && is_age_at_least(ctx, "spouse", med.min_age));
            if eligible_age && ctx.get_money("nm.medical_expenses_65_plus") >= med.expense_threshold
            {
                if status == FilingStatus::Mfs {
                    med.refundable_credit_mfs
                } else {
                    med.refundable_credit
                }
            } else {
                Money::ZERO
            }
        },
    )?;

    let ctc = &p.child_tax_credit;
    money_node(
        g,
        "nm.pitrc.l25",
        "New Mexico Child Income Tax Credit",
        "Table 4 amount(nm.pit1.l9) * IRC § 152(c) qualifying children (half if MFS)",
        CITE_CTC,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.person.*.**",
            "nm.pit1.l9",
        ],
        move |ctx| {
            let children = count_irc_152c_qualifying_children(ctx);
            if children == 0 {
                return Money::ZERO;
            }
            let agi = ctx.get_money("nm.pit1.l9");
            let base = lookup_up_to_tier(agi, &ctc.tiers, ctc.over_350000);
            let per_child = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                base.mul_rate(Rate::new(1, 2)).round_dollars()
            } else {
                base
            };
            Money::from_cents(per_child.cents() * children)
        },
    )?;

    money_node(
        g,
        "nm.pitrc.l26",
        "Total rebates and credits claimed (Schedule PIT-RC)",
        "nm.pitrc.l23 + nm.pitrc.l25",
        CITE_PITRC,
        &["nm.pitrc.l23", "nm.pitrc.l25"],
        |ctx| ctx.get_money("nm.pitrc.l23") + ctx.get_money("nm.pitrc.l25"),
    )?;

    money_node(
        g,
        "nm.pit1.l24",
        "Total claimed on Schedule PIT-RC",
        "nm.pitrc.l26",
        CITE_PIT1,
        &["nm.pitrc.l26"],
        |ctx| ctx.get_money("nm.pitrc.l26"),
    )?;

    money_node(
        g,
        "nm.pit1.l25a",
        "Federal earned income credit",
        "us.f1040.l27a",
        CITE_WFTC,
        &["us.f1040.l27a"],
        |ctx| {
            ctx.get_money("us.f1040.l27a")
                .non_negative()
                .round_dollars()
        },
    )?;

    let wftc_rate = p.working_families_tax_credit.rate;
    money_node(
        g,
        "nm.pit1.l25",
        "Working families tax credit",
        "round_dollars(nm.pit1.l25a * 25%)",
        CITE_WFTC,
        &["nm.pit1.l25a"],
        move |ctx| {
            ctx.get_money("nm.pit1.l25a")
                .mul_rate(wftc_rate)
                .round_dollars()
        },
    )?;

    Ok(())
}

fn register_payments_and_summary(g: &mut Graph, _p: &'static Params) -> Result<(), GraphError> {
    for (line, label) in [
        (
            "l26",
            "Refundable business-related credits (PIT-CR Line B, Tier 1 $0)",
        ),
        ("l28", "Withholding from oil and gas proceeds (Tier 1 $0)"),
        ("l29", "Withholding from pass-through entities (Tier 1 $0)"),
    ] {
        money_node(
            g,
            &format!("nm.pit1.{line}"),
            label,
            "$0 in Tier 1",
            CITE_PAYMENTS,
            &[],
            |_| Money::ZERO,
        )?;
    }

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "nm.pit1.l27",
        "New Mexico income tax withheld",
        "sum(W-2 box 17 + 1099/W-2G state withholding matching NM)",
        CITE_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "NM") + sum_state_1099_withholding(ctx, "NM"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l30",
        "2026 estimated income tax payments",
        "nm.estimated_payments",
        CITE_PAYMENTS,
        &["nm.estimated_payments"],
        |ctx| {
            ctx.get_money("nm.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l31",
        "Other payments",
        "nm.other_payments",
        CITE_PAYMENTS,
        &["nm.other_payments"],
        |ctx| {
            ctx.get_money("nm.other_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l32",
        "Total payments and credits",
        "l24 + l25 + l26 + l27 + l28 + l29 + l30 + l31",
        CITE_PAYMENTS,
        &[
            "nm.pit1.l24",
            "nm.pit1.l25",
            "nm.pit1.l26",
            "nm.pit1.l27",
            "nm.pit1.l28",
            "nm.pit1.l29",
            "nm.pit1.l30",
            "nm.pit1.l31",
        ],
        |ctx| {
            ["l24", "l25", "l26", "l27", "l28", "l29", "l30", "l31"]
                .iter()
                .map(|l| ctx.get_money(&format!("nm.pit1.{l}")))
                .sum()
        },
    )?;

    money_node(
        g,
        "nm.pit1.l33",
        "Tax due",
        "max(0, nm.pit1.l22 - nm.pit1.l32)",
        CITE_PAYMENTS,
        &["nm.pit1.l22", "nm.pit1.l32"],
        |ctx| (ctx.get_money("nm.pit1.l22") - ctx.get_money("nm.pit1.l32")).non_negative(),
    )?;

    money_node(
        g,
        "nm.pit1.l38",
        "Tax, penalty, and interest due",
        "nm.pit1.l33",
        CITE_PAYMENTS,
        &["nm.pit1.l33"],
        |ctx| ctx.get_money("nm.pit1.l33"),
    )?;

    money_node(
        g,
        "nm.pit1.l39",
        "Overpayment",
        "max(0, nm.pit1.l32 - nm.pit1.l22)",
        CITE_PAYMENTS,
        &["nm.pit1.l32", "nm.pit1.l22"],
        |ctx| (ctx.get_money("nm.pit1.l32") - ctx.get_money("nm.pit1.l22")).non_negative(),
    )?;

    money_node(
        g,
        "nm.pit1.l41",
        "Overpayment applied to 2027 estimated tax",
        "min(nm.pit1.l39, max(0, nm.refund.apply_to_estimated_tax))",
        CITE_PAYMENTS,
        &["nm.pit1.l39", "nm.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("nm.refund.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("nm.pit1.l39"))
        },
    )?;

    money_node(
        g,
        "nm.pit1.l42",
        "Amount to be refunded to you",
        "max(0, nm.pit1.l39 - nm.pit1.l41)",
        CITE_PAYMENTS,
        &["nm.pit1.l39", "nm.pit1.l41"],
        |ctx| (ctx.get_money("nm.pit1.l39") - ctx.get_money("nm.pit1.l41")).non_negative(),
    )?;

    money_node(
        g,
        "nm.summary.agi",
        "New Mexico Federal AGI reference",
        "nm.pit1.l9",
        CITE_PIT1,
        &["nm.pit1.l9"],
        |ctx| ctx.get_money("nm.pit1.l9"),
    )?;

    money_node(
        g,
        "nm.summary.taxable_income",
        "New Mexico taxable income",
        "nm.pit1.l17",
        CITE_PIT1,
        &["nm.pit1.l17"],
        |ctx| ctx.get_money("nm.pit1.l17"),
    )?;

    money_node(
        g,
        "nm.summary.total_tax",
        "Net New Mexico income tax",
        "nm.pit1.l22",
        CITE_TAX,
        &["nm.pit1.l22"],
        |ctx| ctx.get_money("nm.pit1.l22"),
    )?;

    money_node(
        g,
        "nm.summary.refund_or_owed",
        "New Mexico refund or tax due",
        "nm.pit1.l32 - nm.pit1.l22",
        CITE_PAYMENTS,
        &["nm.pit1.l32", "nm.pit1.l22"],
        |ctx| ctx.get_money("nm.pit1.l32") - ctx.get_money("nm.pit1.l22"),
    )?;

    Ok(())
}

fn register_nm_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "nm.scope",
        "New Mexico Tier 1 scope validation",
        "Enforces full-year resident Form PIT-1 scope and rejects PIT-B, other-state credit, PIT-CR, PIT-RC rebates, Form 4972, muni bond additions, business-sale CG exclusion, and nm.unsupported.* flags",
        CITE_SCOPE,
        &[
            "nm.residency",
            "nm.other_state_credit_claimed",
            "us.f1040.l2a",
            "us.f1040.l13b",
            "us.f1040.charity_non_itemizer",
            "us.f4972.l30",
            "us.filing_status",
            "us.dependents.total",
            "us.dependents.count",
            "nm.pitcr_claimed",
            "nm.pitrc_rebates_claimed",
            "nm.business_sale_cg_exclusion_claimed",
            "nm.centenarian_exemption_claimed",
            "nm.wftc_nm_expansion_claimed",
            "nm.nol_claimed",
            "nm.native_american_exempt_income",
            "nm.unsupported.*",
        ],
        |ctx| {
            if let Some(res) = ctx.get_str("nm.residency")
                && res != "full_year_resident"
            {
                ctx.emit_unsupported(
                    "First-year, part-year, and nonresident New Mexico returns (Schedule PIT-B) are outside Tier 1 scope",
                    vec!["nm.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("nm.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "New Mexico credit for taxes paid to another state (PIT-1 Line 20) is outside Tier 1 scope",
                    vec!["nm.other_state_credit_claimed".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_money("us.f1040.l13b") > Money::ZERO
                || ctx.get_money("us.f1040.charity_non_itemizer") > Money::ZERO
            {
                ctx.emit_unsupported(
                    "TY2026 federal Schedule 1-A deductions (us.f1040.l13b) and non-itemizer charitable deduction (us.f1040.charity_non_itemizer) await 2026 Form PIT-1 / PIT-ADJ conformity instructions",
                    vec!["nm.obbba_2026_pending".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_money("us.f1040.l2a") > Money::ZERO {
                ctx.emit_unsupported(
                    "Federal tax-exempt municipal bond interest (Form 1040 Line 2a / PIT-ADJ Line 1) is outside Tier 1 scope",
                    vec!["us.f1040.l2a".into()],
                    Some(CITE_PITADJ.into()),
                );
            }

            if ctx.get_money("us.f4972.l30") > Money::ZERO {
                ctx.emit_unsupported(
                    "Lump-sum 5-year averaging tax (Form 4972 / PIT-1 Line 19) is outside Tier 1 scope",
                    vec!["nm.pit1.l19".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if FilingStatus::from_ctx(ctx) == FilingStatus::Qss && dependents_count(ctx) >= 2 {
                ctx.emit_unsupported(
                    "Qualifying surviving spouse eligibility for PIT-1 Line 13 Deduction for Certain Dependents is outside Tier 1 scope",
                    vec!["nm.pit1.l13".into()],
                    Some(CITE_CERTAIN_DEP.into()),
                );
            }

            for (fact, msg) in [
                (
                    "nm.pitcr_claimed",
                    "New Mexico business-related tax credits (Schedule PIT-CR) are outside Tier 1 scope",
                ),
                (
                    "nm.pitrc_rebates_claimed",
                    "New Mexico Schedule PIT-RC Sections 2-5 rebates and special needs child credit are outside Tier 1 scope",
                ),
                (
                    "nm.business_sale_cg_exclusion_claimed",
                    "New Mexico 40% business-sale capital gain exclusion (PIT-ADJ Line 16) is outside Tier 1 scope",
                ),
                (
                    "nm.centenarian_exemption_claimed",
                    "New Mexico centenarian exemption (PIT-ADJ Line 12) is outside Tier 1 scope",
                ),
                (
                    "nm.wftc_nm_expansion_claimed",
                    "New Mexico Working Families Tax Credit expansion (PIT-1 Line 25b) is outside Tier 1 scope",
                ),
                (
                    "nm.nol_claimed",
                    "New Mexico net operating loss carryover (Form RPD-41369 / PIT-ADJ Lines 2, 8) is outside Tier 1 scope",
                ),
            ] {
                if ctx.get_bool(fact) {
                    ctx.emit_unsupported(msg, vec![fact.into()], Some(CITE_SCOPE.into()));
                }
            }

            if ctx.get_money("nm.native_american_exempt_income") > Money::ZERO {
                ctx.emit_unsupported(
                    "New Mexico Native American reservation income exemption (PIT-ADJ Line 11) is outside Tier 1 scope",
                    vec!["nm.native_american_exempt_income".into()],
                    Some(CITE_PITADJ.into()),
                );
            }

            for (key, val) in ctx.query("nm.unsupported.*") {
                if is_nonzero_value(val) {
                    ctx.emit_unsupported(
                        format!("{key} is outside supported New Mexico Tier 1 scope"),
                        vec![key.to_string()],
                        Some(CITE_SCOPE.into()),
                    );
                }
            }

            Value::Bool(true)
        },
    )
}

/// Builds the New Mexico TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NewMexico2026)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_toml_parses_strictly() {
        let p = Params::parse(PARAMS_TOML).expect("params/nm.toml must parse cleanly");
        assert_eq!(p.tax_brackets.single.len(), 6);
        assert_eq!(p.tax_brackets.mfj.len(), 6);
        assert_eq!(
            p.deduction_for_certain_dependents.per_additional_dependent,
            Money::from_dollars(4_000)
        );
        assert_eq!(
            p.working_families_tax_credit.rate,
            Rate::percent("25").unwrap()
        );
    }

    #[test]
    fn hb252_brackets_match_worked_values() {
        let p = Params::load();
        assert_eq!(
            eval_brackets(Money::from_dollars(44_250), &p.tax_brackets.single).round_dollars(),
            Money::from_dollars(1_671)
        );
        assert_eq!(
            eval_brackets(Money::from_dollars(5_542), &p.tax_brackets.mfj).round_dollars(),
            Money::from_dollars(83)
        );
        assert_eq!(
            eval_brackets(Money::from_dollars(45_750), &p.tax_brackets.single).round_dollars(),
            Money::from_dollars(1_741)
        );
        assert_eq!(
            eval_brackets(Money::from_dollars(232_000), &p.tax_brackets.single).round_dollars(),
            Money::from_dollars(11_046)
        );
    }

    #[test]
    fn pit1_low_middle_income_exemption_and_l10_math() {
        let mut graph = Graph::new();
        NewMexico2026.register_rules(&mut graph).unwrap();
        graph.set_value("us.filing_status", Value::Enum("single".into()));
        graph.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(22_000)));
        graph.set_value("us.dependents.count", Value::Integer(0));
        graph.set_value("us.f1040.itemizes", Value::Bool(true));
        graph.set_value("us.scha.l5a", Value::Money(Money::from_dollars(12_000)));
        graph.set_value("us.scha.l5d", Value::Money(Money::from_dollars(24_000)));
        graph.set_value("us.scha.l5e", Value::Money(Money::from_dollars(24_000)));
        graph.set_value("us.f1040.l12e", Value::Money(Money::from_dollars(40_000)));
        graph.set_value(
            "us.std_deduction.total",
            Value::Money(Money::from_dollars(15_750)),
        );
        graph.recompute_all();
        assert_eq!(
            graph.get_value("nm.pit1.l14").as_money(),
            Some(Money::from_dollars(2_200))
        );
        assert_eq!(
            graph.get_value("nm.pit1.l10").as_money(),
            Some(Money::from_dollars(12_000))
        );
    }

    #[test]
    fn ty2026_ctc_table_obbba_guard_and_pdf_gate() {
        let p = Params::load();
        assert_eq!(p.child_tax_credit.tiers[0].amount, Money::from_dollars(656));
        assert_eq!(p.child_tax_credit.tiers[1].amount, Money::from_dollars(437));
        assert_eq!(p.child_tax_credit.tiers[2].amount, Money::from_dollars(218));
        assert_eq!(p.child_tax_credit.tiers[3].amount, Money::from_dollars(109));
        assert_eq!(p.child_tax_credit.tiers[4].amount, Money::from_dollars(82));
        assert_eq!(p.child_tax_credit.tiers[5].amount, Money::from_dollars(54));
        assert_eq!(p.child_tax_credit.over_350000, Money::from_dollars(27));

        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("nm.pit1", &Graph::new()), Some(false));

        let mut g = Graph::new();
        NewMexico2026.register_rules(&mut g).unwrap();
        g.set_value("nm.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.f1040.l13b", Value::Money(Money::from_dollars(1_000)));
        g.recompute_all();
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == t4a_graph::Severity::Unsupported
                && d.ids.iter().any(|id| id == "nm.obbba_2026_pending")
        }));

        g.set_value("us.f1040.l13b", Value::Money(Money::ZERO));
        g.set_value(
            "us.f1040.charity_non_itemizer",
            Value::Money(Money::from_dollars(500)),
        );
        g.recompute_all();
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == t4a_graph::Severity::Unsupported
                && d.ids.iter().any(|id| id == "nm.obbba_2026_pending")
        }));
    }
}
