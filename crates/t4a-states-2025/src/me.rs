//! Maine tax year 2025 module (`me` — Form 1040ME, Schedules 1A, 1S, 2, and A).
//!
//! Implements Tier 1 full-year Maine resident individual income tax per
//! `research/specs/2025/me/resident.md` and `crates/t4a-states-2025/params/me.toml`:
//! - Federal AGI (`us.f1040.l11a` / `l11b`) starting point (`Form 1040ME Line 14`)
//! - Schedule 1A addition modifications (non-Maine municipal bond interest)
//! - Schedule 1S subtraction modifications (U.S. government bond interest, state income tax
//!   refund, 100% taxable Social Security / RRB benefits, and TY2025 `$48,216` Pension Income
//!   Deduction Worksheet with Social Security offset, L.D. 68 pre-55 exclusion, and FAGI phaseout)
//! - Maine standard deduction (`$15,000` / `$30,000` / `$22,500` + age 65+/blind additions) or
//!   Schedule 2 itemized deductions (`$36,300` non-medical cap + uncapped medical), both subject to
//!   Maine AGI phaseout (`4`-decimal ratio)
//! - `$5,150` personal exemption with Maine AGI phaseout (`4`-decimal ratio)
//! - TY2025 `5.8% / 6.75% / 7.15%` progressive tax brackets (`Line 20`)
//! - Refundable Dependent Exemption Tax Credit (`$305` age 6+, `$610` under age 6, phased out
//!   `$20` per `$500` over threshold) and refundable Maine EITC (`25%` / `50%`)
//! - Maine W-2 / 1099 / W-2G withholding, estimated payments, use tax, and refund / amount due
//! - Explicit `Unsupported` scope guard (`me.scope`) for non-full-year residency (`Schedule NR` /
//!   `NRH`), `me.other_state_credit_claimed`, `me.unsupported.*`, and out-of-scope Schedule
//!   1A/1S/A/PTFC items.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Maine TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/me.toml");

const TAX_YEAR: i32 = 2025;

const CITE_F1040ME: &str =
    "memrs.f1040me.2025; memrs.i1040me.2025 pp.3-13; 36 M.R.S. §§ 5111, 5124-C, 5126-A";
