//! Nebraska tax year 2026 module (`ne` — Form 1040N, Schedule I, Schedule II, and Schedule III).
//!
//! Implements Tier 1 full-year resident core and Tier 2 PY/NR + OSTC expansion per
//! `research/specs/2026/ne/resident.md`, `research/specs/2026/ne/phase2.md`, and
//! `crates/t4a-states-2026/params/ne.toml`:
//! - Federal AGI (`us.f1040.l11b`, fallback `l11a`) starting point (`Form 1040N Line 5`)
//! - Nebraska standard deduction (`$8,850` / `$17,700` / `$12,950` + age 65+/blind `$2,050`/
//!   `$1,700`, dependent cap `min(us.std_deduction.total, chart)`) vs. Nebraska itemized deductions
//!   (`us.scha.l18 - us.scha.l5a` state/local income tax unless `us.scha.sales_tax_election`),
//!   taking `max(std, ne_itemized)` (`Line 10`)
//! - Renumbered 2026 Schedule I additions (`Line 15` total, incl. non-NE muni interest `Line 3`)
//!   and subtractions (state refund `Line 16`, U.S. government obligations `Lines 17–19`, 100% Social
//!   Security exemption `Line 34`, total `Line 49`)
//! - TY2026 LB 754 progressive brackets (`2.46% / 3.51% / 4.55%`, `Line 15`)
//! - Schedule III (`ne.sch3.*`) partial-year resident and nonresident tax-base-then-prorate
//!   computation (`Lines 1–14` everywhere, `$176` exemption credit on `Sch III Line 7` prior to
//!   5-decimal `Line 4` apportionment, `Form 1040N Line 18 = $0` for PY/NR, and prorated `10%` NE
//!   EIC for partial-year residents only on `Sch III Lines 11–12` -> `Line 44`; `$0` for NR)
//! - Schedule II (`ne.sch2.*`) full-year-resident-only credit for income tax paid to another U.S.
//!   state, D.C., or political subdivision (`5-decimal` `Line 3` ratio; `Error` + `$0` for PY/NR,
//!   foreign taxes, or no-income-tax states)
//! - `Line 35` Federal Tax Liability Worksheet cap when net AGI adjustments `< $5,000`
//! - Nebraska W-2 / 1099 / W-2G withholding (`Lines 36–37`), estimated payments (`Line 40`),
//!   shifted Lines `54–65` (`Line 54` total payments, `Line 59` use tax, `Lines 60–64` due/refund)
//! - Explicit `Unsupported` scope guard (`ne.scope`) for `ne.nr.mixed_spousal_residency`, `Line 16`
//!   other tax, `Form 2441N`, `Form PTC`, Line 52 Adoption Tax Credit, OBBBA `l13–l14`/`l47–l48`,
//!   and `ne.unsupported.*`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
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

/// The Nebraska TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ne.toml");

const RATIO_DECIMAL_PLACES: u32 = 5;

const CITE_F1040N: &str =
    "nedor.f1040n.2026 pp.1-3; nedor.f1040nes.2026 pp.4-6; nedor.booklet.2025 baseline";
const CITE_SCH1: &str =
    "nedor.schs.2026 pp.1-2; ne-leg.nrs77-2716.2026; nedor.booklet.2025 pp.24-27 baseline";
const CITE_SCH2: &str =
    "nedor.schs.2026 p.3; nedor.f1040n.2026 p.2 Line 19; nedor.booklet.2025 pp.14, 29 baseline";
