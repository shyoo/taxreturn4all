//! Arkansas tax year 2025 module (`ar` — Form AR1000F, Form AR1000D, Form AR1000ADJ).
//!
//! Implements Tier 1 full-year resident Arkansas individual income tax
//! (`StateTaxRegime::Progressive`: `0%` / `2%` / `3%` / `3.4%` / `3.9%` indexed brackets with
//! `$94,701–$97,800` lower-bracket recapture and `$3,809 + 3.9%` over `$100,000`):
//! - Ground-up Arkansas gross income (`Form AR1000F` Lines 8–23, NOT Federal AGI): W-2 wages less
//!   exempt active-duty military pay, interest/dividends excluding U.S. obligations and AR
//!   municipal bonds, alimony, Schedule C/E/F, Form 4797, `Form AR1000D` capital gains (`50%`
//!   exclusion on net LTCG up to `$10,000,000`, `100%` over `$10,000,000`, `$3,000`/`$1,500` loss
//!   cap), 100% Social Security / military retirement exemption, `$6,000` per-taxpayer pension/IRA
//!   exclusion (reduced by military retirement), and taxable unemployment compensation
//! - `Form AR1000ADJ` Tier 1 adjustments (AR 529 up to `$5,000` per taxpayer, IRA, HSA, student
//!   loan interest, SE health insurance, Keogh/SEP, early withdrawal penalty, alimony paid)
//! - TY2025 indexed standard deduction (`$2,470` / `$4,940` MFJ) and `$29` Personal Tax Credits
//!   (`Lines 7A–7C`, including `65 Special`, blind, deaf, HOH/QSS, and dependents)
//! - Regular Tax Table midpoint + recapture formula (`ardfa.taxtables.2025`) and Low Income Tax
//!   Table zero-tax threshold
//! - Explicit `Unsupported` boundaries for part-year/nonresident (`AR1000NR`), Status 4 MFS on
//!   Same Return, `Form AR3` itemized deductions, `Form AR1000TC` other-state credit,
//!   `ar.border_city_exemption`, `ar.aroi_adjustments_nonzero`, and `ar.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Arkansas TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ar.toml");

const TAX_YEAR: i32 = 2025;
const C_AR1000F: &str = "AR Form AR1000F (2025) pp.1-3 (ardfa.ar1000f.2025); AR1000F Instructions (2025) pp.6-16 (ardfa.i1000f.2025)";
const C_TAX: &str = "AR 2025 Indexed Tax Brackets (ardfa.taxbrackets.2025); AR 2025 Tax Tables pp.24-30 (ardfa.taxtables.2025); Act 1 of 2024 2nd Ex. Sess.";
const C_AR1000D: &str = "AR Form AR1000D (2025) (ardfa.ar1000d.2025); AR1000F Instructions p.13";
const C_AR1000ADJ: &str = "AR Form AR1000ADJ (2025) (ardfa.ar1000adj.2025); AR1000ADJ Instructions (ardfa.iar1000adj.2025)";
const C_SCOPE: &str = "AR Form AR1000F (2025); AR1000F Instructions (2025) pp.6-15; Form AR3 (ardfa.ar3.2025); Form AR-OI (ardfa.aroi_inst.2025)";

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
pub struct RecaptureParams {
    pub source: String,
    pub standard_3_9_subtraction: Money,
    pub recapture_start: Money,
    pub recapture_initial_subtraction: Money,
    pub recapture_step_width: Money,
    pub recapture_step_reduction: Money,
    pub recapture_end: Money,
    pub post_recapture_subtraction: Money,
    pub over_100k_threshold: Money,
    pub over_100k_base: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub over_100k_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowIncomeTaxTablesParams {
    pub source: String,
    pub single_zero_max: Money,
    pub single_max_agi: Money,
    pub hoh_qss_0_1_dep_zero_max: Money,
    pub hoh_qss_0_1_dep_max_agi: Money,
    pub hoh_qss_2plus_dep_zero_max: Money,
    pub hoh_qss_2plus_dep_max_agi: Money,
    pub mfj_0_1_dep_zero_max: Money,
    pub mfj_0_1_dep_max_agi: Money,
    pub mfj_2plus_dep_zero_max: Money,
    pub mfj_2plus_dep_max_agi: Money,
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
    pub per_credit_amount: Money,
    pub age_threshold: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_pay_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ar_municipal_interest_exempt_rate: Rate,
    pub pension_ira_exclusion_per_taxpayer: Money,
    pub ira_exclusion_age_min_months: i32,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ltcg_exclusion_rate: Rate,
    pub ltcg_full_exclusion_threshold: Money,
    pub capital_loss_limit: Money,
    pub capital_loss_limit_mfs: Money,
    pub tuition_529_max_per_taxpayer: Money,
    pub tuition_529_out_of_state_max: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single: Money,
    pub hoh_0_1_dep: Money,
    pub hoh_2plus_dep: Money,
    pub mfj_0_1_dep: Money,
    pub mfj_2plus_dep: Money,
    pub mfs: Money,
    pub qss_0_1_dep: Money,
    pub qss_2plus_dep: Money,
}

/// Verified TY2025 Arkansas tax parameters from `params/ar.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub regular_tax_recapture: RecaptureParams,
    pub low_income_tax_tables: LowIncomeTaxTablesParams,
    pub standard_deduction: StandardDeductionParams,
    pub personal_credits: PersonalCreditsParams,
    pub modifications: ModificationsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ar.toml"))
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

fn age_months_on(dob: Date, year: i32, month: u8, day: u8) -> i32 {
    let mut months = (year - dob.year) * 12 + (i32::from(month) - i32::from(dob.month));
    if day < dob.day {
        months -= 1;
    }
    months
}

fn sum_ar_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        let state = ctx.get_str(&format!("{base}.box15")).unwrap_or("").trim();
        let wages =
            if state.eq_ignore_ascii_case("AR") && !ctx.get(&format!("{base}.box16")).is_absent() {
                ctx.get_money(&format!("{base}.box16"))
            } else {
                ctx.get_money(&format!("{base}.box1"))
            };
        total += wages.non_negative();
    }
    total
}

