//! Nebraska tax year 2025 module (`ne` — Form 1040N, Schedule I, and Schedule II).
//!
//! Implements Tier 1 full-year Nebraska resident individual income tax per
//! `research/specs/2025/ne/resident.md` and `crates/t4a-states-2025/params/ne.toml`:
//! - Federal AGI (`us.f1040.l11a`) starting point (`Form 1040N Line 5`)
//! - Nebraska standard deduction (`$8,600` / `$17,200` / `$12,600` + age 65+/blind `$2,000`/
//!   `$1,650`, dependent cap `min(us.std_deduction.total, chart)`) vs. Nebraska itemized deductions
//!   (`us.scha.l17 - us.scha.l5a` state/local income tax unless `us.scha.sales_tax_election`),
//!   taking `max(std, ne_itemized)` (`Line 10`)
//! - Schedule I additions (non-Nebraska state/local bond interest) and subtractions (state
//!   income tax refund, U.S. government obligation interest/dividends, 100% Social Security
//!   exemption `Line 31`)
//! - TY2025 LB 754 progressive brackets (`2.46% / 3.51% / 5.01% / 5.20%`, `Line 15`)
//! - `$171` nonrefundable Nebraska personal exemption credit (`Line 18`)
//! - `Line 35` Federal Tax Liability Worksheet cap when net AGI adjustments `< $5,000`
//! - Refundable Nebraska Earned Income Credit (`10%` of federal EIC, `Line 44`)
//! - Nebraska W-2 / 1099 / W-2G withholding (`Lines 36–37`), estimated payments (`Line 40`),
//!   use tax (`Line 58`), and balance due / overpayment / refund (`Lines 59–63`)
//! - Explicit `Unsupported` scope guard (`ne.scope`) for non-full-year residency (`Schedule III`),
//!   `ne.other_state_credit_claimed` (`Schedule II`), `Line 16` other tax, `Form 2441N`,
//!   `Form PTC`, and `ne.unsupported.*` flags.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Nebraska TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ne.toml");

const CITE_F1040N: &str = "nedor.f1040n.2025 pp.1-3; nedor.booklet.2025 pp.11-22";
const CITE_SCH1: &str =
    "nedor.schs.2025 p.1; nedor.booklet.2025 pp.24-27; Neb. Rev. Stat. § 77-2716";
const CITE_SCH2: &str = "nedor.schs.2025 p.2; nedor.f1040n.2025 p.2 Line 19";
const CITE_SCOPE: &str =
    "nedor.f1040n.2025 pp.1-3; nedor.booklet.2025 pp.6-22; nedor.schs.2025 pp.1-3";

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

/// Verified TY2025 Nebraska tax parameters from `params/ne.toml`.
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

/// Nebraska TY2025 [`StateModule`] (`Form 1040N`).
#[derive(Debug, Clone, Default)]
pub struct Nebraska2025;

impl StateModule for Nebraska2025 {
    fn state_code(&self) -> &str {
        "ne"
    }

