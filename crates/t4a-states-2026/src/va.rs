//! Virginia TY2026 personal income tax module (`va` — Form 760, Schedule ADJ, Schedule A,
//! Form 760PY, Form 763 & Schedule OSC).
//!
//! Implements Tier 1 full-year resident core and Tier 2 Schedule A, Form 760PY (part-year),
//! Form 763 (nonresident), and Schedule OSC (other-state tax credit / reverse credit) for
//! Virginia (`StateTaxRegime::Progressive`: 2% / 3% / 5% / 5.75% brackets) per
//! `research/specs/2026/va/resident.md`, `research/specs/2026/va/phase2.md`, and `params/va.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS,
    STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, eval_brackets,
    eval_proportional_ostc, eval_reverse_ostc, is_va_reverse_credit_state, is_wage_reciprocal,
    medical_deduction, prorate_by_days, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim Virginia TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/va.toml");

const C_F760: &str =
    "va-tax.f760.2026; va-tax.i760.2026; va-tax.f760es.2026; va-tax.leg-summary.2026";
const C_SCH_ADJ: &str = "va-leg.vacode-58-1-322-02.2026; va-tax.sch_adj.2026; va-tax.i760.2026";
const C_TAX: &str = "va-tax.f760es.2026 p.1; va-leg.vacode-58-1-320.2026 (Va. Code § 58.1-320)";
const C_EXEMPTIONS: &str =
    "va-tax.f760es.2026 p.3; va-leg.vacode-58-1-322-03.2026 (Va. Code § 58.1-322.03(2))";
const C_AGE_DED: &str =
    "va-leg.vacode-58-1-322-03.2026 (Va. Code § 58.1-322.03(5)); va-tax.i760.2026";
const C_STA: &str = "va-tax.f760es.2026 p.2; va-tax.i760.2026";
const C_EIC: &str = "va-tax.i760.2026 PDF p.32 (2026 Poverty Guidelines); va-tax.sch_adj.2026; va-tax.leg-summary.2026 p.9; va-leg.vacode-58-1-339-8.2026 (Va. Code § 58.1-339.8)";
const C_PAYMENTS: &str = "va-tax.f760.2026; va-tax.i760.2026; va-tax.f760es.2026";
const C_SCH_A: &str =
    "va-tax.sch_a.2025; va-tax.i_sch_a.2025 pp.1-2; va-tax.leg-summary.2026 p.8 baseline";
const C_F760PY: &str = "va-tax.f760py.2026; va-tax.i760py.2026";
const C_F763: &str = "va-tax.f763.2026; va-tax.i763.2026";
const C_SCH_OSC: &str =
    "va-tax.sch_osc.2026; va-tax.i760.2026; va-tax.i760py.2026; va-tax.i763.2026";
const C_SCOPE: &str = "va-tax.f760.2026; va-tax.i760.2026; va-tax.leg-summary.2026; va-tax.deductions.2026; va-tax.f760py.2026/f763.2026/sch_osc.2026";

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleAParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "t4a_states_common::deserialize_percent_rate")]
    pub medical_floor_rate: Rate,
    pub pease_floor_single: Money,
    pub pease_floor_mfj: Money,
    pub pease_floor_mfs: Money,
    pub pease_floor_hoh: Money,
    pub pease_floor_qss: Money,
}