fn sum_w2g_withholding(ctx: &EvalContext, state_code: &str) -> Money {
    let target = state_code.trim();
    let mut total = Money::ZERO;
    for (id, val) in ctx.query("us.w2g.*.box15") {
        let Some(prefix) = id.strip_suffix(".box15") else {
            continue;
        };
        if ctx
            .get_str(&format!("{prefix}.box13"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case(target))
        {
            total += val.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

#[derive(Debug, Clone, Copy, Default)]
struct ArRetirementSplit {
    non_qualifying: Money,
    military_exempt: Money,
    exclusion_used: Money,
    taxable_line18: Money,
}

fn compute_person_retirement(ctx: &EvalContext, person: &str, p: &Params) -> ArRetirementSplit {
    let dob_id = if person == "spouse" {
        "us.spouse.dob"
    } else {
        "us.taxpayer.dob"
    };
    let mil_id = if person == "spouse" {
        "ar.military_retirement_spouse"
    } else {
        "ar.military_retirement_taxpayer"
    };
    let mil_exempt = ctx.get_money(mil_id).non_negative().round_dollars();

    let age_59_half = ctx.get_date(dob_id).is_some_and(|dob| {
        age_months_on(dob, TAX_YEAR, 12, 31) >= p.modifications.ira_exclusion_age_min_months
    });

    let mut qual_total = Money::ZERO;
    let mut non_qual_total = Money::ZERO;

    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        let upper = code.to_ascii_uppercase();
        if upper == "G" || upper == "H" {
            continue;
        }
        let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
            ctx.get_money(&format!("{base}.box2a"))
        } else {
            ctx.get_money(&format!("{base}.box1"))
        }
        .non_negative();
        if amt.is_zero() {
            continue;
        }

        let is_ira = ctx.get_bool(&format!("{base}.box7.ira_sep_simple"));
        let is_qual = if is_ira {
            // Qualified traditional IRA requires age 59.5+ unless death (4) or disability (3)
            !upper.contains('1') && (age_59_half || upper.contains('3') || upper.contains('4'))
        } else {
            // Employer pension plan qualifies unless premature (code 1)
            !upper.contains('1')
        };

        if is_qual {
            qual_total += amt;
        } else {
            non_qual_total += amt;
        }
    }

    let qual_after_mil = (qual_total - mil_exempt).non_negative().round_dollars();
    let remaining_cap =
        (p.modifications.pension_ira_exclusion_per_taxpayer - mil_exempt).non_negative();
    let exclusion_used = qual_after_mil.min(remaining_cap);
    let taxable_line18 = (qual_after_mil - exclusion_used).non_negative();

    ArRetirementSplit {
        non_qualifying: non_qual_total.round_dollars(),
        military_exempt: mil_exempt,
        exclusion_used,
        taxable_line18,
    }
}

fn low_income_bounds(
    status: FilingStatus,
    dep_count: i64,
    lt: &LowIncomeTaxTablesParams,
) -> Option<(Money, Money)> {
    match status {
        FilingStatus::Single => Some((lt.single_zero_max, lt.single_max_agi)),
        FilingStatus::Hoh | FilingStatus::Qss => {
            if dep_count >= 2 {
                Some((lt.hoh_qss_2plus_dep_zero_max, lt.hoh_qss_2plus_dep_max_agi))
            } else {
                Some((lt.hoh_qss_0_1_dep_zero_max, lt.hoh_qss_0_1_dep_max_agi))
            }
        }
        FilingStatus::Mfj => {
            if dep_count >= 2 {
                Some((lt.mfj_2plus_dep_zero_max, lt.mfj_2plus_dep_max_agi))
            } else {
                Some((lt.mfj_0_1_dep_zero_max, lt.mfj_0_1_dep_max_agi))
            }
        }
        FilingStatus::Mfs => None,
    }
}

fn is_low_income_eligible_base(ctx: &EvalContext, p: &Params) -> bool {
    let status = FilingStatus::from_ctx(ctx);
    if status == FilingStatus::Mfs || ctx.get_bool("ar.itemizes_deductions") {
        return false;
    }
    if ctx.get_money("ar.active_duty_military_pay") > Money::ZERO {
        return false;
    }
    let tp = compute_person_retirement(ctx, "taxpayer", p);
    if tp.military_exempt > Money::ZERO || tp.exclusion_used > Money::ZERO {
        return false;
    }
    if status == FilingStatus::Mfj {
        let sp = compute_person_retirement(ctx, "spouse", p);
        if sp.military_exempt > Money::ZERO || sp.exclusion_used > Money::ZERO {
            return false;
        }
    }
    true
}

fn uses_low_income_zero_tax(ctx: &EvalContext, agi: Money, p: &Params) -> bool {
    let choice = ctx.get_str("ar.f1000f.l26.table_choice").unwrap_or("auto");
    if choice == "regular" {
        return false;
    }
    if !is_low_income_eligible_base(ctx, p) {
        return false;
    }
    let status = FilingStatus::from_ctx(ctx);
    let dep_count = ctx.get_integer("us.dependents.count").max(0);
    let Some((zero_max, _)) = low_income_bounds(status, dep_count, &p.low_income_tax_tables) else {
        return false;
    };
    agi <= zero_max
}

/// Evaluates the TY2025 Arkansas Regular Income Tax Table and `$94,701–$97,800` recapture /
/// over-`$100,000` formula.
fn compute_ar_regular_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let dollars = taxable.round_dollars().whole_dollars().unwrap_or(0);
    let brackets = p.tax_brackets.for_status(status);
    let rec = &p.regular_tax_recapture;
    let over_100k = rec.over_100k_threshold.whole_dollars().unwrap_or(100_000);

    if dollars > over_100k {
        let excess = Money::from_dollars(dollars - over_100k);
        return rec.over_100k_base + excess.mul_rate_dollars(rec.over_100k_rate);
    }

    if dollars < 5_600 {
        return Money::ZERO;
    }

    // Regular Tax Table uses [k, k+100) through $74,999, $74,900-$75,000 at $75,000,
    // and [k, k+100) shifted to 1-ending floors ($75,001..$75,101) from $75,001 to $100,000.
    let floor_dollars = if dollars < 75_000 {
        (dollars / 100) * 100
    } else if dollars == 75_000 {
        74_900
    } else {
        ((dollars - 1) / 100) * 100 + 1
    };
    let midpoint = Money::from_dollars(floor_dollars + 50);

    let recapture_start = rec.recapture_start.whole_dollars().unwrap_or(94_701);
    let recapture_end = rec.recapture_end.whole_dollars().unwrap_or(97_800);

    if dollars < recapture_start {
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        let top_rate = Rate::percent("3.9").expect("valid rate");
        let subtraction = if dollars <= recapture_end {
            let step_width = rec.recapture_step_width.whole_dollars().unwrap_or(100);
            let step_index = (floor_dollars - recapture_start) / step_width;
            rec.recapture_initial_subtraction
                - mul_money_i64(rec.recapture_step_reduction, step_index)
        } else {
            rec.post_recapture_subtraction
        };
        (midpoint.mul_rate(top_rate) - subtraction)
            .non_negative()
            .round_dollars()
    }
}

/// Arkansas TY2025 [`StateModule`] (`Form AR1000F`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Arkansas2025;

impl StateModule for Arkansas2025 {
    fn state_code(&self) -> &str {
        "ar"
    }

    fn display_name(&self) -> &str {
        "Arkansas"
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
        StateTaxRegime::Progressive
    }

    fn primary_form(&self) -> Option<&str> {
        Some("ar.ar1000f")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ar.ar1000f",
                "Form AR1000F — Arkansas Individual Income Tax Return",
            ),
            StateFormMeta::new("ar.ar1000d", "Form AR1000D — Capital Gains Schedule"),
            StateFormMeta::new(
                "ar.ar1000adj",
                "Form AR1000ADJ — Schedule of Other Adjustments",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ar.summary.total_tax".into()),
            refund_or_owed_line: Some("ar.summary.refund_or_owed".into()),
            agi_line: Some("ar.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        match form {
            "f1000f" | "ar1000f" | "ar.f1000f" | "ar.ar1000f" => Some(true),
            "ar1000d" | "ar.ar1000d" => Some(
                !graph
                    .get_value("ar.f1000f.l14")
                    .as_money()
                    .unwrap_or(Money::ZERO)
                    .is_zero(),
            ),
            "ar1000adj" | "ar.ar1000adj" => Some(
                !graph
                    .get_value("ar.f1000f.l24")
                    .as_money()
                    .unwrap_or(Money::ZERO)
                    .is_zero(),
            ),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let refund = graph
            .get_value("ar.f1000f.l50")
            .as_money()
            .unwrap_or(Money::ZERO);
        let due = graph
            .get_value("ar.f1000f.l52c")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ardfa.i1000f.2025 p.4 ("Mail") & ardfa.ar1000f.2025 p.3 ("Mail Return & Payment to")
        let mailing_address = if refund > Money::ZERO {
            vec![
                "Arkansas State Income Tax".into(),
                "P.O. Box 1000".into(),
                "Little Rock, AR 72203-1000".into(),
            ]
        } else {
            vec![
                "Arkansas State Income Tax".into(),
                "P.O. Box 2144".into(),
                "Little Rock, AR 72203-2144".into(),
            ]
        };
        // ardfa.i1000f.2025 pp.12, 15, 38 ("BEFORE YOU MAIL YOUR RETURN CHECKLIST")
        let mut attachments = vec![
            "Staple the state copy of all Forms W-2, W-2G, 1099-R, 1099-PT, and 1099-G to the left margin of Form AR1000F page 1.".into(),
            "Attach required Arkansas schedules (such as Form AR1000D, AR1000ADJ, AR2441, or AR1000TC) if applicable.".into(),
            "Sign and date Form AR1000F page 3 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, make payable to Department of Finance and Administration and enclose with your return (or use Form AR1000V).".into(),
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
            register_income(g, p)?;
            register_adjustments_credits_tax(g, p)?;
            register_payments_and_summary(g)?;
            register_form_boxes(g, p)?;
            register_scope(g, p)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ar", "Arkansas", C_AR1000F, false);

        for (fact, kind, label, help, cite, cond, choices) in [
            (
                "ar.mfs_same_return",
                QuestionKind::Bool,
                "Married Filing Separately on the Same Return (Status 4)",
                "Status 4 Column B dual-column calculation is outside Tier 1 scope (use Status 5 on different returns).",
                C_AR1000F,
                Some("mfs"),
                None,
            ),
            (
                "ar.taxpayer.deaf",
                QuestionKind::Bool,
                "Taxpayer is deaf on Dec 31, 2025",
                "Qualifies for an additional $29 personal tax credit on Form AR1000F Line 7A.",
                C_AR1000F,
                None,
                None,
            ),
            (
                "ar.spouse.deaf",
                QuestionKind::Bool,
                "Spouse is deaf on Dec 31, 2025",
                "Qualifies for an additional $29 personal tax credit on Form AR1000F Line 7A.",
                C_AR1000F,
                Some("mfj"),
                None,
            ),
            (
                "ar.active_duty_military_pay",
                QuestionKind::Money,
                "Exempt U.S. active-duty military pay included in W-2 wages",
                "100% exempt on Arkansas Form AR1000F Line 9 (subtracted from Line 8 wages).",
                C_AR1000F,
                None,
                None,
            ),
            (
                "ar.non_ar_muni_interest",
                QuestionKind::Money,
                "Non-Arkansas state and municipal bond interest",
                "Taxable on Arkansas Form AR1000F Line 10.",
                C_AR1000F,
                None,
                None,
            ),
            (
                "ar.military_retirement_taxpayer",
                QuestionKind::Money,
                "Taxpayer exempt uniformed services military retirement",
                "100% exempt on Line 17; reduces the $6,000 Line 18A pension/IRA exclusion dollar-for-dollar.",
                C_AR1000F,
                None,
                None,
            ),
            (
                "ar.military_retirement_spouse",
                QuestionKind::Money,
                "Spouse exempt uniformed services military retirement",
                "100% exempt on Line 17; reduces the $6,000 Line 18B pension/IRA exclusion dollar-for-dollar.",
                C_AR1000F,
                Some("mfj"),
                None,
            ),
            (
                "ar.adj.l2.tuition_529",
                QuestionKind::Money,
                "Arkansas Tax Deferred Tuition Savings Program (529) contributions",
                "Deductible up to $5,000 per taxpayer ($10,000 MFJ) on Form AR1000ADJ Line 2.",
                C_AR1000ADJ,
                None,
                None,
            ),
            (
                "ar.itemizes_deductions",
                QuestionKind::Bool,
                "Itemize deductions on Arkansas Form AR3",
                "Form AR3 itemized deductions are outside Tier 1 scope.",
                C_SCOPE,
                None,
                None,
            ),
            (
                "ar.f1000f.l26.table_choice",
                QuestionKind::Choice,
                "Arkansas tax table selection",
                "Choose 'auto' (default), 'regular' (Regular Income Tax Table), or 'low_income' (Low Income Tax Tables).",
                C_TAX,
                None,
                Some(vec![
                    Choice::new("auto", "Automatic"),
                    Choice::new("regular", "Regular Tax Table"),
                    Choice::new("low_income", "Low Income Tax Table"),
                ]),
            ),
            (
                "ar.border_city_exemption",
                QuestionKind::Bool,
                "Claiming Texarkana border city exemption (AR1000ADJ Line 1)",
                "Border city exemption is outside Tier 1 scope.",
                C_AR1000ADJ,
                None,
                None,
            ),
            (
                "ar.aroi_adjustments_nonzero",
                QuestionKind::Bool,
                "Has Form AR-OI depreciation, PET, or other income adjustments",
                "Form AR-OI adjustments (including bonus depreciation nonconformity) are outside Tier 1 scope.",
                C_SCOPE,
                None,
                None,
            ),
            (
                "ar.f1000f.l48.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 Arkansas estimated tax",
                "Portion of overpayment credited to 2026 Arkansas estimated tax (Line 48).",
                C_AR1000F,
                None,
                None,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "ar", label)
                .with_help(help)
                .with_citation(cite);
            if let Some(ch) = choices {
                q = q.with_choices(ch);
            }
            if let Some(status_req) = cond {
                q = q.with_condition(move |g| {
                    g.get_value("us.filing_status").as_str() == Some(status_req)
                });
            }
            registry.register_question(q);
        }
    }
}

fn register_income(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ar.f1000f.l8",
        "Wages, salaries, tips, etc.",
        "round_dollars(max(0, sum_ar_w2_wages - ar.active_duty_military_pay))",
        C_AR1000F,
        &["us.w2.*.**", "ar.active_duty_military_pay"],
        |ctx| {
            let wages = sum_ar_w2_wages(ctx);
            let mil = ctx.get_money("ar.active_duty_military_pay").non_negative();
            (wages - mil).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l10",
        "Interest income",
        "round_dollars(sum(1099-int.box1) + ar.non_ar_muni_interest)",
        C_AR1000F,
        &["us.1099-int.*.box1", "ar.non_ar_muni_interest"],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box1") + ctx.get_money("ar.non_ar_muni_interest"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l11",
        "Dividend income",
        "round_dollars(sum(1099-div.box1a))",
        C_AR1000F,
        &["us.1099-div.*.box1a"],
        |ctx| {
            ctx.sum_money("us.1099-div.*.box1a")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l12",
        "Alimony received",
        "round_dollars(us.sch1.l2a)",
        C_AR1000F,
        &["us.sch1.l2a"],
        |ctx| ctx.get_money("us.sch1.l2a").round_dollars(),
    )?;

    money_node(
        g,
        "ar.f1000f.l13",
        "Business or professional income",
        "round_dollars(us.schc.l31)",
        C_AR1000F,
        &["us.schc.l31"],
        |ctx| ctx.get_money("us.schc.l31").round_dollars(),
    )?;

    let cg_excl_rate = p.modifications.ltcg_exclusion_rate;
    let cg_full_thresh = p.modifications.ltcg_full_exclusion_threshold;
    let loss_cap = p.modifications.capital_loss_limit;
    let loss_cap_mfs = p.modifications.capital_loss_limit_mfs;
    money_node(
        g,
        "ar.ar1000d.l12",
        "Form AR1000D taxable net capital gain or (loss)",
        "50% LTCG exclusion up to $10,000,000; 100% exclusion above $10,000,000; $3,000/$1,500 loss cap",
        C_AR1000D,
        &["us.filing_status", "us.schd.l7", "us.schd.l15"],
        move |ctx| {
            let st = ctx.get_money("us.schd.l7");
            let lt = ctx.get_money("us.schd.l15");
            let net = st + lt;
            if net <= Money::ZERO {
                let cap = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                    loss_cap_mfs
                } else {
                    loss_cap
                };
                return net.max(-cap).round_dollars();
            }

            if lt <= Money::ZERO {
                return net.min(cg_full_thresh).round_dollars();
            }

            let net_lt = if st < Money::ZERO {
                (lt + st).non_negative()
            } else {
                lt
            };
            let st_taxable = st.non_negative().min(cg_full_thresh);
            let lt_eligible = net_lt.min(cg_full_thresh);
            let lt_excl = lt_eligible.mul_rate(cg_excl_rate);
            let lt_taxable = (lt_eligible - lt_excl).non_negative();
            (st_taxable + lt_taxable)
                .min(cg_full_thresh)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l14",
        "Capital gains (losses) (Form AR1000D)",
        "ar.ar1000d.l12",
        C_AR1000D,
        &["ar.ar1000d.l12"],
        |ctx| ctx.get_money("ar.ar1000d.l12"),
    )?;

    money_node(
        g,
        "ar.f1000f.l15",
        "Other gains or (losses) (Form 4797)",
        "round_dollars(us.sch1.l4)",
        C_AR1000F,
        &["us.sch1.l4"],
        |ctx| ctx.get_money("us.sch1.l4").round_dollars(),
    )?;

    let p_ret = p.clone();
    money_node(
        g,
        "ar.f1000f.l16",
        "Non-qualified IRA and taxable annuities",
        "Premature/non-qualifying 1099-R distributions not eligible for Line 18",
        C_AR1000F,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "ar.military_retirement_taxpayer",
            "ar.military_retirement_spouse",
        ],
        move |ctx| {
            let mut total = compute_person_retirement(ctx, "taxpayer", &p_ret).non_qualifying;
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                total += compute_person_retirement(ctx, "spouse", &p_ret).non_qualifying;
            }
            total.round_dollars()
        },
    )?;

    let p_18a = p.clone();
    money_node(
        g,
        "ar.f1000f.l18a",
        "Primary employer pension and qualified IRA (net of $6,000 exclusion)",
        "max(0, tp_qual_retirement - max(0, $6,000 - ar.military_retirement_taxpayer))",
        C_AR1000F,
        &[
            "us.taxpayer.dob",
            "us.1099-r.*.**",
            "ar.military_retirement_taxpayer",
        ],
        move |ctx| compute_person_retirement(ctx, "taxpayer", &p_18a).taxable_line18,
    )?;

    let p_18b = p.clone();
    money_node(
        g,
        "ar.f1000f.l18b",
        "Spouse employer pension and qualified IRA (net of $6,000 exclusion)",
        "If MFJ: max(0, sp_qual_retirement - max(0, $6,000 - ar.military_retirement_spouse)); else $0",
        C_AR1000F,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "ar.military_retirement_spouse",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            compute_person_retirement(ctx, "spouse", &p_18b).taxable_line18
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l19",
        "Rents, royalties, partnerships, estates, trusts",
        "round_dollars(us.sch1.l5)",
        C_AR1000F,
        &["us.sch1.l5"],
        |ctx| ctx.get_money("us.sch1.l5").round_dollars(),
    )?;

    money_node(
        g,
        "ar.f1000f.l20",
        "Farm income",
        "round_dollars(us.schf.l34)",
        C_AR1000F,
        &["us.schf.l34"],
        |ctx| ctx.get_money("us.schf.l34").round_dollars(),
    )?;

    money_node(
        g,
        "ar.f1000f.l21",
        "Unemployment compensation",
        "round_dollars(us.sch1.l7)",
        C_AR1000F,
        &["us.sch1.l7"],
        |ctx| ctx.get_money("us.sch1.l7").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ar.f1000f.l22",
        "Other income / AR-OI adjustments",
        "$0 in Tier 1",
        C_AR1000F,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "ar.f1000f.l23",
        "Total income",
        "l8 + l10 + l11 + l12 + l13 + l14 + l15 + l16 + l18a + l18b + l19 + l20 + l21 + l22",
        C_AR1000F,
        &[
            "ar.f1000f.l8",
            "ar.f1000f.l10",
            "ar.f1000f.l11",
            "ar.f1000f.l12",
            "ar.f1000f.l13",
            "ar.f1000f.l14",
            "ar.f1000f.l15",
            "ar.f1000f.l16",
            "ar.f1000f.l18a",
            "ar.f1000f.l18b",
            "ar.f1000f.l19",
            "ar.f1000f.l20",
            "ar.f1000f.l21",
            "ar.f1000f.l22",
        ],
        |ctx| {
            [
                "ar.f1000f.l8",
                "ar.f1000f.l10",
                "ar.f1000f.l11",
                "ar.f1000f.l12",
                "ar.f1000f.l13",
                "ar.f1000f.l14",
                "ar.f1000f.l15",
                "ar.f1000f.l16",
                "ar.f1000f.l18a",
                "ar.f1000f.l18b",
                "ar.f1000f.l19",
                "ar.f1000f.l20",
                "ar.f1000f.l21",
                "ar.f1000f.l22",
            ]
            .into_iter()
            .map(|id| ctx.get_money(id))
            .sum::<Money>()
        },
    )
}

const L7A_DEPS: &[&str] = &[
    "us.filing_status",
    "us.taxpayer.dob",
    "us.spouse.dob",
    "us.taxpayer.is_blind",
    "us.spouse.is_blind",
    "ar.taxpayer.deaf",
    "ar.spouse.deaf",
    "us.1099-r.*.**",
    "ar.military_retirement_taxpayer",
    "ar.military_retirement_spouse",
];

#[derive(Debug, Clone, Copy)]
struct Ar7aBoxes {
    taxpayer: bool,
    spouse: bool,
    taxpayer_65: bool,
    spouse_65: bool,
    taxpayer_65_special: bool,
    spouse_65_special: bool,
    taxpayer_blind: bool,
    spouse_blind: bool,
    taxpayer_deaf: bool,
    spouse_deaf: bool,
    hoh_qss: bool,
}

impl Ar7aBoxes {
    fn compute(ctx: &EvalContext, p: &Params) -> Self {
        let status = FilingStatus::from_ctx(ctx);
        let age_min = p.personal_credits.age_threshold;
        let tp_ret = compute_person_retirement(ctx, "taxpayer", p);
        let tp_claimed_excl =
            tp_ret.exclusion_used > Money::ZERO || tp_ret.military_exempt > Money::ZERO;
        let tp_65 = ctx
            .get_date("us.taxpayer.dob")
            .is_some_and(|dob| dob.age_on(TAX_YEAR + 1, 1, 1) >= age_min);

        let is_mfj = status == FilingStatus::Mfj;
        let (spouse_65, spouse_65_special, spouse_blind, spouse_deaf) = if is_mfj {
            let sp_ret = compute_person_retirement(ctx, "spouse", p);
            let sp_claimed_excl =
                sp_ret.exclusion_used > Money::ZERO || sp_ret.military_exempt > Money::ZERO;
            let sp_65 = ctx
                .get_date("us.spouse.dob")
                .is_some_and(|dob| dob.age_on(TAX_YEAR + 1, 1, 1) >= age_min);
            (
                sp_65,
                sp_65 && !sp_claimed_excl,
                ctx.get_bool("us.spouse.is_blind"),
                ctx.get_bool("ar.spouse.deaf"),
            )
        } else {
            (false, false, false, false)
        };

        Self {
            taxpayer: true,
            spouse: is_mfj,
            taxpayer_65: tp_65,
            spouse_65,
            taxpayer_65_special: tp_65 && !tp_claimed_excl,
            spouse_65_special,
            taxpayer_blind: ctx.get_bool("us.taxpayer.is_blind"),
            spouse_blind,
            taxpayer_deaf: ctx.get_bool("ar.taxpayer.deaf"),
            spouse_deaf,
            hoh_qss: matches!(status, FilingStatus::Hoh | FilingStatus::Qss),
        }
    }

    fn count(self) -> i64 {
        [
            self.taxpayer,
            self.spouse,
            self.taxpayer_65,
            self.spouse_65,
            self.taxpayer_65_special,
            self.spouse_65_special,
            self.taxpayer_blind,
            self.spouse_blind,
            self.taxpayer_deaf,
            self.spouse_deaf,
            self.hoh_qss,
        ]
        .into_iter()
        .filter(|&b| b)
        .count() as i64
    }
}

fn register_adjustments_credits_tax(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let cap_529_per = p.modifications.tuition_529_max_per_taxpayer;
    money_node(
        g,
        "ar.adj.l19",
        "Total adjustments (Form AR1000ADJ Line 19)",
        "AR 529 + IRA + HSA + student loan interest + SE health + Keogh/SEP + early withdrawal penalty + alimony paid",
        C_AR1000ADJ,
        &[
            "us.filing_status",
            "ar.adj.l2.tuition_529",
            "us.sch1.l20",
            "us.sch1.l13",
            "us.sch1.l21",
            "us.sch1.l17",
            "us.sch1.l16",
            "us.sch1.l18",
            "us.sch1.l19a",
        ],
        move |ctx| {
            let cap_529 = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                mul_money_i64(cap_529_per, 2)
            } else {
                cap_529_per
            };
            let ded_529 = ctx
                .get_money("ar.adj.l2.tuition_529")
                .non_negative()
                .min(cap_529);
            (ded_529
                + ctx.get_money("us.sch1.l20")
                + ctx.get_money("us.sch1.l13")
                + ctx.get_money("us.sch1.l21")
                + ctx.get_money("us.sch1.l17")
                + ctx.get_money("us.sch1.l16")
                + ctx.get_money("us.sch1.l18")
                + ctx.get_money("us.sch1.l19a"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l24",
        "Total adjustments (Form AR1000ADJ)",
        "ar.adj.l19",
        C_AR1000ADJ,
        &["ar.adj.l19"],
        |ctx| ctx.get_money("ar.adj.l19"),
    )?;

    money_node(
        g,
        "ar.f1000f.l25",
        "Arkansas Adjusted Gross Income",
        "l23 - l24",
        C_AR1000F,
        &["ar.f1000f.l23", "ar.f1000f.l24"],
        |ctx| ctx.get_money("ar.f1000f.l23") - ctx.get_money("ar.f1000f.l24"),
    )?;

    let p_7a = p.clone();
    money_node(
        g,
        "ar.f1000f.l7a",
        "Personal tax credits",
        "Checked boxes (self, spouse, HOH/QSS, 65+, 65 Special, blind, deaf) * $29",
        C_AR1000F,
        L7A_DEPS,
        move |ctx| {
            mul_money_i64(
                p_7a.personal_credits.per_credit_amount,
                Ar7aBoxes::compute(ctx, &p_7a).count(),
            )
        },
    )?;

    let credit_amt = p.personal_credits.per_credit_amount;
    money_node(
        g,
        "ar.f1000f.l7b",
        "Dependent tax credits",
        "us.dependents.count * $29",
        C_AR1000F,
        &["us.dependents.count"],
        move |ctx| mul_money_i64(credit_amt, ctx.get_integer("us.dependents.count").max(0)),
    )?;

    money_node(
        g,
        "ar.f1000f.l7c",
        "Total personal tax credits",
        "l7a + l7b",
        C_AR1000F,
        &["ar.f1000f.l7a", "ar.f1000f.l7b"],
        |ctx| ctx.get_money("ar.f1000f.l7a") + ctx.get_money("ar.f1000f.l7b"),
    )?;

    let p_std = p.clone();
    money_node(
        g,
        "ar.f1000f.l27",
        "Standard deduction",
        "$0 if Low Income Table or itemizing; else min(max(0, l25), $2,470 or $4,940 MFJ)",
        C_AR1000F,
        &[
            "us.filing_status",
            "us.dependents.count",
            "ar.f1000f.l25",
            "ar.itemizes_deductions",
            "ar.f1000f.l26.table_choice",
            "ar.active_duty_military_pay",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "ar.military_retirement_taxpayer",
            "ar.military_retirement_spouse",
        ],
        move |ctx| {
            if ctx.get_bool("ar.itemizes_deductions") {
                return Money::ZERO;
            }
            let agi = ctx.get_money("ar.f1000f.l25").non_negative();
            if uses_low_income_zero_tax(ctx, agi, &p_std) {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            agi.min(p_std.standard_deduction.for_status(status))
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l28",
        "Net taxable income",
        "max(0, l25 - l27)",
        C_AR1000F,
        &["ar.f1000f.l25", "ar.f1000f.l27"],
        |ctx| {
            (ctx.get_money("ar.f1000f.l25") - ctx.get_money("ar.f1000f.l27"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let p_tax = p.clone();
    money_node(
        g,
        "ar.f1000f.l29",
        "Income tax",
        "Low Income Table ($0 below ceiling) or Regular Tax Table (0%/2%/3%/3.4%/3.9% + $94,701 recapture)",
        C_TAX,
        &[
            "us.filing_status",
            "us.dependents.count",
            "ar.f1000f.l25",
            "ar.f1000f.l28",
            "ar.itemizes_deductions",
            "ar.f1000f.l26.table_choice",
            "ar.active_duty_military_pay",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "ar.military_retirement_taxpayer",
            "ar.military_retirement_spouse",
        ],
        move |ctx| {
            let agi = ctx.get_money("ar.f1000f.l25").non_negative();
            if uses_low_income_zero_tax(ctx, agi, &p_tax) {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("ar.f1000f.l28");
            compute_ar_regular_tax(taxable, status, &p_tax)
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l30",
        "Combined tax",
        "ar.f1000f.l29",
        C_AR1000F,
        &["ar.f1000f.l29"],
        |ctx| ctx.get_money("ar.f1000f.l29"),
    )?;

    money_node(
        g,
        "ar.f1000f.l33",
        "Total tax",
        "ar.f1000f.l30 (Lines 31-32 are $0 in Tier 1)",
        C_AR1000F,
        &["ar.f1000f.l30"],
        |ctx| ctx.get_money("ar.f1000f.l30"),
    )?;

    money_node(
        g,
        "ar.f1000f.l34",
        "Personal tax credits",
        "ar.f1000f.l7c",
        C_AR1000F,
        &["ar.f1000f.l7c"],
        |ctx| ctx.get_money("ar.f1000f.l7c"),
    )?;

    money_node(
        g,
        "ar.f1000f.l37",
        "Total credits",
        "ar.f1000f.l34 (Lines 35-36 are $0 in Tier 1)",
        C_AR1000F,
        &["ar.f1000f.l34"],
        |ctx| ctx.get_money("ar.f1000f.l34"),
    )?;

    money_node(
        g,
        "ar.f1000f.l38",
        "Net tax",
        "max(0, l33 - l37)",
        C_AR1000F,
        &["ar.f1000f.l33", "ar.f1000f.l37"],
        |ctx| {
            (ctx.get_money("ar.f1000f.l33") - ctx.get_money("ar.f1000f.l37"))
                .non_negative()
                .round_dollars()
        },
    )
}

fn register_payments_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    let mut w2_deps: Vec<&str> = STATE_W2_WITHHOLDING_DEPS.to_vec();
    w2_deps.extend(["us.w2g.*.box15", "us.w2g.*.box13"]);
    money_node(
        g,
        "ar.f1000f.l39a",
        "Arkansas income tax withheld from W-2s and W-2Gs",
        "round_dollars(sum_state_w2_withholding(\"AR\") + sum_w2g_withholding(\"AR\"))",
        C_AR1000F,
        &w2_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "AR") + sum_w2g_withholding(ctx, "AR"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l39b",
        "Arkansas income tax withheld from 1099s / AR-K1s",
        "round_dollars(sum_state_1099_withholding(\"AR\") - sum_w2g_withholding(\"AR\"))",
        C_AR1000F,
        STATE_1099_WITHHOLDING_DEPS,
        |ctx| {
            (sum_state_1099_withholding(ctx, "AR") - sum_w2g_withholding(ctx, "AR"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l40",
        "2025 estimated tax and extension payments",
        "round_dollars(ar.estimated_payments)",
        C_AR1000F,
        &["ar.estimated_payments"],
        |ctx| {
            ctx.get_money("ar.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l46",
        "Adjusted total payments",
        "l39a + l39b + l40",
        C_AR1000F,
        &["ar.f1000f.l39a", "ar.f1000f.l39b", "ar.f1000f.l40"],
        |ctx| {
            ctx.get_money("ar.f1000f.l39a")
                + ctx.get_money("ar.f1000f.l39b")
                + ctx.get_money("ar.f1000f.l40")
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l47",
        "Overpayment",
        "max(0, l46 - l38)",
        C_AR1000F,
        &["ar.f1000f.l46", "ar.f1000f.l38"],
        |ctx| {
            (ctx.get_money("ar.f1000f.l46") - ctx.get_money("ar.f1000f.l38"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l48",
        "Applied to 2026 estimated tax",
        "min(l47, round_dollars(ar.f1000f.l48.apply_to_estimated_tax))",
        C_AR1000F,
        &["ar.f1000f.l47", "ar.f1000f.l48.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ar.f1000f.l48.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("ar.f1000f.l47"))
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l50",
        "Refund",
        "max(0, l47 - l48)",
        C_AR1000F,
        &["ar.f1000f.l47", "ar.f1000f.l48"],
        |ctx| {
            (ctx.get_money("ar.f1000f.l47") - ctx.get_money("ar.f1000f.l48"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l51",
        "Tax due",
        "max(0, l38 - l46)",
        C_AR1000F,
        &["ar.f1000f.l38", "ar.f1000f.l46"],
        |ctx| {
            (ctx.get_money("ar.f1000f.l38") - ctx.get_money("ar.f1000f.l46"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ar.f1000f.l52c",
        "Total due",
        "ar.f1000f.l51",
        C_AR1000F,
        &["ar.f1000f.l51"],
        |ctx| ctx.get_money("ar.f1000f.l51"),
    )?;

    money_node(
        g,
        "ar.summary.agi",
        "Arkansas AGI summary",
        "ar.f1000f.l25",
        C_AR1000F,
        &["ar.f1000f.l25"],
        |ctx| ctx.get_money("ar.f1000f.l25"),
    )?;

    money_node(
        g,
        "ar.summary.total_tax",
        "Arkansas Total Tax summary",
        "ar.f1000f.l38",
        C_AR1000F,
        &["ar.f1000f.l38"],
        |ctx| ctx.get_money("ar.f1000f.l38"),
    )?;

    money_node(
        g,
        "ar.summary.refund_or_owed",
        "Arkansas Refund (+) or Amount Owed (-)",
        "ar.f1000f.l46 - ar.f1000f.l38",
        C_AR1000F,
        &["ar.f1000f.l46", "ar.f1000f.l38"],
        |ctx| ctx.get_money("ar.f1000f.l46") - ctx.get_money("ar.f1000f.l38"),
    )
}

fn register_form_boxes(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    for (suffix, status_code, same_return, label) in [
        ("single", "single", false, "Single"),
        ("mfj", "mfj", false, "Married filing joint"),
        ("hoh", "hoh", false, "Head of household"),
        (
            "mfs_same",
            "mfs",
            true,
            "Married filing separately on the same return",
        ),
        (
            "mfs",
            "mfs",
            false,
            "Married filing separately on different returns",
        ),
        ("qss", "qss", false, "Surviving spouse with dependent child"),
    ] {
        node(
            g,
            format!("ar.f1000f.l0.filing.{suffix}"),
            format!("Form AR1000F filing status checkbox: {label}"),
            format!("FilingStatus == {status_code} && ar.mfs_same_return == {same_return}"),
            C_AR1000F,
            &["us.filing_status", "ar.mfs_same_return"],
            move |ctx| {
                let actual = match FilingStatus::from_ctx(ctx) {
                    FilingStatus::Single => "single",
                    FilingStatus::Mfj => "mfj",
                    FilingStatus::Mfs => "mfs",
                    FilingStatus::Hoh => "hoh",
                    FilingStatus::Qss => "qss",
                };
                let is_same = actual == "mfs" && ctx.get_bool("ar.mfs_same_return");
                Value::Bool(actual == status_code && is_same == same_return)
            },
        )?;
    }

    type Ar7aBoxSpec<'a> = (&'a str, &'a str, fn(Ar7aBoxes) -> bool);
    let boxes_specs: [Ar7aBoxSpec<'_>; 11] = [
        ("taxpayer", "Yourself", |b| b.taxpayer),
        ("spouse", "Spouse", |b| b.spouse),
        ("taxpayer_65", "Yourself 65 or over", |b| b.taxpayer_65),
        ("spouse_65", "Spouse 65 or over", |b| b.spouse_65),
        ("taxpayer_65_special", "Yourself 65 Special", |b| {
            b.taxpayer_65_special
        }),
        ("spouse_65_special", "Spouse 65 Special", |b| {
            b.spouse_65_special
        }),
        ("taxpayer_blind", "Yourself Blind", |b| b.taxpayer_blind),
        ("spouse_blind", "Spouse Blind", |b| b.spouse_blind),
        ("taxpayer_deaf", "Yourself Deaf", |b| b.taxpayer_deaf),
        ("spouse_deaf", "Spouse Deaf", |b| b.spouse_deaf),
        ("hoh_qss", "Head of household / surviving spouse", |b| {
            b.hoh_qss
        }),
    ];
    for (suffix, label, pred) in boxes_specs {
        let p_box = p.clone();
        node(
            g,
            format!("ar.f1000f.l7a.{suffix}"),
            format!("Form AR1000F Line 7A checkbox: {label}"),
            "Matches personal tax credit box rules",
            C_AR1000F,
            L7A_DEPS,
            move |ctx| Value::Bool(pred(Ar7aBoxes::compute(ctx, &p_box))),
        )?;
    }

    let p_cnt = p.clone();
    node(
        g,
        "ar.f1000f.l7a.boxes",
        "Form AR1000F Line 7A number of boxes checked",
        "Count of checked Line 7A personal tax credit boxes",
        C_AR1000F,
        L7A_DEPS,
        move |ctx| Value::Integer(Ar7aBoxes::compute(ctx, &p_cnt).count()),
    )?;

    node(
        g,
        "ar.f1000f.l7b.count",
        "Form AR1000F Line 7B number of dependents",
        "us.dependents.count",
        C_AR1000F,
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;

    for (suffix, choice_idx, label) in [
        ("low_income", 0usize, "Low income table ($0)"),
        ("standard", 1usize, "Standard deduction"),
        ("itemized", 2usize, "Itemized deductions"),
    ] {
        let p_tbl = p.clone();
        node(
            g,
            format!("ar.f1000f.l26.{suffix}"),
            format!("Form AR1000F Line 26 deduction/tax table checkbox: {label}"),
            "Selects Low Income Table, Standard Deduction, or Itemized Deductions",
            C_AR1000F,
            &[
                "us.filing_status",
                "us.dependents.count",
                "ar.f1000f.l25",
                "ar.itemizes_deductions",
                "ar.f1000f.l26.table_choice",
                "ar.active_duty_military_pay",
                "us.taxpayer.dob",
                "us.spouse.dob",
                "us.1099-r.*.**",
                "ar.military_retirement_taxpayer",
                "ar.military_retirement_spouse",
            ],
            move |ctx| {
                let idx = if ctx.get_bool("ar.itemizes_deductions") {
                    2
                } else {
                    let agi = ctx.get_money("ar.f1000f.l25").non_negative();
                    if uses_low_income_zero_tax(ctx, agi, &p_tbl) {
                        0
                    } else {
                        1
                    }
                };
                Value::Bool(idx == choice_idx)
            },
        )?;
    }

    Ok(())
}

fn register_scope(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let p_scope = p.clone();
    node(
        g,
        "ar.scope",
        "Arkansas Tier 1 scope boundary check",
        "Guards non-full-year residency, Status 4 MFS same return, Form AR3 itemized, AR1000TC other-state credit, border city exemption, Form AR-OI, and ar.unsupported.*",
        C_SCOPE,
        &[
            "ar.residency",
            "us.filing_status",
            "us.dependents.count",
            "ar.mfs_same_return",
            "ar.itemizes_deductions",
            "ar.other_state_credit_claimed",
            "ar.border_city_exemption",
            "ar.aroi_adjustments_nonzero",
            "ar.f1000f.l26.table_choice",
            "ar.f1000f.l25",
            "ar.unsupported.*",
            "ar.estimated_payments",
            "ar.active_duty_military_pay",
            "ar.non_ar_muni_interest",
            "ar.military_retirement_taxpayer",
            "ar.military_retirement_spouse",
            "ar.adj.l2.tuition_529",
            "ar.f1000f.l48.apply_to_estimated_tax",
        ],
        move |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("ar.residency")
                && !res.is_empty()
                && res != "full_year_resident"
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("Arkansas residency {res:?} requires Form AR1000NR and is outside Tier 1 full-year resident scope"),
                    vec!["ar.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            let status = FilingStatus::from_ctx(ctx);
            if status == FilingStatus::Mfs && ctx.get_bool("ar.mfs_same_return") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Arkansas Status 4 (MFS on Same Return, Column B) is outside Tier 1 scope",
                    vec!["ar.mfs_same_return".into()],
                    Some(C_AR1000F.into()),
                );
            }

            if ctx.get_bool("ar.itemizes_deductions") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Arkansas Form AR3 itemized deductions (AR1000F Line 27) are outside Tier 1 scope",
                    vec!["ar.itemizes_deductions".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("ar.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Arkansas Form AR1000TC credit for income tax paid to another state (AR1000F Line 36) is outside Tier 1 scope",
                    vec!["ar.other_state_credit_claimed".into()],
                    Some("AR Form AR1000F (2025) Line 36; AR1000F Instructions p.15".into()),
                );
            }

            if ctx.get_bool("ar.border_city_exemption") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Arkansas Texarkana border city exemption (AR1000ADJ Line 1) is outside Tier 1 scope",
                    vec!["ar.border_city_exemption".into()],
                    Some(C_AR1000ADJ.into()),
                );
            }

            if ctx.get_bool("ar.aroi_adjustments_nonzero") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Arkansas Form AR-OI depreciation / PET adjustments (AR1000F Line 22) are outside Tier 1 scope",
                    vec!["ar.aroi_adjustments_nonzero".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_str("ar.f1000f.l26.table_choice") == Some("low_income") {
                let dep_count = ctx.get_integer("us.dependents.count").max(0);
                let agi = ctx.get_money("ar.f1000f.l25").non_negative();
                if let Some((zero_max, max_agi)) =
                    low_income_bounds(status, dep_count, &p_scope.low_income_tax_tables)
                    && agi > zero_max
                    && agi <= max_agi
                {
                    in_scope = false;
                    ctx.emit_unsupported(
                        "Arkansas Low Income Tax Table phase-in bracket above the zero-tax threshold requires the full DFA Low Income Table (outside Tier 1 scope)",
                        vec!["ar.f1000f.l26.table_choice".into()],
                        Some(C_TAX.into()),
                    );
                }
            }

            for money_id in [
                "ar.estimated_payments",
                "ar.active_duty_military_pay",
                "ar.non_ar_muni_interest",
                "ar.military_retirement_taxpayer",
                "ar.military_retirement_spouse",
                "ar.adj.l2.tuition_529",
                "ar.f1000f.l48.apply_to_estimated_tax",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_AR1000F.into()),
                    );
                }
            }

            for (key, val) in ctx.query("ar.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Arkansas Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Arkansas TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Arkansas2025)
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
        m.register_rules(&mut graph).expect("ar register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 5);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(2_470));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(4_940));
        assert_eq!(
            p.personal_credits.per_credit_amount,
            Money::from_dollars(29)
        );
        assert_eq!(
            p.regular_tax_recapture.over_100k_base,
            Money::from_dollars(3_809)
        );

        let bad = PARAMS_TOML.replace("per_credit_amount", "bad_credit_amount");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn regular_tax_recapture_cliff_and_pamphlet_examples() {
        let p = Params::load();
        assert_eq!(
            compute_ar_regular_tax(Money::from_dollars(14_850), FilingStatus::Single, p),
            Money::from_dollars(222)
        );
        assert_eq!(
            compute_ar_regular_tax(Money::from_dollars(75_950), FilingStatus::Single, p),
            Money::from_dollars(2_542)
        );
        assert_eq!(
            compute_ar_regular_tax(Money::from_dollars(94_700), FilingStatus::Single, p),
            Money::from_dollars(3_271)
        );
        assert_eq!(
            compute_ar_regular_tax(Money::from_dollars(94_701), FilingStatus::Single, p),
            Money::from_dollars(3_296)
        );
        assert_eq!(
            compute_ar_regular_tax(Money::from_dollars(100_000), FilingStatus::Single, p),
            Money::from_dollars(3_809)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ar/ar-single-w2.toml"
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
            "../../../fixtures/states/2025/ar/ar-mfj-dependents.toml"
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
    fn fixture_senior_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ar/ar-senior-retirement.toml"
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
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ar/ar-investor-treasury.toml"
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
    fn fixture_high_earner_recapture() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ar/ar-high-earner-recapture.toml"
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
    fn fixture_high_earner_other_state_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ar/ar-high-earner-other-state-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ar.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_match_ar1000f_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        for name in ["f1000f", "ar1000f", "ar.f1000f", "ar.ar1000f"] {
            assert_eq!(m.form_required(name, &graph), Some(true));
        }

        let cover_due_or_zero = m.export_cover(&graph).unwrap();
        assert_eq!(
            cover_due_or_zero.mailing_address,
            vec![
                "Arkansas State Income Tax",
                "P.O. Box 2144",
                "Little Rock, AR 72203-2144",
            ]
        );

        let mut refund_graph = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut refund_graph, &mut iv).unwrap();
        m.register_rules(&mut refund_graph).unwrap();
        refund_graph.set_value("us.filing_status", Value::Enum("single".into()));
        refund_graph.set_value(
            "ar.estimated_payments",
            Value::Money(Money::from_dollars(500)),
        );
        refund_graph.recompute_all();

        let cover_refund = m.export_cover(&refund_graph).unwrap();
        assert_eq!(
            cover_refund.mailing_address,
            vec![
                "Arkansas State Income Tax",
                "P.O. Box 1000",
                "Little Rock, AR 72203-1000",
            ]
        );
        assert!(
            !cover_refund
                .attachments
                .iter()
                .any(|a| a.contains("AR1000V"))
        );

        let mut due_graph = Graph::new();
        let mut iv2 = InterviewRegistry::new();
        t4a_fed_2025::register(&mut due_graph, &mut iv2).unwrap();
        m.register_rules(&mut due_graph).unwrap();
        due_graph.set_value("us.filing_status", Value::Enum("single".into()));
        due_graph.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
        due_graph.set_value("us.w2.0.box15", Value::Text("AR".into()));
        due_graph.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(50_000)));
        due_graph.recompute_all();

        let cover_due = m.export_cover(&due_graph).unwrap();
        assert_eq!(cover_due.mailing_address, cover_due_or_zero.mailing_address);
        assert!(cover_due.attachments.iter().any(|a| a.contains("AR1000V")));
    }
}