const CITE_SCH1A: &str = "memrs.sch1a.2025 p.1; 36 M.R.S. § 5122(1)";
const CITE_SCH1S: &str = "memrs.sch1s.2025 pp.1-2; memrs.i1040me.2025 pp.2, 7; 36 M.R.S. § 5122(2)";
const CITE_SCH2: &str = "memrs.sch2.2025 pp.1-2; memrs.i1040me.2025 p.10; 36 M.R.S. § 5125";
const CITE_SCHA: &str = "memrs.scha.2025 pp.1-2; memrs.dep_tax_cr.2025 pp.1-2; memrs.eitc.2025 p.1; 36 M.R.S. §§ 5219-S, 5219-SS";
const CITE_SCOPE: &str =
    "memrs.i1040me.2025 pp.1-10; memrs.sch1a.2025; memrs.sch1s.2025; memrs.scha.2025";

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
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBracketsParams {
    fn for_status(&self, status: FilingStatus) -> &[Bracket] {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
    pub additional_unmarried: Money,
    pub additional_married: Money,
    pub aged_born_before: String,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_range: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsParams {
    pub source: String,
    pub note: String,
    pub non_medical_cap: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_range: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalExemptionParams {
    pub source: String,
    pub note: String,
    pub amount: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_range: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PensionDeductionParams {
    pub source: String,
    pub note: String,
    pub max_per_spouse: Money,
    pub min_age_early_distribution_exception: i32,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exempt_rate: Rate,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_range: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentExemptionTaxCreditParams {
    pub source: String,
    pub note: String,
    pub age_6_and_older: Money,
    pub under_age_6: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_step: Money,
    pub phaseout_reduction_per_step: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub with_qualifying_child_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub without_qualifying_child_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConformityParams {
    pub source: String,
    pub irc_conformity_date: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    pub college_529_limit_per_beneficiary: Money,
    pub college_529_agi_limit_single_mfs: Money,
    pub college_529_agi_limit_other: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub safe_harbor_magi_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2025 Maine tax parameters from `params/me.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub personal_exemption: PersonalExemptionParams,
    pub pension_deduction: PensionDeductionParams,
    pub dependent_exemption_tax_credit: DependentExemptionTaxCreditParams,
    pub eitc: EitcParams,
    pub conformity: ConformityParams,
    pub use_tax: UseTaxParams,
    pub payment_thresholds: PaymentThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/me.toml"))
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

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11a").is_absent() {
        ctx.get_money("us.f1040.l11a")
    } else {
        ctx.get_money("us.f1040.l11b")
    }
    .round_dollars()
}

fn is_age_65_plus(ctx: &EvalContext, person: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid aged_born_before date");
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob < cutoff)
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

/// Computes Maine phaseout ratio rounded to 4 decimal places and clamped to `[0, 1]`.
fn phaseout_ratio(income: Money, threshold: Money, range: Money) -> Rate {
    if income <= threshold || range <= Money::ZERO {
        return Rate::ZERO;
    }
    (income - threshold)
        .ratio(range)
        .unwrap_or(Rate::ZERO)
        .round_places(4)
        .clamp_unit()
}

fn apply_linear_phaseout(base: Money, income: Money, threshold: Money, range: Money) -> Money {
    let ratio = phaseout_ratio(income, threshold, range);
    if ratio == Rate::ZERO {
        base.non_negative().round_dollars()
    } else {
        let reduction = base.mul_rate_dollars(ratio);
        (base - reduction).non_negative().round_dollars()
    }
}

fn spouse_eligible_for_age_blind(ctx: &EvalContext, status: FilingStatus) -> bool {
    status == FilingStatus::Mfj
        || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"))
}

fn compute_pension_eligible_by_spouse(
    ctx: &EvalContext,
    p: &PensionDeductionParams,
) -> (Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    let docs = doc_bases(ctx, "1099-r");
    let fagi_pension_cap = (ctx.get_money("us.f1040.l4b").non_negative()
        + ctx.get_money("us.f1040.l5b").non_negative())
    .round_dollars();

    let (mut tp, mut sp) = if docs.is_empty() {
        (fagi_pension_cap, Money::ZERO)
    } else {
        let mut tp_sum = Money::ZERO;
        let mut sp_sum = Money::ZERO;
        for base in docs {
            if ctx.get_bool(&format!("{base}.is_conversion")) {
                continue;
            }
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
            // L.D. 68 (TY2025): exclude early distributions (code 1) and rollovers/Roth codes.
            if !matches!(code, "2" | "3" | "4" | "7" | "S") {
                continue;
            }
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            let is_spouse = owner.eq_ignore_ascii_case("spouse") && status == FilingStatus::Mfj;
            let person = if is_spouse { "spouse" } else { "taxpayer" };
            let is_ira = ctx.get_bool(&format!("{base}.box7.ira_sep_simple"));
            if !is_ira
                && code == "2"
                && let Some(dob) = ctx.get_date(&format!("us.{person}.dob"))
                && dob.age_on(TAX_YEAR, 12, 31) < p.min_age_early_distribution_exception
                && !ctx.get_bool(&format!("{base}.is_sepp"))
            {
                continue;
            }

            let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
                ctx.get_money(&format!("{base}.box2a")).non_negative()
            } else if is_ira {
                ctx.get_money(&format!("{base}.box1")).non_negative()
            } else {
                Money::ZERO
            };

            if is_spouse {
                sp_sum += amt;
            } else {
                tp_sum += amt;
            }
        }
        (tp_sum.round_dollars(), sp_sum.round_dollars())
    };

    if !ctx
        .get("me.pension_deduction.taxpayer_eligible_pension")
        .is_absent()
    {
        tp = ctx
            .get_money("me.pension_deduction.taxpayer_eligible_pension")
            .non_negative()
            .round_dollars();
    }
    if status == FilingStatus::Mfj
        && !ctx
            .get("me.pension_deduction.spouse_eligible_pension")
            .is_absent()
    {
        sp = ctx
            .get_money("me.pension_deduction.spouse_eligible_pension")
            .non_negative()
            .round_dollars();
    }

    // Never deduct more pension than included in federal AGI (l4b + l5b), unless explicit override.
    if ctx
        .get("me.pension_deduction.taxpayer_eligible_pension")
        .is_absent()
        && ctx
            .get("me.pension_deduction.spouse_eligible_pension")
            .is_absent()
        && fagi_pension_cap > Money::ZERO
        && tp + sp > fagi_pension_cap
    {
        let excess = tp + sp - fagi_pension_cap;
        let sp_cut = excess.min(sp);
        sp -= sp_cut;
        tp = (tp - (excess - sp_cut)).non_negative();
    }

    (tp, sp)
}

fn compute_ss_rrb_by_spouse(ctx: &EvalContext) -> (Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    let total_ss = ctx.get_money("us.f1040.l6a").non_negative().round_dollars();
    if status != FilingStatus::Mfj {
        return (total_ss, Money::ZERO);
    }

    let mut tp = Money::ZERO;
    let mut sp = Money::ZERO;
    let mut saw_doc = false;

    for kind in ["ssa-1099", "rrb-1099"] {
        for base in doc_bases(ctx, kind) {
            saw_doc = true;
            let amt = ctx.get_money(&format!("{base}.box5")).non_negative();
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if owner.eq_ignore_ascii_case("spouse") {
                sp += amt;
            } else {
                tp += amt;
            }
        }
    }

    if !saw_doc {
        (total_ss, Money::ZERO)
    } else {
        (tp.round_dollars(), sp.round_dollars())
    }
}

fn compute_dependent_counts_by_age(ctx: &EvalContext) -> (i64, i64) {
    let total = (ctx.get_integer("us.dependents.ctc_count")
        + ctx.get_integer("us.dependents.odc_count"))
    .max(0);
    if total == 0 {
        return (0, 0);
    }

    let mut under_6 = 0i64;
    let mut matched = 0i64;

    for i in 0..4usize {
        let is_credit_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"));
        if is_credit_dep && let Some(dob) = ctx.get_date(&format!("us.person.{i}.dob")) {
            if dob.age_on(TAX_YEAR, 12, 31) < 6 {
                under_6 += 1;
            }
            matched += 1;
        }
    }

    if matched < total {
        for base in doc_bases(ctx, "person") {
            if matched >= total {
                break;
            }
            let idx_opt = base
                .strip_prefix("us.person.")
                .and_then(|s| s.parse::<usize>().ok());
            if let Some(idx) = idx_opt
                && idx < 4
                && (ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.ctc"))
                    || ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.odc")))
            {
                continue;
            }
            if let Some(dob) = ctx.get_date(&format!("{base}.dob")) {
                if dob.age_on(TAX_YEAR, 12, 31) < 6 {
                    under_6 += 1;
                }
                matched += 1;
            }
        }
    }

    let age_6_plus = (total - under_6).max(0);
    (under_6, age_6_plus)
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

/// Maine TY2025 [`StateModule`] (`Form 1040ME`).
#[derive(Debug, Clone, Default)]
pub struct Maine2025;

impl StateModule for Maine2025 {
    fn state_code(&self) -> &str {
        "me"
    }

    fn display_name(&self) -> &str {
        "Maine"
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
        Some("me.f1040me")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "me.f1040me",
                "Form 1040ME — Maine Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "me.sch1a",
                "Form 1040ME Schedule 1A — Income Modifications Additions",
            ),
            StateFormMeta::new(
                "me.sch1s",
                "Form 1040ME Schedule 1S — Income Modifications Subtractions",
            ),
            StateFormMeta::new("me.sch2", "Form 1040ME Schedule 2 — Itemized Deductions"),
            StateFormMeta::new("me.scha", "Form 1040ME Schedule A — Adjustments to Tax"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("me.summary.total_tax".into()),
            refund_or_owed_line: Some("me.summary.refund_or_owed".into()),
            agi_line: Some("me.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let b = |id: &str| graph.get_value(id).as_bool().unwrap_or(false);
        match form {
            "f1040me" | "me.f1040me" => Some(true),
            "sch1a" | "me.sch1a" => Some(m("me.sch1a.l11") > Money::ZERO),
            "sch1s" | "me.sch1s" => Some(m("me.sch1s.l27") > Money::ZERO),
            "sch2" | "me.sch2" => Some(b("us.f1040.itemizes") && m("me.sch2.l7") > Money::ZERO),
            "scha" | "me.scha" => {
                Some(m("me.scha.l9") > Money::ZERO || m("me.scha.l23") > Money::ZERO)
            }
            _ => None,
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            register_main_inputs(g)?;
            register_schedule_1a_and_1s(g, p)?;
            register_schedule_2(g, p)?;
            register_main_return(g, p)?;
            register_schedule_a(g, p)?;
            register_payments_and_summary(g, p)?;
            register_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let p = Params::load();
        register_tier1_resident_interview(registry, "me", "Maine", CITE_F1040ME, false);

        for (fact, kind, label, cite) in [
            (
                "me.muni_interest_non_me",
                QuestionKind::Money,
                "Interest from non-Maine state and municipal bonds",
                CITE_SCH1A,
            ),
            (
                "me.pension_deduction.spouse_eligible_pension",
                QuestionKind::Money,
                "Spouse's eligible non-military pension income (MFJ)",
                &p.pension_deduction.source,
            ),
            (
                "me.pension_deduction.military_retirement",
                QuestionKind::Money,
                "Eligible U.S. military retirement pay included in federal AGI",
                &p.pension_deduction.source,
            ),
            (
                "me.use_tax",
                QuestionKind::Money,
                "Maine sales and use tax due on untaxed purchases",
                &p.use_tax.source,
            ),
            (
                "me.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Maine overpayment to apply to 2026 estimated tax",
                CITE_F1040ME,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "me", label).with_citation(cite));
        }
    }
}

fn register_main_inputs(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();
    let cutoff = p.standard_deduction.aged_born_before.clone();

    node(
        g,
        "me.f1040me.l12a",
        "Taxpayer 65 or over",
        "True if taxpayer was born before 1961-01-02",
        CITE_F1040ME,
        &["us.taxpayer.dob"],
        {
            let cutoff = cutoff.clone();
            move |ctx| Value::Bool(is_age_65_plus(ctx, "taxpayer", &cutoff))
        },
    )?;

    node(
        g,
        "me.f1040me.l12b",
        "Taxpayer blind",
        "True if taxpayer is legally blind",
        CITE_F1040ME,
        &["us.taxpayer.is_blind"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.is_blind")),
    )?;

    node(
        g,
        "me.f1040me.l12c",
        "Spouse 65 or over",
        "True if MFJ (or MFS claiming spouse) and spouse was born before 1961-01-02",
        CITE_F1040ME,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            Value::Bool(
                spouse_eligible_for_age_blind(ctx, status)
                    && is_age_65_plus(ctx, "spouse", &cutoff),
            )
        },
    )?;

    node(
        g,
        "me.f1040me.l12d",
        "Spouse blind",
        "True if MFJ (or MFS claiming spouse) and spouse is legally blind",
        CITE_F1040ME,
        &[
            "us.filing_status",
            "us.spouse.is_blind",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            Value::Bool(
                spouse_eligible_for_age_blind(ctx, status) && ctx.get_bool("us.spouse.is_blind"),
            )
        },
    )?;

    node(
        g,
        "me.f1040me.l13",
        "Total personal exemptions",
        "1 for taxpayer if not dependent, plus 1 for joint/qualifying MFS spouse if not dependent",
        CITE_F1040ME,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
            let sp = match status {
                FilingStatus::Mfj => {
                    i64::from(!ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                }
                FilingStatus::Mfs => {
                    i64::from(ctx.get_bool("us.spouse.mfs_no_income_not_dependent"))
                }
                _ => 0,
            };
            Value::Integer(tp + sp)
        },
    )?;

    node(
        g,
        "me.f1040me.l13a",
        "Qualifying children and dependents",
        "us.dependents.ctc_count + us.dependents.odc_count",
        CITE_F1040ME,
        &["us.dependents.ctc_count", "us.dependents.odc_count"],
        |ctx| {
            let count = (ctx.get_integer("us.dependents.ctc_count")
                + ctx.get_integer("us.dependents.odc_count"))
            .max(0);
            Value::Integer(count)
        },
    )?;

    money_node(
        g,
        "me.f1040me.l14",
        "Federal adjusted gross income",
        "Form 1040 Line 11a (or 11b), rounded to whole dollars",
        CITE_F1040ME,
        &["us.f1040.l11a", "us.f1040.l11b"],
        fed_agi,
    )?;

    Ok(())
}

fn register_schedule_1a_and_1s(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "me.sch1a.l1",
        "Non-Maine municipal and state bond interest",
        "me.muni_interest_non_me (default $0)",
        CITE_SCH1A,
        &["me.muni_interest_non_me"],
        |ctx| {
            ctx.get_money("me.muni_interest_non_me")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch1a.l11",
        "Total addition modifications",
        "Sum of Schedule 1A additions (Line 1 in Tier 1)",
        CITE_SCH1A,
        &["me.sch1a.l1"],
        |ctx| ctx.get_money("me.sch1a.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "me.sch1s.l1",
        "U.S. government bond interest",
        "Sum of 1099-INT Box 3 and 1099-OID Box 8",
        CITE_SCH1S,
        &["us.1099-int.*.box3", "us.1099-oid.*.box8"],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch1s.l2",
        "State income tax refund",
        "Federal Schedule 1 Line 1 taxable state/local income tax refund",
        CITE_SCH1S,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "me.sch1s.l3",
        "Social Security and RRB benefits included in federal AGI",
        "Form 1040 Line 6b (100% exempt in Maine)",
        CITE_SCH1S,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    let pension_params = p.pension_deduction.clone();
    let pension_deps: &[&str] = &[
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l4b",
        "us.f1040.l5b",
        "us.1099-r.*.**",
        "me.pension_deduction.taxpayer_eligible_pension",
        "me.pension_deduction.spouse_eligible_pension",
    ];

    money_node(
        g,
        "me.sch1s.ws.pension.p1",
        "Eligible non-military pension income",
        "Total eligible IRA and pension/annuity distributions included in FAGI (excluding pre-55 non-periodic distributions)",
        &p.pension_deduction.source,
        pension_deps,
        {
            let pp = pension_params.clone();
            move |ctx| {
                let (tp, sp) = compute_pension_eligible_by_spouse(ctx, &pp);
                tp + sp
            }
        },
    )?;

    money_node(
        g,
        "me.sch1s.ws.pension.p2",
        "Maximum allowable pension deduction",
        "$48,216 per spouse with eligible non-military pension income",
        &p.pension_deduction.source,
        pension_deps,
        {
            let pp = pension_params.clone();
            move |ctx| {
                let (tp, sp) = compute_pension_eligible_by_spouse(ctx, &pp);
                let mut cap = pp.max_per_spouse;
                if sp > Money::ZERO {
                    cap += pp.max_per_spouse;
                } else if tp == Money::ZERO {
                    cap = pp.max_per_spouse;
                }
                cap
            }
        },
    )?;

    money_node(
        g,
        "me.sch1s.ws.pension.p3",
        "Total Social Security and RRB received",
        "Total Form 1040 Line 6a Social Security and Railroad Retirement benefits",
        &p.pension_deduction.source,
        &[
            "us.filing_status",
            "us.f1040.l6a",
            "us.ssa-1099.*.**",
            "us.rrb-1099.*.**",
        ],
        |ctx| {
            let (tp, sp) = compute_ss_rrb_by_spouse(ctx);
            tp + sp
        },
    )?;

    let combined_ws_deps: &[&str] = &[
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l4b",
        "us.f1040.l5b",
        "us.f1040.l6a",
        "us.1099-r.*.**",
        "us.ssa-1099.*.**",
        "us.rrb-1099.*.**",
        "me.pension_deduction.taxpayer_eligible_pension",
        "me.pension_deduction.spouse_eligible_pension",
    ];

    money_node(
        g,
        "me.sch1s.ws.pension.p4",
        "Remaining pension cap after Social Security offset",
        "max(0, $48,216 - SS/RRB) per eligible spouse",
        &p.pension_deduction.source,
        combined_ws_deps,
        {
            let pp = pension_params.clone();
            move |ctx| {
                let (p1_tp, p1_sp) = compute_pension_eligible_by_spouse(ctx, &pp);
                let (ss_tp, ss_sp) = compute_ss_rrb_by_spouse(ctx);
                let rem_tp = (pp.max_per_spouse - ss_tp).non_negative();
                let rem_sp = if p1_sp > Money::ZERO {
                    (pp.max_per_spouse - ss_sp).non_negative()
                } else {
                    Money::ZERO
                };
                if p1_tp == Money::ZERO && p1_sp > Money::ZERO {
                    rem_sp
                } else {
                    rem_tp + rem_sp
                }
            }
        },
    )?;

    money_node(
        g,
        "me.sch1s.ws.pension.p5",
        "Pre-phaseout non-military pension deduction",
        "min(eligible pension, remaining cap) per spouse",
        &p.pension_deduction.source,
        combined_ws_deps,
        {
            let pp = pension_params.clone();
            move |ctx| {
                let (p1_tp, p1_sp) = compute_pension_eligible_by_spouse(ctx, &pp);
                let (ss_tp, ss_sp) = compute_ss_rrb_by_spouse(ctx);
                let rem_tp = (pp.max_per_spouse - ss_tp).non_negative();
                let rem_sp = (pp.max_per_spouse - ss_sp).non_negative();
                p1_tp.min(rem_tp) + p1_sp.min(rem_sp)
            }
        },
    )?;

    node(
        g,
        "me.sch1s.ws.pension.p6",
        "Pension deduction phaseout ratio",
        "0 if FAGI <= threshold, else min(1, round_4_decimals((FAGI - threshold) / range))",
        &p.pension_deduction.source,
        &["us.filing_status", "me.f1040me.l14"],
        {
            let pp = pension_params.clone();
            move |ctx| {
                let status = FilingStatus::from_ctx(ctx);
                let fagi = ctx.get_money("me.f1040me.l14");
                let thresh = *pp.phaseout_threshold.get(status);
                let range = *pp.phaseout_range.get(status);
                Value::Rate(phaseout_ratio(fagi, thresh, range))
            }
        },
    )?;

    money_node(
        g,
        "me.sch1s.ws.pension.p8",
        "Phased-out non-military pension deduction",
        "p5 - round_dollars(p5 * p6) per spouse",
        &p.pension_deduction.source,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l6a",
            "us.1099-r.*.**",
            "us.ssa-1099.*.**",
            "us.rrb-1099.*.**",
            "me.pension_deduction.taxpayer_eligible_pension",
            "me.pension_deduction.spouse_eligible_pension",
            "me.sch1s.ws.pension.p6",
        ],
        {
            let pp = pension_params;
            move |ctx| {
                let (p1_tp, p1_sp) = compute_pension_eligible_by_spouse(ctx, &pp);
                let (ss_tp, ss_sp) = compute_ss_rrb_by_spouse(ctx);
                let d_tp = p1_tp.min((pp.max_per_spouse - ss_tp).non_negative());
                let d_sp = p1_sp.min((pp.max_per_spouse - ss_sp).non_negative());
                let ratio = ctx.get_rate("me.sch1s.ws.pension.p6").unwrap_or(Rate::ZERO);
                let out_tp = (d_tp - d_tp.mul_rate_dollars(ratio)).non_negative();
                let out_sp = (d_sp - d_sp.mul_rate_dollars(ratio)).non_negative();
                (out_tp + out_sp).round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "me.sch1s.ws.pension.p9",
        "Eligible U.S. military retirement pay",
        "100% exempt military retirement pay included in federal AGI",
        &p.pension_deduction.source,
        &["me.pension_deduction.military_retirement"],
        |ctx| {
            ctx.get_money("me.pension_deduction.military_retirement")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch1s.l4",
        "Pension income deduction",
        "me.sch1s.ws.pension.p8 + me.sch1s.ws.pension.p9",
        CITE_SCH1S,
        &["me.sch1s.ws.pension.p8", "me.sch1s.ws.pension.p9"],
        |ctx| {
            (ctx.get_money("me.sch1s.ws.pension.p8") + ctx.get_money("me.sch1s.ws.pension.p9"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch1s.l27",
        "Total subtraction modifications",
        "me.sch1s.l1 + me.sch1s.l2 + me.sch1s.l3 + me.sch1s.l4",
        CITE_SCH1S,
        &["me.sch1s.l1", "me.sch1s.l2", "me.sch1s.l3", "me.sch1s.l4"],
        |ctx| {
            (ctx.get_money("me.sch1s.l1")
                + ctx.get_money("me.sch1s.l2")
                + ctx.get_money("me.sch1s.l3")
                + ctx.get_money("me.sch1s.l4"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_schedule_2(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let non_medical_cap = p.itemized_deductions.non_medical_cap;

    money_node(
        g,
        "me.sch2.l1",
        "Federal Schedule A total itemized deductions",
        "us.scha.l17 if federal Schedule A used, else $0",
        CITE_SCH2,
        &["us.f1040.itemizes", "us.scha.l17"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                ctx.get_money("us.scha.l17").non_negative().round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "me.sch2.l2f",
        "Total Schedule 2 itemized subtractions",
        "Federal Schedule A Line 5e SALT + Line 4 medical expenses",
        CITE_SCH2,
        &["us.f1040.itemizes", "us.scha.l5e", "us.scha.l4"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                (ctx.get_money("us.scha.l5e").non_negative()
                    + ctx.get_money("us.scha.l4").non_negative())
                .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "me.sch2.l3e",
        "Total Schedule 2 itemized additions",
        "Federal Schedule A Line 5b real estate taxes + Line 5c personal property taxes",
        CITE_SCH2,
        &["us.f1040.itemizes", "us.scha.l5b", "us.scha.l5c"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                (ctx.get_money("us.scha.l5b").non_negative()
                    + ctx.get_money("us.scha.l5c").non_negative())
                .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "me.sch2.l4",
        "Non-medical Maine itemized deductions",
        "max(0, me.sch2.l1 - me.sch2.l2f + me.sch2.l3e)",
        CITE_SCH2,
        &["me.sch2.l1", "me.sch2.l2f", "me.sch2.l3e"],
        |ctx| {
            (ctx.get_money("me.sch2.l1") - ctx.get_money("me.sch2.l2f")
                + ctx.get_money("me.sch2.l3e"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch2.l6",
        "Capped non-medical Maine itemized deductions",
        "min(me.sch2.l4, $36,300)",
        CITE_SCH2,
        &["me.sch2.l4"],
        move |ctx| {
            ctx.get_money("me.sch2.l4")
                .min(non_medical_cap)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.sch2.l7",
        "Total pre-phaseout Maine itemized deductions",
        "me.sch2.l6 + us.scha.l4 if itemizing, else $0",
        CITE_SCH2,
        &["us.f1040.itemizes", "me.sch2.l6", "us.scha.l4"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                (ctx.get_money("me.sch2.l6") + ctx.get_money("us.scha.l4").non_negative())
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    Ok(())
}

fn register_main_return(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "me.f1040me.l15a",
        "Income addition modifications",
        "me.sch1a.l11",
        CITE_F1040ME,
        &["me.sch1a.l11"],
        |ctx| ctx.get_money("me.sch1a.l11").round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l15b",
        "Income subtraction modifications",
        "me.sch1s.l27",
        CITE_F1040ME,
        &["me.sch1s.l27"],
        |ctx| ctx.get_money("me.sch1s.l27").round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l16",
        "Maine adjusted gross income (MAGI)",
        "me.f1040me.l14 + me.f1040me.l15a - me.f1040me.l15b",
        CITE_F1040ME,
        &["me.f1040me.l14", "me.f1040me.l15a", "me.f1040me.l15b"],
        |ctx| {
            (ctx.get_money("me.f1040me.l14") + ctx.get_money("me.f1040me.l15a")
                - ctx.get_money("me.f1040me.l15b"))
            .round_dollars()
        },
    )?;

    let std_params = p.standard_deduction.clone();
    let item_params = p.itemized_deductions.clone();
    money_node(
        g,
        "me.f1040me.l17",
        "Maine standard or itemized deduction (post-phaseout)",
        "Larger of Maine standard deduction chart or Schedule 2 itemized deductions (subject to MFS/dual-status itemizing rules), reduced by Maine AGI phaseout",
        &p.standard_deduction.source,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
            "us.taxpayer.is_dual_status",
            "me.f1040me.l12a",
            "me.f1040me.l12b",
            "me.f1040me.l12c",
            "me.f1040me.l12d",
            "me.sch2.l7",
            "me.f1040me.l16",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let boxes = i64::from(ctx.get_bool("me.f1040me.l12a"))
                + i64::from(ctx.get_bool("me.f1040me.l12b"))
                + i64::from(ctx.get_bool("me.f1040me.l12c"))
                + i64::from(ctx.get_bool("me.f1040me.l12d"));
            let add_per_box = match status {
                FilingStatus::Single | FilingStatus::Hoh => std_params.additional_unmarried,
                FilingStatus::Mfj | FilingStatus::Mfs | FilingStatus::Qss => {
                    std_params.additional_married
                }
            };
            let std_chart =
                *std_params.basic.get(status) + Money::from_cents(boxes * add_per_box.cents());
            let sch2_total = ctx.get_money("me.sch2.l7").non_negative();

            let must_itemize = ctx.get_bool("us.taxpayer.is_dual_status")
                || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"));
            let use_itemized =
                must_itemize || (ctx.get_bool("us.f1040.itemizes") && sch2_total >= std_chart);

            let (pre, thresh, range) = if use_itemized {
                (
                    sch2_total,
                    *item_params.phaseout_threshold.get(status),
                    *item_params.phaseout_range.get(status),
                )
            } else {
                (
                    std_chart,
                    *std_params.phaseout_threshold.get(status),
                    *std_params.phaseout_range.get(status),
                )
            };

            let magi = ctx.get_money("me.f1040me.l16");
            apply_linear_phaseout(pre, magi, thresh, range)
        },
    )?;

    let ex_params = p.personal_exemption.clone();
    money_node(
        g,
        "me.f1040me.l18",
        "Maine personal exemption (post-phaseout)",
        "me.f1040me.l13 * $5,150 reduced by Maine AGI phaseout",
        &p.personal_exemption.source,
        &["us.filing_status", "me.f1040me.l13", "me.f1040me.l16"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let count = ctx.get_integer("me.f1040me.l13").max(0);
            let pre = Money::from_cents(count * ex_params.amount.cents());
            let magi = ctx.get_money("me.f1040me.l16");
            let thresh = *ex_params.phaseout_threshold.get(status);
            let range = *ex_params.phaseout_range.get(status);
            apply_linear_phaseout(pre, magi, thresh, range)
        },
    )?;

    money_node(
        g,
        "me.f1040me.l19",
        "Maine taxable income",
        "max(0, me.f1040me.l16 - me.f1040me.l17 - me.f1040me.l18)",
        CITE_F1040ME,
        &["me.f1040me.l16", "me.f1040me.l17", "me.f1040me.l18"],
        |ctx| {
            (ctx.get_money("me.f1040me.l16")
                - ctx.get_money("me.f1040me.l17")
                - ctx.get_money("me.f1040me.l18"))
            .non_negative()
            .round_dollars()
        },
    )?;

    let tax_brackets = p.tax_brackets.clone();
    money_node(
        g,
        "me.f1040me.l20",
        "Maine income tax",
        "Progressive 5.8% / 6.75% / 7.15% tax on Maine taxable income",
        &p.tax_brackets.source,
        &["us.filing_status", "me.f1040me.l19"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let ti = ctx.get_money("me.f1040me.l19").non_negative();
            eval_brackets(ti, tax_brackets.for_status(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l20a",
        "Tax credit recapture amounts",
        "$0 in Tier 1 (Unsupported if non-zero)",
        CITE_F1040ME,
        &["me.tax_credit_recapture"],
        |ctx| {
            let _ = ctx.get_money("me.tax_credit_recapture");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "me.f1040me.l21",
        "Nonresident credit",
        "$0 for full-year residents",
        CITE_F1040ME,
        &["me.residency"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "me.f1040me.l22",
        "Total Maine tax",
        "me.f1040me.l20 + me.f1040me.l20a - me.f1040me.l21",
        CITE_F1040ME,
        &["me.f1040me.l20", "me.f1040me.l20a", "me.f1040me.l21"],
        |ctx| {
            (ctx.get_money("me.f1040me.l20") + ctx.get_money("me.f1040me.l20a")
                - ctx.get_money("me.f1040me.l21"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_schedule_a(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let detc = p.dependent_exemption_tax_credit.clone();
    money_node(
        g,
        "me.scha.l1",
        "Refundable Dependent Exemption Tax Credit",
        "$305 per dependent age 6+ and $610 per dependent under age 6, reduced $20 per $500 (or fraction) of MAGI over threshold",
        &p.dependent_exemption_tax_credit.source,
        &[
            "us.filing_status",
            "us.dependents.ctc_count",
            "us.dependents.odc_count",
            "us.f1040.l0.dependent.*.*",
            "us.person.*.**",
            "me.f1040me.l16",
        ],
        move |ctx| {
            let (under_6, age_6_plus) = compute_dependent_counts_by_age(ctx);
            if under_6 == 0 && age_6_plus == 0 {
                return Money::ZERO;
            }
            let gross = Money::from_cents(
                under_6.saturating_mul(detc.under_age_6.cents())
                    + age_6_plus.saturating_mul(detc.age_6_and_older.cents()),
            );
            let status = FilingStatus::from_ctx(ctx);
            let magi = ctx.get_money("me.f1040me.l16");
            let thresh = *detc.phaseout_threshold.get(status);
            if magi <= thresh {
                return gross.round_dollars();
            }
            let excess = magi - thresh;
            let step_cents = detc.phaseout_step.cents().max(1);
            let steps = (excess.cents() + step_cents - 1) / step_cents;
            let reduction =
                Money::from_cents(steps.saturating_mul(detc.phaseout_reduction_per_step.cents()));
            (gross - reduction).non_negative().round_dollars()
        },
    )?;

    let eitc = p.eitc.clone();
    money_node(
        g,
        "me.scha.l4",
        "Refundable Maine Earned Income Tax Credit",
        "25% of federal EIC with qualifying child(ren), or 50% without qualifying child",
        &p.eitc.source,
        &["us.f1040.l27a", "us.eic.n_children"],
        move |ctx| {
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let rate = if ctx.get_integer("us.eic.n_children") > 0 {
                eitc.with_qualifying_child_rate
            } else {
                eitc.without_qualifying_child_rate
            };
            fed_eic.mul_rate_dollars(rate)
        },
    )?;

    money_node(
        g,
        "me.scha.l9",
        "Total refundable credits",
        "me.scha.l1 + me.scha.l4",
        CITE_SCHA,
        &["me.scha.l1", "me.scha.l4"],
        |ctx| {
            (ctx.get_money("me.scha.l1") + ctx.get_money("me.scha.l4"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.scha.l23",
        "Allowable nonrefundable credits",
        "$0 in Tier 1 (Unsupported if other-state credit or Schedule A credits claimed)",
        CITE_SCHA,
        &["me.other_state_credit_claimed", "me.scha.other_credits"],
        |_ctx| Money::ZERO,
    )?;

    Ok(())
}

fn register_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "me.f1040me.l23",
        "Nonrefundable tax credits",
        "me.scha.l23",
        CITE_F1040ME,
        &["me.scha.l23"],
        |ctx| ctx.get_money("me.scha.l23").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l24",
        "Net Maine income tax",
        "max(0, me.f1040me.l22 - me.f1040me.l23)",
        CITE_F1040ME,
        &["me.f1040me.l22", "me.f1040me.l23"],
        |ctx| {
            (ctx.get_money("me.f1040me.l22") - ctx.get_money("me.f1040me.l23"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);

    money_node(
        g,
        "me.f1040me.l25a",
        "Maine income tax withheld",
        "Sum of W-2 Box 17 and 1099/W-2G state tax withheld where state == ME",
        CITE_F1040ME,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "ME") + sum_state_1099_withholding(ctx, "ME"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l25b",
        "2025 estimated payments and extensions",
        "me.estimated_payments (default $0)",
        CITE_F1040ME,
        &["me.estimated_payments"],
        |ctx| {
            ctx.get_money("me.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l25c",
        "Refundable tax credits",
        "me.scha.l9",
        CITE_F1040ME,
        &["me.scha.l9"],
        |ctx| ctx.get_money("me.scha.l9").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l25d",
        "Property Tax Fairness Credit",
        "$0 in Tier 1 (Schedule PTFC out of scope)",
        CITE_F1040ME,
        &["me.ptfc_stfc_claimed"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "me.f1040me.l25e",
        "Sales Tax Fairness Credit",
        "$0 in Tier 1 (Schedule STFC out of scope)",
        CITE_F1040ME,
        &["me.ptfc_stfc_claimed"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "me.f1040me.l25f",
        "Total payments and refundable credits",
        "me.f1040me.l25a + l25b + l25c + l25d + l25e",
        CITE_F1040ME,
        &[
            "me.f1040me.l25a",
            "me.f1040me.l25b",
            "me.f1040me.l25c",
            "me.f1040me.l25d",
            "me.f1040me.l25e",
        ],
        |ctx| {
            (ctx.get_money("me.f1040me.l25a")
                + ctx.get_money("me.f1040me.l25b")
                + ctx.get_money("me.f1040me.l25c")
                + ctx.get_money("me.f1040me.l25d")
                + ctx.get_money("me.f1040me.l25e"))
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l27",
        "Net payments",
        "me.f1040me.l25f on original return",
        CITE_F1040ME,
        &["me.f1040me.l25f"],
        |ctx| ctx.get_money("me.f1040me.l25f").round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l28",
        "Income tax overpaid",
        "max(0, me.f1040me.l27 - me.f1040me.l24)",
        CITE_F1040ME,
        &["me.f1040me.l27", "me.f1040me.l24"],
        |ctx| {
            (ctx.get_money("me.f1040me.l27") - ctx.get_money("me.f1040me.l24"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l29",
        "Income tax underpaid",
        "max(0, me.f1040me.l24 - me.f1040me.l27)",
        CITE_F1040ME,
        &["me.f1040me.l24", "me.f1040me.l27"],
        |ctx| {
            (ctx.get_money("me.f1040me.l24") - ctx.get_money("me.f1040me.l27"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l30",
        "Maine use tax",
        "me.use_tax (default $0)",
        &p.use_tax.source,
        &["me.use_tax"],
        |ctx| ctx.get_money("me.use_tax").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "me.f1040me.l33",
        "Net overpayment",
        "max(0, me.f1040me.l28 - me.f1040me.l30)",
        CITE_F1040ME,
        &["me.f1040me.l28", "me.f1040me.l30"],
        |ctx| {
            (ctx.get_money("me.f1040me.l28") - ctx.get_money("me.f1040me.l30"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l34a",
        "Overpayment credited to 2026 estimated tax",
        "min(me.f1040me.l33, max(0, me.refund.apply_to_estimated_tax))",
        CITE_F1040ME,
        &["me.f1040me.l33", "me.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("me.refund.apply_to_estimated_tax")
                .non_negative()
                .min(ctx.get_money("me.f1040me.l33"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l34b",
        "Maine refund",
        "max(0, me.f1040me.l33 - me.f1040me.l34a)",
        &p.payment_thresholds.source,
        &["me.f1040me.l33", "me.f1040me.l34a"],
        |ctx| {
            (ctx.get_money("me.f1040me.l33") - ctx.get_money("me.f1040me.l34a"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "me.f1040me.l35",
        "Total amount due",
        "me.f1040me.l29 + max(0, me.f1040me.l30 - me.f1040me.l28)",
        &p.payment_thresholds.source,
        &["me.f1040me.l29", "me.f1040me.l30", "me.f1040me.l28"],
        |ctx| {
            let excess_use =
                (ctx.get_money("me.f1040me.l30") - ctx.get_money("me.f1040me.l28")).non_negative();
            (ctx.get_money("me.f1040me.l29") + excess_use).round_dollars()
        },
    )?;

    money_node(
        g,
        "me.summary.agi",
        "Maine summary AGI",
        "me.f1040me.l16",
        CITE_F1040ME,
        &["me.f1040me.l16"],
        |ctx| ctx.get_money("me.f1040me.l16"),
    )?;

    money_node(
        g,
        "me.summary.total_tax",
        "Maine summary total tax",
        "me.f1040me.l24 + me.f1040me.l30",
        CITE_F1040ME,
        &["me.f1040me.l24", "me.f1040me.l30"],
        |ctx| (ctx.get_money("me.f1040me.l24") + ctx.get_money("me.f1040me.l30")).round_dollars(),
    )?;

    money_node(
        g,
        "me.summary.refund_or_owed",
        "Maine summary refund (+) or owed (-)",
        "me.f1040me.l27 - (me.f1040me.l24 + me.f1040me.l30)",
        CITE_F1040ME,
        &["me.f1040me.l27", "me.f1040me.l24", "me.f1040me.l30"],
        |ctx| {
            (ctx.get_money("me.f1040me.l27")
                - (ctx.get_money("me.f1040me.l24") + ctx.get_money("me.f1040me.l30")))
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "me.scope",
        "Maine Tier 1 scope guard",
        "Enforces full-year resident Form 1040ME scope and emits Unsupported for non-residents, other-state credits, PTFC/STFC, and me.unsupported.* flags",
        CITE_SCOPE,
        &[
            "me.residency",
            "me.other_state_credit_claimed",
            "me.sch1a.other_additions",
            "me.sch1s.other_subtractions",
            "me.scha.other_credits",
            "me.ptfc_stfc_claimed",
            "me.eic.pro_forma_claimed",
            "me.tax_credit_recapture",
            "me.rew_withholding",
            "me.underpayment_penalty",
            "me.sch_cp_contributions",
            "me.unsupported.*",
        ],
        |ctx| {
            let mut in_scope = true;
            if ctx.get_str("me.residency") != Some("full_year_resident") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Maine Form 1040ME Tier 1 supports full-year residents only; Schedule NR / NRH is outside Tier 1 scope",
                    vec!["me.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("me.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Maine credit for income tax paid to another jurisdiction (Schedule A Line 14) is outside Tier 1 scope",
                    vec!["me.other_state_credit_claimed".into()],
                    Some(CITE_SCHA.into()),
                );
            }

            for (fact_id, desc, cite) in [
                (
                    "me.sch1a.other_additions",
                    "Other Schedule 1A additions",
                    CITE_SCH1A,
                ),
                (
                    "me.sch1s.other_subtractions",
                    "Other Schedule 1S subtractions",
                    CITE_SCH1S,
                ),
                (
                    "me.scha.other_credits",
                    "Other Schedule A credits",
                    CITE_SCHA,
                ),
                (
                    "me.ptfc_stfc_claimed",
                    "Schedule PTFC/STFC credits",
                    CITE_F1040ME,
                ),
                (
                    "me.eic.pro_forma_claimed",
                    "Maine pro-forma young-adult/ITIN EIC",
                    CITE_SCHA,
                ),
                (
                    "me.tax_credit_recapture",
                    "Form 1040ME Line 20a credit recapture",
                    CITE_F1040ME,
                ),
                (
                    "me.rew_withholding",
                    "Form REW-1-1040 real estate withholding",
                    CITE_F1040ME,
                ),
                (
                    "me.underpayment_penalty",
                    "Form 2210ME underpayment penalty",
                    CITE_F1040ME,
                ),
                (
                    "me.sch_cp_contributions",
                    "Schedule CP voluntary contributions",
                    CITE_F1040ME,
                ),
            ] {
                if is_active_unsupported_value(ctx.get(fact_id)) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{desc} is outside Tier 1 Maine scope"),
                        vec![fact_id.into()],
                        Some(cite.into()),
                    );
                }
            }

            for (key, val) in ctx.query("me.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Maine Tier 1 scope"),
                        vec![key.to_string()],
                        Some(CITE_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Maine TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Maine2025)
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
        m.register_rules(&mut graph).expect("me register_rules");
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
            let matched = val.to_display_string().as_deref() == Some(expected_str.trim())
                || val.to_scenario_string().as_deref() == Some(expected_str.trim())
                || expected_str
                    .parse::<Money>()
                    .ok()
                    .is_some_and(|m| val.as_money() == Some(m))
                || expected_str
                    .parse::<i64>()
                    .ok()
                    .is_some_and(|i| val.as_integer() == Some(i));
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.personal_exemption.amount, Money::from_dollars(5_150));
        assert_eq!(
            p.pension_deduction.max_per_spouse,
            Money::from_dollars(48_216)
        );
        assert_eq!(
            p.itemized_deductions.non_medical_cap,
            Money::from_dollars(36_300)
        );
        assert_eq!(
            p.dependent_exemption_tax_credit.age_6_and_older,
            Money::from_dollars(305)
        );
        assert_eq!(
            p.dependent_exemption_tax_credit.under_age_6,
            Money::from_dollars(610)
        );
        assert_eq!(
            p.eitc.with_qualifying_child_rate,
            Rate::percent("25").unwrap()
        );
        assert_eq!(
            p.eitc.without_qualifying_child_rate,
            Rate::percent("50").unwrap()
        );

        let bad = PARAMS_TOML.replace("non_medical_cap =", "other_cap =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "me");
        assert_eq!(m.display_name(), "Maine");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
        assert_eq!(m.primary_form(), Some("me.f1040me"));
        assert_eq!(m.forms().len(), 5);
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("me.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("me.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("me.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("me.residency"));
        assert!(interview.asks("me.estimated_payments"));
        assert!(interview.asks("me.other_state_credit_claimed"));
        assert!(interview.asks("me.muni_interest_non_me"));
        assert!(interview.asks("me.use_tax"));
    }

    #[test]
    fn pension_phaseout_and_personal_exemption_phaseout() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 1, 10)));
        g.set_value("me.residency", Value::Enum("full_year_resident".into()));
        // $150,000 W-2 + $48,216 pension -> FAGI $198,216 (pension phaseout: ($198,216 - $125,000) / $100,000 = 0.7322)
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(150_000)));
        g.set_value(
            "us.1099-r.0.box1",
            Value::Money(Money::from_dollars(48_216)),
        );
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(48_216)),
        );
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value("us.1099-r.0.box7.ira_sep_simple", Value::Bool(false));

        assert_eq!(
            g.get_value("me.sch1s.ws.pension.p6").as_rate(),
            Some(Rate::decimal("0.7322").unwrap())
        );
        // 48,216 - round(48,216 * 0.7322) = 48,216 - 35,304 = 12,912
        assert_eq!(
            g.get_value("me.sch1s.l4").as_money(),
            Some(Money::from_dollars(12_912))
        );

        // Push income above $333,450 personal exemption phaseout threshold
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(400_000)));
        // MAGI = 448,216 -> excess = 114,766 / 125,000 = 0.9181 -> reduction = round(5150 * 0.9181) = 4728 -> 422
        assert_eq!(
            g.get_value("me.f1040me.l18").as_money(),
            Some(Money::from_dollars(422))
        );
    }

    #[test]
    fn schedule_2_itemized_deduction_cap_and_medical_uncapped() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("me.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(80_000)));
        g.set_value("us.w2.0.box15", Value::Text("ME".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_000)));
        g.set_value(
            "us.scha.taxes.real_estate",
            Value::Money(Money::from_dollars(10_000)),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.amount",
            Value::Money(Money::from_dollars(40_000)),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.is_eligible",
            Value::Bool(true),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.has_acknowledgment",
            Value::Bool(true),
        );
        g.set_value(
            "us.scha.medical.0.paid",
            Value::Money(Money::from_dollars(12_000)),
        );
        g.set_value("us.scha.medical.0.is_eligible", Value::Bool(true));

        // Non-medical = 10k prop tax + 40k charity = 50k -> capped at 36,300
        // Medical deductible over 7.5% of $80k ($6,000) = $6,000 uncapped -> total = 42,300
        assert_eq!(
            g.get_value("me.sch2.l6").as_money(),
            Some(Money::from_dollars(36_300))
        );
        assert_eq!(
            g.get_value("me.sch2.l7").as_money(),
            Some(Money::from_dollars(42_300))
        );
        assert_eq!(
            g.get_value("me.f1040me.l17").as_money(),
            Some(Money::from_dollars(42_300))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_pension_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-senior-pension-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_phaseout() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-high-earner-phaseout.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/me/me-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["me.residency".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
