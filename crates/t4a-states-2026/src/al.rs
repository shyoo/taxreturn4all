//! Alabama tax year 2026 module (`al` — Form 40, Form 40NR, Schedule RS / DS / CR / OC).
//!
//! Implements Tier 1 full-year resident and Tier 2 PY/NR + OSTC Alabama individual income tax
//! (`StateTaxRegime::Progressive`: `2%` / `4%` / `5%`) per `research/specs/2026/al/resident.md`,
//! `research/specs/2026/al/phase2.md`, and `crates/t4a-states-2026/params/al.toml`:
//! - Ground-up gross income (W-2 Alabama wages, taxable interest/dividends excluding U.S.
//!   obligations and AL municipal interest, Schedule C/D/E/F, alimony received, Schedule RS
//!   retirement with 100% SS/DB/military exemption and `$6,000` per-spouse age-65+ DC
//!   exclusion for `dob <= 1961-12-31`), less Part II adjustments (IRA, Keogh/SEP, early
//!   withdrawal penalty, alimony paid, SE health insurance, HSA, AL CollegeCounts 529 up to
//!   `$5,000`/`$10,000` MFJ)
//! - Form 40 Part-Year Resident (resident-period income only, full standard deduction and
//!   exemptions, prorated federal income tax deduction `round_4(max(0, al_agi) / fed_agi)`)
//! - Form 40NR Nonresident (`Line 10 = round_4(AL ATI / Everywhere ATI)` prorating standard
//!   deduction looked up on Line 12 Col B, federal income tax deduction, personal exemption,
//!   dependent exemption looked up on Line 12 Col B, and Part III Line 1 alimony paid)
//! - Schedule CR + Schedule OC Part A credit for income taxes paid to another U.S. state or
//!   territory (available to full-year and same-period part-year residents; disallowed for
//!   nonresidents, local/foreign taxes, and no-income-tax states)
//! - Sliding-scale Optional Standard Deduction (`$3,000`–`$2,500` Single/QSS, `$8,500`–`$5,000`
//!   MFJ, `$4,250`–`$2,500` MFS, `$5,200`–`$2,500` HOF)
//! - Federal Income Tax Deduction (`us.f1040.l22 + us.f8960.l17 - refundable credits`)
//! - Personal exemption (`$1,500` Single/QSS/MFS, `$3,000` MFJ/HOF) and sliding dependent
//!   exemption (`$1,000` / `$500` / `$300` per dependent by AGI)
//! - Form 40 / Form 40NR Tax Table (`< $100,000`) and Over-`$100,000` Worksheet (`$4,958`/`$4,918 + 5%`)
//! - Explicit `Unsupported` boundaries for itemized deductions (`Schedule A`, incl. IRC `§ 163(h)`
//!   car loan interest), dual part-year/nonresident status (`al.nonresident_part_year_dual`),
//!   part-year OSTC without same-period confirmation (`al.nr.part_year_same_period_ostc = false`),
//!   `al.local_tax_applicable`, MFS filing joint federal return, TY2026 Act 2026-604 overtime
//!   premium deduction (`al.overtime_deduction_2026`), TY2026 Act 2025-119 portable benefit
//!   account deduction (`al.portable_benefit_deduction_2026`), and `al.unsupported.*`.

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

/// The Alabama TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/al.toml");

const TAX_YEAR: i32 = 2026;
const RATIO_DECIMAL_PLACES: u32 = 4;
const C_F40: &str =
    "aldor.f40es.2026; aldor.filing_info.2026; aldor.f40.2025 & aldor.f40bk.2025 pp.5-16 baseline";
const C_F40NR: &str = "aldor.f40es.2026; aldor.filing_info.2026; aldor.f40nr.2025 & aldor.f40nrbk.2025 pp.4-14 baseline";
const C_SCH_CR: &str = "aldor.schcr.2025 p.1; aldor.f40_fillable.2025 Sch OC Part A; aldor.f40bk.2025 pp.10, 22 baseline";
const C_TAX: &str = "aldor.f40es.2026; aldor.filing_info.2026; aldor.f40bk.2025 pp.25-30 & aldor.f40taxtable.2025 baseline; Code of Ala. § 40-18-5";
const C_STD_DED: &str = "aldor.filing_info.2026; aldor.f40bk.2025 pp.8-9 & aldor.stdded40.2025 baseline; aldor.f40nrbk.2025 p.9; Code of Ala. § 40-18-15";
const C_FED_DED: &str = "aldor.fedinctaxded.2025; aldor.f40.2025 Line 12 & aldor.f40bk.2025 pp.5, 8, 31; aldor.f40nr.2025 Part IV baseline";
const C_SCH_RS: &str = "aldor.schrs.2025 pp.1-2 baseline; Code of Ala. § 40-18-19(a)(13)";
const C_EXEMPTIONS: &str = "aldor.filing_info.2026; aldor.f40.2025 Lines 1-4, 13-14 & aldor.f40bk.2025 pp.5-10; aldor.f40nr.2025 Part V baseline";
const C_OVERTIME_2026: &str = "aldor.overtime_act2026_604.2026 (Act 2026-604)";
const C_PORTABLE_2026: &str = "aldor.portable_benefit.2026 (Act 2025-119)";
const C_SCOPE: &str = "aldor.obbba.2026; aldor.obbba_exec.2026; aldor.overtime_act2026_604.2026; aldor.portable_benefit.2026; aldor.f40.2025, aldor.f40nr.2025 & aldor.schcr.2025 baseline";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlStatus {
    Single, // includes federal QSS per aldor.f40bk.2025 p.6 & aldor.filing_info.2026
    Mfj,
    Mfs,
    Hof,
}

impl AlStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hof,
            _ => Self::Single,
        }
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
        match ctx.get_str("al.residency").map(str::trim) {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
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
    part_year_disallowed: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("al.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("al.ostc.is_local_or_foreign");
        let foreign_code = matches!(other_upper.as_str(), "FOREIGN" | "FOR" | "XX");
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "AL"
        );
        let part_year_disallowed = residency == Residency::PartYear
            && !ctx.get("al.nr.part_year_same_period_ostc").is_absent()
            && !ctx.get_bool("al.nr.part_year_same_period_ostc");
        Self {
            residency,
            local_or_foreign_flag,
            foreign_code,
            no_tax_jurisdiction,
            part_year_disallowed,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.local_or_foreign_flag
            || self.foreign_code
            || self.no_tax_jurisdiction
            || self.part_year_disallowed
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
    fn for_status(&self, status: AlStatus) -> &[Bracket] {
        match status {
            AlStatus::Single => &self.single,
            AlStatus::Mfj => &self.mfj,
            AlStatus::Mfs => &self.mfs,
            AlStatus::Hof => &self.hoh,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTableParams {
    pub source: String,
    pub table_ceiling: Money,
    pub over_100k_base_single_mfs_hof: Money,
    pub over_100k_base_mfj: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub over_100k_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdDedTier {
    pub up_to: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Vec<StdDedTier>,
    pub single_floor: Money,
    pub mfj: Vec<StdDedTier>,
    pub mfj_floor: Money,
    pub mfs: Vec<StdDedTier>,
    pub mfs_floor: Money,
    pub hoh: Vec<StdDedTier>,
    pub hoh_floor: Money,
}

impl StandardDeductionParams {
    fn lookup(&self, status: AlStatus, agi: Money) -> Money {
        let (tiers, floor) = match status {
            AlStatus::Single => (&self.single, self.single_floor),
            AlStatus::Mfj => (&self.mfj, self.mfj_floor),
            AlStatus::Mfs => (&self.mfs, self.mfs_floor),
            AlStatus::Hof => (&self.hoh, self.hoh_floor),
        };
        for tier in tiers {
            if agi <= tier.up_to {
                return tier.amount;
            }
        }
        floor
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal_single: Money,
    pub personal_mfj: Money,
    pub personal_mfs: Money,
    pub personal_hoh: Money,
    pub dependent_agi_tier_1_max: Money,
    pub dependent_tier_1_amount: Money,
    pub dependent_agi_tier_2_max: Money,
    pub dependent_tier_2_amount: Money,
    pub dependent_tier_3_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub defined_benefit_pension_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub al_municipal_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub unemployment_exempt_rate: Rate,
    pub retirement_dc_exclusion_age_min: i32,
    pub retirement_dc_exclusion_per_taxpayer: Money,
    pub college_counts_529_max_single: Money,
    pub college_counts_529_max_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single: Money,
    pub hoh: Money,
    pub mfj: Money,
    pub mfs: Money,
}

/// Verified TY2026 Alabama tax parameters from `params/al.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub modifications: ModificationsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/al.toml"))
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
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

/// Sums Alabama-taxable W-2 wages: `box16` where `box15 == "AL"` (if populated),
/// fallback `box1` for untagged/out-of-state W-2s of full-year AL residents.
fn sum_al_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        let state = ctx.get_str(&format!("{base}.box15")).unwrap_or("").trim();
        let wages =
            if state.eq_ignore_ascii_case("AL") && !ctx.get(&format!("{base}.box16")).is_absent() {
                ctx.get_money(&format!("{base}.box16"))
            } else {
                ctx.get_money(&format!("{base}.box1"))
            };
        total += wages.non_negative();
    }
    total.round_dollars()
}

fn effective_al_wages(ctx: &EvalContext, res: Residency) -> Money {
    if !ctx.get("al.f40nr.al_wages").is_absent() {
        return ctx
            .get_money("al.f40nr.al_wages")
            .non_negative()
            .round_dollars();
    }
    match res {
        Residency::FullYear => sum_al_w2_wages(ctx),
        Residency::Nonresident => sum_state_w2_wages(ctx, "AL").non_negative().round_dollars(),
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "AL").non_negative().round_dollars()
            } else if !ctx.get("us.f1040.l1z").is_absent() {
                ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
            } else {
                sum_al_w2_wages(ctx)
            }
        }
    }
}

fn effective_al_adjustments(
    ctx: &EvalContext,
    res: Residency,
    al_wages: Money,
    al_other_income: Money,
) -> Money {
    if !ctx.get("al.f40nr.al_adjustments").is_absent() {
        return ctx
            .get_money("al.f40nr.al_adjustments")
            .non_negative()
            .round_dollars();
    }
    match res {
        Residency::FullYear => ctx.get_money("al.f40.l9"),
        Residency::Nonresident => Money::ZERO,
        Residency::PartYear => {
            let all_adj = ctx.get_money("al.f40.l9").non_negative();
            if all_adj.is_zero() {
                return Money::ZERO;
            }
            let total_income = ctx.get_money("al.f40.l8");
            if al_wages + al_other_income == total_income {
                return all_adj;
            }
            let total_wages = ctx.get_money("al.f40.l5b").non_negative();
            if total_wages <= Money::ZERO {
                return Money::ZERO;
            }
            let ratio = compute_apportionment_ratio(
                al_wages.non_negative(),
                total_wages,
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            prorate_by_ratio(all_adj, ratio, true)
        }
    }
}

/// Computes taxable 1099-R defined-contribution retirement income for `person`
/// after subtracting 100% exempt Defined Benefit / public / military retirement.
fn taxable_dc_retirement_for_person(ctx: &EvalContext, person: &str) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        if code.eq_ignore_ascii_case("G") || code.eq_ignore_ascii_case("H") {
            continue;
        }
        let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
            ctx.get_money(&format!("{base}.box2a"))
        } else {
            ctx.get_money(&format!("{base}.box1"))
        };
        total += amt.non_negative();
    }
    let db_exempt = ctx
        .get_money(&format!("al.schrs.{person}.db_exempt_amount"))
        .non_negative();
    (total - db_exempt).non_negative().round_dollars()
}

