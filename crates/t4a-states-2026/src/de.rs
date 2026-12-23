//! Delaware tax year 2026 module (`de` — Form PIT-RES, Form PIT-NON, Schedule I OSTC,
//! and Schedule II / Form PIT-RSS).
//!
//! Implements Tier 1 full-year resident and Tier 2 part-year / nonresident + OSTC
//! Delaware individual income tax (`StateTaxRegime::Progressive`: `0%` / `2.2%` / `3.9%` /
//! `4.8%` / `5.2%` / `5.55%` / `6.6%`) per `research/specs/2026/de/resident.md`,
//! `research/specs/2026/de/phase2.md`, and `params/de.toml`:
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a`) with Section A addition
//!   (non-Delaware municipal bond interest) and Section B subtractions (U.S. obligations interest,
//!   per-spouse Pension / Eligible Retirement Exclusion up to `$12,500` age 60+/military or `$2,000`
//!   under 60, taxable Social Security `us.f1040.l6b`, DE 529 up to `$1,000`/`$2,000` with
//!   `<$100k`/`<$200k` AGI cap, ABLE up to `$5,000`/`$10,000`, and low-income 60+ exclusion
//!   `$2,000`/`$4,000`)
//! - Delaware Standard Deduction (`$3,250` / `$6,500` MFJ) plus `$2,500` Additional Standard
//!   Deduction per age 65+ or blind condition (`Lines 20–21` / `PIT-NON Lines 39–41`)
//! - Delaware Tax Table (`< $60,000` in `$50` midpoint buckets) and Tax Rate Schedule (`>= $60,000`:
//!   `$2,943.50 + 6.60%` over `$60,000`)
//! - `$110` Personal Credits (`Line 27a`) and `$110` Additional Age 60+ Credits (`Line 27b`), Child
//!   Care Credit (`50%` of `us.f2441.l11` capped at `$3,000`), and `DE Schedule II` (`PIT-RSS`)
//!   EITC (`4.5%` refundable vs `20%` nonrefundable) on `Form PIT-RES`
//! - **Form PIT-NON** (`de.pitnon.*`): Nonresidents and Part-Year Residents (default `"pit_non"`,
//!   with `de.py.form_election = "pit_res"` election), unprorated Standard Deduction, `Line 43`
//!   4-decimal `Line 30a / Line 30b` proration applied to Tentative Tax & Personal/Age 60+ Credits,
//!   prorated `Line 23` pension exclusion, and disallowance of Child Care / EITC on `PIT-NON`
//! - **Other-State Tax Credit** (`PIT-RES Line 28` for FY & `pit_res` PY; `PIT-NON Line 45` for
//!   `pit_non` PY; Nonresidents, local/foreign taxes, and no-tax states barred with `Error`)
//! - Explicit `Unsupported` boundaries for Status 4 Married Filing Combined Separate, `Form PIT-RSA`
//!   / `PIT-NSA` itemized deductions, mixed-residency MFJ (`de.nr.joint_mixed_residency`), SCRA
//!   nonresident military (`de.nr.active_military_non_domicile`), `H.B. 255` OBBBA depreciation
//!   decoupling (`de.unsupported.hb255_depreciation`), out-of-scope lines (`l3`, `l7`, `l25`,
//!   `l29`–`l30`, `l37`–`l39`), `de.local_tax_applicable` (City of Wilmington `1.25%` EIT), and
//!   `de.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_brackets, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Delaware TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/de.toml");

const TAX_YEAR: i32 = 2026;
const RATIO_DECIMAL_PLACES: u32 = 4;
const C_PITRES: &str = "dedor.pitest_inst.2026 p.2; dedor.pit_faqs.2026; deleg.title30_c11_sc02.2026; dedor.pitres.2025 baseline";
const C_PITNON: &str =
    "dedor.pitnon.2025 baseline; dedor.ipitnon.2025 pp.2-10; deleg.title30_c11_sc02.2026";
const C_OSTC: &str = "deleg.title30_c11_sc02.2026 § 1111; dedor.ipitres.2025 p.9; dedor.ipitnon.2025 pp.9-10; dedor.pit_faqs.2026";
const C_TAX: &str = "deleg.title30_c11_sc01.2026 § 1102(a)(14); dedor.pitest_inst.2026 p.2; dedor.taxtable.2025 baseline";
const C_CREDITS: &str = "deleg.title30_c11_sc02.2026 §§ 1110, 1114, 1117; dedor.pitest_inst.2026 p.2; dedor.pitrss.2025 baseline";
const C_SCOPE: &str = "deleg.hb255.2026; deleg.title30_c11_sc02.2026; dedor.pitres.2025 baseline; dedor.ipitnon.2025 pp.2-6; Wilmington Code § 44-101";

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
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub starting_point: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBracketsParams {
    pub source: String,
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
    pub table_ceiling: Money,
    pub table_step: Money,
    pub over_60k_base: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub over_60k_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub additional_age_65_or_blind: Money,
}

impl StandardDeductionParams {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalCreditsParams {
    pub source: String,
    pub per_exemption_credit: Money,
    pub additional_age_60_credit: Money,
    pub age_threshold: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    pub pension_exclusion_under_60: Money,
    pub pension_exclusion_under_60_military: Money,
    pub pension_exclusion_60_plus: Money,
    pub pension_exclusion_age_min: i32,
    pub person_60_plus_low_income_exclusion_single: Money,
    pub person_60_plus_low_income_exclusion_mfj: Money,
    pub person_60_plus_earned_income_cap_single: Money,
    pub person_60_plus_earned_income_cap_mfj: Money,
    pub person_60_plus_agi_cap_single: Money,
    pub person_60_plus_agi_cap_mfj: Money,
    pub de_529_cap_single: Money,
    pub de_529_cap_mfj: Money,
    pub de_529_agi_limit_single: Money,
    pub de_529_agi_limit_mfj: Money,
    pub able_cap_single: Money,
    pub able_cap_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_nonrefundable_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_refundable_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_credit_rate: Rate,
    pub child_care_credit_max: Money,
    pub volunteer_firefighter_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single_under_60: Money,
    pub single_60_to_64: Money,
    pub single_65_or_blind: Money,
    pub single_65_and_blind: Money,
    pub mfj_under_60: Money,
    pub dependent_under_65: Money,
}

/// Verified TY2026 Delaware tax parameters from `params/de.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub personal_credits: PersonalCreditsParams,
    pub modifications: ModificationsParams,
    pub credits: CreditsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/de.toml"))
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

fn is_active_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && s != "false",
        _ => true,
    }
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