impl ScheduleAParams {
    fn pease_floor(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.pease_floor_single,
            FilingStatus::Mfj => self.pease_floor_mfj,
            FilingStatus::Mfs => self.pease_floor_mfs,
            FilingStatus::Hoh => self.pease_floor_hoh,
            FilingStatus::Qss => self.pease_floor_qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportionmentParams {
    pub source: String,
    pub note: String,
    pub ratio_decimal_places: u32,
    pub days_in_year: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OstcParams {
    pub source: String,
    pub note: String,
    pub ratio_decimal_places: u32,
}

/// Verified TY2026 Virginia tax parameters from `params/va.toml`.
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
    pub schedule_a: ScheduleAParams,
    pub apportionment: ApportionmentParams,
    pub ostc: OstcParams,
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

/// Virginia TY2026 [`StateModule`] (Form 760, Schedule ADJ, Schedule A, Form 760PY, Form 763 & Schedule OSC).
#[derive(Debug, Clone, Copy, Default)]
pub struct Virginia2026;

impl StateModule for Virginia2026 {
    fn state_code(&self) -> &str {
        "va"
    }

    fn display_name(&self) -> &str {
        "Virginia"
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
            StateFormMeta::new("va.scha", "Virginia Schedule A — Itemized Deductions"),
            StateFormMeta::new(
                "va.f760py",
                "Form 760PY — Part-Year Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "va.f763",
                "Form 763 — Nonresident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "va.schosc",
                "Schedule OSC — Credit for Tax Paid to Another State",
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // TY2026 paper PDF export is disabled pending 2026 AcroForm field-map verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // Mailing addresses verified against va-tax.i760.2026 PDF p.43.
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
                "TY2026 paper Form 760 PDF export is disabled pending 2026 AcroForm field-map verification.".into(),
                "Enclose copies of Form(s) W-2, W-2G, 1099, and VK-1 showing Virginia income tax withheld.".into(),
                "Mailing addresses verified against 2026 Form 760 Instructions p.43 (va-tax.i760.2026).".into(),
            ],
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_va_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "va", "Virginia", C_F760, false);
        register_tier2_ostc_interview(registry, "va", "Virginia", C_SCH_OSC);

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
                "Required when married filing separately and age 65+ (born 1939-01-02 through 1962-01-01) to compute combined AFAGI phaseout.",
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
            (
                "va.nr.domicile_state",
                QuestionKind::Text,
                "Nonresident domicile state",
                "Two-letter USPS postal code of domicile state for Form 763 (DC, KY, MD, PA, WV trigger wage reciprocity; AZ, CA, DC, OR enable reverse Schedule OSC credit).",
                C_F763,
            ),
            (
                "va.nr.va_source_income",
                QuestionKind::Money,
                "Virginia-source total income (Form 763 override)",
                "Override for Form 763 Allocation Table Line 14 Virginia-source income; defaults to Virginia W-2 Box 16 wages ($0 for reciprocal domicile states).",
                C_F763,
            ),
            (
                "va.py.days_in_va",
                QuestionKind::Count,
                "Days resided in Virginia during 2026 (Form 760PY)",
                "Number of days residing in Virginia during 2026 (1..=365; defaults to 365 when omitted).",
                C_F760PY,
            ),
            (
                "va.py.va_period_fagi",
                QuestionKind::Money,
                "Virginia-period Federal Adjusted Gross Income (Form 760PY override)",
                "Override for FAGI attributable to the period of Virginia residence; defaults to VA W-2 wages when non-VA W-2s exist, else full FAGI.",
                C_F760PY,
            ),
            (
                "va.py.va_resident_itemized",
                QuestionKind::Money,
                "Itemized deductions paid while a Virginia resident (Form 760PY override)",
                "Optional override for Virginia Schedule A itemized expenses paid during the period of Virginia residence.",
                C_F760PY,
            ),
            (
                "va.ostc.other_state_taxable_income",
                QuestionKind::Money,
                "Other state total qualifying taxable income (Form 763 reverse credit)",
                "Denominator for Form 763 reverse Schedule OSC credit (defaults to va.ostc.qualifying_income when omitted).",
                C_SCH_OSC,
            ),
            (
                "va.ostc.non_wage_income",
                QuestionKind::Bool,
                "Other-state income in reciprocal state is non-wage",
                "True when income taxed by a reciprocal state (KY, MD, PA, WV) is non-wage income eligible for Virginia Schedule OSC credit.",
                C_SCH_OSC,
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

/// Builds the Virginia TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Virginia2026)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYearResident,
    PartYearResident,
    Nonresident,
    Unrecognized,
}

fn residency(ctx: &EvalContext) -> Residency {
    match ctx.get_str("va.residency") {
        None | Some("" | "full_year_resident") => Residency::FullYearResident,
        Some("part_year_resident") => Residency::PartYearResident,
        Some("nonresident") => Residency::Nonresident,
        Some(_) => Residency::Unrecognized,
    }
}

const PY_FAGI_DEPS: &[&str] = &[
    "us.f1040.l11b",
    "us.f1040.l11a",
    "va.py.va_period_fagi",
    "us.w2.*.box15",
    "us.w2.*.box16",
];

fn compute_va_period_fagi(ctx: &EvalContext) -> Money {
    let fagi = fed_agi(ctx).round_dollars();
    if !ctx.get("va.py.va_period_fagi").is_absent() {
        return ctx
            .get_money("va.py.va_period_fagi")
            .non_negative()
            .round_dollars();
    }
    let has_non_va_w2 = ctx.query("us.w2.*.box15").iter().any(|(_, v)| {
        v.as_str()
            .is_some_and(|st| !st.trim().is_empty() && !st.trim().eq_ignore_ascii_case("VA"))
    });
    if has_non_va_w2 {
        sum_state_w2_wages(ctx, "VA").non_negative().round_dollars()
    } else {
        fagi
    }
}

fn py_days_in_va(ctx: &EvalContext, days_in_year: u32) -> u32 {
    if ctx.get("va.py.days_in_va").is_absent() {
        days_in_year
    } else {
        ctx.get_integer("va.py.days_in_va")
            .clamp(0, i64::from(days_in_year)) as u32
    }
}

fn compute_nr_va_source_income(ctx: &EvalContext) -> Money {
    if !ctx.get("va.nr.va_source_income").is_absent() {
        return ctx
            .get_money("va.nr.va_source_income")
            .non_negative()
            .round_dollars();
    }
    let domicile = ctx.get_str("va.nr.domicile_state").unwrap_or("");
    if is_wage_reciprocal("va", domicile) {
        Money::ZERO
    } else {
        sum_state_w2_wages(ctx, "VA").non_negative().round_dollars()
    }
}

struct SchOscResult {
    ratio: Rate,
    limit: Money,
    credit: Money,
    error: Option<(&'static str, &'static str)>,
}

fn compute_sch_osc(ctx: &EvalContext, p: &Params) -> SchOscResult {
    if !ctx.get_bool("va.other_state_credit_claimed") {
        return SchOscResult {
            ratio: Rate::ZERO,
            limit: Money::ZERO,
            credit: Money::ZERO,
            error: None,
        };
    }

    let other_state = ctx
        .get_str("va.ostc.other_state")
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let qual = ctx
        .get_money("va.ostc.qualifying_income")
        .non_negative()
        .round_dollars();
    let other_tax = ctx
        .get_money("va.ostc.tax_paid")
        .non_negative()
        .round_dollars();
    let va_tax = ctx.get_money("va.f760.l18").non_negative();
    let cfg = OstcRatioConfig {
        decimal_places: p.ostc.ratio_decimal_places,
        round_credit_to_dollars: true,
    };

    if other_state.is_empty() || other_state == "VA" {
        return SchOscResult {
            ratio: Rate::ZERO,
            limit: Money::ZERO,
            credit: Money::ZERO,
            error: Some((
                "Schedule OSC requires a valid non-Virginia other_state postal code",
                "va.schosc.invalid_other_state",
            )),
        };
    }

    let res = residency(ctx);
    if res == Residency::Nonresident {
        if !is_va_reverse_credit_state(&other_state) {
            return SchOscResult {
                ratio: Rate::ZERO,
                limit: Money::ZERO,
                credit: Money::ZERO,
                error: Some((
                    "Virginia Form 763 nonresident reverse credit on Schedule OSC is allowed only for AZ, CA, DC, and OR residents",
                    "va.schosc.nonresident_state_ineligible",
                )),
            };
        }
        let va_taxable = ctx.get_money("va.f763.l17").non_negative();
        let other_taxable = if !ctx.get("va.ostc.other_state_taxable_income").is_absent() {
            ctx.get_money("va.ostc.other_state_taxable_income")
                .non_negative()
                .round_dollars()
        } else {
            qual
        };
        let osc = eval_reverse_ostc(va_taxable, other_taxable, va_tax, other_tax, cfg);
        return SchOscResult {
            ratio: osc.ratio,
            limit: osc.home_tax_limit,
            credit: osc.credit,
            error: None,
        };
    }

    // Full-year or part-year resident standard proportional credit
    if is_va_reverse_credit_state(&other_state) {
        return SchOscResult {
            ratio: Rate::ZERO,
            limit: Money::ZERO,
            credit: Money::ZERO,
            error: Some((
                "Virginia residents cannot claim Schedule OSC credit for AZ, CA, DC, or OR (claim nonresident reverse credit on the other state's return, or DC wage reciprocity)",
                "va.schosc.reverse_credit_state_disallowed",
            )),
        };
    }

    if is_wage_reciprocal("va", &other_state) && !ctx.get_bool("va.ostc.non_wage_income") {
        return SchOscResult {
            ratio: Rate::ZERO,
            limit: Money::ZERO,
            credit: Money::ZERO,
            error: Some((
                "Virginia residents cannot claim Schedule OSC credit on wages earned in reciprocal states (KY, MD, PA, WV) unless non_wage_income is true",
                "va.schosc.reciprocal_wage_disallowed",
            )),
        };
    }

    let va_taxable = ctx.get_money("va.f760.l15").non_negative();
    let mut osc = eval_proportional_ostc(qual, va_taxable, va_tax, other_tax, cfg);
    // va-tax.i760.2025 p. 33: if result is positive and less than 0.001, use 0.001.
    if qual > Money::ZERO
        && va_taxable > Money::ZERO
        && va_tax > Money::ZERO
        && other_tax > Money::ZERO
        && osc.ratio == Rate::ZERO
    {
        let min_ratio = Rate::new(1, 10i128.pow(p.ostc.ratio_decimal_places));
        let limit = prorate_by_ratio(va_tax, min_ratio, true);
        let credit = other_tax.min(limit).min(va_tax).non_negative();
        osc.ratio = min_ratio;
        osc.home_tax_limit = limit;
        osc.credit = credit;
    }

    SchOscResult {
        ratio: osc.ratio,
        limit: osc.home_tax_limit,
        credit: osc.credit,
        error: None,
    }
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("va.dependents.count").is_absent() {
        ctx.get_integer("va.dependents.count").max(0)
    } else if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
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

fn compute_vagi_without_age_ded(ctx: &EvalContext) -> Money {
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
    (fagi + add) - (sub_ss + sub_refund + sub_treasury)
}

/// Evaluates whether the return should forego Age Deduction and Section B ($800) exemptions in
/// favor of Low-Income Individuals Credit / 20% Refundable VA EIC (`Va. Code § 58.1-339.8(D)`).
/// Returns `(elect_credit, raw_low_income_credit, raw_refundable_va_eic)`.
fn evaluate_credit_election(ctx: &EvalContext, p: &Params) -> (bool, Money, Money) {
    let status = FilingStatus::from_ctx(ctx);
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
        return (false, Money::ZERO, Money::ZERO);
    }
    if residency(ctx) == Residency::Nonresident && compute_nr_va_source_income(ctx).is_zero() {
        return (false, Money::ZERO, Money::ZERO);
    }

    let vagi_without_age_ded = compute_vagi_without_age_ded(ctx);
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
    let raw_lic = if family_vagi <= guideline {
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

    let vagi_a = vagi_without_age_ded - raw_age_total;
    let ti_a = (vagi_a - std_ded - sec_a_amt - raw_sec_b_amt).non_negative();
    let l16_a = if vagi_a < threshold {
        Money::ZERO
    } else {
        eval_brackets(ti_a, brackets).round_dollars()
    };
    let sta_a = compute_sta(ctx, p, vagi_a, ti_a, l16_a, raw_sp_age, raw_sp_b);
    let l18_a = (l16_a - sta_a).non_negative();

    if (l18_b - credit_b) < l18_a {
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
        "va.residency",
        "va.nr.va_source_income",
        "va.nr.domicile_state",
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
        "us.dependents.total",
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
        "Virginia § 58.1-339.8(D) Low-Income / VA EIC election",
        "True when Line 23 Low-Income Individuals Credit or 20% VA EIC yields strictly lower net tax than Age Deduction + Section B exemptions",
        C_EIC,
        election_deps,
        move |ctx| Value::Bool(evaluate_credit_election(ctx, p).0),
    )?;

    let mut py_l4_deps = vec![
        "va.residency",
        "va.py.days_in_va",
        "va.internal.elect_low_income_credit",
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l6b",
        "va.spouse_afagi",
    ];
    py_l4_deps.extend_from_slice(PY_FAGI_DEPS);

    money_node(
        g,
        "va.f760py.l4",
        "Prorated Age Deduction (Form 760PY)",
        "Full age deduction if va_period_fagi >= FAGI > 0, else prorated by days_in_va / 365 (3 decimals); $0 if Line 23 credit elected",
        C_F760PY,
        &py_l4_deps,
        move |ctx| {
            if residency(ctx) != Residency::PartYearResident
                || ctx.get_bool("va.internal.elect_low_income_credit")
            {
                return Money::ZERO;
            }
            let (tp, sp) = compute_raw_age_deductions(ctx, p);
            let full = tp + sp;
            let fagi = fed_agi(ctx).round_dollars();
            let va_fagi = compute_va_period_fagi(ctx);
            if va_fagi >= fagi && fagi > Money::ZERO {
                full
            } else {
                let days = py_days_in_va(ctx, p.apportionment.days_in_year);
                prorate_by_days(
                    full,
                    days,
                    p.apportionment.days_in_year,
                    Some(p.apportionment.ratio_decimal_places),
                    true,
                )
            }
        },
    )?;

    money_node(
        g,
        "va.f760.l4",
        "Age Deduction",
        "Per eligible spouse born <= 1962-01-01 ($12,000 unconditional if <= 1939-01-01, else phased out over $50k/$75k AFAGI); prorated on Form 760PY; $0 if Line 23 credit elected",
        C_AGE_DED,
        &[
            "va.residency",
            "va.f760py.l4",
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
            } else if residency(ctx) == Residency::PartYearResident {
                ctx.get_money("va.f760py.l4")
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

    let mut py_l7_deps = vec!["va.residency"];
    py_l7_deps.extend_from_slice(PY_FAGI_DEPS);

    money_node(
        g,
        "va.f760py.l7",
        "Income attributable to residence outside Virginia (Form 760PY)",
        "max(0, FAGI - va_period_fagi) for part-year residents, else $0",
        C_F760PY,
        &py_l7_deps,
        |ctx| {
            if residency(ctx) != Residency::PartYearResident {
                return Money::ZERO;
            }
            let fagi = fed_agi(ctx).round_dollars();
            let va_fagi = compute_va_period_fagi(ctx);
            (fagi - va_fagi).non_negative()
        },
    )?;

    money_node(
        g,
        "va.f760.l8",
        "Total subtractions from FAGI",
        "va.f760.l4 + va.f760.l5 + va.f760.l6 + va.f760.l7 + va.f760py.l7",
        C_F760,
        &[
            "va.f760.l4",
            "va.f760.l5",
            "va.f760.l6",
            "va.f760.l7",
            "va.f760py.l7",
        ],
        |ctx| {
            ctx.get_money("va.f760.l4")
                + ctx.get_money("va.f760.l5")
                + ctx.get_money("va.f760.l6")
                + ctx.get_money("va.f760.l7")
                + ctx.get_money("va.f760py.l7")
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

    let mut scha_l4_deps = vec!["va.residency", "us.scha.l1", "va.f760.l1"];
    scha_l4_deps.extend_from_slice(PY_FAGI_DEPS);

    money_node(
        g,
        "va.scha.l4",
        "Virginia Schedule A medical deduction (10% floor)",
        "max(0, us.scha.l1 - round_dollars(max(0, FAGI) * 10%))",
        C_SCH_A,
        &scha_l4_deps,
        move |ctx| {
            let agi_base = if residency(ctx) == Residency::PartYearResident {
                compute_va_period_fagi(ctx)
            } else {
                ctx.get_money("va.f760.l1")
            };
            medical_deduction(
                ctx.get_money("us.scha.l1"),
                agi_base,
                p.schedule_a.medical_floor_rate,
                true,
            )
        },
    )?;

    money_node(
        g,
        "va.scha.l17",
        "Virginia Schedule A itemized subtotal",
        "us.scha.ws.pre_sec68_total - us.scha.l4 + va.scha.l4 - us.scha.l5e + va_5a + us.scha.l5b + us.scha.l5c",
        C_SCH_A,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.scha.ws.pre_sec68_total",
            "us.scha.l4",
            "va.scha.l4",
            "us.scha.l5a",
            "us.scha.l5b",
            "us.scha.l5c",
            "us.scha.l5e",
            "us.scha.sales_tax_election",
            "us.scha.ws.salt.l9",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let va_5a = if ctx.get_bool("us.scha.sales_tax_election") {
                let divisor = if status == FilingStatus::Mfs { 2 } else { 1 };
                let salt_cap = ctx
                    .get_money("us.scha.ws.salt.l9")
                    .mul_rate_dollars(Rate::new(1, divisor));
                ctx.get_money("us.scha.l5a").min(salt_cap)
            } else {
                ctx.get_money("us.scha.l5a")
            };
            (ctx.get_money("us.scha.ws.pre_sec68_total") - ctx.get_money("us.scha.l4")
                + ctx.get_money("va.scha.l4")
                - ctx.get_money("us.scha.l5e")
                + va_5a
                + ctx.get_money("us.scha.l5b")
                + ctx.get_money("us.scha.l5c"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.scha.l18",
        "Virginia Schedule A Line 18 tax modification",
        "(us.scha.l5a if !sales_tax_election else $0) + us.scha.l6",
        C_SCH_A,
        &[
            "us.f1040.itemizes",
            "us.scha.sales_tax_election",
            "us.scha.l5a",
            "us.scha.l6",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let l5a_remove = if ctx.get_bool("us.scha.sales_tax_election") {
                Money::ZERO
            } else {
                ctx.get_money("us.scha.l5a")
            };
            (l5a_remove + ctx.get_money("us.scha.l6"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.scha.l19",
        "Virginia Schedule A total itemized deductions",
        "max(0, va.scha.l17 - va.scha.l18)",
        C_SCH_A,
        &["us.f1040.itemizes", "va.scha.l17", "va.scha.l18"],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            (ctx.get_money("va.scha.l17") - ctx.get_money("va.scha.l18"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l10",
        "Virginia itemized deductions",
        "va.py.va_resident_itemized (PY override) or va.scha.l19 if itemizing, else $0",
        C_SCH_A,
        &[
            "va.residency",
            "us.f1040.itemizes",
            "va.py.va_resident_itemized",
            "va.scha.l19",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            if residency(ctx) == Residency::PartYearResident
                && !ctx.get("va.py.va_resident_itemized").is_absent()
            {
                ctx.get_money("va.py.va_resident_itemized")
                    .non_negative()
                    .round_dollars()
            } else {
                ctx.get_money("va.scha.l19")
            }
        },
    )?;

    let mut py_std_deps = vec![
        "va.residency",
        "us.filing_status",
        "us.f1040.itemizes",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.f1040.ws.std_ded_dep.earned_income",
        "us.f1040.l1z",
    ];
    py_std_deps.extend_from_slice(PY_FAGI_DEPS);

    money_node(
        g,
        "va.f760py.std_ded",
        "Prorated Virginia Standard Deduction (Form 760PY)",
        "round_dollars(dep_capped_std_ded * clamp_unit(round_places(va_period_fagi / FAGI, 3)))",
        C_F760PY,
        &py_std_deps,
        move |ctx| {
            if residency(ctx) != Residency::PartYearResident {
                return Money::ZERO;
            }
            let base = compute_std_deduction(ctx, p);
            if base.is_zero() {
                return Money::ZERO;
            }
            let fagi = fed_agi(ctx).round_dollars();
            let va_fagi = compute_va_period_fagi(ctx);
            let ratio = compute_apportionment_ratio(
                va_fagi,
                fagi,
                ApportionmentRatioConfig {
                    decimal_places: p.apportionment.ratio_decimal_places,
                    cap_at_one: true,
                },
            );
            prorate_by_ratio(base, ratio, true)
        },
    )?;

    money_node(
        g,
        "va.f760.l11",
        "Virginia Standard Deduction",
        "$8,750 (FS 1/3) or $17,500 (FS 2); min(earned_income, $8,750) if dependent; prorated on Form 760PY; $0 if itemizing",
        &p.standard_deduction.source,
        &[
            "va.residency",
            "va.f760py.std_ded",
            "us.filing_status",
            "us.f1040.itemizes",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.f1040.ws.std_ded_dep.earned_income",
            "us.f1040.l1z",
        ],
        move |ctx| {
            if residency(ctx) == Residency::PartYearResident {
                ctx.get_money("va.f760py.std_ded")
            } else {
                compute_std_deduction(ctx, p)
            }
        },
    )?;

    money_node(
        g,
        "va.f760.l12.sec_a",
        "Personal and dependent exemptions",
        "(1 + (1 if FS 2) + dependents) * $930",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.dependents.total",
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

    let mut py_ex_deps = vec![
        "va.residency",
        "va.py.days_in_va",
        "va.f760.l12.sec_a",
        "va.f760.l12.sec_b",
    ];
    py_ex_deps.extend_from_slice(PY_FAGI_DEPS);

    money_node(
        g,
        "va.f760py.exemptions",
        "Prorated Exemptions (Form 760PY)",
        "Full exemptions if va_period_fagi >= FAGI > 0, else prorated by days_in_va / 365 (3 decimals)",
        C_F760PY,
        &py_ex_deps,
        move |ctx| {
            if residency(ctx) != Residency::PartYearResident {
                return Money::ZERO;
            }
            let full = ctx.get_money("va.f760.l12.sec_a") + ctx.get_money("va.f760.l12.sec_b");
            let fagi = fed_agi(ctx).round_dollars();
            let va_fagi = compute_va_period_fagi(ctx);
            if va_fagi >= fagi && fagi > Money::ZERO {
                full
            } else {
                let days = py_days_in_va(ctx, p.apportionment.days_in_year);
                prorate_by_days(
                    full,
                    days,
                    p.apportionment.days_in_year,
                    Some(p.apportionment.ratio_decimal_places),
                    true,
                )
            }
        },
    )?;

    money_node(
        g,
        "va.f760.l12",
        "Total Exemptions",
        "va.f760py.exemptions (PY) or va.f760.l12.sec_a + va.f760.l12.sec_b",
        C_EXEMPTIONS,
        &[
            "va.residency",
            "va.f760py.exemptions",
            "va.f760.l12.sec_a",
            "va.f760.l12.sec_b",
        ],
        |ctx| {
            if residency(ctx) == Residency::PartYearResident {
                ctx.get_money("va.f760py.exemptions")
            } else {
                ctx.get_money("va.f760.l12.sec_a") + ctx.get_money("va.f760.l12.sec_b")
            }
        },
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

    let mut f763_l16_deps = vec![
        "va.residency",
        "va.nr.va_source_income",
        "va.nr.domicile_state",
        "va.f760.l1",
    ];
    f763_l16_deps.extend_from_slice(STATE_W2_WAGES_DEPS);

    node(
        g,
        "va.f763.l16",
        "Nonresident Allocation Percentage (Form 763)",
        "clamp_unit(round_places(va_source_income / FAGI, 3))",
        C_F763,
        &f763_l16_deps,
        move |ctx| {
            if residency(ctx) != Residency::Nonresident {
                return Value::Rate(Rate::ZERO);
            }
            let va_source = compute_nr_va_source_income(ctx);
            let fagi = ctx.get_money("va.f760.l1");
            Value::Rate(compute_apportionment_ratio(
                va_source,
                fagi,
                ApportionmentRatioConfig {
                    decimal_places: p.apportionment.ratio_decimal_places,
                    cap_at_one: true,
                },
            ))
        },
    )?;

    money_node(
        g,
        "va.f763.l17",
        "Nonresident Virginia Taxable Income (Form 763)",
        "round_dollars(va.f760.l15 * va.f763.l16)",
        C_F763,
        &["va.residency", "va.f760.l15", "va.f763.l16"],
        |ctx| {
            if residency(ctx) != Residency::Nonresident {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("va.f763.l16").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("va.f760.l15"), ratio, true)
        },
    )?;

    money_node(
        g,
        "va.f760.l16",
        "Amount of Tax",
        "If all-source VAGI < filing threshold ($11,950/$23,900): $0; else eval_brackets(ti, [2%/3%/5%/5.75%]).round_dollars()",
        C_TAX,
        &[
            "va.residency",
            "us.filing_status",
            "va.f760.l9",
            "va.f760py.l7",
            "va.f760.l15",
            "va.f763.l17",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let all_source_vagi = ctx.get_money("va.f760.l9") + ctx.get_money("va.f760py.l7");
            if all_source_vagi < *p.filing_thresholds.get(status) {
                return Money::ZERO;
            }
            let ti = if residency(ctx) == Residency::Nonresident {
                ctx.get_money("va.f763.l17")
            } else {
                ctx.get_money("va.f760.l15")
            };
            eval_brackets(ti, p.tax_brackets.get(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "va.f760.l17",
        "Spouse Tax Adjustment (STA)",
        "FS 2 only when taxable income > $3,000 and both spouses have positive separate taxable income (max $259)",
        C_STA,
        &[
            "va.residency",
            "us.filing_status",
            "va.f760.l9",
            "va.f760.l15",
            "va.f763.l17",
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
            let ti = if residency(ctx) == Residency::Nonresident {
                ctx.get_money("va.f763.l17")
            } else {
                ctx.get_money("va.f760.l15")
            };
            compute_sta(
                ctx,
                p,
                ctx.get_money("va.f760.l9"),
                ti,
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
        "$300 per personal/dependent exemption if family VAGI <= 2026 HHS poverty guideline (va-tax.i760.2026 PDF p.32)",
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
        "max(min(va.sch_adj.l13, va.f760.l18), va.sch_adj.l16b) when elected under § 58.1-339.8(D)",
        C_EIC,
        &[
            "va.internal.elect_low_income_credit",
            "va.sch_adj.l13",
            "va.sch_adj.l16b",
            "va.f760.l18",
        ],
        |ctx| {
            if !ctx.get_bool("va.internal.elect_low_income_credit") {
                Money::ZERO
            } else {
                let nonref_lic = ctx
                    .get_money("va.sch_adj.l13")
                    .min(ctx.get_money("va.f760.l18"));
                let va_eic = ctx.get_money("va.sch_adj.l16b");
                nonref_lic.max(va_eic)
            }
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
        "2025 overpayment credited to 2026",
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

    let schosc_deps: &[&str] = &[
        "va.residency",
        "va.other_state_credit_claimed",
        "va.ostc.other_state",
        "va.ostc.qualifying_income",
        "va.ostc.other_state_taxable_income",
        "va.ostc.tax_paid",
        "va.ostc.non_wage_income",
        "va.f760.l15",
        "va.f763.l17",
        "va.f760.l18",
    ];

    node(
        g,
        "va.schosc.l8",
        "Schedule OSC allocation percentage",
        "3-decimal ratio: qual / va_taxable (FYR/PY, min 0.001 if qual > 0) or va_taxable / other_taxable (763 reverse credit for AZ/CA/DC/OR)",
        C_SCH_OSC,
        schosc_deps,
        move |ctx| Value::Rate(compute_sch_osc(ctx, p).ratio),
    )?;

    money_node(
        g,
        "va.schosc.l9",
        "Schedule OSC tax limitation",
        "round_dollars(va_tax * ratio) for FYR/PY or round_dollars(other_tax * ratio) for 763 reverse credit",
        C_SCH_OSC,
        schosc_deps,
        move |ctx| compute_sch_osc(ctx, p).limit,
    )?;

    money_node(
        g,
        "va.schosc.l10",
        "Schedule OSC allowable credit",
        "min(other_tax, va.schosc.l9, va_tax) (or $0 with Error for ineligible state/reciprocal wages)",
        C_SCH_OSC,
        schosc_deps,
        move |ctx| {
            let osc = compute_sch_osc(ctx, p);
            if let Some((msg, id)) = osc.error {
                ctx.emit_error(msg, vec![id.into()], Some(C_SCH_OSC.into()));
            }
            osc.credit
        },
    )?;

    money_node(
        g,
        "va.f760.l24",
        "Credit for Tax Paid to Another State",
        "va.schosc.l10",
        C_SCH_OSC,
        &["va.schosc.l10"],
        |ctx| ctx.get_money("va.schosc.l10"),
    )?;

    money_node(
        g,
        "va.f760.l25",
        "Credits from Schedule CR",
        "$0 in Tier 2 (va.schedule_cr_claimed emits Unsupported va.schedule_cr)",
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
        "$0 in Tier 2",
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
        "max(0, va.f760.l18 - va.f760.l24 - va.f760.l25)",
        C_F760,
        &["va.f760.l18", "va.f760.l24", "va.f760.l25"],
        |ctx| {
            (ctx.get_money("va.f760.l18")
                - ctx.get_money("va.f760.l24")
                - ctx.get_money("va.f760.l25"))
            .non_negative()
        },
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
        "Virginia scope boundary check",
        "Emits Unsupported for unrecognized va.residency, VA Schedule A above 2025 Pease floor, Schedule CR, Low-Income Credit, TY2026 Educator Expenses, ambiguous tax-exempt interest, MFS age deduction without spouse AFAGI, ambiguous joint STA, or va.unsupported.*",
        C_SCOPE,
        &[
            "va.residency",
            "va.schedule_cr_claimed",
            "us.f1040.itemizes",
            "va.f760.l1",
            "us.1099-int.*.box8",
            "va.adj.out_of_state_muni_interest",
            "va.adj.us_gov_dividend_income",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.educator_expenses",
            "us.spouse.educator_expenses",
            "us.dependents.total",
            "us.dependents.count",
            "va.dependents.count",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l6b",
            "va.spouse_afagi",
            "va.spouse_vagi",
            "va.f760.l4",
            "va.f760.l9",
            "va.f760.l12.sec_b",
            "va.f760.l15",
            "va.f763.l17",
            "va.f760.l16",
            "va.f760.l18",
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
            let res = residency(ctx);
            if res == Residency::Unrecognized {
                let raw = ctx.get_str("va.residency").unwrap_or("");
                ctx.emit_unsupported(
                    format!("Unrecognized Virginia residency status {raw:?}"),
                    vec!["va.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            let status = FilingStatus::from_ctx(ctx);
            if ctx.get_bool("us.f1040.itemizes")
                && ctx.get_money("va.f760.l1") > p.schedule_a.pease_floor(status)
            {
                ctx.emit_unsupported(
                    "Virginia Schedule A itemized deduction Pease limitation above 2025 indexed threshold is outside supported scope pending 2026 Virginia Schedule A thresholds",
                    vec!["va.schedule_a.pease_above_2025_floor".into()],
                    Some(C_SCH_A.into()),
                );
            }

            if ctx.get_bool("va.schedule_cr_claimed") {
                ctx.emit_unsupported(
                    "Virginia Schedule CR credits (Form 760 Line 25) are outside supported Virginia scope",
                    vec!["va.schedule_cr".into()],
                    Some("va-tax.sch_cr.2025; va-tax.i_sch_cr.2025".into()),
                );
            }

            if ctx.get_money("us.taxpayer.educator_expenses") > Money::ZERO
                || ctx.get_money("us.spouse.educator_expenses") > Money::ZERO
            {
                ctx.emit_unsupported(
                    "Reinstated TY2026 Virginia Eligible Educator Expenses Deduction (up to $500, Schedule ADJ Code 118) is outside supported Virginia scope",
                    vec!["va.educator_expenses".into()],
                    Some("va-tax.i760.2026 p.7; va-tax.leg-summary.2026 p.10".into()),
                );
            }

            let is_supported_residency = res != Residency::Unrecognized;

            if ctx.sum_money("us.1099-int.*.box8") > Money::ZERO
                && ctx.get("va.adj.out_of_state_muni_interest").is_absent()
            {
                ctx.emit_unsupported(
                    "1099-INT Box 8 tax-exempt interest requires va.adj.out_of_state_muni_interest classification",
                    vec!["va.out_of_state_muni_interest".into()],
                    Some(C_SCH_ADJ.into()),
                );
            }

            if is_supported_residency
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

            let sta_ti = if res == Residency::Nonresident {
                ctx.get_money("va.f763.l17")
            } else {
                ctx.get_money("va.f760.l15")
            };
            if is_supported_residency
                && status == FilingStatus::Mfj
                && ctx.get_money("va.f760.l16") > Money::ZERO
                && sta_ti > p.spouse_tax_adjustment.min_combined_taxable_income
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
                    format!("{key} is outside supported Virginia scope"),
                    vec![key.to_string()],
                    Some(C_SCOPE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn new_va_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    fn non_info_diags(g: &Graph) -> Vec<Diagnostic> {
        g.get_diagnostics()
            .into_iter()
            .filter(|diag| diag.severity != Severity::Info)
            .collect()
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("va", module().as_ref());
        scenario.populate_graph(&mut graph);

        let mut diags: Vec<Diagnostic> = graph
            .get_diagnostics()
            .into_iter()
            .filter(|diag| diag.severity != Severity::Info)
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
    fn params_load_and_verify_ty2026_cutoffs_and_tier2_meta() {
        let p = Params::load();
        assert_eq!(p.standard_deduction.single, d(8_750));
        assert_eq!(p.standard_deduction.mfj, d(17_500));
        assert_eq!(p.exemptions.age_65_born_on_or_before, "1962-01-01");
        assert_eq!(p.age_deduction.eligible_born_on_or_before, "1962-01-01");
        assert_eq!(
            p.age_deduction.unconditional_born_on_or_before,
            "1939-01-01"
        );
        assert_eq!(
            p.schedule_a.medical_floor_rate,
            Rate::percent("10").unwrap()
        );
        assert_eq!(p.schedule_a.pease_floor_single, d(332_700));
        assert_eq!(p.schedule_a.pease_floor_mfj, d(399_200));
        assert_eq!(p.schedule_a.pease_floor_mfs, d(199_600));
        assert_eq!(p.schedule_a.pease_floor_hoh, d(365_950));
        assert_eq!(p.schedule_a.pease_floor_qss, d(399_200));
        assert_eq!(p.apportionment.ratio_decimal_places, 3);
        assert_eq!(p.apportionment.days_in_year, 365);
        assert_eq!(p.ostc.ratio_decimal_places, 3);
        let bad = PARAMS_TOML.replace("max_credit", "max_sta");
        assert!(Params::parse(&bad).is_err());

        let m = module();
        assert_eq!(m.tax_year(), 2026);
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for expected_form in [
            "va.f760",
            "va.sch_adj",
            "va.scha",
            "va.f760py",
            "va.f763",
            "va.schosc",
        ] {
            assert!(
                form_ids.iter().any(|id| id == expected_form),
                "missing form {expected_form}"
            );
            assert_eq!(m.form_required(expected_form, &Graph::new()), Some(false));
        }

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        let page = interview
            .get_page(Some("va"), &Graph::new())
            .expect("va interview page");
        let facts: Vec<&str> = page.questions.iter().map(|q| q.fact.as_str()).collect();
        for expected_fact in [
            "va.residency",
            "va.nr.domicile_state",
            "va.nr.va_source_income",
            "va.py.days_in_va",
            "va.py.va_period_fagi",
            "va.py.va_resident_itemized",
            "va.ostc.other_state",
            "va.ostc.qualifying_income",
            "va.ostc.other_state_taxable_income",
            "va.ostc.tax_paid",
            "va.ostc.non_wage_income",
        ] {
            assert!(
                facts.contains(&expected_fact),
                "missing interview question {expected_fact}"
            );
        }
    }

    #[test]
    fn educator_expenses_low_income_credit_and_unrecognized_residency_boundaries() {
        let mut g = new_va_graph();

        g.set_value("va.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g.set_value("us.taxpayer.educator_expenses", Value::Money(d(350)));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "va.educator_expenses")
        }));

        // Clear educator expenses and verify Low-Income Individuals Credit at $15,000 VAGI (<= $15,960 2026 poverty guideline)
        g.set_value("us.taxpayer.educator_expenses", Value::Money(Money::ZERO));
        g.set_value("us.f1040.l11b", Value::Money(d(15_000)));
        assert_eq!(g.get_value("va.sch_adj.l13").as_money(), Some(d(300)));
        assert!(g.get_value("va.f760.l23").as_money().unwrap_or(Money::ZERO) > Money::ZERO);
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported)
        );
        // Above $15,960 poverty guideline -> $0 Low-Income Credit
        g.set_value("us.f1040.l11b", Value::Money(d(15_961)));
        assert_eq!(g.get_value("va.sch_adj.l13").as_money(), Some(Money::ZERO));

        // Unrecognized residency emits Unsupported("va.residency")
        g.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g.set_value("va.residency", Value::Enum("alien_visitor".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "va.residency")
        }));
    }

    #[test]
    fn worked_example_1_va_schedule_a_single_sales_tax_and_pease_guard() {
        // Worked example 1: Single resident, FAGI $100,000, medical $12,000, state income tax $5,000,
        // RE tax $6,000, mortgage interest $12,000, cash charity $3,000 (l15 = $2,500 after 0.5% floor)
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l1", Value::Money(d(12_000)));
        g.set_value("us.scha.l4", Value::Money(d(4_500)));
        g.set_value("us.scha.l5a", Value::Money(d(5_000)));
        g.set_value("us.scha.l5b", Value::Money(d(6_000)));
        g.set_value("us.scha.l5c", Value::Money(Money::ZERO));
        g.set_value("us.scha.l5e", Value::Money(d(11_000)));
        g.set_value("us.scha.l6", Value::Money(Money::ZERO));
        g.set_value("us.scha.ws.salt.l9", Value::Money(d(40_400)));
        g.set_value("us.scha.ws.pre_sec68_total", Value::Money(d(30_000)));

        assert!(non_info_diags(&g).is_empty(), "{:?}", non_info_diags(&g));
        assert_eq!(g.get_value("va.scha.l4").as_money(), Some(d(2_000)));
        assert_eq!(g.get_value("va.scha.l17").as_money(), Some(d(27_500)));
        assert_eq!(g.get_value("va.scha.l18").as_money(), Some(d(5_000)));
        assert_eq!(g.get_value("va.scha.l19").as_money(), Some(d(22_500)));
        assert_eq!(g.get_value("va.f760.l10").as_money(), Some(d(22_500)));
        assert_eq!(g.get_value("va.f760.l15").as_money(), Some(d(76_570)));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(d(4_145)));

        // Sales tax election: caps ONLY 5a ($45,000 -> $40,400) while keeping 5b ($10,000) uncapped,
        // and does not remove 5a on Line 18 (only Line 6 foreign tax is removed).
        let mut g_sales = new_va_graph();
        g_sales.set_value("va.residency", Value::Enum("full_year_resident".into()));
        g_sales.set_value("us.filing_status", Value::Enum("single".into()));
        g_sales.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_sales.set_value("us.f1040.itemizes", Value::Bool(true));
        g_sales.set_value("us.scha.sales_tax_election", Value::Bool(true));
        g_sales.set_value("us.scha.l5a", Value::Money(d(45_000)));
        g_sales.set_value("us.scha.l5b", Value::Money(d(10_000)));
        g_sales.set_value("us.scha.l5c", Value::Money(d(1_000)));
        g_sales.set_value("us.scha.l5e", Value::Money(d(40_400)));
        g_sales.set_value("us.scha.l6", Value::Money(d(500)));
        g_sales.set_value("us.scha.ws.salt.l9", Value::Money(d(40_400)));
        // pre_sec68_total = 40,400 (5e) + 500 (6) + 12,000 (mortgage) = 52,900
        g_sales.set_value("us.scha.ws.pre_sec68_total", Value::Money(d(52_900)));

        assert!(non_info_diags(&g_sales).is_empty());
        // va.scha.l17 = 52,900 - 40,400 + 40,400 (capped 5a) + 10,000 + 1,000 = 63,900
        assert_eq!(g_sales.get_value("va.scha.l17").as_money(), Some(d(63_900)));
        // va.scha.l18 = 500 (only Line 6)
        assert_eq!(g_sales.get_value("va.scha.l18").as_money(), Some(d(500)));
        assert_eq!(g_sales.get_value("va.scha.l19").as_money(), Some(d(63_400)));

        // Pease floor guard: clean at $332,700, Unsupported above $332,700 for Single
        g.set_value("us.f1040.l11b", Value::Money(d(332_700)));
        assert!(non_info_diags(&g).is_empty());
        g.set_value("us.f1040.l11b", Value::Money(d(332_701)));
        assert!(non_info_diags(&g).iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "va.schedule_a.pease_above_2025_floor")
        }));
    }

    #[test]
    fn worked_example_2_va_763_nonresident_tx_and_reciprocity() {
        // Worked example 2: Single nonresident with TX W-2 $100,000
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert!(non_info_diags(&g).is_empty());
        assert_eq!(g.get_value("va.f763.l16").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("va.f763.l17").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(Money::ZERO));

        // Reciprocal domicile (MD) with VA W-2 wages $100,000 and $4,000 VA withholding:
        // VA-source defaults to $0 -> tax $0, refund $4,000
        let mut g_md = new_va_graph();
        g_md.set_value("va.residency", Value::Enum("nonresident".into()));
        g_md.set_value("va.nr.domicile_state", Value::Text("MD".into()));
        g_md.set_value("us.filing_status", Value::Enum("single".into()));
        g_md.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_md.set_value("us.w2.0.box15", Value::Text("VA".into()));
        g_md.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        g_md.set_value("us.w2.0.box17", Value::Money(d(4_000)));

        assert!(non_info_diags(&g_md).is_empty());
        assert_eq!(g_md.get_value("va.f763.l16").as_rate(), Some(Rate::ZERO));
        assert_eq!(g_md.get_value("va.f763.l17").as_money(), Some(Money::ZERO));
        assert_eq!(g_md.get_value("va.f760.l18").as_money(), Some(Money::ZERO));
        assert_eq!(g_md.get_value("va.f760.l36").as_money(), Some(d(4_000)));
    }

    #[test]
    fn worked_example_3_va_763_nonresident_40k_of_100k() {
        // Worked example 3: Single nonresident, TX W-2 $60,000, VA W-2 $40,000
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("VA".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert!(non_info_diags(&g).is_empty());
        assert_eq!(g.get_value("va.f760.l15").as_money(), Some(d(90_320)));
        assert_eq!(
            g.get_value("va.f763.l16").as_rate(),
            Some(Rate::new(400, 1000))
        );
        assert_eq!(g.get_value("va.f763.l17").as_money(), Some(d(36_128)));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(d(1_820)));
    }

    #[test]
    fn worked_example_4_va_760py_part_year_and_age_deduction_proration() {
        // Worked example 4: Single PY, 184 days, FAGI $100,000, va_period_fagi $45,000
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("part_year_resident".into()));
        g.set_value("va.py.days_in_va", Value::Integer(184));
        g.set_value("va.py.va_period_fagi", Value::Money(d(45_000)));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));

        assert!(non_info_diags(&g).is_empty());
        assert_eq!(g.get_value("va.f760py.l7").as_money(), Some(d(55_000)));
        assert_eq!(g.get_value("va.f760.l9").as_money(), Some(d(45_000)));
        assert_eq!(g.get_value("va.f760py.std_ded").as_money(), Some(d(3_938)));
        assert_eq!(g.get_value("va.f760py.exemptions").as_money(), Some(d(469)));
        assert_eq!(g.get_value("va.f760.l15").as_money(), Some(d(40_593)));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(d(2_077)));

        // Senior PY (unconditional age deduction $12,000) prorated by 184/365 -> 0.504 * 12,000 = $6,048
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1938, 6, 1)));
        assert_eq!(g.get_value("va.f760py.l4").as_money(), Some(d(6_048)));
        assert_eq!(g.get_value("va.f760.l4").as_money(), Some(d(6_048)));
    }

    #[test]
    fn worked_example_5_va_schedule_osc_resident_nc_and_reciprocity_guards() {
        // Worked example 5: Single resident, W-2 $100,000, NC qualifying $30,000, NC tax paid $1,400
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("va.other_state_credit_claimed", Value::Bool(true));
        g.set_value("va.ostc.other_state", Value::Text("NC".into()));
        g.set_value("va.ostc.qualifying_income", Value::Money(d(30_000)));
        g.set_value("va.ostc.tax_paid", Value::Money(d(1_400)));

        assert!(non_info_diags(&g).is_empty(), "{:?}", non_info_diags(&g));
        assert_eq!(g.get_value("va.f760.l15").as_money(), Some(d(90_320)));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(d(4_936)));
        assert_eq!(
            g.get_value("va.schosc.l8").as_rate(),
            Some(Rate::new(332, 1000))
        );
        assert_eq!(g.get_value("va.schosc.l9").as_money(), Some(d(1_639)));
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(d(1_400)));
        assert_eq!(
            g.get_value("va.summary.total_tax").as_money(),
            Some(d(3_536))
        );

        // Resident claiming CA -> Error + $0
        g.set_value("va.ostc.other_state", Value::Text("CA".into()));
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(Money::ZERO));
        assert!(non_info_diags(&g).iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "va.schosc.reverse_credit_state_disallowed")
        }));

        // Resident claiming MD wages -> Error + $0 unless non_wage_income = true
        g.set_value("va.ostc.other_state", Value::Text("MD".into()));
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(Money::ZERO));
        assert!(non_info_diags(&g).iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "va.schosc.reciprocal_wage_disallowed")
        }));
        g.set_value("va.ostc.non_wage_income", Value::Bool(true));
        assert!(non_info_diags(&g).is_empty());
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(d(1_400)));
    }

    #[test]
    fn worked_example_6_va_763_reverse_osc_ca_and_dc_vs_ny() {
        // Worked example 6: Single nonresident domiciled in CA, CA W-2 $60k, VA W-2 $40k,
        // qualifying $36,128, CA taxable $90,000, CA tax paid $4,500
        let mut g = new_va_graph();
        g.set_value("va.residency", Value::Enum("nonresident".into()));
        g.set_value("va.nr.domicile_state", Value::Text("CA".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("CA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("VA".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("va.other_state_credit_claimed", Value::Bool(true));
        g.set_value("va.ostc.other_state", Value::Text("CA".into()));
        g.set_value("va.ostc.qualifying_income", Value::Money(d(36_128)));
        g.set_value(
            "va.ostc.other_state_taxable_income",
            Value::Money(d(90_000)),
        );
        g.set_value("va.ostc.tax_paid", Value::Money(d(4_500)));

        assert!(non_info_diags(&g).is_empty(), "{:?}", non_info_diags(&g));
        assert_eq!(g.get_value("va.f763.l17").as_money(), Some(d(36_128)));
        assert_eq!(g.get_value("va.f760.l18").as_money(), Some(d(1_820)));
        assert_eq!(
            g.get_value("va.schosc.l8").as_rate(),
            Some(Rate::new(401, 1000))
        );
        assert_eq!(g.get_value("va.schosc.l9").as_money(), Some(d(1_805)));
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(d(1_805)));
        assert_eq!(g.get_value("va.summary.total_tax").as_money(), Some(d(15)));

        // DC is also a valid Form 763 reverse-credit state (e.g. non-wage VA income)
        g.set_value("va.ostc.other_state", Value::Text("DC".into()));
        assert!(non_info_diags(&g).is_empty());
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(d(1_805)));

        // Non-reverse state like NY on Form 763 emits Error + $0
        g.set_value("va.ostc.other_state", Value::Text("NY".into()));
        assert_eq!(g.get_value("va.f760.l24").as_money(), Some(Money::ZERO));
        assert!(non_info_diags(&g).iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "va.schosc.nonresident_state_ineligible")
        }));
    }

    #[test]
    fn va_2026_fixtures_pass_end_to_end() {
        for toml_src in [
            include_str!("../../../fixtures/states/2026/va/va-single-w2.toml"),
            include_str!("../../../fixtures/states/2026/va/va-mfj-dependents-sta.toml"),
            include_str!("../../../fixtures/states/2026/va/va-schedule-a-single.toml"),
            include_str!("../../../fixtures/states/2026/va/va-760py-part-year.toml"),
            include_str!("../../../fixtures/states/2026/va/va-763-nonresident-reverse-osc-ca.toml"),
            include_str!("../../../fixtures/states/2026/va/va-low-income-credit-boundary.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(toml_src);
            assert!(
                diags.is_empty(),
                "unexpected diagnostics in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }

        let (toml_src, expected_id) = (
            include_str!("../../../fixtures/states/2026/va/va-educator-boundary.toml"),
            "va.educator_expenses",
        );
        let (scenario, graph, diags) = run_fixture(toml_src);
        assert!(
            !diags.iter().any(|diag| diag.severity == Severity::Error),
            "unexpected error diagnostics in {}: {diags:?}",
            scenario.meta.id
        );
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|diag| diag.severity == Severity::Unsupported)
            .collect();
        assert_eq!(
            unsupported.len(),
            1,
            "expected 1 unsupported in {}: {diags:?}",
            scenario.meta.id
        );
        assert_eq!(unsupported[0].ids, vec![expected_id.to_string()]);
        assert_expected_lines(&scenario, &graph);
    }
}