/// Evaluates Form 40 Line 17 Tax Table (`< $100,000`) and Over-`$100,000` Worksheet.
fn compute_al_tax(taxable: Money, status: AlStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.for_status(status);
    let ceiling = p.tax_table.table_ceiling;

    if taxable < ceiling {
        let dollars = taxable.round_dollars().whole_dollars().unwrap_or(0);
        if dollars < 50 {
            return Money::ZERO;
        }
        if dollars < 100 {
            return Money::from_dollars(1);
        }
        let floor_hundred = (dollars / 100) * 100;
        let midpoint = Money::from_dollars(floor_hundred + 50);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        let base = if status == AlStatus::Mfj {
            p.tax_table.over_100k_base_mfj
        } else {
            p.tax_table.over_100k_base_single_mfs_hof
        };
        let excess = (taxable - ceiling).non_negative();
        base + excess.mul_rate_dollars(p.tax_table.over_100k_rate)
    }
}

fn has_overtime_premium_trigger(ctx: &EvalContext) -> bool {
    if ctx.get_money("us.documents.w2_qualified_overtime") > Money::ZERO
        || ctx.get_money("us.sch1a.l21") > Money::ZERO
        || ctx.get_money("al.overtime_premium") > Money::ZERO
    {
        return true;
    }
    if ctx
        .query("us.overtime.*")
        .into_iter()
        .any(|(_, val)| is_active_unsupported(val))
    {
        return true;
    }
    for base in doc_bases(ctx, "w2") {
        for slot in ["a", "b", "c", "d"] {
            let code = ctx
                .get_str(&format!("{base}.box12{slot}.code"))
                .unwrap_or("")
                .trim();
            if code.eq_ignore_ascii_case("TT") {
                let amt_id = format!("{base}.box12{slot}.amount");
                if ctx.get(&amt_id).is_absent() || ctx.get_money(&amt_id) > Money::ZERO {
                    return true;
                }
            }
        }
        for (id, val) in ctx.query(&format!("{base}.box12.*.code")) {
            let code = val.as_str().unwrap_or("").trim();
            if code.eq_ignore_ascii_case("TT") {
                let amt_id = format!("{}.amount", id.trim_end_matches(".code"));
                if ctx.get(&amt_id).is_absent() || ctx.get_money(&amt_id) > Money::ZERO {
                    return true;
                }
            }
        }
    }
    false
}

/// Alabama TY2026 [`StateModule`] (`Form 40`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Alabama2026;

impl StateModule for Alabama2026 {
    fn state_code(&self) -> &str {
        "al"
    }

    fn display_name(&self) -> &str {
        "Alabama"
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
        Some("al.f40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "al.f40",
                "Form 40 — Alabama Individual Income Tax Return (Residents & Part-Year Residents)",
            ),
            StateFormMeta::new(
                "al.f40nr",
                "Form 40NR — Alabama Individual Nonresident Income Tax Return",
            ),
            StateFormMeta::new("al.schrs", "Schedule RS — Retirement Income Exclusion"),
            StateFormMeta::new("al.schds", "Schedule DS — Dependents Schedule"),
            StateFormMeta::new(
                "al.schcr",
                "Schedule CR — Credit for Taxes Paid to Other States",
            ),
            StateFormMeta::new("al.schoc", "Schedule OC — Other Available Credits (Part A)"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("al.summary.total_tax".into()),
            refund_or_owed_line: Some("al.summary.refund_or_owed".into()),
            agi_line: Some("al.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 40 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("al.f40.l30")
            .as_money()
            .unwrap_or(Money::ZERO);
        let refund = graph
            .get_value("al.f40.l35")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses carried from aldor.f40bk.2025 p.12 ("Where To File") pending 2026 Form 40.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 2401".into(),
                "Montgomery, AL 36140-0001".into(),
            ]
        } else if refund > Money::ZERO {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 154".into(),
                "Montgomery, AL 36135-0001".into(),
            ]
        } else {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 327469".into(),
                "Montgomery, AL 36132-7469".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 40 PDF export is disabled pending final 2026 Alabama DOR forms.".into(),
            "Attach Schedule W-2 and copies of all W-2, 1099-R, and 1099 statements showing Alabama tax withheld.".into(),
            "Attach a copy of federal Form 1040 (pages 1-2) and any required Alabama schedules (RS, DS).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Alabama Department of Revenue\" with your SSN and \"2026 Form 40\" on it.".into(),
            );
            attachments.push(
                "Enclose Form 40V payment voucher loose in the envelope with your payment; do not staple payment.".into(),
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
            register_income_and_schrs(g, p)?;
            register_adjustments_deductions_tax(g, p)?;
            register_ostc(g, p)?;
            register_payments_and_summary(g)?;
            register_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "al", "Alabama", C_F40, true);
        register_tier2_ostc_interview(registry, "al", "Alabama", C_SCH_CR);

