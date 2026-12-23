//! Michigan tax year 2026 module (`mi` — Form MI-1040, Schedule 1, Schedule NR, Schedule W).
//!
//! Implements Tier 1 & Tier 2 Michigan individual income tax per
//! `research/specs/2026/mi/resident.md`, `research/specs/2026/mi/phase2.md`, and
//! `crates/t4a-states-2026/params/mi.toml`:
//! - Flat `4.25%` rate (`Form 446 Rev. 02-26`, `MI-1040ES 2026`, `MCL § 206.51`)
//! - `$5,900` indexed personal exemption (`Form 446 Rev. 02-26`) and `$1,500`
//!   dependent-filer exemption (`MCL § 206.30(4)`)
//! - HOH / QSS -> Single filing status mapping
//! - Schedule 1 subtractions: U.S. government obligations (`mi.sch1.l10`), 100%
//!   Social Security (`mi.sch1.l14`), Tier 2 Michigan Standard Deduction
//!   (`mi.sch1.l25`, `$20k/$40k`), and Tier 3 Michigan Standard Deduction
//!   (`mi.sch1.l26`, `$20k/$40k` reduced by `MI-1040 lines 9a + 9d` prorated by
//!   `Schedule NR Line 18` for PY/NR, and per `2025 PA 24` / `RAB 2026-1` Issue 11
//!   NOT reduced by Social Security in TY2026–2028)
//! - Schedule NR (`mi.schnr`) part-year / nonresident income allocation, positive
//!   out-of-state income subtraction (`mi.sch1.l13`), negative Col C loss addback
//!   (`mi.sch1.l4`), whole-percent exemption proration (`mi.schnr.l18` -> `mi.mi1040.l15`),
//!   non-double-subtraction rule for U.S. interest & Social Security, and interstate
//!   wage reciprocity (`IL / IN / KY / MN / OH / WI`)
//! - `MI-1040 Line 18` credit for income taxes imposed outside Michigan
//!   (`mi.mi1040.l18a` / `l18b`, whole-percent ratio for FY/PY residents, local
//!   government unit exception in reciprocal states)
//! - `30%` refundable Michigan EITC (`mi.mi1040.l28b`) and Schedule W withholding
//! - Explicit `Unsupported` boundaries pending 2026 MI-1040 / Form 4884 release:
//!   `mi.retirement_2026_cap_pending`, `mi.tips_overtime_subtraction_2026`,
//!   `mi.special_exemption_2026_pending`, `mi.disabled_veteran_2026_pending`,
//!   `mi.stillbirth_2026_pending`, `mi.nr.mixed_residency_joint`,
//!   `mi.ostc.is_canadian_province`, `mi.local_tax`, `mi.use_tax`, and `mi.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_tax, eval_proportional_ostc, is_wage_reciprocal, prorate_by_ratio,
    register_tier1_resident_interview, register_tier2_ostc_interview, sum_state_1099_withholding,
    sum_state_w2_wages, sum_state_w2_withholding,
};

/// The Michigan TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/mi.toml");

const CITE_MI1040: &str = "mi-treasury.f446.2026; mi-treasury.mi1040es.2026; mi-leg.mcl206-30.2026; mi-treasury.mi1040.2025 baseline";
const CITE_RATE: &str = "mi-treasury.f446.2026 p.1; mi-treasury.mi1040es.2026 p.3; mi-leg.mcl206-51.2026 (MCL § 206.51)";
const CITE_EXEMPTIONS: &str = "mi-treasury.f446.2026 p.1 ($5,900); mi-leg.mcl206-30.2026 (MCL § 206.30(2)-(4)); mi-treasury.mi1040.2025 lines 9a-9f baseline";
const CITE_SCH1: &str = "mi-treasury.rab2026-1.2026; mi-leg.mcl206-30.2026 (2025 PA 24); mi-treasury.schedule1.2025 & schedule1-instr.2025 pp.13-18 baseline";
const CITE_SCHNR: &str = "mi-treasury.schedule-nr.2025 lines 4-19; mi-treasury.mi1040-book.2025 p.7; mi-treasury.schedule1-instr.2025 pp.14, 18 baseline";
const CITE_OSTC: &str =
    "mi-treasury.mi1040.2025 line 18; mi-treasury.mi1040-book.2025 pp.7, 10-11 baseline";
const CITE_F4884: &str = "mi-treasury.rab2026-1.2026 Issues 2-3, Example C; mi-leg.mcl206-30.2026 (MCL § 206.30(1)(f)(iv),(10)(d))";
const CITE_EITC: &str =
    "mi-treasury.mi1040.2025 p.2 line 28 baseline; mi-treasury.mi1040-book.2025 p.11";
