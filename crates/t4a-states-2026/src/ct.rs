//! Connecticut TY2026 individual income tax module (`ct` — Form CT-1040,
//! Form CT-1040NR/PY, Schedule CT-SI, and Schedule 2).
//!
//! Implements Tier 1 full-year resident core and Tier 2 PY/NR + OSTC expansion for
//! Connecticut (`StateTaxRegime::Progressive` via Form CT-1040 / CT-1040NR/PY TCS Tables A–E)
//! per `research/specs/2026/ct/resident.md`, `research/specs/2026/ct/phase2.md`, and
//! `params/ct.toml`:
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a`)
//! - Schedule 1 additions (non-CT municipal bond interest `l31` and exempt-interest dividends `l32`)
//!   and subtractions (U.S. government obligations `l39`, qualifying mutual fund dividends `l40`,
//!   Social Security benefit adjustment `l41`, state/local tax refunds `l42`, railroad retirement
//!   `l43`, military retirement `l44`, 50% CT Teachers' Retirement `l45`, CHET 529 `l48`, TY2026
//!   100% pension / 100% non-Roth IRA phaseout `l48b`, and ABLE contributions `l48d`)
//! - Form CT-1040 TCS: Table A personal exemptions, Table B progressive brackets (`2.00%`–`6.99%`),
//!   Table C 2% tax rate phase-out add-back, Table D statutory tax benefit recapture, and Table E
//!   personal tax credit
//! - Form CT-1040NR/PY & Schedule CT-SI (`ct.nrpy.*`, `ct.ctsi.*`): PY/NR TCS on
//!   `max(CT AGI, CT-source AGI)` multiplied by 4-decimal ratio `CT-source AGI / CT AGI` `[0, 1]`
//! - Schedule 2 (`ct.sch2.*`): Credit for income taxes paid to qualifying U.S. states, D.C., and
//!   political subdivisions within U.S. states (Full-Year Residents and Part-Year Residents;
//!   nonresidents and foreign/non-state/non-D.C. jurisdictions disallowed)
//! - Schedule 3 `$300` Property Tax Credit and Schedule CT-EITC (`40%` federal EIC + `$250` child
//!   expansion bonus; `$12,200` investment income cap) — full-year residents only (`$0` for PY/NR)
//! - CT W-2 / 1099 / W-2G withholding (`Box 15 == "CT"`), estimated/extension payments, individual
//!   use tax, and explicit `Unsupported` scope gates (`ct.scope`, incl. `ct.nr.mixed_spousal_residency`,
//!   `ct.f1040.l9`, `ct.f1040.l13`, and `ct.f1040.l20b`–`l20g`).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_brackets, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim Connecticut TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/ct.toml");

const RATIO_DECIMAL_PLACES: u32 = 4;

const C_CT1040: &str = "ctdrs.f1040.2026 pp.1-4; ctdrs.i1040.2026 pp.1-4";
const C_SCH1: &str = "ctdrs.f1040.2026 p.3 Schedule 1; ctdrs.i1040.2026 pp.7-11, 24-25";
const C_TCS: &str = "ctdrs.tcs.2026 pp.1-5 Tables A-E; ctdrs.i1040.2026 pp.19-23";
const C_SCH3: &str = "ctdrs.f1040.2026 p.4 Schedule 3; ctdrs.i1040.2026 pp.14-15, 27";
const C_PAYMENTS: &str = "ctdrs.f1040.2026 p.2 Lines 17-30; ctdrs.i1040.2026 pp.3-4";
const C_NRPY: &str =
    "ctdrs.nrpy.2026 pp.1-4; ctdrs.i1040nrpy.2026 pp.1-2, 21-24; Conn. Gen. Stat. § 12-700";
const C_CTSI: &str = "ctdrs.ctsi.2026 pp.1-2 Lines 1-30; ctdrs.i1040nrpy.2026 pp.12-17";
const C_SCH2: &str = "ctdrs.f1040.2026 p.3 Schedule 2 Lines 51-59; ctdrs.nrpy.2026 p.3 Schedule 2 Lines 53-61; ctdrs.i1040.2026 pp.11-14; ctdrs.i1040nrpy.2026 pp.10-12; Conn. Gen. Stat. § 12-704";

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

    fn is_joint(self) -> bool {
        matches!(self, Self::Mfj | Self::Qss)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatus<T> {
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
pub struct PersonalExemptionParams {
    pub source: String,
    pub note: String,
    pub max: ByStatus<Money>,
    pub phaseout_over: ByStatus<Money>,
    pub step: Money,
    pub reduction: Money,
    pub zero_over: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoPercentPhaseoutParams {
    pub source: String,
    pub note: String,
    pub over: ByStatus<Money>,
    pub step: ByStatus<Money>,
    pub increment: ByStatus<Money>,
    pub max: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxRecaptureTier {
    pub over: Money,
    pub up_to: Money,
    pub step: Money,
    pub increment: Money,
    pub base: Money,
    pub plateau: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxRecaptureParams {
    pub source: String,
    pub note: String,
    pub single: Vec<TaxRecaptureTier>,
    pub mfs: Vec<TaxRecaptureTier>,
    pub mfj: Vec<TaxRecaptureTier>,
    pub qss: Vec<TaxRecaptureTier>,
    pub hoh: Vec<TaxRecaptureTier>,
}

impl TaxRecaptureParams {
    fn for_status(&self, status: FilingStatus) -> &[TaxRecaptureTier] {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Qss => &self.qss,
            FilingStatus::Hoh => &self.hoh,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalCreditTier {
    pub over: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalTaxCreditParams {
    pub source: String,
    pub note: String,
    pub single: Vec<PersonalCreditTier>,
    pub mfj: Vec<PersonalCreditTier>,
    pub mfs: Vec<PersonalCreditTier>,
    pub hoh: Vec<PersonalCreditTier>,
    pub qss: Vec<PersonalCreditTier>,
}

impl PersonalTaxCreditParams {
    fn for_status(&self, status: FilingStatus) -> &[PersonalCreditTier] {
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
pub struct PropertyTaxCreditParams {
    pub source: String,
    pub note: String,
    pub max_credit: Money,
    pub max_vehicles: ByStatus<i64>,
    pub phaseout_over: ByStatus<Money>,
    pub phaseout_step: ByStatus<Money>,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub reduction_per_step_pct: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub max_reduction_pct: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub qualifying_child_bonus: Money,
    pub investment_income_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecurityParams {
    pub source: String,
    pub note: String,
    pub full_exempt_below_fagi: ByStatus<Money>,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub taxable_cap_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PensionPhaseoutTier {
    pub over_incl: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PensionAndAnnuityParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ira_inclusion_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub pension_inclusion_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub teachers_retirement_rate: Rate,
    pub phaseout_single_mfs_hoh: Vec<PensionPhaseoutTier>,
    pub phaseout_mfj_qss: Vec<PensionPhaseoutTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EducationAndAbleParams {
    pub source: String,
    pub chet_limit: ByStatus<Money>,
    pub able_limit: ByStatus<Money>,
    pub chet_carryforward_years: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub computer_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub general_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub luxury_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub vessel_rate: Rate,
}

/// Verified TY2026 Connecticut tax parameters from `params/ct.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub personal_exemption: PersonalExemptionParams,
    pub two_percent_phaseout: TwoPercentPhaseoutParams,
    pub tax_recapture: TaxRecaptureParams,
    pub personal_tax_credit: PersonalTaxCreditParams,
    pub property_tax_credit: PropertyTaxCreditParams,
    pub eitc: EitcParams,
    pub social_security: SocialSecurityParams,
    pub pension_and_annuity: PensionAndAnnuityParams,
    pub education_and_able: EducationAndAbleParams,
    pub use_tax: UseTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ct.toml"))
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

fn ceil_steps(excess: Money, step: Money) -> i64 {
    if excess <= Money::ZERO || step <= Money::ZERO {
        return 0;
    }
    let e = excess.cents();
    let s = step.cents();
    (e + s - 1) / s
}

fn eval_table_a_exemption(p: &Params, status: FilingStatus, ct_agi: Money) -> Money {
    let pe = &p.personal_exemption;
    let max = *pe.max.get(status);
    let over = *pe.phaseout_over.get(status);
    let zero_over = *pe.zero_over.get(status);
    if ct_agi <= over {
        return max;
    }
    if ct_agi > zero_over {
        return Money::ZERO;
    }
    let steps = ceil_steps(ct_agi - over, pe.step);
    let red = Money::from_cents(pe.reduction.cents().saturating_mul(steps));
    (max - red).non_negative()
}

fn eval_table_c_phaseout(p: &Params, status: FilingStatus, ct_agi: Money) -> Money {
    let tc = &p.two_percent_phaseout;
    let over = *tc.over.get(status);
    if ct_agi <= over {
        return Money::ZERO;
    }
    let step = *tc.step.get(status);
    let inc = *tc.increment.get(status);
    let max = *tc.max.get(status);
    let steps = ceil_steps(ct_agi - over, step);
    Money::from_cents(inc.cents().saturating_mul(steps)).min(max)
}

fn eval_table_d_recapture(p: &Params, status: FilingStatus, ct_agi: Money) -> Money {
    let tiers = p.tax_recapture.for_status(status);
    let mut recapture = Money::ZERO;
    for tier in tiers {
        if ct_agi <= tier.over {
            break;
        }
        if ct_agi <= tier.up_to {
            let steps = ceil_steps(ct_agi - tier.over, tier.step);
            recapture = tier.base + Money::from_cents(tier.increment.cents().saturating_mul(steps));
            break;
        }
        recapture = tier.plateau;
    }
    recapture
}

fn eval_table_e_credit_rate(p: &Params, status: FilingStatus, ct_agi: Money) -> Rate {
    let tiers = p.personal_tax_credit.for_status(status);
    if tiers.is_empty() || ct_agi <= tiers[0].over {
        return Rate::ZERO;
    }
    let mut rate = tiers[0].rate;
    for tier in tiers {
        if ct_agi > tier.over {
            rate = tier.rate;
        } else {
            break;
        }
    }
    rate
}

fn eval_pension_phaseout_rate(p: &Params, status: FilingStatus, fagi: Money) -> Rate {
    let table = if status.is_joint() {
        &p.pension_and_annuity.phaseout_mfj_qss
    } else {
        &p.pension_and_annuity.phaseout_single_mfs_hoh
    };
    table
        .iter()
        .rfind(|row| fagi >= row.over_incl)
        .map_or(Rate::ONE, |row| row.rate)
}

fn eval_property_tax_reduction_rate(p: &Params, status: FilingStatus, ct_agi: Money) -> Rate {
    let ptc = &p.property_tax_credit;
    let over = *ptc.phaseout_over.get(status);
    if ct_agi <= over {
        return Rate::ZERO;
    }
    let step = *ptc.phaseout_step.get(status);
    let steps = ceil_steps(ct_agi - over, step);
    let raw = Rate::new(i128::from(steps), 1) * ptc.reduction_per_step_pct;
    raw.min(ptc.max_reduction_pct)
}

fn is_active_unsupported_value(val: &Value) -> bool {
    if val.is_absent() {
        return false;
    }
    if let Some(b) = val.as_bool() {
        return b;
    }
    if let Some(m) = val.as_money() {
        return m > Money::ZERO;
    }
    if let Some(i) = val.as_integer() {
        return i != 0;
    }
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("false") {
            return false;
        }
        if let Ok(m) = trimmed.parse::<Money>() {
            return m > Money::ZERO;
        }
        return true;
    }
    true
}