        fn is_mfs(g: &Graph) -> bool {
            g.get_value("us.filing_status").as_str() == Some("mfs")
        }
        fn is_mfj(g: &Graph) -> bool {
            g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_py_or_nr(g: &Graph) -> bool {
            matches!(
                g.get_value("al.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("al.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_part_year_ostc_claimed(g: &Graph) -> bool {
            g.get_value("al.residency").as_str() == Some("part_year_resident") && is_ostc_claimed(g)
        }

        registry.register_question(
            QuestionDef::new(
                "al.nonresident_part_year_dual",
                QuestionKind::Bool,
                "al",
                "Part-year Alabama resident who also had Alabama-source income while a nonresident",
            )
            .with_topic("state_nonresident")
            .with_help("Taxpayers who were both a part-year resident and received Alabama-source income while a nonresident in the same year must file both Form 40 and Form 40NR (outside Tier 2 scope).")
            .with_condition(is_py_or_nr)
            .with_citation(C_F40NR),
        );

        registry.register_question(
            QuestionDef::new(
                "al.f40nr.al_wages",
                QuestionKind::Money,
                "al",
                "Alabama-sourced W-2 wages (Form 40NR Line 5 Col C / Form 40 PY Line 5)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Alabama-sourced W-2 wages; defaults to AL W-2 Box 16 wages (or federal W-2 wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_py_or_nr)
            .with_citation(C_F40NR),
        );

        registry.register_question(
            QuestionDef::new(
                "al.f40nr.al_other_income",
                QuestionKind::Money,
                "al",
                "Alabama-sourced non-wage gross income (Form 40NR Part I Line 9 Col C / Form 40 PY Lines 6-7)",
            )
            .with_topic("state_nonresident")
            .with_help("Alabama-sourced taxable interest, dividends, retirement distributions while a resident, Schedule C/D/E/F, and other gross income.")
            .with_condition(is_py_or_nr)
            .with_citation(C_F40NR),
        );

        registry.register_question(
            QuestionDef::new(
                "al.f40nr.al_adjustments",
                QuestionKind::Money,
                "al",
                "Alabama-sourced Part II adjustments to income (Form 40NR Part II Line 8 Col C / Form 40 PY Line 9)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Alabama-sourced Part II adjustments (excluding alimony paid on Form 40NR, which is prorated in Part III Line 1).")
            .with_condition(is_py_or_nr)
            .with_citation(C_F40NR),
        );

        registry.register_question(
            QuestionDef::new(
                "al.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "al",
                "Tax was paid to a city, county, or foreign country",
            )
            .with_topic("state_credits")
            .with_help("Alabama Schedule CR covers income taxes paid to another U.S. state or U.S. territory only; local and foreign taxes are ineligible.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_CR),
        );

        registry.register_question(
            QuestionDef::new(
                "al.nr.part_year_same_period_ostc",
                QuestionKind::Bool,
                "al",
                "Other-state return covers the same Alabama residency period (part-year Schedule CR)",
            )
            .with_topic("state_credits")
            .with_help("Part-year Alabama residents may claim Schedule CR only for income taxed by another state during the Alabama residency period.")
            .with_condition(is_part_year_ostc_claimed)
            .with_citation(C_SCH_CR),
        );

        for (fact, kind, label, help, cite, cond) in [
            (
                "al.mfs_joint_federal_return",
                QuestionKind::Bool,
                "Filing separate Alabama return while filing a joint federal return",
                "Married Filing Separate Alabama filers who filed a joint federal return must prorate Federal Income Tax Deduction by FAGI ratio (outside Tier 1 scope).",
                C_FED_DED,
                Some(is_mfs as fn(&Graph) -> bool),
            ),
            (
                "al.itemizes_deductions",
                QuestionKind::Bool,
                "Itemize deductions on Alabama Schedule A",
                "Alabama allows itemizing independently of federal Schedule A, including IRC § 163(h) car loan interest (outside Tier 1 scope).",
                C_F40,
                None,
            ),
            (
                "al.schb.non_al_muni_interest",
                QuestionKind::Money,
                "Non-Alabama state and municipal bond interest",
                "Interest from municipal obligations of states other than Alabama is taxable on Alabama Form 40 Line 6.",
                C_F40,
                None,
            ),
            (
                "al.schrs.taxpayer.db_exempt_amount",
                QuestionKind::Money,
                "Taxpayer 100% exempt pension included on Form 1099-R",
                "Taxable portion of Defined Benefit (IRC § 414(j)), Alabama TRS/ERS, federal CSRS/FERS, or military retirement included on 1099-R Box 2a (100% exempt on Schedule RS Part I).",
                C_SCH_RS,
                None,
            ),
            (
                "al.schrs.spouse.db_exempt_amount",
                QuestionKind::Money,
                "Spouse 100% exempt pension included on Form 1099-R",
                "Spouse taxable portion of Defined Benefit / public / military retirement included on 1099-R Box 2a (100% exempt on Schedule RS Part I).",
                C_SCH_RS,
                Some(is_mfj as fn(&Graph) -> bool),
            ),
            (
                "al.part2.l8.college_counts_529",
                QuestionKind::Money,
                "Alabama CollegeCounts 529 / PACT contributions",
                "Contributions up to $5,000 ($10,000 MFJ) are deductible on Form 40 Part II Line 8.",
                C_F40,
                None,
            ),
            (
                "al.overtime_premium",
                QuestionKind::Money,
                "Alabama overtime premium paid (Act 2026-604, W-2 Box 12 Code TT)",
                "TY2026-TY2028 overtime premium deduction up to $1,000 per taxpayer (guarded Unsupported pending 2026 Form 40 line assignment).",
                C_OVERTIME_2026,
                None,
            ),
            (
                "al.portable_benefit_contributions",
                QuestionKind::Money,
                "Portable benefit account contributions (Act 2025-119)",
                "Independent contractor portable benefit account contributions effective TY2026 (guarded Unsupported pending 2026 Form 40 Part II line assignment).",
                C_PORTABLE_2026,
                None,
            ),
            (
                "al.f40.l33.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2027 Alabama estimated tax",
                "Portion of overpayment credited to 2027 Alabama estimated tax (Form 40 Line 33).",
                C_F40,
                None,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "al", label)
                .with_help(help)
                .with_citation(cite);
            if let Some(cond_fn) = cond {
                q = q.with_condition(cond_fn);
            }
            registry.register_question(q);
        }
    }
}

fn register_income_and_schrs(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "al.f40.l5a",
        "Alabama income tax withheld",
        "round_dollars(sum_state_w2_withholding(\"AL\") + sum_state_1099_withholding(\"AL\"))",
        C_F40,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "AL") + sum_state_1099_withholding(ctx, "AL"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l5b",
        "Wages, salaries, tips, etc.",
        "round_dollars(sum_al_w2_wages)",
        C_F40,
        &["us.w2.*.**"],
        sum_al_w2_wages,
    )?;

    money_node(
        g,
        "al.f40.l6",
        "Interest and dividend income",
        "round_dollars(sum(1099-int.box1) + sum(1099-div.box1a) + al.schb.non_al_muni_interest)",
        C_F40,
        &[
            "us.1099-int.*.box1",
            "us.1099-div.*.box1a",
            "al.schb.non_al_muni_interest",
        ],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box1")
                + ctx.sum_money("us.1099-div.*.box1a")
                + ctx.get_money("al.schb.non_al_muni_interest"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.part1.l1",
        "Alimony received",
        "round_dollars(us.sch1.l2a)",
        C_F40,
        &["us.sch1.l2a"],
        |ctx| ctx.get_money("us.sch1.l2a").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l2",
        "Business income or (loss)",
        "round_dollars(us.schc.l31)",
        C_F40,
        &["us.schc.l31"],
        |ctx| ctx.get_money("us.schc.l31").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l3",
        "Gain or (loss) from sale of stocks, bonds, etc.",
        "round_dollars(us.schd.l16) (full gain/loss without federal $3,000 cap)",
        C_F40,
        &["us.schd.l16"],
        |ctx| ctx.get_money("us.schd.l16").round_dollars(),
    )?;

    let dc_min_age = p.modifications.retirement_dc_exclusion_age_min;
    let dc_max = p.modifications.retirement_dc_exclusion_per_taxpayer;
    money_node(
        g,
        "al.schrs.part2.l10",
        "Schedule RS Part II Line 10 taxpayer age 65+ DC retirement exclusion",
        "If taxpayer age >= 65 on Dec 31, 2026 (dob <= 1961-12-31): min(taxable_dc, $6,000); else $0",
        C_SCH_RS,
        &[
            "us.taxpayer.dob",
            "us.1099-r.*.**",
            "al.schrs.taxpayer.db_exempt_amount",
        ],
        move |ctx| {
            let eligible = ctx
                .get_date("us.taxpayer.dob")
                .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= dc_min_age);
            if !eligible {
                return Money::ZERO;
            }
            taxable_dc_retirement_for_person(ctx, "taxpayer").min(dc_max)
        },
    )?;

    money_node(
        g,
        "al.schrs.part3.l10",
        "Schedule RS Part III Line 10 spouse age 65+ DC retirement exclusion",
        "If MFJ and spouse age >= 65 on Dec 31, 2026 (dob <= 1961-12-31): min(taxable_dc, $6,000); else $0",
        C_SCH_RS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "al.schrs.spouse.db_exempt_amount",
        ],
        move |ctx| {
            if AlStatus::from_ctx(ctx) != AlStatus::Mfj {
                return Money::ZERO;
            }
            let eligible = ctx
                .get_date("us.spouse.dob")
                .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= dc_min_age);
            if !eligible {
                return Money::ZERO;
            }
            taxable_dc_retirement_for_person(ctx, "spouse").min(dc_max)
        },
    )?;

    money_node(
        g,
        "al.schrs.part4.l3",
        "Schedule RS Part IV Line 3 taxable retirement income",
        "max(0, tp_dc - part2.l10) + max(0, sp_dc - part3.l10)",
        C_SCH_RS,
        &[
            "us.filing_status",
            "us.1099-r.*.**",
            "al.schrs.taxpayer.db_exempt_amount",
            "al.schrs.spouse.db_exempt_amount",
            "al.schrs.part2.l10",
            "al.schrs.part3.l10",
        ],
        |ctx| {
            let tp_net = (taxable_dc_retirement_for_person(ctx, "taxpayer")
                - ctx.get_money("al.schrs.part2.l10"))
            .non_negative();
            let sp_net = if AlStatus::from_ctx(ctx) == AlStatus::Mfj {
                (taxable_dc_retirement_for_person(ctx, "spouse")
                    - ctx.get_money("al.schrs.part3.l10"))
                .non_negative()
            } else {
                Money::ZERO
            };
            (tp_net + sp_net).round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.part1.l4",
        "Taxable retirement income (Schedule RS Part IV Line 3)",
        "al.schrs.part4.l3",
        C_SCH_RS,
        &["al.schrs.part4.l3"],
        |ctx| ctx.get_money("al.schrs.part4.l3"),
    )?;

    money_node(
        g,
        "al.f40.part1.l5",
        "Rents, royalties, partnerships, estates, trusts",
        "round_dollars(us.sch1.l5)",
        C_F40,
        &["us.sch1.l5"],
        |ctx| ctx.get_money("us.sch1.l5").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l6",
        "Farm income or (loss)",
        "round_dollars(us.schf.l34)",
        C_F40,
        &["us.schf.l34"],
        |ctx| ctx.get_money("us.schf.l34").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l7",
        "Other taxable income (excluding Social Security and unemployment)",
        "round_dollars(us.sch1.l4 + us.sch1.l8z)",
        C_F40,
        &["us.sch1.l4", "us.sch1.l8z"],
        |ctx| (ctx.get_money("us.sch1.l4") + ctx.get_money("us.sch1.l8z")).round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l8",
        "Total other income",
        "sum(part1.l1..=l7)",
        C_F40,
        &[
            "al.f40.part1.l1",
            "al.f40.part1.l2",
            "al.f40.part1.l3",
            "al.f40.part1.l4",
            "al.f40.part1.l5",
            "al.f40.part1.l6",
            "al.f40.part1.l7",
        ],
        |ctx| {
            [
                "al.f40.part1.l1",
                "al.f40.part1.l2",
                "al.f40.part1.l3",
                "al.f40.part1.l4",
                "al.f40.part1.l5",
                "al.f40.part1.l6",
                "al.f40.part1.l7",
            ]
            .into_iter()
            .map(|id| ctx.get_money(id))
            .sum::<Money>()
        },
    )?;

    money_node(
        g,
        "al.f40.l7",
        "Other income (Page 2, Part I, Line 8)",
        "al.f40.part1.l8",
        C_F40,
        &["al.f40.part1.l8"],
        |ctx| ctx.get_money("al.f40.part1.l8"),
    )?;

    money_node(
        g,
        "al.f40.l8",
        "Total income",
        "l5b + l6 + l7",
        C_F40,
        &["al.f40.l5b", "al.f40.l6", "al.f40.l7"],
        |ctx| ctx.get_money("al.f40.l5b") + ctx.get_money("al.f40.l6") + ctx.get_money("al.f40.l7"),
    )
}

fn register_adjustments_deductions_tax(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let cap_529_single = p.modifications.college_counts_529_max_single;
    let cap_529_mfj = p.modifications.college_counts_529_max_mfj;
    money_node(
        g,
        "al.f40.part2.l16",
        "Total adjustments to income",
        "IRA + Keogh/SEP + early withdrawal penalty + alimony paid + SE health + HSA + AL CollegeCounts 529",
        C_F40,
        &[
            "us.filing_status",
            "us.sch1.l20",
            "us.sch1.l16",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l17",
            "us.sch1.l13",
            "al.part2.l8.college_counts_529",
        ],
        move |ctx| {
            let cap_529 = if AlStatus::from_ctx(ctx) == AlStatus::Mfj {
                cap_529_mfj
            } else {
                cap_529_single
            };
            let ded_529 = ctx
                .get_money("al.part2.l8.college_counts_529")
                .non_negative()
                .min(cap_529);
            (ctx.get_money("us.sch1.l20")
                + ctx.get_money("us.sch1.l16")
                + ctx.get_money("us.sch1.l18")
                + ctx.get_money("us.sch1.l19a")
                + ctx.get_money("us.sch1.l17")
                + ctx.get_money("us.sch1.l13")
                + ded_529)
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l9",
        "Total adjustments to income (Page 2, Part II, Line 16)",
        "al.f40.part2.l16",
        C_F40,
        &["al.f40.part2.l16"],
        |ctx| ctx.get_money("al.f40.part2.l16"),
    )?;

    money_node(
        g,
        "al.f40nr.l9b",
        "Everywhere Adjusted Total Income (Form 40NR Line 9 Col B)",
        "Full-year AL-basis gross income minus Part II adjustments (excluding Part III alimony paid on Form 40NR)",
        C_F40NR,
        &["al.residency", "al.f40.l8", "al.f40.l9", "us.sch1.l19a"],
        |ctx| {
            let total_income = ctx.get_money("al.f40.l8");
            let part2_all = ctx.get_money("al.f40.l9");
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                let alimony = ctx.get_money("us.sch1.l19a").non_negative().round_dollars();
                total_income - (part2_all - alimony).non_negative()
            } else {
                total_income - part2_all
            }
        },
    )?;

    let mut l9c_deps = vec![
        "al.residency",
        "al.f40.l5b",
        "al.f40.l8",
        "al.f40.l9",
        "al.f40nr.al_wages",
        "al.f40nr.al_other_income",
        "al.f40nr.al_adjustments",
        "us.f1040.l1z",
        "us.w2.*.**",
    ];
    l9c_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "al.f40nr.l9c",
        "Alabama Adjusted Total Income (Form 40NR Line 9 Col C / PY AGI)",
        "FY: l8 - l9; PY/NR: (al_wages + al_other_income) - al_adjustments",
        C_F40NR,
        &l9c_deps,
        |ctx| {
            let res = Residency::from_ctx(ctx);
            if res == Residency::FullYear {
                return ctx.get_money("al.f40.l8") - ctx.get_money("al.f40.l9");
            }
            let al_wages = effective_al_wages(ctx, res);
            let al_other = ctx.get_money("al.f40nr.al_other_income").round_dollars();
            let al_adj = effective_al_adjustments(ctx, res, al_wages, al_other);
            al_wages + al_other - al_adj
        },
    )?;

    node(
        g,
        "al.f40nr.l10",
        "Alabama percentage of Adjusted Total Income (Form 40NR Line 10 / Form 40 Line 12 ratio)",
        "FY: 1.0000; PY: clamp_unit(round_4(max(0, l9c) / fed_agi)); NR: clamp_unit(round_4(max(0, l9c) / l9b)) (1.0000 if l9c > 0 && l9b <= 0)",
        C_F40NR,
        &[
            "al.residency",
            "al.f40nr.l9b",
            "al.f40nr.l9c",
            "us.f1040.l11b",
            "us.f1040.l11a",
        ],
        |ctx| {
            let ratio = match Residency::from_ctx(ctx) {
                Residency::FullYear => Rate::ONE,
                Residency::PartYear => compute_apportionment_ratio(
                    ctx.get_money("al.f40nr.l9c"),
                    fed_agi(ctx),
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                ),
                Residency::Nonresident => {
                    let l9b = ctx.get_money("al.f40nr.l9b");
                    let l9c = ctx.get_money("al.f40nr.l9c");
                    if l9c <= Money::ZERO {
                        Rate::ZERO
                    } else if l9b <= Money::ZERO {
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio(
                            l9c,
                            l9b,
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        )
                    }
                }
            };
            Value::Rate(ratio)
        },
    )?;

    money_node(
        g,
        "al.f40nr.part3.l1c",
        "Form 40NR Part III Line 1 Col C prorated alimony paid",
        "NR: round_dollars(us.sch1.l19a * al.f40nr.l10); FY/PY: $0 (alimony paid is in Part II)",
        C_F40NR,
        &["al.residency", "us.sch1.l19a", "al.f40nr.l10"],
        |ctx| {
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                let alimony = ctx.get_money("us.sch1.l19a").non_negative().round_dollars();
                let ratio = ctx.get_rate("al.f40nr.l10").unwrap_or(Rate::ZERO);
                prorate_by_ratio(alimony, ratio, true)
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "al.f40nr.l12b",
        "All-Sources Adjusted Gross Income (Form 40NR Line 12 Col B)",
        "NR: al.f40nr.l9b - us.sch1.l19a; FY/PY: al.f40nr.l9b",
        C_F40NR,
        &["al.residency", "al.f40nr.l9b", "us.sch1.l19a"],
        |ctx| {
            let l9b = ctx.get_money("al.f40nr.l9b");
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                l9b - ctx.get_money("us.sch1.l19a").non_negative().round_dollars()
            } else {
                l9b
            }
        },
    )?;

    money_node(
        g,
        "al.f40nr.l12c",
        "Alabama Adjusted Gross Income (Form 40NR Line 12 Col C)",
        "NR: al.f40nr.l9c - al.f40nr.part3.l1c; FY/PY: al.f40nr.l9c",
        C_F40NR,
        &["al.residency", "al.f40nr.l9c", "al.f40nr.part3.l1c"],
        |ctx| {
            let l9c = ctx.get_money("al.f40nr.l9c");
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                l9c - ctx.get_money("al.f40nr.part3.l1c")
            } else {
                l9c
            }
        },
    )?;

    money_node(
        g,
        "al.f40.l10",
        "Adjusted gross income (Alabama AGI)",
        "FY: l8 - l9; PY: al.f40nr.l9c; NR: al.f40nr.l12c",
        C_F40,
        &[
            "al.residency",
            "al.f40.l8",
            "al.f40.l9",
            "al.f40nr.l9c",
            "al.f40nr.l12c",
        ],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => ctx.get_money("al.f40.l8") - ctx.get_money("al.f40.l9"),
            Residency::PartYear => ctx.get_money("al.f40nr.l9c"),
            Residency::Nonresident => ctx.get_money("al.f40nr.l12c"),
        },
    )?;