    fn display_name(&self) -> &str {
        "Nebraska"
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
                "Form 1040N Schedule II — Credit for Tax Paid to Another State",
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

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let b = |id: &str| graph.get_value(id).as_bool().unwrap_or(false);
        match form {
            "f1040n" | "ne.f1040n" => Some(true),
            "sch1" | "ne.sch1" => {
                Some(m("ne.sch1.l13") > Money::ZERO || m("ne.sch1.l44") > Money::ZERO)
            }
            "sch2" | "ne.sch2" => Some(b("ne.other_state_credit_claimed")),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let refund = graph
            .get_value("ne.f1040n.l63")
            .as_money()
            .unwrap_or(Money::ZERO);
        let due = graph
            .get_value("ne.f1040n.l59")
            .as_money()
            .unwrap_or(Money::ZERO);
        // nedor.f1040n.2025 p.3 & nedor.booklet.2025 PDF p.36 ("Mail returns requesting a refund to")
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
        // nedor.booklet.2025 pp.6, 17-18 & nedor.f1040n.2025 p.3
        let mut attachments = vec![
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
            register_tax_and_credits(g, p)?;
            register_payments_and_summary(g, p)?;
            register_form_boxes(g, p)?;
            register_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let p = Params::load();
        register_tier1_resident_interview(registry, "ne", "Nebraska", CITE_F1040N, false);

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
        "ne.sch1.l13",
        "Total adjustments increasing federal AGI",
        "ne.sch1.l3",
        CITE_SCH1,
        &["ne.sch1.l3"],
        |ctx| ctx.get_money("ne.sch1.l3").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l14",
        "State income tax refund deduction",
        "Federal Schedule 1 Line 1 taxable state/local income tax refund",
        CITE_SCH1,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l15",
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
        "ne.sch1.l17",
        "Total U.S. government obligations",
        "ne.sch1.l15",
        CITE_SCH1,
        &["ne.sch1.l15"],
        |ctx| ctx.get_money("ne.sch1.l15").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l31",
        "Social Security benefits included in federal AGI",
        "Form 1040 Line 6b (100% exempt in Nebraska)",
        CITE_SCH1,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.sch1.l44",
        "Total adjustments decreasing federal AGI",
        "ne.sch1.l14 + ne.sch1.l17 + ne.sch1.l31",
        CITE_SCH1,
        &["ne.sch1.l14", "ne.sch1.l17", "ne.sch1.l31"],
        |ctx| {
            (ctx.get_money("ne.sch1.l14")
                + ctx.get_money("ne.sch1.l17")
                + ctx.get_money("ne.sch1.l31"))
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
        "us.scha.l17 if itemizing on federal Schedule A, else $0",
        CITE_F1040N,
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
        "ne.sch1.l13",
        CITE_F1040N,
        &["ne.sch1.l13"],
        |ctx| ctx.get_money("ne.sch1.l13").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l13",
        "Adjustments decreasing federal AGI",
        "ne.sch1.l44",
        CITE_F1040N,
        &["ne.sch1.l44"],
        |ctx| ctx.get_money("ne.sch1.l44").non_negative().round_dollars(),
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

fn register_tax_and_credits(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "ne.f1040n.l15",
        "Nebraska income tax",
        "LB 754 progressive 2.46% / 3.51% / 5.01% / 5.20% tax on Nebraska taxable income",
        &p.tax_brackets.source,
        &["us.filing_status", "ne.f1040n.l14"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_brackets(ctx.get_money("ne.f1040n.l14"), brackets.for_status(status))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l16",
        "Nebraska other tax",
        "$0 in Tier 1 (Unsupported if Form 4972 or Form 5329 / Sch 2 Line 8 tax applies)",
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
        "ne.f1040n.l4 * $171",
        &p.personal_exemption_credit.source,
        &["ne.f1040n.l4"],
        move |ctx| {
            let count = ctx.get_integer("ne.f1040n.l4").max(0);
            Money::from_cents(count.saturating_mul(per_ex.cents()))
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l19",
        "Credit for tax paid to another state",
        "$0 in Tier 1 (Unsupported if Schedule II claimed)",
        CITE_SCH2,
        &["ne.other_state_credit_claimed"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "ne.f1040n.l34",
        "Total nonrefundable credits",
        "ne.f1040n.l18",
        CITE_F1040N,
        &["ne.f1040n.l18"],
        |ctx| {
            ctx.get_money("ne.f1040n.l18")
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
        "2025 Nebraska estimated tax payments",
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
        "10% of federal EIC (us.f1040.l27a), rounded to whole dollars",
        &p.eitc.source,
        &["us.f1040.l27a"],
        move |ctx| {
            ctx.get_money("us.f1040.l27a")
                .non_negative()
                .mul_rate_dollars(eitc_rate)
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l53",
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
        "ne.f1040n.l55",
        "Actual tax paid",
        "ne.f1040n.l53 on original return",
        CITE_F1040N,
        &["ne.f1040n.l53"],
        |ctx| ctx.get_money("ne.f1040n.l53").round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l57",
        "Total tax and underpayment penalty",
        "ne.f1040n.l35 (Line 56 penalty = $0 in Tier 1)",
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
        "ne.f1040n.l58",
        "Nebraska use tax due",
        "ne.use_tax (default $0)",
        &p.use_tax.source,
        &["ne.use_tax"],
        |ctx| ctx.get_money("ne.use_tax").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "ne.f1040n.l59",
        "Total amount due",
        "max(0, ne.f1040n.l57 + ne.f1040n.l58 - ne.f1040n.l55)",
        &p.payment_thresholds.source,
        &["ne.f1040n.l57", "ne.f1040n.l58", "ne.f1040n.l55"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l57") + ctx.get_money("ne.f1040n.l58")
                - ctx.get_money("ne.f1040n.l55"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l60",
        "Overpayment",
        "max(0, ne.f1040n.l55 - (ne.f1040n.l57 + ne.f1040n.l58))",
        CITE_F1040N,
        &["ne.f1040n.l55", "ne.f1040n.l57", "ne.f1040n.l58"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l55")
                - (ctx.get_money("ne.f1040n.l57") + ctx.get_money("ne.f1040n.l58")))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l61",
        "Overpayment applied to 2026 estimated tax",
        "min(ne.f1040n.l60, max(0, ne.refund.apply_to_estimated_tax))",
        CITE_F1040N,
        &["ne.f1040n.l60", "ne.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ne.refund.apply_to_estimated_tax")
                .non_negative()
                .min(ctx.get_money("ne.f1040n.l60"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "ne.f1040n.l63",
        "Nebraska refund",
        "max(0, ne.f1040n.l60 - ne.f1040n.l61)",
        &p.payment_thresholds.source,
        &["ne.f1040n.l60", "ne.f1040n.l61"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l60") - ctx.get_money("ne.f1040n.l61"))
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
        "ne.f1040n.l35 + ne.f1040n.l58",
        CITE_F1040N,
        &["ne.f1040n.l35", "ne.f1040n.l58"],
        |ctx| (ctx.get_money("ne.f1040n.l35") + ctx.get_money("ne.f1040n.l58")).round_dollars(),
    )?;

    money_node(
        g,
        "ne.summary.refund_or_owed",
        "Nebraska summary refund (+) or owed (-)",
        "ne.f1040n.l55 - (ne.f1040n.l35 + ne.f1040n.l58)",
        CITE_F1040N,
        &["ne.f1040n.l55", "ne.f1040n.l35", "ne.f1040n.l58"],
        |ctx| {
            (ctx.get_money("ne.f1040n.l55")
                - (ctx.get_money("ne.f1040n.l35") + ctx.get_money("ne.f1040n.l58")))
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
                let actual = ctx.get_str("ne.residency").unwrap_or("full_year_resident");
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
        "Nebraska Tier 1 scope guard",
        "Enforces full-year resident Form 1040N scope and emits Unsupported for Schedule III residency, Schedule II other-state credit, Line 16 other tax, Form 2441N, Form PTC, and ne.unsupported.* flags",
        CITE_SCOPE,
        &[
            "ne.residency",
            "ne.other_state_credit_claimed",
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
            if ctx.get_str("ne.residency") != Some("full_year_resident") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nebraska Form 1040N Tier 1 supports full-year residents only; Schedule III partial-year/nonresident is outside Tier 1 scope",
                    vec!["ne.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("ne.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Nebraska credit for tax paid to another state (Form 1040N Line 19 / Schedule II) is outside Tier 1 scope",
                    vec!["ne.other_state_credit_claimed".into()],
                    Some(CITE_SCH2.into()),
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
                    "Other Nebraska credits (Lines 20-33, 41, 43, 46-51)",
                    CITE_F1040N,
                ),
                (
                    "ne.k1n_ptet_withholding",
                    "Schedule K-1N / PTET withholding (Lines 38-39)",
                    CITE_F1040N,
                ),
                (
                    "ne.underpayment_penalty",
                    "Form 2210N underpayment penalty (Line 56)",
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

/// Builds the Nebraska TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Nebraska2025)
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
        m.register_rules(&mut graph).expect("ne register_rules");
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
        assert_eq!(
            p.standard_deduction.basic.single,
            Money::from_dollars(8_600)
        );
        assert_eq!(p.standard_deduction.basic.mfj, Money::from_dollars(17_200));
        assert_eq!(p.standard_deduction.basic.hoh, Money::from_dollars(12_600));
        assert_eq!(p.personal_exemption_credit.amount, Money::from_dollars(171));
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
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
        assert_eq!(m.primary_form(), Some("ne.f1040n"));
        assert_eq!(m.forms().len(), 3);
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
    }

    #[test]
    fn ne_itemized_deductions_and_sales_tax_election() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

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

        // Federal itemized = $12,000 state tax + $14,000 charity = $26,000.
        // Line 8 subtracts $12,000 state income tax -> NE itemized = $14,000 (> $8,600 std ded).
        assert_eq!(
            g.get_value("ne.f1040n.l8").as_money(),
            Some(Money::from_dollars(12_000))
        );
        assert_eq!(
            g.get_value("ne.f1040n.l9").as_money(),
            Some(Money::from_dollars(14_000))
        );
        assert_eq!(
            g.get_value("ne.f1040n.l10").as_money(),
            Some(Money::from_dollars(14_000))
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
            "../../../fixtures/states/2025/ne/ne-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ne/ne-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_pension() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ne/ne-senior-ss-pension.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ne/ne-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ne/ne-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ne.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ne/ne-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["ne.residency".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_match_f1040n_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("f1040n", &graph), Some(true));
        assert_eq!(m.form_required("ne.f1040n", &graph), Some(true));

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