fn has_missing_state_withholding(ctx: &EvalContext) -> bool {
    let doc_checks: &[(&str, &str, &str)] = &[
        ("us.w2.*.box17", ".box17", ".box15"),
        ("us.w2g.*.box15", ".box15", ".box13"),
        ("us.1099-r.*.box14", ".box14", ".box15"),
        ("us.1099-int.*.box17", ".box17", ".box15"),
        ("us.1099-div.*.box16", ".box16", ".box14"),
        ("us.1099-misc.*.box16", ".box16", ".box17"),
        ("us.1099-nec.*.box5", ".box5", ".box6"),
        ("us.1099-oid.*.box14", ".box14", ".box12"),
        ("us.1099-k.*.box8", ".box8", ".box6"),
    ];
    for &(pattern, amt_suffix, state_suffix) in doc_checks {
        for (id, val) in ctx.query(pattern) {
            if val.as_money().unwrap_or(Money::ZERO) > Money::ZERO
                && let Some(prefix) = id.strip_suffix(amt_suffix)
            {
                let st_id = format!("{prefix}{state_suffix}");
                if ctx.get_str(&st_id).is_none_or(|s| s.trim().is_empty()) {
                    return true;
                }
            }
        }
    }
    false
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
    .round_dollars()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ct.residency").map(str::trim) {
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

fn py_residency_period_col_b(ctx: &EvalContext) -> Money {
    if !ctx.get("ct.ostc.residency_period_ct_agi").is_absent() {
        ctx.get_money("ct.ostc.residency_period_ct_agi")
            .non_negative()
            .round_dollars()
    } else {
        ctx.get_money("ct.nrpy.l6").non_negative()
    }
}

struct OstcEligibility {
    residency: Residency,
    is_foreign: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ct.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let is_foreign = ctx.get_bool("ct.ostc.is_foreign");
        // Foreign countries/provinces and non-state/non-D.C. territories do not qualify;
        // political subdivisions (local/city/county taxes) within U.S. states DO qualify.
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "CT"
        );
        Self {
            residency,
            is_foreign,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.is_foreign
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

fn register_ct_schedule1(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let sch1_cite = p.social_security.source.clone();
    let pen_cite = p.pension_and_annuity.source.clone();
    let edu_cite = p.education_and_able.source.clone();

    money_node(
        g,
        "ct.sch1.l31",
        "Non-CT state and local bond interest",
        "ct.sch1.l31.input",
        C_SCH1,
        &["ct.sch1.l31.input"],
        |ctx| {
            ctx.get_money("ct.sch1.l31.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l32",
        "Non-CT municipal mutual fund exempt-interest dividends",
        "ct.sch1.l32.input",
        C_SCH1,
        &["ct.sch1.l32.input"],
        |ctx| {
            ctx.get_money("ct.sch1.l32.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    for (line, label, input) in [
        (
            "l33",
            "Taxable lump-sum distributions (Form 4972)",
            "ct.sch1.l33.input",
        ),
        (
            "l34",
            "Beneficiary share of CT fiduciary adjustment",
            "ct.sch1.l34.input",
        ),
        (
            "l35",
            "Loss on sale of CT state/local bonds",
            "ct.sch1.l35.input",
        ),
        (
            "l36",
            "Section 168(k) bonus depreciation",
            "ct.sch1.l36.input",
        ),
        (
            "l36a",
            "80% Section 179 deduction addback",
            "ct.sch1.l36a.input",
        ),
        ("l37", "Other additions to federal AGI", "ct.sch1.l37.input"),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("ct.sch1.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_SCH1,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "ct.sch1.l38",
        "Total additions to federal AGI",
        "sum(ct.sch1.l31..l37)",
        C_SCH1,
        &[
            "ct.sch1.l31",
            "ct.sch1.l32",
            "ct.sch1.l33",
            "ct.sch1.l34",
            "ct.sch1.l35",
            "ct.sch1.l36",
            "ct.sch1.l36a",
            "ct.sch1.l37",
        ],
        |ctx| {
            [
                "ct.sch1.l31",
                "ct.sch1.l32",
                "ct.sch1.l33",
                "ct.sch1.l34",
                "ct.sch1.l35",
                "ct.sch1.l36",
                "ct.sch1.l36a",
                "ct.sch1.l37",
            ]
            .iter()
            .map(|id| ctx.get_money(id))
            .sum()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l39",
        "Interest on U.S. government obligations",
        "max(0, sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) - ct.sch1.l39.excluded)",
        C_SCH1,
        &[
            "us.1099-int.*.box3",
            "us.1099-oid.*.box8",
            "ct.sch1.l39.excluded",
        ],
        |ctx| {
            let gross = ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8");
            let excl = ctx.get_money("ct.sch1.l39.excluded").non_negative();
            (gross - excl).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l40",
        "Exempt dividends from qualifying U.S. government mutual funds",
        "ct.sch1.l40.input",
        C_SCH1,
        &["ct.sch1.l40.input"],
        |ctx| {
            ctx.get_money("ct.sch1.l40.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    let ss_params = p.social_security.clone();
    money_node(
        g,
        "ct.sch1.l41",
        "Social Security benefit adjustment",
        "100% of us.f1040.l6b below FAGI threshold; else max(0, l18 - round(25% * min(l1, B)))",
        sch1_cite,
        &[
            "us.filing_status",
            "us.married.lived_apart_all_year",
            "us.spouse.lived_apart_all_year",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6a",
            "us.f1040.l6b",
            "us.f1040.l2a",
            "us.f1040.ws.ssbenefits.l1",
            "us.f1040.ws.ssbenefits.l7",
            "us.f1040.ws.ssbenefits.l9",
            "us.f1040.ws.ssbenefits.l18",
        ],
        move |ctx| {
            let fed_ss = ctx.get_money("us.f1040.l6b").non_negative();
            if fed_ss.is_zero() {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let fagi = fed_agi(ctx);
            let threshold = *ss_params.full_exempt_below_fagi.get(status);
            if fagi < threshold {
                return fed_ss.round_dollars();
            }
            let line_a = if !ctx.get("us.f1040.ws.ssbenefits.l1").is_absent() {
                ctx.get_money("us.f1040.ws.ssbenefits.l1").non_negative()
            } else {
                ctx.get_money("us.f1040.l6a").non_negative()
            };
            let lived_apart = ctx.get_bool("us.married.lived_apart_all_year")
                || ctx.get_bool("us.spouse.lived_apart_all_year");
            let mfs_with_spouse = status == FilingStatus::Mfs && !lived_apart;
            let combined = Money::from_cents(line_a.cents() / 2)
                + (fagi - fed_ss).non_negative()
                + ctx.get_money("us.f1040.l2a").non_negative();
            let line_b = if mfs_with_spouse {
                if !ctx.get("us.f1040.ws.ssbenefits.l7").is_absent() {
                    ctx.get_money("us.f1040.ws.ssbenefits.l7").non_negative()
                } else {
                    combined
                }
            } else if !ctx.get("us.f1040.ws.ssbenefits.l9").is_absent() {
                ctx.get_money("us.f1040.ws.ssbenefits.l9").non_negative()
            } else {
                let base = if status.is_joint() {
                    Money::from_dollars(32_000)
                } else {
                    Money::from_dollars(25_000)
                };
                (combined - base).non_negative()
            };
            let ct_taxable = line_a
                .min(line_b)
                .mul_rate(ss_params.taxable_cap_rate)
                .round_dollars();
            let fed_ws = if !ctx.get("us.f1040.ws.ssbenefits.l18").is_absent() {
                ctx.get_money("us.f1040.ws.ssbenefits.l18").non_negative()
            } else {
                fed_ss
            };
            (fed_ws - ct_taxable)
                .non_negative()
                .min(fed_ss)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l42",
        "Refunds of state and local income taxes",
        "us.sch1.l1",
        C_SCH1,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ct.sch1.l43",
        "Tier 1 and Tier 2 railroad retirement benefits",
        "ct.sch1.l43.input",
        C_SCH1,
        &["ct.sch1.l43.input"],
        |ctx| {
            ctx.get_money("ct.sch1.l43.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l44",
        "Military retirement pay",
        "min(ct.sch1.l44.input, us.f1040.l5b)",
        C_SCH1,
        &["ct.sch1.l44.input", "us.f1040.l5b"],
        |ctx| {
            ctx.get_money("ct.sch1.l44.input")
                .non_negative()
                .min(ctx.get_money("us.f1040.l5b").non_negative())
                .round_dollars()
        },
    )?;

    let pen_45 = p.pension_and_annuity.clone();
    money_node(
        g,
        "ct.sch1.l45",
        "50% Connecticut Teachers' Retirement System income",
        "50% of CT Teachers' pension when l48b phaseout factor <= 50%; $0 when l48b provides >= 50%",
        pen_cite.clone(),
        &[
            "us.filing_status",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l5b",
            "ct.sch1.l45.input",
        ],
        move |ctx| {
            let teachers = ctx
                .get_money("ct.sch1.l45.input")
                .non_negative()
                .min(ctx.get_money("us.f1040.l5b").non_negative());
            if teachers.is_zero() {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let fagi = fed_agi(ctx);
            let factor = eval_pension_phaseout_rate(Params::load(), status, fagi);
            if factor > pen_45.teachers_retirement_rate {
                Money::ZERO
            } else {
                teachers
                    .mul_rate(pen_45.teachers_retirement_rate)
                    .round_dollars()
            }
        },
    )?;

    for (line, label, input) in [
        (
            "l46",
            "Beneficiary share of CT fiduciary adjustment (subtraction)",
            "ct.sch1.l46.input",
        ),
        (
            "l47",
            "Gain on sale of CT state/local bonds",
            "ct.sch1.l47.input",
        ),
        (
            "l48a",
            "25% of prior-year Section 168(k) addback",
            "ct.sch1.l48a.input",
        ),
        (
            "l48c",
            "Chapter 420f/420h ordinary business expenses",
            "ct.sch1.l48c.input",
        ),
        (
            "l49",
            "Other subtractions from federal AGI",
            "ct.sch1.l49.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("ct.sch1.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_SCH1,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    let edu_48 = p.education_and_able.clone();
    money_node(
        g,
        "ct.sch1.l48",
        "CHET 529 college savings plan contributions",
        "min(ct.sch1.l48.input, $5,000/$10,000)",
        edu_cite.clone(),
        &["us.filing_status", "ct.sch1.l48.input"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let limit = *edu_48.chet_limit.get(status);
            ctx.get_money("ct.sch1.l48.input")
                .non_negative()
                .min(limit)
                .round_dollars()
        },
    )?;

    let pen_48b = p.pension_and_annuity.clone();
    money_node(
        g,
        "ct.sch1.l48b",
        "Pension or annuity and non-Roth IRA income subtraction",
        "round((eligible_pension + round(100% * eligible_ira)) * phaseout_decimal)",
        pen_cite,
        &[
            "us.filing_status",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "ct.sch1.l43",
            "ct.sch1.l44",
            "ct.sch1.l45",
            "ct.sch1.l45.input",
            "ct.sch1.l48b.roth_ira_excluded",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let fagi = fed_agi(ctx);
            let factor = eval_pension_phaseout_rate(Params::load(), status, fagi);
            if factor == Rate::ZERO {
                return Money::ZERO;
            }
            let pension_5b = ctx.get_money("us.f1040.l5b").non_negative();
            let military = ctx.get_money("ct.sch1.l44").non_negative();
            let rrb = ctx.get_money("ct.sch1.l43").non_negative();
            let teachers_claimed_on_l45 = if ctx.get_money("ct.sch1.l45") > Money::ZERO {
                ctx.get_money("ct.sch1.l45.input").non_negative()
            } else {
                Money::ZERO
            };
            let eligible_pension = (pension_5b - military - rrb - teachers_claimed_on_l45)
                .non_negative()
                .mul_rate(pen_48b.pension_inclusion_rate);
            let roth_excl = ctx
                .get_money("ct.sch1.l48b.roth_ira_excluded")
                .non_negative();
            let eligible_ira = (ctx.get_money("us.f1040.l4b").non_negative() - roth_excl)
                .non_negative()
                .mul_rate(pen_48b.ira_inclusion_rate)
                .round_dollars();
            (eligible_pension + eligible_ira)
                .mul_rate(factor)
                .round_dollars()
        },
    )?;

    let edu_48d = p.education_and_able.clone();
    money_node(
        g,
        "ct.sch1.l48d",
        "Connecticut ABLE account contributions",
        "min(ct.sch1.l48d.input, $5,000/$10,000)",
        edu_cite,
        &["us.filing_status", "ct.sch1.l48d.input"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let limit = *edu_48d.able_limit.get(status);
            ctx.get_money("ct.sch1.l48d.input")
                .non_negative()
                .min(limit)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch1.l50",
        "Total subtractions from federal AGI",
        "sum(ct.sch1.l39..l49)",
        C_SCH1,
        &[
            "ct.sch1.l39",
            "ct.sch1.l40",
            "ct.sch1.l41",
            "ct.sch1.l42",
            "ct.sch1.l43",
            "ct.sch1.l44",
            "ct.sch1.l45",
            "ct.sch1.l46",
            "ct.sch1.l47",
            "ct.sch1.l48",
            "ct.sch1.l48a",
            "ct.sch1.l48b",
            "ct.sch1.l48c",
            "ct.sch1.l48d",
            "ct.sch1.l49",
        ],
        |ctx| {
            [
                "ct.sch1.l39",
                "ct.sch1.l40",
                "ct.sch1.l41",
                "ct.sch1.l42",
                "ct.sch1.l43",
                "ct.sch1.l44",
                "ct.sch1.l45",
                "ct.sch1.l46",
                "ct.sch1.l47",
                "ct.sch1.l48",
                "ct.sch1.l48a",
                "ct.sch1.l48b",
                "ct.sch1.l48c",
                "ct.sch1.l48d",
                "ct.sch1.l49",
            ]
            .iter()
            .map(|id| ctx.get_money(id))
            .sum()
        },
    )
}

fn register_ct_tcs(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let tcs_a_cite = p.personal_exemption.source.clone();
    let tcs_b_cite = p.tax_brackets.source.clone();
    let tcs_c_cite = p.two_percent_phaseout.source.clone();
    let tcs_d_cite = p.tax_recapture.source.clone();
    let tcs_e_cite = p.personal_tax_credit.source.clone();

    money_node(
        g,
        "ct.tcs.l1",
        "Connecticut adjusted gross income (TCS Line 1)",
        "ct.nrpy.l7 for PY/NR; ct.f1040.l5 for full-year",
        C_TCS,
        &["ct.residency", "ct.f1040.l5", "ct.nrpy.l7"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("ct.nrpy.l7")
            } else {
                ctx.get_money("ct.f1040.l5")
            }
        },
    )?;

    money_node(
        g,
        "ct.tcs.l2",
        "Personal exemption (Table A)",
        "Table A(us.filing_status, ct.tcs.l1)",
        tcs_a_cite,
        &["us.filing_status", "ct.tcs.l1"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_table_a_exemption(Params::load(), status, ctx.get_money("ct.tcs.l1"))
        },
    )?;

    money_node(
        g,
        "ct.tcs.l3",
        "Connecticut taxable income (TCS Line 3)",
        "max(0, ct.tcs.l1 - ct.tcs.l2)",
        C_TCS,
        &["ct.tcs.l1", "ct.tcs.l2"],
        |ctx| (ctx.get_money("ct.tcs.l1") - ctx.get_money("ct.tcs.l2")).non_negative(),
    )?;

    money_node(
        g,
        "ct.tcs.l4",
        "Initial tax calculation (Table B)",
        "round(eval_brackets(ct.tcs.l3, Table B[status]))",
        tcs_b_cite,
        &["us.filing_status", "ct.tcs.l3"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("ct.tcs.l3");
            eval_brackets(taxable, Params::load().tax_brackets.for_status(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.tcs.l5",
        "2% tax rate phase-out add-back (Table C)",
        "Table C(us.filing_status, ct.tcs.l1)",
        tcs_c_cite,
        &["us.filing_status", "ct.tcs.l1"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_table_c_phaseout(Params::load(), status, ctx.get_money("ct.tcs.l1"))
        },
    )?;

    money_node(
        g,
        "ct.tcs.l6",
        "Tax recapture (Table D)",
        "Table D(us.filing_status, ct.tcs.l1)",
        tcs_d_cite,
        &["us.filing_status", "ct.tcs.l1"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_table_d_recapture(Params::load(), status, ctx.get_money("ct.tcs.l1"))
        },
    )?;

    money_node(
        g,
        "ct.tcs.l7",
        "Subtotal tax before personal credit (TCS Line 7)",
        "ct.tcs.l4 + ct.tcs.l5 + ct.tcs.l6",
        C_TCS,
        &["ct.tcs.l4", "ct.tcs.l5", "ct.tcs.l6"],
        |ctx| ctx.get_money("ct.tcs.l4") + ctx.get_money("ct.tcs.l5") + ctx.get_money("ct.tcs.l6"),
    )?;

    node(
        g,
        "ct.tcs.l8",
        "Personal tax credit decimal (Table E)",
        "Table E(us.filing_status, ct.tcs.l1)",
        tcs_e_cite,
        &["us.filing_status", "ct.tcs.l1"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            Value::Rate(eval_table_e_credit_rate(
                Params::load(),
                status,
                ctx.get_money("ct.tcs.l1"),
            ))
        },
    )?;

    money_node(
        g,
        "ct.tcs.l9",
        "Personal tax credit amount (TCS Line 9)",
        "round(ct.tcs.l7 * ct.tcs.l8)",
        C_TCS,
        &["ct.tcs.l7", "ct.tcs.l8"],
        |ctx| {
            let rate = ctx.get_rate("ct.tcs.l8").unwrap_or(Rate::ZERO);
            ctx.get_money("ct.tcs.l7").mul_rate(rate).round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.tcs.l10",
        "Connecticut income tax (TCS Line 10)",
        "max(0, ct.tcs.l7 - ct.tcs.l9)",
        C_TCS,
        &["ct.tcs.l7", "ct.tcs.l9"],
        |ctx| (ctx.get_money("ct.tcs.l7") - ctx.get_money("ct.tcs.l9")).non_negative(),
    )
}

fn register_ct_sch3_and_eitc(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let ptc_cite = p.property_tax_credit.source.clone();
    let max_ptc = p.property_tax_credit.max_credit;
    let eitc_cite = p.eitc.source.clone();

    money_node(
        g,
        "ct.sch3.l60",
        "Primary residence property tax paid",
        "ct.sch3.l60.input",
        C_SCH3,
        &["ct.sch3.l60.input"],
        |ctx| {
            ctx.get_money("ct.sch3.l60.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch3.l61",
        "Motor vehicle 1 property tax paid",
        "ct.sch3.l61.input",
        C_SCH3,
        &["ct.sch3.l61.input"],
        |ctx| {
            ctx.get_money("ct.sch3.l61.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch3.l62",
        "Motor vehicle 2 property tax paid (MFJ/QSS only)",
        "ct.sch3.l62.input if mfj or qss, else $0",
        C_SCH3,
        &["us.filing_status", "ct.sch3.l62.input"],
        |ctx| {
            if FilingStatus::from_ctx(ctx).is_joint() {
                ctx.get_money("ct.sch3.l62.input")
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "ct.sch3.l63",
        "Total property tax paid",
        "ct.sch3.l60 + ct.sch3.l61 + ct.sch3.l62",
        C_SCH3,
        &["ct.sch3.l60", "ct.sch3.l61", "ct.sch3.l62"],
        |ctx| {
            ctx.get_money("ct.sch3.l60")
                + ctx.get_money("ct.sch3.l61")
                + ctx.get_money("ct.sch3.l62")
        },
    )?;

    money_node(
        g,
        "ct.sch3.l64",
        "Maximum property tax credit allowed",
        "$300 statutory cap",
        ptc_cite.clone(),
        &[],
        move |_| max_ptc,
    )?;

    money_node(
        g,
        "ct.sch3.l65",
        "Lesser of total property tax paid or $300",
        "min(ct.sch3.l63, ct.sch3.l64)",
        C_SCH3,
        &["ct.sch3.l63", "ct.sch3.l64"],
        |ctx| {
            ctx.get_money("ct.sch3.l63")
                .min(ctx.get_money("ct.sch3.l64"))
        },
    )?;

    node(
        g,
        "ct.sch3.l66",
        "Property tax credit phaseout decimal",
        "15% per $10,000 ($5,000 MFS) step above threshold, capped at 100%",
        ptc_cite.clone(),
        &["us.filing_status", "ct.f1040.l5"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            Value::Rate(eval_property_tax_reduction_rate(
                Params::load(),
                status,
                ctx.get_money("ct.f1040.l5"),
            ))
        },
    )?;

    money_node(
        g,
        "ct.sch3.l67",
        "Property tax credit phaseout reduction",
        "round(ct.sch3.l65 * ct.sch3.l66)",
        C_SCH3,
        &["ct.sch3.l65", "ct.sch3.l66"],
        |ctx| {
            let rate = ctx.get_rate("ct.sch3.l66").unwrap_or(Rate::ZERO);
            ctx.get_money("ct.sch3.l65").mul_rate(rate).round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.sch3.l68",
        "Property tax credit",
        "Full-year: min(ct.f1040.l10, max(0, ct.sch3.l65 - ct.sch3.l67)); PY/NR: $0",
        ptc_cite,
        &["ct.residency", "ct.f1040.l10", "ct.sch3.l65", "ct.sch3.l67"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let tax = ctx.get_money("ct.f1040.l10").non_negative();
            if tax.is_zero() {
                return Money::ZERO;
            }
            let credit =
                (ctx.get_money("ct.sch3.l65") - ctx.get_money("ct.sch3.l67")).non_negative();
            credit.min(tax)
        },
    )?;

    let eitc_cfg = p.eitc.clone();
    money_node(
        g,
        "ct.cteitc.l8",
        "Allowed federal Earned Income Credit",
        "us.f1040.l27a when investment income <= $12,200",
        eitc_cite.clone(),
        &["us.f1040.l27a", "us.eic.investment_income"],
        move |ctx| {
            let fed_eic = ctx
                .get_money("us.f1040.l27a")
                .non_negative()
                .round_dollars();
            if fed_eic.is_zero()
                || ctx.get_money("us.eic.investment_income") > eitc_cfg.investment_income_limit
            {
                Money::ZERO
            } else {
                fed_eic
            }
        },
    )?;

    let eitc_rate = p.eitc.rate;
    money_node(
        g,
        "ct.cteitc.l10",
        "40% of Federal EIC",
        "round(ct.cteitc.l8 * 40%)",
        eitc_cite.clone(),
        &["ct.cteitc.l8"],
        move |ctx| {
            ctx.get_money("ct.cteitc.l8")
                .mul_rate(eitc_rate)
                .round_dollars()
        },
    )?;

    let eitc_bonus = p.eitc.qualifying_child_bonus;
    money_node(
        g,
        "ct.cteitc.l15a",
        "CT EITC qualifying child expansion bonus",
        "$250 if ct.cteitc.l8 > 0 and us.eic.qualifying_children >= 1, else $0",
        eitc_cite.clone(),
        &["ct.cteitc.l8", "us.eic.qualifying_children"],
        move |ctx| {
            if ctx.get_money("ct.cteitc.l8") > Money::ZERO
                && ctx.get_integer("us.eic.qualifying_children") >= 1
            {
                eitc_bonus
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "ct.cteitc.l16",
        "Total Connecticut Earned Income Tax Credit",
        "Full-year: ct.cteitc.l10 + ct.cteitc.l15a; PY/NR: $0",
        eitc_cite,
        &["ct.residency", "ct.cteitc.l10", "ct.cteitc.l15a"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                Money::ZERO
            } else {
                ctx.get_money("ct.cteitc.l10") + ctx.get_money("ct.cteitc.l15a")
            }
        },
    )
}

fn register_ct_nrpy(g: &mut Graph, _p: &Params) -> Result<(), GraphError> {
    let mut ctsi_deps = vec![
        "ct.residency",
        "ct.f1040.l5",
        "ct.ctsi.ct_wages",
        "ct.ctsi.ct_other_income",
        "us.f1040.l1z",
    ];
    ctsi_deps.extend_from_slice(STATE_W2_WAGES_DEPS);

    money_node(
        g,
        "ct.ctsi.l30",
        "Income from Connecticut sources (Schedule CT-SI Line 30)",
        "round_dollars(ct_wages + ct_other_income) for PY/NR; ct.f1040.l5 for full-year",
        C_CTSI,
        &ctsi_deps,
        |ctx| {
            let res = Residency::from_ctx(ctx);
            if !res.is_py_or_nr() {
                return ctx.get_money("ct.f1040.l5");
            }
            let ct_wages = if !ctx.get("ct.ctsi.ct_wages").is_absent() {
                ctx.get_money("ct.ctsi.ct_wages")
                    .non_negative()
                    .round_dollars()
            } else {
                match res {
                    Residency::FullYear => Money::ZERO,
                    Residency::Nonresident => {
                        sum_state_w2_wages(ctx, "CT").non_negative().round_dollars()
                    }
                    Residency::PartYear => {
                        if has_any_w2_state_code(ctx) {
                            sum_state_w2_wages(ctx, "CT").non_negative().round_dollars()
                        } else {
                            ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
                        }
                    }
                }
            };
            let ct_other = ctx.get_money("ct.ctsi.ct_other_income").round_dollars();
            (ct_wages + ct_other).round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.nrpy.l6",
        "Income from Connecticut sources",
        "ct.ctsi.l30",
        C_NRPY,
        &["ct.ctsi.l30"],
        |ctx| ctx.get_money("ct.ctsi.l30"),
    )?;

    money_node(
        g,
        "ct.nrpy.l7",
        "Tax computation AGI base",
        "PY/NR: max(0, max(ct.f1040.l5, ct.nrpy.l6)); FY: $0",
        C_NRPY,
        &["ct.residency", "ct.f1040.l5", "ct.nrpy.l6"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                Money::ZERO
            } else {
                ctx.get_money("ct.f1040.l5")
                    .max(ctx.get_money("ct.nrpy.l6"))
                    .non_negative()
            }
        },
    )?;

    money_node(
        g,
        "ct.nrpy.l8",
        "Full-year CT income tax on Line 7",
        "PY/NR: ct.tcs.l10 on ct.nrpy.l7 ($0 if <= Table A max exemption); FY: $0",
        C_NRPY,
        &[
            "ct.residency",
            "us.filing_status",
            "ct.nrpy.l7",
            "ct.tcs.l10",
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let max_ex = *Params::load().personal_exemption.max.get(status);
            if ctx.get_money("ct.nrpy.l7") <= max_ex {
                Money::ZERO
            } else {
                ctx.get_money("ct.tcs.l10")
            }
        },
    )?;

    node(
        g,
        "ct.nrpy.l9",
        "Connecticut apportionment decimal (4 decimals)",
        "PY/NR: 0.0000 if l6 <= 0, 1.0000 if l6 >= l5 (incl. l5 <= 0 < l6), else round_4(l6 / l5); FY: 1.0000",
        C_NRPY,
        &["ct.residency", "ct.nrpy.l6", "ct.f1040.l5"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Rate(Rate::ONE);
            }
            let l6 = ctx.get_money("ct.nrpy.l6");
            let l5 = ctx.get_money("ct.f1040.l5");
            let ratio = if l6 <= Money::ZERO {
                Rate::ZERO
            } else if l6 >= l5 {
                Rate::ONE
            } else {
                compute_apportionment_ratio(
                    l6,
                    l5,
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                )
            };
            Value::Rate(ratio)
        },
    )?;

    money_node(
        g,
        "ct.nrpy.l10",
        "Allocated Connecticut income tax",
        "round_dollars(ct.nrpy.l8 * ct.nrpy.l9) for PY/NR ($0 for FY)",
        C_NRPY,
        &["ct.residency", "ct.nrpy.l8", "ct.nrpy.l9"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("ct.nrpy.l9").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ct.nrpy.l8"), ratio, true)
        },
    )
}

fn register_ct_schedule2(g: &mut Graph, _p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ct.sch2.income_base",
        "Schedule 2 denominator (Line 51 res / Line 53 PY)",
        "Resident: max(0, ct.f1040.l5); PY: max(0, ct.ostc.residency_period_ct_agi) (default max(0, ct.nrpy.l6)); NR: $0",
        C_SCH2,
        &[
            "ct.residency",
            "ct.f1040.l5",
            "ct.nrpy.l6",
            "ct.ostc.residency_period_ct_agi",
        ],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => ctx.get_money("ct.f1040.l5").non_negative(),
            Residency::PartYear => py_residency_period_col_b(ctx),
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    money_node(
        g,
        "ct.sch2.qualifying_income",
        "Non-Connecticut qualifying income (Line 53 res / Line 55 PY)",
        "Eligible ct.ostc.qualifying_income (>= $0); $0 if not claimed, nonresident, foreign, or no-tax state",
        C_SCH2,
        &[
            "ct.residency",
            "ct.other_state_credit_claimed",
            "ct.ostc.other_state",
            "ct.ostc.is_foreign",
            "ct.ostc.qualifying_income",
        ],
        |ctx| {
            if !ctx.get_bool("ct.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("ct.ostc.qualifying_income")
                .non_negative()
                .round_dollars()
        },
    )?;

    node(
        g,
        "ct.sch2.ratio",
        "Jurisdiction allocation ratio (Line 54 res / Line 56 PY)",
        "clamp_unit(round_4(ct.sch2.qualifying_income / ct.sch2.income_base))",
        C_SCH2,
        &["ct.sch2.qualifying_income", "ct.sch2.income_base"],
        |ctx| {
            let ratio = compute_apportionment_ratio(
                ctx.get_money("ct.sch2.qualifying_income"),
                ctx.get_money("ct.sch2.income_base"),
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    )?;

    money_node(
        g,
        "ct.sch2.apportioned_tax",
        "CT tax base for Schedule 2 (Line 55 res / Line 57 PY)",
        "Resident: max(0, l6 - min(l6, max(0, sch3.l65 - sch3.l67))); PY: round_dollars(nrpy.l10 * clamp_unit(round_4(col_b / nrpy.l6)))",
        C_SCH2,
        &[
            "ct.residency",
            "ct.f1040.l6",
            "ct.sch3.l65",
            "ct.sch3.l67",
            "ct.nrpy.l10",
            "ct.nrpy.l6",
            "ct.ostc.residency_period_ct_agi",
        ],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => {
                // Uses tentative Property Tax Credit directly from l65 - l67 so Schedule 2
                // never creates a DAG cycle with ct.sch3.l68 -> ct.f1040.l10 -> ct.f1040.l7.
                let l6 = ctx.get_money("ct.f1040.l6").non_negative();
                let raw_ptc =
                    (ctx.get_money("ct.sch3.l65") - ctx.get_money("ct.sch3.l67")).non_negative();
                let tentative_ptc = l6.min(raw_ptc);
                (l6 - tentative_ptc).non_negative()
            }
            Residency::PartYear => {
                let col_b = py_residency_period_col_b(ctx);
                let l6_nrpy = ctx.get_money("ct.nrpy.l6");
                let ratio = compute_apportionment_ratio(
                    col_b,
                    l6_nrpy,
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                );
                prorate_by_ratio(ctx.get_money("ct.nrpy.l10"), ratio, true)
            }
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    money_node(
        g,
        "ct.sch2.limit",
        "Calculated CT tax limit (Line 56 res / Line 58 PY)",
        "round_dollars(ct.sch2.apportioned_tax * ct.sch2.ratio)",
        C_SCH2,
        &["ct.sch2.apportioned_tax", "ct.sch2.ratio"],
        |ctx| {
            let ratio = ctx.get_rate("ct.sch2.ratio").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ct.sch2.apportioned_tax"), ratio, true)
        },
    )?;

    money_node(
        g,
        "ct.sch2.allowable_credit",
        "Total Schedule 2 Credit (Line 59 res / Line 61 PY)",
        "min(ct.sch2.limit, max(0, ct.ostc.tax_paid)) for Resident & Part-Year; $0 with Error if ineligible",
        C_SCH2,
        &[
            "ct.residency",
            "ct.other_state_credit_claimed",
            "ct.ostc.other_state",
            "ct.ostc.is_foreign",
            "ct.ostc.tax_paid",
            "ct.sch2.limit",
        ],
        |ctx| {
            if !ctx.get_bool("ct.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.residency == Residency::Nonresident {
                ctx.emit_error(
                    "Connecticut Form CT-1040NR/PY Schedule 2 credit for income taxes paid to qualifying jurisdictions is not available to nonresidents",
                    vec![
                        "ct.other_state_credit_claimed".into(),
                        "ct.residency".into(),
                    ],
                    Some(C_SCH2.into()),
                );
                return Money::ZERO;
            }
            if elig.is_foreign || elig.territory_or_foreign_code {
                let mut ids = vec!["ct.other_state_credit_claimed".into()];
                if elig.is_foreign {
                    ids.push("ct.ostc.is_foreign".into());
                }
                if elig.territory_or_foreign_code {
                    ids.push("ct.ostc.other_state".into());
                }
                ctx.emit_error(
                    "Connecticut Schedule 2 applies only to income taxes paid to another U.S. state, D.C., or a political subdivision within a U.S. state; foreign countries, provinces, and non-state territories do not qualify",
                    ids,
                    Some(C_SCH2.into()),
                );
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "Connecticut Schedule 2 does not allow a credit for {} because it does not impose a qualifying individual income tax",
                        elig.other_state
                    ),
                    vec![
                        "ct.ostc.other_state".into(),
                        "ct.other_state_credit_claimed".into(),
                    ],
                    Some(C_SCH2.into()),
                );
            }
            if elig.is_blocked() {
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("ct.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            ctx.get_money("ct.sch2.limit").min(tax_paid)
        },
    )
}

fn register_ct_f1040_and_summary(g: &mut Graph, _p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ct.f1040.l1",
        "Federal adjusted gross income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_CT1040,
        &["us.f1040.l11b", "us.f1040.l11a"],
        fed_agi,
    )?;

    money_node(
        g,
        "ct.f1040.l2",
        "Additions to federal adjusted gross income",
        "ct.sch1.l38",
        C_CT1040,
        &["ct.sch1.l38"],
        |ctx| ctx.get_money("ct.sch1.l38"),
    )?;

    money_node(
        g,
        "ct.f1040.l3",
        "Total federal AGI plus additions",
        "ct.f1040.l1 + ct.f1040.l2",
        C_CT1040,
        &["ct.f1040.l1", "ct.f1040.l2"],
        |ctx| ctx.get_money("ct.f1040.l1") + ctx.get_money("ct.f1040.l2"),
    )?;

    money_node(
        g,
        "ct.f1040.l4",
        "Subtractions from federal adjusted gross income",
        "ct.sch1.l50",
        C_CT1040,
        &["ct.sch1.l50"],
        |ctx| ctx.get_money("ct.sch1.l50"),
    )?;

    money_node(
        g,
        "ct.f1040.l5",
        "Connecticut adjusted gross income",
        "ct.f1040.l3 - ct.f1040.l4",
        C_CT1040,
        &["ct.f1040.l3", "ct.f1040.l4"],
        |ctx| ctx.get_money("ct.f1040.l3") - ctx.get_money("ct.f1040.l4"),
    )?;

    money_node(
        g,
        "ct.f1040.l6",
        "Income tax",
        "Resident: ct.tcs.l10 ($0 if <= Table A max exemption); PY/NR: ct.nrpy.l10",
        C_CT1040,
        &[
            "ct.residency",
            "us.filing_status",
            "ct.f1040.l5",
            "ct.tcs.l10",
            "ct.nrpy.l10",
        ],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                return ctx.get_money("ct.nrpy.l10");
            }
            let status = FilingStatus::from_ctx(ctx);
            let max_ex = *Params::load().personal_exemption.max.get(status);
            if ctx.get_money("ct.f1040.l5") <= max_ex {
                Money::ZERO
            } else {
                ctx.get_money("ct.tcs.l10")
            }
        },
    )?;

    money_node(
        g,
        "ct.f1040.l7",
        "Credit for income taxes paid to qualifying jurisdictions",
        "ct.sch2.allowable_credit",
        C_SCH2,
        &["ct.sch2.allowable_credit"],
        |ctx| ctx.get_money("ct.sch2.allowable_credit"),
    )?;

    money_node(
        g,
        "ct.f1040.l8",
        "Income tax after other-state credit",
        "max(0, ct.f1040.l6 - ct.f1040.l7)",
        C_CT1040,
        &["ct.f1040.l6", "ct.f1040.l7"],
        |ctx| (ctx.get_money("ct.f1040.l6") - ctx.get_money("ct.f1040.l7")).non_negative(),
    )?;

    money_node(
        g,
        "ct.f1040.l9",
        "Connecticut alternative minimum tax",
        "$0 in Tier 1 (Form CT-6251 unsupported)",
        C_CT1040,
        &["ct.f1040.l9.input"],
        |ctx| {
            let _ = ctx.get_money("ct.f1040.l9.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "ct.f1040.l10",
        "Total income tax before property tax credit",
        "ct.f1040.l8 + ct.f1040.l9",
        C_CT1040,
        &["ct.f1040.l8", "ct.f1040.l9"],
        |ctx| ctx.get_money("ct.f1040.l8") + ctx.get_money("ct.f1040.l9"),
    )?;

    money_node(
        g,
        "ct.f1040.l11",
        "Credit for property taxes paid",
        "ct.sch3.l68",
        C_CT1040,
        &["ct.sch3.l68"],
        |ctx| ctx.get_money("ct.sch3.l68"),
    )?;

    money_node(
        g,
        "ct.f1040.l12",
        "Tax after property tax credit",
        "max(0, ct.f1040.l10 - ct.f1040.l11)",
        C_CT1040,
        &["ct.f1040.l10", "ct.f1040.l11"],
        |ctx| (ctx.get_money("ct.f1040.l10") - ctx.get_money("ct.f1040.l11")).non_negative(),
    )?;

    money_node(
        g,
        "ct.f1040.l13",
        "Schedule CT-IT Credit",
        "$0 in Tier 1 (unsupported if supplied > 0)",
        C_CT1040,
        &["ct.f1040.l13.input"],
        |ctx| {
            let _ = ctx.get_money("ct.f1040.l13.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "ct.f1040.l14",
        "Connecticut income tax",
        "max(0, ct.f1040.l12 - ct.f1040.l13)",
        C_CT1040,
        &["ct.f1040.l12", "ct.f1040.l13"],
        |ctx| (ctx.get_money("ct.f1040.l12") - ctx.get_money("ct.f1040.l13")).non_negative(),
    )?;

    money_node(
        g,
        "ct.f1040.l15",
        "Individual use tax",
        "ct.use_tax.amount",
        C_CT1040,
        &["ct.use_tax.amount"],
        |ctx| {
            ctx.get_money("ct.use_tax.amount")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.f1040.l16",
        "Total Connecticut income and use tax",
        "ct.f1040.l14 + ct.f1040.l15",
        C_CT1040,
        &["ct.f1040.l14", "ct.f1040.l15"],
        |ctx| ctx.get_money("ct.f1040.l14") + ctx.get_money("ct.f1040.l15"),
    )?;

    money_node(
        g,
        "ct.f1040.l17",
        "Total tax carried forward from Line 16",
        "ct.f1040.l16",
        C_PAYMENTS,
        &["ct.f1040.l16"],
        |ctx| ctx.get_money("ct.f1040.l16"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "ct.f1040.l18",
        "Connecticut income tax withheld",
        "sum_state_w2_withholding(CT) + sum_state_1099_withholding(CT)",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "CT") + sum_state_1099_withholding(ctx, "CT"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.f1040.l19",
        "2026 Connecticut estimated tax payments",
        "ct.estimated_payments",
        C_PAYMENTS,
        &["ct.estimated_payments"],
        |ctx| {
            ctx.get_money("ct.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.f1040.l20",
        "Payments made with Form CT-1040 EXT",
        "ct.extension_payment",
        C_PAYMENTS,
        &["ct.extension_payment"],
        |ctx| {
            ctx.get_money("ct.extension_payment")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ct.f1040.l20a",
        "Connecticut Earned Income Tax Credit",
        "ct.cteitc.l16",
        C_PAYMENTS,
        &["ct.cteitc.l16"],
        |ctx| ctx.get_money("ct.cteitc.l16"),
    )?;

    for (line, label, input) in [
        (
            "l20b",
            "Claim of Right credit (Form CT-1040 CRC)",
            "ct.f1040.l20b.input",
        ),
        (
            "l20c",
            "Pass-Through Entity Tax Credit (Schedule CT-PE)",
            "ct.f1040.l20c.input",
        ),
        (
            "l20d",
            "Historic Home Rehabilitation Credit",
            "ct.f1040.l20d.input",
        ),
        (
            "l20e",
            "Licensed Family Child Care Home $500 Credit",
            "ct.f1040.l20e.input",
        ),
        ("l20f", "CT Child Tax Credit", "ct.f1040.l20f.input"),
        ("l20g", "Other Refundable Credits", "ct.f1040.l20g.input"),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("ct.f1040.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_PAYMENTS,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "ct.f1040.l21",
        "Total payments and refundable credits",
        "l18 + l19 + l20 + l20a + l20b + l20c + l20d + l20e + l20f + l20g",
        C_PAYMENTS,
        &[
            "ct.f1040.l18",
            "ct.f1040.l19",
            "ct.f1040.l20",
            "ct.f1040.l20a",
            "ct.f1040.l20b",
            "ct.f1040.l20c",
            "ct.f1040.l20d",
            "ct.f1040.l20e",
            "ct.f1040.l20f",
            "ct.f1040.l20g",
        ],
        |ctx| {
            ctx.get_money("ct.f1040.l18")
                + ctx.get_money("ct.f1040.l19")
                + ctx.get_money("ct.f1040.l20")
                + ctx.get_money("ct.f1040.l20a")
                + ctx.get_money("ct.f1040.l20b")
                + ctx.get_money("ct.f1040.l20c")
                + ctx.get_money("ct.f1040.l20d")
                + ctx.get_money("ct.f1040.l20e")
                + ctx.get_money("ct.f1040.l20f")
                + ctx.get_money("ct.f1040.l20g")
        },
    )?;

    money_node(
        g,
        "ct.f1040.l22",
        "Overpayment",
        "max(0, ct.f1040.l21 - ct.f1040.l17)",
        C_PAYMENTS,
        &["ct.f1040.l21", "ct.f1040.l17"],
        |ctx| (ctx.get_money("ct.f1040.l21") - ctx.get_money("ct.f1040.l17")).non_negative(),
    )?;

    money_node(
        g,
        "ct.f1040.l23",
        "Overpayment applied to 2027 estimated tax",
        "min(ct.f1040.l22, max(0, ct.refund.apply_to_estimated_tax))",
        C_PAYMENTS,
        &["ct.f1040.l22", "ct.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ct.refund.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("ct.f1040.l22"))
        },
    )?;

    money_node(
        g,
        "ct.f1040.l24",
        "CHET 529 refund contribution",
        "$0 in Tier 1 (unsupported if supplied > 0)",
        C_PAYMENTS,
        &["ct.f1040.l24.input"],
        |ctx| {
            let _ = ctx.get_money("ct.f1040.l24.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "ct.f1040.l24a",
        "Schedule 5 designated charity contributions",
        "min(l22 - l23 - l24, sum(ct.donations.*))",
        C_PAYMENTS,
        &[
            "ct.f1040.l22",
            "ct.f1040.l23",
            "ct.f1040.l24",
            "ct.donations.*",
        ],
        |ctx| {
            let avail = (ctx.get_money("ct.f1040.l22")
                - ctx.get_money("ct.f1040.l23")
                - ctx.get_money("ct.f1040.l24"))
            .non_negative();
            ctx.sum_money("ct.donations.*")
                .non_negative()
                .round_dollars()
                .min(avail)
        },
    )?;

    money_node(
        g,
        "ct.f1040.l25",
        "Connecticut refund",
        "max(0, ct.f1040.l22 - ct.f1040.l23 - ct.f1040.l24 - ct.f1040.l24a)",
        C_PAYMENTS,
        &[
            "ct.f1040.l22",
            "ct.f1040.l23",
            "ct.f1040.l24",
            "ct.f1040.l24a",
        ],
        |ctx| {
            (ctx.get_money("ct.f1040.l22")
                - ctx.get_money("ct.f1040.l23")
                - ctx.get_money("ct.f1040.l24")
                - ctx.get_money("ct.f1040.l24a"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "ct.f1040.l26",
        "Tax due",
        "max(0, ct.f1040.l17 - ct.f1040.l21)",
        C_PAYMENTS,
        &["ct.f1040.l17", "ct.f1040.l21"],
        |ctx| (ctx.get_money("ct.f1040.l17") - ctx.get_money("ct.f1040.l21")).non_negative(),
    )?;

    for (line, label, input) in [
        (
            "l27",
            "Penalty for late filing or late payment",
            "ct.f1040.l27.input",
        ),
        ("l28", "Interest for late payment", "ct.f1040.l28.input"),
        (
            "l29",
            "Interest on underpayment of estimated tax (Form CT-2210)",
            "ct.f1040.l29.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("ct.f1040.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_PAYMENTS,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "ct.f1040.l30",
        "Total amount due",
        "ct.f1040.l26 + ct.f1040.l27 + ct.f1040.l28 + ct.f1040.l29",
        C_PAYMENTS,
        &[
            "ct.f1040.l26",
            "ct.f1040.l27",
            "ct.f1040.l28",
            "ct.f1040.l29",
        ],
        |ctx| {
            ctx.get_money("ct.f1040.l26")
                + ctx.get_money("ct.f1040.l27")
                + ctx.get_money("ct.f1040.l28")
                + ctx.get_money("ct.f1040.l29")
        },
    )?;

    money_node(
        g,
        "ct.summary.agi",
        "Connecticut adjusted gross income",
        "ct.f1040.l5",
        C_CT1040,
        &["ct.f1040.l5"],
        |ctx| ctx.get_money("ct.f1040.l5"),
    )?;

    money_node(
        g,
        "ct.summary.total_tax",
        "Connecticut total tax",
        "ct.f1040.l16",
        C_CT1040,
        &["ct.f1040.l16"],
        |ctx| ctx.get_money("ct.f1040.l16"),
    )?;

    money_node(
        g,
        "ct.summary.refund_or_owed",
        "Connecticut refund or amount owed",
        "ct.f1040.l21 - ct.f1040.l17",
        C_PAYMENTS,
        &["ct.f1040.l21", "ct.f1040.l17"],
        |ctx| ctx.get_money("ct.f1040.l21") - ctx.get_money("ct.f1040.l17"),
    )
}

fn register_ct_scope(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<&str> = vec![
        "ct.residency",
        "ct.nr.mixed_spousal_residency",
        "ct.unsupported.*",
        "us.f6251.l11",
        "ct.sch1.l33.input",
        "ct.sch1.l34.input",
        "ct.sch1.l35.input",
        "ct.sch1.l36.input",
        "ct.sch1.l36a.input",
        "ct.sch1.l37.input",
        "ct.sch1.l46.input",
        "ct.sch1.l47.input",
        "ct.sch1.l48a.input",
        "ct.sch1.l48c.input",
        "ct.sch1.l49.input",
        "ct.f1040.l9.input",
        "ct.f1040.l13.input",
        "ct.f1040.l20b.input",
        "ct.f1040.l20c.input",
        "ct.f1040.l20d.input",
        "ct.f1040.l20e.input",
        "ct.f1040.l20f.input",
        "ct.f1040.l20g.input",
        "ct.f1040.l24.input",
        "ct.f1040.l27.input",
        "ct.f1040.l28.input",
        "ct.f1040.l29.input",
    ];
    deps.extend(STATE_W2_WITHHOLDING_DEPS);
    deps.extend(STATE_1099_WITHHOLDING_DEPS);

    node(
        g,
        "ct.scope",
        "Connecticut Tier 2 scope gate",
        "Validates residency values, mixed spousal residency, CT AMT, complex credits/modifications, and ct.unsupported.* flags",
        C_CT1040,
        &deps,
        |ctx| {
            let mut in_scope = true;
            let mut emitted: BTreeSet<String> = BTreeSet::new();

            if let Some(res) = ctx.get_str("ct.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                in_scope = false;
                emitted.insert("ct.residency".into());
                ctx.emit_unsupported(
                    "Unrecognized Connecticut residency status (expected full_year_resident, part_year_resident, or nonresident)",
                    vec!["ct.residency".into()],
                    Some(C_NRPY.into()),
                );
            }

            if ctx.get_bool("ct.nr.mixed_spousal_residency") {
                in_scope = false;
                emitted.insert("ct.nr.mixed_spousal_residency".into());
                ctx.emit_unsupported(
                    "Connecticut Form CT-1040NR/PY joint return with mixed spousal residency not electing full-year resident status is outside Tier 2 scope",
                    vec!["ct.nr.mixed_spousal_residency".into()],
                    Some(C_NRPY.into()),
                );
            }

            if ctx.get_money("us.f6251.l11") > Money::ZERO
                || ctx.get_money("ct.f1040.l9.input") > Money::ZERO
            {
                in_scope = false;
                emitted.insert("ct.f1040.l9".into());
                ctx.emit_unsupported(
                    "Connecticut Alternative Minimum Tax (Form CT-6251, Line 9) is outside Tier 1 scope",
                    vec!["ct.f1040.l9".into()],
                    Some("ctdrs.ct6251.2026; ctdrs.i1040.2026 p.2 Line 9".into()),
                );
            }

            for (fact, diag_id, msg) in [
                (
                    "ct.f1040.l13.input",
                    "ct.f1040.l13",
                    "Schedule CT-IT Credit (Line 13) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20b.input",
                    "ct.f1040.l20b",
                    "Claim of Right Credit (Form CT-1040 CRC, Line 20b) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20c.input",
                    "ct.f1040.l20c",
                    "Pass-Through Entity Tax Credit (Schedule CT-PE, Line 20c) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20d.input",
                    "ct.f1040.l20d",
                    "Historic Home Rehabilitation Credit (Line 20d) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20e.input",
                    "ct.f1040.l20e",
                    "Licensed Family Child Care Home $500 Credit (Line 20e) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20f.input",
                    "ct.f1040.l20f",
                    "CT Child Tax Credit (Line 20f) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l20g.input",
                    "ct.f1040.l20g",
                    "Other Refundable Credits (Line 20g) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l24.input",
                    "ct.f1040.l24",
                    "CHET refund contribution (Line 24) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l27.input",
                    "ct.f1040.l27",
                    "Late filing or late payment penalty (Line 27) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l28.input",
                    "ct.f1040.l28",
                    "Late payment interest (Line 28) is outside Tier 1 scope",
                ),
                (
                    "ct.f1040.l29.input",
                    "ct.f1040.l29",
                    "Form CT-2210 underpayment interest (Line 29) is outside Tier 1 scope",
                ),
            ] {
                if ctx.get_money(fact) > Money::ZERO {
                    in_scope = false;
                    emitted.insert(diag_id.into());
                    ctx.emit_unsupported(msg, vec![diag_id.into()], Some(C_CT1040.into()));
                }
            }

            for input in [
                "ct.sch1.l33.input",
                "ct.sch1.l34.input",
                "ct.sch1.l35.input",
                "ct.sch1.l36.input",
                "ct.sch1.l36a.input",
                "ct.sch1.l37.input",
                "ct.sch1.l46.input",
                "ct.sch1.l47.input",
                "ct.sch1.l48a.input",
                "ct.sch1.l48c.input",
                "ct.sch1.l49.input",
            ] {
                if ctx.get_money(input) > Money::ZERO {
                    in_scope = false;
                    emitted.insert(input.into());
                    ctx.emit_unsupported(
                        format!(
                            "Schedule 1 complex modification ({input}) is outside Tier 1 scope"
                        ),
                        vec![input.into()],
                        Some(C_SCH1.into()),
                    );
                }
            }

            if has_missing_state_withholding(ctx) {
                in_scope = false;
                emitted.insert("ct.f1040.l18".into());
                ctx.emit_unsupported(
                    "Non-zero state income tax withholding on a W-2/1099/W-2G with missing state code is outside Tier 1 scope",
                    vec!["ct.f1040.l18".into()],
                    Some(C_PAYMENTS.into()),
                );
            }

            for (key, val) in ctx.query("ct.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    if emitted.insert(key.to_string()) {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Connecticut Tier 1 scope"),
                            vec![key.to_string()],
                            Some(C_CT1040.into()),
                        );
                    }
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Connecticut TY2026 [`StateModule`] (`Form CT-1040`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Connecticut2026;

impl StateModule for Connecticut2026 {
    fn state_code(&self) -> &str {
        "ct"
    }

    fn display_name(&self) -> &str {
        "Connecticut"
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
        Some("ct.f1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ct.f1040",
                "Form CT-1040 — Connecticut Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ct.nrpy",
                "Form CT-1040NR/PY — Connecticut Nonresident and Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ct.ctsi",
                "Schedule CT-SI — Nonresident or Part-Year Resident Schedule of Income from Connecticut Sources",
            ),
            StateFormMeta::new(
                "ct.sch1",
                "Form CT-1040 Schedule 1 — Modifications to Federal Adjusted Gross Income",
            ),
            StateFormMeta::new(
                "ct.sch2",
                "Schedule 2 — Credit for Income Taxes Paid to Qualifying Jurisdictions",
            ),
            StateFormMeta::new(
                "ct.sch3",
                "Form CT-1040 Schedule 3 — Property Taxes Paid Credit",
            ),
            StateFormMeta::new("ct.tcs", "Form CT-1040 TCS — Tax Calculation Schedule"),
            StateFormMeta::new(
                "ct.cteitc",
                "Schedule CT-EITC — Connecticut Earned Income Tax Credit",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ct.summary.total_tax".into()),
            refund_or_owed_line: Some("ct.summary.refund_or_owed".into()),
            agi_line: Some("ct.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 CT-1040 template verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ct.f1040.l26")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Department of Revenue Services".into(),
                "State of Connecticut".into(),
                "PO Box 2977".into(),
                "Hartford, CT 06104-2977".into(),
            ]
        } else {
            vec![
                "Department of Revenue Services".into(),
                "State of Connecticut".into(),
                "PO Box 2976".into(),
                "Hartford, CT 06104-2976".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form CT-1040 PDF export is disabled pending 2026 CT DRS template verification.".into(),
            "Attach copies of W-2, 1099, and W-2G statements showing Connecticut tax withheld.".into(),
            "Keep federal Form 1040 and schedules for your records.".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check payable to \"Commissioner of Revenue Services\" with \"2026 Form CT-1040\" and your SSN.".into(),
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
            register_ct_schedule1(g, p)?;
            register_ct_tcs(g, p)?;
            register_ct_nrpy(g, p)?;
            register_ct_sch3_and_eitc(g, p)?;
            register_ct_schedule2(g, p)?;
            register_ct_f1040_and_summary(g, p)?;
            register_ct_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ct", "Connecticut", C_CT1040, false);
        register_tier2_ostc_interview(registry, "ct", "Connecticut", C_SCH2);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ct.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ct.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_py_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ct.residency").as_str() == Some("part_year_resident") && is_ostc_claimed(g)
        }

        registry.register_question(
            QuestionDef::new(
                "ct.nr.mixed_spousal_residency",
                QuestionKind::Bool,
                "ct",
                "Filing jointly with differing Connecticut residency periods or statuses",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing Married Filing Jointly where spouses have differing Connecticut residency statuses/periods and are not electing full-year joint resident treatment.")
            .with_condition(is_pynr_mfj)
            .with_citation(C_NRPY),
        );

        registry.register_question(
            QuestionDef::new(
                "ct.ctsi.ct_wages",
                QuestionKind::Money,
                "ct",
                "Connecticut-sourced wages (Schedule CT-SI Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Connecticut-sourced W-2 wages; defaults to CT W-2 wages (or federal Line 1z for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(C_CTSI),
        );

        registry.register_question(
            QuestionDef::new(
                "ct.ctsi.ct_other_income",
                QuestionKind::Money,
                "ct",
                "Connecticut-sourced non-wage income net of adjustments (Schedule CT-SI Lines 2-30)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed Connecticut-sourced interest, dividends, capital gains, business/rental income, and Schedule 1 modifications net of CT-sourced federal adjustments.")
            .with_condition(is_pynr)
            .with_citation(C_CTSI),
        );

        registry.register_question(
            QuestionDef::new(
                "ct.ostc.is_foreign",
                QuestionKind::Bool,
                "ct",
                "Tax was paid to a foreign country, province, or non-state territory",
            )
            .with_topic("state_credits")
            .with_help("Connecticut Schedule 2 allows taxes paid to other U.S. states, D.C., and political subdivisions within U.S. states, but excludes foreign countries/provinces and non-state territories.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH2),
        );

        registry.register_question(
            QuestionDef::new(
                "ct.ostc.residency_period_ct_agi",
                QuestionKind::Money,
                "ct",
                "Connecticut AGI earned during your residency period (Part-Year Schedule 2 Line 53)",
            )
            .with_topic("state_credits")
            .with_help("Part-Year Residents only: portion of Schedule CT-SI Line 30 earned during your Connecticut residency period (defaults to Schedule CT-SI Line 30 if unset).")
            .with_condition(is_py_ostc_claimed)
            .with_citation(C_SCH2),
        );

        for (fact, kind, label, help, cite) in [
            (
                "ct.sch1.l31.input",
                QuestionKind::Money,
                "Non-Connecticut state and local bond interest",
                "Federally tax-exempt interest from bonds issued by states or localities outside Connecticut (Schedule 1 Line 31).",
                C_SCH1,
            ),
            (
                "ct.sch1.l32.input",
                QuestionKind::Money,
                "Non-Connecticut municipal mutual fund dividends",
                "Exempt-interest dividends from non-Connecticut state/municipal obligations (Schedule 1 Line 32).",
                C_SCH1,
            ),
            (
                "ct.sch1.l39.excluded",
                QuestionKind::Money,
                "Non-exempt portion of U.S. obligation interest",
                "Portion of 1099-INT Box 3 not exempt from CT tax (e.g., FNMA/GNMA/FHLMC; Schedule 1 Line 39).",
                C_SCH1,
            ),
            (
                "ct.sch1.l40.input",
                QuestionKind::Money,
                "Exempt U.S. government mutual fund dividends",
                "Dividends from qualifying mutual funds with >= 50% U.S. government obligations (Schedule 1 Line 40).",
                C_SCH1,
            ),
            (
                "ct.sch1.l43.input",
                QuestionKind::Money,
                "Railroad retirement benefits in federal AGI",
                "Tier 1 and Tier 2 railroad retirement benefits included in federal AGI not already subtracted on Line 41 (Schedule 1 Line 43).",
                C_SCH1,
            ),
            (
                "ct.sch1.l44.input",
                QuestionKind::Money,
                "Qualifying military retirement pay",
                "100% exempt U.S. military retirement pay included on Form 1040 Line 5b (Schedule 1 Line 44).",
                C_SCH1,
            ),
            (
                "ct.sch1.l45.input",
                QuestionKind::Money,
                "Connecticut Teachers' Retirement System income",
                "Qualifying CT Teachers' Retirement System income included on Form 1040 Line 5b (Schedule 1 Line 45).",
                C_SCH1,
            ),
            (
                "ct.sch1.l48.input",
                QuestionKind::Money,
                "CHET 529 college savings contributions",
                "Current-year CHET contributions plus unused 5-year carryforward (capped at $5,000 / $10,000 MFJ; Schedule 1 Line 48).",
                C_SCH1,
            ),
            (
                "ct.sch1.l48b.roth_ira_excluded",
                QuestionKind::Money,
                "Taxable Roth IRA portion included on Form 1040 Line 4b",
                "Taxable Roth IRA distributions excluded from the 75% non-Roth IRA subtraction on Schedule 1 Line 48b.",
                C_SCH1,
            ),
            (
                "ct.sch1.l48d.input",
                QuestionKind::Money,
                "Connecticut ABLE account contributions",
                "Current-year CT ABLE contributions (capped at $5,000 / $10,000 MFJ; Schedule 1 Line 48d).",
                C_SCH1,
            ),
            (
                "ct.sch3.l60.input",
                QuestionKind::Money,
                "2026 Connecticut primary residence property tax paid",
                "Qualifying property tax paid in 2026 on your Connecticut primary residence (Schedule 3 Line 60).",
                C_SCH3,
            ),
            (
                "ct.sch3.l61.input",
                QuestionKind::Money,
                "2026 Connecticut motor vehicle 1 property tax paid",
                "Qualifying property tax paid in 2026 on your first Connecticut motor vehicle (Schedule 3 Line 61).",
                C_SCH3,
            ),
            (
                "ct.sch3.l62.input",
                QuestionKind::Money,
                "2026 Connecticut motor vehicle 2 property tax paid",
                "Qualifying property tax paid in 2026 on a second Connecticut motor vehicle (MFJ/QSS only; Schedule 3 Line 62).",
                C_SCH3,
            ),
            (
                "ct.use_tax.amount",
                QuestionKind::Money,
                "Connecticut individual use tax due",
                "Individual use tax from Schedule 4 Line 69 ($0 if none; Form CT-1040 Line 15).",
                C_CT1040,
            ),
            (
                "ct.extension_payment",
                QuestionKind::Money,
                "Payment made with Form CT-1040 EXT",
                "Extension payment made with Form CT-1040 EXT (Line 20).",
                C_PAYMENTS,
            ),
            (
                "ct.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 CT estimated tax",
                "Portion of overpayment to credit toward 2026 Connecticut estimated tax (Line 23).",
                C_PAYMENTS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ct", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Connecticut TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Connecticut2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ct", module().as_ref());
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
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.personal_tax_credit.single.len(), 28);
        assert_eq!(p.property_tax_credit.max_credit, Money::from_dollars(300));
        assert_eq!(p.eitc.rate, Rate::percent("40").unwrap());
        assert_eq!(p.eitc.qualifying_child_bonus, Money::from_dollars(250));
        assert_eq!(p.eitc.investment_income_limit, Money::from_dollars(12_200));
        assert_eq!(
            p.pension_and_annuity.ira_inclusion_rate,
            Rate::percent("100").unwrap()
        );
        let bad = PARAMS_TOML.replace("max_credit", "credit_cap");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ct/ct-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_100pct_ira_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ct/ct-senior-100pct-ira-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ct/ct-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_recapture() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ct/ct-high-earner-recapture.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_new_credits_l20e_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ct/ct-new-credits-l20e-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["ct.f1040.l20e".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn tcs_tables_and_teachers_retirement_boundaries() {
        let p = Params::load();
        assert_eq!(
            eval_table_a_exemption(p, FilingStatus::Single, Money::from_dollars(30_000)),
            Money::from_dollars(15_000)
        );
        assert_eq!(
            eval_table_a_exemption(p, FilingStatus::Single, Money::from_dollars(30_001)),
            Money::from_dollars(14_000)
        );
        assert_eq!(
            eval_table_a_exemption(p, FilingStatus::Single, Money::from_dollars(44_000)),
            Money::from_dollars(1_000)
        );
        assert_eq!(
            eval_table_a_exemption(p, FilingStatus::Single, Money::from_dollars(44_001)),
            Money::ZERO
        );
        assert_eq!(
            eval_table_d_recapture(p, FilingStatus::Mfj, Money::from_dollars(1_080_001)),
            Money::from_dollars(6_800)
        );
        assert_eq!(
            eval_table_e_credit_rate(p, FilingStatus::Single, Money::from_dollars(60_000)),
            Rate::percent("10").unwrap()
        );
        assert_eq!(
            eval_table_e_credit_rate(p, FilingStatus::Single, Money::from_dollars(60_001)),
            Rate::percent("9").unwrap()
        );

        // Teachers' retirement at high FAGI (l48b phaseout = 0%) uses 50% on l45 without double-count
        let m = module();
        assert_eq!(m.form_required("ct.f1040", &Graph::new()), Some(false));
        assert!(m.export_cover(&Graph::new()).is_some());
        let (mut g, _) = crate::cached_fed_state_graph("ct", m.as_ref());
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g.set_value(
            "ct.sch1.l45.input",
            Value::Money(Money::from_dollars(40_000)),
        );
        g.set_value(
            "ct.sch1.l48.input",
            Value::Money(Money::from_dollars(12_000)),
        );
        g.set_value(
            "ct.sch1.l48d.input",
            Value::Money(Money::from_dollars(8_000)),
        );
        // CHET/ABLE capped at $5,000 each for Single
        assert_eq!(
            g.get_value("ct.sch1.l48").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            g.get_value("ct.sch1.l48d").as_money(),
            Some(Money::from_dollars(5_000))
        );
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ct_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn phase2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/ct/ct-nonresident-zero-ct.toml"),
            include_str!("../../../fixtures/states/2026/ct/ct-nonresident-mixed-w2.toml"),
            include_str!("../../../fixtures/states/2026/ct/ct-part-year-ostc-ny.toml"),
            include_str!("../../../fixtures/states/2026/ct/ct-resident-ostc-ny.toml"),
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
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for expected in [
            "ct.f1040",
            "ct.nrpy",
            "ct.ctsi",
            "ct.sch1",
            "ct.sch2",
            "ct.sch3",
            "ct.tcs",
            "ct.cteitc",
        ] {
            assert!(
                form_ids.contains(&expected.to_string()),
                "missing form {expected}"
            );
            assert_eq!(m.form_required(expected, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ct.residency",
            "ct.nr.mixed_spousal_residency",
            "ct.ctsi.ct_wages",
            "ct.ctsi.ct_other_income",
            "ct.other_state_credit_claimed",
            "ct.ostc.other_state",
            "ct.ostc.qualifying_income",
            "ct.ostc.tax_paid",
            "ct.ostc.is_foreign",
            "ct.ostc.residency_period_ct_agi",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_ct_graph();
        g.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ct.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ct"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ct.ctsi.ct_wages"));
        assert!(!fy_facts.contains(&"ct.ctsi.ct_other_income"));
        assert!(!fy_facts.contains(&"ct.nr.mixed_spousal_residency"));
        assert!(!fy_facts.contains(&"ct.ostc.is_foreign"));
        assert!(!fy_facts.contains(&"ct.ostc.residency_period_ct_agi"));

        g.set_value("ct.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("ct"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ct.ctsi.ct_wages"));
        assert!(nr_facts.contains(&"ct.ctsi.ct_other_income"));
        assert!(nr_facts.contains(&"ct.nr.mixed_spousal_residency"));
        assert!(!nr_facts.contains(&"ct.ostc.residency_period_ct_agi"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "ct.ctsi.ct_wages" | "ct.ctsi.ct_other_income" | "ct.nr.mixed_spousal_residency"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("ct.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        let py_ostc_page = reg.get_page(Some("ct"), &g).unwrap();
        let py_ostc_facts: Vec<&str> = py_ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(py_ostc_facts.contains(&"ct.ostc.is_foreign"));
        assert!(py_ostc_facts.contains(&"ct.ostc.residency_period_ct_agi"));
        for q in py_ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ct.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_and_rates() {
        // Worked Example 1: NR zero CT-source
        let mut g1 = setup_ct_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ct.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("ct.f1040.l5").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("ct.nrpy.l6").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ct.nrpy.l7").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("ct.nrpy.l8").as_money(), Some(d(4_975)));
        assert_eq!(g1.get_value("ct.nrpy.l9").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ct.nrpy.l10").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("ct.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Worked Example 2: NR $40k CT + $60k TX
        let mut g2 = setup_ct_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ct.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("CT".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(2_100)));
        g2.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        assert_eq!(g2.get_value("ct.nrpy.l6").as_money(), Some(d(40_000)));
        assert_eq!(g2.get_value("ct.nrpy.l7").as_money(), Some(d(100_000)));
        assert_eq!(g2.get_value("ct.nrpy.l8").as_money(), Some(d(4_975)));
        assert_eq!(
            g2.get_value("ct.nrpy.l9").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g2.get_value("ct.nrpy.l10").as_money(), Some(d(1_990)));
        assert_eq!(g2.get_value("ct.f1040.l6").as_money(), Some(d(1_990)));
        assert_eq!(
            g2.get_value("ct.summary.total_tax").as_money(),
            Some(d(1_990))
        );
        assert_eq!(
            g2.get_value("ct.summary.refund_or_owed").as_money(),
            Some(d(110))
        );

        // Worked Example 3: Part-Year $60k CT residency, $20k taxed by NY
        let mut g3 = setup_ct_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ct.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g3.set_value("ct.ctsi.ct_wages", Value::Money(d(60_000)));
        g3.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        g3.set_value("ct.ostc.other_state", Value::Text("NY".into()));
        g3.set_value("ct.ostc.qualifying_income", Value::Money(d(20_000)));
        g3.set_value("ct.ostc.tax_paid", Value::Money(d(1_000)));
        g3.set_value("ct.ostc.residency_period_ct_agi", Value::Money(d(60_000)));
        assert_eq!(
            g3.get_value("ct.nrpy.l9").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(g3.get_value("ct.nrpy.l10").as_money(), Some(d(2_985)));
        assert_eq!(
            g3.get_value("ct.sch2.ratio").as_rate(),
            Some(Rate::decimal("0.3333").unwrap())
        );
        assert_eq!(g3.get_value("ct.sch2.limit").as_money(), Some(d(995)));
        assert_eq!(g3.get_value("ct.f1040.l7").as_money(), Some(d(995)));
        assert_eq!(g3.get_value("ct.f1040.l8").as_money(), Some(d(1_990)));
        assert_eq!(
            g3.get_value("ct.summary.total_tax").as_money(),
            Some(d(1_990))
        );

        // Worked Example 4: Full-Year Resident Schedule 2 (NY $40k, $3k paid)
        let mut g4 = setup_ct_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g4.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ct.ostc.other_state", Value::Text("NY".into()));
        g4.set_value("ct.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ct.ostc.tax_paid", Value::Money(d(3_000)));
        assert_eq!(g4.get_value("ct.f1040.l5").as_money(), Some(d(100_000)));
        assert_eq!(g4.get_value("ct.f1040.l6").as_money(), Some(d(4_975)));
        assert_eq!(
            g4.get_value("ct.sch2.ratio").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g4.get_value("ct.sch2.limit").as_money(), Some(d(1_990)));
        assert_eq!(g4.get_value("ct.f1040.l7").as_money(), Some(d(1_990)));
        assert_eq!(g4.get_value("ct.f1040.l14").as_money(), Some(d(2_985)));
        assert_eq!(
            g4.get_value("ct.summary.total_tax").as_money(),
            Some(d(2_985))
        );
        assert_eq!(g4.get_value("ct.nrpy.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g4.get_value("ct.nrpy.l8").as_money(), Some(Money::ZERO));
        assert_eq!(g4.get_value("ct.nrpy.l9").as_rate(), Some(Rate::ONE));
        assert_eq!(g4.get_value("ct.nrpy.l10").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn nrpy_edge_cases_and_py_nr_credit_gates() {
        // 1. Negative CT AGI with positive CT-source income: Line 7 = l6, Line 9 = 1.0000
        let mut g = setup_ct_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ct.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(-10_000)));
        g.set_value("ct.ctsi.ct_wages", Value::Money(d(50_000)));
        assert_eq!(g.get_value("ct.f1040.l5").as_money(), Some(d(-10_000)));
        assert_eq!(g.get_value("ct.nrpy.l6").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("ct.nrpy.l7").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("ct.nrpy.l9").as_rate(), Some(Rate::ONE));
        assert_eq!(
            g.get_value("ct.nrpy.l10").as_money(),
            g.get_value("ct.nrpy.l8").as_money()
        );

        // 2. Negative CT-source income -> Line 9 = 0.0000, Line 10 = $0
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g.set_value("ct.ctsi.ct_wages", Value::Money(Money::ZERO));
        g.set_value("ct.ctsi.ct_other_income", Value::Money(d(-5_000)));
        assert_eq!(g.get_value("ct.nrpy.l6").as_money(), Some(d(-5_000)));
        assert_eq!(g.get_value("ct.nrpy.l7").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("ct.nrpy.l9").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ct.nrpy.l10").as_money(), Some(Money::ZERO));

        // 3. Part-year fallback to us.f1040.l1z when no W-2 state codes present, plus
        //    Line 57 apportionment when residency_period_ct_agi < ct.nrpy.l6
        let mut g_py = setup_ct_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("ct.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l1z", Value::Money(d(80_000)));
        g_py.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        // Property tax & federal EITC must be $0 for PY/NR
        g_py.set_value("ct.sch3.l60.input", Value::Money(d(2_000)));
        g_py.set_value("us.f1040.l27a", Value::Money(d(1_500)));
        assert_eq!(g_py.get_value("ct.nrpy.l6").as_money(), Some(d(80_000)));
        assert_eq!(
            g_py.get_value("ct.nrpy.l9").as_rate(),
            Some(Rate::decimal("0.8000").unwrap())
        );
        assert_eq!(g_py.get_value("ct.nrpy.l10").as_money(), Some(d(3_980)));
        assert_eq!(g_py.get_value("ct.sch3.l68").as_money(), Some(Money::ZERO));
        assert_eq!(g_py.get_value("ct.f1040.l11").as_money(), Some(Money::ZERO));
        assert_eq!(
            g_py.get_value("ct.cteitc.l16").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_py.get_value("ct.f1040.l20a").as_money(),
            Some(Money::ZERO)
        );

        // Residency-period AGI ($60k) < total CT-source ($80k): Line 57 = round($3,980 * 0.7500) = $2,985
        g_py.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        g_py.set_value("ct.ostc.other_state", Value::Text("NY".into()));
        g_py.set_value("ct.ostc.residency_period_ct_agi", Value::Money(d(60_000)));
        g_py.set_value("ct.ostc.qualifying_income", Value::Money(d(20_000)));
        g_py.set_value("ct.ostc.tax_paid", Value::Money(d(2_000)));
        assert_eq!(
            g_py.get_value("ct.sch2.apportioned_tax").as_money(),
            Some(d(2_985))
        );
        assert_eq!(
            g_py.get_value("ct.sch2.ratio").as_rate(),
            Some(Rate::decimal("0.3333").unwrap())
        );
        assert_eq!(g_py.get_value("ct.sch2.limit").as_money(), Some(d(995)));
        assert_eq!(g_py.get_value("ct.f1040.l7").as_money(), Some(d(995)));

        // 4. Resident Schedule 2 + Property Tax Credit (no DAG cycle, exact l6 - l68 match)
        let mut g_fy = setup_ct_graph();
        g_fy.set_value("us.filing_status", Value::Enum("single".into()));
        g_fy.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g_fy.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g_fy.set_value("ct.sch3.l61.input", Value::Money(d(450)));
        g_fy.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        g_fy.set_value("ct.ostc.other_state", Value::Text("MA".into()));
        g_fy.set_value("ct.ostc.qualifying_income", Value::Money(d(30_000)));
        g_fy.set_value("ct.ostc.tax_paid", Value::Money(d(1_500)));
        // l6 = $2,317, l68 = $210 -> sch2.apportioned_tax = $2,107, ratio = 0.5000, limit = $1,054
        assert_eq!(g_fy.get_value("ct.f1040.l6").as_money(), Some(d(2_317)));
        assert_eq!(g_fy.get_value("ct.sch3.l68").as_money(), Some(d(210)));
        assert_eq!(
            g_fy.get_value("ct.sch2.apportioned_tax").as_money(),
            Some(d(2_107))
        );
        assert_eq!(
            g_fy.get_value("ct.sch2.ratio").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        assert_eq!(g_fy.get_value("ct.sch2.limit").as_money(), Some(d(1_054)));
        assert_eq!(g_fy.get_value("ct.f1040.l7").as_money(), Some(d(1_054)));
        assert_eq!(g_fy.get_value("ct.f1040.l14").as_money(), Some(d(1_053)));
    }

    #[test]
    fn ostc_and_scope_guards_and_incremental_parity() {
        let mut g = setup_ct_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("ct.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ct.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ct.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ct.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming Schedule 2 emits Error + $0
        g.set_value("ct.residency", Value::Enum("nonresident".into()));
        assert_eq!(
            g.get_value("ct.sch2.allowable_credit").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ct.other_state_credit_claimed")
        }));

        // Foreign country/province emits Error + $0
        g.set_value("ct.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ct.ostc.is_foreign", Value::Bool(true));
        assert_eq!(
            g.get_value("ct.sch2.allowable_credit").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "ct.ostc.is_foreign")
        }));

        // Territory code (PR) emits Error + $0
        g.set_value("ct.ostc.is_foreign", Value::Bool(false));
        g.set_value("ct.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(
            g.get_value("ct.sch2.allowable_credit").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ct.ostc.other_state")
        }));

        // No-tax state (TX) emits Error + $0
        g.set_value("ct.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(
            g.get_value("ct.sch2.allowable_credit").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ct.ostc.other_state")
        }));

        // DC and political subdivisions within U.S. states (e.g. NYC with is_foreign=false) ARE allowed
        for code in ["DC", "NYC"] {
            g.set_value("ct.ostc.other_state", Value::Text(code.into()));
            assert_eq!(
                g.get_value("ct.sch2.allowable_credit").as_money(),
                Some(d(1_990))
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // Mixed spousal residency emits Unsupported and clears cleanly
        g.set_value("ct.other_state_credit_claimed", Value::Bool(false));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("ct.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ct.nr.mixed_spousal_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ct.nr.mixed_spousal_residency")
        }));
        g.set_value("ct.nr.mixed_spousal_residency", Value::Bool(false));

        // Unrecognized residency emits Unsupported
        g.set_value("ct.residency", Value::Enum("invalid_status".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "ct.residency")
        }));

        // Incremental toggle parity across all 3 residency modes
        let mut g_inc = setup_ct_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("CT".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g_inc.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_inc.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        for res in [
            "full_year_resident",
            "part_year_resident",
            "nonresident",
            "full_year_resident",
        ] {
            g_inc.set_value("ct.residency", Value::Enum(res.into()));
            let mut g_full = g_inc.clone();
            g_full.recompute_all();
            assert_eq!(
                g_inc.get_value("ct.f1040.l6"),
                g_full.get_value("ct.f1040.l6")
            );
            assert_eq!(
                g_inc.get_value("ct.summary.total_tax"),
                g_full.get_value("ct.summary.total_tax")
            );
            assert!(
                !g_inc
                    .get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }
    }
}