fn is_age_at_least(ctx: &EvalContext, dob_id: &str, min_age: i32) -> bool {
    ctx.get_date(dob_id)
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn person_capital_gains(ctx: &EvalContext, person: &str) -> Money {
    let total_fed_cg = ctx.get_money("us.f1040.l7a");
    if total_fed_cg <= Money::ZERO {
        return Money::ZERO;
    }
    let bases = doc_bases(ctx, "1099-b");
    if bases.is_empty() {
        let cap_div = doc_bases(ctx, "1099-div")
            .into_iter()
            .filter(|b| ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person)
            .map(|b| ctx.get_money(&format!("{b}.box2a")).non_negative())
            .sum::<Money>();
        return cap_div.min(total_fed_cg);
    }
    let mut person_net = Money::ZERO;
    for b in bases {
        let owner = ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
        if owner == person {
            let proceeds = ctx.get_money(&format!("{b}.box1d"));
            let basis = ctx.get_money(&format!("{b}.box1e"));
            person_net += proceeds - basis;
        }
    }
    person_net.non_negative().min(total_fed_cg)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("de.residency").map(str::trim) {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }
}

fn uses_pit_non(ctx: &EvalContext) -> bool {
    match Residency::from_ctx(ctx) {
        Residency::FullYear => false,
        Residency::Nonresident => true,
        Residency::PartYear => ctx.get_str("de.py.form_election").map(str::trim) != Some("pit_res"),
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn pitnon_de_wages(ctx: &EvalContext) -> Money {
    let res = Residency::from_ctx(ctx);
    if !ctx.get("de.pitnon.de_wages").is_absent() {
        ctx.get_money("de.pitnon.de_wages")
            .non_negative()
            .round_dollars()
    } else {
        match res {
            Residency::FullYear => Money::ZERO,
            Residency::Nonresident => sum_state_w2_wages(ctx, "DE").non_negative().round_dollars(),
            Residency::PartYear => {
                if has_any_w2_state_code(ctx) {
                    sum_state_w2_wages(ctx, "DE").non_negative().round_dollars()
                } else {
                    ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
                }
            }
        }
    }
}

struct OstcEligibility {
    residency: Residency,
    is_local_or_foreign: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("de.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let is_local_or_foreign = ctx.get_bool("de.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "DE"
        );
        Self {
            residency,
            is_local_or_foreign,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.is_local_or_foreign
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }

    fn emit_errors(&self, ctx: &EvalContext) {
        if self.residency == Residency::Nonresident {
            ctx.emit_error(
                "Delaware Form PIT-NON Line 45 credit for income tax paid to another state is available to Delaware residents and part-year residents only, not nonresidents",
                vec![
                    "de.other_state_credit_claimed".into(),
                    "de.residency".into(),
                ],
                Some(C_OSTC.into()),
            );
        }
        if self.is_local_or_foreign || self.territory_or_foreign_code {
            let mut ids = vec!["de.other_state_credit_claimed".into()];
            if self.is_local_or_foreign {
                ids.push("de.ostc.is_local_or_foreign".into());
            }
            if self.territory_or_foreign_code {
                ids.push("de.ostc.other_state".into());
            }
            ctx.emit_error(
                "Delaware credit for income tax paid to another state (30 Del. C. § 1111) applies only to taxes paid to another U.S. state or D.C.; city, county, local, U.S. territory, and foreign taxes do not qualify",
                ids,
                Some(C_OSTC.into()),
            );
        }
        if self.no_tax_jurisdiction {
            ctx.emit_error(
                format!(
                    "Delaware does not allow an other-state tax credit for {} because it does not impose a qualifying individual income tax",
                    self.other_state
                ),
                vec![
                    "de.ostc.other_state".into(),
                    "de.other_state_credit_claimed".into(),
                ],
                Some(C_OSTC.into()),
            );
        }
    }
}

/// Returns `(eligible_retirement_income, capped_exclusion)` for `person`.
fn person_pension_eligible_and_exclusion(
    ctx: &EvalContext,
    person: &str,
    p: &Params,
) -> (Money, Money) {
    let mods = &p.modifications;
    let dob_id = if person == "spouse" {
        "us.spouse.dob"
    } else {
        "us.taxpayer.dob"
    };
    let mil_id = if person == "spouse" {
        "de.spouse.military_pension"
    } else {
        "de.taxpayer.military_pension"
    };
    let age_60_plus = is_age_at_least(ctx, dob_id, mods.pension_exclusion_age_min);
    let is_military = ctx.get_bool(mil_id);

    let cap = if age_60_plus {
        mods.pension_exclusion_60_plus
    } else if is_military {
        mods.pension_exclusion_under_60_military
    } else {
        mods.pension_exclusion_under_60
    };

    let mut eligible = Money::ZERO;
    for b in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{b}.box7")).unwrap_or("").trim();
        let upper = code.to_ascii_uppercase();
        if upper.contains('1') || upper == "G" || upper == "H" {
            continue;
        }
        let is_ira = ctx.get_bool(&format!("{b}.box7.ira_sep_simple"));
        if !age_60_plus && is_ira {
            // Under age 60 exclusion applies only to employer pensions, not IRAs
            continue;
        }
        let amt = if !ctx.get(&format!("{b}.box2a")).is_absent() {
            ctx.get_money(&format!("{b}.box2a"))
        } else {
            ctx.get_money(&format!("{b}.box1"))
        };
        eligible += amt.non_negative();
    }

    if age_60_plus {
        for b in doc_bases(ctx, "1099-int") {
            if ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person {
                eligible += ctx.get_money(&format!("{b}.box1")).non_negative();
            }
        }
        for b in doc_bases(ctx, "1099-div") {
            if ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person {
                eligible += ctx.get_money(&format!("{b}.box1a")).non_negative();
            }
        }
        eligible += person_capital_gains(ctx, person);
        if person == "taxpayer" {
            eligible += ctx.get_money("us.sch1.l5").non_negative();
        }
    }

    let rounded = eligible.round_dollars();
    (rounded, rounded.min(cap))
}

/// Evaluates Form PIT-RES Line 24 (`< $60,000` `$50` midpoint Tax Table vs `>= $60,000` schedule).
fn compute_de_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let ceiling = p.tax_table.table_ceiling;
    if taxable < ceiling {
        let step_cents = p.tax_table.table_step.cents();
        let floor_cents = (taxable.cents() / step_cents) * step_cents;
        let midpoint = Money::from_cents(floor_cents + step_cents / 2);
        eval_brackets(midpoint, p.tax_brackets.for_status(status)).round_dollars()
    } else {
        let excess = (taxable - ceiling).non_negative();
        (p.tax_table.over_60k_base + excess.mul_rate(p.tax_table.over_60k_rate))
            .non_negative()
            .round_dollars()
    }
}

/// Delaware TY2026 [`StateModule`] (`Form PIT-RES` & `Form PIT-NON`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Delaware2026;

impl StateModule for Delaware2026 {
    fn state_code(&self) -> &str {
        "de"
    }

    fn display_name(&self) -> &str {
        "Delaware"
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
        Some("de.pitres")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "de.pitres",
                "Form PIT-RES — Delaware Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "de.pitnon",
                "Form PIT-NON — Delaware Non-Resident / Part-Year Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "de.sch1",
                "DE Schedule I — Credit for Income Taxes Paid to Another State",
            ),
            StateFormMeta::new(
                "de.pitrss",
                "Schedule II / Form PIT-RSS — Delaware Earned Income Tax Credit",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("de.summary.total_tax".into()),
            refund_or_owed_line: Some("de.summary.refund_or_owed".into()),
            agi_line: Some("de.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form PIT-RES / PIT-NON release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_pitnon = match graph.get_value("de.residency").as_str().map(str::trim) {
            Some("nonresident") => true,
            Some("part_year_resident") => {
                graph
                    .get_value("de.py.form_election")
                    .as_str()
                    .map(str::trim)
                    != Some("pit_res")
            }
            _ => false,
        };
        let (due_id, refund_id, form_label) = if is_pitnon {
            ("de.pitnon.l60", "de.pitnon.l61", "Form PIT-NON")
        } else {
            ("de.pitres.l46", "de.pitres.l47", "Form PIT-RES")
        };
        let due = graph.get_value(due_id).as_money().unwrap_or(Money::ZERO);
        let refund = graph.get_value(refund_id).as_money().unwrap_or(Money::ZERO);
        // Mailing addresses carried from dedor.ipitres.2025 p.3 & dedor.pitnon.2025 p.1 pending 2026 forms release.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 508".into(),
                "Wilmington, DE 19899-0508".into(),
            ]
        } else if refund > Money::ZERO {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 8710".into(),
                "Wilmington, DE 19899-8710".into(),
            ]
        } else {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 8711".into(),
                "Wilmington, DE 19899-8711".into(),
            ]
        };
        let mut attachments = vec![
            format!(
                "TY2026 paper {form_label} PDF export is disabled pending 2026 DE-DOR forms release."
            ),
            "Enclose copies of all W-2 and 1099 statements showing Delaware tax withheld.".into(),
            "Attach a copy of federal Form 1040 (and Form PIT-RSS if claiming EITC).".into(),
            format!(
                "Sign and date {form_label} (both spouses must sign if filing a joint return)."
            ),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Delaware Division of Revenue\" and write your SSN on it.".into(),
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
            register_agi(g, p)?;
            register_deductions_tax_credits(g, p)?;
            register_pitnon(g, p)?;
            register_payments_and_summary(g, p)?;
            register_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "de", "Delaware", C_PITRES, true);
        register_tier2_ostc_interview(registry, "de", "Delaware", C_OSTC);

        fn is_mfj(g: &Graph) -> bool {
            g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_married(g: &Graph) -> bool {
            matches!(
                g.get_value("us.filing_status").as_str(),
                Some("mfj" | "mfs")
            )
        }
        fn is_part_year(g: &Graph) -> bool {
            g.get_value("de.residency").as_str() == Some("part_year_resident")
        }
        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("de.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("de.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_py_pitnon(g: &Graph) -> bool {
            is_part_year(g) && g.get_value("de.py.form_election").as_str() != Some("pit_res")
        }
        fn is_pynr_pitnon(g: &Graph) -> bool {
            is_nonresident(g) || is_py_pitnon(g)
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && is_mfj(g)
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("de.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_py_pitnon_ostc_claimed(g: &Graph) -> bool {
            is_py_pitnon(g) && is_ostc_claimed(g)
        }

        registry.register_question(
            QuestionDef::new(
                "de.py.form_election",
                QuestionKind::Choice,
                "de",
                "Part-year Delaware return form election (PIT-NON vs PIT-RES)",
            )
            .with_topic("state_nonresident")
            .with_help("Part-year residents default to Form PIT-NON (prorates tax and personal credits by DE-source ratio, disallows Child Care / EITC) or may elect Form PIT-RES (taxed on 100% everywhere income, eligible for Child Care / EITC and Line 28 OSTC).")
            .with_choices(vec![
                Choice::new("pit_non", "Form PIT-NON (Part-Year / Nonresident Return — default)"),
                Choice::new("pit_res", "Form PIT-RES (Elect Resident Return treatment)"),
            ])
            .with_condition(is_part_year)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.pitnon.de_wages",
                QuestionKind::Money,
                "de",
                "Delaware-sourced and resident-period W-2 wages (PIT-NON Line 1 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for DE-source / DE-resident-period W-2 wages. Defaults to DE Box 16 wages for nonresidents (remote work from home does not qualify for PIT-SCW exclusion) and DE wages (or Line 1z if no W-2 state codes) for part-year residents.")
            .with_condition(is_pynr_pitnon)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.pitnon.de_other_income",
                QuestionKind::Money,
                "de",
                "Delaware-sourced non-wage income net of DE adjustments (PIT-NON Lines 2–16 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed DE-source and DE-resident-period interest, dividends, business/rental income, capital gains, and retirement income net of DE-sourced federal adjustments (defaults to $0).")
            .with_condition(is_pynr_pitnon)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.pitnon.de_additions",
                QuestionKind::Money,
                "de",
                "Non-Delaware municipal bond interest received while a DE resident (PIT-NON Line 18 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Part-year residents only: interest on obligations of states/localities other than Delaware received during your Delaware residency period.")
            .with_condition(is_py_pitnon)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.pitnon.de_pension_eligible_income",
                QuestionKind::Money,
                "de",
                "Delaware-sourced pension and eligible retirement income (PIT-NON Line 23 Col B numerator)",
            )
            .with_topic("state_nonresident")
            .with_help("DE-sourced or DE-resident-period pension and eligible retirement income used to prorate the Line 23 Column A exclusion.")
            .with_condition(is_pynr_pitnon)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.pitnon.de_other_subtractions",
                QuestionKind::Money,
                "de",
                "Delaware-sourced subtractions (U.S. interest, DE-period SS, proportional 529/ABLE — Lines 22, 26a, 26b Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("DE-sourced U.S. government interest, DE-resident-period taxable Social Security/RRB, and proportional DE 529 / ABLE subtractions (defaults to $0).")
            .with_condition(is_pynr_pitnon)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "de",
                "Married filing jointly with mixed residency statuses or periods",
            )
            .with_topic("state_nonresident")
            .with_help("Mixed-residency joint returns requiring separate Status 3/4 Form PIT-NON vs PIT-RES filings are outside Tier 2 scope.")
            .with_condition(is_pynr_mfj)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.nr.active_military_non_domicile",
                QuestionKind::Bool,
                "de",
                "Nonresident active-duty military stationed in Delaware claiming SCRA pay exclusion",
            )
            .with_topic("state_nonresident")
            .with_help("Active-duty military non-domicile SCRA exclusion on Form PIT-NON Line 16 Col A is outside Tier 2 scope.")
            .with_condition(is_nonresident)
            .with_citation(C_PITNON),
        );

        registry.register_question(
            QuestionDef::new(
                "de.ostc.other_state_total_income",
                QuestionKind::Money,
                "de",
                "Total income on the other state's return (PIT-NON Line 45 Worksheet Line 4)",
            )
            .with_topic("state_credits")
            .with_help("Part-year Form PIT-NON only: total income reported on the other state's return (defaults to de.ostc.qualifying_income when all other-state income was earned while a DE resident).")
            .with_condition(is_py_pitnon_ostc_claimed)
            .with_citation(C_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "de.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "de",
                "Tax was paid to a city, county, political subdivision, or foreign country",
            )
            .with_topic("state_credits")
            .with_help("30 Del. C. § 1111 allows a credit only for income taxes paid to another U.S. state or D.C.; city/county/local and foreign taxes are ineligible.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_OSTC),
        );

        for (fact, kind, label, help, cite, cond_fn) in [
            (
                "de.combined_separate_elected",
                QuestionKind::Bool,
                "Elect Status 4 (Married Filing Combined Separate on PIT-RES)",
                "Dual-column Status 4 computation is outside Tier 1/2 scope (use Status 2 MFJ or Status 3 MFS).",
                C_PITRES,
                Some(is_married as fn(&Graph) -> bool),
            ),
            (
                "de.pitres.l2.non_de_muni_interest",
                QuestionKind::Money,
                "Interest on state and local obligations other than Delaware",
                "Taxable addition on Delaware Form PIT-RES Line 2.",
                C_PITRES,
                None,
            ),
            (
                "de.taxpayer.military_pension",
                QuestionKind::Bool,
                "Taxpayer receives qualifying U.S. military pension (under age 60)",
                "Qualifies under-60 U.S. military pension for the $12,500 Line 6 exclusion instead of $2,000.",
                C_PITRES,
                None,
            ),
            (
                "de.spouse.military_pension",
                QuestionKind::Bool,
                "Spouse receives qualifying U.S. military pension (under age 60)",
                "Qualifies under-60 spouse U.S. military pension for the $12,500 Line 6 exclusion instead of $2,000.",
                C_PITRES,
                Some(is_mfj as fn(&Graph) -> bool),
            ),
            (
                "de.pitres.l8b.de_529",
                QuestionKind::Money,
                "Delaware 529 Education Savings Plan contributions",
                "Deductible up to $1,000 ($2,000 MFJ) if Federal AGI is under $100,000 ($200,000 MFJ).",
                C_PITRES,
                None,
            ),
            (
                "de.pitres.l8b.able",
                QuestionKind::Money,
                "Delaware ABLE account contributions",
                "Deductible up to $5,000 ($10,000 MFJ) on Form PIT-RES Line 8b.",
                C_PITRES,
                None,
            ),
            (
                "de.itemizes_deductions",
                QuestionKind::Bool,
                "Itemize deductions on Delaware Form PIT-RSA / PIT-NSA",
                "Form PIT-RSA / PIT-NSA itemized deductions are outside Tier 1/2 scope.",
                C_SCOPE,
                None,
            ),
            (
                "de.pitres.l44.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2027 Delaware estimated tax",
                "Portion of overpayment credited to 2027 Delaware estimated tax (PIT-RES Line 44 / PIT-NON Line 58).",
                C_PITRES,
                None,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "de", label)
                .with_help(help)
                .with_citation(cite);
            if let Some(cond) = cond_fn {
                q = q.with_condition(cond);
            }
            registry.register_question(q);
        }
    }
}