const CITE_PAYMENTS: &str = "mi-treasury.mi1040es.2026; mi-treasury.schedulew.2025; mi-treasury.mi1040.2025 pp.2-3 lines 31-39 baseline";
const CITE_SCOPE: &str = "mi-leg.mcl206-30.2026; mi-treasury.rab2026-1.2026; mi-treasury.mi1040-book.2025 pp.2, 5, 10-11; mi-treasury.schedule-nr.2025 p.2 baseline";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("mi.residency") {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn is_ostc_reciprocal_wage_blocked(ctx: &EvalContext) -> bool {
    ctx.get_bool("mi.other_state_credit_claimed")
        && ctx
            .get_str("mi.ostc.other_state")
            .is_some_and(|st| is_wage_reciprocal("mi", st))
        && !ctx.get_bool("mi.ostc.non_wage_income")
        && !ctx.get_bool("mi.ostc.is_local_tax")
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub primary_form: String,
    pub filing_due_date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub over: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub personal: Money,
    pub dependent_filer: Money,
    pub cpi_2026_caps_pending: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phase_in_rate_2026: Rate,
    pub tier2_tier3_std_ded_single: Money,
    pub tier2_tier3_std_ded_mfj: Money,
    pub ssa_exempt_addon_one: Money,
    pub ssa_exempt_addon_both: Money,
    pub tier3_ss_reduces_std_ded: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_gov_obligations_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportionmentParams {
    pub source: String,
    pub note: String,
    pub ratio_decimal_places: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReciprocityParams {
    pub source: String,
    pub note: String,
    pub reciprocity_states: Vec<String>,
}

/// Verified TY2026 Michigan tax parameters from `params/mi.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub exemptions: ExemptionsParams,
    pub retirement: RetirementParams,
    pub subtractions: SubtractionsParams,
    pub credits: CreditsParams,
    pub apportionment: ApportionmentParams,
    pub reciprocity: ReciprocityParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/mi.toml"))
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn is_mfj(ctx: &EvalContext) -> bool {
    ctx.get_str("us.filing_status") == Some("mfj")
}

fn doc_bases(ctx: &EvalContext, pattern: &str) -> BTreeSet<String> {
    ctx.query(pattern)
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
    for base in doc_bases(ctx, "us.1099-int.*.box3") {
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

fn key_dob(ctx: &EvalContext) -> Option<Date> {
    let tp = ctx.get_date("us.taxpayer.dob");
    if is_mfj(ctx) {
        let sp = ctx.get_date("us.spouse.dob");
        match (tp, sp) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    } else {
        tp
    }
}

fn total_taxable_retirement_benefits(ctx: &EvalContext) -> Money {
    let r1099_bases = doc_bases(ctx, "us.1099-r.*.**");
    let mfj = is_mfj(ctx);

    let tp_ira_absent = ctx.get("us.ira.taxpayer.taxable").is_absent();
    let sp_ira_absent = ctx.get("us.ira.spouse.taxable").is_absent();

    let ira_taxable = if !tp_ira_absent || !sp_ira_absent {
        let tp = ctx.get_money("us.ira.taxpayer.taxable").non_negative();
        let sp = if mfj {
            ctx.get_money("us.ira.spouse.taxable").non_negative()
        } else {
            Money::ZERO
        };
        tp + sp
    } else {
        let mut sum = Money::ZERO;
        for base in &r1099_bases {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if (owner == "taxpayer" || (mfj && owner == "spouse"))
                && ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
            {
                let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
                if matches!(code, "1" | "2" | "7" | "S") {
                    sum += ctx.get_money(&format!("{base}.box2a")).non_negative();
                }
            }
        }
        sum
    };

    let mut pension_taxable = Money::ZERO;
    for base in &r1099_bases {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if (owner == "taxpayer" || (mfj && owner == "spouse"))
            && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
        {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                pension_taxable += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    let standalone_fallback = if tp_ira_absent && sp_ira_absent && r1099_bases.is_empty() {
        ctx.get_money("us.f1040.l4b").non_negative() + ctx.get_money("us.f1040.l5b").non_negative()
    } else {
        Money::ZERO
    };

    let public = ctx
        .get_money("mi.retirement.public_benefits")
        .non_negative();
    (ira_taxable + pension_taxable + standalone_fallback).max(public)
}

fn ssa_exempt_count(ctx: &EvalContext) -> usize {
    let filer = usize::from(ctx.get_bool("mi.retirement.ssa_exempt_filer"));
    let spouse = if is_mfj(ctx) {
        usize::from(ctx.get_bool("mi.retirement.ssa_exempt_spouse"))
    } else {
        0
    };
    filer + spouse
}

fn ssa_exempt_addon(ctx: &EvalContext, p: &RetirementParams) -> Money {
    match ssa_exempt_count(ctx) {
        0 => Money::ZERO,
        1 => p.ssa_exempt_addon_one,
        _ => p.ssa_exempt_addon_both,
    }
}

fn retired_by_2013_ssa_exempt(ctx: &EvalContext) -> bool {
    (ctx.get_bool("mi.retirement.retired_by_2013_filer")
        && ctx.get_bool("mi.retirement.ssa_exempt_filer"))
        || (is_mfj(ctx)
            && ctx.get_bool("mi.retirement.retired_by_2013_spouse")
            && ctx.get_bool("mi.retirement.ssa_exempt_spouse"))
}

fn is_tier2_std_ded_eligible(dob: Option<Date>, ctx: &EvalContext) -> bool {
    let Some(d) = dob else {
        return false;
    };
    // Tier 2: born 1946-1952, or born 1953..=1960-01-01 (age >= 67 in 2026 via Jan. 1 attainment)
    // and retired by 2013-01-01 with SSA-exempt benefits.
    let d1946 = Date::new(1946, 1, 1);
    let d1952_end = Date::new(1952, 12, 31);
    let d1953 = Date::new(1953, 1, 1);
    let d1960_jan1 = Date::new(1960, 1, 1);

    (d >= d1946 && d <= d1952_end)
        || (d >= d1953 && d <= d1960_jan1 && retired_by_2013_ssa_exempt(ctx))
}

fn is_tier3_std_ded_eligible(dob: Option<Date>, ctx: &EvalContext) -> bool {
    let Some(d) = dob else {
        return false;
    };
    // Tier 3: born after 1952 and age >= 67 in 2026 (1953-01-01..=1960-01-01), non-Tier-2.
    let d1953 = Date::new(1953, 1, 1);
    let d1960_jan1 = Date::new(1960, 1, 1);
    d >= d1953 && d <= d1960_jan1 && !is_tier2_std_ded_eligible(Some(d), ctx)
}

fn tier2_potential(ctx: &EvalContext, p: &RetirementParams) -> Money {
    let dob = key_dob(ctx);
    if !is_tier2_std_ded_eligible(dob, ctx) {
        return Money::ZERO;
    }
    let base = if is_mfj(ctx) {
        p.tier2_tier3_std_ded_mfj
    } else {
        p.tier2_tier3_std_ded_single
    };
    let cap = base + ssa_exempt_addon(ctx, p);
    let available = (ctx.get_money("mi.mi1040.l12")
        - ctx.get_money("mi.sch1.l10")
        - ctx.get_money("mi.sch1.l14"))
    .non_negative();
    available.min(cap).round_dollars()
}

fn tier3_potential(ctx: &EvalContext, p: &RetirementParams) -> Money {
    let dob = key_dob(ctx);
    if !is_tier3_std_ded_eligible(dob, ctx) {
        return Money::ZERO;
    }
    let base = if is_mfj(ctx) {
        p.tier2_tier3_std_ded_mfj
    } else {
        p.tier2_tier3_std_ded_single
    };
    // Worksheet 2 Line 9/11: reduced by MI-1040 lines 9a + 9d (prorated by Schedule NR Line 18
    // for PY/NR filers); per 2025 PA 24 (MCL § 206.30(9)(e)) and RAB 2026-1 Issue 11, NOT reduced
    // by Social Security in TY2026-2028.
    let raw_exemption_reduction = ctx.get_money("mi.mi1040.l9a") + ctx.get_money("mi.mi1040.l9d");
    let exemption_reduction = if Residency::from_ctx(ctx).is_py_or_nr() {
        let ratio = ctx.get_rate("mi.schnr.l18").unwrap_or(Rate::ZERO);
        prorate_by_ratio(raw_exemption_reduction, ratio, true)
    } else {
        raw_exemption_reduction
    };
    let ss_reduction = if p.tier3_ss_reduces_std_ded {
        ctx.get_money("mi.sch1.l14")
    } else {
        Money::ZERO
    };
    let cap = (base + ssa_exempt_addon(ctx, p) - exemption_reduction - ss_reduction).non_negative();
    let available = (ctx.get_money("mi.mi1040.l12")
        - ctx.get_money("mi.sch1.l10")
        - ctx.get_money("mi.sch1.l14"))
    .non_negative();
    available.min(cap).round_dollars()
}

fn is_michigan_local_w2_triggered(ctx: &EvalContext) -> bool {
    for base in doc_bases(ctx, "us.w2.*.**") {
        let state = ctx.get_str(&format!("{base}.box15")).unwrap_or("").trim();
        if !state.eq_ignore_ascii_case("MI") {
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

fn is_active_unsupported_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

fn money_node(
    graph: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: Vec<String>,
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    graph.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps,
        move |ctx| Value::Money(compute(ctx)),
    ))
}

const RETIREMENT_INPUT_DEPS: &[&str] = &[
    "us.filing_status",
    "us.taxpayer.dob",
    "us.spouse.dob",
    "us.ira.taxpayer.taxable",
    "us.ira.spouse.taxable",
    "us.f1040.l4b",
    "us.f1040.l5b",
    "us.1099-r.*.**",
    "mi.retirement.public_benefits",
    "mi.retirement.ssa_exempt_filer",
    "mi.retirement.ssa_exempt_spouse",
    "mi.retirement.retired_by_2013_filer",
    "mi.retirement.retired_by_2013_spouse",
    "mi.retirement.police_fire_corrections",
];

fn retirement_deps() -> Vec<String> {
    RETIREMENT_INPUT_DEPS
        .iter()
        .map(|&s| s.to_string())
        .collect()
}

/// Michigan TY2026 [`StateModule`] implementing Form MI-1040, Schedule 1, and Schedule W.
#[derive(Debug, Default, Clone, Copy)]
pub struct Michigan2026;

impl StateModule for Michigan2026 {
    fn state_code(&self) -> &str {
        "mi"
    }

    fn display_name(&self) -> &str {
        "Michigan"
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
        Some("mi.mi1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "mi.mi1040",
                "Form MI-1040 — Michigan Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "mi.sch1",
                "Schedule 1 (MI-1040) — Additions and Subtractions",
            ),
            StateFormMeta::new(
                "mi.schnr",
                "Schedule NR (MI-1040) — Michigan Nonresident and Part-Year Resident Schedule",
            ),
            StateFormMeta::new("mi.f4884", "Form 4884 — Michigan Pension Schedule"),
            StateFormMeta::new(
                "mi.schedulew",
                "Schedule W — Michigan Withholding Tax Schedule",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("mi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("mi.summary.refund_or_owed".to_string()),
            agi_line: Some("mi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 MI-1040 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mi.mi1040.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses carried from mi-treasury.mi1040-book.2025 p.5 pending 2026 MI-1040 release.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Michigan Department of Treasury".into(),
                "Lansing, MI 48929".into(),
            ]
        } else {
            vec![
                "Michigan Department of Treasury".into(),
                "Lansing, MI 48956".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form MI-1040 PDF export is disabled pending 2026 MI-Treasury forms release.".into(),
            "Do not submit W-2 or 1099 forms; report Michigan withholding on Schedule W and retain copies for six years.".into(),
            "Mailing addresses carried from mi-treasury.mi1040-book.2025 pending 2026 MI-1040.".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check payable to \"State of Michigan\" with the last 4 digits of your SSN and \"2026 income tax\" on the front of the check.".into(),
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
            // Line 7: Michigan filing status (HOH & QSS file as Single)
            g.register_derived(DerivedNodeDef::new(
                "mi.mi1040.l7",
                "2026 Michigan Filing Status",
                "single if federal is single, hoh, or qss; mfj if mfj; mfs if mfs",
                vec![Citation::new(CITE_MI1040)],
                vec!["us.filing_status".into()],
                |ctx| {
                    let status = match ctx.get_str("us.filing_status").unwrap_or("single") {
                        "mfj" => "mfj",
                        "mfs" => "mfs",
                        _ => "single",
                    };
                    Value::Enum(status.to_string())
                },
            ))?;

            // Lines 9a-9f: Exemptions
            let ex = params.exemptions.clone();
            money_node(
                g,
                "mi.mi1040.l9a",
                "Personal exemptions",
                "If claimed as dependent: $0; else (1 + (mfj ? 1 : 0) + dependents) * $5,900",
                CITE_EXEMPTIONS,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.can_be_claimed_as_dependent".into(),
                    "us.dependents.total".into(),
                    "us.dependents.count".into(),
                ],
                move |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        return Money::ZERO;
                    }
                    let filers = if is_mfj(ctx) { 2i64 } else { 1i64 };
                    let deps = if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    };
                    let count = filers + deps;
                    Money::from_cents(ex.personal.cents() * count).round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l9b",
                "Special exemptions (deaf, blind, certain disabilities)",
                "$0 when count == 0; Unsupported (mi.special_exemption_2026_pending) if > 0 pending 2026 CPI table",
                CITE_EXEMPTIONS,
                vec!["mi.special_exemption_count".into()],
                |ctx| {
                    let count = ctx.get_integer("mi.special_exemption_count");
                    if count > 0 {
                        ctx.emit_unsupported(
                            "Michigan 2026 CPI-indexed special disability exemption amount (MCL § 206.30(3)(a)) is pending 2026 MI-1040 release",
                            vec!["mi.special_exemption_2026_pending".into()],
                            Some(CITE_EXEMPTIONS.into()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l9c",
                "Qualified disabled veterans",
                "$0 when count == 0; Unsupported (mi.disabled_veteran_2026_pending) if > 0 pending 2026 CPI table",
                CITE_EXEMPTIONS,
                vec!["mi.disabled_veteran_count".into()],
                |ctx| {
                    let count = ctx.get_integer("mi.disabled_veteran_count");
                    if count > 0 {
                        ctx.emit_unsupported(
                            "Michigan 2026 CPI-indexed disabled veteran exemption amount (MCL § 206.30(3)(b)) is pending 2026 MI-1040 release",
                            vec!["mi.disabled_veteran_2026_pending".into()],
                            Some(CITE_EXEMPTIONS.into()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l9d",
                "Certificates of Stillbirth",
                "$0 when count == 0; Unsupported (mi.stillbirth_2026_pending) if > 0 pending 2026 MI-1040 confirmation",
                CITE_EXEMPTIONS,
                vec!["mi.stillbirth_cert_count".into()],
                |ctx| {
                    let count = ctx.get_integer("mi.stillbirth_cert_count");
                    if count > 0 {
                        ctx.emit_unsupported(
                            "Michigan Certificate of Stillbirth exemption (MCL § 206.30(2)(c)) is guarded pending 2026 MI-1040 form confirmation",
                            vec!["mi.stillbirth_2026_pending".into()],
                            Some(CITE_EXEMPTIONS.into()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            let dep_filer_amt = params.exemptions.dependent_filer;
            money_node(
                g,
                "mi.mi1040.l9e",
                "Claimed as dependent exemption",
                "$1,500 if us.taxpayer.can_be_claimed_as_dependent, else $0",
                CITE_EXEMPTIONS,
                vec!["us.taxpayer.can_be_claimed_as_dependent".into()],
                move |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        dep_filer_amt
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l9f",
                "Total exemption allowance",
                "l9a + l9b + l9c + l9d + l9e",
                CITE_EXEMPTIONS,
                vec![
                    "mi.mi1040.l9a".into(),
                    "mi.mi1040.l9b".into(),
                    "mi.mi1040.l9c".into(),
                    "mi.mi1040.l9d".into(),
                    "mi.mi1040.l9e".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l9a")
                        + ctx.get_money("mi.mi1040.l9b")
                        + ctx.get_money("mi.mi1040.l9c")
                        + ctx.get_money("mi.mi1040.l9d")
                        + ctx.get_money("mi.mi1040.l9e"))
                    .round_dollars()
                },
            )?;

            // Line 10-12: Federal AGI & Schedule NR Allocation + Schedule 1 Additions
            money_node(
                g,
                "mi.mi1040.l10",
                "Adjusted Gross Income from U.S. Form 1040",
                "us.f1040.l11b (fallback us.f1040.l11a), rounded to whole dollars",
                CITE_MI1040,
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            // Schedule NR (Part-Year & Nonresident)
            money_node(
                g,
                "mi.schnr.l14_a",
                "Schedule NR Total Income (Col A)",
                "mi.mi1040.l10 (Federal AGI)",
                CITE_SCHNR,
                vec!["mi.mi1040.l10".into()],
                |ctx| ctx.get_money("mi.mi1040.l10").round_dollars(),
            )?;

            money_node(
                g,
                "mi.schnr.l17",
                "Schedule NR Total Income (Line 17)",
                "mi.schnr.l14_a",
                CITE_SCHNR,
                vec!["mi.schnr.l14_a".into()],
                |ctx| ctx.get_money("mi.schnr.l14_a").round_dollars(),
            )?;

            let mut schnr_l14b_deps = vec![
                "mi.residency".into(),
                "mi.nr.domicile_state".into(),
                "mi.schnr.mi_wages".into(),
                "mi.schnr.mi_other_income".into(),
            ];
            schnr_l14b_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "mi.schnr.l14_b",
                "Schedule NR Michigan Income (Col B)",
                "$0 if full-year resident; else MI wages (zeroed for IL/IN/KY/MN/OH/WI nonresidents) + mi.schnr.mi_other_income",
                CITE_SCHNR,
                schnr_l14b_deps,
                |ctx| {
                    let residency = Residency::from_ctx(ctx);
                    if !residency.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let mi_wages = if !ctx.get("mi.schnr.mi_wages").is_absent() {
                        ctx.get_money("mi.schnr.mi_wages").non_negative()
                    } else if residency == Residency::Nonresident
                        && ctx
                            .get_str("mi.nr.domicile_state")
                            .is_some_and(|st| is_wage_reciprocal("mi", st))
                    {
                        Money::ZERO
                    } else {
                        sum_state_w2_wages(ctx, "MI").non_negative()
                    };
                    let other = ctx.get_money("mi.schnr.mi_other_income");
                    (mi_wages + other).round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.schnr.l16",
                "Schedule NR Michigan Income (Line 16)",
                "mi.schnr.l14_b",
                CITE_SCHNR,
                vec!["mi.schnr.l14_b".into()],
                |ctx| ctx.get_money("mi.schnr.l14_b").round_dollars(),
            )?;

            money_node(
                g,
                "mi.schnr.l14_c",
                "Schedule NR Other State(s) Income (Col C)",
                "mi.schnr.l14_a - mi.schnr.l14_b ($0 if full-year resident)",
                CITE_SCHNR,
                vec![
                    "mi.residency".into(),
                    "mi.schnr.l14_a".into(),
                    "mi.schnr.l14_b".into(),
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("mi.schnr.l14_a") - ctx.get_money("mi.schnr.l14_b"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.schnr.l15",
                "Schedule NR Full Exemption Allowance",
                "mi.mi1040.l9f",
                CITE_SCHNR,
                vec!["mi.mi1040.l9f".into()],
                |ctx| ctx.get_money("mi.mi1040.l9f").round_dollars(),
            )?;

            let schnr_ratio_places = params.apportionment.ratio_decimal_places;
            g.register_derived(DerivedNodeDef::new(
                "mi.schnr.l18",
                "Schedule NR Exemption Percentage",
                "For PY/NR: 0.00 if l16 <= 0; 1.00 if l16 >= l17 (including l17 <= 0); else round_places(l16 / l17, 2)",
                vec![Citation::new(CITE_SCHNR)],
                vec![
                    "mi.residency".into(),
                    "mi.schnr.l16".into(),
                    "mi.schnr.l17".into(),
                ],
                move |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l16 = ctx.get_money("mi.schnr.l16");
                    let l17 = ctx.get_money("mi.schnr.l17");
                    let ratio = if l16 <= Money::ZERO {
                        Rate::ZERO
                    } else if l16 >= l17 {
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio(
                            l16,
                            l17,
                            ApportionmentRatioConfig {
                                decimal_places: schnr_ratio_places,
                                cap_at_one: true,
                            },
                        )
                    };
                    Value::Rate(ratio)
                },
            ))?;

            money_node(
                g,
                "mi.schnr.l19",
                "Schedule NR Prorated Exemption Allowance",
                "Full-Year: mi.mi1040.l9f; PY/NR: round_dollars(mi.schnr.l15 * mi.schnr.l18)",
                CITE_SCHNR,
                vec![
                    "mi.residency".into(),
                    "mi.mi1040.l9f".into(),
                    "mi.schnr.l15".into(),
                    "mi.schnr.l18".into(),
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mi.mi1040.l9f").round_dollars()
                    } else {
                        let ratio = ctx.get_rate("mi.schnr.l18").unwrap_or(Rate::ZERO);
                        prorate_by_ratio(ctx.get_money("mi.schnr.l15"), ratio, true)
                    }
                },
            )?;

            money_node(
                g,
                "mi.sch1.l4",
                "Losses attributable to other states",
                "For PY/NR: (-mi.schnr.l14_c).non_negative() when l14_c < 0, else $0",
                CITE_SCHNR,
                vec!["mi.residency".into(), "mi.schnr.l14_c".into()],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        (-ctx.get_money("mi.schnr.l14_c"))
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mi.sch1.l9",
                "Schedule 1 Total Additions",
                "mi.sch1.l4",
                CITE_SCH1,
                vec!["mi.sch1.l4".into()],
                |ctx| ctx.get_money("mi.sch1.l4").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l11",
                "Additions from Schedule 1, line 9",
                "mi.sch1.l9",
                CITE_MI1040,
                vec!["mi.sch1.l9".into()],
                |ctx| ctx.get_money("mi.sch1.l9").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l12",
                "Total income before subtractions",
                "mi.mi1040.l10 + mi.mi1040.l11",
                CITE_MI1040,
                vec!["mi.mi1040.l10".into(), "mi.mi1040.l11".into()],
                |ctx| (ctx.get_money("mi.mi1040.l10") + ctx.get_money("mi.mi1040.l11")).round_dollars(),
            )?;

            // Schedule 1 Subtractions & Form 4884 boundaries
            let us_gov_rate = params.subtractions.us_gov_obligations_exempt_rate;
            money_node(
                g,
                "mi.sch1.l10",
                "Income from U.S. government obligations",
                "Full-Year: 100% of us.1099-int.*.box3 included in AGI; PY/NR: mi.schnr.mi_us_interest (avoiding double subtraction)",
                CITE_SCH1,
                vec![
                    "mi.residency".into(),
                    "mi.schnr.mi_us_interest".into(),
                    "us.1099-int.*.box3".into(),
                    "us.1099-int.*.box12".into(),
                    "us.1099-int.*.is_interest_net_of_premium".into(),
                    "us.1099-int.*.is_amortization_elected".into(),
                    "us.1099-int.*.previously_reported_interest".into(),
                ],
                move |ctx| {
                    let interest = if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mi.schnr.mi_us_interest").non_negative()
                    } else {
                        sum_us_treasury_interest(ctx)
                    };
                    interest.mul_rate(us_gov_rate).round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.sch1.l13",
                "Income attributable to another state",
                "For PY/NR: mi.schnr.l14_c.non_negative() when l14_c > 0, else $0",
                CITE_SCHNR,
                vec!["mi.residency".into(), "mi.schnr.l14_c".into()],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mi.schnr.l14_c")
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let ss_rate = params.subtractions.social_security_exempt_rate;
            money_node(
                g,
                "mi.sch1.l14",
                "Taxable Social Security benefits",
                "Full-Year: 100% of us.f1040.l6b; PY/NR: mi.schnr.mi_social_security (avoiding double subtraction)",
                CITE_SCH1,
                vec![
                    "mi.residency".into(),
                    "mi.schnr.mi_social_security".into(),
                    "us.f1040.l6b".into(),
                    "mi.active_duty_military_pay".into(),
                ],
                move |ctx| {
                    if ctx.get_money("mi.active_duty_military_pay") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Michigan active-duty military pay subtraction (Schedule 1 Line 14) is outside Tier 1 scope pending 2026 Schedule 1",
                            vec!["mi.active_duty_military_pay".into()],
                            Some(CITE_SCH1.into()),
                        );
                    }
                    let ss = if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("mi.schnr.mi_social_security")
                    } else {
                        ctx.get_money("us.f1040.l6b")
                    };
                    ss.non_negative().mul_rate(ss_rate).round_dollars()
                },
            )?;

            let mut election_deps = retirement_deps();
            election_deps.extend([
                "mi.residency".into(),
                "mi.schnr.l18".into(),
                "mi.mi1040.l12".into(),
                "mi.sch1.l10".into(),
                "mi.sch1.l14".into(),
                "mi.mi1040.l9a".into(),
                "mi.mi1040.l9d".into(),
            ]);

            let ret_t2 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l25",
                "Tier 2 Michigan Standard Deduction",
                "Worksheet 2 Line 7 if key person born 1946-1952 (or pre-2013 SSA-exempt retiree age >= 67)",
                CITE_SCH1,
                election_deps.clone(),
                move |ctx| tier2_potential(ctx, &ret_t2),
            )?;

            let ret_t3 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l26",
                "Tier 3 Michigan Standard Deduction",
                "Worksheet 2 Line 11 reduced by lines 9a + 9d (NOT reduced by Social Security for TY2026-2028 per 2025 PA 24 & RAB 2026-1)",
                CITE_SCH1,
                election_deps.clone(),
                move |ctx| {
                    if !tier2_potential(ctx, &ret_t3).is_zero() {
                        return Money::ZERO;
                    }
                    tier3_potential(ctx, &ret_t3)
                },
            )?;

            money_node(
                g,
                "mi.sch1.l27",
                "Retirement / Pension Benefits Subtraction (Form 4884)",
                "$0 when qualifying retirement benefits == $0; Unsupported (mi.retirement_2026_cap_pending) if > $0 pending 2026 CPI caps",
                CITE_F4884,
                election_deps,
                |ctx| {
                    if total_taxable_retirement_benefits(ctx) > Money::ZERO {
                        ctx.emit_unsupported(
                            "Michigan 2026 Form 4884 CPI-indexed retirement/pension caps (MCL § 206.30(1)(f)(iv), RAB 2026-1 Example C) are not yet published by MI-Treasury",
                            vec!["mi.retirement_2026_cap_pending".into()],
                            Some(CITE_F4884.into()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "mi.sch1.l28",
                "Dividend / Interest / Capital Gains Deduction (born prior to 1946)",
                "$0 when dob >= 1946-01-01 or $0 investment income; Unsupported (mi.retirement_2026_cap_pending) otherwise pending 2026 CPI cap",
                CITE_F4884,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.dob".into(),
                    "us.spouse.dob".into(),
                    "us.f1040.l2b".into(),
                    "us.f1040.l3b".into(),
                    "us.f1040.l7a".into(),
                ],
                |ctx| {
                    let Some(dob) = key_dob(ctx) else {
                        return Money::ZERO;
                    };
                    if dob >= Date::new(1946, 1, 1) {
                        return Money::ZERO;
                    }
                    let inv_income = ctx.get_money("us.f1040.l2b").non_negative()
                        + ctx.get_money("us.f1040.l3b").non_negative()
                        + ctx.get_money("us.f1040.l7a").non_negative();
                    if inv_income > Money::ZERO {
                        ctx.emit_unsupported(
                            "Michigan 2026 CPI-indexed pre-1946 investment income deduction cap (MCL § 206.30(1)(p)) is not yet published by MI-Treasury",
                            vec!["mi.retirement_2026_cap_pending".into()],
                            Some(CITE_F4884.into()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "mi.sch1.l31",
                "Schedule 1 Total Subtractions",
                "l10 + l13 + l14 + l25 + l26 + l27 + l28",
                CITE_SCH1,
                vec![
                    "mi.sch1.l10".into(),
                    "mi.sch1.l13".into(),
                    "mi.sch1.l14".into(),
                    "mi.sch1.l25".into(),
                    "mi.sch1.l26".into(),
                    "mi.sch1.l27".into(),
                    "mi.sch1.l28".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.sch1.l10")
                        + ctx.get_money("mi.sch1.l13")
                        + ctx.get_money("mi.sch1.l14")
                        + ctx.get_money("mi.sch1.l25")
                        + ctx.get_money("mi.sch1.l26")
                        + ctx.get_money("mi.sch1.l27")
                        + ctx.get_money("mi.sch1.l28"))
                    .round_dollars()
                },
            )?;

            // MI-1040 Lines 13-25
            money_node(
                g,
                "mi.mi1040.l13",
                "Subtractions from Schedule 1, line 31",
                "mi.sch1.l31",
                CITE_MI1040,
                vec!["mi.sch1.l31".into()],
                |ctx| ctx.get_money("mi.sch1.l31").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l14",
                "Income subject to tax",
                "max(0, mi.mi1040.l12 - mi.mi1040.l13)",
                CITE_MI1040,
                vec!["mi.mi1040.l12".into(), "mi.mi1040.l13".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l12") - ctx.get_money("mi.mi1040.l13"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l15",
                "Exemption allowance",
                "mi.schnr.l19 (full mi.mi1040.l9f for full-year residents; prorated by Schedule NR Line 18 for PY/NR)",
                CITE_MI1040,
                vec!["mi.schnr.l19".into()],
                |ctx| ctx.get_money("mi.schnr.l19").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l16",
                "Taxable income",
                "max(0, mi.mi1040.l14 - mi.mi1040.l15)",
                CITE_MI1040,
                vec!["mi.mi1040.l14".into(), "mi.mi1040.l15".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l14") - ctx.get_money("mi.mi1040.l15"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let flat_rate = params.flat_tax.rate;
            money_node(
                g,
                "mi.mi1040.l17",
                "Michigan Income Tax",
                "eval_flat_tax(mi.mi1040.l16, 4.25%).round_dollars()",
                CITE_RATE,
                vec!["mi.mi1040.l16".into()],
                move |ctx| eval_flat_tax(ctx.get_money("mi.mi1040.l16"), flat_rate).round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l18a",
                "Income tax imposed by government units outside Michigan",
                "max(0, mi.ostc.tax_paid) when claimed by FY/PY resident for an eligible non-Canadian tax; else $0",
                CITE_OSTC,
                vec![
                    "mi.residency".into(),
                    "mi.other_state_credit_claimed".into(),
                    "mi.ostc.other_state".into(),
                    "mi.ostc.non_wage_income".into(),
                    "mi.ostc.is_local_tax".into(),
                    "mi.ostc.is_canadian_province".into(),
                    "mi.ostc.tax_paid".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("mi.other_state_credit_claimed")
                        || Residency::from_ctx(ctx) == Residency::Nonresident
                        || ctx.get_bool("mi.ostc.is_canadian_province")
                        || is_ostc_reciprocal_wage_blocked(ctx)
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("mi.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let ostc_ratio_places = params.apportionment.ratio_decimal_places;
            money_node(
                g,
                "mi.mi1040.l18b",
                "Allowable credit for income tax imposed outside Michigan",
                "Full-Year / Part-Year only: min(l18a, round_dollars(l17 * clamp_unit(round_places(qualifying_income / l14, 2))), l17); $0 with Error for nonresidents or reciprocal-state non-local wages",
                CITE_OSTC,
                vec![
                    "mi.residency".into(),
                    "mi.other_state_credit_claimed".into(),
                    "mi.ostc.other_state".into(),
                    "mi.ostc.non_wage_income".into(),
                    "mi.ostc.is_local_tax".into(),
                    "mi.ostc.is_canadian_province".into(),
                    "mi.ostc.qualifying_income".into(),
                    "mi.mi1040.l14".into(),
                    "mi.mi1040.l17".into(),
                    "mi.mi1040.l18a".into(),
                ],
                move |ctx| {
                    if !ctx.get_bool("mi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        ctx.emit_error(
                            "Michigan credit for income tax imposed outside Michigan (MI-1040 Line 18) is only available to full-year and part-year Michigan residents, not nonresidents",
                            vec![
                                "mi.other_state_credit_claimed".into(),
                                "mi.residency".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                        return Money::ZERO;
                    }
                    if ctx.get_bool("mi.ostc.is_canadian_province") {
                        return Money::ZERO;
                    }
                    if is_ostc_reciprocal_wage_blocked(ctx) {
                        ctx.emit_error(
                            "Michigan MI-1040 Line 18 does not allow a credit for state income taxes paid on wages earned in reciprocal-agreement states (IL, IN, KY, MN, OH, WI) unless the income is non-wage or paid to a local government unit",
                            vec![
                                "mi.ostc.other_state".into(),
                                "mi.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                        return Money::ZERO;
                    }
                    let qual = ctx
                        .get_money("mi.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars();
                    let home_base = ctx.get_money("mi.mi1040.l14");
                    let home_tax = ctx.get_money("mi.mi1040.l17");
                    let tax_paid = ctx.get_money("mi.mi1040.l18a");
                    let ostc = eval_proportional_ostc(
                        qual,
                        home_base,
                        home_tax,
                        tax_paid,
                        OstcRatioConfig {
                            decimal_places: ostc_ratio_places,
                            round_credit_to_dollars: true,
                        },
                    );
                    ostc.credit.round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l21",
                "Income Tax after nonrefundable credits",
                "max(0, mi.mi1040.l17 - mi.mi1040.l18b)",
                CITE_MI1040,
                vec!["mi.mi1040.l17".into(), "mi.mi1040.l18b".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l17") - ctx.get_money("mi.mi1040.l18b"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l25",
                "Total Tax Liability",
                "mi.mi1040.l21",
                CITE_MI1040,
                vec!["mi.mi1040.l21".into()],
                |ctx| ctx.get_money("mi.mi1040.l21").round_dollars(),
            )?;

            // Refundable Credits & Payments (Lines 28a-39)
            money_node(
                g,
                "mi.mi1040.l28a",
                "Federal Earned Income Tax Credit",
                "us.f1040.l27a",
                CITE_EITC,
                vec!["us.f1040.l27a".into()],
                |ctx| ctx.get_money("us.f1040.l27a").non_negative().round_dollars(),
            )?;

            let eitc_rate = params.credits.eitc_rate;
            money_node(
                g,
                "mi.mi1040.l28b",
                "Michigan Earned Income Tax Credit",
                "30% of Federal EIC (mi.mi1040.l28a), rounded to whole dollars",
                CITE_EITC,
                vec!["mi.mi1040.l28a".into()],
                move |ctx| {
                    ctx.get_money("mi.mi1040.l28a")
                        .mul_rate(eitc_rate)
                        .round_dollars()
                },
            )?;

            let mut l31_deps = Vec::new();
            l31_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l31_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "mi.mi1040.l31",
                "Michigan tax withheld (Schedule W)",
                "Sum of W-2 Box 17 + 1099/W-2G withholding where state = \"MI\", rounded to whole dollars",
                CITE_PAYMENTS,
                l31_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "MI") + sum_state_1099_withholding(ctx, "MI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l32",
                "Estimated tax, extension, & 2025 credit forward",
                "mi.estimated_payments",
                CITE_PAYMENTS,
                vec!["mi.estimated_payments".into()],
                |ctx| {
                    ctx.get_money("mi.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l34",
                "Total refundable credits and payments",
                "l28b + l31 + l32",
                CITE_PAYMENTS,
                vec![
                    "mi.mi1040.l28b".into(),
                    "mi.mi1040.l31".into(),
                    "mi.mi1040.l32".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l28b")
                        + ctx.get_money("mi.mi1040.l31")
                        + ctx.get_money("mi.mi1040.l32"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l36",
                "You Owe",
                "max(0, mi.mi1040.l25 - mi.mi1040.l34)",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l25".into(), "mi.mi1040.l34".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l25") - ctx.get_money("mi.mi1040.l34"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l37",
                "Overpayment",
                "max(0, mi.mi1040.l34 - mi.mi1040.l25)",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l34".into(), "mi.mi1040.l25".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l34") - ctx.get_money("mi.mi1040.l25"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l39",
                "Refund",
                "mi.mi1040.l37",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l37".into()],
                |ctx| ctx.get_money("mi.mi1040.l37").round_dollars(),
            )?;

            // Summary nodes
            money_node(
                g,
                "mi.summary.agi",
                "Michigan AGI summary",
                "mi.mi1040.l10",
                CITE_MI1040,
                vec!["mi.mi1040.l10".into()],
                |ctx| ctx.get_money("mi.mi1040.l10"),
            )?;

            money_node(
                g,
                "mi.summary.total_tax",
                "Michigan Total Tax summary",
                "mi.mi1040.l25",
                CITE_MI1040,
                vec!["mi.mi1040.l25".into()],
                |ctx| ctx.get_money("mi.mi1040.l25"),
            )?;

            money_node(
                g,
                "mi.summary.refund_or_owed",
                "Michigan Refund (+) or Amount Owed (-)",
                "mi.mi1040.l34 - mi.mi1040.l25",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l34".into(), "mi.mi1040.l25".into()],
                |ctx| ctx.get_money("mi.mi1040.l34") - ctx.get_money("mi.mi1040.l25"),
            )?;

            // Scope guard
            g.register_derived(DerivedNodeDef::new(
                "mi.scope",
                "Michigan Tier 2 scope boundary check",
                "Emits Unsupported for unrecognized residency, mixed-residency MFJ Worksheet 6, Canadian Form 777 OSTC, City Income Tax, tips/overtime subtraction (MCL § 206.30(1)(ee)), SE tax addback, use tax, or mi.unsupported.*",
                vec![Citation::new(CITE_SCOPE)],
                vec![
                    "mi.residency".into(),
                    "mi.nr.mixed_residency_joint".into(),
                    "mi.local_tax_applicable".into(),
                    "mi.other_state_credit_claimed".into(),
                    "mi.ostc.is_canadian_province".into(),
                    "us.sch1a.l13".into(),
                    "us.sch1a.l21".into(),
                    "us.sch1.l15".into(),
                    "us.w2.*.**".into(),
                    "mi.use_tax".into(),
                    "mi.estimated_payments".into(),
                    "mi.active_duty_military_pay".into(),
                    "mi.retirement.public_benefits".into(),
                    "mi.special_exemption_count".into(),
                    "mi.disabled_veteran_count".into(),
                    "mi.stillbirth_cert_count".into(),
                    "mi.unsupported.*".into(),
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("mi.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Unrecognized Michigan residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["mi.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if Residency::from_ctx(ctx).is_py_or_nr()
                        && ctx.get_bool("mi.nr.mixed_residency_joint")
                    {
                        ctx.emit_unsupported(
                            "Michigan mixed-residency joint return (Schedule NR Worksheet 6) is outside Tier 2 scope",
                            vec!["mi.nr.mixed_residency_joint".into()],
                            Some(CITE_SCHNR.into()),
                        );
                    }

                    if ctx.get_bool("mi.local_tax_applicable") || is_michigan_local_w2_triggered(ctx)
                    {
                        ctx.emit_unsupported(
                            "Michigan City Income Tax (e.g., City of Detroit Forms 5118/5119/5120) is outside Tier 1/Tier 2 scope",
                            vec!["mi.local_tax".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("mi.other_state_credit_claimed")
                        && ctx.get_bool("mi.ostc.is_canadian_province")
                    {
                        ctx.emit_unsupported(
                            "Michigan credit for income taxes paid to a Canadian province (Form 777 and federal Form 1116 excess rule) is outside Tier 2 scope",
                            vec!["mi.ostc.is_canadian_province".into()],
                            Some(CITE_OSTC.into()),
                        );
                    }

                    if ctx.get_money("us.sch1a.l13") > Money::ZERO
                        || ctx.get_money("us.sch1a.l21") > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Michigan TY2026-2028 IRC § 224 tips and IRC § 225 overtime subtraction (MCL § 206.30(1)(ee)) is outside Tier 1 scope pending 2026 Schedule 1 release",
                            vec!["mi.tips_overtime_subtraction_2026".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("us.sch1.l15") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Michigan Schedule 1 Line 2 addback of federal self-employment tax deduction is outside Tier 1 scope",
                            vec!["us.sch1.l15".into()],
                            Some("mi-treasury.schedule1-instr.2025 p.13, Line 2".into()),
                        );
                    }

                    if !ctx.get_money("mi.use_tax").is_zero() {
                        ctx.emit_unsupported(
                            "Michigan Use Tax (MI-1040 Line 24 / Worksheet 1) is outside Tier 1 scope",
                            vec!["mi.use_tax".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    for money_id in [
                        "mi.use_tax",
                        "mi.estimated_payments",
                        "mi.active_duty_military_pay",
                        "mi.retirement.public_benefits",
                    ] {
                        if ctx.get_money(money_id).is_negative() {
                            ctx.emit_error(
                                format!("{money_id} cannot be negative"),
                                vec![money_id.into()],
                                Some(CITE_MI1040.into()),
                            );
                        }
                    }

                    for count_id in [
                        "mi.special_exemption_count",
                        "mi.disabled_veteran_count",
                        "mi.stillbirth_cert_count",
                    ] {
                        if ctx.get_integer(count_id) < 0 {
                            ctx.emit_error(
                                format!("{count_id} cannot be negative"),
                                vec![count_id.into()],
                                Some(CITE_EXEMPTIONS.into()),
                            );
                        }
                    }

                    for (key, val) in ctx.query("mi.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Michigan Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.into()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            ))?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let params = Params::load();
        register_tier1_resident_interview(registry, "mi", "Michigan", &params.regime.source, true);
        register_tier2_ostc_interview(registry, "mi", "Michigan", CITE_OSTC);

        registry.register_question(
            QuestionDef::new(
                "mi.ostc.non_wage_income",
                QuestionKind::Bool,
                "mi",
                "Other-state income from IL, IN, KY, MN, OH, or WI is non-wage income (business/rental)",
            )
            .with_help("Reciprocal agreements with IL, IN, KY, MN, OH, and WI bar MI-1040 Line 18 credits on state wage tax, not non-wage income.")
            .with_condition(|g| g.get_value("mi.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.ostc.is_local_tax",
                QuestionKind::Bool,
                "mi",
                "Other-state tax was paid to a local government unit outside Michigan",
            )
            .with_help("Local government income taxes outside Michigan (even in reciprocal states such as Ohio cities) qualify for MI-1040 Line 18.")
            .with_condition(|g| g.get_value("mi.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.ostc.is_canadian_province",
                QuestionKind::Bool,
                "mi",
                "Claiming MI-1040 Line 18 credit for income tax paid to a Canadian province (Form 777)",
            )
            .with_condition(|g| g.get_value("mi.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.nr.domicile_state",
                QuestionKind::Text,
                "mi",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS code of your domicile state (triggers IL/IN/KY/MN/OH/WI wage reciprocity when set).")
            .with_condition(|g| g.get_value("mi.residency").as_str() == Some("nonresident"))
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.nr.mixed_residency_joint",
                QuestionKind::Bool,
                "mi",
                "Joint return with one full-year Michigan resident spouse and one part-year or nonresident spouse (Worksheet 6)",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("mi.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.schnr.mi_wages",
                QuestionKind::Money,
                "mi",
                "Michigan-attributable W-2 wages (Schedule NR Line 5 Col B)",
            )
            .with_help("Override for Michigan-portion wages; defaults to W-2s with Box 15 = MI (zeroed for IL/IN/KY/MN/OH/WI nonresidents).")
            .with_condition(|g| {
                matches!(
                    g.get_value("mi.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.schnr.mi_other_income",
                QuestionKind::Money,
                "mi",
                "Net Michigan-attributable non-wage income minus MI-attributable adjustments (Schedule NR Lines 6-13 Col B)",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("mi.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.schnr.mi_us_interest",
                QuestionKind::Money,
                "mi",
                "Michigan-attributable U.S. government bond interest not excluded on Schedule 1 Line 13",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("mi.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.schnr.mi_social_security",
                QuestionKind::Money,
                "mi",
                "Michigan-attributable taxable Social Security not excluded on Schedule 1 Line 13",
            )
            .with_condition(|g| {
                matches!(
                    g.get_value("mi.residency").as_str(),
                    Some("part_year_resident" | "nonresident")
                )
            })
            .with_citation(CITE_SCHNR),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.special_exemption_count",
                QuestionKind::Count,
                "mi",
                "Special disability exemptions (deaf, blind, paraplegic, quadriplegic, hemiplegic, totally/permanently disabled)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.disabled_veteran_count",
                QuestionKind::Count,
                "mi",
                "Qualified disabled veteran exemptions (Line 9c)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.stillbirth_cert_count",
                QuestionKind::Count,
                "mi",
                "Certificates of Stillbirth exemptions (Line 9d)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.active_duty_military_pay",
                QuestionKind::Money,
                "mi",
                "Active-duty U.S. Armed Forces military pay included in AGI (Schedule 1 Line 14)",
            )
            .with_citation(&params.subtractions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.public_benefits",
                QuestionKind::Money,
                "mi",
                "Qualifying federal civil service / Michigan state & local public retirement benefits (Form 4884)",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.ssa_exempt_filer",
                QuestionKind::Bool,
                "mi",
                "Taxpayer received retirement benefits from SSA-exempt governmental employment",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.ssa_exempt_spouse",
                QuestionKind::Bool,
                "mi",
                "Spouse received retirement benefits from SSA-exempt governmental employment",
            )
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.retired_by_2013_filer",
                QuestionKind::Bool,
                "mi",
                "Taxpayer retired as of Jan. 1, 2013 with SSA-exempt benefits",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.retired_by_2013_spouse",
                QuestionKind::Bool,
                "mi",
                "Spouse retired as of Jan. 1, 2013 with SSA-exempt benefits",
            )
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.police_fire_corrections",
                QuestionKind::Bool,
                "mi",
                "Qualified fire, police, or county corrections retiree (Form 4884 Line 6a)",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.use_tax",
                QuestionKind::Money,
                "mi",
                "Michigan Use Tax owed (MI-1040 Line 24)",
            )
            .with_citation(CITE_SCOPE),
        );
    }
}

/// Builds the Michigan TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Michigan2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("mi", module().as_ref());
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
            let val = graph.get_value(line_id);
            let exp_trimmed = expected_str.trim();
            let matched = val.to_scenario_string().as_deref() == Some(exp_trimmed)
                || val.to_display_string().as_deref() == Some(exp_trimmed)
                || matches!(
                    (val.as_money(), exp_trimmed.parse::<Money>()),
                    (Some(a), Ok(e)) if a == e
                )
                || matches!(
                    (val.as_integer(), exp_trimmed.parse::<i64>()),
                    (Some(a), Ok(e)) if a == e
                );
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_verify_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.flat_tax.rate, Rate::percent("4.25").unwrap());
        assert_eq!(p.exemptions.personal, Money::from_dollars(5_900));
        assert_eq!(p.exemptions.dependent_filer, Money::from_dollars(1_500));
        assert!(p.exemptions.cpi_2026_caps_pending);
        assert_eq!(
            p.retirement.phase_in_rate_2026,
            Rate::percent("100").unwrap()
        );
        assert!(!p.retirement.tier3_ss_reduces_std_ded);
        assert_eq!(p.credits.eitc_rate, Rate::percent("30").unwrap());
        assert_eq!(p.apportionment.ratio_decimal_places, 2);
        assert_eq!(
            p.reciprocity.reciprocity_states,
            vec!["il", "in", "ky", "mn", "oh", "wi"]
        );
        assert_eq!(
            p.reciprocity.reciprocity_states,
            t4a_states_common::reciprocal_states("mi")
        );

        let bad = PARAMS_TOML.replace("eitc_rate", "eitc_ratee");
        assert!(Params::parse(&bad).is_err());
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_mi_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"mi.schnr".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "mi.residency",
            "mi.nr.domicile_state",
            "mi.nr.mixed_residency_joint",
            "mi.schnr.mi_wages",
            "mi.schnr.mi_other_income",
            "mi.schnr.mi_us_interest",
            "mi.schnr.mi_social_security",
            "mi.other_state_credit_claimed",
            "mi.ostc.other_state",
            "mi.ostc.qualifying_income",
            "mi.ostc.tax_paid",
            "mi.ostc.non_wage_income",
            "mi.ostc.is_local_tax",
            "mi.ostc.is_canadian_province",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_mi_source() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));

        assert_eq!(g.get_value("mi.schnr.l14_b").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.schnr.l14_c").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("mi.schnr.l18").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("mi.mi1040.l15").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.mi1040.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("mi.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_2_nonresident_mixed_tx_and_mi_w2() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("MI".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert_eq!(g.get_value("mi.mi1040.l9f").as_money(), Some(d(5_900)));
        assert_eq!(g.get_value("mi.schnr.l14_b").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("mi.schnr.l14_c").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(d(60_000)));
        assert_eq!(g.get_value("mi.mi1040.l14").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("mi.schnr.l18").as_rate(),
            Some(Rate::decimal("0.40").unwrap())
        );
        assert_eq!(g.get_value("mi.mi1040.l15").as_money(), Some(d(2_360)));
        assert_eq!(g.get_value("mi.mi1040.l16").as_money(), Some(d(37_640)));
        assert_eq!(g.get_value("mi.mi1040.l17").as_money(), Some(d(1_600)));
        assert_eq!(
            g.get_value("mi.summary.total_tax").as_money(),
            Some(d(1_600))
        );
    }

    #[test]
    fn phase2_worked_example_3_nonresident_reciprocity_oh() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("nonresident".into()));
        g.set_value("mi.nr.domicile_state", Value::Text("OH".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(45_000)));
        g.set_value("us.w2.0.box15", Value::Text("MI".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(45_000)));

        assert_eq!(g.get_value("mi.schnr.l14_b").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(d(45_000)));
        assert_eq!(g.get_value("mi.mi1040.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("mi.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn phase2_worked_example_4_resident_ostc_ny() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(53_000)));
        g.set_value("mi.other_state_credit_claimed", Value::Bool(true));
        g.set_value("mi.ostc.other_state", Value::Text("NY".into()));
        g.set_value("mi.ostc.qualifying_income", Value::Money(d(10_000)));
        g.set_value("mi.ostc.tax_paid", Value::Money(d(700)));

        assert_eq!(g.get_value("mi.mi1040.l14").as_money(), Some(d(53_000)));
        assert_eq!(g.get_value("mi.mi1040.l9f").as_money(), Some(d(5_900)));
        assert_eq!(g.get_value("mi.mi1040.l16").as_money(), Some(d(47_100)));
        assert_eq!(g.get_value("mi.mi1040.l17").as_money(), Some(d(2_002)));
        assert_eq!(g.get_value("mi.mi1040.l18a").as_money(), Some(d(700)));
        assert_eq!(g.get_value("mi.mi1040.l18b").as_money(), Some(d(380)));
        assert_eq!(
            g.get_value("mi.summary.total_tax").as_money(),
            Some(d(1_622))
        );
    }

    #[test]
    fn phase2_worked_example_5_negative_col_c_loss_addback_and_100pct_cap() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("MI".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(50_000)));

        assert_eq!(g.get_value("mi.schnr.l14_a").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("mi.schnr.l14_b").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("mi.schnr.l14_c").as_money(), Some(d(-10_000)));
        assert_eq!(g.get_value("mi.sch1.l4").as_money(), Some(d(10_000)));
        assert_eq!(g.get_value("mi.sch1.l9").as_money(), Some(d(10_000)));
        assert_eq!(g.get_value("mi.mi1040.l11").as_money(), Some(d(10_000)));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.mi1040.l14").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("mi.schnr.l18").as_rate(), Some(Rate::ONE));
        assert_eq!(g.get_value("mi.mi1040.l15").as_money(), Some(d(5_900)));
        assert_eq!(g.get_value("mi.mi1040.l16").as_money(), Some(d(44_100)));
        assert_eq!(g.get_value("mi.mi1040.l17").as_money(), Some(d(1_874)));

        // Even when out-of-state losses drive l17 <= 0 while l16 > 0, l18 must be 100% (1.00).
        g.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(g.get_value("mi.schnr.l17").as_money(), Some(d(-5_000)));
        assert_eq!(g.get_value("mi.schnr.l16").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("mi.schnr.l18").as_rate(), Some(Rate::ONE));
        assert_eq!(g.get_value("mi.sch1.l4").as_money(), Some(d(55_000)));
        assert_eq!(g.get_value("mi.mi1040.l14").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("mi.mi1040.l15").as_money(), Some(d(5_900)));
        assert_eq!(g.get_value("mi.mi1040.l17").as_money(), Some(d(1_874)));
    }

    #[test]
    fn ostc_reciprocity_local_tax_and_nonresident_rules() {
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(53_000)));
        g.set_value("mi.other_state_credit_claimed", Value::Bool(true));
        g.set_value("mi.ostc.other_state", Value::Text("OH".into()));
        g.set_value("mi.ostc.qualifying_income", Value::Money(d(10_000)));
        g.set_value("mi.ostc.tax_paid", Value::Money(d(300)));

        // Ohio state wage tax is blocked with Error + $0
        assert_eq!(g.get_value("mi.mi1040.l18a").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.mi1040.l18b").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "mi.ostc.other_state")
        }));

        // Ohio local government tax (e.g., Toledo/Cleveland city tax) IS allowed!
        g.set_value("mi.ostc.is_local_tax", Value::Bool(true));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );
        assert_eq!(g.get_value("mi.mi1040.l18a").as_money(), Some(d(300)));
        assert_eq!(g.get_value("mi.mi1040.l18b").as_money(), Some(d(300)));
        assert_eq!(
            g.get_value("mi.summary.total_tax").as_money(),
            Some(d(2_002 - 300))
        );

        // Non-wage income in reciprocal state is also allowed
        g.set_value("mi.ostc.is_local_tax", Value::Bool(false));
        g.set_value("mi.ostc.non_wage_income", Value::Bool(true));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );
        assert_eq!(g.get_value("mi.mi1040.l18b").as_money(), Some(d(300)));

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("mi.ostc.non_wage_income", Value::Bool(false));
        g.set_value("mi.ostc.other_state", Value::Text("NY".into()));
        g.set_value("mi.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("mi.mi1040.l18a").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.mi1040.l18b").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "mi.other_state_credit_claimed")
        }));
    }

    #[test]
    fn schedule1_non_double_subtraction_and_tier3_proration() {
        // Part-year resident with $50k FAGI ($25k MI wages, $20k non-MI wages, $2k U.S. Treasury
        // interest, $3k taxable SS) -> without mi.schnr.mi_us_interest / mi_social_security overrides,
        // Schedule 1 Lines 10 & 14 default to $0 so they are not double-subtracted alongside Line 13.
        let mut g = setup_mi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mi.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 4, 10)));
        g.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g.set_value("us.1099-int.0.box3", Value::Money(d(2_000)));
        g.set_value("us.f1040.l6b", Value::Money(d(3_000)));
        g.set_value("mi.schnr.mi_wages", Value::Money(d(25_000)));

        assert_eq!(g.get_value("mi.sch1.l10").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.sch1.l14").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(d(25_000)));

        // Tier 3 Worksheet 2 Line 9: ratio = 25000 / 50000 = 0.50 -> prorated exemption reduction
        // = 5900 * 0.50 = 2950 -> Tier 3 = 20000 - 2950 = 17050.
        assert_eq!(
            g.get_value("mi.schnr.l18").as_rate(),
            Some(Rate::decimal("0.50").unwrap())
        );
        assert_eq!(g.get_value("mi.sch1.l26").as_money(), Some(d(17_050)));

        // If part-year resident includes MI-period U.S. interest / SS in Col B, passing
        // mi.schnr.mi_us_interest / mi_social_security subtracts only those MI portions.
        g.set_value("mi.schnr.mi_other_income", Value::Money(d(5_000)));
        g.set_value("mi.schnr.mi_us_interest", Value::Money(d(2_000)));
        g.set_value("mi.schnr.mi_social_security", Value::Money(d(3_000)));
        assert_eq!(g.get_value("mi.sch1.l10").as_money(), Some(d(2_000)));
        assert_eq!(g.get_value("mi.sch1.l14").as_money(), Some(d(3_000)));
        assert_eq!(g.get_value("mi.sch1.l13").as_money(), Some(d(20_000)));
        // ratio = 30000 / 50000 = 0.60 -> prorated reduction = 5900 * 0.60 = 3540 -> Tier 3 = 16460
        assert_eq!(g.get_value("mi.sch1.l26").as_money(), Some(d(16_460)));
    }

    #[test]
    fn tier2_unsupported_gates_canadian_and_mixed_residency() {
        // Canadian province OSTC triggers Unsupported when claimed
        let mut g_can = setup_mi_graph();
        g_can.set_value("mi.residency", Value::Enum("full_year_resident".into()));
        g_can.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g_can.set_value("mi.other_state_credit_claimed", Value::Bool(true));
        g_can.set_value("mi.ostc.is_canadian_province", Value::Bool(true));
        g_can.set_value("mi.ostc.qualifying_income", Value::Money(d(10_000)));
        g_can.set_value("mi.ostc.tax_paid", Value::Money(d(1_000)));
        assert!(g_can.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "mi.ostc.is_canadian_province")
        }));
        assert!(
            !g_can
                .get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        // Mixed residency joint return triggers Unsupported when PY/NR
        let mut g_mix = setup_mi_graph();
        g_mix.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_mix.set_value("mi.residency", Value::Enum("part_year_resident".into()));
        g_mix.set_value("mi.nr.mixed_residency_joint", Value::Bool(true));
        g_mix.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        assert!(g_mix.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "mi.nr.mixed_residency_joint")
        }));
    }

    #[test]
    fn ty2026_worked_examples_and_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("mi.mi1040", &Graph::new()), Some(false));

        // Example 4: Tier 3 Senior MFJ (dob = 1958-04-10), FAGI $65k ($20k SS + $45k wages, $0 pension)
        // Tier 3 = $40,000 - 2 * $5,900 = $28,200 (NOT reduced by $20k SS per 2025 PA 24 / RAB 2026-1)
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("mi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 4, 10)));
        g.set_value("us.spouse.dob", Value::Date(Date::new(1958, 6, 15)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(65_000)));
        g.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(20_000)));
        assert_eq!(
            g.get_value("mi.sch1.l14").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            g.get_value("mi.sch1.l26").as_money(),
            Some(Money::from_dollars(28_200))
        );
        assert_eq!(
            g.get_value("mi.mi1040.l16").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            g.get_value("mi.mi1040.l17").as_money(),
            Some(Money::from_dollars(213))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Pension > $0 triggers mi.retirement_2026_cap_pending
        g.set_value("us.f1040.l5b", Value::Money(Money::from_dollars(10_000)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "mi.retirement_2026_cap_pending")
        }));

        // Tips / Overtime > $0 triggers mi.tips_overtime_subtraction_2026
        g.set_value("us.f1040.l5b", Value::Money(Money::ZERO));
        g.set_value("us.sch1a.l21", Value::Money(Money::from_dollars(2_500)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "mi.tips_overtime_subtraction_2026")
        }));
    }

    #[test]
    fn mi_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/mi/mi-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-mfj-dependents.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-dependent-filer.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-tier3-senior-ss.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-retirement-cap-boundary.toml"),
                vec!["mi.retirement_2026_cap_pending".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-tips-overtime-boundary.toml"),
                vec!["mi.tips_overtime_subtraction_2026".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-nonresident-reciprocity-oh.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/mi/mi-resident-ostc-ny.toml"),
                vec![],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            assert_eq!(
                unsup, expected_unsup,
                "unsupported mismatch in {}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }
}
