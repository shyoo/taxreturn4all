//! Colorado tax year 2026 individual income tax module (`co` — Form DR 0104,
//! Schedule DR 0104AD, Form DR 0104PN, and Schedule DR 0104CR Part II).
//!
//! Implements Tier 1 full-year resident core and Tier 2 PY/NR + OSTC expansion for Colorado
//! (`StateTaxRegime::Flat`, `4.4%` confirmed via `codor.dr0104ep.2026` and `codor.dr0004.2026`)
//! per `research/specs/2026/co/resident.md`, `research/specs/2026/co/phase2.md`, and
//! `crates/t4a-states-2026/params/co.toml`:
//! - Signed Federal Taxable Income starting point (`us.f1040.l15`)
//! - Core DR 0104 additions and DR 0104AD subtractions (state tax refund, U.S. government
//!   interest, age 55–64 / 65+ Social Security and pension/annuity/IRA subtractions)
//! - Baseline `$50`/`$100`-interval Tax Table midpoint formula `<= $50,000` and direct
//!   `4.4%` flat tax `> $50,000`
//! - Form DR 0104PN (`co.dr0104pn.*`) part-year / nonresident apportionment using an uncapped
//!   6-decimal (`xxx.xxxx %`) `ROUND_HALF_UP` Modified CO AGI / Modified Federal AGI ratio
//! - Form DR 0104CR Part II (`co.dr0104cr.*`) full-year resident credit for income tax paid to
//!   another U.S. state or D.C. using a 6-decimal (`xxx.xxxx %`) ratio capped at `100%`
//! - Non-blocking `Info` diagnostic `co.tabor_2026_pending` with `co.dr0104.l38 = $0`
//!   pending `Book 104 (2026)`
//! - Explicit `Unsupported` boundaries for `co.deduction_addback_2026_pending`
//!   (`FAGI > $300,000`), `co.qbi_addback_2026_pending`,
//!   `co.charitable_subtraction_2026_pending`, `co.dr0104.l14` AMT,
//!   `co.nr.joint_mixed_residency`, `co.dr0104pn.negative_modified_agi`,
//!   `co.ostc.part_year_requires_dual_resident_verification`, and `co.unsupported.*`.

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
    eval_flat_tax, eval_proportional_ostc, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim Colorado TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/co.toml");

const RATIO_DECIMAL_PLACES: u32 = 6;

const C_DR0104: &str = "CO DR 0104EP (2026) (codor.dr0104ep.2026); CO DR 0004 (2026) (codor.dr0004.2026); CO Book 104 (2025) baseline";
const C_TAX: &str = "CO DR 0104EP (2026) p.3 Line 2 (codor.dr0104ep.2026); CO DR 0004 (2026) p.5; CO Book 104 (2025) pp.10, 34-35 baseline";
const C_ADDBACKS: &str = "CO Book 104 (2025) pp.8-10 baseline (codor.book104.2025)";
const C_SUBTRACTIONS: &str =
    "CO Book 104 (2025) pp.17-25 baseline (codor.book104.2025); CO DR 0104AD (2025)";
const C_CREDITS: &str =
    "CO DR 0104CR (2025) baseline (codor.dr0104cr.2025); CO Book 104 (2025) pp.11-13";
const C_DR0104PN: &str = "CO DR 0104PN (2025) baseline (codor.dr0104pn.2025); CO DR 0104EP (2026) (codor.dr0104ep.2026); CO Book 104 (2025) baseline";
const C_DR0104CR_OSTC: &str = "CO DR 0104CR Part II (2025) pp.1, 4 Lines 27-34, 65 baseline (codor.dr0104cr.2025); CO DR 0104EP (2026) (codor.dr0104ep.2026)";
const C_TABOR: &str =
    "CO Book 104 (2025) pp.13-14 baseline (codor.book104.2025); TY2026 TABOR determination pending";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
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
pub struct TaxRateParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub flat_rate: Rate,
    pub tax_table_limit: Money,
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
pub struct AddbacksParams {
    pub source: String,
    pub note: String,
    pub qbid_agi_threshold: ByStatus<Money>,
    pub deduction_addback_agi_threshold: Money,
    pub deduction_addback_floor: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementSubtractionsParams {
    pub source: String,
    pub note: String,
    pub age_55_cutoff_born_before: String,
    pub age_65_cutoff_born_before: String,
    pub ss_age_55_64_agi_limit_single: Money,
    pub ss_age_55_64_agi_limit_mfj: Money,
    pub ss_cap_under_65: Money,
    pub pension_cap_55_64: Money,
    pub pension_cap_65_plus: Money,
    pub military_retirement_under_55_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherSubtractionsParams {
    pub source: String,
    pub note: String,
    pub charitable_floor: Money,
    pub collegeinvest_able_limit_single: Money,
    pub collegeinvest_able_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaborRefundParams {
    pub source: String,
    pub note: String,
    pub pending_2026: bool,
}

/// Verified TY2026 Colorado tax parameters from `params/co.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub addbacks: AddbacksParams,
    pub retirement_subtractions: RetirementSubtractionsParams,
    pub other_subtractions: OtherSubtractionsParams,
    pub tabor_refund: TaborRefundParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/co.toml"))
    }
}

/// Colorado TY2026 [`StateModule`] (Form DR 0104 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Colorado2026;

impl StateModule for Colorado2026 {
    fn state_code(&self) -> &str {
        "co"
    }

    fn display_name(&self) -> &str {
        "Colorado"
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
        Some("co.dr0104")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "co.dr0104",
                "Form DR 0104 — Colorado Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "co.dr0104ad",
                "Schedule DR 0104AD — Subtractions from Income",
            ),
            StateFormMeta::new(
                "co.dr0104pn",
                "Form DR 0104PN — Part-Year Resident / Nonresident Tax Calculation Schedule",
            ),
            StateFormMeta::new(
                "co.dr0104cr",
                "Schedule DR 0104CR — Individual Credit Schedule",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("co.summary.total_tax".into()),
            refund_or_owed_line: Some("co.summary.refund_or_owed".into()),
            agi_line: Some("co.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending Book 104 (2026) / DR 0104 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("co.dr0104.l47")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Colorado Department of Revenue".into(),
                "Denver, CO 80261-0006".into(),
            ]
        } else {
            vec![
                "Colorado Department of Revenue".into(),
                "Denver, CO 80261-0005".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "TY2026 paper Form DR 0104 PDF export is disabled pending 2026 CO-DOR Book 104 release.".into(),
                "Enclose copies of Form(s) W-2 and 1099 showing Colorado income tax withheld.".into(),
                "Mailing addresses carried from codor.book104.2025 pending 2026 Book 104.".into(),
            ],
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_co_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "co", "Colorado", C_DR0104, false);
        register_tier2_ostc_interview(registry, "co", "Colorado", C_DR0104CR_OSTC);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("co.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("co.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "co.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "co",
                "Filing jointly with mixed Colorado residency (separate Line 1/2 allocation)",
            )
            .with_help("Check if filing Married Filing Jointly where spouses have different Colorado residency statuses requiring separate DR 0104PN Line 1/2 allocation.")
            .with_condition(is_pynr_mfj)
            .with_citation(C_DR0104PN),
        );

