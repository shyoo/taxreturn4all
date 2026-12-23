//! Virginia TY2025 personal income tax module (`va` — Form 760 & Schedule ADJ).
//!
//! Implements Tier 1 full-year resident core for Virginia Form 760
//! (`StateTaxRegime::Progressive`: 2% / 3% / 5% / 5.75% brackets) per
//! `research/specs/2025/va/resident.md` and `params/va.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, eval_brackets,
    register_tier1_resident_interview, sum_state_1099_withholding, sum_state_w2_withholding,
};

/// Verbatim Virginia TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/va.toml");

const C_F760: &str = "va-tax.f760.2025; va-tax.i760.2025 pp.1-13";
const C_SCH_ADJ: &str = "va-tax.sch_adj.2025; va-tax.i760.2025 pp.17-25";
const C_TAX: &str =
    "va-tax.f760.2025 Line 16; va-tax.i760.2025 pp.3, 11, 35; va-leg.vacode-58-1-320.2025";
const C_EXEMPTIONS: &str =
    "va-tax.f760.2025 p.1; va-tax.i760.2025 p.9; va-leg.vacode-58-1-322-03.2025";
const C_AGE_DED: &str = "va-tax.f760.2025 Line 4; va-tax.i760.2025 pp.9-11; va-leg.vacode-58-1-322-03.2025 (Va. Code § 58.1-322.03(5))";
const C_STA: &str = "va-tax.f760.2025 Line 17; va-tax.i760.2025 pp.12-13";
const C_EIC: &str = "va-tax.sch_adj.2025 Lines 10-17; va-tax.i760.2025 pp.1, 24-25; va-leg.vacode-58-1-339-8.2025 (Va. Code § 58.1-339.8)";
const C_PAYMENTS: &str = "va-tax.f760.2025 Lines 19a-36; va-tax.i760.2025 pp.13-14";
const C_SCOPE: &str =
    "va-tax.f760.2025; va-tax.i760.2025; va-tax.f760py.2025; va-tax.f763.2025; va-tax.sch_osc.2025";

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

    fn va_code(self) -> &'static str {
        match self {
            Self::Single | Self::Hoh | Self::Qss => "1",
            Self::Mfj => "2",
            Self::Mfs => "3",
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
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub personal: Money,
    pub dependent: Money,
    pub age_65_plus: Money,
    pub blind: Money,
    pub age_65_born_on_or_before: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgeDeductionParams {
    pub source: String,
    pub note: String,
    pub max_per_spouse: Money,
    pub unconditional_born_on_or_before: String,
    pub eligible_born_on_or_before: String,
    pub afagi_threshold_single: Money,
    pub afagi_threshold_married: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpouseTaxAdjustmentParams {
    pub source: String,
    pub note: String,
    pub max_credit: Money,
    pub min_combined_taxable_income: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowIncomeAndEicParams {
    pub source: String,
    pub note: String,
    pub low_income_credit_per_exemption: Money,
    #[serde(deserialize_with = "t4a_states_common::deserialize_percent_rate")]
    pub refundable_eic_rate: Rate,
    pub poverty_guideline_1: Money,
    pub poverty_guideline_2: Money,
    pub poverty_guideline_3: Money,
    pub poverty_guideline_4: Money,
    pub poverty_guideline_5: Money,
    pub poverty_guideline_6: Money,
    pub poverty_guideline_7: Money,
    pub poverty_guideline_8: Money,
    pub poverty_guideline_per_additional: Money,
}

impl LowIncomeAndEicParams {
    fn poverty_guideline(&self, household_size: i64) -> Money {
        match household_size {
            ..=1 => self.poverty_guideline_1,
            2 => self.poverty_guideline_2,
            3 => self.poverty_guideline_3,
            4 => self.poverty_guideline_4,
            5 => self.poverty_guideline_5,
            6 => self.poverty_guideline_6,
            7 => self.poverty_guideline_7,
            8 => self.poverty_guideline_8,
            n => {
                let extra = n - 8;
                self.poverty_guideline_8
                    + Money::from_cents(
                        self.poverty_guideline_per_additional
                            .cents()
                            .saturating_mul(extra),
                    )
            }
        }
    }
}

/// Verified TY2025 Virginia tax parameters from `params/va.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: ByStatus<Vec<Bracket>>,
    pub filing_thresholds: ByStatus<Money>,
    pub standard_deduction: ByStatus<Money>,
    pub exemptions: ExemptionsParams,
    pub age_deduction: AgeDeductionParams,
    pub spouse_tax_adjustment: SpouseTaxAdjustmentParams,
    pub low_income_and_eic: LowIncomeAndEicParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/va.toml"))
    }
}

/// Virginia TY2025 [`StateModule`] (Form 760 & Schedule ADJ full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Virginia2025;

impl StateModule for Virginia2025 {
    fn state_code(&self) -> &str {
        "va"
    }

    fn display_name(&self) -> &str {
        "Virginia"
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
        Some("va.f760")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "va.f760",
                "Form 760 — Virginia Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "va.sch_adj",
                "Schedule ADJ (Form 760) — Adjustments to Income and Credits",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("va.summary.total_tax".to_string()),
            refund_or_owed_line: Some("va.summary.refund_or_owed".to_string()),
            agi_line: Some("va.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f760" | "va.f760" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // va-tax.i760.2025 PDF p. 44 (printed p. 43): Department of Taxation direct mailing addresses.
        let due = graph
            .get_value("va.f760.l35")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Virginia Department of Taxation".into(),
                "P.O. Box 760".into(),
                "Richmond, VA 23218-0760".into(),
            ]
        } else {
            vec![
                "Virginia Department of Taxation".into(),
                "P.O. Box 1498".into(),
                "Richmond, VA 23218-1498".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "Enclose copies of Form(s) W-2, W-2G, 1099, and VK-1 showing Virginia income tax withheld.".into(),
                "Enclose Schedule ADJ if claiming additions, subtractions, or Low-Income/VA EIC credit.".into(),
                "Sign and date Form 760 page 2 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_va_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "va", "Virginia", C_F760, false);

        for (fact, kind, label, help, cite) in [
            (
                "va.schedule_cr_claimed",
                QuestionKind::Bool,
                "Claiming credits on Virginia Schedule CR",
                "Nonrefundable or refundable Virginia credits claimed on Schedule CR (Line 25).",
                C_F760,
            ),
            (
                "va.adj.out_of_state_muni_interest",
                QuestionKind::Money,
                "Out-of-state municipal bond interest",
                "Tax-exempt interest on obligations of states other than Virginia (Schedule ADJ Line 1).",
                C_SCH_ADJ,
            ),
            (
                "va.adj.us_gov_dividend_income",
                QuestionKind::Money,
                "Qualifying U.S. government mutual-fund dividends/gains",
                "Qualifying U.S. government obligation dividends not already reported on Form 1099-INT/OID Box 3/8 (Schedule ADJ Line 4).",
                C_SCH_ADJ,
            ),
            (
                "va.spouse_vagi",
                QuestionKind::Money,
                "Spouse separate Virginia Adjusted Gross Income",
                "Optional spouse separate VAGI for Spouse Tax Adjustment (Line 17) when joint non-wage income exists.",
                C_STA,
            ),
            (
                "va.spouse_afagi",
                QuestionKind::Money,
                "Spouse Adjusted Federal AGI (for MFS Age Deduction)",
                "Required when married filing separately and age 65+ (born 1939-01-02 through 1961-01-01) to compute combined AFAGI phaseout.",
                C_AGE_DED,
            ),
            (
                "va.taxpayer.is_blind",
                QuestionKind::Bool,
                "Taxpayer is legally blind (Virginia override)",
                "Optional override for Form 760 Exemptions Section B ($800 blind exemption).",
                C_EXEMPTIONS,
            ),
            (
                "va.spouse.is_blind",
                QuestionKind::Bool,
                "Spouse is legally blind (Virginia override)",
                "Optional override for spouse Form 760 Exemptions Section B ($800 blind exemption).",
                C_EXEMPTIONS,
            ),
            (
                "va.dependents.count",
                QuestionKind::Count,
                "Number of Virginia qualifying dependents",
                "Optional override for Form 760 Exemptions Section A dependent count ($930 each); defaults to federal dependent count.",
                C_EXEMPTIONS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "va", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Virginia TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Virginia2025)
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
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("va.dependents.count").is_absent() {
        ctx.get_integer("va.dependents.count").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn is_born_on_or_before(ctx: &EvalContext, dob_id: &str, cutoff: Date) -> bool {
    ctx.get_date(dob_id).is_some_and(|dob| dob <= cutoff)
}

fn is_blind(ctx: &EvalContext, person: &str) -> bool {
    let va_id = format!("va.{person}.is_blind");
    if !ctx.get(&va_id).is_absent() {
        ctx.get_bool(&va_id)
    } else {
        let fed_line = format!("us.f1040.l12d.{person}.blind");
        if !ctx.get(&fed_line).is_absent() {
            ctx.get_bool(&fed_line)
        } else {
            ctx.get_bool(&format!("us.{person}.is_blind"))
        }
    }
}

fn earned_income_for_dependent(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.ws.std_ded_dep.earned_income").is_absent() {
        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
            .non_negative()
    } else {
        ctx.get_money("us.f1040.l1z").non_negative()
    }
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-int") {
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

fn sum_va_withholding_for_owner(
    ctx: &EvalContext,
    status: FilingStatus,
    target_spouse: bool,
) -> Money {
    if target_spouse && status != FilingStatus::Mfj {
        return Money::ZERO;
    }

    const SPECS: &[(&str, &str, &str)] = &[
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

    let mut total = Money::ZERO;
    for &(pattern, amt_box, state_box) in SPECS {
        for (id, value) in ctx.query(pattern) {
            let Some(prefix) = id.strip_suffix(amt_box) else {
                continue;
            };
            let matches_va = ctx
                .get_str(&format!("{prefix}{state_box}"))
                .is_some_and(|st| st.trim().eq_ignore_ascii_case("VA"));
            if !matches_va {
                continue;
            }
            let owner = ctx
                .get_str(&format!("{prefix}.owner"))
                .unwrap_or("taxpayer");
            let is_spouse = owner == "spouse";
            if status != FilingStatus::Mfj || is_spouse == target_spouse {
                total += value.as_money().unwrap_or(Money::ZERO);
            }
        }
    }
    // Sanity check: for non-MFJ, `sum_state_w2_withholding + sum_state_1099_withholding` matches l19a.
    if status != FilingStatus::Mfj && !target_spouse {
        debug_assert_eq!(
            total,
            sum_state_w2_withholding(ctx, "VA") + sum_state_1099_withholding(ctx, "VA")
        );
    }
    total
}

#[derive(Debug, Clone, Copy)]
enum AgeDedKind {
    None,
    Unconditional,
    IncomeBased,
}

fn classify_age_deduction(dob: Option<Date>, p: &AgeDeductionParams) -> AgeDedKind {
    let Some(dob) = dob else {
        return AgeDedKind::None;
    };
    let uncond: Date = p
        .unconditional_born_on_or_before
        .parse()
        .expect("valid unconditional date");
    let elig: Date = p
        .eligible_born_on_or_before
        .parse()
        .expect("valid eligible date");
    if dob <= uncond {
        AgeDedKind::Unconditional
    } else if dob <= elig {
        AgeDedKind::IncomeBased
    } else {
        AgeDedKind::None
    }
}

/// Computes raw Age 65+ Deduction per spouse `(taxpayer, spouse)` before any § 58.1-339.8(D)
/// credit election.
fn compute_raw_age_deductions(ctx: &EvalContext, p: &Params) -> (Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    let age_p = &p.age_deduction;
    let tp_kind = classify_age_deduction(ctx.get_date("us.taxpayer.dob"), age_p);
    let sp_kind = if status == FilingStatus::Mfj {
        classify_age_deduction(ctx.get_date("us.spouse.dob"), age_p)
    } else {
        AgeDedKind::None
    };

    let fagi = fed_agi(ctx).round_dollars();
    let ss_taxable = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    let tp_afagi = (fagi - ss_taxable).non_negative();

    let combined_afagi = if status == FilingStatus::Mfs {
        tp_afagi
            + ctx
                .get_money("va.spouse_afagi")
                .non_negative()
                .round_dollars()
    } else {
        tp_afagi
    };

    let threshold = match status {
        FilingStatus::Mfj | FilingStatus::Mfs => age_p.afagi_threshold_married,
        FilingStatus::Single | FilingStatus::Hoh | FilingStatus::Qss => {
            age_p.afagi_threshold_single
        }
    };
    let excess = (combined_afagi - threshold).non_negative();

    let mut tp_ded = Money::ZERO;
    let mut sp_ded = Money::ZERO;
    let mut income_based_spouses = 0i64;

    match tp_kind {
        AgeDedKind::Unconditional => tp_ded = age_p.max_per_spouse,
        AgeDedKind::IncomeBased => income_based_spouses += 1,
        AgeDedKind::None => {}
    }
    match sp_kind {
        AgeDedKind::Unconditional => sp_ded = age_p.max_per_spouse,
        AgeDedKind::IncomeBased => income_based_spouses += 1,
        AgeDedKind::None => {}
    }

    if income_based_spouses > 0 {
        let pool = (Money::from_cents(
            age_p
                .max_per_spouse
                .cents()
                .saturating_mul(income_based_spouses),
        ) - excess)
            .non_negative()
            .round_dollars();
        match (tp_kind, sp_kind) {
            (AgeDedKind::IncomeBased, AgeDedKind::IncomeBased) => {
                let half = pool.mul_rate(Rate::new(1, 2));
                tp_ded = half;
                sp_ded = pool - half;
            }
            (AgeDedKind::IncomeBased, _) => tp_ded = pool,
            (_, AgeDedKind::IncomeBased) => sp_ded = pool,
            _ => {}
        }
    }

    (tp_ded, sp_ded)
}

/// Computes raw Section B ($800) age 65+ / blind exemption counts `(taxpayer, spouse)`.
fn compute_raw_sec_b_counts(ctx: &EvalContext, p: &Params) -> (i64, i64) {
    let status = FilingStatus::from_ctx(ctx);
    let cutoff: Date = p
        .exemptions
        .age_65_born_on_or_before
        .parse()
        .expect("valid age_65 cutoff");
    let tp = i64::from(is_born_on_or_before(ctx, "us.taxpayer.dob", cutoff))
        + i64::from(is_blind(ctx, "taxpayer"));
    let sp = if status == FilingStatus::Mfj {
        i64::from(is_born_on_or_before(ctx, "us.spouse.dob", cutoff))
            + i64::from(is_blind(ctx, "spouse"))
    } else {
        0
    };
    (tp, sp)
}

/// Separates MFJ income by owner for Spouse Tax Adjustment (`Line 17`).
/// Returns `(spouse_vagi_if_known_or_derived, has_ambiguous_joint_income)`.
fn derive_mfj_spouse_vagi(
    ctx: &EvalContext,
    total_vagi: Money,
    sp_age_ded: Money,
) -> (Money, bool) {
    if !ctx.get("va.spouse_vagi").is_absent() {
        return (ctx.get_money("va.spouse_vagi").round_dollars(), false);
    }

    let mut sp_income = Money::ZERO;
    let mut ambiguous = false;

    let mut check_owner_amount = |base: &str, amt: Money| {
        if amt.is_zero() {
            return;
        }
        match ctx.get_str(&format!("{base}.owner")) {
            Some("spouse") => sp_income += amt,
            Some("taxpayer") | None => {}
            Some(_) => ambiguous = true,
        }
    };

    for base in doc_bases(ctx, "w2") {
        check_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-int") {
        // `box3` (U.S. Treasury interest) is subtracted on Schedule ADJ Line 4, so only `box1`
        // enters VAGI.
        check_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-div") {
        let amt = ctx.get_money(&format!("{base}.box1a")) + ctx.get_money(&format!("{base}.box2a"));
        check_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "1099-oid") {
        let amt = ctx.get_money(&format!("{base}.box1")) + ctx.get_money(&format!("{base}.box2"));
        check_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "1099-r") {
        check_owner_amount(&base, ctx.get_money(&format!("{base}.box2a")));
    }
    for base in doc_bases(ctx, "1099-nec") {
        check_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-misc") {
        let amt = ctx.get_money(&format!("{base}.box1"))
            + ctx.get_money(&format!("{base}.box2"))
            + ctx.get_money(&format!("{base}.box3"));
        check_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "w2g") {
        check_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }

    // Capital gains, Schedule C/E/F, other Schedule 1 income (besides state refund `us.sch1.l1`),
    // or federal adjustments (`us.f1040.l10`) are unattributed on joint returns unless `va.spouse_vagi`
    // is explicitly provided.
    let unattributed = !ctx.get_money("us.f1040.l7a").is_zero()
        || !ctx.get_money("us.f1040.l10").is_zero()
        || (ctx.get_money("us.f1040.l8") - ctx.get_money("us.sch1.l1")) != Money::ZERO;
    if unattributed {
        ambiguous = true;
    }

    let sp_vagi = (sp_income - sp_age_ded).round_dollars().min(total_vagi);
    (sp_vagi, ambiguous)
}

fn compute_sta(
    ctx: &EvalContext,
    p: &Params,
    total_vagi: Money,
    total_ti: Money,
    tax_before_sta: Money,
    sp_age_ded: Money,
    sp_sec_b_count: i64,
) -> Money {
    let status = FilingStatus::from_ctx(ctx);
    if status != FilingStatus::Mfj
        || total_ti <= p.spouse_tax_adjustment.min_combined_taxable_income
    {
        return Money::ZERO;
    }
    let (sp_vagi, _) = derive_mfj_spouse_vagi(ctx, total_vagi, sp_age_ded);
    let tp_vagi = total_vagi - sp_vagi;

    let tp_sec_b_count = if sp_age_ded.is_zero() && sp_sec_b_count == 0 {
        // Still use taxpayer's own Section B count when computing taxpayer separate TI.
        let (tp_b, _) = compute_raw_sec_b_counts(ctx, p);
        if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
            0
        } else {
            tp_b
        }
    } else {
        compute_raw_sec_b_counts(ctx, p).0
    };

    let tp_ex = p.exemptions.personal
        + Money::from_cents(
            p.exemptions
                .age_65_plus
                .cents()
                .saturating_mul(tp_sec_b_count),
        );
    let sp_ex = p.exemptions.personal
        + Money::from_cents(
            p.exemptions
                .age_65_plus
                .cents()
                .saturating_mul(sp_sec_b_count),
        );

    let tp_sep_ti = (tp_vagi - tp_ex).round_dollars();
    let sp_sep_ti = (sp_vagi - sp_ex).round_dollars();

    if tp_sep_ti <= Money::ZERO || sp_sep_ti <= Money::ZERO {
        return Money::ZERO;
    }

    let min_sep_ti = tp_sep_ti.min(sp_sep_ti);
    let half_ti = total_ti.mul_rate(Rate::new(1, 2));
    let col_a = min_sep_ti.min(half_ti);

    // Line 5 shortcut (i760 p. 12): if col_a > $17,000 and Line 15 > $34,000, STA = $259.
    if col_a > Money::from_dollars(17_000) && total_ti > Money::from_dollars(34_000) {
        return p.spouse_tax_adjustment.max_credit;
    }

    let col_b = (total_ti - col_a).non_negative();
    let brackets = p.tax_brackets.get(status);
    let tax_a = eval_brackets(col_a, brackets).round_dollars();
    let tax_b = eval_brackets(col_b, brackets).round_dollars();
    (tax_before_sta - (tax_a + tax_b))
        .non_negative()
        .min(p.spouse_tax_adjustment.max_credit)
}

fn compute_std_deduction(ctx: &EvalContext, p: &Params) -> Money {
    if ctx.get_bool("us.f1040.itemizes") {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    let base = *p.standard_deduction.get(status);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
        base.min(earned_income_for_dependent(ctx)).round_dollars()
    } else {
        base
    }
}

/// Evaluates whether the return should forego Age Deduction and Section B ($800) exemptions in
/// favor of Low-Income Individuals Credit / 20% Refundable VA EIC (`Va. Code § 58.1-339.8(D)`).
fn evaluate_credit_election(ctx: &EvalContext, p: &Params) -> (bool, Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    let is_dependent = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
    if is_dependent {
        return (false, Money::ZERO, Money::ZERO);
    }

    let fagi = fed_agi(ctx).round_dollars();
    let add = ctx
        .get_money("va.adj.out_of_state_muni_interest")
        .non_negative()
        .round_dollars();
    let sub_ss = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    let sub_refund = ctx.get_money("us.sch1.l1").non_negative().round_dollars();
    let sub_treasury = (sum_us_treasury_interest(ctx)
        + ctx.sum_money("us.1099-oid.*.box8")
        + ctx
            .get_money("va.adj.us_gov_dividend_income")
            .non_negative())
    .round_dollars();

    let vagi_without_age_ded = (fagi + add) - (sub_ss + sub_refund + sub_treasury);

    let deps = dependent_count(ctx);
    let sec_a_count = 1 + i64::from(status == FilingStatus::Mfj) + deps;
    let sec_a_amt = Money::from_cents(p.exemptions.personal.cents().saturating_mul(sec_a_count));
    let std_ded = compute_std_deduction(ctx, p);
    let threshold = *p.filing_thresholds.get(status);
    let brackets = p.tax_brackets.get(status);

    // Candidate B: claim Line 23 credit (foregoing Line 4 Age Deduction and Section B exemptions).
    let guideline = p.low_income_and_eic.poverty_guideline(sec_a_count);
    let family_vagi = if status == FilingStatus::Mfs {
        vagi_without_age_ded + ctx.get_money("va.spouse_vagi").round_dollars()
    } else {
        vagi_without_age_ded
    };
    let lic_eligible = family_vagi <= guideline;
    let raw_lic = if lic_eligible {
        Money::from_cents(
            p.low_income_and_eic
                .low_income_credit_per_exemption
                .cents()
                .saturating_mul(sec_a_count),
        )
    } else {
        Money::ZERO
    };
    let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
    let raw_va_eic = if status == FilingStatus::Mfs {
        Money::ZERO
    } else {
        fed_eic.mul_rate_dollars(p.low_income_and_eic.refundable_eic_rate)
    };

    if raw_lic.is_zero() && raw_va_eic.is_zero() {
        return (false, Money::ZERO, Money::ZERO);
    }

    let (raw_tp_age, raw_sp_age) = compute_raw_age_deductions(ctx, p);
    let (raw_tp_b, raw_sp_b) = compute_raw_sec_b_counts(ctx, p);
    let raw_age_total = raw_tp_age + raw_sp_age;
    let raw_sec_b_amt = Money::from_cents(
        p.exemptions
            .age_65_plus
            .cents()
            .saturating_mul(raw_tp_b + raw_sp_b),
    );

    let ti_b = (vagi_without_age_ded - std_ded - sec_a_amt).non_negative();
    let l16_b = if vagi_without_age_ded < threshold {
        Money::ZERO
    } else {
        eval_brackets(ti_b, brackets).round_dollars()
    };
    let sta_b = compute_sta(ctx, p, vagi_without_age_ded, ti_b, l16_b, Money::ZERO, 0);
    let l18_b = (l16_b - sta_b).non_negative();

    let nonref_lic_b = raw_lic.min(l18_b);
    let credit_b = nonref_lic_b.max(raw_va_eic);

    if raw_age_total.is_zero() && raw_sec_b_amt.is_zero() {
        return (true, raw_lic, raw_va_eic);
    }

    // Compare net liability under Option A (Age Deduction + Sec B, $0 Line 23) vs Option B.
    let vagi_a = vagi_without_age_ded - raw_age_total;
    let ti_a = (vagi_a - std_ded - sec_a_amt - raw_sec_b_amt).non_negative();
    let l16_a = if vagi_a < threshold {
        Money::ZERO
    } else {
        eval_brackets(ti_a, brackets).round_dollars()
    };
    let sta_a = compute_sta(ctx, p, vagi_a, ti_a, l16_a, raw_sp_age, raw_sp_b);
    let l18_a = (l16_a - sta_a).non_negative();

    let net_a = l18_a;
    let net_b = l18_b - credit_b;
    if net_b < net_a {
        (true, raw_lic, raw_va_eic)
    } else {
        (false, Money::ZERO, Money::ZERO)
    }
}

fn register_va_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    node(
        g,
        "va.f760.filing_status",
        "Virginia Form 760 filing status",
        "1 (Single) for single/hoh/qss; 2 (Joint) for mfj; 3 (MFS) for mfs",
        C_F760,
        &["us.filing_status"],
        |ctx| Value::Enum(FilingStatus::from_ctx(ctx).va_code().to_string()),
    )?;

    money_node(
        g,
        "va.f760.l1",
        "Federal Adjusted Gross Income",
        "us.f1040.l11b if present, else us.f1040.l11a",
        C_F760,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| fed_agi(ctx).round_dollars(),
    )?;

    money_node(
        g,
        "va.sch_adj.l1",
        "Out-of-state municipal bond interest",
        "va.adj.out_of_state_muni_interest (default $0)",
        C_SCH_ADJ,
        &["va.adj.out_of_state_muni_interest"],
        |ctx| {
            ctx.get_money("va.adj.out_of_state_muni_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.sch_adj.l3",
        "Total Additions",
        "va.sch_adj.l1",
        C_SCH_ADJ,
        &["va.sch_adj.l1"],
        |ctx| ctx.get_money("va.sch_adj.l1"),
    )?;

    money_node(
        g,
        "va.f760.l2",
        "Additions from Schedule ADJ",
        "va.sch_adj.l3",
        C_F760,
        &["va.sch_adj.l3"],
        |ctx| ctx.get_money("va.sch_adj.l3"),
    )?;

    money_node(
        g,
        "va.f760.l3",
        "Line 1 plus Line 2",
        "va.f760.l1 + va.f760.l2",
        C_F760,
        &["va.f760.l1", "va.f760.l2"],
        |ctx| ctx.get_money("va.f760.l1") + ctx.get_money("va.f760.l2"),
    )?;

    let election_deps: &[&str] = &[
        "us.filing_status",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.taxpayer.is_blind",
        "us.spouse.is_blind",
        "us.f1040.l12d.taxpayer.blind",
        "us.f1040.l12d.spouse.blind",
        "va.taxpayer.is_blind",
        "va.spouse.is_blind",
        "us.f1040.itemizes",
        "us.f1040.ws.std_ded_dep.earned_income",
        "us.f1040.l1z",
        "us.f1040.l11b",
        "us.f1040.l11a",
        "us.f1040.l6b",
        "us.f1040.l7a",
        "us.f1040.l8",
        "us.f1040.l10",
        "us.f1040.l27a",
        "us.sch1.l1",
        "us.dependents.count",
        "va.dependents.count",
        "va.adj.out_of_state_muni_interest",
        "va.adj.us_gov_dividend_income",
        "va.spouse_vagi",
        "va.spouse_afagi",
        "us.1099-int.*.**",
        "us.1099-oid.*.**",
        "us.w2.*.**",
        "us.1099-div.*.**",
        "us.1099-r.*.**",
        "us.1099-nec.*.**",
        "us.1099-misc.*.**",
        "us.w2g.*.**",
    ];

    node(
        g,
        "va.internal.elect_low_income_credit",
        "Virginia § 58.1-339.8(D) credit election",
        "True when Line 23 Low-Income/VA EIC yields strictly lower net tax than Age Deduction + Section B exemptions",
        C_EIC,
        election_deps,
        move |ctx| Value::Bool(evaluate_credit_election(ctx, p).0),
    )?;

    money_node(
        g,
        "va.f760.l4",
        "Age Deduction",
        "Per eligible spouse born <= 1961-01-01 ($12,000 unconditional if <= 1939-01-01, else phased out over $50k/$75k AFAGI); $0 if Line 23 credit elected",
        C_AGE_DED,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "va.spouse_afagi",
            "va.internal.elect_low_income_credit",
        ],
        move |ctx| {
            if ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                let (tp, sp) = compute_raw_age_deductions(ctx, p);
                tp + sp
            }
        },
    )?;

    money_node(
        g,
        "va.f760.l5",
        "Social Security & Tier 1 RR benefits",
        "us.f1040.l6b",
        C_F760,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "va.f760.l6",
        "State income tax refund",
        "us.sch1.l1",
        C_F760,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "va.sch_adj.l4",
        "U.S. obligations interest/dividends",
        "sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + va.adj.us_gov_dividend_income",
        C_SCH_ADJ,
        &[
            "us.1099-int.*.**",
            "us.1099-oid.*.box8",
            "va.adj.us_gov_dividend_income",
        ],
        |ctx| {
            (sum_us_treasury_interest(ctx)
                + ctx.sum_money("us.1099-oid.*.box8")
                + ctx
                    .get_money("va.adj.us_gov_dividend_income")
                    .non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.sch_adj.l7",
        "Total Subtractions",
        "va.sch_adj.l4",
        C_SCH_ADJ,
        &["va.sch_adj.l4"],
        |ctx| ctx.get_money("va.sch_adj.l4"),
    )?;

    money_node(
        g,
        "va.f760.l7",
        "Subtractions from Schedule ADJ",
        "va.sch_adj.l7",
        C_F760,
        &["va.sch_adj.l7"],
        |ctx| ctx.get_money("va.sch_adj.l7"),
    )?;

    money_node(
        g,
        "va.f760.l8",
        "Total subtractions from FAGI",
        "va.f760.l4 + va.f760.l5 + va.f760.l6 + va.f760.l7",
        C_F760,
        &["va.f760.l4", "va.f760.l5", "va.f760.l6", "va.f760.l7"],
        |ctx| {
            ctx.get_money("va.f760.l4")
                + ctx.get_money("va.f760.l5")
                + ctx.get_money("va.f760.l6")
                + ctx.get_money("va.f760.l7")
        },
    )?;

    money_node(
        g,
        "va.f760.l9",
        "Virginia Adjusted Gross Income (VAGI)",
        "va.f760.l3 - va.f760.l8",
        C_F760,
        &["va.f760.l3", "va.f760.l8"],
        |ctx| ctx.get_money("va.f760.l3") - ctx.get_money("va.f760.l8"),
    )?;

    money_node(
        g,
        "va.f760.l10",
        "Virginia itemized deductions",
        "$0 in Tier 1 (federal itemizing triggers va.schedule_a Unsupported)",
        C_F760,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l11",
        "Virginia Standard Deduction",
        "$8,750 (FS 1/3) or $17,500 (FS 2); min(earned_income, $8,750) if dependent; $0 if itemizing",
        C_F760,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.f1040.ws.std_ded_dep.earned_income",
            "us.f1040.l1z",
        ],
        move |ctx| compute_std_deduction(ctx, p),
    )?;

    money_node(
        g,
        "va.f760.l12.sec_a",
        "Personal and dependent exemptions",
        "(1 + (1 if FS 2) + dependents) * $930",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.dependents.count",
            "va.dependents.count",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let count = 1 + i64::from(status == FilingStatus::Mfj) + dependent_count(ctx);
            Money::from_cents(p.exemptions.personal.cents().saturating_mul(count))
        },
    )?;

    money_node(
        g,
        "va.f760.l12.sec_b",
        "Age 65+ and blind exemptions",
        "(taxpayer_65_plus + spouse_65_plus + taxpayer_blind + spouse_blind) * $800; $0 if Line 23 credit elected",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.f1040.l12d.taxpayer.blind",
            "us.f1040.l12d.spouse.blind",
            "va.taxpayer.is_blind",
            "va.spouse.is_blind",
            "va.internal.elect_low_income_credit",
        ],
        move |ctx| {
            if ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                let (tp, sp) = compute_raw_sec_b_counts(ctx, p);
                Money::from_cents(p.exemptions.age_65_plus.cents().saturating_mul(tp + sp))
            }
        },
    )?;

    money_node(
        g,
        "va.f760.l12",
        "Total Exemptions",
        "va.f760.l12.sec_a + va.f760.l12.sec_b",
        C_EXEMPTIONS,
        &["va.f760.l12.sec_a", "va.f760.l12.sec_b"],
        |ctx| ctx.get_money("va.f760.l12.sec_a") + ctx.get_money("va.f760.l12.sec_b"),
    )?;

    money_node(
        g,
        "va.f760.l13",
        "Deductions from Schedule ADJ, Line 9",
        "$0 in Tier 1",
        C_F760,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l14",
        "Total deductions and exemptions",
        "va.f760.l10 + va.f760.l11 + va.f760.l12 + va.f760.l13",
        C_F760,
        &["va.f760.l10", "va.f760.l11", "va.f760.l12", "va.f760.l13"],
        |ctx| {
            ctx.get_money("va.f760.l10")
                + ctx.get_money("va.f760.l11")
                + ctx.get_money("va.f760.l12")
                + ctx.get_money("va.f760.l13")
        },
    )?;

    money_node(
        g,
        "va.f760.l15",
        "Virginia Taxable Income",
        "max(0, va.f760.l9 - va.f760.l14)",
        C_F760,
        &["va.f760.l9", "va.f760.l14"],
        |ctx| (ctx.get_money("va.f760.l9") - ctx.get_money("va.f760.l14")).non_negative(),
    )?;

    money_node(
        g,
        "va.f760.l16",
        "Amount of Tax",
        "If VAGI < filing threshold ($11,950/$23,900): $0; else eval_brackets(l15, [2%/3%/5%/5.75%]).round_dollars()",
        C_TAX,
        &["us.filing_status", "va.f760.l9", "va.f760.l15"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let vagi = ctx.get_money("va.f760.l9");
            if vagi < *p.filing_thresholds.get(status) {
                return Money::ZERO;
            }
            let ti = ctx.get_money("va.f760.l15");
            eval_brackets(ti, p.tax_brackets.get(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l17",
        "Spouse Tax Adjustment (STA)",
        "FS 2 only when l15 > $3,000 and both spouses have positive separate taxable income (max $259)",
        C_STA,
        &[
            "us.filing_status",
            "va.f760.l9",
            "va.f760.l15",
            "va.f760.l16",
            "va.internal.elect_low_income_credit",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.f1040.l12d.taxpayer.blind",
            "us.f1040.l12d.spouse.blind",
            "va.taxpayer.is_blind",
            "va.spouse.is_blind",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "us.f1040.l7a",
            "us.f1040.l8",
            "us.f1040.l10",
            "us.sch1.l1",
            "va.spouse_vagi",
            "va.spouse_afagi",
            "us.w2.*.**",
            "us.1099-int.*.**",
            "us.1099-div.*.**",
            "us.1099-oid.*.**",
            "us.1099-r.*.**",
            "us.1099-nec.*.**",
            "us.1099-misc.*.**",
            "us.w2g.*.**",
        ],
        move |ctx| {
            let sp_age_ded = if ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                compute_raw_age_deductions(ctx, p).1
            };
            let sp_sec_b = if ctx.get_bool("va.internal.elect_low_income_credit") {
                0
            } else {
                compute_raw_sec_b_counts(ctx, p).1
            };
            compute_sta(
                ctx,
                p,
                ctx.get_money("va.f760.l9"),
                ctx.get_money("va.f760.l15"),
                ctx.get_money("va.f760.l16"),
                sp_age_ded,
                sp_sec_b,
            )
        },
    )?;

    money_node(
        g,
        "va.f760.l18",
        "Net Amount of Tax",
        "max(0, va.f760.l16 - va.f760.l17)",
        C_F760,
        &["va.f760.l16", "va.f760.l17"],
        |ctx| (ctx.get_money("va.f760.l16") - ctx.get_money("va.f760.l17")).non_negative(),
    )?;

    money_node(
        g,
        "va.sch_adj.l13",
        "Nonrefundable Low-Income Individuals Credit",
        "$300 * Section A exemptions if family VAGI <= HHS poverty guideline and elected under § 58.1-339.8(D)",
        C_EIC,
        election_deps,
        move |ctx| evaluate_credit_election(ctx, p).1,
    )?;

    money_node(
        g,
        "va.sch_adj.l16b",
        "Refundable Virginia Earned Income Credit",
        "20% of federal EIC (us.f1040.l27a), rounded to whole dollars, if elected under § 58.1-339.8(D)",
        C_EIC,
        election_deps,
        move |ctx| evaluate_credit_election(ctx, p).2,
    )?;

    money_node(
        g,
        "va.sch_adj.l17",
        "Low-Income / VA EIC Credit elected",
        "Larger net benefit of min(va.sch_adj.l13, va.f760.l18) or va.sch_adj.l16b",
        C_EIC,
        &[
            "va.internal.elect_low_income_credit",
            "va.sch_adj.l13",
            "va.sch_adj.l16b",
            "va.f760.l18",
        ],
        |ctx| {
            if !ctx.get_bool("va.internal.elect_low_income_credit") {
                return Money::ZERO;
            }
            let lic = ctx
                .get_money("va.sch_adj.l13")
                .min(ctx.get_money("va.f760.l18"));
            let eic = ctx.get_money("va.sch_adj.l16b");
            lic.max(eic)
        },
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    wh_deps.extend([
        "us.filing_status",
        "us.w2.*.owner",
        "us.w2g.*.owner",
        "us.1099-r.*.owner",
        "us.1099-int.*.owner",
        "us.1099-div.*.owner",
        "us.1099-misc.*.owner",
        "us.1099-nec.*.owner",
        "us.1099-oid.*.owner",
        "us.1099-k.*.owner",
    ]);

    money_node(
        g,
        "va.f760.l19a",
        "Your Virginia withholding",
        "Virginia state withholding from W-2 Box 17 + 1099/W-2G attributed to taxpayer",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            sum_va_withholding_for_owner(ctx, status, false).round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l19b",
        "Spouse's Virginia withholding",
        "Virginia state withholding from W-2 Box 17 + 1099/W-2G attributed to spouse (FS 2 only)",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            sum_va_withholding_for_owner(ctx, status, true).round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l20",
        "Estimated tax payments",
        "va.estimated_payments",
        C_PAYMENTS,
        &["va.estimated_payments"],
        |ctx| {
            ctx.get_money("va.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l21",
        "2024 overpayment credited to 2025",
        "$0 in Tier 1 (combined in va.estimated_payments)",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l22",
        "Extension payments (Form 760IP)",
        "$0 in Tier 1 (combined in va.estimated_payments)",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l23",
        "Credit for Low-Income or VA EIC",
        "va.sch_adj.l17",
        C_PAYMENTS,
        &["va.sch_adj.l17"],
        |ctx| ctx.get_money("va.sch_adj.l17"),
    )?;

    money_node(
        g,
        "va.f760.l24",
        "Credit for Tax Paid to Another State",
        "$0 in Tier 1 (va.other_state_credit_claimed emits Unsupported va.schedule_osc)",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l25",
        "Credits from Schedule CR",
        "$0 in Tier 1 (va.schedule_cr_claimed emits Unsupported va.schedule_cr)",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l26",
        "Total Payments and Credits",
        "l19a + l19b + l20 + l21 + l22 + l23 + l24 + l25",
        C_PAYMENTS,
        &[
            "va.f760.l19a",
            "va.f760.l19b",
            "va.f760.l20",
            "va.f760.l21",
            "va.f760.l22",
            "va.f760.l23",
            "va.f760.l24",
            "va.f760.l25",
        ],
        |ctx| {
            ctx.get_money("va.f760.l19a")
                + ctx.get_money("va.f760.l19b")
                + ctx.get_money("va.f760.l20")
                + ctx.get_money("va.f760.l21")
                + ctx.get_money("va.f760.l22")
                + ctx.get_money("va.f760.l23")
                + ctx.get_money("va.f760.l24")
                + ctx.get_money("va.f760.l25")
        },
    )?;

    money_node(
        g,
        "va.f760.l27",
        "Tax You Owe",
        "max(0, va.f760.l18 - va.f760.l26)",
        C_PAYMENTS,
        &["va.f760.l18", "va.f760.l26"],
        |ctx| (ctx.get_money("va.f760.l18") - ctx.get_money("va.f760.l26")).non_negative(),
    )?;

    money_node(
        g,
        "va.f760.l28",
        "Tax Overpayment",
        "max(0, va.f760.l26 - va.f760.l18)",
        C_PAYMENTS,
        &["va.f760.l26", "va.f760.l18"],
        |ctx| (ctx.get_money("va.f760.l26") - ctx.get_money("va.f760.l18")).non_negative(),
    )?;

    money_node(
        g,
        "va.f760.l34",
        "Additions to tax, use tax, and voluntary contributions",
        "$0 in Tier 1",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "va.f760.l35",
        "Amount You Owe",
        "max(0, va.f760.l18 + va.f760.l34 - va.f760.l26)",
        C_PAYMENTS,
        &["va.f760.l18", "va.f760.l34", "va.f760.l26"],
        |ctx| {
            (ctx.get_money("va.f760.l18") + ctx.get_money("va.f760.l34")
                - ctx.get_money("va.f760.l26"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "va.f760.l36",
        "Your Refund",
        "max(0, va.f760.l26 - va.f760.l18 - va.f760.l34)",
        C_PAYMENTS,
        &["va.f760.l26", "va.f760.l18", "va.f760.l34"],
        |ctx| {
            (ctx.get_money("va.f760.l26")
                - ctx.get_money("va.f760.l18")
                - ctx.get_money("va.f760.l34"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "va.summary.agi",
        "Virginia Adjusted Gross Income (summary)",
        "va.f760.l9",
        C_F760,
        &["va.f760.l9"],
        |ctx| ctx.get_money("va.f760.l9"),
    )?;

    money_node(
        g,
        "va.summary.total_tax",
        "Virginia net tax (summary)",
        "va.f760.l18",
        C_F760,
        &["va.f760.l18"],
        |ctx| ctx.get_money("va.f760.l18"),
    )?;

    money_node(
        g,
        "va.summary.refund_or_owed",
        "Virginia refund (+) or owed (-)",
        "va.f760.l26 - va.f760.l18 - va.f760.l34",
        C_PAYMENTS,
        &["va.f760.l26", "va.f760.l18", "va.f760.l34"],
        |ctx| {
            ctx.get_money("va.f760.l26")
                - ctx.get_money("va.f760.l18")
                - ctx.get_money("va.f760.l34")
        },
    )?;

    node(
        g,
        "va.scope",
        "Virginia Tier 1 scope boundary check",
        "Emits Unsupported for Form 760PY, Form 763, Schedule OSC, Schedule A, Schedule CR, ambiguous tax-exempt interest, MFS age deduction without spouse AFAGI, ambiguous joint STA, or va.unsupported.*",
        C_SCOPE,
        &[
            "va.residency",
            "va.other_state_credit_claimed",
            "va.schedule_cr_claimed",
            "us.f1040.itemizes",
            "us.1099-int.*.box8",
            "va.adj.out_of_state_muni_interest",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "va.spouse_afagi",
            "va.spouse_vagi",
            "va.f760.l9",
            "va.f760.l15",
            "va.internal.elect_low_income_credit",
            "us.f1040.l7a",
            "us.f1040.l8",
            "us.f1040.l10",
            "us.sch1.l1",
            "us.w2.*.**",
            "us.1099-int.*.**",
            "us.1099-div.*.**",
            "us.1099-oid.*.**",
            "us.1099-r.*.**",
            "us.1099-nec.*.**",
            "us.1099-misc.*.**",
            "us.w2g.*.**",
            "va.unsupported.*",
        ],
        move |ctx| {
            let res = ctx.get_str("va.residency");
            match res {
                None | Some("" | "full_year_resident") => {}
                Some("nonresident") => {
                    ctx.emit_unsupported(
                        "Virginia nonresident return (Form 763) is outside Tier 1 full-year resident scope",
                        vec!["va.form763".into()],
                        Some("va-tax.f763.2025".into()),
                    );
                }
                Some(other) => {
                    ctx.emit_unsupported(
                        format!(
                            "Virginia residency {other:?} requires Form 760PY and is outside Tier 1 full-year resident scope"
                        ),
                        vec!["va.form760py".into()],
                        Some("va-tax.f760py.2025".into()),
                    );
                }
            }

            if ctx.get_bool("va.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "Virginia Credit for Tax Paid to Another State (Schedule OSC) is outside Tier 1 scope",
                    vec!["va.schedule_osc".into()],
                    Some("va-tax.sch_osc.2025".into()),
                );
            }

            if ctx.get_bool("us.f1040.itemizes") {
                ctx.emit_unsupported(
                    "Virginia Schedule A itemized deductions (required under federal tie-in) are outside Tier 1 scope",
                    vec!["va.schedule_a".into()],
                    Some("va-tax.sch_a.2025; va-tax.i_sch_a.2025 p.1".into()),
                );
            }

            if ctx.get_bool("va.schedule_cr_claimed") {
                ctx.emit_unsupported(
                    "Virginia Schedule CR credits (Form 760 Line 25) are outside Tier 1 scope",
                    vec!["va.schedule_cr".into()],
                    Some("va-tax.sch_cr.2025; va-tax.i_sch_cr.2025".into()),
                );
            }

            if ctx.sum_money("us.1099-int.*.box8") > Money::ZERO
                && ctx.get("va.adj.out_of_state_muni_interest").is_absent()
            {
                ctx.emit_unsupported(
                    "1099-INT Box 8 tax-exempt interest requires va.adj.out_of_state_muni_interest classification",
                    vec!["va.out_of_state_muni_interest".into()],
                    Some(C_SCH_ADJ.into()),
                );
            }

            let status = FilingStatus::from_ctx(ctx);
            let is_full_year = matches!(res, None | Some("" | "full_year_resident"));
            if is_full_year
                && status == FilingStatus::Mfs
                && matches!(
                    classify_age_deduction(ctx.get_date("us.taxpayer.dob"), &p.age_deduction),
                    AgeDedKind::IncomeBased
                )
                && ctx.get("va.spouse_afagi").is_absent()
            {
                ctx.emit_unsupported(
                    "Virginia MFS income-based Age 65+ Deduction requires va.spouse_afagi",
                    vec!["va.age_deduction_mfs".into()],
                    Some(C_AGE_DED.into()),
                );
            }

            if is_full_year
                && status == FilingStatus::Mfj
                && ctx.get_money("va.f760.l15")
                    > p.spouse_tax_adjustment.min_combined_taxable_income
                && ctx.get("va.spouse_vagi").is_absent()
            {
                let sp_age_ded = if ctx.get_bool("va.internal.elect_low_income_credit") {
                    Money::ZERO
                } else {
                    compute_raw_age_deductions(ctx, p).1
                };
                if derive_mfj_spouse_vagi(ctx, ctx.get_money("va.f760.l9"), sp_age_ded).1 {
                    ctx.emit_unsupported(
                        "MFJ Spouse Tax Adjustment with joint or unattributed non-wage income requires va.spouse_vagi",
                        vec!["va.spouse_vagi_ambiguous".into()],
                        Some(C_STA.into()),
                    );
                }
            }

            for (key, _) in ctx.query("va.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported Virginia Tier 1 scope"),
                    vec![key.to_string()],
                    Some(C_SCOPE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    // Derived PDF boxes & checkboxes for Form 760.
    node(
        g,
        "va.f760.l0.filing_status",
        "Form 760 filing status code",
        "va.f760.filing_status (1, 2, or 3)",
        C_F760,
        &["va.f760.filing_status"],
        |ctx| ctx.get("va.f760.filing_status").clone(),
    )?;
    node(
        g,
        "va.f760.l0.hoh",
        "Federal Head of household checkbox",
        "us.filing_status == hoh",
        C_F760,
        &["us.filing_status"],
        |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == FilingStatus::Hoh),
    )?;
    node(
        g,
        "va.f760.l12.sec_a.spouse",
        "Spouse exemption indicator (Filing Status 2)",
        "\"1\" if Filing Status 2 (MFJ), else empty",
        C_EXEMPTIONS,
        &["us.filing_status"],
        |ctx| {
            Value::Text(if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                "1".to_string()
            } else {
                String::new()
            })
        },
    )?;
    node(
        g,
        "va.f760.l12.sec_a.dependents",
        "Section A dependent exemption count",
        "dependent_count",
        C_EXEMPTIONS,
        &["va.dependents.count", "us.dependents.count"],
        |ctx| Value::Integer(dependent_count(ctx)),
    )?;
    node(
        g,
        "va.f760.l12.sec_a.count",
        "Section A total exemption count",
        "1 + spouse + dependents",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "va.dependents.count",
            "us.dependents.count",
        ],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            Value::Integer(1 + i64::from(status == FilingStatus::Mfj) + dependent_count(ctx))
        },
    )?;

    let cutoff: Date = p
        .exemptions
        .age_65_born_on_or_before
        .parse()
        .expect("valid age_65 cutoff");
    node(
        g,
        "va.f760.l12.sec_b.you_65",
        "Taxpayer age 65 or over box",
        "1 if born on or before cutoff and not electing Line 23 credit",
        C_EXEMPTIONS,
        &["us.taxpayer.dob", "va.internal.elect_low_income_credit"],
        move |ctx| {
            let active = !ctx.get_bool("va.internal.elect_low_income_credit")
                && is_born_on_or_before(ctx, "us.taxpayer.dob", cutoff);
            Value::Text(if active { "1".into() } else { String::new() })
        },
    )?;
    node(
        g,
        "va.f760.l12.sec_b.spouse_65",
        "Spouse age 65 or over box",
        "1 if MFJ, born on or before cutoff, and not electing Line 23 credit",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "va.internal.elect_low_income_credit",
        ],
        move |ctx| {
            let active = !ctx.get_bool("va.internal.elect_low_income_credit")
                && FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                && is_born_on_or_before(ctx, "us.spouse.dob", cutoff);
            Value::Text(if active { "1".into() } else { String::new() })
        },
    )?;
    node(
        g,
        "va.f760.l12.sec_b.you_blind",
        "Taxpayer blind box",
        "1 if blind and not electing Line 23 credit",
        C_EXEMPTIONS,
        &[
            "va.taxpayer.is_blind",
            "us.f1040.l12d.taxpayer.blind",
            "us.taxpayer.is_blind",
            "va.internal.elect_low_income_credit",
        ],
        |ctx| {
            let active =
                !ctx.get_bool("va.internal.elect_low_income_credit") && is_blind(ctx, "taxpayer");
            Value::Text(if active { "1".into() } else { String::new() })
        },
    )?;
    node(
        g,
        "va.f760.l12.sec_b.spouse_blind",
        "Spouse blind box",
        "1 if MFJ, blind, and not electing Line 23 credit",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "va.spouse.is_blind",
            "us.f1040.l12d.spouse.blind",
            "us.spouse.is_blind",
            "va.internal.elect_low_income_credit",
        ],
        |ctx| {
            let active = !ctx.get_bool("va.internal.elect_low_income_credit")
                && FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                && is_blind(ctx, "spouse");
            Value::Text(if active { "1".into() } else { String::new() })
        },
    )?;
    node(
        g,
        "va.f760.l12.sec_b.count",
        "Section B total exemption count",
        "Count of age 65+ and blind exemptions",
        C_EXEMPTIONS,
        &[
            "va.internal.elect_low_income_credit",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "va.taxpayer.is_blind",
            "us.f1040.l12d.taxpayer.blind",
            "us.taxpayer.is_blind",
            "va.spouse.is_blind",
            "us.f1040.l12d.spouse.blind",
            "us.spouse.is_blind",
        ],
        move |ctx| {
            if ctx.get_bool("va.internal.elect_low_income_credit") {
                Value::Integer(0)
            } else {
                let (tp, sp) = compute_raw_sec_b_counts(ctx, p);
                Value::Integer(tp + sp)
            }
        },
    )?;
    money_node(
        g,
        "va.f760.l4.taxpayer",
        "Taxpayer Age Deduction",
        "Taxpayer portion of Form 760 Line 4 Age Deduction",
        C_AGE_DED,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "va.spouse_afagi",
            "va.internal.elect_low_income_credit",
        ],
        move |ctx| {
            if ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                compute_raw_age_deductions(ctx, p).0
            }
        },
    )?;
    money_node(
        g,
        "va.f760.l4.spouse",
        "Spouse Age Deduction",
        "Spouse portion of Form 760 Line 4 Age Deduction",
        C_AGE_DED,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "va.spouse_afagi",
            "va.internal.elect_low_income_credit",
        ],
        move |ctx| {
            if ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                compute_raw_age_deductions(ctx, p).1
            }
        },
    )?;
    Ok(())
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
        m.register_rules(&mut graph).expect("va register_rules");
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
        assert_eq!(p.regime.regime, "progressive");
        assert!(p.regime.filing_required);
        assert_eq!(
            *p.standard_deduction.get(FilingStatus::Single),
            Money::from_dollars(8_750)
        );
        assert_eq!(
            *p.standard_deduction.get(FilingStatus::Mfj),
            Money::from_dollars(17_500)
        );
        assert_eq!(p.exemptions.personal, Money::from_dollars(930));
        assert_eq!(p.exemptions.age_65_plus, Money::from_dollars(800));
        assert_eq!(p.spouse_tax_adjustment.max_credit, Money::from_dollars(259));
        assert_eq!(
            p.low_income_and_eic.refundable_eic_rate,
            Rate::percent("20").unwrap()
        );

        let bad = PARAMS_TOML.replace("max_credit", "bad_field");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn i760_tax_rate_schedule_worked_example_90000() {
        let p = Params::load();
        let tax = eval_brackets(
            Money::from_dollars(90_000),
            p.tax_brackets.get(FilingStatus::Single),
        )
        .round_dollars();
        assert_eq!(tax, Money::from_dollars(4_918));
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_sta() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-mfj-dependents-sta.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-senior-ss-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_760py_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-part-year-760py-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["va.form760py".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn age_deduction_phaseout_and_eic_mutual_exclusion() {
        // Born 1938-12-31 -> unconditional $12,000 even at high AFAGI
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1938, 12, 31)));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(100_000)));
        assert_eq!(
            g.get_value("va.f760.l4").as_money(),
            Some(Money::from_dollars(12_000))
        );

        // Born 1955-06-01 -> income-based $12,000 reduced over $50,000 AFAGI -> $7,000 at $55,000
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1955, 6, 1)));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(55_000)));
        assert_eq!(
            g.get_value("va.f760.l4").as_money(),
            Some(Money::from_dollars(7_000))
        );

        // Senior eligible for both Age Deduction/Sec B and 20% VA EIC elects Line 23 when net tax is lower
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(14_000)));
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(600)));
        assert_eq!(g.get_value("va.f760.l4").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("va.f760.l12.sec_b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("va.f760.l23").as_money(),
            Some(Money::from_dollars(120))
        );
    }

    #[test]
    fn filing_threshold_and_boundaries() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(11_500)));
        assert_eq!(g.get_value("va.f760.l16").as_money(), Some(Money::ZERO));

        g.set_value("us.f1040.itemizes", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.contains(&"va.schedule_a".to_string())
        }));
    }

    #[test]
    fn fixture_schedule_osc_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/va/va-schedule-osc-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["va.schedule_osc".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }
}