const CITE_SCH3: &str = "nedor.schs.2026 p.4; nedor.f1040n.2026 pp.1-2 Lines 15, 18, 44; nedor.booklet.2025 pp.12-15, 18, 30-32 baseline";
const CITE_SCOPE: &str =
    "nedor.f1040n.2026 pp.1-3; nedor.schs.2026 pp.1-4; nedor.booklet.2025 pp.6-22, 29-32 baseline";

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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalExemptionCreditParams {
    pub source: String,
    pub note: String,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherTaxParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub lump_sum_and_early_dist_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildCareCreditParams {
    pub source: String,
    pub note: String,
    pub agi_refundable_cutoff: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub nonrefundable_rate_above_cutoff: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConformityParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    pub federal_tax_liability_cap_max_net_adj: Money,
    pub college_529_limit_other: Money,
    pub college_529_limit_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub state_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2026 Nebraska tax parameters from `params/ne.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub personal_exemption_credit: PersonalExemptionCreditParams,
    pub other_tax: OtherTaxParams,
    pub eitc: EitcParams,
    pub child_care_credit: ChildCareCreditParams,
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
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ne.toml"))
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

fn rate_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Rate + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Rate(compute(ctx))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
    Unrecognized,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ne.residency").map(str::trim) {
            None | Some("" | "full_year_resident") => Self::FullYear,
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            Some(_) => Self::Unrecognized,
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

fn total_w2_or_earned_wages(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l1z").is_absent() {
        ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
    } else {
        ctx.sum_money("us.w2.*.box1").non_negative().round_dollars()
    }
}

fn effective_ne_wages(ctx: &EvalContext) -> Money {
    let res = Residency::from_ctx(ctx);
    if !res.is_py_or_nr() {
        return Money::ZERO;
    }
    if !ctx.get("ne.sch3.ne_wages").is_absent() {
        return ctx
            .get_money("ne.sch3.ne_wages")
            .non_negative()
            .round_dollars();
    }
    match res {
        Residency::Nonresident => sum_state_w2_wages(ctx, "NE").non_negative().round_dollars(),
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "NE").non_negative().round_dollars()
            } else {
                total_w2_or_earned_wages(ctx)
            }
        }
        Residency::FullYear | Residency::Unrecognized => Money::ZERO,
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
            .get_str("ne.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let is_foreign = ctx.get_bool("ne.ostc.is_foreign");
        // Foreign countries/provinces and non-state territories do not qualify on Schedule II;
        // political subdivisions (city/county/school district taxes) within U.S. states DO qualify.
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "NE"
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
        self.residency != Residency::FullYear
            || self.is_foreign
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

fn ne_everywhere_adj_agi(ctx: &EvalContext) -> Money {
    ctx.get_money("ne.f1040n.l5") + ctx.get_money("ne.f1040n.l12") - ctx.get_money("ne.f1040n.l13")
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
    .round_dollars()
}

fn is_age_65_plus(ctx: &EvalContext, person: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid aged_born_before date");
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob < cutoff)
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

/// Nebraska TY2026 [`StateModule`] (`Form 1040N`).
#[derive(Debug, Clone, Default)]
pub struct Nebraska2026;

impl StateModule for Nebraska2026 {
    fn state_code(&self) -> &str {
        "ne"
    }

    fn display_name(&self) -> &str {
        "Nebraska"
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
        Some("ne.f1040n")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ne.f1040n",
                "Form 1040N — Nebraska Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ne.sch1",
                "Form 1040N Schedule I — Nebraska Adjustments to Income",
            ),
            StateFormMeta::new(
                "ne.sch2",
                "Form 1040N Schedule II — Credit for Tax Paid to Another State (Full-Year Residents Only)",
            ),
            StateFormMeta::new(
                "ne.sch3",
                "Form 1040N Schedule III — Computation of Nebraska Tax for Partial-Year Residents and Nonresidents Only",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ne.summary.total_tax".into()),
            refund_or_owed_line: Some("ne.summary.refund_or_owed".into()),
            agi_line: Some("ne.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 1040N template wiring.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let refund = graph
            .get_value("ne.f1040n.l64")
            .as_money()
            .unwrap_or(Money::ZERO);
        let due = graph
            .get_value("ne.f1040n.l60")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses carried from nedor.booklet.2025 PDF p.36 pending 2026 Booklet release.
        let mailing_address = if refund > Money::ZERO {
            vec![
                "Nebraska Department of Revenue".into(),
                "PO Box 98912".into(),
                "Lincoln, NE 68509-8912".into(),
            ]
        } else {
            vec![
                "Nebraska Department of Revenue".into(),
                "PO Box 98934".into(),
                "Lincoln, NE 68509-8934".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 1040N PDF export is disabled pending 2026 NE-DOR Booklet release.".into(),
            "Attach a copy of your federal Form 1040 and supporting schedules as filed with the IRS.".into(),
            "Attach Nebraska Schedule I (or II/III if applicable) and copies of Forms W-2, W-2G, 1099-R, 1099-MISC, and 1099-NEC showing Nebraska withholding.".into(),
            "Sign and date Form 1040N page 3 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Pay balance due in full with Form 1040N (enclose Form 1040N-V payment voucher if mailing a check or money order, or pay online via Nebraska DOR e-pay).".into(),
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
            register_schedule_1(g)?;
            register_main_deductions_and_exemptions(g, p)?;
            register_schedule_3(g, p)?;
            register_tax_and_credits(g, p)?;
            register_schedule_2(g)?;
            register_payments_and_summary(g, p)?;
            register_form_boxes(g, p)?;
            register_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let p = Params::load();
        register_tier1_resident_interview(registry, "ne", "Nebraska", CITE_F1040N, false);
        register_tier2_ostc_interview(registry, "ne", "Nebraska", CITE_SCH2);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ne.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ne.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ne.nr.mixed_spousal_residency",
                QuestionKind::Bool,
                "ne",
                "Filing jointly federally with one NE resident spouse and one nonresident/part-year spouse electing separate MFS Nebraska returns",
            )
            .with_topic("state_nonresident")
            .with_help("If Married Filing Jointly federally with mixed spousal residency and you elect separate MFS Nebraska returns instead of full-year joint resident treatment, check this box.")
            .with_condition(is_pynr_mfj)
            .with_citation(CITE_SCH3),
        );

        registry.register_question(
            QuestionDef::new(
                "ne.sch3.ne_wages",
                QuestionKind::Money,
                "ne",
                "Nebraska-sourced wages (Schedule III Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Nebraska-sourced W-2 wages; defaults to NE W-2 wages (or federal Line 1z for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(CITE_SCH3),
        );

        registry.register_question(
            QuestionDef::new(
                "ne.sch3.ne_other_income",
                QuestionKind::Money,
                "ne",
                "Nebraska-sourced non-wage income (Schedule III Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Nebraska business/farm/rental/passthrough/capital gain, unemployment, or resident-period non-wage income not taxed by another state (defaults to $0).")
            .with_condition(is_pynr)
            .with_citation(CITE_SCH3),
        );

        registry.register_question(
            QuestionDef::new(
                "ne.sch3.ne_adjustments",
                QuestionKind::Money,
                "ne",
                "Federal Schedule 1 Part II adjustments applied to Nebraska income (Schedule III Line 2)",
            )
            .with_topic("state_nonresident")
            .with_help("Optional override; when omitted, prorates federal Schedule 1 Part II adjustments (Line 26) by Nebraska wage share (or Nebraska income share if no wages).")
            .with_condition(is_pynr)
            .with_citation(CITE_SCH3),
        );

        registry.register_question(
            QuestionDef::new(
                "ne.ostc.is_local_tax",
                QuestionKind::Bool,
                "ne",
                "Tax was paid to a political subdivision (city, county, or school district) of another U.S. state",
            )
            .with_topic("state_credits")
            .with_help("Nebraska Schedule II allows income taxes paid to another U.S. state, D.C., or a political subdivision of another U.S. state.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCH2),
        );

        registry.register_question(
            QuestionDef::new(
                "ne.ostc.is_foreign",
                QuestionKind::Bool,
                "ne",
                "Tax was paid to a foreign country or its political subdivisions",
            )
            .with_topic("state_credits")
            .with_help("Nebraska Schedule II does not allow credit for income taxes paid to a foreign country or U.S. territory.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCH2),
        );

        for (fact, kind, label, cite) in [
            (
                "ne.muni_interest_non_ne",
                QuestionKind::Money,
                "Interest from non-Nebraska state and local obligations",
                CITE_SCH1,
            ),
            (
                "ne.use_tax",
                QuestionKind::Money,
                "Nebraska state and local consumer use tax due",
                &p.use_tax.source,
            ),
            (
                "ne.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Nebraska overpayment to apply to 2026 estimated tax",
                CITE_F1040N,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "ne", label).with_citation(cite));
        }
    }
}

fn register_schedule_1(g: &mut Graph) -> Result<(), GraphError> {
    money_node(
        g,
        "ne.sch1.l3",
        "Taxable non-Nebraska state and local bond interest",
        "ne.muni_interest_non_ne (default $0)",
        CITE_SCH1,
        &["ne.muni_interest_non_ne"],
        |ctx| {
            ctx.get_money("ne.muni_interest_non_ne")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch1.l15",
        "Total adjustments increasing federal AGI",
        "ne.sch1.l3",
        CITE_SCH1,
        &["ne.sch1.l3"],
        |ctx| ctx.get_money("ne.sch1.l3").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l16",
        "State income tax refund deduction",
        "Federal Schedule 1 Line 1 taxable state/local income tax refund",
        CITE_SCH1,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l17",
        "U.S. government obligations interest",
        "Sum of 1099-INT Box 3 and 1099-OID Box 8",
        CITE_SCH1,
        &["us.1099-int.*.box3", "us.1099-oid.*.box8"],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch1.l19",
        "Total U.S. government obligations",
        "ne.sch1.l17",
        CITE_SCH1,
        &["ne.sch1.l17"],
        |ctx| ctx.get_money("ne.sch1.l17").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l34",
        "Social Security benefits included in federal AGI",
        "Form 1040 Line 6b (100% exempt in Nebraska)",
        CITE_SCH1,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l49",
        "Total adjustments decreasing federal AGI",
        "ne.sch1.l16 + ne.sch1.l19 + ne.sch1.l34",
        CITE_SCH1,
        &["ne.sch1.l16", "ne.sch1.l19", "ne.sch1.l34"],
        |ctx| {
            (ctx.get_money("ne.sch1.l16")
                + ctx.get_money("ne.sch1.l19")
                + ctx.get_money("ne.sch1.l34"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

const L2A_DEPS: &[&str] = &[
    "us.filing_status",
    "us.taxpayer.dob",
    "us.taxpayer.is_blind",
    "us.spouse.dob",
    "us.spouse.is_blind",
    "us.spouse.mfs_no_income_not_dependent",
];

fn compute_ne_l2a_flags(ctx: &EvalContext, cutoff: &str) -> [bool; 4] {
    let status = FilingStatus::from_ctx(ctx);
    let include_spouse = status == FilingStatus::Mfj
        || (status == FilingStatus::Mfs && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
    [
        is_age_65_plus(ctx, "taxpayer", cutoff),
        ctx.get_bool("us.taxpayer.is_blind"),
        include_spouse && is_age_65_plus(ctx, "spouse", cutoff),
        include_spouse && ctx.get_bool("us.spouse.is_blind"),
    ]
}

const L35_DEPS: &[&str] = &[
    "ne.f1040n.l17",
    "ne.f1040n.l34",
    "ne.f1040n.l12",
    "ne.f1040n.l13",
    "us.f1040.l16",
    "us.sch2.l2",
    "us.sch2.l8",
];

fn compute_ne_line35(ctx: &EvalContext, max_net_adj: Money) -> (Money, bool) {
    let raw = (ctx.get_money("ne.f1040n.l17") - ctx.get_money("ne.f1040n.l34"))
        .non_negative()
        .round_dollars();
    let net_adj = ctx.get_money("ne.f1040n.l12") - ctx.get_money("ne.f1040n.l13");
    if net_adj < max_net_adj {
        let fed_cap = (ctx.get_money("us.f1040.l16").non_negative()
            + ctx.get_money("us.sch2.l2").non_negative()
            + ctx.get_money("us.sch2.l8").non_negative())
        .round_dollars();
        let used_fed = raw > Money::ZERO && fed_cap < raw;
        (raw.min(fed_cap).round_dollars(), used_fed)
    } else {
        (raw, false)
    }
}

fn register_main_deductions_and_exemptions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let cutoff = p.standard_deduction.aged_born_before.clone();
    node(
        g,
        "ne.f1040n.l2a.boxes",
        "Age 65+ and blind boxes checked",
        "Count of age 65+ and blind boxes for taxpayer (and MFJ or qualifying MFS spouse)",
        CITE_F1040N,
        L2A_DEPS,
        move |ctx| {
            let boxes = compute_ne_l2a_flags(ctx, &cutoff)
                .into_iter()
                .filter(|&b| b)
                .count() as i64;
            Value::Integer(boxes)
        },
    )?;

    node(
        g,
        "ne.f1040n.l4a",
        "Yourself personal exemption",
        "0 if claimed as a dependent by another taxpayer, else 1",
        CITE_F1040N,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| {
            Value::Integer(i64::from(
                !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"),
            ))
        },
    )?;

    node(
        g,
        "ne.f1040n.l4b",
        "Spouse personal exemption",
        "1 if MFJ and spouse cannot be claimed as a dependent, else 0",
        CITE_F1040N,
        &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
        |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let sp = status == FilingStatus::Mfj
                && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent");
            Value::Integer(i64::from(sp))
        },
    )?;

    node(
        g,
        "ne.f1040n.l4c",
        "Dependent personal exemptions",
        "us.dependents.ctc_count + us.dependents.odc_count",
        CITE_F1040N,
        &["us.dependents.ctc_count", "us.dependents.odc_count"],
        |ctx| {
            let deps = (ctx.get_integer("us.dependents.ctc_count")
                + ctx.get_integer("us.dependents.odc_count"))
            .max(0);
            Value::Integer(deps)
        },
    )?;

    node(
        g,
        "ne.f1040n.l4",
        "Total Nebraska personal exemptions",
        "ne.f1040n.l4a + ne.f1040n.l4b + ne.f1040n.l4c",
        CITE_F1040N,
        &["ne.f1040n.l4a", "ne.f1040n.l4b", "ne.f1040n.l4c"],
        |ctx| {
            Value::Integer(
                (ctx.get_integer("ne.f1040n.l4a")
                    + ctx.get_integer("ne.f1040n.l4b")
                    + ctx.get_integer("ne.f1040n.l4c"))
                .max(0),
            )
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l5",
        "Federal adjusted gross income",
        "Form 1040 Line 11a (or 11b), rounded to whole dollars",
        CITE_F1040N,
        &["us.f1040.l11a", "us.f1040.l11b"],
        fed_agi,
    )?;

    let std_params = p.standard_deduction.clone();
    money_node(
        g,
        "ne.f1040n.l6",
        "Nebraska standard deduction",
        "Nebraska Standard Deduction Chart amount, capped at us.std_deduction.total if claimed as dependent",
        &p.standard_deduction.source,
        &[
            "us.filing_status",
            "ne.f1040n.l2a.boxes",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.std_deduction.total",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let boxes = ctx.get_integer("ne.f1040n.l2a.boxes").max(0);
            let add_per_box = match status {
                FilingStatus::Single | FilingStatus::Hoh => std_params.additional_unmarried,
                FilingStatus::Mfj | FilingStatus::Mfs | FilingStatus::Qss => {
                    std_params.additional_married
                }
            };
            let chart =
                *std_params.basic.get(status) + Money::from_cents(boxes * add_per_box.cents());
            let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            if is_dep {
                ctx.get_money("us.std_deduction.total")
                    .non_negative()
                    .min(chart)
                    .round_dollars()
            } else {
                chart.round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l7",
        "Total federal itemized deductions",
        "us.scha.l18 if itemizing on federal Schedule A, else $0",
        CITE_F1040N,
        &["us.f1040.itemizes", "us.scha.l18"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                ctx.get_money("us.scha.l18").non_negative().round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l8",
        "State and local income taxes on federal Schedule A",
        "us.scha.l5a if federal Schedule A used and general sales tax was NOT elected, else $0",
        CITE_F1040N,
        &[
            "us.f1040.itemizes",
            "us.scha.sales_tax_election",
            "us.scha.l5a",
        ],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") && !ctx.get_bool("us.scha.sales_tax_election") {
                ctx.get_money("us.scha.l5a").non_negative().round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l9",
        "Nebraska itemized deductions",
        "max(0, ne.f1040n.l7 - ne.f1040n.l8) if federal Schedule A used, else $0",
        CITE_F1040N,
        &["us.f1040.itemizes", "ne.f1040n.l7", "ne.f1040n.l8"],
        |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                (ctx.get_money("ne.f1040n.l7") - ctx.get_money("ne.f1040n.l8"))
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l10",
        "Nebraska deductions",
        "max(ne.f1040n.l6, ne.f1040n.l9)",
        CITE_F1040N,
        &["ne.f1040n.l6", "ne.f1040n.l9"],
        |ctx| {
            ctx.get_money("ne.f1040n.l6")
                .max(ctx.get_money("ne.f1040n.l9"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l11",
        "Nebraska income before adjustments",
        "ne.f1040n.l5 - ne.f1040n.l10",
        CITE_F1040N,
        &["ne.f1040n.l5", "ne.f1040n.l10"],
        |ctx| (ctx.get_money("ne.f1040n.l5") - ctx.get_money("ne.f1040n.l10")).round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l12",
        "Adjustments increasing federal AGI",
        "ne.sch1.l15",
        CITE_F1040N,
        &["ne.sch1.l15"],
        |ctx| ctx.get_money("ne.sch1.l15").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l13",
        "Adjustments decreasing federal AGI",
        "ne.sch1.l49",
        CITE_F1040N,
        &["ne.sch1.l49"],
        |ctx| ctx.get_money("ne.sch1.l49").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l14",
        "Nebraska taxable income",
        "max(0, ne.f1040n.l11 + ne.f1040n.l12 - ne.f1040n.l13)",
        CITE_F1040N,
        &["ne.f1040n.l11", "ne.f1040n.l12", "ne.f1040n.l13"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l11") + ctx.get_money("ne.f1040n.l12")
                - ctx.get_money("ne.f1040n.l13"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_schedule_3(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let mut l1_deps = vec![
        "ne.residency",
        "ne.sch3.ne_wages",
        "ne.sch3.ne_other_income",
        "us.f1040.l1z",
        "us.w2.*.box1",
    ];
    l1_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "ne.sch3.l1",
        "Income derived from Nebraska sources (Schedule III Line 1)",
        "For PY/NR: round_dollars(effective_ne_wages + ne.sch3.ne_other_income) ($0 for FY)",
        CITE_SCH3,
        &l1_deps,
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let ne_wages = effective_ne_wages(ctx);
            let ne_other = ctx.get_money("ne.sch3.ne_other_income");
            (ne_wages + ne_other).round_dollars()
        },
    )?;

    let mut l2_deps = vec![
        "ne.residency",
        "ne.sch3.ne_adjustments",
        "ne.sch3.l1",
        "ne.sch3.ne_wages",
        "us.f1040.l1z",
        "us.w2.*.box1",
        "us.sch1.l26",
        "us.f1040.l11b",
        "us.f1040.l11a",
    ];
    l2_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "ne.sch3.l2",
        "Adjustments applied to Nebraska income (Schedule III Line 2)",
        "For PY/NR: ne.sch3.ne_adjustments or prorated us.sch1.l26 by clamp_unit(ne_wages / total_wages) ($0 for FY)",
        CITE_SCH3,
        &l2_deps,
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            if !ctx.get("ne.sch3.ne_adjustments").is_absent() {
                return ctx
                    .get_money("ne.sch3.ne_adjustments")
                    .non_negative()
                    .round_dollars();
            }
            let fed_adj = ctx.get_money("us.sch1.l26").non_negative().round_dollars();
            let ne_gross = ctx.get_money("ne.sch3.l1");
            if fed_adj <= Money::ZERO || ne_gross <= Money::ZERO {
                return Money::ZERO;
            }
            let ne_wages = effective_ne_wages(ctx);
            let total_wages = total_w2_or_earned_wages(ctx);
            let ratio = if total_wages > Money::ZERO {
                ne_wages
                    .ratio(total_wages)
                    .unwrap_or(Rate::ZERO)
                    .clamp_unit()
            } else {
                let fagi = fed_agi(ctx);
                if fagi <= Money::ZERO {
                    Rate::ONE
                } else {
                    ne_gross.ratio(fagi).unwrap_or(Rate::ZERO).clamp_unit()
                }
            };
            fed_adj.mul_rate_dollars(ratio).non_negative()
        },
    )?;

    money_node(
        g,
        "ne.sch3.l3",
        "Nebraska adjusted gross income (Schedule III Line 3)",
        "For PY/NR: ne.sch3.l1 - ne.sch3.l2 ($0 for FY)",
        CITE_SCH3,
        &["ne.residency", "ne.sch3.l1", "ne.sch3.l2"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            (ctx.get_money("ne.sch3.l1") - ctx.get_money("ne.sch3.l2")).round_dollars()
        },
    )?;

    rate_node(
        g,
        "ne.sch3.l4",
        "Nebraska's share of total income (Schedule III Line 4)",
        "For PY/NR: 0.00000 if l3 <= 0; 1.00000 if l3 >= denom (incl. denom <= 0 < l3); else round_5(l3 / denom). For FY: 1.00000",
        CITE_SCH3,
        &[
            "ne.residency",
            "ne.sch3.l3",
            "ne.f1040n.l5",
            "ne.f1040n.l12",
            "ne.f1040n.l13",
        ],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Rate::ONE;
            }
            let l3 = ctx.get_money("ne.sch3.l3");
            let denom = ne_everywhere_adj_agi(ctx);
            if l3 <= Money::ZERO {
                Rate::ZERO
            } else if l3 >= denom {
                Rate::ONE
            } else {
                compute_apportionment_ratio(
                    l3,
                    denom,
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                )
            }
        },
    )?;

    money_node(
        g,
        "ne.sch3.l5",
        "Nebraska Taxable Income (Schedule III Line 5)",
        "ne.f1040n.l14",
        CITE_SCH3,
        &["ne.f1040n.l14"],
        |ctx| {
            ctx.get_money("ne.f1040n.l14")
                .non_negative()
                .round_dollars()
        },
    )?;

    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "ne.sch3.l6a",
        "Tax on everywhere Nebraska Taxable Income (Schedule III Line 6a)",
        "round_dollars(eval_brackets(ne.sch3.l5, brackets_2026[us.filing_status]))",
        CITE_SCH3,
        &["us.filing_status", "ne.sch3.l5"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_brackets(ctx.get_money("ne.sch3.l5"), brackets.for_status(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch3.l6",
        "Schedule III Line 6 tax after elderly and child-care credits",
        "ne.sch3.l6a (Line 6b/6c are $0 or gated in ne.scope)",
        CITE_SCH3,
        &["ne.sch3.l6a"],
        |ctx| ctx.get_money("ne.sch3.l6a").non_negative().round_dollars(),
    )?;

    let per_ex = p.personal_exemption_credit.amount;
    money_node(
        g,
        "ne.sch3.l7",
        "Full Nebraska personal exemption credit (Schedule III Line 7)",
        "ne.f1040n.l4 * $176",
        CITE_SCH3,
        &["ne.f1040n.l4"],
        move |ctx| {
            let count = ctx.get_integer("ne.f1040n.l4").max(0);
            Money::from_cents(count.saturating_mul(per_ex.cents()))
        },
    )?;

    money_node(
        g,
        "ne.sch3.l8",
        "Tax after personal exemption credit (Schedule III Line 8)",
        "max(0, ne.sch3.l6 - ne.sch3.l7)",
        CITE_SCH3,
        &["ne.sch3.l6", "ne.sch3.l7"],
        |ctx| {
            (ctx.get_money("ne.sch3.l6") - ctx.get_money("ne.sch3.l7"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch3.l9",
        "Apportioned Nebraska income tax (Schedule III Line 9)",
        "For PY/NR: round_dollars(ne.sch3.l8 * ne.sch3.l4) ($0 for FY)",
        CITE_SCH3,
        &["ne.residency", "ne.sch3.l8", "ne.sch3.l4"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("ne.sch3.l4").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ne.sch3.l8"), ratio, true)
        },
    )?;

    let eitc_rate = p.eitc.rate;
    money_node(
        g,
        "ne.sch3.l11",
        "Partial-year EIC base (Schedule III Line 11)",
        "For part_year_resident: round_dollars(us.f1040.l27a * 10%) ($0 for FY/NR)",
        CITE_SCH3,
        &["ne.residency", "us.f1040.l27a"],
        move |ctx| {
            if Residency::from_ctx(ctx) != Residency::PartYear {
                return Money::ZERO;
            }
            ctx.get_money("us.f1040.l27a")
                .non_negative()
                .mul_rate_dollars(eitc_rate)
        },
    )?;

    money_node(
        g,
        "ne.sch3.l12",
        "Partial-year Nebraska Earned Income Credit (Schedule III Line 12)",
        "For part_year_resident: round_dollars(ne.sch3.l11 * ne.sch3.l4) ($0 for FY/NR)",
        CITE_SCH3,
        &["ne.residency", "ne.sch3.l11", "ne.sch3.l4"],
        |ctx| {
            if Residency::from_ctx(ctx) != Residency::PartYear {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("ne.sch3.l4").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ne.sch3.l11"), ratio, true)
        },
    )?;

    Ok(())
}

fn register_schedule_2(g: &mut Graph) -> Result<(), GraphError> {
    money_node(
        g,
        "ne.sch2.l1",
        "Total Nebraska tax (Schedule II Line 1)",
        "Eligible FY resident: ne.f1040n.l17; else $0",
        CITE_SCH2,
        &[
            "ne.residency",
            "ne.other_state_credit_claimed",
            "ne.ostc.other_state",
            "ne.ostc.is_foreign",
            "ne.f1040n.l17",
        ],
        |ctx| {
            if !ctx.get_bool("ne.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("ne.f1040n.l17")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch2.l2",
        "Adjusted gross income derived from another state (Schedule II Line 2)",
        "Eligible FY resident: min(max(0, ne.ostc.qualifying_income), max(0, ne.f1040n.l5 + ne.f1040n.l12 - ne.f1040n.l13)); else $0",
        CITE_SCH2,
        &[
            "ne.residency",
            "ne.other_state_credit_claimed",
            "ne.ostc.other_state",
            "ne.ostc.is_foreign",
            "ne.ostc.qualifying_income",
            "ne.f1040n.l5",
            "ne.f1040n.l12",
            "ne.f1040n.l13",
        ],
        |ctx| {
            if !ctx.get_bool("ne.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            let total_adj_agi = ne_everywhere_adj_agi(ctx).non_negative().round_dollars();
            ctx.get_money("ne.ostc.qualifying_income")
                .non_negative()
                .round_dollars()
                .min(total_adj_agi)
        },
    )?;

    rate_node(
        g,
        "ne.sch2.l3",
        "Other-state AGI ratio (Schedule II Line 3)",
        "clamp_unit(round_5(ne.sch2.l2 / (ne.f1040n.l5 + ne.f1040n.l12 - ne.f1040n.l13)))",
        CITE_SCH2,
        &[
            "ne.sch2.l2",
            "ne.f1040n.l5",
            "ne.f1040n.l12",
            "ne.f1040n.l13",
        ],
        |ctx| {
            compute_apportionment_ratio(
                ctx.get_money("ne.sch2.l2"),
                ne_everywhere_adj_agi(ctx).non_negative().round_dollars(),
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            )
        },
    )?;

    money_node(
        g,
        "ne.sch2.l4",
        "Calculated tax credit (Schedule II Line 4)",
        "round_dollars(ne.sch2.l1 * ne.sch2.l3)",
        CITE_SCH2,
        &["ne.sch2.l1", "ne.sch2.l3"],
        |ctx| {
            let ratio = ctx.get_rate("ne.sch2.l3").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ne.sch2.l1"), ratio, true)
        },
    )?;

    money_node(
        g,
        "ne.sch2.l5",
        "Tax due and paid to another state (Schedule II Line 5)",
        "Eligible FY resident: max(0, ne.ostc.tax_paid); else $0",
        CITE_SCH2,
        &[
            "ne.residency",
            "ne.other_state_credit_claimed",
            "ne.ostc.other_state",
            "ne.ostc.is_foreign",
            "ne.ostc.tax_paid",
        ],
        |ctx| {
            if !ctx.get_bool("ne.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("ne.ostc.tax_paid")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.sch2.l6",
        "Allowable credit for tax paid to another state (Schedule II Line 6)",
        "min(ne.sch2.l1, ne.sch2.l4, ne.sch2.l5) for eligible FY residents ($0 with Error if PY/NR, foreign, or no-tax state)",
        CITE_SCH2,
        &[
            "ne.residency",
            "ne.other_state_credit_claimed",
            "ne.ostc.other_state",
            "ne.ostc.is_foreign",
            "ne.ostc.is_local_tax",
            "ne.sch2.l1",
            "ne.sch2.l4",
            "ne.sch2.l5",
        ],
        |ctx| {
            // Political subdivisions (cities/counties/school districts) of another U.S. state are allowed.
            let _ = ctx.get_bool("ne.ostc.is_local_tax");
            if !ctx.get_bool("ne.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            match elig.residency {
                Residency::PartYear | Residency::Nonresident => {
                    ctx.emit_error(
                        "Nebraska Schedule II credit for tax paid to another state is for full-year residents only (partial-year residents must use Nebraska Schedule III)",
                        vec![
                            "ne.other_state_credit_claimed".into(),
                            "ne.residency".into(),
                        ],
                        Some(CITE_SCH2.into()),
                    );
                    return Money::ZERO;
                }
                Residency::Unrecognized => return Money::ZERO,
                Residency::FullYear => {}
            }
            if elig.is_foreign || elig.territory_or_foreign_code {
                let mut ids = vec!["ne.other_state_credit_claimed".into()];
                if elig.is_foreign {
                    ids.push("ne.ostc.is_foreign".into());
                }
                if elig.territory_or_foreign_code {
                    ids.push("ne.ostc.other_state".into());
                }
                ctx.emit_error(
                    "Nebraska Schedule II allows credit only for income taxes paid to another U.S. state, D.C., or a political subdivision of another U.S. state; foreign countries and territories do not qualify",
                    ids,
                    Some(CITE_SCH2.into()),
                );
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "Nebraska Schedule II does not allow a credit for {} because it does not impose a qualifying individual income tax",
                        elig.other_state
                    ),
                    vec![
                        "ne.ostc.other_state".into(),
                        "ne.other_state_credit_claimed".into(),
                    ],
                    Some(CITE_SCH2.into()),
                );
            }
            if elig.is_blocked() {
                return Money::ZERO;
            }
            ctx.get_money("ne.sch2.l1")
                .min(ctx.get_money("ne.sch2.l4"))
                .min(ctx.get_money("ne.sch2.l5"))
                .non_negative()
                .round_dollars()
        },
    )?;

    Ok(())
}

fn register_tax_and_credits(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "ne.f1040n.l15",
        "Nebraska income tax",
        "Resident: LB 754 brackets on ne.f1040n.l14; PY/NR: ne.sch3.l9",
        &p.tax_brackets.source,
        &[
            "ne.residency",
            "us.filing_status",
            "ne.f1040n.l14",
            "ne.sch3.l9",
        ],
        move |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                ctx.get_money("ne.sch3.l9").non_negative().round_dollars()
            } else {
                let status = FilingStatus::from_ctx(ctx);
                eval_brackets(ctx.get_money("ne.f1040n.l14"), brackets.for_status(status))
                    .round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l16",
        "Nebraska other tax",
        "$0 in Tier 1/2 (Unsupported if Form 4972 or Form 5329 / Sch 2 Line 8 tax applies)",
        &p.other_tax.source,
        &["us.sch2.l8", "ne.f4972_claimed"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "ne.f1040n.l17",
        "Total Nebraska tax before personal exemption credit",
        "ne.f1040n.l15 + ne.f1040n.l16",
        CITE_F1040N,
        &["ne.f1040n.l15", "ne.f1040n.l16"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l15") + ctx.get_money("ne.f1040n.l16"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let per_ex = p.personal_exemption_credit.amount;
    money_node(
        g,
        "ne.f1040n.l18",
        "Nebraska personal exemption credit",
        "Resident: ne.f1040n.l4 * $176; PY/NR: $0 (applied on Schedule III Line 7)",
        &p.personal_exemption_credit.source,
        &["ne.residency", "ne.f1040n.l4"],
        move |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let count = ctx.get_integer("ne.f1040n.l4").max(0);
            Money::from_cents(count.saturating_mul(per_ex.cents()))
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l19",
        "Credit for tax paid to another state",
        "ne.sch2.l6",
        CITE_SCH2,
        &["ne.sch2.l6"],
        |ctx| ctx.get_money("ne.sch2.l6").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l34",
        "Total nonrefundable credits",
        "ne.f1040n.l18 + ne.f1040n.l19",
        CITE_F1040N,
        &["ne.f1040n.l18", "ne.f1040n.l19"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l18") + ctx.get_money("ne.f1040n.l19"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let max_net_adj = p.conformity.federal_tax_liability_cap_max_net_adj;
    money_node(
        g,
        "ne.f1040n.l35",
        "Nebraska tax after nonrefundable credits",
        "max(0, l17 - l34), capped at federal regular tax + AMT + additional retirement tax when net adjustments (l12 - l13) < $5,000",
        CITE_F1040N,
        L35_DEPS,
        move |ctx| compute_ne_line35(ctx, max_net_adj).0,
    )?;

    Ok(())
}

fn register_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "ne.f1040n.l36",
        "Nebraska tax withheld on Form W-2",
        "Sum of W-2 Box 17 where Box 15 == NE",
        CITE_F1040N,
        STATE_W2_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_w2_withholding(ctx, "NE")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l37",
        "Nebraska tax withheld on Form 1099 and W-2G",
        "Sum of 1099/W-2G state tax withheld where state == NE",
        CITE_F1040N,
        STATE_1099_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_1099_withholding(ctx, "NE")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l40",
        "2026 Nebraska estimated tax payments",
        "ne.estimated_payments (default $0)",
        CITE_F1040N,
        &["ne.estimated_payments"],
        |ctx| {
            ctx.get_money("ne.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    let eitc_rate = p.eitc.rate;
    money_node(
        g,
        "ne.f1040n.l44",
        "Nebraska Earned Income Credit",
        "Resident: 10% of federal EIC; Part-year: ne.sch3.l12; Nonresident: $0",
        &p.eitc.source,
        &["ne.residency", "us.f1040.l27a", "ne.sch3.l12"],
        move |ctx| match Residency::from_ctx(ctx) {
            Residency::Nonresident => Money::ZERO,
            Residency::PartYear => ctx.get_money("ne.sch3.l12").non_negative().round_dollars(),
            Residency::FullYear | Residency::Unrecognized => ctx
                .get_money("us.f1040.l27a")
                .non_negative()
                .mul_rate_dollars(eitc_rate),
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l54",
        "Total payments and refundable credits",
        "ne.f1040n.l36 + ne.f1040n.l37 + ne.f1040n.l40 + ne.f1040n.l44",
        CITE_F1040N,
        &[
            "ne.f1040n.l36",
            "ne.f1040n.l37",
            "ne.f1040n.l40",
            "ne.f1040n.l44",
        ],
        |ctx| {
            (ctx.get_money("ne.f1040n.l36")
                + ctx.get_money("ne.f1040n.l37")
                + ctx.get_money("ne.f1040n.l40")
                + ctx.get_money("ne.f1040n.l44"))
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l56",
        "Actual tax paid",
        "ne.f1040n.l54 on original return",
        CITE_F1040N,
        &["ne.f1040n.l54"],
        |ctx| ctx.get_money("ne.f1040n.l54").round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l58",
        "Total tax and underpayment penalty",
        "ne.f1040n.l35 (Line 57 penalty = $0 in Tier 1)",
        CITE_F1040N,
        &["ne.f1040n.l35"],
        |ctx| {
            ctx.get_money("ne.f1040n.l35")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l59",
        "Nebraska use tax due",
        "ne.use_tax (default $0)",
        &p.use_tax.source,
        &["ne.use_tax"],
        |ctx| ctx.get_money("ne.use_tax").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l60",
        "Total amount due",
        "max(0, ne.f1040n.l58 + ne.f1040n.l59 - ne.f1040n.l56)",
        &p.payment_thresholds.source,
        &["ne.f1040n.l58", "ne.f1040n.l59", "ne.f1040n.l56"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l58") + ctx.get_money("ne.f1040n.l59")
                - ctx.get_money("ne.f1040n.l56"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l61",
        "Overpayment",
        "max(0, ne.f1040n.l56 - (ne.f1040n.l58 + ne.f1040n.l59))",
        CITE_F1040N,
        &["ne.f1040n.l56", "ne.f1040n.l58", "ne.f1040n.l59"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l56")
                - (ctx.get_money("ne.f1040n.l58") + ctx.get_money("ne.f1040n.l59")))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l62",
        "Overpayment applied to 2027 estimated tax",
        "min(ne.f1040n.l61, max(0, ne.refund.apply_to_estimated_tax))",
        CITE_F1040N,
        &["ne.f1040n.l61", "ne.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ne.refund.apply_to_estimated_tax")
                .non_negative()
                .min(ctx.get_money("ne.f1040n.l61"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l64",
        "Nebraska refund",
        "max(0, ne.f1040n.l61 - ne.f1040n.l62)",
        &p.payment_thresholds.source,
        &["ne.f1040n.l61", "ne.f1040n.l62"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l61") - ctx.get_money("ne.f1040n.l62"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.summary.agi",
        "Nebraska summary AGI",
        "ne.f1040n.l5 + ne.f1040n.l12 - ne.f1040n.l13",
        CITE_F1040N,
        &["ne.f1040n.l5", "ne.f1040n.l12", "ne.f1040n.l13"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l5") + ctx.get_money("ne.f1040n.l12")
                - ctx.get_money("ne.f1040n.l13"))
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.summary.total_tax",
        "Nebraska summary total tax",
        "ne.f1040n.l35 + ne.f1040n.l59",
        CITE_F1040N,
        &["ne.f1040n.l35", "ne.f1040n.l59"],
        |ctx| (ctx.get_money("ne.f1040n.l35") + ctx.get_money("ne.f1040n.l59")).round_dollars(),
    )?;

    money_node(
        g,
        "ne.summary.refund_or_owed",
        "Nebraska summary refund (+) or owed (-)",
        "ne.f1040n.l56 - (ne.f1040n.l35 + ne.f1040n.l59)",
        CITE_F1040N,
        &["ne.f1040n.l56", "ne.f1040n.l35", "ne.f1040n.l59"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l56")
                - (ctx.get_money("ne.f1040n.l35") + ctx.get_money("ne.f1040n.l59")))
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_form_boxes(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    for (suffix, status, label) in [
        ("single", FilingStatus::Single, "Single"),
        ("mfj", FilingStatus::Mfj, "Married, filing jointly"),
        ("mfs", FilingStatus::Mfs, "Married, filing separately"),
        ("hoh", FilingStatus::Hoh, "Head of Household"),
        (
            "qss",
            FilingStatus::Qss,
            "Qualifying surviving spouse (QSS)",
        ),
    ] {
        node(
            g,
            format!("ne.f1040n.l0.filing.{suffix}"),
            format!("Form 1040N filing status checkbox: {label}"),
            "Matches federal filing status",
            CITE_F1040N,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    for (idx, suffix, label) in [
        (0usize, "taxpayer_65", "Taxpayer 65 or older"),
        (1usize, "taxpayer_blind", "Taxpayer blind"),
        (2usize, "spouse_65", "Spouse 65 or older"),
        (3usize, "spouse_blind", "Spouse blind"),
    ] {
        let cutoff = p.standard_deduction.aged_born_before.clone();
        node(
            g,
            format!("ne.f1040n.l2a.{suffix}"),
            format!("Form 1040N Line 2a checkbox: {label}"),
            "Matches Line 2a age 65+/blind condition",
            CITE_F1040N,
            L2A_DEPS,
            move |ctx| Value::Bool(compute_ne_l2a_flags(ctx, &cutoff)[idx]),
        )?;
    }

    node(
        g,
        "ne.f1040n.l2b.taxpayer",
        "Form 1040N Line 2b checkbox: You can be claimed as a dependent",
        "us.taxpayer.can_be_claimed_as_dependent",
        CITE_F1040N,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;
    node(
        g,
        "ne.f1040n.l2b.spouse",
        "Form 1040N Line 2b checkbox: Spouse can be claimed as a dependent",
        "FilingStatus == MFJ && us.spouse.can_be_claimed_as_dependent",
        CITE_F1040N,
        &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
            )
        },
    )?;

    for (suffix, expected, label) in [
        ("resident", "full_year_resident", "Resident"),
        ("part_year", "part_year_resident", "Partial-year resident"),
        ("nonresident", "nonresident", "Nonresident"),
    ] {
        node(
            g,
            format!("ne.f1040n.l3.{suffix}"),
            format!("Form 1040N Line 3 return type checkbox: {label}"),
            format!("ne.residency == \"{expected}\""),
            CITE_F1040N,
            &["ne.residency"],
            move |ctx| {
                let actual = ctx
                    .get_str("ne.residency")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("full_year_resident");
                Value::Bool(actual == expected)
            },
        )?;
    }

    let max_net_adj = p.conformity.federal_tax_liability_cap_max_net_adj;
    node(
        g,
        "ne.f1040n.l35.federal_tax_used",
        "Form 1040N Line 35 checkbox: entering federal tax",
        "True when Line 35 is capped by federal tax liability",
        CITE_F1040N,
        L35_DEPS,
        move |ctx| Value::Bool(compute_ne_line35(ctx, max_net_adj).1),
    )?;

    Ok(())
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ne.scope",
        "Nebraska Tier 2 scope guard",
        "Validates residency values and emits Unsupported for mixed spousal residency, Line 16 other tax, Form 2441N, Form PTC, other credits, and ne.unsupported.* flags",
        CITE_SCOPE,
        &[
            "ne.residency",
            "ne.nr.mixed_spousal_residency",
            "us.sch2.l8",
            "us.sch1.l8a",
            "us.f1040.l27a",
            "ne.f4972_claimed",
            "ne.sch1.other_additions",
            "ne.sch1.other_subtractions",
            "ne.f2441n_claimed",
            "ne.fptc_claimed",
            "ne.other_credits",
            "ne.k1n_ptet_withholding",
            "ne.underpayment_penalty",
            "ne.unsupported.*",
        ],
        |ctx| {
            let mut in_scope = true;
            if let Some(res) = ctx.get_str("ne.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!(
                        "Unrecognized Nebraska residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"
                    ),
                    vec!["ne.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("ne.nr.mixed_spousal_residency") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nebraska mixed-spousal residency electing separate MFS Nebraska returns is outside Tier 2 scope",
                    vec!["ne.nr.mixed_spousal_residency".into()],
                    Some(CITE_SCH3.into()),
                );
            }

            if ctx.get_money("us.sch2.l8") > Money::ZERO || ctx.get_bool("ne.f4972_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nebraska Form 1040N Line 16 other tax (29.6% of Form 4972 / Form 5329) is outside Tier 1 scope",
                    vec!["ne.f1040n.l16".into()],
                    Some(CITE_F1040N.into()),
                );
            }

            if !ctx.get_money("us.sch1.l8a").is_zero()
                && ctx.get_money("us.f1040.l27a") > Money::ZERO
            {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nebraska EIC with federal NOL addback worksheet is outside Tier 1 scope",
                    vec!["ne.f1040n.l44".into()],
                    Some(CITE_F1040N.into()),
                );
            }

            for (fact_id, desc, cite) in [
                (
                    "ne.sch1.other_additions",
                    "Other Schedule I additions",
                    CITE_SCH1,
                ),
                (
                    "ne.sch1.other_subtractions",
                    "Other Schedule I subtractions",
                    CITE_SCH1,
                ),
                (
                    "ne.f2441n_claimed",
                    "Nebraska Child/Dependent Care Credit (Form 2441N / Line 23)",
                    CITE_F1040N,
                ),
                (
                    "ne.fptc_claimed",
                    "Community College Property Tax Credit (Form PTC / Line 45)",
                    CITE_F1040N,
                ),
                (
                    "ne.other_credits",
                    "Other Nebraska credits (Lines 20-33, 41, 43, 46-52)",
                    CITE_F1040N,
                ),
                (
                    "ne.k1n_ptet_withholding",
                    "Schedule K-1N / PTET withholding (Lines 38-39)",
                    CITE_F1040N,
                ),
                (
                    "ne.underpayment_penalty",
                    "Form 2210N underpayment penalty (Line 57)",
                    CITE_F1040N,
                ),
            ] {
                if is_active_unsupported_value(ctx.get(fact_id)) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{desc} is outside Tier 1 Nebraska scope"),
                        vec![fact_id.into()],
                        Some(cite.into()),
                    );
                }
            }

            for (key, val) in ctx.query("ne.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Nebraska Tier 1 scope"),
                        vec![key.to_string()],
                        Some(CITE_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Nebraska TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Nebraska2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ne", module().as_ref());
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
        assert_eq!(
            p.standard_deduction.basic.single,
            Money::from_dollars(8_850)
        );
        assert_eq!(p.standard_deduction.basic.mfj, Money::from_dollars(17_700));
        assert_eq!(p.standard_deduction.basic.hoh, Money::from_dollars(12_950));
        assert_eq!(p.personal_exemption_credit.amount, Money::from_dollars(176));
        assert_eq!(p.eitc.rate, Rate::percent("10").unwrap());
        assert_eq!(
            p.conformity.federal_tax_liability_cap_max_net_adj,
            Money::from_dollars(5_000)
        );

        let bad = PARAMS_TOML.replace("additional_unmarried =", "add_single =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "ne");
        assert_eq!(m.display_name(), "Nebraska");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
        assert_eq!(m.primary_form(), Some("ne.f1040n"));
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert_eq!(form_ids, vec!["ne.f1040n", "ne.sch1", "ne.sch2", "ne.sch3"]);
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("ne.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("ne.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("ne.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("ne.residency"));
        assert!(interview.asks("ne.estimated_payments"));
        assert!(interview.asks("ne.other_state_credit_claimed"));
        assert!(interview.asks("ne.muni_interest_non_ne"));
        assert!(interview.asks("ne.use_tax"));
        assert!(interview.asks("ne.sch3.ne_wages"));
        assert!(interview.asks("ne.sch3.ne_other_income"));
        assert!(interview.asks("ne.sch3.ne_adjustments"));
        assert!(interview.asks("ne.nr.mixed_spousal_residency"));
        assert!(interview.asks("ne.ostc.other_state"));
        assert!(interview.asks("ne.ostc.qualifying_income"));
        assert!(interview.asks("ne.ostc.tax_paid"));
        assert!(interview.asks("ne.ostc.is_local_tax"));
        assert!(interview.asks("ne.ostc.is_foreign"));

        // Full-year resident without OSTC does not see Schedule III or OSTC detail questions
        let mut g_fy = Graph::new();
        m.register_rules(&mut g_fy).unwrap();
        g_fy.recompute_all();
        g_fy.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        let fy_page = interview.get_page(Some("ne"), &g_fy).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ne.sch3.ne_wages"));
        assert!(!fy_facts.contains(&"ne.sch3.ne_other_income"));
        assert!(!fy_facts.contains(&"ne.sch3.ne_adjustments"));
        assert!(!fy_facts.contains(&"ne.nr.mixed_spousal_residency"));
        assert!(!fy_facts.contains(&"ne.ostc.is_local_tax"));
        assert!(!fy_facts.contains(&"ne.ostc.is_foreign"));

        // Part-year MFJ sees state_nonresident questions including mixed_spousal_residency
        let mut g_py_mfj = Graph::new();
        m.register_rules(&mut g_py_mfj).unwrap();
        g_py_mfj.recompute_all();
        g_py_mfj.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        g_py_mfj.set_value("us.filing_status", Value::Enum("mfj".into()));
        let py_page = interview.get_page(Some("ne"), &g_py_mfj).unwrap();
        let py_facts: Vec<&str> = py_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(py_facts.contains(&"ne.sch3.ne_wages"));
        assert!(py_facts.contains(&"ne.sch3.ne_other_income"));
        assert!(py_facts.contains(&"ne.sch3.ne_adjustments"));
        assert!(py_facts.contains(&"ne.nr.mixed_spousal_residency"));
        assert!(
            py_page
                .questions
                .iter()
                .filter(|q| q.fact.starts_with("ne.sch3.") || q.fact.starts_with("ne.nr."))
                .all(|q| q.topic.as_deref() == Some("state_nonresident"))
        );

        // Claiming OSTC exposes local/foreign flags under state_credits topic
        g_fy.set_value("ne.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = interview.get_page(Some("ne"), &g_fy).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"ne.ostc.other_state"));
        assert!(ostc_facts.contains(&"ne.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"ne.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"ne.ostc.is_local_tax"));
        assert!(ostc_facts.contains(&"ne.ostc.is_foreign"));
        assert!(
            ostc_page
                .questions
                .iter()
                .filter(|q| q.fact.starts_with("ne.ostc."))
                .all(|q| q.topic.as_deref() == Some("state_credits"))
        );
    }

    #[test]
    fn ne_itemized_deductions_and_sales_tax_election() {
        let (mut g, _) = crate::cached_fed_state_graph("ne", module().as_ref());

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(150_000)));
        g.set_value("us.w2.0.box15", Value::Text("NE".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(12_000)));
        g.set_value(
            "us.scha.charity.cash_first.0.amount",
            Value::Money(Money::from_dollars(14_000)),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.is_eligible",
            Value::Bool(true),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.has_acknowledgment",
            Value::Bool(true),
        );

        // Federal itemized = $12,000 state tax + ($14,000 - $750 0.5%-of-AGI floor) charity = $25,250.
        // Line 8 subtracts $12,000 state income tax -> NE itemized = $13,250 (> $8,850 std ded).
        assert_eq!(
            g.get_value("ne.f1040n.l8").as_money(),
            Some(Money::from_dollars(12_000))
        );
        assert_eq!(
            g.get_value("ne.f1040n.l9").as_money(),
            Some(Money::from_dollars(13_250))
        );
        assert_eq!(
            g.get_value("ne.f1040n.l10").as_money(),
            Some(Money::from_dollars(13_250))
        );

        // If general sales tax elected on Schedule A Line 5a, Line 8 = $0
        g.set_value("us.scha.sales_tax_election", Value::Bool(true));
        g.set_value(
            "us.scha.taxes.sales",
            Value::Money(Money::from_dollars(1_500)),
        );
        assert_eq!(g.get_value("ne.f1040n.l8").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_pension() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-senior-ss-pension.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_nonresident_zero_source() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-nonresident-zero-source.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
        assert_eq!(graph.get_value("ne.sch3.l4").as_rate(), Some(Rate::ZERO));
    }

    #[test]
    fn fixture_nonresident_schedule3_mixed() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-nonresident-schedule3-mixed.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
        assert_eq!(
            graph.get_value("ne.sch3.l4").as_rate(),
            Some(Rate::decimal("0.40000").unwrap())
        );
    }

    #[test]
    fn fixture_part_year_schedule3_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-part-year-schedule3-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
        assert_eq!(
            graph.get_value("ne.sch3.l4").as_rate(),
            Some(Rate::new(33_333, 100_000))
        );
    }

    #[test]
    fn fixture_resident_ostc_ia() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ne/ne-resident-ostc-ia.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
        assert_eq!(
            graph.get_value("ne.sch2.l3").as_rate(),
            Some(Rate::new(33_333, 100_000))
        );
    }

    fn setup_ne_with_fed_graph() -> Graph {
        crate::cached_fed_state_graph("ne", module().as_ref()).0
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn phase2_schedule3_ratios_adjustments_eic_and_caps() {
        // 5-decimal ratio rounding & clamping (>1.00000 when denom <= 0 < ne.sch3.l3)
        let mut g = setup_ne_with_fed_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ne.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::ZERO));
        g.set_value("ne.sch3.ne_wages", Value::Money(d(15_000)));
        assert_eq!(g.get_value("ne.sch3.l4").as_rate(), Some(Rate::ONE));

        // Negative NE source income yields 0.00000 ratio
        g.set_value("ne.sch3.ne_wages", Value::Money(Money::ZERO));
        g.set_value("ne.sch3.ne_other_income", Value::Money(d(-5_000)));
        g.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        assert_eq!(g.get_value("ne.sch3.l1").as_money(), Some(d(-5_000)));
        assert_eq!(g.get_value("ne.sch3.l4").as_rate(), Some(Rate::ZERO));

        // Nonresident EIC is $0 without emitting any Error/Unsupported
        g.set_value("ne.sch3.ne_other_income", Value::Money(Money::ZERO));
        g.set_value("us.w2.0.box1", Value::Money(d(20_000)));
        g.set_value("us.w2.0.box15", Value::Text("NE".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(20_000)));
        g.set_value("us.f1040.l27a", Value::Money(d(2_000)));
        assert_eq!(g.get_value("ne.sch3.l11").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ne.sch3.l12").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ne.f1040n.l44").as_money(), Some(Money::ZERO));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Schedule III Line 2 default proration of us.sch1.l26 by ne_wages / total_wages
        let mut g_adj = setup_ne_with_fed_graph();
        g_adj.set_value("us.filing_status", Value::Enum("single".into()));
        g_adj.set_value("ne.residency", Value::Enum("nonresident".into()));
        g_adj.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g_adj.set_value("us.w2.0.box15", Value::Text("NE".into()));
        g_adj.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g_adj.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g_adj.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g_adj.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        g_adj.set_value("us.sch1.alimony_paid", Value::Money(d(5_000)));
        // 40k / 100k * 5k = $2,000 -> ne.sch3.l3 = 40k - 2k = $38,000; fed_agi = 100k - 5k = $95,000 -> 38k / 95k = 0.40000
        assert_eq!(g_adj.get_value("ne.sch3.l2").as_money(), Some(d(2_000)));
        assert_eq!(g_adj.get_value("ne.sch3.l3").as_money(), Some(d(38_000)));
        assert_eq!(
            g_adj.get_value("ne.sch3.l4").as_rate(),
            Some(Rate::decimal("0.40000").unwrap())
        );

        // Explicit ne.sch3.ne_adjustments overrides default proration (39k / 95k = 0.410526... -> 0.41053)
        g_adj.set_value("ne.sch3.ne_adjustments", Value::Money(d(1_000)));
        assert_eq!(g_adj.get_value("ne.sch3.l2").as_money(), Some(d(1_000)));
        assert_eq!(g_adj.get_value("ne.sch3.l3").as_money(), Some(d(39_000)));
        assert_eq!(
            g_adj.get_value("ne.sch3.l4").as_rate(),
            Some(Rate::new(41_053, 100_000))
        );

        // When no W-2 wages exist, Line 2 prorates by ne_gross / fed_agi
        let mut g_now2 = setup_ne_with_fed_graph();
        g_now2.set_value("us.filing_status", Value::Enum("single".into()));
        g_now2.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        g_now2.set_value("us.1099-int.0.box1", Value::Money(d(104_000)));
        g_now2.set_value("us.sch1.alimony_paid", Value::Money(d(4_000)));
        g_now2.set_value("ne.sch3.ne_other_income", Value::Money(d(25_000)));
        assert_eq!(g_now2.get_value("ne.sch3.l2").as_money(), Some(d(1_000)));
        assert_eq!(g_now2.get_value("ne.sch3.l3").as_money(), Some(d(24_000)));
        assert_eq!(
            g_now2.get_value("ne.sch3.l4").as_rate(),
            Some(Rate::decimal("0.24000").unwrap())
        );

        // Part-year fallback when NO W-2 state codes are present uses us.f1040.l1z
        let mut g_nostate = setup_ne_with_fed_graph();
        g_nostate.set_value("us.filing_status", Value::Enum("single".into()));
        g_nostate.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        g_nostate.set_value("us.w2.0.box1", Value::Money(d(45_000)));
        assert_eq!(
            g_nostate.get_value("ne.sch3.l1").as_money(),
            Some(d(45_000))
        );
        assert_eq!(g_nostate.get_value("ne.sch3.l4").as_rate(), Some(Rate::ONE));
    }

    #[test]
    fn phase2_schedule2_ostc_guards_and_local_tax_and_scope() {
        let mut g = setup_ne_with_fed_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("NE".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(30_000)));
        g.set_value("us.w2.1.box15", Value::Text("OH".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(30_000)));
        g.set_value("ne.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ne.ostc.other_state", Value::Text("OH".into()));
        g.set_value("ne.ostc.qualifying_income", Value::Money(d(30_000)));
        g.set_value("ne.ostc.tax_paid", Value::Money(d(1_500)));
        g.set_value("ne.ostc.is_local_tax", Value::Bool(true));

        // Political subdivision of another U.S. state (ne.ostc.is_local_tax = true) is ALLOWED
        assert_eq!(
            g.get_value("ne.sch2.l3").as_rate(),
            Some(Rate::new(33_333, 100_000))
        );
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(d(1_130)));
        assert_eq!(g.get_value("ne.f1040n.l19").as_money(), Some(d(1_130)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // DC is allowed
        g.set_value("ne.ostc.is_local_tax", Value::Bool(false));
        g.set_value("ne.ostc.other_state", Value::Text("DC".into()));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(d(1_130)));

        // Part-year resident claiming Schedule II emits Error + $0
        g.set_value("ne.ostc.other_state", Value::Text("IA".into()));
        g.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ne.f1040n.l19").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ne.other_state_credit_claimed")
        }));

        // Nonresident claiming Schedule II emits Error + $0
        g.set_value("ne.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ne.other_state_credit_claimed")
        }));

        // Foreign tax flag emits Error + $0
        g.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ne.ostc.is_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "ne.ostc.is_foreign")
        }));

        // Foreign / territory code emits Error + $0
        g.set_value("ne.ostc.is_foreign", Value::Bool(false));
        g.set_value("ne.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ne.ostc.other_state")
        }));

        // No-income-tax state (SD / TX) emits Error + $0
        g.set_value("ne.ostc.other_state", Value::Text("SD".into()));
        assert_eq!(g.get_value("ne.sch2.l6").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ne.ostc.other_state")
        }));

        // Mixed spousal residency triggers Unsupported
        g.set_value("ne.other_state_credit_claimed", Value::Bool(false));
        g.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ne.nr.mixed_spousal_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ne.nr.mixed_spousal_residency")
        }));

        // Unrecognized residency triggers Unsupported
        g.set_value("ne.nr.mixed_spousal_residency", Value::Bool(false));
        g.set_value("ne.residency", Value::Enum("unsupported_test".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "ne.residency")
        }));
    }

    #[test]
    fn phase2_incremental_parity_across_residency_and_ostc_toggles() {
        let mut live = setup_ne_with_fed_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("NE".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let fy_tax = live.get_value("ne.summary.total_tax").as_money().unwrap();
        assert!(fy_tax > Money::ZERO);

        // Toggle to nonresident (full NE source)
        live.set_value("ne.residency", Value::Enum("nonresident".into()));
        let nr_tax = live.get_value("ne.summary.total_tax").as_money().unwrap();
        assert_eq!(nr_tax, fy_tax);
        assert_eq!(
            live.get_value("ne.f1040n.l18").as_money(),
            Some(Money::ZERO)
        );

        // Toggle to part-year resident
        live.set_value("ne.residency", Value::Enum("part_year_resident".into()));
        assert_eq!(
            live.get_value("ne.summary.total_tax").as_money(),
            Some(fy_tax)
        );

        // Toggle back to FY + apply OSTC + verify incremental parity vs cold graph
        live.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ne.other_state_credit_claimed", Value::Bool(true));
        live.set_value("ne.ostc.other_state", Value::Text("NY".into()));
        live.set_value("ne.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("ne.ostc.tax_paid", Value::Money(d(3_000)));
        let ostc_tax = live.get_value("ne.summary.total_tax").as_money().unwrap();
        assert!(ostc_tax < fy_tax);

        let mut cold = setup_ne_with_fed_graph();
        cold.set_value("us.filing_status", Value::Enum("single".into()));
        cold.set_value("ne.residency", Value::Enum("full_year_resident".into()));
        cold.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        cold.set_value("us.w2.0.box15", Value::Text("NE".into()));
        cold.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        cold.set_value("us.w2.0.box17", Value::Money(d(3_500)));
        cold.set_value("ne.other_state_credit_claimed", Value::Bool(true));
        cold.set_value("ne.ostc.other_state", Value::Text("NY".into()));
        cold.set_value("ne.ostc.qualifying_income", Value::Money(d(40_000)));
        cold.set_value("ne.ostc.tax_paid", Value::Money(d(3_000)));
        cold.recompute_all();
        assert_eq!(live.values(), cold.values());
    }

    #[test]
    fn form_required_and_export_cover_match_f1040n_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("f1040n", &graph), Some(false));
        assert_eq!(m.form_required("ne.f1040n", &graph), Some(false));

        let cover_no_refund = m.export_cover(&graph).unwrap();
        assert_eq!(
            cover_no_refund.mailing_address,
            vec![
                "Nebraska Department of Revenue",
                "PO Box 98934",
                "Lincoln, NE 68509-8934",
            ]
        );

        let mut refund_graph = Graph::new();
        m.register_rules(&mut refund_graph).unwrap();
        refund_graph.set_value(
            "ne.estimated_payments",
            Value::Money(Money::from_dollars(300)),
        );
        refund_graph.recompute_all();
        let cover_refund = m.export_cover(&refund_graph).unwrap();
        assert_eq!(
            cover_refund.mailing_address,
            vec![
                "Nebraska Department of Revenue",
                "PO Box 98912",
                "Lincoln, NE 68509-8912",
            ]
        );
        assert!(
            !cover_refund
                .attachments
                .iter()
                .any(|a| a.contains("1040N-V"))
        );

        let mut due_graph = Graph::new();
        m.register_rules(&mut due_graph).unwrap();
        due_graph.set_value("ne.use_tax", Value::Money(Money::from_dollars(50)));
        due_graph.recompute_all();
        let cover_due = m.export_cover(&due_graph).unwrap();
        assert_eq!(cover_due.mailing_address, cover_no_refund.mailing_address);
        assert!(cover_due.attachments.iter().any(|a| a.contains("1040N-V")));
    }
}