        registry.register_question(
            QuestionDef::new(
                "co.dr0104pn.co_wages",
                QuestionKind::Money,
                "co",
                "Colorado-sourced wages (DR 0104PN Line 5 Col B)",
            )
            .with_help("Override for Colorado-sourced W-2 wages; defaults to CO W-2 wages (or total wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(C_DR0104PN),
        );

        registry.register_question(
            QuestionDef::new(
                "co.dr0104pn.co_other_income",
                QuestionKind::Money,
                "co",
                "Colorado-sourced non-wage income net of CO federal adjustments (DR 0104PN Lines 7-25 Col B)",
            )
            .with_help("Colorado-sourced interest, dividends, capital gains, business/rental income, and other income net of CO-sourced federal adjustments (signed).")
            .with_condition(is_pynr)
            .with_citation(C_DR0104PN),
        );

        registry.register_question(
            QuestionDef::new(
                "co.dr0104pn.co_additions",
                QuestionKind::Money,
                "co",
                "Colorado-sourced additions (DR 0104PN Line 27 Col B)",
            )
            .with_help("Colorado-sourced DR 0104 lines 5-7 and 9 additions (excluding charitable contribution adjustments), such as non-Colorado municipal bond interest while a CO resident.")
            .with_condition(is_pynr)
            .with_citation(C_DR0104PN),
        );

        registry.register_question(
            QuestionDef::new(
                "co.dr0104pn.co_subtractions",
                QuestionKind::Money,
                "co",
                "Colorado-allocated subtractions (DR 0104PN Line 31 Col B)",
            )
            .with_help("Override for Colorado subtractions (state tax refund, U.S. interest, pension) to the extent included in Colorado Column B income.")
            .with_condition(is_pynr)
            .with_citation(C_DR0104PN),
        );

        registry.register_question(
            QuestionDef::new(
                "co.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "co",
                "Tax was paid to a city, county, foreign country, or U.S. territory",
            )
            .with_help("Colorado DR 0104CR Part II applies only to income taxes paid to another U.S. state or Washington, D.C.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_DR0104CR_OSTC),
        );

        for (fact, kind, label, help, cite) in [
            (
                "co.prior_year_carryforward",
                QuestionKind::Money,
                "Prior-year Colorado estimated tax carryforward",
                "2025 overpayment carried forward to 2026 Colorado estimated tax (DR 0104 Line 25).",
                C_DR0104,
            ),
            (
                "co.extension_payment",
                QuestionKind::Money,
                "Colorado extension payment (DR 0158)",
                "Extension payment remitted with Colorado Form DR 0158 (DR 0104 Line 27).",
                C_DR0104,
            ),
            (
                "co.dr0104.tabor_opt_out",
                QuestionKind::Bool,
                "Opt out of TABOR State Sales Tax Refund",
                "Check if ineligible (e.g., incarcerated >= 180 days or filing after extension deadline without valid extension).",
                C_TABOR,
            ),
            (
                "co.dr0104.l2.input",
                QuestionKind::Money,
                "State income tax addback override (when federal SALT cap applies)",
                "Portion of Schedule A state income tax deducted after the federal SALT cap (DR 0104 Line 2).",
                C_ADDBACKS,
            ),
            (
                "co.dr0104ad.l12.charitable_contributions",
                QuestionKind::Money,
                "Qualifying charitable contributions (for non-itemizer CO subtraction)",
                "Total qualifying charitable contributions for non-itemizers (DR 0104AD Line 12).",
                C_SUBTRACTIONS,
            ),
            (
                "co.dr0104.l36.nontaxable_muni_bond_interest",
                QuestionKind::Money,
                "Nontaxable interest from non-Colorado state/local bonds (for TABOR MAGI)",
                "Non-Colorado municipal bond interest included in federal exempt interest for TABOR Modified AGI (DR 0104 Line 36).",
                C_TABOR,
            ),
            (
                "co.dr0104.l41.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment carried forward to 2027 Colorado estimated tax",
                "Amount of overpayment applied to 2027 Colorado estimated tax (DR 0104 Line 41).",
                C_DR0104,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "co", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Colorado TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Colorado2026)
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn parse_status(ctx: &EvalContext) -> FilingStatus {
    match ctx.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgeBand {
    Under55,
    Age55To64,
    Age65Plus,
}

fn person_age_band(ctx: &EvalContext, dob_id: &str, p: &RetirementSubtractionsParams) -> AgeBand {
    let cutoff65: Date = p
        .age_65_cutoff_born_before
        .parse()
        .expect("valid age 65 cutoff");
    let cutoff55: Date = p
        .age_55_cutoff_born_before
        .parse()
        .expect("valid age 55 cutoff");
    match ctx.get_date(dob_id) {
        Some(dob) if dob < cutoff65 => AgeBand::Age65Plus,
        Some(dob) if dob < cutoff55 => AgeBand::Age55To64,
        _ => AgeBand::Under55,
    }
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

fn doc_owner<'a>(ctx: &'a EvalContext<'_>, base: &str) -> &'a str {
    ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer")
}

fn spouse_taxable_ss_share(ctx: &EvalContext) -> (Money, Money) {
    let total = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    if total.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }
    if parse_status(ctx) != FilingStatus::Mfj {
        return (total, Money::ZERO);
    }
    let mut tp_gross = Money::ZERO;
    let mut sp_gross = Money::ZERO;
    for base in doc_bases(ctx, "ssa-1099") {
        let amt = ctx.get_money(&format!("{base}.box5")).non_negative();
        if doc_owner(ctx, &base) == "spouse" {
            sp_gross += amt;
        } else {
            tp_gross += amt;
        }
    }
    if sp_gross.is_zero() {
        return (total, Money::ZERO);
    }
    if tp_gross.is_zero() {
        return (Money::ZERO, total);
    }
    let combined = tp_gross + sp_gross;
    if let Some(ratio) = tp_gross.ratio(combined) {
        let tp = total.mul_rate_dollars(ratio).min(total);
        let sp = (total - tp).non_negative();
        (tp, sp)
    } else {
        (total, Money::ZERO)
    }
}

fn ss_subtraction_for_person(
    ctx: &EvalContext,
    taxable_ss: Money,
    band: AgeBand,
    survivor_flag: &str,
    p: &RetirementSubtractionsParams,
) -> Money {
    if taxable_ss.is_zero() {
        return Money::ZERO;
    }
    let st = parse_status(ctx);
    let agi = fed_agi(ctx);
    let agi_limit = if st == FilingStatus::Mfj {
        p.ss_age_55_64_agi_limit_mfj
    } else {
        p.ss_age_55_64_agi_limit_single
    };
    match band {
        AgeBand::Age65Plus => taxable_ss,
        AgeBand::Age55To64 => {
            if agi <= agi_limit {
                taxable_ss
            } else {
                taxable_ss.min(p.ss_cap_under_65)
            }
        }
        AgeBand::Under55 => {
            if ctx.get_bool(survivor_flag) {
                taxable_ss.min(p.ss_cap_under_65)
            } else {
                Money::ZERO
            }
        }
    }
}

fn person_taxable_pension(ctx: &EvalContext, person: &str) -> Money {
    let mut total = ctx
        .get_money(&format!("us.ira.{person}.taxable"))
        .non_negative();
    for base in doc_bases(ctx, "1099-r") {
        if doc_owner(ctx, &base) != person {
            continue;
        }
        if ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
        if matches!(code, "1" | "2" | "7") {
            total += ctx.get_money(&format!("{base}.box2a")).non_negative();
        }
    }
    total.round_dollars()
}

fn pension_subtraction_for_person(
    pension: Money,
    ss_sub: Money,
    band: AgeBand,
    death_beneficiary: bool,
    p: &RetirementSubtractionsParams,
) -> Money {
    if pension.is_zero() {
        return Money::ZERO;
    }
    let cap = match band {
        AgeBand::Age65Plus => p.pension_cap_65_plus,
        AgeBand::Age55To64 => p.pension_cap_55_64,
        AgeBand::Under55 => {
            if death_beneficiary {
                p.pension_cap_55_64
            } else {
                Money::ZERO
            }
        }
    };
    let remaining = (cap - ss_sub).non_negative();
    pension.min(remaining)
}

fn eval_co_tax(taxable: Money, rate: Rate, table_limit: Money) -> Money {
    let rounded = taxable.round_dollars();
    if rounded <= Money::ZERO {
        return Money::ZERO;
    }
    if rounded <= table_limit {
        let d = rounded.whole_dollars().unwrap_or(0);
        let midpoint_cents = if d <= 10 {
            500
        } else if d <= 30 {
            2_000
        } else if d <= 50 {
            4_000
        } else if d <= 75 {
            6_250
        } else if d <= 100 {
            8_750
        } else {
            let low = ((d - 1) / 100) * 100;
            (low + 50) * 100
        };
        Money::from_cents(midpoint_cents).mul_rate_dollars(rate)
    } else {
        eval_flat_tax(rounded, rate).round_dollars()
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
        match ctx.get_str("co.residency").map(str::trim) {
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
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("co.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("co.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "CO"
        );
        Self {
            residency,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency != Residency::FullYear
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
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

fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).to_owned()).collect(),
        f,
    ))
}

fn money_line(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |ctx| {
        Value::Money(f(ctx).round_dollars())
    })
}

fn boundary_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    input: &str,
    cite: &str,
    msg: &str,
) -> Result<(), GraphError> {
    let key = input.to_owned();
    let cite_owned = cite.to_owned();
    let msg_owned = msg.to_owned();
    money_line(
        g,
        id,
        label,
        "Unsupported boundary ($0 in Tier 1)",
        cite,
        &[input],
        move |ctx| {
            if !ctx.get_money(&key).is_zero() {
                ctx.emit_unsupported(
                    msg_owned.clone(),
                    vec![key.clone()],
                    Some(cite_owned.clone()),
                );
            }
            Money::ZERO
        },
    )
}

fn register_co_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 2 boundaries
    node(
        g,
        "co.scope",
        "Colorado Tier 2 scope check",
        "Validates residency values and checks explicit unsupported boundaries",
        C_DR0104,
        &[
            "co.residency",
            "co.nr.joint_mixed_residency",
            "co.unsupported.*",
        ],
        |ctx| {
            let mut supported = true;
            if let Some(res) = ctx.get_str("co.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                supported = false;
                ctx.emit_unsupported(
                    "Unrecognized Colorado residency status (expected full_year_resident, part_year_resident, or nonresident)",
                    vec!["co.residency".into()],
                    Some(C_DR0104.into()),
                );
            }
            if ctx.get_bool("co.nr.joint_mixed_residency") {
                supported = false;
                ctx.emit_unsupported(
                    "Colorado Form DR 0104PN joint return with mixed-residency spouses requiring separate Line 1/2 allocation is outside Tier 2 scope",
                    vec!["co.nr.joint_mixed_residency".into()],
                    Some(C_DR0104PN.into()),
                );
            }
            for (key, val) in ctx.query("co.unsupported.*") {
                if is_active_unsupported_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Colorado Tier 2 scope"),
                        vec![key.to_string()],
                        Some(C_DR0104.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // DR 0104 Additions & Taxable Income
    money_line(
        g,
        "co.dr0104.l1",
        "Federal Taxable Income",
        "us.f1040.l15 (signed)",
        C_DR0104,
        &["us.f1040.l15"],
        |ctx| ctx.get_money("us.f1040.l15"),
    )?;

    money_line(
        g,
        "co.dr0104.l2",
        "State Income Tax Addback",
        "Schedule A state income tax deducted when uncapped, or co.dr0104.l2.input",
        C_ADDBACKS,
        &[
            "us.f1040.itemizes",
            "us.filing_status",
            "us.scha.sales_tax_election",
            "us.scha.l5a",
            "us.scha.l5d",
            "us.scha.ws.salt.l9",
            "us.w2.*.box19",
            "co.dr0104.l2.input",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let divisor = if parse_status(ctx) == FilingStatus::Mfs {
                2
            } else {
                1
            };
            let salt_cap = ctx
                .get_money("us.scha.ws.salt.l9")
                .mul_rate(Rate::new(1, divisor));
            if ctx.get_money("us.scha.l5d") <= salt_cap {
                if ctx.get_bool("us.scha.sales_tax_election") {
                    Money::ZERO
                } else {
                    (ctx.get_money("us.scha.l5a") - ctx.sum_money("us.w2.*.box19")).non_negative()
                }
            } else if !ctx.get("co.dr0104.l2.input").is_absent() {
                ctx.get_money("co.dr0104.l2.input").non_negative()
            } else {
                ctx.emit_unsupported(
                    "Colorado Line 2 state income tax addback under the federal SALT cap requires explicit co.dr0104.l2.input",
                    vec!["co.dr0104.l2".into()],
                    Some(C_ADDBACKS.into()),
                );
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "co.dr0104.l3",
        "Qualified Business Income Deduction Addback",
        "$0 in Tier 1 when FAGI <= $500k ($1M MFJ); Unsupported (co.qbi_addback_2026_pending) if QBI > 0 above threshold",
        C_ADDBACKS,
        &[
            "us.filing_status",
            "us.f1040.l11b",
            "us.f1040.l11a",
            "us.f1040.l13a",
            "co.dr0104.l3.is_farmer",
            "co.dr0104.l3.salt_parity",
        ],
        move |ctx| {
            let qbid = ctx.get_money("us.f1040.l13a").non_negative();
            if qbid.is_zero() {
                return Money::ZERO;
            }
            let threshold = *p.addbacks.qbid_agi_threshold.get(parse_status(ctx));
            let agi = fed_agi(ctx);
            if (agi > threshold && !ctx.get_bool("co.dr0104.l3.is_farmer"))
                || ctx.get_bool("co.dr0104.l3.salt_parity")
            {
                ctx.emit_unsupported(
                    "Colorado DR 0104 Line 3 QBI deduction addback above threshold is guarded pending Book 104 (2026) confirmation",
                    vec!["co.qbi_addback_2026_pending".into()],
                    Some(C_ADDBACKS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "co.dr0104.l4",
        "Standard or Itemized Federal Deduction Addback",
        "$0 when FAGI <= $300,000; Unsupported (co.deduction_addback_2026_pending) if FAGI > $300,000 pending Book 104 (2026)",
        C_ADDBACKS,
        &["us.f1040.l11b", "us.f1040.l11a"],
        move |ctx| {
            if fed_agi(ctx) > p.addbacks.deduction_addback_agi_threshold {
                ctx.emit_unsupported(
                    "Colorado DR 0104 Line 4 standard/itemized deduction addback above $300,000 FAGI is guarded pending Book 104 (2026) confirmation",
                    vec!["co.deduction_addback_2026_pending".into()],
                    Some(C_ADDBACKS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    boundary_money(
        g,
        "co.dr0104.l5",
        "Business meals deducted (IRC § 274(k))",
        "co.dr0104.l5.business_meals",
        C_ADDBACKS,
        "Colorado DR 0104 Line 5 business meals addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l6",
        "Nonqualified CollegeInvest distributions",
        "co.dr0104.l6.collegeinvest_nonqualified",
        C_ADDBACKS,
        "Colorado DR 0104 Line 6 CollegeInvest recapture addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l7",
        "Nonqualified Colorado ABLE distributions",
        "co.dr0104.l7.able_nonqualified",
        C_ADDBACKS,
        "Colorado DR 0104 Line 7 Colorado ABLE recapture addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l9",
        "Other additions",
        "co.dr0104.l9.other_additions",
        C_ADDBACKS,
        "Colorado DR 0104 Line 9 other additions are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l10",
        "Subtotal before subtractions",
        "l1 + l2 + l3 + l4 + l5 + l6 + l7 + l9",
        C_DR0104,
        &[
            "co.dr0104.l1",
            "co.dr0104.l2",
            "co.dr0104.l3",
            "co.dr0104.l4",
            "co.dr0104.l5",
            "co.dr0104.l6",
            "co.dr0104.l7",
            "co.dr0104.l9",
        ],
        |ctx| {
            ctx.get_money("co.dr0104.l1")
                + ctx.get_money("co.dr0104.l2")
                + ctx.get_money("co.dr0104.l3")
                + ctx.get_money("co.dr0104.l4")
                + ctx.get_money("co.dr0104.l5")
                + ctx.get_money("co.dr0104.l6")
                + ctx.get_money("co.dr0104.l7")
                + ctx.get_money("co.dr0104.l9")
        },
    )?;

    // DR 0104AD Subtractions
    money_line(
        g,
        "co.dr0104ad.l1",
        "State income tax refunds (Fed Sch 1 Line 1)",
        "us.sch1.l1",
        C_SUBTRACTIONS,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104ad.l2",
        "U.S. Government Interest",
        "sum(us.1099-int.*.box3)",
        C_SUBTRACTIONS,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    let ret = &p.retirement_subtractions;
    let ss_deps = [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l11b",
        "us.f1040.l11a",
        "us.f1040.l6b",
        "us.ssa-1099.*.**",
        "co.dr0104ad.l3.survivor_benefits",
        "co.dr0104ad.l5.survivor_benefits",
    ];
    money_line(
        g,
        "co.dr0104ad.l3",
        "Primary Taxpayer Social Security Benefits Subtraction",
        "100% age 65+ (dob <= 1961-12-31); age 55-64 100% if FAGI <= $75k/$95k else capped at $20k",
        C_SUBTRACTIONS,
        &ss_deps,
        move |ctx| {
            let (tp_ss, _) = spouse_taxable_ss_share(ctx);
            let band = person_age_band(ctx, "us.taxpayer.dob", ret);
            ss_subtraction_for_person(ctx, tp_ss, band, "co.dr0104ad.l3.survivor_benefits", ret)
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l4",
        "Primary Taxpayer Pension/Annuity/IRA Subtraction",
        "min(taxpayer_pension, max(0, cap - co.dr0104ad.l3))",
        C_SUBTRACTIONS,
        &[
            "us.taxpayer.dob",
            "us.1099-r.*.**",
            "us.ira.taxpayer.taxable",
            "co.dr0104ad.l3",
            "co.dr0104ad.l4.death_beneficiary",
        ],
        move |ctx| {
            let band = person_age_band(ctx, "us.taxpayer.dob", ret);
            let pension = person_taxable_pension(ctx, "taxpayer");
            pension_subtraction_for_person(
                pension,
                ctx.get_money("co.dr0104ad.l3"),
                band,
                ctx.get_bool("co.dr0104ad.l4.death_beneficiary"),
                ret,
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l5",
        "Spouse Social Security Benefits Subtraction (MFJ)",
        "Same age/FAGI rule for spouse on MFJ",
        C_SUBTRACTIONS,
        &ss_deps,
        move |ctx| {
            if parse_status(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let (_, sp_ss) = spouse_taxable_ss_share(ctx);
            let band = person_age_band(ctx, "us.spouse.dob", ret);
            ss_subtraction_for_person(ctx, sp_ss, band, "co.dr0104ad.l5.survivor_benefits", ret)
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l6",
        "Spouse Pension/Annuity/IRA Subtraction (MFJ)",
        "min(spouse_pension, max(0, cap - co.dr0104ad.l5)) if MFJ",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "us.ira.spouse.taxable",
            "co.dr0104ad.l5",
            "co.dr0104ad.l6.death_beneficiary",
        ],
        move |ctx| {
            if parse_status(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let band = person_age_band(ctx, "us.spouse.dob", ret);
            let pension = person_taxable_pension(ctx, "spouse");
            pension_subtraction_for_person(
                pension,
                ctx.get_money("co.dr0104ad.l5"),
                band,
                ctx.get_bool("co.dr0104ad.l6.death_beneficiary"),
                ret,
            )
        },
    )?;

    boundary_money(
        g,
        "co.dr0104ad.l7",
        "Military Retirement Benefits (under age 55)",
        "co.dr0104ad.l7.military_retirement",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 7 military retirement under age 55 is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104ad.l10",
        "CollegeInvest / Colorado ABLE contribution subtraction",
        "co.dr0104ad.l10.collegeinvest_able",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 10 CollegeInvest/ABLE subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104ad.l11",
        "Railroad Retirement Benefits",
        "co.dr0104ad.l11.railroad_retirement",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 11 Railroad Retirement subtraction is outside Tier 1 scope",
    )?;

    let char_floor = p.other_subtractions.charitable_floor;
    money_line(
        g,
        "co.dr0104ad.l12",
        "Qualifying Charitable Contribution Subtraction",
        "$0 when charitable <= $500; Unsupported (co.charitable_subtraction_2026_pending) if > $500 or us.f1040.charity_non_itemizer > $0",
        C_SUBTRACTIONS,
        &[
            "us.f1040.itemizes",
            "co.dr0104ad.l12.charitable_contributions",
            "us.f1040.charity_non_itemizer",
        ],
        move |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let co_charity = ctx
                .get_money("co.dr0104ad.l12.charitable_contributions")
                .non_negative();
            let fed_non_itemizer = ctx
                .get_money("us.f1040.charity_non_itemizer")
                .non_negative();
            if co_charity > char_floor || fed_non_itemizer > Money::ZERO {
                ctx.emit_unsupported(
                    "Colorado DR 0104AD Line 12 non-itemizer charitable subtraction interacting with TY2026 IRC § 170(p) is guarded pending DR 0104AD (2026) release",
                    vec!["co.charitable_subtraction_2026_pending".into()],
                    Some(C_SUBTRACTIONS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    boundary_money(
        g,
        "co.dr0104ad.l21",
        "Other DR 0104AD Subtractions",
        "co.dr0104ad.l21.other_subtractions",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD other subtractions (Lines 8-9, 13-21) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104ad.l22",
        "Total subtractions from income",
        "sum(co.dr0104ad.l1..=l21)",
        C_SUBTRACTIONS,
        &[
            "co.dr0104ad.l1",
            "co.dr0104ad.l2",
            "co.dr0104ad.l3",
            "co.dr0104ad.l4",
            "co.dr0104ad.l5",
            "co.dr0104ad.l6",
            "co.dr0104ad.l7",
            "co.dr0104ad.l10",
            "co.dr0104ad.l11",
            "co.dr0104ad.l12",
            "co.dr0104ad.l21",
        ],
        |ctx| {
            ctx.get_money("co.dr0104ad.l1")
                + ctx.get_money("co.dr0104ad.l2")
                + ctx.get_money("co.dr0104ad.l3")
                + ctx.get_money("co.dr0104ad.l4")
                + ctx.get_money("co.dr0104ad.l5")
                + ctx.get_money("co.dr0104ad.l6")
                + ctx.get_money("co.dr0104ad.l7")
                + ctx.get_money("co.dr0104ad.l10")
                + ctx.get_money("co.dr0104ad.l11")
                + ctx.get_money("co.dr0104ad.l12")
                + ctx.get_money("co.dr0104ad.l21")
        },
    )?;

    money_line(
        g,
        "co.dr0104.l11",
        "Subtractions from DR 0104AD Line 22",
        "co.dr0104ad.l22",
        C_DR0104,
        &["co.dr0104ad.l22"],
        |ctx| ctx.get_money("co.dr0104ad.l22"),
    )?;

    money_line(
        g,
        "co.dr0104.l12",
        "Colorado Taxable Income",
        "max(0, co.dr0104.l10 - co.dr0104.l11)",
        C_DR0104,
        &["co.dr0104.l10", "co.dr0104.l11"],
        |ctx| (ctx.get_money("co.dr0104.l10") - ctx.get_money("co.dr0104.l11")).non_negative(),
    )?;

    // Form DR 0104PN (Part-Year Resident / Nonresident Tax Calculation)
    money_line(
        g,
        "co.dr0104pn.l32_fed",
        "Modified Federal Adjusted Gross Income",
        "fed_agi + (co.dr0104.l5 + l6 + l7 + l9) - (co.dr0104.l11 - co.dr0104ad.l12)",
        C_DR0104PN,
        &[
            "us.f1040.l11b",
            "us.f1040.l11a",
            "co.dr0104.l5",
            "co.dr0104.l6",
            "co.dr0104.l7",
            "co.dr0104.l9",
            "co.dr0104.l11",
            "co.dr0104ad.l12",
        ],
        |ctx| {
            let additions = ctx.get_money("co.dr0104.l5")
                + ctx.get_money("co.dr0104.l6")
                + ctx.get_money("co.dr0104.l7")
                + ctx.get_money("co.dr0104.l9");
            let subtractions = ctx.get_money("co.dr0104.l11") - ctx.get_money("co.dr0104ad.l12");
            fed_agi(ctx) + additions - subtractions
        },
    )?;

    let mut l33_co_deps = vec![
        "co.residency",
        "co.dr0104pn.co_wages",
        "co.dr0104pn.co_other_income",
        "co.dr0104pn.co_additions",
        "co.dr0104pn.co_subtractions",
        "us.f1040.l1z",
    ];
    l33_co_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_line(
        g,
        "co.dr0104pn.l33_co",
        "Modified Colorado Adjusted Gross Income",
        "co_wages + co_other_income + co_additions - co_subtractions for PY/NR ($0 for full-year)",
        C_DR0104PN,
        &l33_co_deps,
        |ctx| {
            let res = Residency::from_ctx(ctx);
            if !res.is_py_or_nr() {
                return Money::ZERO;
            }
            let co_wages = if !ctx.get("co.dr0104pn.co_wages").is_absent() {
                ctx.get_money("co.dr0104pn.co_wages").non_negative()
            } else {
                match res {
                    Residency::FullYear => Money::ZERO,
                    Residency::Nonresident => sum_state_w2_wages(ctx, "CO").non_negative(),
                    Residency::PartYear => {
                        if has_any_w2_state_code(ctx) {
                            sum_state_w2_wages(ctx, "CO").non_negative()
                        } else {
                            ctx.get_money("us.f1040.l1z").non_negative()
                        }
                    }
                }
            };
            co_wages
                + ctx.get_money("co.dr0104pn.co_other_income")
                + ctx.get_money("co.dr0104pn.co_additions").non_negative()
                - ctx.get_money("co.dr0104pn.co_subtractions").non_negative()
        },
    )?;

    node(
        g,
        "co.dr0104pn.l34",
        "Colorado apportionment percentage (6 decimals, uncapped)",
        "For PY/NR: round_6(max(0, l33_co) / l32_fed) uncapped; Full-year: 1.000000",
        C_DR0104PN,
        &["co.residency", "co.dr0104pn.l32_fed", "co.dr0104pn.l33_co"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Rate(Rate::ONE);
            }
            let l33 = ctx.get_money("co.dr0104pn.l33_co");
            if l33 <= Money::ZERO {
                return Value::Rate(Rate::ZERO);
            }
            let l32 = ctx.get_money("co.dr0104pn.l32_fed");
            if l32 <= Money::ZERO {
                ctx.emit_unsupported(
                    "Colorado DR 0104PN Line 34 apportionment with positive Colorado modified AGI and non-positive modified Federal AGI is outside Tier 2 scope",
                    vec!["co.dr0104pn.negative_modified_agi".into()],
                    Some(C_DR0104PN.into()),
                );
                return Value::Rate(Rate::ONE);
            }
            let ratio = compute_apportionment_ratio(
                l33,
                l32,
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: false,
                },
            );
            Value::Rate(ratio)
        },
    )?;

    // Tax, Credits, Prepayments, TABOR, Refund/Owed
    let flat_rate = p.tax_rate.flat_rate;
    let table_limit = p.tax_rate.tax_table_limit;
    money_line(
        g,
        "co.dr0104pn.l35",
        "Full-year Colorado tax before apportionment",
        "eval_co_tax(co.dr0104.l12)",
        C_DR0104PN,
        &["co.dr0104.l12"],
        move |ctx| eval_co_tax(ctx.get_money("co.dr0104.l12"), flat_rate, table_limit),
    )?;

    money_line(
        g,
        "co.dr0104pn.l36",
        "Apportioned Colorado tax",
        "round_dollars(co.dr0104pn.l35 * co.dr0104pn.l34) for PY/NR ($0 for full-year)",
        C_DR0104PN,
        &["co.residency", "co.dr0104pn.l35", "co.dr0104pn.l34"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("co.dr0104pn.l34").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("co.dr0104pn.l35"), ratio, true)
        },
    )?;

    money_line(
        g,
        "co.dr0104.l13",
        "Colorado Tax",
        "Full-year: co.dr0104pn.l35 (eval_co_tax); PY/NR: co.dr0104pn.l36",
        C_TAX,
        &[
            "co.residency",
            "co.dr0104.l12",
            "co.dr0104pn.l35",
            "co.dr0104pn.l36",
        ],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("co.dr0104pn.l36")
            } else {
                ctx.get_money("co.dr0104pn.l35")
            }
        },
    )?;

    money_line(
        g,
        "co.dr0104.l14",
        "Colorado Alternative Minimum Tax (DR 0104AMT)",
        "$0 in Tier 1 (Unsupported if federal AMT applies)",
        C_DR0104,
        &["us.sch2.l2", "co.dr0104.l14.amt_input"],
        |ctx| {
            if !ctx.get_money("us.sch2.l2").is_zero()
                || !ctx.get_money("co.dr0104.l14.amt_input").is_zero()
            {
                ctx.emit_unsupported(
                    "Colorado Alternative Minimum Tax (DR 0104AMT, Line 14) is outside Tier 1 scope",
                    vec!["co.dr0104.l14".into()],
                    Some(C_DR0104.into()),
                );
            }
            Money::ZERO
        },
    )?;

    boundary_money(
        g,
        "co.dr0104.l15",
        "Recapture of prior year credits",
        "co.dr0104.l15.recapture",
        C_DR0104,
        "Colorado DR 0104 Line 15 credit recapture is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l16",
        "Subtotal tax",
        "co.dr0104.l13 + co.dr0104.l14 + co.dr0104.l15",
        C_DR0104,
        &["co.dr0104.l13", "co.dr0104.l14", "co.dr0104.l15"],
        |ctx| {
            ctx.get_money("co.dr0104.l13")
                + ctx.get_money("co.dr0104.l14")
                + ctx.get_money("co.dr0104.l15")
        },
    )?;

    // Form DR 0104CR Part II (Credit for Tax Paid to Another State)
    money_line(
        g,
        "co.dr0104cr.l28",
        "Tax base for Part II OSTC",
        "co.dr0104.l13 + co.dr0104.l14",
        C_DR0104CR_OSTC,
        &["co.dr0104.l13", "co.dr0104.l14"],
        |ctx| ctx.get_money("co.dr0104.l13") + ctx.get_money("co.dr0104.l14"),
    )?;

    money_line(
        g,
        "co.dr0104cr.l30",
        "Total modified Colorado AGI",
        "co.dr0104pn.l32_fed.non_negative()",
        C_DR0104CR_OSTC,
        &["co.dr0104pn.l32_fed"],
        |ctx| ctx.get_money("co.dr0104pn.l32_fed").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104cr.l29",
        "Modified Colorado AGI from other state",
        "Eligible co.ostc.qualifying_income capped at co.dr0104cr.l30 ($0 if ineligible)",
        C_DR0104CR_OSTC,
        &[
            "co.residency",
            "co.other_state_credit_claimed",
            "co.ostc.other_state",
            "co.ostc.is_local_or_foreign",
            "co.ostc.qualifying_income",
            "co.dr0104cr.l30",
        ],
        |ctx| {
            if !ctx.get_bool("co.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("co.ostc.qualifying_income")
                .non_negative()
                .min(ctx.get_money("co.dr0104cr.l30"))
        },
    )?;

    node(
        g,
        "co.dr0104cr.l31",
        "Other-state income percentage (6 decimals, capped at 100%)",
        "clamp_unit(round_6(co.dr0104cr.l29 / co.dr0104cr.l30))",
        C_DR0104CR_OSTC,
        &["co.dr0104cr.l29", "co.dr0104cr.l30"],
        |ctx| {
            let ratio = compute_apportionment_ratio(
                ctx.get_money("co.dr0104cr.l29"),
                ctx.get_money("co.dr0104cr.l30"),
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            );
            Value::Rate(ratio)
        },
    )?;

    money_line(
        g,
        "co.dr0104cr.l32",
        "Colorado tax limit for other state",
        "round_dollars(co.dr0104cr.l28 * co.dr0104cr.l31)",
        C_DR0104CR_OSTC,
        &["co.dr0104cr.l28", "co.dr0104cr.l31"],
        |ctx| {
            let ratio = ctx.get_rate("co.dr0104cr.l31").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("co.dr0104cr.l28"), ratio, true)
        },
    )?;

    money_line(
        g,
        "co.dr0104cr.l33",
        "Other state tax liability",
        "max(0, co.ostc.tax_paid) ($0 if ineligible)",
        C_DR0104CR_OSTC,
        &[
            "co.residency",
            "co.other_state_credit_claimed",
            "co.ostc.other_state",
            "co.ostc.is_local_or_foreign",
            "co.ostc.tax_paid",
        ],
        |ctx| {
            if !ctx.get_bool("co.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("co.ostc.tax_paid").non_negative()
        },
    )?;

    money_line(
        g,
        "co.dr0104cr.l34",
        "Allowable Credit for Tax Paid to Another State",
        "min(co.dr0104cr.l32, co.dr0104cr.l33) for full-year residents; $0 with Error/Unsupported if ineligible",
        C_DR0104CR_OSTC,
        &[
            "co.residency",
            "co.other_state_credit_claimed",
            "co.ostc.other_state",
            "co.ostc.is_local_or_foreign",
            "co.dr0104cr.l28",
            "co.dr0104cr.l29",
            "co.dr0104cr.l30",
            "co.dr0104cr.l32",
            "co.dr0104cr.l33",
        ],
        |ctx| {
            if !ctx.get_bool("co.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            match elig.residency {
                Residency::Nonresident => {
                    ctx.emit_error(
                        "Colorado DR 0104CR Part II credit for tax paid to another state is not available to nonresidents",
                        vec![
                            "co.other_state_credit_claimed".into(),
                            "co.residency".into(),
                        ],
                        Some(C_DR0104CR_OSTC.into()),
                    );
                    return Money::ZERO;
                }
                Residency::PartYear => {
                    ctx.emit_unsupported(
                        "Colorado part-year residents claiming DR 0104CR Part II credit for tax paid to another state require dual-residency overlap verification",
                        vec!["co.ostc.part_year_requires_dual_resident_verification".into()],
                        Some(C_DR0104CR_OSTC.into()),
                    );
                    return Money::ZERO;
                }
                Residency::FullYear => {}
            }
            if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                let mut ids = vec!["co.other_state_credit_claimed".into()];
                if elig.local_or_foreign_flag {
                    ids.push("co.ostc.is_local_or_foreign".into());
                }
                if elig.territory_or_foreign_code {
                    ids.push("co.ostc.other_state".into());
                }
                ctx.emit_error(
                    "Colorado DR 0104CR Part II applies only to income taxes paid to another U.S. state or D.C., not local, county, foreign, or U.S. territory taxes",
                    ids,
                    Some(C_DR0104CR_OSTC.into()),
                );
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "Colorado DR 0104CR Part II does not allow a credit for {} because it does not impose a qualifying individual income tax",
                        elig.other_state
                    ),
                    vec![
                        "co.ostc.other_state".into(),
                        "co.other_state_credit_claimed".into(),
                    ],
                    Some(C_DR0104CR_OSTC.into()),
                );
            }
            if elig.is_blocked() {
                return Money::ZERO;
            }

            let ostc = eval_proportional_ostc(
                ctx.get_money("co.dr0104cr.l29"),
                ctx.get_money("co.dr0104cr.l30"),
                ctx.get_money("co.dr0104cr.l28"),
                ctx.get_money("co.dr0104cr.l33"),
                OstcRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    round_credit_to_dollars: true,
                },
            );
            ostc.credit
        },
    )?;

    money_line(
        g,
        "co.dr0104cr.l65",
        "Total Nonrefundable Credits (DR 0104CR Line 65)",
        "co.dr0104cr.l34",
        C_DR0104CR_OSTC,
        &["co.dr0104cr.l34"],
        |ctx| ctx.get_money("co.dr0104cr.l34"),
    )?;

    money_line(
        g,
        "co.dr0104.l17",
        "Nonrefundable credits (DR 0104CR)",
        "min(co.dr0104.l16, co.dr0104cr.l65) (Unsupported for other nonrefundable credits)",
        C_CREDITS,
        &[
            "co.dr0104.l16",
            "co.dr0104cr.l65",
            "co.dr0104.l17.nonrefundable_credits",
        ],
        |ctx| {
            if !ctx
                .get_money("co.dr0104.l17.nonrefundable_credits")
                .is_zero()
            {
                ctx.emit_unsupported(
                    "Colorado DR 0104CR nonrefundable credits other than Part II OSTC are outside Tier 2 scope",
                    vec!["co.dr0104.l17.nonrefundable_credits".into()],
                    Some(C_CREDITS.into()),
                );
            }
            ctx.get_money("co.dr0104cr.l65")
                .min(ctx.get_money("co.dr0104.l16"))
                .non_negative()
        },
    )?;

    money_line(
        g,
        "co.dr0104.l21",
        "Net Income Tax",
        "max(0, co.dr0104.l16 - co.dr0104.l17)",
        C_DR0104,
        &["co.dr0104.l16", "co.dr0104.l17"],
        |ctx| (ctx.get_money("co.dr0104.l16") - ctx.get_money("co.dr0104.l17")).non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l22",
        "Repayment of credit (DR 0619)",
        "co.dr0104.l22.repayment",
        C_DR0104,
        "Colorado DR 0619 credit repayment (Line 22) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l23",
        "Net Tax and Required Repayment",
        "co.dr0104.l21 + co.dr0104.l22",
        C_DR0104,
        &["co.dr0104.l21", "co.dr0104.l22"],
        |ctx| ctx.get_money("co.dr0104.l21") + ctx.get_money("co.dr0104.l22"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "co.dr0104.l24",
        "Colorado Income Tax Withheld",
        "sum_state_w2_withholding(CO) + sum_state_1099_withholding(CO)",
        C_DR0104,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "CO") + sum_state_1099_withholding(ctx, "CO"),
    )?;

    money_line(
        g,
        "co.dr0104.l25",
        "Prior-year Estimated Tax Carryforward",
        "co.prior_year_carryforward",
        C_DR0104,
        &["co.prior_year_carryforward"],
        |ctx| ctx.get_money("co.prior_year_carryforward").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l26",
        "Quarterly Estimated Payments",
        "co.estimated_payments",
        C_DR0104,
        &["co.estimated_payments"],
        |ctx| ctx.get_money("co.estimated_payments").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l27",
        "Extension Payment (DR 0158)",
        "co.extension_payment",
        C_DR0104,
        &["co.extension_payment"],
        |ctx| ctx.get_money("co.extension_payment").non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l28",
        "Other prepayments and refundable credits (DR 0104CR)",
        "co.dr0104.l28.refundable_credits",
        C_CREDITS,
        "Colorado refundable credits (DR 0104CR) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l33",
        "Subtotal payments and credits",
        "l24 + l25 + l26 + l27 + l28",
        C_DR0104,
        &[
            "co.dr0104.l24",
            "co.dr0104.l25",
            "co.dr0104.l26",
            "co.dr0104.l27",
            "co.dr0104.l28",
        ],
        |ctx| {
            ctx.get_money("co.dr0104.l24")
                + ctx.get_money("co.dr0104.l25")
                + ctx.get_money("co.dr0104.l26")
                + ctx.get_money("co.dr0104.l27")
                + ctx.get_money("co.dr0104.l28")
        },
    )?;

    money_line(
        g,
        "co.dr0104.l34",
        "Federal Adjusted Gross Income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_TABOR,
        &["us.f1040.l11b", "us.f1040.l11a"],
        fed_agi,
    )?;

    money_line(
        g,
        "co.dr0104.l35",
        "Nontaxable Social Security Income",
        "max(0, us.f1040.l6a - us.f1040.l6b)",
        C_TABOR,
        &["us.f1040.l6a", "us.f1040.l6b"],
        |ctx| (ctx.get_money("us.f1040.l6a") - ctx.get_money("us.f1040.l6b")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l36",
        "Nontaxable interest from state and local bonds",
        "co.dr0104.l36.nontaxable_muni_bond_interest",
        C_TABOR,
        &["co.dr0104.l36.nontaxable_muni_bond_interest"],
        |ctx| {
            ctx.get_money("co.dr0104.l36.nontaxable_muni_bond_interest")
                .non_negative()
        },
    )?;

    money_line(
        g,
        "co.dr0104.l37",
        "Modified AGI for TABOR amount",
        "co.dr0104.l34 + co.dr0104.l35 + co.dr0104.l36",
        C_TABOR,
        &["co.dr0104.l34", "co.dr0104.l35", "co.dr0104.l36"],
        |ctx| {
            (ctx.get_money("co.dr0104.l34")
                + ctx.get_money("co.dr0104.l35")
                + ctx.get_money("co.dr0104.l36"))
            .non_negative()
        },
    )?;

    money_line(
        g,
        "co.dr0104.l38",
        "TABOR State Sales Tax Refund",
        "$0 placeholder pending Book 104 (2026) / official 2026 TABOR determination (emits Info co.tabor_2026_pending)",
        C_TABOR,
        &["co.residency", "co.dr0104.tabor_opt_out"],
        |ctx| {
            let is_resident = matches!(
                ctx.get_str("co.residency"),
                None | Some("" | "full_year_resident")
            );
            if is_resident && !ctx.get_bool("co.dr0104.tabor_opt_out") {
                ctx.emit_info(
                    "TY2026 Colorado TABOR State Sales Tax Refund (DR 0104 Line 38) is set to $0 pending Book 104 (2026) and official FY2025-26 TABOR revenue determination.",
                    vec!["co.tabor_2026_pending".into()],
                    Some(C_TABOR.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "co.dr0104.l39",
        "Sum of lines 33 and 38",
        "co.dr0104.l33 + co.dr0104.l38",
        C_DR0104,
        &["co.dr0104.l33", "co.dr0104.l38"],
        |ctx| ctx.get_money("co.dr0104.l33") + ctx.get_money("co.dr0104.l38"),
    )?;

    money_line(
        g,
        "co.dr0104.l40",
        "Overpayment",
        "max(0, co.dr0104.l39 - co.dr0104.l23)",
        C_DR0104,
        &["co.dr0104.l39", "co.dr0104.l23"],
        |ctx| (ctx.get_money("co.dr0104.l39") - ctx.get_money("co.dr0104.l23")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l41",
        "Estimated Tax Carryforward to 2027",
        "min(l40, co.dr0104.l41.apply_to_estimated_tax)",
        C_DR0104,
        &["co.dr0104.l40", "co.dr0104.l41.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("co.dr0104.l40").min(
                ctx.get_money("co.dr0104.l41.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104.l42",
        "Refund",
        "co.dr0104.l40 - co.dr0104.l41",
        C_DR0104,
        &["co.dr0104.l40", "co.dr0104.l41"],
        |ctx| (ctx.get_money("co.dr0104.l40") - ctx.get_money("co.dr0104.l41")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l43",
        "Net Tax Due",
        "max(0, co.dr0104.l23 - co.dr0104.l39)",
        C_DR0104,
        &["co.dr0104.l23", "co.dr0104.l39"],
        |ctx| (ctx.get_money("co.dr0104.l23") - ctx.get_money("co.dr0104.l39")).non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l44",
        "Delinquent penalty and interest",
        "co.dr0104.l44.penalties",
        C_DR0104,
        "Colorado DR 0104 Lines 44-46 penalties and interest are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l47",
        "Amount You Owe",
        "If l43 > 0: l43 + l44; else max(0, l44 - l42)",
        C_DR0104,
        &["co.dr0104.l43", "co.dr0104.l44", "co.dr0104.l42"],
        |ctx| {
            let l43 = ctx.get_money("co.dr0104.l43");
            let l44 = ctx.get_money("co.dr0104.l44");
            if l43 > Money::ZERO {
                l43 + l44
            } else {
                (l44 - ctx.get_money("co.dr0104.l42")).non_negative()
            }
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "co.summary.agi",
        "Colorado Federal AGI Reference",
        "co.dr0104.l34",
        C_DR0104,
        &["co.dr0104.l34"],
        |ctx| ctx.get_money("co.dr0104.l34"),
    )?;
    money_line(
        g,
        "co.summary.taxable_income",
        "Colorado Taxable Income",
        "co.dr0104.l12",
        C_DR0104,
        &["co.dr0104.l12"],
        |ctx| ctx.get_money("co.dr0104.l12"),
    )?;
    money_line(
        g,
        "co.summary.total_tax",
        "Colorado Total Tax",
        "co.dr0104.l23",
        C_DR0104,
        &["co.dr0104.l23"],
        |ctx| ctx.get_money("co.dr0104.l23"),
    )?;
    money_line(
        g,
        "co.summary.refund_or_owed",
        "Colorado Refund or Amount Owed",
        "co.dr0104.l39 - co.dr0104.l23",
        C_DR0104,
        &["co.dr0104.l39", "co.dr0104.l23"],
        |ctx| ctx.get_money("co.dr0104.l39") - ctx.get_money("co.dr0104.l23"),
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
        let (mut graph, interview) = crate::cached_fed_state_graph("co", module().as_ref());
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
    fn params_load_and_verify_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("4.4").unwrap());
        assert_eq!(p.tax_rate.tax_table_limit, Money::from_dollars(50_000));
        assert_eq!(
            p.retirement_subtractions.age_55_cutoff_born_before,
            "1972-01-01"
        );
        assert_eq!(
            p.retirement_subtractions.age_65_cutoff_born_before,
            "1962-01-01"
        );
        assert!(p.tabor_refund.pending_2026);
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_and_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("co.dr0104", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Example 1: Single, FTI $58,900 -> 4.4% = $2,592; Info co.tabor_2026_pending emitted
        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(75_000)));
        g.set_value("us.f1040.l15", Value::Money(Money::from_dollars(58_900)));
        g.set_value("us.w2.0.box15", Value::Text("CO".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(2_500)));
        assert_eq!(
            g.get_value("co.dr0104.l13").as_money(),
            Some(Money::from_dollars(2_592))
        );
        assert_eq!(g.get_value("co.dr0104.l38").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("co.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(-92))
        );
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Info && d.ids.iter().any(|id| id == "co.tabor_2026_pending")
        }));

        // Signed negative FTI preserved on co.dr0104.l1, co.dr0104.l12 floored at $0
        g.set_value("us.f1040.l15", Value::Money(Money::from_dollars(-5_000)));
        assert_eq!(
            g.get_value("co.dr0104.l1").as_money(),
            Some(Money::from_dollars(-5_000))
        );
        assert_eq!(g.get_value("co.dr0104.l12").as_money(), Some(Money::ZERO));

        // High-income FAGI > $300k triggers co.deduction_addback_2026_pending
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(350_000)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "co.deduction_addback_2026_pending")
        }));
    }

    #[test]
    fn co_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/co/co-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-mfj-treasury.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-senior-retirement.toml"),
                vec![],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2026/co/co-high-earner-addback-boundary.toml"
                ),
                vec!["co.deduction_addback_2026_pending".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-charity-170p-boundary.toml"),
                vec!["co.charitable_subtraction_2026_pending".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-part-year-uncapped-ratio.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/co/co-resident-ostc-ny.toml"),
                vec![],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let is_resident = matches!(
                graph.get_value("co.residency").as_str(),
                None | Some("" | "full_year_resident")
            );
            if is_resident {
                assert!(
                    diags.iter().any(|d| {
                        d.severity == Severity::Info
                            && d.ids.iter().any(|id| id == "co.tabor_2026_pending")
                    }),
                    "missing co.tabor_2026_pending Info diagnostic in {}",
                    scenario.meta.id
                );
            }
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

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_co_graph() -> Graph {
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
        assert!(form_ids.contains(&"co.dr0104".to_string()));
        assert!(form_ids.contains(&"co.dr0104ad".to_string()));
        assert!(form_ids.contains(&"co.dr0104pn".to_string()));
        assert!(form_ids.contains(&"co.dr0104cr".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "co.residency",
            "co.nr.joint_mixed_residency",
            "co.dr0104pn.co_wages",
            "co.dr0104pn.co_other_income",
            "co.dr0104pn.co_additions",
            "co.dr0104pn.co_subtractions",
            "co.other_state_credit_claimed",
            "co.ostc.other_state",
            "co.ostc.qualifying_income",
            "co.ostc.tax_paid",
            "co.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_co_graph();
        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("co.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("co"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"co.dr0104pn.co_wages"));
        assert!(!fy_facts.contains(&"co.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"co.ostc.is_local_or_foreign"));

        g.set_value("co.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("co"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"co.dr0104pn.co_wages"));
        assert!(nr_facts.contains(&"co.dr0104pn.co_other_income"));
        assert!(nr_facts.contains(&"co.dr0104pn.co_additions"));
        assert!(nr_facts.contains(&"co.dr0104pn.co_subtractions"));
        assert!(nr_facts.contains(&"co.nr.joint_mixed_residency"));

        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("co.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("co"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"co.ostc.is_local_or_foreign"));
    }

    #[test]
    fn phase2_worked_example_1_nonresident_zero_co_source() {
        let mut g = setup_co_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("co.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.f1040.l15", Value::Money(d(83_900)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(
            g.get_value("co.dr0104pn.l33_co").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g.get_value("co.dr0104pn.l34").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("co.dr0104.l13").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("co.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_2_nonresident_mixed_tx_and_co_w2() {
        let mut g = setup_co_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("co.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.f1040.l15", Value::Money(d(83_900)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("CO".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box17", Value::Money(d(1_500)));

        assert_eq!(g.get_value("co.dr0104.l12").as_money(), Some(d(83_900)));
        assert_eq!(g.get_value("co.dr0104pn.l35").as_money(), Some(d(3_692)));
        assert_eq!(
            g.get_value("co.dr0104pn.l34").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(g.get_value("co.dr0104pn.l36").as_money(), Some(d(1_477)));
        assert_eq!(g.get_value("co.dr0104.l13").as_money(), Some(d(1_477)));
        assert_eq!(
            g.get_value("co.summary.total_tax").as_money(),
            Some(d(1_477))
        );
        assert_eq!(
            g.get_value("co.summary.refund_or_owed").as_money(),
            Some(d(23))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn phase2_worked_example_3_part_year_uncapped_ratio_and_edge_cases() {
        let mut g = setup_co_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("co.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g.set_value("us.f1040.l15", Value::Money(d(33_900)));
        g.set_value("us.w2.0.box15", Value::Text("CO".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("co.dr0104pn.co_wages", Value::Money(d(60_000)));
        g.set_value("co.dr0104pn.co_other_income", Value::Money(Money::ZERO));

        assert_eq!(g.get_value("co.dr0104pn.l35").as_money(), Some(d(1_489)));
        assert_eq!(
            g.get_value("co.dr0104pn.l32_fed").as_money(),
            Some(d(50_000))
        );
        assert_eq!(
            g.get_value("co.dr0104pn.l33_co").as_money(),
            Some(d(60_000))
        );
        assert_eq!(
            g.get_value("co.dr0104pn.l34").as_rate(),
            Some(Rate::decimal("1.200000").unwrap())
        );
        assert_eq!(g.get_value("co.dr0104.l13").as_money(), Some(d(1_787)));
        assert_eq!(
            g.get_value("co.summary.total_tax").as_money(),
            Some(d(1_787))
        );

        // Part-year fallback when NO W-2 has state code: defaults to us.f1040.l1z
        let mut g_nostate = setup_co_graph();
        g_nostate.set_value("us.filing_status", Value::Enum("single".into()));
        g_nostate.set_value("co.residency", Value::Enum("part_year_resident".into()));
        g_nostate.set_value("us.f1040.l1z", Value::Money(d(45_000)));
        g_nostate.set_value("us.f1040.l11b", Value::Money(d(45_000)));
        assert_eq!(
            g_nostate.get_value("co.dr0104pn.l33_co").as_money(),
            Some(d(45_000))
        );

        // Negative Modified CO AGI floors ratio at 0.000000
        g_nostate.set_value("co.dr0104pn.co_other_income", Value::Money(d(-60_000)));
        assert_eq!(
            g_nostate.get_value("co.dr0104pn.l33_co").as_money(),
            Some(d(-15_000))
        );
        assert_eq!(
            g_nostate.get_value("co.dr0104pn.l34").as_rate(),
            Some(Rate::ZERO)
        );

        // Positive CO Modified AGI with non-positive Modified FAGI triggers Unsupported guard
        g_nostate.set_value("co.dr0104pn.co_other_income", Value::Money(Money::ZERO));
        g_nostate.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(
            g_nostate.get_value("co.dr0104pn.l32_fed").as_money(),
            Some(d(-5_000))
        );
        assert_eq!(
            g_nostate.get_value("co.dr0104pn.l34").as_rate(),
            Some(Rate::ONE)
        );
        assert!(g_nostate.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "co.dr0104pn.negative_modified_agi")
        }));
    }

    #[test]
    fn phase2_worked_example_4_resident_ostc_ny_and_precision() {
        let mut g = setup_co_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.f1040.l15", Value::Money(d(83_900)));
        g.set_value("co.other_state_credit_claimed", Value::Bool(true));
        g.set_value("co.ostc.other_state", Value::Text("NY".into()));
        g.set_value("co.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("co.ostc.tax_paid", Value::Money(d(2_500)));

        assert_eq!(g.get_value("co.dr0104.l13").as_money(), Some(d(3_692)));
        assert_eq!(
            g.get_value("co.dr0104cr.l31").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(g.get_value("co.dr0104cr.l32").as_money(), Some(d(1_477)));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(d(1_477)));
        assert_eq!(g.get_value("co.dr0104.l17").as_money(), Some(d(1_477)));
        assert_eq!(
            g.get_value("co.summary.total_tax").as_money(),
            Some(d(2_215))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 6-decimal ROUND_HALF_UP check: 20,000 / 30,000 -> 0.666667
        g.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g.set_value("co.ostc.qualifying_income", Value::Money(d(20_000)));
        assert_eq!(
            g.get_value("co.dr0104cr.l31").as_rate(),
            Some(Rate::new(666_667, 1_000_000))
        );

        // Clearing co.other_state_credit_claimed = false resets credit cleanly
        g.set_value("co.other_state_credit_claimed", Value::Bool(false));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("co.dr0104.l17").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("co.summary.total_tax").as_money(),
            Some(d(3_692))
        );
    }

    #[test]
    fn ostc_nonresident_part_year_local_foreign_and_no_tax_guards() {
        let mut g = setup_co_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.f1040.l15", Value::Money(d(83_900)));
        g.set_value("co.other_state_credit_claimed", Value::Bool(true));
        g.set_value("co.ostc.other_state", Value::Text("NY".into()));
        g.set_value("co.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("co.ostc.tax_paid", Value::Money(d(2_500)));

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("co.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "co.other_state_credit_claimed")
        }));

        // Part-year resident claiming OSTC emits Unsupported + $0
        g.set_value("co.residency", Value::Enum("part_year_resident".into()));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "co.ostc.part_year_requires_dual_resident_verification")
        }));

        // Full-year resident with local/foreign tax emits Error + $0
        g.set_value("co.residency", Value::Enum("full_year_resident".into()));
        g.set_value("co.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "co.ostc.is_local_or_foreign")
        }));

        // Territory code (PR) emits Error + $0
        g.set_value("co.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("co.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "co.ostc.other_state")
        }));

        // No-income-tax state (TX) emits Error + $0
        g.set_value("co.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "co.ostc.other_state")
        }));

        // DC is allowed
        g.set_value("co.ostc.other_state", Value::Text("DC".into()));
        assert_eq!(g.get_value("co.dr0104cr.l34").as_money(), Some(d(1_477)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn joint_mixed_residency_and_incremental_toggle_parity() {
        let mut g_inc = setup_co_graph();
        g_inc.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_inc.set_value("co.residency", Value::Enum("part_year_resident".into()));
        g_inc.set_value("co.nr.joint_mixed_residency", Value::Bool(true));
        assert!(g_inc.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "co.nr.joint_mixed_residency")
        }));
        g_inc.set_value("co.nr.joint_mixed_residency", Value::Bool(false));

        // Toggle residency and OSTC incrementally and assert exact parity with recompute_all
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_inc.set_value("us.f1040.l15", Value::Money(d(83_900)));
        g_inc.set_value("us.w2.0.box15", Value::Text("CO".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g_inc.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_inc.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        for res in [
            "full_year_resident",
            "part_year_resident",
            "nonresident",
            "full_year_resident",
        ] {
            g_inc.set_value("co.residency", Value::Enum(res.into()));
            let mut g_full = g_inc.clone();
            g_full.recompute_all();
            assert_eq!(
                g_inc.get_value("co.dr0104.l13"),
                g_full.get_value("co.dr0104.l13")
            );
            assert_eq!(
                g_inc.get_value("co.summary.total_tax"),
                g_full.get_value("co.summary.total_tax")
            );
            assert!(
                !g_inc
                    .get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // Nonresident with full CO source: 0 < nr <= resident
        g_inc.set_value("us.w2.1.box15", Value::Text("CO".into()));
        g_inc.set_value("co.residency", Value::Enum("full_year_resident".into()));
        let resident_tax = g_inc.get_value("co.summary.total_tax").as_money().unwrap();
        g_inc.set_value("co.residency", Value::Enum("nonresident".into()));
        let nr_tax = g_inc.get_value("co.summary.total_tax").as_money().unwrap();
        assert!(nr_tax > Money::ZERO && nr_tax <= resident_tax);
    }
}