    let std_ded = p.standard_deduction.clone();
    money_node(
        g,
        "al.f40.l11",
        "Optional Standard Deduction",
        "Sliding-scale lookup (Form 40NR Line 12 Col B for NR; Form 40 Line 10 for FY/PY), prorated by al.f40nr.l10 for NR; $0 if itemizing",
        C_STD_DED,
        &[
            "al.residency",
            "us.filing_status",
            "al.f40.l10",
            "al.f40nr.l12b",
            "al.f40nr.l10",
            "al.itemizes_deductions",
        ],
        move |ctx| {
            if ctx.get_bool("al.itemizes_deductions") {
                return Money::ZERO;
            }
            let res = Residency::from_ctx(ctx);
            let status = AlStatus::from_ctx(ctx);
            let lookup_agi = if res == Residency::Nonresident {
                ctx.get_money("al.f40nr.l12b")
            } else {
                ctx.get_money("al.f40.l10")
            };
            let base = std_ded.lookup(status, lookup_agi);
            if res == Residency::Nonresident {
                let ratio = ctx.get_rate("al.f40nr.l10").unwrap_or(Rate::ZERO);
                prorate_by_ratio(base, ratio, true)
            } else {
                base
            }
        },
    )?;

    money_node(
        g,
        "al.f40.ws.fed_tax_ded.l6",
        "Federal Income Tax Deduction Worksheet Line 6",
        "max(0, (us.f1040.l22 + us.f8960.l17) - (us.f1040.l27a + us.f1040.l28 + us.f1040.l29 + us.f1040.l30 + us.sch3.l13a))",
        C_FED_DED,
        &[
            "us.f1040.l22",
            "us.f8960.l17",
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f1040.l30",
            "us.sch3.l13a",
        ],
        |ctx| {
            let gross_tax =
                ctx.get_money("us.f1040.l22") + ctx.get_money("us.f8960.l17").non_negative();
            let refundable = ctx.get_money("us.f1040.l27a")
                + ctx.get_money("us.f1040.l28")
                + ctx.get_money("us.f1040.l29")
                + ctx.get_money("us.f1040.l30")
                + ctx.get_money("us.sch3.l13a");
            (gross_tax - refundable).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l12",
        "Federal income tax deduction",
        "round_dollars(al.f40.ws.fed_tax_ded.l6 * al.f40nr.l10)",
        C_FED_DED,
        &["al.f40.ws.fed_tax_ded.l6", "al.f40nr.l10"],
        |ctx| {
            let fed_ded = ctx.get_money("al.f40.ws.fed_tax_ded.l6");
            let ratio = ctx.get_rate("al.f40nr.l10").unwrap_or(Rate::ZERO);
            prorate_by_ratio(fed_ded, ratio, true)
        },
    )?;

    let ex = p.exemptions.clone();
    money_node(
        g,
        "al.f40.l13",
        "Personal exemption",
        "$1,500 (Single/QSS/MFS) or $3,000 (MFJ/HOF), prorated by al.f40nr.l10 for NR",
        C_EXEMPTIONS,
        &["al.residency", "us.filing_status", "al.f40nr.l10"],
        move |ctx| {
            let full = match AlStatus::from_ctx(ctx) {
                AlStatus::Single => ex.personal_single,
                AlStatus::Mfj => ex.personal_mfj,
                AlStatus::Mfs => ex.personal_mfs,
                AlStatus::Hof => ex.personal_hoh,
            };
            if Residency::from_ctx(ctx) == Residency::Nonresident {
                let ratio = ctx.get_rate("al.f40nr.l10").unwrap_or(Rate::ZERO);
                prorate_by_ratio(full, ratio, true)
            } else {
                full
            }
        },
    )?;

    node(
        g,
        "al.f40.part3.l1",
        "Number of dependents (Schedule DS)",
        "us.dependents.total (fallback us.dependents.count)",
        C_EXEMPTIONS,
        &["us.dependents.total", "us.dependents.count"],
        |ctx| {
            let count = if !ctx.get("us.dependents.total").is_absent() {
                ctx.get_integer("us.dependents.total")
            } else {
                ctx.get_integer("us.dependents.count")
            };
            Value::Integer(count.max(0))
        },
    )?;

    let dep_ex = p.exemptions.clone();
    money_node(
        g,
        "al.f40.part3.l2",
        "Dependent exemption allowed",
        "part3.l1 * ($1,000 / $500 / $300 by everywhere AGI for NR or l10 for FY/PY), prorated by al.f40nr.l10 for NR",
        C_EXEMPTIONS,
        &[
            "al.residency",
            "al.f40.part3.l1",
            "al.f40.l10",
            "al.f40nr.l12b",
            "al.f40nr.l10",
        ],
        move |ctx| {
            let count = ctx.get_integer("al.f40.part3.l1").max(0);
            if count == 0 {
                return Money::ZERO;
            }
            let res = Residency::from_ctx(ctx);
            let agi = if res == Residency::Nonresident {
                ctx.get_money("al.f40nr.l12b")
            } else {
                ctx.get_money("al.f40.l10")
            };
            let per_dep = if agi <= dep_ex.dependent_agi_tier_1_max {
                dep_ex.dependent_tier_1_amount
            } else if agi <= dep_ex.dependent_agi_tier_2_max {
                dep_ex.dependent_tier_2_amount
            } else {
                dep_ex.dependent_tier_3_amount
            };
            let full = mul_money_i64(per_dep, count);
            if res == Residency::Nonresident {
                let ratio = ctx.get_rate("al.f40nr.l10").unwrap_or(Rate::ZERO);
                prorate_by_ratio(full, ratio, true)
            } else {
                full
            }
        },
    )?;

    money_node(
        g,
        "al.f40.l14",
        "Dependent exemption (Page 2, Part III, Line 2)",
        "al.f40.part3.l2",
        C_EXEMPTIONS,
        &["al.f40.part3.l2"],
        |ctx| ctx.get_money("al.f40.part3.l2"),
    )?;

    money_node(
        g,
        "al.f40.l15",
        "Total deductions",
        "l11 + l12 + l13 + l14",
        C_F40,
        &["al.f40.l11", "al.f40.l12", "al.f40.l13", "al.f40.l14"],
        |ctx| {
            ctx.get_money("al.f40.l11")
                + ctx.get_money("al.f40.l12")
                + ctx.get_money("al.f40.l13")
                + ctx.get_money("al.f40.l14")
        },
    )?;

    money_node(
        g,
        "al.f40.l16",
        "Taxable income",
        "max(0, l10 - l15)",
        C_F40,
        &["al.f40.l10", "al.f40.l15"],
        |ctx| {
            (ctx.get_money("al.f40.l10") - ctx.get_money("al.f40.l15"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let params_tax = p.clone();
    money_node(
        g,
        "al.f40.l17",
        "Income tax due",
        "Tax Table (< $100,000) or Over-$100,000 Worksheet ($4,958/$4,918 + 5%)",
        C_TAX,
        &["us.filing_status", "al.f40.l16"],
        move |ctx| {
            let status = AlStatus::from_ctx(ctx);
            let taxable = ctx.get_money("al.f40.l16");
            compute_al_tax(taxable, status, &params_tax)
        },
    )
}

fn register_ostc(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "al.schcr.l26",
        "Alabama AGI attributable to other state (Schedule CR Line 26)",
        "min(max(0, al.ostc.qualifying_income), max(0, al.f40.l10)) for eligible FY/PY ($0 otherwise)",
        C_SCH_CR,
        &[
            "al.residency",
            "al.other_state_credit_claimed",
            "al.ostc.other_state",
            "al.ostc.is_local_or_foreign",
            "al.nr.part_year_same_period_ostc",
            "al.ostc.qualifying_income",
            "al.f40.l10",
        ],
        |ctx| {
            if !ctx.get_bool("al.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("al.ostc.qualifying_income")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("al.f40.l10").non_negative())
        },
    )?;

    money_node(
        g,
        "al.schcr.col_d",
        "Tax due other state per return (Schedule CR Col D)",
        "max(0, al.ostc.tax_paid) for eligible FY/PY ($0 otherwise)",
        C_SCH_CR,
        &[
            "al.residency",
            "al.other_state_credit_claimed",
            "al.ostc.other_state",
            "al.ostc.is_local_or_foreign",
            "al.nr.part_year_same_period_ostc",
            "al.ostc.tax_paid",
        ],
        |ctx| {
            if !ctx.get_bool("al.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("al.ostc.tax_paid")
                .non_negative()
                .round_dollars()
        },
    )?;

    let params_cr = p.clone();
    money_node(
        g,
        "al.schcr.col_e",
        "Tax on other-state income using Alabama rates (Schedule CR Col E)",
        "compute_al_tax(al.schcr.l26, status, params)",
        C_SCH_CR,
        &["us.filing_status", "al.schcr.l26"],
        move |ctx| {
            let l26 = ctx.get_money("al.schcr.l26");
            if l26 <= Money::ZERO {
                return Money::ZERO;
            }
            compute_al_tax(l26, AlStatus::from_ctx(ctx), &params_cr)
        },
    )?;

    money_node(
        g,
        "al.schcr.l27",
        "Per-state Schedule CR credit (Schedule CR Col F / Line 27)",
        "min(al.schcr.col_d, al.schcr.col_e)",
        C_SCH_CR,
        &["al.schcr.col_d", "al.schcr.col_e"],
        |ctx| {
            ctx.get_money("al.schcr.col_d")
                .min(ctx.get_money("al.schcr.col_e"))
        },
    )?;

    node(
        g,
        "al.schoc.part_a.a3",
        "Other state percentage of Alabama AGI (Schedule OC Part A Line A3)",
        "clamp_unit(round_4(al.schcr.l26 / max(0, al.f40.l10)))",
        C_SCH_CR,
        &["al.schcr.l26", "al.f40.l10"],
        |ctx| {
            let ratio = compute_apportionment_ratio(
                ctx.get_money("al.schcr.l26"),
                ctx.get_money("al.f40.l10").non_negative(),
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
        "al.schoc.part_a.a4",
        "Proportional Alabama tax cap (Schedule OC Part A Line A4)",
        "round_dollars(al.f40.l17 * al.schoc.part_a.a3)",
        C_SCH_CR,
        &["al.f40.l17", "al.schoc.part_a.a3"],
        |ctx| {
            let ratio = ctx.get_rate("al.schoc.part_a.a3").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("al.f40.l17"), ratio, true)
        },
    )?;

    money_node(
        g,
        "al.schoc.part_a.a6",
        "Allowable Credit for Taxes Paid to Other States (Schedule OC Part A Line A6)",
        "min(al.schcr.l27, al.schoc.part_a.a4, al.f40.l17) for eligible FY/PY; $0 with Error/Unsupported if ineligible",
        C_SCH_CR,
        &[
            "al.residency",
            "al.other_state_credit_claimed",
            "al.ostc.other_state",
            "al.ostc.is_local_or_foreign",
            "al.nr.part_year_same_period_ostc",
            "al.schcr.l27",
            "al.schoc.part_a.a4",
            "al.f40.l17",
        ],
        |ctx| {
            if !ctx.get_bool("al.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.residency == Residency::Nonresident {
                ctx.emit_error(
                    "Alabama Schedule CR / Schedule OC Part A credit for taxes paid to another state is not available to nonresidents (Form 40NR)",
                    vec![
                        "al.other_state_credit_claimed".into(),
                        "al.residency".into(),
                    ],
                    Some(C_SCH_CR.into()),
                );
                return Money::ZERO;
            }
            if elig.part_year_disallowed {
                ctx.emit_unsupported(
                    "Alabama part-year residents may claim Schedule CR only when the other-state return covers the same Alabama residency period",
                    vec!["al.nr.part_year_same_period_ostc".into()],
                    Some(C_SCH_CR.into()),
                );
                return Money::ZERO;
            }
            if elig.local_or_foreign_flag || elig.foreign_code {
                let mut ids = vec!["al.other_state_credit_claimed".into()];
                if elig.local_or_foreign_flag {
                    ids.push("al.ostc.is_local_or_foreign".into());
                }
                if elig.foreign_code {
                    ids.push("al.ostc.other_state".into());
                }
                ctx.emit_error(
                    "Alabama Schedule CR covers income taxes paid to U.S. states or U.S. territories only; local, city, and foreign taxes are ineligible",
                    ids,
                    Some(C_SCH_CR.into()),
                );
                return Money::ZERO;
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "Alabama Schedule CR does not allow a credit for {} because it does not qualify as an eligible other-state income tax",
                        elig.other_state
                    ),
                    vec![
                        "al.ostc.other_state".into(),
                        "al.other_state_credit_claimed".into(),
                    ],
                    Some(C_SCH_CR.into()),
                );
                return Money::ZERO;
            }
            ctx.get_money("al.schcr.l27")
                .min(ctx.get_money("al.schoc.part_a.a4"))
                .min(ctx.get_money("al.f40.l17"))
                .non_negative()
        },
    )
}

fn register_payments_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    money_node(
        g,
        "al.f40.l18",
        "Net tax due Alabama",
        "max(0, al.f40.l17 - al.schoc.part_a.a6)",
        C_F40,
        &["al.f40.l17", "al.schoc.part_a.a6"],
        |ctx| {
            (ctx.get_money("al.f40.l17") - ctx.get_money("al.schoc.part_a.a6"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l21",
        "Total tax liability",
        "al.f40.l18 (additional taxes and campaign fund are $0 in Tier 1)",
        C_F40,
        &["al.f40.l18"],
        |ctx| ctx.get_money("al.f40.l18"),
    )?;

    money_node(
        g,
        "al.f40.l22",
        "Alabama income tax withheld",
        "al.f40.l5a",
        C_F40,
        &["al.f40.l5a"],
        |ctx| ctx.get_money("al.f40.l5a"),
    )?;

    money_node(
        g,
        "al.f40.l23",
        "2026 estimated tax payments and extension payments",
        "round_dollars(al.estimated_payments)",
        C_F40,
        &["al.estimated_payments"],
        |ctx| {
            ctx.get_money("al.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l27",
        "Total payments",
        "l22 + l23",
        C_F40,
        &["al.f40.l22", "al.f40.l23"],
        |ctx| ctx.get_money("al.f40.l22") + ctx.get_money("al.f40.l23"),
    )?;

    money_node(
        g,
        "al.f40.l29",
        "Adjusted total payments",
        "al.f40.l27",
        C_F40,
        &["al.f40.l27"],
        |ctx| ctx.get_money("al.f40.l27"),
    )?;

    money_node(
        g,
        "al.f40.l30",
        "Amount you owe",
        "max(0, l21 - l29)",
        C_F40,
        &["al.f40.l21", "al.f40.l29"],
        |ctx| {
            (ctx.get_money("al.f40.l21") - ctx.get_money("al.f40.l29"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l32",
        "Amount overpaid",
        "max(0, l29 - l21)",
        C_F40,
        &["al.f40.l29", "al.f40.l21"],
        |ctx| {
            (ctx.get_money("al.f40.l29") - ctx.get_money("al.f40.l21"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l33",
        "Overpayment applied to 2027 estimated tax",
        "min(l32, round_dollars(al.f40.l33.apply_to_estimated_tax))",
        C_F40,
        &["al.f40.l32", "al.f40.l33.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("al.f40.l33.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("al.f40.l32"))
        },
    )?;

    money_node(
        g,
        "al.f40.l35",
        "Refunded to you",
        "max(0, l32 - l33)",
        C_F40,
        &["al.f40.l32", "al.f40.l33"],
        |ctx| {
            (ctx.get_money("al.f40.l32") - ctx.get_money("al.f40.l33"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.summary.agi",
        "Alabama AGI summary",
        "al.f40.l10",
        C_F40,
        &["al.f40.l10"],
        |ctx| ctx.get_money("al.f40.l10"),
    )?;

    money_node(
        g,
        "al.summary.total_tax",
        "Alabama Total Tax summary",
        "al.f40.l21",
        C_F40,
        &["al.f40.l21"],
        |ctx| ctx.get_money("al.f40.l21"),
    )?;

    money_node(
        g,
        "al.summary.refund_or_owed",
        "Alabama Refund (+) or Amount Owed (-)",
        "al.f40.l29 - al.f40.l21",
        C_F40,
        &["al.f40.l29", "al.f40.l21"],
        |ctx| ctx.get_money("al.f40.l29") - ctx.get_money("al.f40.l21"),
    )
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "al.scope",
        "Alabama Tier 2 scope boundary check",
        "Validates residency values and guards Schedule A, dual part-year/nonresident status, local occupational tax, MFS joint federal return, TY2026 overtime/portable benefit deductions, and al.unsupported.*",
        C_SCOPE,
        &[
            "al.residency",
            "al.nonresident_part_year_dual",
            "al.itemizes_deductions",
            "al.local_tax_applicable",
            "us.filing_status",
            "al.mfs_joint_federal_return",
            "us.documents.w2_qualified_overtime",
            "us.sch1a.l21",
            "us.overtime.*",
            "us.w2.*.**",
            "al.overtime_premium",
            "al.portable_benefit_contributions",
            "al.unsupported.*",
            "al.estimated_payments",
            "al.schb.non_al_muni_interest",
            "al.schrs.taxpayer.db_exempt_amount",
            "al.schrs.spouse.db_exempt_amount",
            "al.part2.l8.college_counts_529",
            "al.f40.l33.apply_to_estimated_tax",
        ],
        |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("al.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("Unrecognized Alabama residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                    vec!["al.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("al.nonresident_part_year_dual") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama dual part-year resident and nonresident return (filing both Form 40 and Form 40NR) is outside Tier 2 scope",
                    vec!["al.nonresident_part_year_dual".into()],
                    Some(C_F40NR.into()),
                );
            }

            if ctx.get_bool("al.itemizes_deductions") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama Schedule A itemized deductions (Form 40 Line 11, including IRC § 163(h) car loan interest) are outside Tier 1 scope",
                    vec!["al.itemizes_deductions".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("al.local_tax_applicable") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama municipal or county occupational taxes are outside Tier 1 Form 40 scope",
                    vec!["al.local_tax_applicable".into()],
                    Some("aldor.f40bk.2025 pp.8, 19".into()),
                );
            }

            if AlStatus::from_ctx(ctx) == AlStatus::Mfs
                && ctx.get_bool("al.mfs_joint_federal_return")
            {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama MFS return with a joint federal return requires FAGI ratio allocation on Line 12 and is outside Tier 1 scope",
                    vec!["al.mfs_joint_federal_return".into()],
                    Some(C_FED_DED.into()),
                );
            }

            if has_overtime_premium_trigger(ctx) {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama TY2026-TY2028 Act 2026-604 overtime premium deduction (up to $1,000 per taxpayer, W-2 Box 12 Code TT) is outside Tier 1 scope pending 2026 Form 40 line and worksheet release",
                    vec!["al.overtime_deduction_2026".into()],
                    Some(C_OVERTIME_2026.into()),
                );
            }

            if ctx.get_money("al.portable_benefit_contributions") > Money::ZERO {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama Act 2025-119 independent contractor portable benefit account contribution deduction is outside Tier 1 scope pending 2026 Form 40 Part II line assignment",
                    vec!["al.portable_benefit_deduction_2026".into()],
                    Some(C_PORTABLE_2026.into()),
                );
            }

            for money_id in [
                "al.estimated_payments",
                "al.schb.non_al_muni_interest",
                "al.schrs.taxpayer.db_exempt_amount",
                "al.schrs.spouse.db_exempt_amount",
                "al.part2.l8.college_counts_529",
                "al.f40.l33.apply_to_estimated_tax",
                "al.overtime_premium",
                "al.portable_benefit_contributions",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_F40.into()),
                    );
                }
            }

            for (key, val) in ctx.query("al.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Alabama Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Alabama TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Alabama2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    fn setup_graph() -> Graph {
        crate::cached_fed_state_graph("al", module().as_ref()).0
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 3);
        assert_eq!(
            p.standard_deduction.single_floor,
            Money::from_dollars(2_500)
        );
        assert_eq!(p.standard_deduction.mfj_floor, Money::from_dollars(5_000));
        assert_eq!(p.exemptions.personal_single, Money::from_dollars(1_500));
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(3_000));
        assert_eq!(p.modifications.retirement_dc_exclusion_age_min, 65);

        let bad = PARAMS_TOML.replace("single_floor", "unknown_floor");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_and_dob_cutoff() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("al.f40", &Graph::new()), Some(false));

        // Worked Example 1: Single Resident ($42,000 W-2 AL, fed tax $3,000, AL WH $1,800)
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(42_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(42_000)));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_800)));
        g.set_value("us.f1040.l22", Value::Money(Money::from_dollars(3_000)));
        assert_eq!(
            g.get_value("al.f40.l10").as_money(),
            Some(Money::from_dollars(42_000))
        );
        assert_eq!(
            g.get_value("al.f40.l11").as_money(),
            Some(Money::from_dollars(2_500))
        );
        assert_eq!(
            g.get_value("al.f40.l16").as_money(),
            Some(Money::from_dollars(35_000))
        );
        assert_eq!(
            g.get_value("al.f40.l17").as_money(),
            Some(Money::from_dollars(1_713))
        );
        assert_eq!(
            g.get_value("al.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(87))
        );

        // DOB cutoff for Schedule RS $6,000 age 65+ DC exclusion:
        // dob = 1961-12-31 -> eligible ($6,000); dob = 1962-01-01 -> ineligible ($0)
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(8_000)),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 12, 31)));
        assert_eq!(
            g.get_value("al.schrs.part2.l10").as_money(),
            Some(Money::from_dollars(6_000))
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));
        assert_eq!(
            g.get_value("al.schrs.part2.l10").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn ty2026_unsupported_boundaries_and_obbba_decoupling() {
        let mut g = setup_graph();
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1955, 4, 1)));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(50_000)));

        // OBBBA IRC § 151(d)(5) senior deduction reduces federal taxable income, NOT AL AGI
        assert_eq!(
            g.get_value("al.f40.l10").as_money(),
            Some(Money::from_dollars(50_000))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        // Act 2026-604 Overtime via W-2 Box 12 Code TT triggers al.overtime_deduction_2026
        g.set_value("us.w2.0.box12a.code", Value::Text("TT".into()));
        g.set_value(
            "us.w2.0.box12a.amount",
            Value::Money(Money::from_dollars(800)),
        );
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "al.overtime_deduction_2026")
        }));

        // Clear overtime, check Act 2025-119 Portable Benefit Account trigger
        g.set_value("us.w2.0.box12a.code", Value::Absent);
        g.set_value("us.w2.0.box12a.amount", Value::Absent);
        g.set_value(
            "al.portable_benefit_contributions",
            Value::Money(Money::from_dollars(500)),
        );
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "al.portable_benefit_deduction_2026")
        }));

        // Check Schedule A itemized deductions gate
        g.set_value(
            "al.portable_benefit_contributions",
            Value::Money(Money::ZERO),
        );
        g.set_value("al.itemizes_deductions", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "al.itemizes_deductions")
        }));
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("al", module().as_ref());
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
    fn al_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/al/al-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-hoh-529-collegecounts.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-mfj-senior-deps.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-single-over-100k.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-overtime-unsupported.toml"),
                vec!["al.overtime_deduction_2026".to_string()],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2026/al/al-portable-itemized-unsupported.toml"
                ),
                vec![
                    "al.portable_benefit_deduction_2026".to_string(),
                    "al.itemizes_deductions".to_string(),
                ],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-nonresident-zero-source.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-part-year-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/al/al-resident-ostc-ny.toml"),
                vec![],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let mut unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            let mut expected_sorted = expected_unsup;
            unsup.sort();
            expected_sorted.sort();
            assert_eq!(
                unsup, expected_sorted,
                "unsupported mismatch in {}",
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
            "al.f40", "al.f40nr", "al.schrs", "al.schds", "al.schcr", "al.schoc",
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
            "al.residency",
            "al.nonresident_part_year_dual",
            "al.f40nr.al_wages",
            "al.f40nr.al_other_income",
            "al.f40nr.al_adjustments",
            "al.other_state_credit_claimed",
            "al.ostc.other_state",
            "al.ostc.qualifying_income",
            "al.ostc.tax_paid",
            "al.ostc.is_local_or_foreign",
            "al.nr.part_year_same_period_ostc",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_graph();
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("al.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("al"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"al.f40nr.al_wages"));
        assert!(!fy_facts.contains(&"al.nonresident_part_year_dual"));
        assert!(!fy_facts.contains(&"al.ostc.is_local_or_foreign"));
        assert!(!fy_facts.contains(&"al.nr.part_year_same_period_ostc"));

        g.set_value("al.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("al"), &g).unwrap();
        for q in &nr_page.questions {
            if matches!(
                q.fact.as_str(),
                "al.f40nr.al_wages"
                    | "al.f40nr.al_other_income"
                    | "al.f40nr.al_adjustments"
                    | "al.nonresident_part_year_dual"
            ) {
                assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
            }
        }
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"al.f40nr.al_wages"));
        assert!(nr_facts.contains(&"al.f40nr.al_other_income"));
        assert!(nr_facts.contains(&"al.f40nr.al_adjustments"));
        assert!(nr_facts.contains(&"al.nonresident_part_year_dual"));
        assert!(!nr_facts.contains(&"al.nr.part_year_same_period_ostc"));

        g.set_value("al.residency", Value::Enum("part_year_resident".into()));
        g.set_value("al.other_state_credit_claimed", Value::Bool(true));
        let py_ostc_page = reg.get_page(Some("al"), &g).unwrap();
        let py_ostc_facts: Vec<&str> = py_ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(py_ostc_facts.contains(&"al.ostc.is_local_or_foreign"));
        assert!(py_ostc_facts.contains(&"al.nr.part_year_same_period_ostc"));
        for q in &py_ostc_page.questions {
            if matches!(
                q.fact.as_str(),
                "al.ostc.other_state"
                    | "al.ostc.qualifying_income"
                    | "al.ostc.tax_paid"
                    | "al.ostc.is_local_or_foreign"
                    | "al.nr.part_year_same_period_ostc"
            ) {
                assert_eq!(q.topic.as_deref(), Some("state_credits"));
            }
        }
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_al_source() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 5, 10)));
        g.set_value("al.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g.get_value("al.f40nr.l9b").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("al.f40nr.l9c").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("al.f40nr.l10").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("al.f40.l16").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("al.f40.l17").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("al.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_2_nonresident_mixed_al_and_tx_w2() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1988, 6, 20)));
        g.set_value("al.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box17", Value::Money(d(1_700)));
        g.set_value("us.w2.1.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));

        assert_eq!(g.get_value("al.f40nr.l9b").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("al.f40nr.l9c").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("al.f40nr.l10").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("al.f40.l11").as_money(), Some(d(1_000)));
        assert_eq!(g.get_value("al.f40.l12").as_money(), Some(d(5_268)));
        assert_eq!(g.get_value("al.f40.l13").as_money(), Some(d(600)));
        assert_eq!(g.get_value("al.f40.l16").as_money(), Some(d(33_132)));
        assert_eq!(g.get_value("al.f40.l17").as_money(), Some(d(1_618)));
        assert_eq!(
            g.get_value("al.summary.total_tax").as_money(),
            Some(d(1_618))
        );
        assert_eq!(
            g.get_value("al.summary.refund_or_owed").as_money(),
            Some(d(82))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_3_part_year_40k_of_100k_and_fallbacks() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1991, 3, 12)));
        g.set_value("al.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));

        assert_eq!(g.get_value("al.f40.l10").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("al.f40nr.l10").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("al.f40.l11").as_money(), Some(d(2_500)));
        assert_eq!(g.get_value("al.f40.l12").as_money(), Some(d(5_268)));
        assert_eq!(g.get_value("al.f40.l13").as_money(), Some(d(1_500)));
        assert_eq!(g.get_value("al.f40.l16").as_money(), Some(d(30_732)));
        assert_eq!(g.get_value("al.f40.l17").as_money(), Some(d(1_498)));
        assert_eq!(
            g.get_value("al.summary.total_tax").as_money(),
            Some(d(1_498))
        );

        // Part-year fallback to us.f1040.l1z when no W-2 state codes exist, plus prorated Part II adjustments
        let mut g_nostate = setup_graph();
        g_nostate.set_value("us.filing_status", Value::Enum("single".into()));
        g_nostate.set_value("al.residency", Value::Enum("part_year_resident".into()));
        g_nostate.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g_nostate.set_value("us.w2.0.box1", Value::Money(d(45_000)));
        g_nostate.set_value("us.sch1.l13", Value::Money(d(3_000)));
        assert_eq!(
            g_nostate.get_value("al.f40nr.l9c").as_money(),
            Some(d(42_000))
        );
        assert_eq!(
            g_nostate.get_value("al.f40.l10").as_money(),
            Some(d(42_000))
        );
    }

    #[test]
    fn phase2_worked_example_4_resident_ostc_ny_and_precision() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1986, 9, 8)));
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.owner", Value::Text("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("al.other_state_credit_claimed", Value::Bool(true));
        g.set_value("al.ostc.other_state", Value::Text("NY".into()));
        g.set_value("al.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("al.ostc.tax_paid", Value::Money(d(3_000)));

        assert_eq!(g.get_value("al.f40.l10").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("al.f40.l12").as_money(), Some(d(13_170)));
        assert_eq!(g.get_value("al.f40.l16").as_money(), Some(d(82_830)));
        assert_eq!(g.get_value("al.f40.l17").as_money(), Some(d(4_103)));
        assert_eq!(g.get_value("al.schcr.col_e").as_money(), Some(d(1_963)));
        assert_eq!(
            g.get_value("al.schoc.part_a.a3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("al.schoc.part_a.a4").as_money(), Some(d(1_641)));
        assert_eq!(g.get_value("al.schoc.part_a.a6").as_money(), Some(d(1_641)));
        assert_eq!(g.get_value("al.f40.l18").as_money(), Some(d(2_462)));
        assert_eq!(
            g.get_value("al.summary.total_tax").as_money(),
            Some(d(2_462))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 4-decimal ROUND_HALF_UP check: 20,000 / 100,000 -> 0.2000; 1/3 -> 0.3333; 2/3 -> 0.6667
        g.set_value("us.w2.0.box1", Value::Money(d(10_000)));
        g.set_value("us.w2.0.box16", Value::Money(d(10_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(20_000)));
        g.set_value("us.w2.1.box16", Value::Money(d(20_000)));
        g.set_value("al.ostc.qualifying_income", Value::Money(d(20_000)));
        assert_eq!(
            g.get_value("al.schoc.part_a.a3").as_rate(),
            Some(Rate::decimal("0.6667").unwrap())
        );
    }

    #[test]
    fn f40nr_part3_alimony_dep_tiers_and_edge_ratios() {
        // Nonresident with $100k everywhere wages, $40k AL wages, $10k alimony paid, 1 dependent:
        // Line 9b = 100k, Line 9c = 40k, Line 10 = 0.4000;
        // Part III Line 1c = 0.4000 * 10k = $4k -> Line 12b = $90k (<= $100k => $500 dep tier),
        // Line 12c = $36k, prorated dep = 0.4000 * $500 = $200.
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("al.residency", Value::Enum("nonresident".into()));
        g.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g.set_value("us.person.0.dob", Value::Date(Date::new(2016, 4, 1)));
        g.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        g.set_value("us.sch1.l19a", Value::Money(d(10_000)));

        assert_eq!(g.get_value("al.f40nr.l9b").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("al.f40nr.l9c").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("al.f40nr.l10").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("al.f40nr.part3.l1c").as_money(), Some(d(4_000)));
        assert_eq!(g.get_value("al.f40nr.l12b").as_money(), Some(d(90_000)));
        assert_eq!(g.get_value("al.f40nr.l12c").as_money(), Some(d(36_000)));
        assert_eq!(g.get_value("al.f40.l10").as_money(), Some(d(36_000)));
        assert_eq!(g.get_value("al.f40.l14").as_money(), Some(d(200)));

        // NR with l9c > 0 and l9b <= 0 (out-of-state loss) -> Line 10 = 1.0000
        g.set_value("us.sch1.l19a", Value::Money(Money::ZERO));
        g.set_value("us.schc.l31", Value::Money(d(-120_000)));
        assert_eq!(g.get_value("al.f40nr.l9b").as_money(), Some(d(-20_000)));
        assert_eq!(g.get_value("al.f40nr.l9c").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("al.f40nr.l10").as_rate(), Some(Rate::ONE));

        // NR with negative AL ATI (l9c <= 0) -> Line 10 = 0.0000, taxable = $0, tax = $0
        g.set_value("us.schc.l31", Value::Money(Money::ZERO));
        g.set_value("al.f40nr.al_other_income", Value::Money(d(-50_000)));
        assert_eq!(g.get_value("al.f40nr.l9c").as_money(), Some(d(-10_000)));
        assert_eq!(g.get_value("al.f40nr.l10").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("al.f40.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("al.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn ostc_and_scope_guards_cover_nr_py_territories_local_foreign_and_dual() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("al.other_state_credit_claimed", Value::Bool(true));
        g.set_value("al.ostc.other_state", Value::Text("NY".into()));
        g.set_value("al.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("al.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("al.residency", Value::Enum("nonresident".into()));
        assert_eq!(
            g.get_value("al.schoc.part_a.a6").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "al.other_state_credit_claimed")
        }));

        // Part-year resident claiming OSTC is allowed by default (same-period),
        // and emits Unsupported + $0 if al.nr.part_year_same_period_ostc = false
        g.set_value("al.residency", Value::Enum("part_year_resident".into()));
        assert!(
            g.get_value("al.schoc.part_a.a6").as_money().unwrap() > Money::ZERO,
            "same-period part-year OSTC should be positive"
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        g.set_value("al.nr.part_year_same_period_ostc", Value::Bool(false));
        assert_eq!(
            g.get_value("al.schoc.part_a.a6").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "al.nr.part_year_same_period_ostc")
        }));
        g.set_value("al.nr.part_year_same_period_ostc", Value::Bool(true));

        // Full-year resident: local/foreign flag -> Error + $0
        g.set_value("al.residency", Value::Enum("full_year_resident".into()));
        g.set_value("al.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(
            g.get_value("al.schoc.part_a.a6").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "al.ostc.is_local_or_foreign")
        }));

        // FOREIGN code -> Error + $0
        g.set_value("al.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("al.ostc.other_state", Value::Text("FOREIGN".into()));
        assert_eq!(
            g.get_value("al.schoc.part_a.a6").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "al.ostc.other_state")
        }));

        // No-income-tax state (TX) -> Error + $0
        g.set_value("al.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(
            g.get_value("al.schoc.part_a.a6").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "al.ostc.other_state")
        }));

        // U.S. territory (PR) is allowed on Alabama Schedule CR
        g.set_value("al.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("al.schoc.part_a.a6").as_money(), Some(d(1_641)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Dual part-year/nonresident flag emits Unsupported
        g.set_value("al.nonresident_part_year_dual", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "al.nonresident_part_year_dual")
        }));
    }

    #[test]
    fn incremental_residency_and_ostc_toggle_parity() {
        let mut g_inc = setup_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("AL".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g_inc.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g_inc.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_inc.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        for res in [
            "full_year_resident",
            "part_year_resident",
            "nonresident",
            "full_year_resident",
        ] {
            g_inc.set_value("al.residency", Value::Enum(res.into()));
            let mut g_full = g_inc.clone();
            g_full.recompute_all();
            assert_eq!(
                g_inc.get_value("al.f40.l10"),
                g_full.get_value("al.f40.l10")
            );
            assert_eq!(
                g_inc.get_value("al.f40nr.l10"),
                g_full.get_value("al.f40nr.l10")
            );
            assert_eq!(
                g_inc.get_value("al.summary.total_tax"),
                g_full.get_value("al.summary.total_tax")
            );
            assert!(
                !g_inc
                    .get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // Toggle OSTC on/off incrementally and verify exact parity
        let resident_tax = g_inc.get_value("al.summary.total_tax").as_money().unwrap();
        g_inc.set_value("al.other_state_credit_claimed", Value::Bool(true));
        g_inc.set_value("al.ostc.other_state", Value::Text("NY".into()));
        g_inc.set_value("al.ostc.qualifying_income", Value::Money(d(40_000)));
        g_inc.set_value("al.ostc.tax_paid", Value::Money(d(3_000)));
        let with_ostc_tax = g_inc.get_value("al.summary.total_tax").as_money().unwrap();
        assert!(with_ostc_tax > Money::ZERO && with_ostc_tax < resident_tax);

        g_inc.set_value("al.other_state_credit_claimed", Value::Bool(false));
        assert_eq!(
            g_inc.get_value("al.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn scenario_smoke_helper() {
        let _ = Diagnostic::info("", vec![], None);
        let _ = Scenario::from_toml_str("");
    }
}