fn register_agi(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "de.pitres.l1",
        "Federal Adjusted Gross Income",
        "round_dollars(us.f1040.l11b)",
        C_PITRES,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            let val = if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            };
            val.round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l2",
        "Interest on state and local obligations other than Delaware",
        "round_dollars(de.pitres.l2.non_de_muni_interest)",
        C_PITRES,
        &["de.pitres.l2.non_de_muni_interest"],
        |ctx| {
            ctx.get_money("de.pitres.l2.non_de_muni_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l3",
        "Fiduciary adjustment, oil depletion, H.B. 255 depreciation addback",
        "$0 in Tier 1 (Unsupported if non-zero)",
        C_PITRES,
        &["de.pitres.l3.input"],
        |ctx| {
            let _ = ctx.get_money("de.pitres.l3.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "de.pitres.l4",
        "Total federal AGI plus Delaware additions",
        "l1 + l2 + l3",
        C_PITRES,
        &["de.pitres.l1", "de.pitres.l2", "de.pitres.l3"],
        |ctx| {
            ctx.get_money("de.pitres.l1")
                + ctx.get_money("de.pitres.l2")
                + ctx.get_money("de.pitres.l3")
        },
    )?;

    money_node(
        g,
        "de.pitres.l5",
        "Interest received on U.S. obligations",
        "round_dollars(sum(us.1099-int.*.box3))",
        C_PITRES,
        &["us.1099-int.*.box3"],
        |ctx| {
            ctx.sum_money("us.1099-int.*.box3")
                .non_negative()
                .round_dollars()
        },
    )?;

    let p_pen = p.clone();
    money_node(
        g,
        "de.pitres.l6",
        "Pension / eligible retirement income exclusion",
        "Per-spouse cap ($12,500 age 60+/military; $2,000 under 60) on qualifying pension + age-60+ investment income",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "de.taxpayer.military_pension",
            "de.spouse.military_pension",
            "us.1099-r.*.**",
            "us.1099-int.*.**",
            "us.1099-div.*.**",
            "us.1099-b.*.**",
            "us.f1040.l7a",
            "us.sch1.l5",
        ],
        move |ctx| {
            let mut total = person_pension_eligible_and_exclusion(ctx, "taxpayer", &p_pen).1;
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                total += person_pension_eligible_and_exclusion(ctx, "spouse", &p_pen).1;
            }
            total.round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l7",
        "Delaware tax refund, fiduciary, WOTC, H.B. 255 subtraction",
        "$0 in Tier 1 (Unsupported if non-zero)",
        C_PITRES,
        &["de.pitres.l7.input"],
        |ctx| {
            let _ = ctx.get_money("de.pitres.l7.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "de.pitres.l8a",
        "Taxable Social Security / Railroad Retirement benefits",
        "round_dollars(us.f1040.l6b)",
        C_PITRES,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    let mods_8b = p.modifications.clone();
    money_node(
        g,
        "de.pitres.l8b",
        "DE 529 and ABLE account contributions",
        "min(de_529, $1k/$2k if FAGI < $100k/$200k) + min(able, $5k/$10k)",
        C_PITRES,
        &[
            "us.filing_status",
            "de.pitres.l1",
            "de.pitres.l8b.de_529",
            "de.pitres.l8b.able",
        ],
        move |ctx| {
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let fagi = ctx.get_money("de.pitres.l1");
            let (cap_529, limit_529, cap_able) = if is_mfj {
                (
                    mods_8b.de_529_cap_mfj,
                    mods_8b.de_529_agi_limit_mfj,
                    mods_8b.able_cap_mfj,
                )
            } else {
                (
                    mods_8b.de_529_cap_single,
                    mods_8b.de_529_agi_limit_single,
                    mods_8b.able_cap_single,
                )
            };
            let ded_529 = if fagi < limit_529 {
                ctx.get_money("de.pitres.l8b.de_529")
                    .non_negative()
                    .min(cap_529)
            } else {
                Money::ZERO
            };
            let ded_able = ctx
                .get_money("de.pitres.l8b.able")
                .non_negative()
                .min(cap_able);
            (ded_529 + ded_able).round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l9",
        "Total subtractions",
        "l5 + l6 + l7 + l8a + l8b",
        C_PITRES,
        &[
            "de.pitres.l5",
            "de.pitres.l6",
            "de.pitres.l7",
            "de.pitres.l8a",
            "de.pitres.l8b",
        ],
        |ctx| {
            ctx.get_money("de.pitres.l5")
                + ctx.get_money("de.pitres.l6")
                + ctx.get_money("de.pitres.l7")
                + ctx.get_money("de.pitres.l8a")
                + ctx.get_money("de.pitres.l8b")
        },
    )?;

    money_node(
        g,
        "de.pitres.l10",
        "Balance (Line 4 minus Line 9)",
        "l4 - l9",
        C_PITRES,
        &["de.pitres.l4", "de.pitres.l9"],
        |ctx| ctx.get_money("de.pitres.l4") - ctx.get_money("de.pitres.l9"),
    )?;

    let mods_11 = p.modifications.clone();
    money_node(
        g,
        "de.pitres.l11",
        "Exclusion for persons 60 and over or disabled",
        "If age >= 60 (both if MFJ), earned < $2,500/$5,000, and l10 <= $10,000/$20,000: $2,000/$4,000",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l1z",
            "us.schc.l31",
            "us.schf.l34",
            "de.pitres.l10",
        ],
        move |ctx| {
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let tp_60 = is_age_at_least(ctx, "us.taxpayer.dob", mods_11.pension_exclusion_age_min);
            let age_ok = if is_mfj {
                tp_60 && is_age_at_least(ctx, "us.spouse.dob", mods_11.pension_exclusion_age_min)
            } else {
                tp_60
            };
            if !age_ok {
                return Money::ZERO;
            }
            let earned = ctx.get_money("us.f1040.l1z").non_negative()
                + ctx.get_money("us.schc.l31").non_negative()
                + ctx.get_money("us.schf.l34").non_negative();
            let (earned_cap, agi_cap, excl) = if is_mfj {
                (
                    mods_11.person_60_plus_earned_income_cap_mfj,
                    mods_11.person_60_plus_agi_cap_mfj,
                    mods_11.person_60_plus_low_income_exclusion_mfj,
                )
            } else {
                (
                    mods_11.person_60_plus_earned_income_cap_single,
                    mods_11.person_60_plus_agi_cap_single,
                    mods_11.person_60_plus_low_income_exclusion_single,
                )
            };
            if earned < earned_cap && ctx.get_money("de.pitres.l10") <= agi_cap {
                excl
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "de.pitres.l12",
        "Delaware Adjusted Gross Income",
        "l10 - l11",
        C_PITRES,
        &["de.pitres.l10", "de.pitres.l11"],
        |ctx| ctx.get_money("de.pitres.l10") - ctx.get_money("de.pitres.l11"),
    )
}

fn register_deductions_tax_credits(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let sd = p.standard_deduction.clone();
    money_node(
        g,
        "de.pitres.l20",
        "Standard deduction",
        "$3,250 (Single/MFS/HOH/QSS) or $6,500 (MFJ); $0 if itemizing",
        C_PITRES,
        &["us.filing_status", "de.itemizes_deductions"],
        move |ctx| {
            if ctx.get_bool("de.itemizes_deductions") {
                return Money::ZERO;
            }
            sd.for_status(FilingStatus::from_ctx(ctx))
        },
    )?;

    let add_sd = p.standard_deduction.additional_age_65_or_blind;
    money_node(
        g,
        "de.pitres.l21",
        "Additional standard deductions (age 65+ and blind)",
        "Checked boxes * $2,500 ($0 if itemizing)",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "de.itemizes_deductions",
        ],
        move |ctx| {
            if ctx.get_bool("de.itemizes_deductions") {
                return Money::ZERO;
            }
            let mut boxes = 0i64;
            if is_age_at_least(ctx, "us.taxpayer.dob", 65) {
                boxes += 1;
            }
            if ctx.get_bool("us.taxpayer.is_blind") {
                boxes += 1;
            }
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                if is_age_at_least(ctx, "us.spouse.dob", 65) {
                    boxes += 1;
                }
                if ctx.get_bool("us.spouse.is_blind") {
                    boxes += 1;
                }
            }
            mul_money_i64(add_sd, boxes)
        },
    )?;

    money_node(
        g,
        "de.pitres.l22",
        "Total deductions",
        "l20 + l21",
        C_PITRES,
        &["de.pitres.l20", "de.pitres.l21"],
        |ctx| ctx.get_money("de.pitres.l20") + ctx.get_money("de.pitres.l21"),
    )?;

    money_node(
        g,
        "de.pitres.l23",
        "Taxable income",
        "max(0, l12 - l22)",
        C_PITRES,
        &["de.pitres.l12", "de.pitres.l22"],
        |ctx| {
            (ctx.get_money("de.pitres.l12") - ctx.get_money("de.pitres.l22"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let p_tax = p.clone();
    money_node(
        g,
        "de.pitres.l24",
        "Tax liability from Tax Table / Tax Rate Schedule",
        "Tax Table (< $60,000 in $50 buckets) or $2,943.50 + 6.60% over $60,000",
        C_TAX,
        &["us.filing_status", "de.pitres.l23"],
        move |ctx| {
            compute_de_tax(
                ctx.get_money("de.pitres.l23"),
                FilingStatus::from_ctx(ctx),
                &p_tax,
            )
        },
    )?;

    money_node(
        g,
        "de.pitres.l25",
        "Tax on lump-sum distribution (PIT-STC)",
        "$0 in Tier 1 (Unsupported if non-zero)",
        C_PITRES,
        &["de.pitres.l25.input"],
        |ctx| {
            let _ = ctx.get_money("de.pitres.l25.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "de.pitres.l26",
        "Total tax",
        "l24 + l25",
        C_PITRES,
        &["de.pitres.l24", "de.pitres.l25"],
        |ctx| ctx.get_money("de.pitres.l24") + ctx.get_money("de.pitres.l25"),
    )?;

    let per_ex = p.personal_credits.per_exemption_credit;
    money_node(
        g,
        "de.pitres.l27a",
        "Personal credits",
        "$0 if claimed as dependent; else (1 + spouse_if_mfj + dependents) * $110",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.total",
            "us.dependents.count",
        ],
        move |ctx| {
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                return Money::ZERO;
            }
            let dep_count = if !ctx.get("us.dependents.total").is_absent() {
                ctx.get_integer("us.dependents.total").max(0)
            } else {
                ctx.get_integer("us.dependents.count").max(0)
            };
            let mut exemptions = 1i64 + dep_count;
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                exemptions += 1;
            }
            mul_money_i64(per_ex, exemptions)
        },
    )?;

    let age_60_cr = p.personal_credits.additional_age_60_credit;
    let age_60_min = p.personal_credits.age_threshold;
    money_node(
        g,
        "de.pitres.l27b",
        "Additional personal credits (age 60 or over)",
        "(1 per spouse age >= 60 on Dec 31, 2026) * $110",
        C_CREDITS,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        move |ctx| {
            let mut count = i64::from(is_age_at_least(ctx, "us.taxpayer.dob", age_60_min));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                && is_age_at_least(ctx, "us.spouse.dob", age_60_min)
            {
                count += 1;
            }
            mul_money_i64(age_60_cr, count)
        },
    )?;

    node(
        g,
        "de.pitres.l28.ws.l3",
        "PIT-RES Line 28 Worksheet Line 3 other-state income ratio",
        "clamp_unit(round_4(min(l1, l2) / l2)) (0.0000 if l1 <= 0, l2 <= 0, PIT-NON, or ineligible)",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.is_local_or_foreign",
            "de.ostc.qualifying_income",
            "de.pitres.l12",
        ],
        |ctx| {
            if uses_pit_non(ctx)
                || !ctx.get_bool("de.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Value::Rate(Rate::ZERO);
            }
            let l1 = ctx
                .get_money("de.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            let l2 = ctx.get_money("de.pitres.l12").non_negative();
            let ratio = compute_apportionment_ratio(
                l1.min(l2),
                l2,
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
        "de.pitres.l28.ws.l5",
        "PIT-RES Line 28 Worksheet Line 5 Delaware tax limitation",
        "round_dollars(de.pitres.l28.ws.l3 * de.pitres.l24)",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitres.l28.ws.l3",
            "de.pitres.l24",
        ],
        |ctx| {
            if uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitres.l28.ws.l3").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("de.pitres.l24"), ratio, true)
        },
    )?;

    money_node(
        g,
        "de.pitres.l28",
        "Credit for tax paid to another state (PIT-RES Line 28 / Schedule I)",
        "min(de.pitres.l28.ws.l5, max(0, de.ostc.tax_paid)) for FY and pit_res PY ($0 with Error if ineligible)",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.is_local_or_foreign",
            "de.ostc.tax_paid",
            "de.pitres.l28.ws.l5",
        ],
        |ctx| {
            if uses_pit_non(ctx) || !ctx.get_bool("de.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.is_blocked() {
                elig.emit_errors(ctx);
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("de.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            ctx.get_money("de.pitres.l28.ws.l5").min(tax_paid)
        },
    )?;

    for (line, label, input) in [
        ("l29", "Volunteer Firefighter Credit", "de.pitres.l29.input"),
        (
            "l30",
            "Other nonrefundable credits (Form PIT-CRS)",
            "de.pitres.l30.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("de.pitres.{line}"),
            label,
            "$0 in Tier 1/2 (Unsupported if claimed)",
            C_CREDITS,
            &[input],
            move |ctx| {
                let _ = ctx.get(&inp);
                Money::ZERO
            },
        )?;
    }

    let cc_rate = p.credits.child_care_credit_rate;
    let cc_max = p.credits.child_care_credit_max;
    money_node(
        g,
        "de.pitres.l31",
        "Child Care Credit",
        "PIT-RES: min($3,000, round_dollars(us.f2441.l11 * 50%)); PIT-NON: $0",
        C_CREDITS,
        &["de.residency", "de.py.form_election", "us.f2441.l11"],
        move |ctx| {
            if uses_pit_non(ctx) {
                return Money::ZERO;
            }
            ctx.get_money("us.f2441.l11")
                .non_negative()
                .mul_rate_dollars(cc_rate)
                .min(cc_max)
        },
    )?;

    money_node(
        g,
        "de.pitres.l32",
        "Total non-refundable credits",
        "min(l26, l27a + l27b + l28 + l29 + l30 + l31)",
        C_PITRES,
        &[
            "de.pitres.l26",
            "de.pitres.l27a",
            "de.pitres.l27b",
            "de.pitres.l28",
            "de.pitres.l29",
            "de.pitres.l30",
            "de.pitres.l31",
        ],
        |ctx| {
            let sum = ctx.get_money("de.pitres.l27a")
                + ctx.get_money("de.pitres.l27b")
                + ctx.get_money("de.pitres.l28")
                + ctx.get_money("de.pitres.l29")
                + ctx.get_money("de.pitres.l30")
                + ctx.get_money("de.pitres.l31");
            ctx.get_money("de.pitres.l26").min(sum)
        },
    )?;

    money_node(
        g,
        "de.pitres.l33",
        "Balance after non-refundable credits",
        "max(0, l26 - l32)",
        C_PITRES,
        &["de.pitres.l26", "de.pitres.l32"],
        |ctx| {
            (ctx.get_money("de.pitres.l26") - ctx.get_money("de.pitres.l32"))
                .non_negative()
                .round_dollars()
        },
    )
}

fn register_pitnon(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "de.pitnon.l17_col_a",
        "Federal AGI for Delaware purposes (PIT-NON Line 17 Col A)",
        "de.pitres.l1 when using Form PIT-NON",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l1"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l1")
            }
        },
    )?;

    let mut l17b_deps = vec![
        "de.residency",
        "de.py.form_election",
        "de.pitnon.de_wages",
        "de.pitnon.de_other_income",
        "us.f1040.l1z",
    ];
    l17b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "de.pitnon.l17_col_b",
        "Delaware-source Federal AGI (PIT-NON Line 17 Col B)",
        "round_dollars(de.pitnon.de_wages + de.pitnon.de_other_income)",
        C_PITNON,
        &l17b_deps,
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let wages = pitnon_de_wages(ctx);
            let other = ctx.get_money("de.pitnon.de_other_income").round_dollars();
            (wages + other).round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitnon.l21_col_a",
        "Total federal AGI plus Delaware additions (PIT-NON Line 21 Col A)",
        "de.pitnon.l17_col_a + de.pitres.l2 + de.pitres.l3",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l17_col_a",
            "de.pitres.l2",
            "de.pitres.l3",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l17_col_a")
                    + ctx.get_money("de.pitres.l2")
                    + ctx.get_money("de.pitres.l3")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l21_col_b",
        "Delaware-source income plus DE-period additions (PIT-NON Line 21 Col B)",
        "de.pitnon.l17_col_b + de.pitnon.de_additions",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l17_col_b",
            "de.pitnon.de_additions",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l17_col_b")
                    + ctx
                        .get_money("de.pitnon.de_additions")
                        .non_negative()
                        .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l23_col_a",
        "Pension / retirement exclusions (PIT-NON Line 23 Col A)",
        "de.pitres.l6",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l6"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l6")
            }
        },
    )?;

    let p_pen_non = p.clone();
    money_node(
        g,
        "de.pitnon.l23_col_b",
        "Prorated DE-source pension / retirement exclusion (PIT-NON Line 23 Col B)",
        "round_dollars(l23_col_a * clamp_unit(round_4(de_pen / fed_pen)))",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l23_col_a",
            "de.pitnon.de_pension_eligible_income",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "de.taxpayer.military_pension",
            "de.spouse.military_pension",
            "us.1099-r.*.**",
            "us.1099-int.*.**",
            "us.1099-div.*.**",
            "us.1099-b.*.**",
            "us.f1040.l7a",
            "us.sch1.l5",
        ],
        move |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let col_a = ctx.get_money("de.pitnon.l23_col_a");
            if col_a <= Money::ZERO {
                return Money::ZERO;
            }
            let de_pen = ctx
                .get_money("de.pitnon.de_pension_eligible_income")
                .non_negative()
                .round_dollars();
            let mut fed_pen = person_pension_eligible_and_exclusion(ctx, "taxpayer", &p_pen_non).0;
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                fed_pen += person_pension_eligible_and_exclusion(ctx, "spouse", &p_pen_non).0;
            }
            let ratio = compute_apportionment_ratio(
                de_pen,
                fed_pen,
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            prorate_by_ratio(col_a, ratio, true)
        },
    )?;

    money_node(
        g,
        "de.pitnon.l27_col_a",
        "Total subtractions (PIT-NON Line 27 Col A)",
        "de.pitres.l9",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l9"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l9")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l27_col_b",
        "Total DE-source subtractions (PIT-NON Line 27 Col B)",
        "de.pitnon.l23_col_b + de.pitnon.de_other_subtractions",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l23_col_b",
            "de.pitnon.de_other_subtractions",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l23_col_b")
                    + ctx
                        .get_money("de.pitnon.de_other_subtractions")
                        .non_negative()
                        .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l28_col_a",
        "Sub-balance (PIT-NON Line 28 Col A)",
        "de.pitnon.l21_col_a - de.pitnon.l27_col_a",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l21_col_a",
            "de.pitnon.l27_col_a",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l21_col_a") - ctx.get_money("de.pitnon.l27_col_a")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l28_col_b",
        "DE-source sub-balance (PIT-NON Line 28 Col B)",
        "de.pitnon.l21_col_b - de.pitnon.l27_col_b",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l21_col_b",
            "de.pitnon.l27_col_b",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l21_col_b") - ctx.get_money("de.pitnon.l27_col_b")
            }
        },
    )?;

    let mods_29a = p.modifications.clone();
    money_node(
        g,
        "de.pitnon.l29_col_a",
        "Exclusion for persons 60+ or disabled (PIT-NON Line 29 Col A)",
        "$2,000/$4,000 if age >= 60, earned < $2,500/$5,000, and l28_col_a <= $10,000/$20,000",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l1z",
            "us.schc.l31",
            "us.schf.l34",
            "de.pitnon.l28_col_a",
        ],
        move |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let tp_60 = is_age_at_least(ctx, "us.taxpayer.dob", mods_29a.pension_exclusion_age_min);
            let age_ok = if is_mfj {
                tp_60 && is_age_at_least(ctx, "us.spouse.dob", mods_29a.pension_exclusion_age_min)
            } else {
                tp_60
            };
            if !age_ok {
                return Money::ZERO;
            }
            let earned = ctx.get_money("us.f1040.l1z").non_negative()
                + ctx.get_money("us.schc.l31").non_negative()
                + ctx.get_money("us.schf.l34").non_negative();
            let (earned_cap, agi_cap, excl) = if is_mfj {
                (
                    mods_29a.person_60_plus_earned_income_cap_mfj,
                    mods_29a.person_60_plus_agi_cap_mfj,
                    mods_29a.person_60_plus_low_income_exclusion_mfj,
                )
            } else {
                (
                    mods_29a.person_60_plus_earned_income_cap_single,
                    mods_29a.person_60_plus_agi_cap_single,
                    mods_29a.person_60_plus_low_income_exclusion_single,
                )
            };
            if earned < earned_cap && ctx.get_money("de.pitnon.l28_col_a") <= agi_cap {
                excl
            } else {
                Money::ZERO
            }
        },
    )?;

    let mods_29b = p.modifications.clone();
    let mut l29b_deps = vec![
        "de.residency",
        "de.py.form_election",
        "us.filing_status",
        "de.pitnon.l29_col_a",
        "de.pitnon.l28_col_a",
        "de.pitnon.l28_col_b",
        "de.pitnon.de_wages",
        "us.f1040.l1z",
    ];
    l29b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "de.pitnon.l29_col_b",
        "DE-source exclusion for persons 60+ or disabled (PIT-NON Line 29 Col B)",
        "Prorated DE-source share of Line 29 Col A if DE-source earned and Line 28 Col B qualify",
        C_PITNON,
        &l29b_deps,
        move |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let col_a = ctx.get_money("de.pitnon.l29_col_a");
            if col_a <= Money::ZERO {
                return Money::ZERO;
            }
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let (earned_cap, agi_cap) = if is_mfj {
                (
                    mods_29b.person_60_plus_earned_income_cap_mfj,
                    mods_29b.person_60_plus_agi_cap_mfj,
                )
            } else {
                (
                    mods_29b.person_60_plus_earned_income_cap_single,
                    mods_29b.person_60_plus_agi_cap_single,
                )
            };
            let de_earned = pitnon_de_wages(ctx);
            let l28_b = ctx.get_money("de.pitnon.l28_col_b");
            let l28_a = ctx.get_money("de.pitnon.l28_col_a");
            if de_earned >= earned_cap || l28_b <= Money::ZERO || l28_b > agi_cap {
                return Money::ZERO;
            }
            if l28_a <= Money::ZERO {
                col_a
            } else {
                let ratio = compute_apportionment_ratio(
                    l28_b,
                    l28_a,
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                );
                prorate_by_ratio(col_a, ratio, true)
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l30a",
        "Modified Delaware Source Income (PIT-NON Line 30a / Line 43 Box A)",
        "de.pitnon.l28_col_b - de.pitnon.l29_col_b",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l28_col_b",
            "de.pitnon.l29_col_b",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l28_col_b") - ctx.get_money("de.pitnon.l29_col_b")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l30b",
        "Delaware Adjusted Gross Income (PIT-NON Line 30b / Line 43 Box B)",
        "de.pitnon.l28_col_a - de.pitnon.l29_col_a",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l28_col_a",
            "de.pitnon.l29_col_a",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l28_col_a") - ctx.get_money("de.pitnon.l29_col_a")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l38",
        "Delaware Adjusted Gross Income (PIT-NON Line 38)",
        "de.pitnon.l30b",
        C_PITNON,
        &["de.pitnon.l30b"],
        |ctx| ctx.get_money("de.pitnon.l30b"),
    )?;

    money_node(
        g,
        "de.pitnon.l39",
        "Unprorated standard deduction (PIT-NON Line 39a)",
        "de.pitres.l20 ($3,250 Single/MFS/HOH/QSS or $6,500 MFJ; $0 if itemizing)",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l20"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l20")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l40",
        "Additional standard deduction (PIT-NON Line 40)",
        "de.pitres.l21 (checked age 65+ / blind boxes * $2,500; $0 if itemizing)",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l21"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l21")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l41",
        "Total deductions (PIT-NON Line 41)",
        "de.pitnon.l39 + de.pitnon.l40",
        C_PITNON,
        &["de.pitnon.l39", "de.pitnon.l40"],
        |ctx| ctx.get_money("de.pitnon.l39") + ctx.get_money("de.pitnon.l40"),
    )?;

    money_node(
        g,
        "de.pitnon.l42",
        "Taxable income (PIT-NON Line 42)",
        "max(0, de.pitnon.l38 - de.pitnon.l41)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l38",
            "de.pitnon.l41",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                (ctx.get_money("de.pitnon.l38") - ctx.get_money("de.pitnon.l41"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    let p_tax_non = p.clone();
    money_node(
        g,
        "de.pitnon.l43.tentative_tax",
        "Tentative tax from Tax Table / Schedule (PIT-NON Line 43)",
        "compute_de_tax(de.pitnon.l42)",
        C_TAX,
        &[
            "de.residency",
            "de.py.form_election",
            "us.filing_status",
            "de.pitnon.l42",
        ],
        move |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                compute_de_tax(
                    ctx.get_money("de.pitnon.l42"),
                    FilingStatus::from_ctx(ctx),
                    &p_tax_non,
                )
            }
        },
    )?;

    node(
        g,
        "de.pitnon.l43.ratio",
        "Delaware proration decimal (PIT-NON Line 43 Box A / Box B)",
        "clamp_unit(round_4(de.pitnon.l30a / de.pitnon.l30b)) (0.0000 if l30a <= 0 or l30b <= 0)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l30a",
            "de.pitnon.l30b",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Value::Rate(Rate::ZERO);
            }
            let ratio = compute_apportionment_ratio(
                ctx.get_money("de.pitnon.l30a"),
                ctx.get_money("de.pitnon.l30b"),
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
        "de.pitnon.l43",
        "Prorated Delaware tax liability (PIT-NON Line 43)",
        "round_dollars(de.pitnon.l43.tentative_tax * de.pitnon.l43.ratio)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l43.tentative_tax",
            "de.pitnon.l43.ratio",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitnon.l43.ratio").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("de.pitnon.l43.tentative_tax"), ratio, true)
        },
    )?;

    money_node(
        g,
        "de.pitnon.l44a",
        "Prorated personal credits (PIT-NON Line 44a)",
        "round_dollars(de.pitres.l27a * de.pitnon.l43.ratio)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitres.l27a",
            "de.pitnon.l43.ratio",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitnon.l43.ratio").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("de.pitres.l27a"), ratio, true)
        },
    )?;

    money_node(
        g,
        "de.pitnon.l44b",
        "Prorated additional age 60+ personal credits (PIT-NON Line 44b)",
        "round_dollars(de.pitres.l27b * de.pitnon.l43.ratio)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitres.l27b",
            "de.pitnon.l43.ratio",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitnon.l43.ratio").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("de.pitres.l27b"), ratio, true)
        },
    )?;

    node(
        g,
        "de.pitnon.l45.ws.l7",
        "PIT-NON Line 45 Worksheet Line 7 DE-source share ratio",
        "clamp_unit(round_4(qualifying_income / de.pitnon.l38))",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.is_local_or_foreign",
            "de.ostc.qualifying_income",
            "de.pitnon.l38",
        ],
        |ctx| {
            if !uses_pit_non(ctx)
                || !ctx.get_bool("de.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Value::Rate(Rate::ZERO);
            }
            let qual = ctx
                .get_money("de.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            let l38 = ctx.get_money("de.pitnon.l38");
            let ratio = compute_apportionment_ratio(
                qual,
                l38,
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
        "de.pitnon.l45.ws.l8",
        "PIT-NON Line 45 Worksheet Line 8 Delaware tax share",
        "round_dollars(de.pitnon.l45.ws.l7 * de.pitnon.l43)",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l45.ws.l7",
            "de.pitnon.l43",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitnon.l45.ws.l7").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("de.pitnon.l43"), ratio, true)
        },
    )?;

    node(
        g,
        "de.pitnon.l45.ws.l9",
        "PIT-NON Line 45 Worksheet Line 9 other-state resident-period share ratio",
        "clamp_unit(round_4(qualifying_income / other_state_total_income))",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.is_local_or_foreign",
            "de.ostc.qualifying_income",
            "de.ostc.other_state_total_income",
        ],
        |ctx| {
            if !uses_pit_non(ctx)
                || !ctx.get_bool("de.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Value::Rate(Rate::ZERO);
            }
            let qual = ctx
                .get_money("de.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            let other_total = if !ctx.get("de.ostc.other_state_total_income").is_absent() {
                ctx.get_money("de.ostc.other_state_total_income")
                    .non_negative()
                    .round_dollars()
            } else {
                qual
            };
            let ratio = compute_apportionment_ratio(
                qual,
                other_total,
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
        "de.pitnon.l45.ws.l10",
        "PIT-NON Line 45 Worksheet Line 10 other-state tax share",
        "round_dollars(de.pitnon.l45.ws.l9 * max(0, de.ostc.tax_paid))",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l45.ws.l9",
            "de.ostc.tax_paid",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("de.pitnon.l45.ws.l9").unwrap_or(Rate::ZERO);
            let tax_paid = ctx
                .get_money("de.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            prorate_by_ratio(tax_paid, ratio, true)
        },
    )?;

    money_node(
        g,
        "de.pitnon.l45",
        "Credit for tax paid to another state (PIT-NON Line 45 — Part-Year Residents Only)",
        "min(de.pitnon.l43, ws.l8, ws.l10) for PY on pit_non ($0 with Error for Nonresidents or ineligible)",
        C_OSTC,
        &[
            "de.residency",
            "de.py.form_election",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.is_local_or_foreign",
            "de.pitnon.l43",
            "de.pitnon.l45.ws.l8",
            "de.pitnon.l45.ws.l10",
        ],
        |ctx| {
            if !uses_pit_non(ctx) || !ctx.get_bool("de.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.is_blocked() {
                elig.emit_errors(ctx);
                return Money::ZERO;
            }
            ctx.get_money("de.pitnon.l43")
                .min(ctx.get_money("de.pitnon.l45.ws.l8"))
                .min(ctx.get_money("de.pitnon.l45.ws.l10"))
        },
    )?;

    money_node(
        g,
        "de.pitnon.l46",
        "Other non-refundable credits (PIT-NON Line 46)",
        "$0 in Tier 1/2 (Unsupported if claimed)",
        C_PITNON,
        &["de.pitres.l30.input"],
        |ctx| {
            let _ = ctx.get_money("de.pitres.l30.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "de.pitnon.l47",
        "Total non-refundable credits (PIT-NON Line 47)",
        "min(l43, l44a + l44b + l45 + l46)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l43",
            "de.pitnon.l44a",
            "de.pitnon.l44b",
            "de.pitnon.l45",
            "de.pitnon.l46",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let sum = ctx.get_money("de.pitnon.l44a")
                + ctx.get_money("de.pitnon.l44b")
                + ctx.get_money("de.pitnon.l45")
                + ctx.get_money("de.pitnon.l46");
            ctx.get_money("de.pitnon.l43").min(sum)
        },
    )?;

    money_node(
        g,
        "de.pitnon.l48",
        "Balance after non-refundable credits (PIT-NON Line 48)",
        "max(0, de.pitnon.l43 - de.pitnon.l47)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l43",
            "de.pitnon.l47",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                (ctx.get_money("de.pitnon.l43") - ctx.get_money("de.pitnon.l47"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l49",
        "Delaware tax withheld (PIT-NON Line 49)",
        "de.pitres.l35 when using Form PIT-NON",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l35"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l35")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l50",
        "Estimated tax paid and extension payments (PIT-NON Line 50)",
        "de.pitres.l36 when using Form PIT-NON",
        C_PITNON,
        &["de.residency", "de.py.form_election", "de.pitres.l36"],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l36")
            }
        },
    )?;

    for (line, label, input) in [
        (
            "l51",
            "S-Corp estimated payments (PIT-NON Line 51)",
            "de.pitres.l37.input",
        ),
        (
            "l52",
            "Refundable business credits (PIT-NON Line 52)",
            "de.pitres.l38.input",
        ),
        (
            "l53",
            "Capital gains tax payments Form REW-EST (PIT-NON Line 53)",
            "de.pitres.l39.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("de.pitnon.{line}"),
            label,
            "$0 in Tier 1/2 (Unsupported if claimed)",
            C_PITNON,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "de.pitnon.l54",
        "Total refundable credits and payments (PIT-NON Line 54)",
        "l49 + l50 + l51 + l52 + l53",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l49",
            "de.pitnon.l50",
            "de.pitnon.l51",
            "de.pitnon.l52",
            "de.pitnon.l53",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitnon.l49")
                    + ctx.get_money("de.pitnon.l50")
                    + ctx.get_money("de.pitnon.l51")
                    + ctx.get_money("de.pitnon.l52")
                    + ctx.get_money("de.pitnon.l53")
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l55",
        "Balance due (PIT-NON Line 55)",
        "max(0, de.pitnon.l48 - de.pitnon.l54)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l48",
            "de.pitnon.l54",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                (ctx.get_money("de.pitnon.l48") - ctx.get_money("de.pitnon.l54"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l56",
        "Overpayment (PIT-NON Line 56)",
        "max(0, de.pitnon.l54 - de.pitnon.l48)",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l54",
            "de.pitnon.l48",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                (ctx.get_money("de.pitnon.l54") - ctx.get_money("de.pitnon.l48"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l57",
        "Contributions to Special Funds (PIT-NON Line 57 / PIT-NNS)",
        "$0",
        C_PITNON,
        &["de.residency", "de.py.form_election"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "de.pitnon.l58",
        "Overpayment applied to 2027 estimated tax (PIT-NON Line 58)",
        "min(l56, round_dollars(de.pitres.l44.apply_to_estimated_tax))",
        C_PITNON,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l56",
            "de.pitres.l44.apply_to_estimated_tax",
        ],
        |ctx| {
            if !uses_pit_non(ctx) {
                Money::ZERO
            } else {
                ctx.get_money("de.pitres.l44.apply_to_estimated_tax")
                    .non_negative()
                    .round_dollars()
                    .min(ctx.get_money("de.pitnon.l56"))
            }
        },
    )?;

    money_node(
        g,
        "de.pitnon.l59",
        "Penalties and interest due (PIT-NON Line 59)",
        "$0",
        C_PITNON,
        &["de.residency", "de.py.form_election"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "de.pitnon.l60",
        "Net balance due (PIT-NON Line 60)",
        "de.pitnon.l55 + de.pitnon.l57 + de.pitnon.l59",
        C_PITNON,
        &["de.pitnon.l55", "de.pitnon.l57", "de.pitnon.l59"],
        |ctx| {
            ctx.get_money("de.pitnon.l55")
                + ctx.get_money("de.pitnon.l57")
                + ctx.get_money("de.pitnon.l59")
        },
    )?;

    money_node(
        g,
        "de.pitnon.l61",
        "Net refund (PIT-NON Line 61)",
        "max(0, de.pitnon.l56 - de.pitnon.l57 - de.pitnon.l58 - de.pitnon.l59)",
        C_PITNON,
        &[
            "de.pitnon.l56",
            "de.pitnon.l57",
            "de.pitnon.l58",
            "de.pitnon.l59",
        ],
        |ctx| {
            (ctx.get_money("de.pitnon.l56")
                - ctx.get_money("de.pitnon.l57")
                - ctx.get_money("de.pitnon.l58")
                - ctx.get_money("de.pitnon.l59"))
            .non_negative()
            .round_dollars()
        },
    )
}

fn register_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let ref_rate = p.credits.eitc_refundable_rate;
    let nonref_rate = p.credits.eitc_nonrefundable_rate;
    money_node(
        g,
        "de.pitres.l34",
        "Delaware Earned Income Tax Credit (Schedule II / PIT-RSS)",
        "PIT-RES: 4.5% refundable if >= l33 else min(l33, 20% nonrefundable); PIT-NON: $0",
        C_CREDITS,
        &[
            "de.residency",
            "de.py.form_election",
            "us.f1040.l27a",
            "de.pitres.l33",
        ],
        move |ctx| {
            if uses_pit_non(ctx) {
                return Money::ZERO;
            }
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let bal = ctx.get_money("de.pitres.l33");
            let refundable = fed_eic.mul_rate_dollars(ref_rate);
            let nonrefundable = fed_eic.mul_rate_dollars(nonref_rate);
            if refundable >= bal {
                refundable
            } else {
                bal.min(nonrefundable)
            }
        },
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "de.pitres.l35",
        "Delaware tax withheld",
        "round_dollars(sum_state_w2_withholding(\"DE\") + sum_state_1099_withholding(\"DE\"))",
        C_PITRES,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "DE") + sum_state_1099_withholding(ctx, "DE"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l36",
        "Estimated tax paid and extension payments",
        "round_dollars(de.estimated_payments)",
        C_PITRES,
        &["de.estimated_payments"],
        |ctx| {
            ctx.get_money("de.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    for (line, label, input) in [
        ("l37", "S-Corp estimated payments", "de.pitres.l37.input"),
        (
            "l38",
            "Refundable business credits (Form PIT-CRS)",
            "de.pitres.l38.input",
        ),
        (
            "l39",
            "Real estate capital gains tax payments (Form REW-EST)",
            "de.pitres.l39.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("de.pitres.{line}"),
            label,
            "$0 in Tier 1/2 (Unsupported if claimed)",
            C_PITRES,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "de.pitres.l40",
        "Total payments and refundable withholding",
        "l35 + l36",
        C_PITRES,
        &["de.pitres.l35", "de.pitres.l36"],
        |ctx| ctx.get_money("de.pitres.l35") + ctx.get_money("de.pitres.l36"),
    )?;

    money_node(
        g,
        "de.pitres.l41",
        "Balance due",
        "max(0, l33 - (l34 + l40))",
        C_PITRES,
        &["de.pitres.l33", "de.pitres.l34", "de.pitres.l40"],
        |ctx| {
            let credits_and_pay = ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40");
            (ctx.get_money("de.pitres.l33") - credits_and_pay)
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l42",
        "Overpayment",
        "max(0, (l34 + l40) - l33)",
        C_PITRES,
        &["de.pitres.l34", "de.pitres.l40", "de.pitres.l33"],
        |ctx| {
            let credits_and_pay = ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40");
            (credits_and_pay - ctx.get_money("de.pitres.l33"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l44",
        "Applied to 2027 estimated tax",
        "min(l42, round_dollars(de.pitres.l44.apply_to_estimated_tax))",
        C_PITRES,
        &["de.pitres.l42", "de.pitres.l44.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("de.pitres.l44.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("de.pitres.l42"))
        },
    )?;

    money_node(
        g,
        "de.pitres.l46",
        "Net balance due",
        "de.pitres.l41",
        C_PITRES,
        &["de.pitres.l41"],
        |ctx| ctx.get_money("de.pitres.l41"),
    )?;

    money_node(
        g,
        "de.pitres.l47",
        "Net refund",
        "max(0, l42 - l44)",
        C_PITRES,
        &["de.pitres.l42", "de.pitres.l44"],
        |ctx| {
            (ctx.get_money("de.pitres.l42") - ctx.get_money("de.pitres.l44"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.summary.agi",
        "Delaware AGI summary",
        "PIT-NON: de.pitnon.l30a; PIT-RES: de.pitres.l12",
        C_PITRES,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l30a",
            "de.pitres.l12",
        ],
        |ctx| {
            if uses_pit_non(ctx) {
                ctx.get_money("de.pitnon.l30a")
            } else {
                ctx.get_money("de.pitres.l12")
            }
        },
    )?;

    let ref_rate_sum = p.credits.eitc_refundable_rate;
    money_node(
        g,
        "de.summary.total_tax",
        "Delaware Total Tax summary",
        "PIT-NON: de.pitnon.l48; PIT-RES: l33 net of nonrefundable EITC",
        C_PITRES,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l48",
            "de.pitres.l33",
            "de.pitres.l34",
            "us.f1040.l27a",
        ],
        move |ctx| {
            if uses_pit_non(ctx) {
                return ctx.get_money("de.pitnon.l48");
            }
            let bal = ctx.get_money("de.pitres.l33");
            let l34 = ctx.get_money("de.pitres.l34");
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            let ref_eitc = fed_eic.mul_rate_dollars(ref_rate_sum);
            if l34.is_zero() || ref_eitc >= bal {
                bal
            } else {
                (bal - l34).non_negative()
            }
        },
    )?;

    money_node(
        g,
        "de.summary.refund_or_owed",
        "Delaware Refund (+) or Amount Owed (-)",
        "PIT-NON: de.pitnon.l54 - de.pitnon.l48; PIT-RES: (de.pitres.l34 + de.pitres.l40) - de.pitres.l33",
        C_PITRES,
        &[
            "de.residency",
            "de.py.form_election",
            "de.pitnon.l54",
            "de.pitnon.l48",
            "de.pitres.l34",
            "de.pitres.l40",
            "de.pitres.l33",
        ],
        |ctx| {
            if uses_pit_non(ctx) {
                ctx.get_money("de.pitnon.l54") - ctx.get_money("de.pitnon.l48")
            } else {
                (ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40"))
                    - ctx.get_money("de.pitres.l33")
            }
        },
    )
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "de.scope",
        "Delaware Tier 2 scope boundary check",
        "Validates residency, part-year election, mixed-residency/SCRA guards, Status 4, PIT-RSA/PIT-NSA itemized, Wilmington local tax, and de.unsupported.*",
        C_SCOPE,
        &[
            "de.residency",
            "de.py.form_election",
            "de.nr.joint_mixed_residency",
            "de.nr.active_military_non_domicile",
            "de.combined_separate_elected",
            "de.itemizes_deductions",
            "de.local_tax_applicable",
            "de.unsupported.*",
            "de.pitres.l3.input",
            "de.pitres.l7.input",
            "de.pitres.l25.input",
            "de.pitres.l29.input",
            "de.pitres.l30.input",
            "de.pitres.l37.input",
            "de.pitres.l38.input",
            "de.pitres.l39.input",
            "de.estimated_payments",
            "de.pitres.l2.non_de_muni_interest",
            "de.pitres.l8b.de_529",
            "de.pitres.l8b.able",
            "de.pitres.l44.apply_to_estimated_tax",
            "de.pitnon.de_wages",
            "de.pitnon.de_additions",
            "de.pitnon.de_pension_eligible_income",
            "de.pitnon.de_other_subtractions",
            "de.ostc.qualifying_income",
            "de.ostc.other_state_total_income",
            "de.ostc.tax_paid",
        ],
        |ctx| {
            let mut in_scope = true;

            let res_str = ctx.get_str("de.residency").map(str::trim).unwrap_or("");
            if !res_str.is_empty()
                && !matches!(
                    res_str,
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!(
                        "Unrecognized Delaware residency status {res_str:?} (expected full_year_resident, part_year_resident, or nonresident)"
                    ),
                    vec!["de.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if let Some(election) = ctx
                .get_str("de.py.form_election")
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if !matches!(election, "pit_non" | "pit_res") {
                    ctx.emit_error(
                        format!(
                            "Unrecognized Delaware part-year form election {election:?} (expected \"pit_non\" or \"pit_res\")"
                        ),
                        vec!["de.py.form_election".into()],
                        Some(C_PITNON.into()),
                    );
                } else if res_str == "full_year_resident" && election == "pit_non" {
                    ctx.emit_error(
                        "Full-year Delaware residents must file Form PIT-RES and cannot elect Form PIT-NON",
                        vec!["de.residency".into(), "de.py.form_election".into()],
                        Some(C_PITNON.into()),
                    );
                } else if res_str == "nonresident" && election == "pit_res" {
                    ctx.emit_error(
                        "Delaware nonresidents must file Form PIT-NON and cannot elect Form PIT-RES",
                        vec!["de.residency".into(), "de.py.form_election".into()],
                        Some(C_PITNON.into()),
                    );
                }
            }

            if ctx.get_bool("de.nr.joint_mixed_residency") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware joint returns with mixed spousal residency requiring Filing Status 3/4 separation are outside Tier 2 scope",
                    vec!["de.nr.joint_mixed_residency".into()],
                    Some(C_PITNON.into()),
                );
            }

            if ctx.get_bool("de.nr.active_military_non_domicile") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nonresident active-duty U.S. military SCRA exclusion on Form PIT-NON Line 16 Col A is outside Tier 2 scope",
                    vec!["de.nr.active_military_non_domicile".into()],
                    Some(C_PITNON.into()),
                );
            }

            if ctx.get_bool("de.combined_separate_elected") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware Status 4 (Married Filing Combined Separate on PIT-RES) is outside Tier 1/2 scope",
                    vec!["de.combined_separate_elected".into()],
                    Some(C_PITRES.into()),
                );
            }

            if ctx.get_bool("de.itemizes_deductions") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware Form PIT-RSA / PIT-NSA itemized deductions are outside Tier 1/2 scope",
                    vec!["de.itemizes_deductions".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("de.local_tax_applicable") {
                in_scope = false;
                ctx.emit_unsupported(
                    "City of Wilmington 1.25% Earned Income Tax is filed separately from PIT-RES/PIT-NON and is outside Tier 1/2 scope",
                    vec!["de.local_tax_applicable".into()],
                    Some(C_SCOPE.into()),
                );
            }

            for (fact_id, diag_id, msg) in [
                (
                    "de.pitres.l3.input",
                    "de.pitres.l3",
                    "Delaware Line 3 / PIT-NON Line 19 additions (fiduciary / oil depletion / H.B. 255 depreciation) are outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l7.input",
                    "de.pitres.l7",
                    "Delaware Line 7 / PIT-NON Lines 24–25 subtractions (DE refund / fiduciary / H.B. 255 depreciation) are outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l25.input",
                    "de.pitres.l25",
                    "Delaware lump-sum distribution tax (Form PIT-STC, Line 25) is outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l29.input",
                    "de.pitres.l29",
                    "Delaware Volunteer Firefighter Credit (Line 29) is outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l30.input",
                    "de.pitres.l30",
                    "Delaware business credits (Form PIT-CRS, Line 30 / PIT-NON Line 46) are outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l37.input",
                    "de.pitres.l37",
                    "Delaware S-Corp estimated payments (Line 37 / PIT-NON Line 51) are outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l38.input",
                    "de.pitres.l38",
                    "Delaware refundable business credits (Line 38 / PIT-NON Line 52) are outside Tier 1/2 scope",
                ),
                (
                    "de.pitres.l39.input",
                    "de.pitres.l39",
                    "Delaware Form REW-EST payments (Line 39 / PIT-NON Line 53) are outside Tier 1/2 scope",
                ),
            ] {
                if ctx.get_money(fact_id) > Money::ZERO {
                    in_scope = false;
                    ctx.emit_unsupported(msg, vec![diag_id.into()], Some(C_SCOPE.into()));
                }
            }

            for money_id in [
                "de.estimated_payments",
                "de.pitres.l2.non_de_muni_interest",
                "de.pitres.l8b.de_529",
                "de.pitres.l8b.able",
                "de.pitres.l44.apply_to_estimated_tax",
                "de.pitnon.de_wages",
                "de.pitnon.de_additions",
                "de.pitnon.de_pension_eligible_income",
                "de.pitnon.de_other_subtractions",
                "de.ostc.qualifying_income",
                "de.ostc.other_state_total_income",
                "de.ostc.tax_paid",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_PITRES.into()),
                    );
                }
            }

            for (key, val) in ctx.query("de.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Delaware Tier 1/2 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Delaware TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Delaware2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("de", module().as_ref());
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
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(3_250));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(6_500));
        assert_eq!(
            p.personal_credits.per_exemption_credit,
            Money::from_dollars(110)
        );
        assert_eq!(p.tax_table.over_60k_base, Money::from_cents(294_350));

        let bad = PARAMS_TOML.replace("per_exemption_credit", "bad_credit");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_schedule_example_67751() {
        let p = Params::load();
        assert_eq!(
            compute_de_tax(Money::from_dollars(67_751), FilingStatus::Single, p),
            Money::from_dollars(3_455)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/de/de-single-w2.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/de/de-mfj-dependents.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_pension() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/de/de-senior-pension.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_low_income_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/de/de-low-income-eitc.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_hb255_depreciation_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/de/de-hb255-depreciation-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["de.unsupported.hb255_depreciation".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Delaware2026;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("pitres", &g), Some(false));
        assert_eq!(m.form_required("de.pitres", &g), Some(false));
        assert_eq!(m.form_required("other", &g), Some(false));

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("de.pitres.l46", Value::Money(Money::ZERO));
        g.set_value("de.pitres.l47", Value::Money(Money::from_dollars(150)));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 8710")),
            "expected refund PO Box 8710: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("de.pitres.l47", Value::Money(Money::ZERO));
        let cover_zero = m.export_cover(&g).expect("export cover zero");
        assert!(
            cover_zero
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 8711")),
            "expected zero-due PO Box 8711: {:?}",
            cover_zero.mailing_address
        );

        g.set_value("de.pitres.l46", Value::Money(Money::from_dollars(200)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 508")),
            "expected balance-due PO Box 508: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Delaware Division of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));

        // PIT-NON export_cover routes due/refund to Form PIT-NON lines 60/61
        g.set_value("de.residency", Value::Enum("nonresident".into()));
        g.set_value("de.pitnon.l60", Value::Money(Money::ZERO));
        g.set_value("de.pitnon.l61", Value::Money(Money::from_dollars(250)));
        let non_ref = m.export_cover(&g).expect("pitnon refund cover");
        assert!(
            non_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 8710"))
        );
        assert!(
            non_ref
                .attachments
                .iter()
                .any(|s| s.contains("Form PIT-NON"))
        );
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_de_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn phase2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/de/de-nonresident-zero-de.toml"),
            include_str!("../../../fixtures/states/2026/de/de-nonresident-mixed-w2.toml"),
            include_str!("../../../fixtures/states/2026/de/de-part-year-pitnon-ostc-md.toml"),
            include_str!("../../../fixtures/states/2026/de/de-resident-ostc-md.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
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
        for expected in ["de.pitres", "de.pitnon", "de.sch1", "de.pitrss"] {
            assert!(
                form_ids.contains(&expected.to_string()),
                "missing form {expected}"
            );
            assert_eq!(m.form_required(expected, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "de.residency",
            "de.py.form_election",
            "de.pitnon.de_wages",
            "de.pitnon.de_other_income",
            "de.pitnon.de_additions",
            "de.pitnon.de_pension_eligible_income",
            "de.pitnon.de_other_subtractions",
            "de.nr.joint_mixed_residency",
            "de.nr.active_military_non_domicile",
            "de.other_state_credit_claimed",
            "de.ostc.other_state",
            "de.ostc.qualifying_income",
            "de.ostc.other_state_total_income",
            "de.ostc.tax_paid",
            "de.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_de_graph();
        g.set_value("de.residency", Value::Enum("full_year_resident".into()));
        g.set_value("de.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("de"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"de.py.form_election"));
        assert!(!fy_facts.contains(&"de.pitnon.de_wages"));
        assert!(!fy_facts.contains(&"de.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"de.nr.active_military_non_domicile"));
        assert!(!fy_facts.contains(&"de.ostc.is_local_or_foreign"));
        assert!(!fy_facts.contains(&"de.ostc.other_state_total_income"));

        // Nonresident MFJ sees NR & PY/NR questions under state_nonresident (not PY-only de_additions)
        g.set_value("de.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("de"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"de.pitnon.de_wages"));
        assert!(nr_facts.contains(&"de.pitnon.de_other_income"));
        assert!(nr_facts.contains(&"de.pitnon.de_pension_eligible_income"));
        assert!(nr_facts.contains(&"de.pitnon.de_other_subtractions"));
        assert!(nr_facts.contains(&"de.nr.joint_mixed_residency"));
        assert!(nr_facts.contains(&"de.nr.active_military_non_domicile"));
        assert!(!nr_facts.contains(&"de.py.form_election"));
        assert!(!nr_facts.contains(&"de.pitnon.de_additions"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "de.pitnon.de_wages"
                    | "de.pitnon.de_other_income"
                    | "de.pitnon.de_pension_eligible_income"
                    | "de.pitnon.de_other_subtractions"
                    | "de.nr.joint_mixed_residency"
                    | "de.nr.active_military_non_domicile"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        // Part-year resident on default pit_non claiming OSTC sees state_credits + de_additions
        g.set_value("de.residency", Value::Enum("part_year_resident".into()));
        g.set_value("de.other_state_credit_claimed", Value::Bool(true));
        let py_ostc_page = reg.get_page(Some("de"), &g).unwrap();
        let py_facts: Vec<&str> = py_ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(py_facts.contains(&"de.py.form_election"));
        assert!(py_facts.contains(&"de.pitnon.de_additions"));
        assert!(py_facts.contains(&"de.ostc.other_state_total_income"));
        assert!(py_facts.contains(&"de.ostc.is_local_or_foreign"));
        for q in py_ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("de.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }

        // Electing pit_res hides PIT-NON and Line 45 worksheet fields
        g.set_value("de.py.form_election", Value::Enum("pit_res".into()));
        let py_res_page = reg.get_page(Some("de"), &g).unwrap();
        let py_res_facts: Vec<&str> = py_res_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(py_res_facts.contains(&"de.py.form_election"));
        assert!(!py_res_facts.contains(&"de.pitnon.de_wages"));
        assert!(!py_res_facts.contains(&"de.ostc.other_state_total_income"));
        assert!(py_res_facts.contains(&"de.ostc.is_local_or_foreign"));
    }

    #[test]
    fn phase2_worked_examples_and_exact_rates() {
        // Worked Example 1: NR zero DE-source
        let mut g1 = setup_de_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("de.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("de.pitnon.l30a").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("de.pitnon.l38").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("de.pitnon.l42").as_money(), Some(d(96_750)));
        assert_eq!(
            g1.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(g1.get_value("de.pitnon.l43").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("de.pitnon.l44a").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("de.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Worked Example 2: NR mixed PA ($60k) + DE ($40k, $1,800 wh)
        let mut g2 = setup_de_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("de.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("PA".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.1.box15", Value::Text("DE".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(d(1_800)));
        assert_eq!(g2.get_value("de.pitnon.l30a").as_money(), Some(d(40_000)));
        assert_eq!(g2.get_value("de.pitnon.l42").as_money(), Some(d(96_750)));
        assert_eq!(
            g2.get_value("de.pitnon.l43.tentative_tax").as_money(),
            Some(d(5_369))
        );
        assert_eq!(
            g2.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g2.get_value("de.pitnon.l43").as_money(), Some(d(2_148)));
        assert_eq!(g2.get_value("de.pitnon.l44a").as_money(), Some(d(44)));
        assert_eq!(g2.get_value("de.pitnon.l48").as_money(), Some(d(2_104)));
        assert_eq!(g2.get_value("de.pitnon.l55").as_money(), Some(d(304)));
        assert_eq!(
            g2.get_value("de.summary.refund_or_owed").as_money(),
            Some(d(-304))
        );

        // Worked Example 3: PY on pit_non ($40k DE incl. $10k MD)
        let mut g3 = setup_de_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("de.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("de.py.form_election", Value::Enum("pit_non".into()));
        g3.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g3.set_value("de.pitnon.de_wages", Value::Money(d(40_000)));
        g3.set_value("de.other_state_credit_claimed", Value::Bool(true));
        g3.set_value("de.ostc.other_state", Value::Text("MD".into()));
        g3.set_value("de.ostc.qualifying_income", Value::Money(d(10_000)));
        g3.set_value("de.ostc.other_state_total_income", Value::Money(d(10_000)));
        g3.set_value("de.ostc.tax_paid", Value::Money(d(500)));
        assert_eq!(
            g3.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g3.get_value("de.pitnon.l45.ws.l7").as_rate(),
            Some(Rate::decimal("0.1000").unwrap())
        );
        assert_eq!(
            g3.get_value("de.pitnon.l45.ws.l9").as_rate(),
            Some(Rate::ONE)
        );
        assert_eq!(g3.get_value("de.pitnon.l45.ws.l8").as_money(), Some(d(215)));
        assert_eq!(g3.get_value("de.pitnon.l45").as_money(), Some(d(215)));
        assert_eq!(g3.get_value("de.pitnon.l48").as_money(), Some(d(1_889)));

        // Worked Example 4: FY Resident PIT-RES Line 28 OSTC (MD $40k, $2,500 paid)
        let mut g4 = setup_de_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("de.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g4.set_value("de.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("de.ostc.other_state", Value::Text("MD".into()));
        g4.set_value("de.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("de.ostc.tax_paid", Value::Money(d(2_500)));
        assert_eq!(g4.get_value("de.pitres.l12").as_money(), Some(d(100_000)));
        assert_eq!(g4.get_value("de.pitres.l23").as_money(), Some(d(96_750)));
        assert_eq!(g4.get_value("de.pitres.l24").as_money(), Some(d(5_369)));
        assert_eq!(
            g4.get_value("de.pitres.l28.ws.l3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g4.get_value("de.pitres.l28.ws.l5").as_money(),
            Some(d(2_148))
        );
        assert_eq!(g4.get_value("de.pitres.l28").as_money(), Some(d(2_148)));
        assert_eq!(g4.get_value("de.pitres.l32").as_money(), Some(d(2_258)));
        assert_eq!(g4.get_value("de.pitres.l33").as_money(), Some(d(3_111)));
        assert_eq!(
            g4.get_value("de.summary.total_tax").as_money(),
            Some(d(3_111))
        );
    }

    #[test]
    fn pitnon_pension_proration_l29_and_py_form_election() {
        // 1. Pension exclusion proration on PIT-NON: $40k pension ($12,500 Col A cap),
        //    $20k DE-sourced -> ratio 0.5000 -> Col B exclusion = $6,250;
        //    plus age 67 additional standard deduction $2,500 (unprorated) & $110 age 60+ credit (prorated)
        let mut g = setup_de_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.dob",
            Value::Date(t4a_graph::Date::new(1959, 4, 1)),
        );
        g.set_value("de.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.1099-r.0.box1", Value::Money(d(40_000)));
        g.set_value("us.1099-r.0.box2a", Value::Money(d(40_000)));
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value("de.pitnon.de_other_income", Value::Money(d(20_000)));
        g.set_value(
            "de.pitnon.de_pension_eligible_income",
            Value::Money(d(20_000)),
        );
        assert_eq!(
            g.get_value("de.pitnon.l23_col_a").as_money(),
            Some(d(12_500))
        );
        assert_eq!(
            g.get_value("de.pitnon.l23_col_b").as_money(),
            Some(d(6_250))
        );
        assert_eq!(g.get_value("de.pitnon.l30a").as_money(), Some(d(13_750)));
        assert_eq!(g.get_value("de.pitnon.l30b").as_money(), Some(d(27_500)));
        assert_eq!(
            g.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        // Unprorated std ded $3,250 + $2,500 = $5,750 -> taxable = $21,750
        assert_eq!(g.get_value("de.pitnon.l39").as_money(), Some(d(3_250)));
        assert_eq!(g.get_value("de.pitnon.l40").as_money(), Some(d(2_500)));
        assert_eq!(g.get_value("de.pitnon.l41").as_money(), Some(d(5_750)));
        assert_eq!(g.get_value("de.pitnon.l42").as_money(), Some(d(21_750)));
        // Prorated credits: $110 * 0.5 = $55 each for l44a & l44b
        assert_eq!(g.get_value("de.pitnon.l44a").as_money(), Some(d(55)));
        assert_eq!(g.get_value("de.pitnon.l44b").as_money(), Some(d(55)));

        // 2. Child Care Credit & DE EITC disallowed on PIT-NON, enabled on PIT-RES election
        g.set_value("us.f2441.l11", Value::Money(d(1_000)));
        g.set_value("us.f1040.l27a", Value::Money(d(2_000)));
        assert_eq!(g.get_value("de.pitres.l31").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("de.pitres.l34").as_money(), Some(Money::ZERO));

        g.set_value("de.py.form_election", Value::Enum("pit_res".into()));
        assert_eq!(g.get_value("de.pitres.l31").as_money(), Some(d(500)));
        assert!(g.get_value("de.pitres.l34").as_money().unwrap() > Money::ZERO);

        // 3. Low-income 60+ exclusion on PIT-NON (Lines 29 Col A & Col B)
        let mut g29 = setup_de_graph();
        g29.set_value("us.filing_status", Value::Enum("single".into()));
        g29.set_value(
            "us.taxpayer.dob",
            Value::Date(t4a_graph::Date::new(1960, 1, 1)),
        );
        g29.set_value("de.residency", Value::Enum("part_year_resident".into()));
        g29.set_value("us.f1040.l11b", Value::Money(d(8_000)));
        g29.set_value("de.pitnon.de_other_income", Value::Money(d(4_000)));
        assert_eq!(
            g29.get_value("de.pitnon.l29_col_a").as_money(),
            Some(d(2_000))
        );
        assert_eq!(
            g29.get_value("de.pitnon.l29_col_b").as_money(),
            Some(d(1_000))
        );
        assert_eq!(g29.get_value("de.pitnon.l30a").as_money(), Some(d(3_000)));
        assert_eq!(g29.get_value("de.pitnon.l30b").as_money(), Some(d(6_000)));
        assert_eq!(
            g29.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );

        // 4. Ratio clamping: > 1.0000 clamps to 1.0000; negative l30b gives 0.0000
        let mut g_clamp = setup_de_graph();
        g_clamp.set_value("us.filing_status", Value::Enum("single".into()));
        g_clamp.set_value("de.residency", Value::Enum("nonresident".into()));
        g_clamp.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g_clamp.set_value("de.pitnon.de_wages", Value::Money(d(60_000)));
        assert_eq!(
            g_clamp.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::ONE)
        );
        g_clamp.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(
            g_clamp.get_value("de.pitnon.l43.ratio").as_rate(),
            Some(Rate::ZERO)
        );

        // 5. Invalid de.py.form_election combinations emit Error
        let mut g_err = setup_de_graph();
        g_err.set_value("de.residency", Value::Enum("full_year_resident".into()));
        g_err.set_value("de.py.form_election", Value::Enum("pit_non".into()));
        assert!(g_err.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "de.py.form_election")
        }));
        g_err.set_value("de.residency", Value::Enum("nonresident".into()));
        g_err.set_value("de.py.form_election", Value::Enum("pit_res".into()));
        assert!(g_err.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "de.py.form_election")
        }));
    }

    #[test]
    fn ostc_guards_scope_boundaries_and_incremental_parity() {
        let mut g = setup_de_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("de.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("de.other_state_credit_claimed", Value::Bool(true));
        g.set_value("de.ostc.other_state", Value::Text("PA".into()));
        g.set_value("de.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("de.ostc.tax_paid", Value::Money(d(2_500)));

        // DE has NO reciprocity with PA -> PA is allowed
        assert_eq!(g.get_value("de.pitres.l28").as_money(), Some(d(2_148)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("de.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("de.pitnon.l45").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "de.other_state_credit_claimed")
        }));

        // Local or foreign tax emits Error + $0
        g.set_value("de.residency", Value::Enum("full_year_resident".into()));
        g.set_value("de.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("de.pitres.l28").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "de.ostc.is_local_or_foreign")
        }));

        // Territory (PR) and no-tax state (TX) emit Error + $0
        g.set_value("de.ostc.is_local_or_foreign", Value::Bool(false));
        for bad_state in ["PR", "TX", "DE"] {
            g.set_value("de.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("de.pitres.l28").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "de.ostc.other_state")
            }));
        }

        // Mixed spousal residency & SCRA military non-domicile emit Unsupported and clear cleanly
        g.set_value("de.other_state_credit_claimed", Value::Bool(false));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("de.residency", Value::Enum("part_year_resident".into()));
        g.set_value("de.nr.joint_mixed_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "de.nr.joint_mixed_residency")
        }));
        g.set_value("de.nr.joint_mixed_residency", Value::Bool(false));

        g.set_value("de.residency", Value::Enum("nonresident".into()));
        g.set_value("de.nr.active_military_non_domicile", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "de.nr.active_military_non_domicile")
        }));
        g.set_value("de.nr.active_military_non_domicile", Value::Bool(false));

        // Tier-2 PY/NR + OSTC invariants & incremental parity (mirrors assert_tier2_pynr_and_ostc_invariants_for_year)
        let mut live = setup_de_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("de.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("DE".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));
        let resident_tax = live.get_value("de.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        for res in ["nonresident", "part_year_resident", "full_year_resident"] {
            live.set_value("de.residency", Value::Enum(res.into()));
            let mut cold = live.clone();
            cold.recompute_all();
            assert_eq!(
                live.get_value("de.summary.total_tax"),
                cold.get_value("de.summary.total_tax")
            );
            assert_eq!(
                live.get_value("de.summary.agi"),
                cold.get_value("de.summary.agi")
            );
            assert_eq!(
                live.get_value("de.summary.refund_or_owed"),
                cold.get_value("de.summary.refund_or_owed")
            );
            assert!(
                !live
                    .get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // Apply OSTC NY $40k / $3k paid on FY, then clear
        live.set_value("de.other_state_credit_claimed", Value::Bool(true));
        live.set_value("de.ostc.other_state", Value::Text("NY".into()));
        live.set_value("de.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("de.ostc.tax_paid", Value::Money(d(3_000)));
        let mut cold_ostc = live.clone();
        cold_ostc.recompute_all();
        assert_eq!(
            live.get_value("de.summary.total_tax"),
            cold_ostc.get_value("de.summary.total_tax")
        );
        let net_with_ostc = live.get_value("de.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        live.set_value("de.other_state_credit_claimed", Value::Bool(false));
        let mut cold_clear = live.clone();
        cold_clear.recompute_all();
        assert_eq!(
            live.get_value("de.summary.total_tax").as_money(),
            Some(resident_tax)
        );
        assert_eq!(
            live.get_value("de.summary.total_tax"),
            cold_clear.get_value("de.summary.total_tax")
        );
    }
}
