//! Montana tax year 2025 module (`mt` — Form 2, Schedule I, Schedule III, and Schedule IV).
//!
//! Implements Tier 1 full-year Montana resident individual income tax per
//! `research/specs/2025/mt/resident.md` and `crates/t4a-states-2025/params/mt.toml`:
//! - Post-SB 121 federal taxable income starting point (`Form 2, Lines 1–3`: Federal AGI
//!   `us.f1040.l11b` minus Form 1040 `l12e` standard/itemized deduction and `l13b` Schedule 1-A
//!   deductions, excluding `l13a` QBI deduction)
//! - Schedule I additions (non-Montana municipal bond interest, Worksheet B state income tax
//!   itemized deduction addback) and subtractions (state income tax refund, U.S. government
//!   obligation interest/dividends, Tier I & Tier II Railroad Retirement benefits; taxable Social
//!   Security remains taxed)
//! - TY2025 `$5,660` (`$11,320` MFJ both 65+) age 65+ subtraction (`Line 6`)
//! - Form 2 Page 2 bifurcated tax calculation (`4.7% / 5.9%` ordinary brackets + stacked
//!   `3.0% / 4.1%` net long-term capital gains brackets)
//! - Refundable Montana Earned Income Tax Credit (`10%` of federal EIC, `Line 15`)
//! - Montana W-2 / 1099 / W-2G withholding (`Lines 11a–11b`), estimated payments (`Line 12`),
//!   and tax due / overpayment / refund (`Lines 21–26`)
//! - Explicit `Unsupported` scope guard (`mt.scope`) for non-full-year residency (`Schedule II`),
//!   `mt.other_state_credit_claimed` (`Schedule III Part II`), `mt.unsupported.*`, and
//!   out-of-scope Schedule I/III/IV/2EC items.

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

/// The Montana TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/mt.toml");

const CITE_F2: &str = "mtdor.f2.2025 pp.1-2; mtdor.i2.2025 pp.4-13";
const CITE_SCH1: &str = "mtdor.sch1.2025; mtdor.i2.2025 pp.15-22";
const CITE_SCH3: &str = "mtdor.sch3.2025 pp.1-2";
const CITE_SCOPE: &str = "mtdor.i2.2025 pp.4-8, 16-22; mtdor.sch2.2025; mtdor.sch3.2025; mtdor.sch4.2025; mtdor.sch2ec.2025";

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
pub struct CapitalGainsBracketsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub low_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub high_rate: Rate,
    pub threshold: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeniorSubtractionParams {
    pub source: String,
    pub note: String,
    pub per_taxpayer_65_plus: Money,
    pub mfj_both_65_plus: Money,
    pub aged_born_before: String,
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
pub struct ConformityParams {
    pub source: String,
    pub note: String,
    pub includes_fed_qbi_deduction: bool,
    pub includes_fed_sch1a_deduction: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub railroad_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
    pub msa_limit_per_taxpayer: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElderlyHomeownerRenterCreditParams {
    pub source: String,
    pub max_credit: Money,
    pub gross_household_income_limit: Money,
    pub standard_exclusion: Money,
}

/// Verified TY2025 Montana tax parameters from `params/mt.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub capital_gains_brackets: CapitalGainsBracketsParams,
    pub senior_subtraction: SeniorSubtractionParams,
    pub eitc: EitcParams,
    pub conformity: ConformityParams,
    pub elderly_homeowner_renter_credit: ElderlyHomeownerRenterCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/mt.toml"))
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

/// Montana TY2025 [`StateModule`] (`Form 2`).
#[derive(Debug, Clone, Default)]
pub struct Montana2025;

impl StateModule for Montana2025 {
    fn state_code(&self) -> &str {
        "mt"
    }

    fn display_name(&self) -> &str {
        "Montana"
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
        Some("mt.f2")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("mt.f2", "Form 2 — Montana Individual Income Tax Return"),
            StateFormMeta::new(
                "mt.sch1",
                "Form 2 Schedule I — Montana Additions and Subtractions",
            ),
            StateFormMeta::new("mt.sch3", "Form 2 Schedule III — Nonrefundable Credits"),
            StateFormMeta::new(
                "mt.sch4",
                "Form 2 Schedule IV — Other Taxes, Penalties, and Contributions",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("mt.summary.total_tax".into()),
            refund_or_owed_line: Some("mt.summary.refund_or_owed".into()),
            agi_line: Some("mt.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f2" | "mt.f2" => Some(true),
            "sch1" | "mt.sch1" => {
                Some(m("mt.sch1.l7") > Money::ZERO || m("mt.sch1.l24") > Money::ZERO)
            }
            "sch3" | "mt.sch3" => Some(m("mt.f2.l9") > Money::ZERO),
            "sch4" | "mt.sch4" => Some(false),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mt.f2.l22")
            .as_money()
            .unwrap_or(Money::ZERO);
        // mtdor.i2.2025 pp.3-4, 10 (PDF pp.9-10, 16: "Paper Filing", mailing addresses & Line 22)
        let mailing_address = if due > Money::ZERO {
            vec![
                "Montana Department of Revenue".into(),
                "PO Box 6308".into(),
                "Helena, MT 59604-6308".into(),
            ]
        } else {
            vec![
                "Montana Department of Revenue".into(),
                "PO Box 6577".into(),
                "Helena, MT 59604-6577".into(),
            ]
        };
        let mut attachments = vec![
            "Attach Forms W-2 and 1099 reporting Montana withholding; do not use staples.".into(),
            "Include a copy of federal Form 1040 (with federal schedules) and Montana Schedule I if applicable."
                .into(),
            "Sign and date Form 2 page 2 (both spouses must sign if filing a joint return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Montana Department of Revenue\" with SSN and \"tax year 2025\"."
                    .into(),
            );
            attachments.push(
                "Include the Montana payment voucher (available at revenue.mt.gov) on top with payment."
                    .into(),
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
            register_form2_starting_and_taxable(g, p)?;
            register_form2_page2_tax(g, p)?;
            register_form2_payments_and_summary(g, p)?;
            register_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "mt", "Montana", CITE_F2, false);

        for (fact, kind, label, cite) in [
            (
                "mt.muni_interest_non_mt",
                QuestionKind::Money,
                "Interest and dividends from non-Montana state or municipal bonds",
                CITE_SCH1,
            ),
            (
                "mt.scha_local_income_tax",
                QuestionKind::Money,
                "Local income taxes (excluding state income taxes) deducted on federal Schedule A Line 5a",
                CITE_SCH1,
            ),
            (
                "mt.rrb_tier2",
                QuestionKind::Money,
                "Taxable Tier II Railroad Retirement benefits included in federal income",
                CITE_SCH1,
            ),
            (
                "mt.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Montana overpayment to apply to 2026 estimated tax",
                CITE_F2,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "mt", label).with_citation(cite));
        }
    }
}

fn register_schedule_1(g: &mut Graph) -> Result<(), GraphError> {
    money_node(
        g,
        "mt.sch1.l1",
        "Non-Montana state and municipal bond interest",
        "mt.muni_interest_non_mt (default $0)",
        CITE_SCH1,
        &["mt.muni_interest_non_mt"],
        |ctx| {
            ctx.get_money("mt.muni_interest_non_mt")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.sch1.l4",
        "State income tax itemized deduction addback (Worksheet B)",
        "If federal Schedule A used: min(max(0, us.scha.l5e - (mt.scha_local_income_tax + us.scha.l5b + us.scha.l5c)), max(0, us.scha.l17 - us.std_deduction.total)), else $0",
        CITE_SCH1,
        &[
            "us.f1040.itemizes",
            "us.scha.l5e",
            "us.scha.l5b",
            "us.scha.l5c",
            "us.scha.l17",
            "us.std_deduction.total",
            "mt.scha_local_income_tax",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let non_state_salt = ctx.get_money("mt.scha_local_income_tax").non_negative()
                + ctx.get_money("us.scha.l5b").non_negative()
                + ctx.get_money("us.scha.l5c").non_negative();
            let state_income_salt =
                (ctx.get_money("us.scha.l5e").non_negative() - non_state_salt).non_negative();
            let excess_over_std = (ctx.get_money("us.scha.l17").non_negative()
                - ctx.get_money("us.std_deduction.total").non_negative())
            .non_negative();
            state_income_salt.min(excess_over_std).round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.sch1.l7",
        "Total Montana additions",
        "mt.sch1.l1 + mt.sch1.l4",
        CITE_SCH1,
        &["mt.sch1.l1", "mt.sch1.l4"],
        |ctx| {
            (ctx.get_money("mt.sch1.l1") + ctx.get_money("mt.sch1.l4"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.sch1.l8",
        "State income tax refunds",
        "Federal Schedule 1 Line 1 taxable state/local income tax refund",
        CITE_SCH1,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "mt.sch1.l9",
        "U.S. government bond interest and dividends",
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
        "mt.sch1.l22",
        "Tier I Railroad Retirement benefits included in federal AGI",
        "Proportional Tier I RRB share of Form 1040 Line 6b (Social Security is NOT subtracted)",
        CITE_SCH1,
        &["us.f1040.l6b", "us.ssa1099.benefits", "us.rrb-1099.*.box5"],
        |ctx| {
            let rrb_box5 = ctx.sum_money("us.rrb-1099.*.box5").non_negative();
            if rrb_box5 <= Money::ZERO {
                return Money::ZERO;
            }
            let ssa = ctx.get_money("us.ssa1099.benefits").non_negative();
            let total_ben = ssa + rrb_box5;
            let taxable = ctx.get_money("us.f1040.l6b").non_negative();
            let share = rrb_box5.ratio(total_ben).unwrap_or(Rate::ZERO);
            taxable.mul_rate_dollars(share)
        },
    )?;

    money_node(
        g,
        "mt.sch1.l23",
        "Tier II Railroad Retirement benefits",
        "mt.rrb_tier2 (default $0)",
        CITE_SCH1,
        &["mt.rrb_tier2"],
        |ctx| ctx.get_money("mt.rrb_tier2").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "mt.sch1.l24",
        "Total Montana subtractions",
        "mt.sch1.l8 + mt.sch1.l9 + mt.sch1.l22 + mt.sch1.l23",
        CITE_SCH1,
        &["mt.sch1.l8", "mt.sch1.l9", "mt.sch1.l22", "mt.sch1.l23"],
        |ctx| {
            (ctx.get_money("mt.sch1.l8")
                + ctx.get_money("mt.sch1.l9")
                + ctx.get_money("mt.sch1.l22")
                + ctx.get_money("mt.sch1.l23"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_form2_starting_and_taxable(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "mt.f2.l1",
        "Federal adjusted gross income",
        "Form 1040 Line 11b (or 11a), rounded to whole dollars",
        CITE_F2,
        &["us.f1040.l11b", "us.f1040.l11a"],
        fed_agi,
    )?;

    money_node(
        g,
        "mt.f2.l2",
        "Federal deductions (standard/itemized + Schedule 1-A, excluding QBI)",
        "us.f1040.l12e + us.f1040.l13b",
        CITE_F2,
        &["us.f1040.l12e", "us.f1040.l13b"],
        |ctx| {
            (ctx.get_money("us.f1040.l12e").non_negative()
                + ctx.get_money("us.f1040.l13b").non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l3",
        "Federal taxable income (excluding QBI deduction)",
        "max(0, mt.f2.l1 - mt.f2.l2)",
        CITE_F2,
        &["mt.f2.l1", "mt.f2.l2"],
        |ctx| {
            (ctx.get_money("mt.f2.l1") - ctx.get_money("mt.f2.l2"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l4",
        "Montana additions",
        "mt.sch1.l7",
        CITE_F2,
        &["mt.sch1.l7"],
        |ctx| ctx.get_money("mt.sch1.l7").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "mt.f2.l5",
        "Montana subtractions",
        "mt.sch1.l24",
        CITE_F2,
        &["mt.sch1.l24"],
        |ctx| ctx.get_money("mt.sch1.l24").non_negative().round_dollars(),
    )?;

    let senior_params = p.senior_subtraction.clone();
    money_node(
        g,
        "mt.f2.l6",
        "Age 65+ subtraction",
        "$5,660 per taxpayer age 65 or older by year-end ($11,320 if MFJ and both 65+)",
        &p.senior_subtraction.source,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp_65 = is_age_65_plus(ctx, "taxpayer", &senior_params.aged_born_before);
            let sp_65 = status == FilingStatus::Mfj
                && is_age_65_plus(ctx, "spouse", &senior_params.aged_born_before);
            if tp_65 && sp_65 {
                senior_params.mfj_both_65_plus
            } else if tp_65 || sp_65 {
                senior_params.per_taxpayer_65_plus
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "mt.f2.l7",
        "Montana taxable income",
        "max(0, mt.f2.l3 + mt.f2.l4 - mt.f2.l5 - mt.f2.l6)",
        CITE_F2,
        &["mt.f2.l3", "mt.f2.l4", "mt.f2.l5", "mt.f2.l6"],
        |ctx| {
            (ctx.get_money("mt.f2.l3") + ctx.get_money("mt.f2.l4")
                - ctx.get_money("mt.f2.l5")
                - ctx.get_money("mt.f2.l6"))
            .non_negative()
            .round_dollars()
        },
    )?;

    Ok(())
}

fn register_form2_page2_tax(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "mt.f2.p2.l1",
        "Total Montana taxable income",
        "mt.f2.l7",
        CITE_F2,
        &["mt.f2.l7"],
        |ctx| ctx.get_money("mt.f2.l7").non_negative(),
    )?;

    money_node(
        g,
        "mt.f2.p2.l2",
        "Net long-term capital gains",
        "max(0, min(us.schd.l15, us.schd.l16)) if Schedule D present, else max(0, us.f1040.l7a)",
        CITE_F2,
        &["us.schd.l15", "us.schd.l16", "us.f1040.l7a"],
        |ctx| {
            let ltcg = if !ctx.get("us.schd.l16").is_absent() {
                ctx.get_money("us.schd.l15")
                    .min(ctx.get_money("us.schd.l16"))
            } else {
                ctx.get_money("us.f1040.l7a")
            };
            ltcg.non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.p2.l3",
        "Taxable net long-term capital gains",
        "min(mt.f2.p2.l1, mt.f2.p2.l2)",
        CITE_F2,
        &["mt.f2.p2.l1", "mt.f2.p2.l2"],
        |ctx| {
            ctx.get_money("mt.f2.p2.l1")
                .min(ctx.get_money("mt.f2.p2.l2"))
                .non_negative()
        },
    )?;

    money_node(
        g,
        "mt.f2.p2.l4",
        "Montana ordinary taxable income",
        "max(0, mt.f2.p2.l1 - mt.f2.p2.l3)",
        CITE_F2,
        &["mt.f2.p2.l1", "mt.f2.p2.l3"],
        |ctx| {
            (ctx.get_money("mt.f2.p2.l1") - ctx.get_money("mt.f2.p2.l3"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let cg_params = p.capital_gains_brackets.clone();
    money_node(
        g,
        "mt.f2.p2.l5",
        "Net LTCG 3% bracket threshold",
        "$21,100 (single/MFS), $31,700 (HoH), $42,200 (MFJ/QSS)",
        &p.capital_gains_brackets.source,
        &["us.filing_status"],
        move |ctx| *cg_params.threshold.get(FilingStatus::from_ctx(ctx)),
    )?;

    money_node(
        g,
        "mt.f2.p2.l6",
        "Remaining 3% LTCG bracket room",
        "max(0, mt.f2.p2.l5 - mt.f2.p2.l4)",
        CITE_F2,
        &["mt.f2.p2.l5", "mt.f2.p2.l4"],
        |ctx| {
            (ctx.get_money("mt.f2.p2.l5") - ctx.get_money("mt.f2.p2.l4"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.p2.l7",
        "Net LTCG taxed at 3.0%",
        "min(mt.f2.p2.l3, mt.f2.p2.l6)",
        CITE_F2,
        &["mt.f2.p2.l3", "mt.f2.p2.l6"],
        |ctx| {
            ctx.get_money("mt.f2.p2.l3")
                .min(ctx.get_money("mt.f2.p2.l6"))
                .non_negative()
        },
    )?;

    let low_rate = p.capital_gains_brackets.low_rate;
    money_node(
        g,
        "mt.f2.p2.l8",
        "3.0% net LTCG tax",
        "round_dollars(mt.f2.p2.l7 * 3.0%)",
        &p.capital_gains_brackets.source,
        &["mt.f2.p2.l7"],
        move |ctx| ctx.get_money("mt.f2.p2.l7").mul_rate_dollars(low_rate),
    )?;

    money_node(
        g,
        "mt.f2.p2.l9",
        "Net LTCG taxed at 4.1%",
        "max(0, mt.f2.p2.l3 - mt.f2.p2.l6)",
        CITE_F2,
        &["mt.f2.p2.l3", "mt.f2.p2.l6"],
        |ctx| {
            (ctx.get_money("mt.f2.p2.l3") - ctx.get_money("mt.f2.p2.l6"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let high_rate = p.capital_gains_brackets.high_rate;
    money_node(
        g,
        "mt.f2.p2.l10",
        "4.1% net LTCG tax",
        "round_dollars(mt.f2.p2.l9 * 4.1%)",
        &p.capital_gains_brackets.source,
        &["mt.f2.p2.l9"],
        move |ctx| ctx.get_money("mt.f2.p2.l9").mul_rate_dollars(high_rate),
    )?;

    money_node(
        g,
        "mt.f2.p2.l11",
        "Total net LTCG tax",
        "mt.f2.p2.l8 + mt.f2.p2.l10 ($0 if l2 <= $0)",
        &p.capital_gains_brackets.source,
        &["mt.f2.p2.l2", "mt.f2.p2.l8", "mt.f2.p2.l10"],
        |ctx| {
            if ctx.get_money("mt.f2.p2.l2") <= Money::ZERO {
                Money::ZERO
            } else {
                (ctx.get_money("mt.f2.p2.l8") + ctx.get_money("mt.f2.p2.l10"))
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;

    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "mt.f2.p2.l12",
        "Montana ordinary income tax",
        "4.7% / 5.9% progressive tax on Montana ordinary taxable income",
        &p.tax_brackets.source,
        &["us.filing_status", "mt.f2.p2.l4"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            eval_brackets(ctx.get_money("mt.f2.p2.l4"), brackets.for_status(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.p2.l13",
        "Total Montana resident tax",
        "mt.f2.p2.l11 + mt.f2.p2.l12",
        CITE_F2,
        &["mt.f2.p2.l11", "mt.f2.p2.l12"],
        |ctx| {
            (ctx.get_money("mt.f2.p2.l11") + ctx.get_money("mt.f2.p2.l12"))
                .non_negative()
                .round_dollars()
        },
    )?;

    Ok(())
}

fn register_form2_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "mt.f2.l8",
        "Montana tax liability before credits",
        "mt.f2.p2.l13",
        CITE_F2,
        &["mt.f2.p2.l13"],
        |ctx| ctx.get_money("mt.f2.p2.l13").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "mt.f2.l9",
        "Nonrefundable tax credits",
        "$0 in Tier 1 (Unsupported if Schedule III credits claimed)",
        CITE_SCH3,
        &["mt.other_state_credit_claimed", "mt.sch3.other_credits"],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "mt.f2.l10",
        "Tax after nonrefundable credits",
        "max(0, mt.f2.l8 - mt.f2.l9)",
        CITE_F2,
        &["mt.f2.l8", "mt.f2.l9"],
        |ctx| {
            (ctx.get_money("mt.f2.l8") - ctx.get_money("mt.f2.l9"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l11a",
        "Montana tax withheld from W-2",
        "Sum of W-2 Box 17 where Box 15 == MT",
        CITE_F2,
        STATE_W2_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_w2_withholding(ctx, "MT")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l11b",
        "Montana tax withheld from 1099 and W-2G",
        "Sum of 1099/W-2G state tax withheld where state == MT",
        CITE_F2,
        STATE_1099_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_1099_withholding(ctx, "MT")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l11",
        "Total Montana income tax withheld",
        "mt.f2.l11a + mt.f2.l11b",
        CITE_F2,
        &["mt.f2.l11a", "mt.f2.l11b"],
        |ctx| {
            (ctx.get_money("mt.f2.l11a") + ctx.get_money("mt.f2.l11b"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l12",
        "2025 estimated tax payments",
        "mt.estimated_payments (default $0)",
        CITE_F2,
        &["mt.estimated_payments"],
        |ctx| {
            ctx.get_money("mt.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    let eitc_rate = p.eitc.rate;
    money_node(
        g,
        "mt.f2.l15",
        "Montana Earned Income Tax Credit",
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
        "mt.f2.l21",
        "Total payments and refundable credits",
        "mt.f2.l11 + mt.f2.l12 + mt.f2.l15",
        CITE_F2,
        &["mt.f2.l11", "mt.f2.l12", "mt.f2.l15"],
        |ctx| {
            (ctx.get_money("mt.f2.l11") + ctx.get_money("mt.f2.l12") + ctx.get_money("mt.f2.l15"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l22",
        "Montana tax due",
        "max(0, mt.f2.l10 - mt.f2.l21)",
        CITE_F2,
        &["mt.f2.l10", "mt.f2.l21"],
        |ctx| {
            (ctx.get_money("mt.f2.l10") - ctx.get_money("mt.f2.l21"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l23",
        "Montana tax overpaid",
        "max(0, mt.f2.l21 - mt.f2.l10)",
        CITE_F2,
        &["mt.f2.l21", "mt.f2.l10"],
        |ctx| {
            (ctx.get_money("mt.f2.l21") - ctx.get_money("mt.f2.l10"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l24",
        "Overpayment applied to 2026 estimated tax",
        "min(mt.f2.l23, max(0, mt.refund.apply_to_estimated_tax))",
        CITE_F2,
        &["mt.f2.l23", "mt.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("mt.refund.apply_to_estimated_tax")
                .non_negative()
                .min(ctx.get_money("mt.f2.l23"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.f2.l26",
        "Montana refund",
        "max(0, mt.f2.l23 - mt.f2.l24)",
        CITE_F2,
        &["mt.f2.l23", "mt.f2.l24"],
        |ctx| {
            (ctx.get_money("mt.f2.l23") - ctx.get_money("mt.f2.l24"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mt.summary.agi",
        "Montana summary AGI",
        "mt.f2.l1",
        CITE_F2,
        &["mt.f2.l1"],
        |ctx| ctx.get_money("mt.f2.l1"),
    )?;

    money_node(
        g,
        "mt.summary.total_tax",
        "Montana summary total tax",
        "mt.f2.l10",
        CITE_F2,
        &["mt.f2.l10"],
        |ctx| ctx.get_money("mt.f2.l10"),
    )?;

    money_node(
        g,
        "mt.summary.refund_or_owed",
        "Montana summary refund (+) or owed (-)",
        "mt.f2.l21 - mt.f2.l10",
        CITE_F2,
        &["mt.f2.l21", "mt.f2.l10"],
        |ctx| (ctx.get_money("mt.f2.l21") - ctx.get_money("mt.f2.l10")).round_dollars(),
    )?;

    Ok(())
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "mt.scope",
        "Montana Tier 1 scope guard",
        "Enforces full-year resident Form 2 scope and emits Unsupported for Schedule II residency, Schedule III Part II other-state credit, Schedule 2EC, and mt.unsupported.* flags",
        CITE_SCOPE,
        &[
            "mt.residency",
            "mt.other_state_credit_claimed",
            "mt.sch1.other_additions",
            "mt.sch1.other_subtractions",
            "mt.sch3.other_credits",
            "mt.sch2ec_claimed",
            "mt.k1_ptet_withholding",
            "mt.sch4_penalties_contributions",
            "mt.unsupported.*",
        ],
        |ctx| {
            let mut in_scope = true;
            if ctx.get_str("mt.residency") != Some("full_year_resident") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Montana Form 2 Tier 1 supports full-year residents only; Schedule II part-year/nonresident is outside Tier 1 scope",
                    vec!["mt.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("mt.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Montana credit for income tax paid to another state or country (Schedule III Part II) is outside Tier 1 scope",
                    vec!["mt.other_state_credit_claimed".into()],
                    Some(CITE_SCH3.into()),
                );
            }

            for (fact_id, desc, cite) in [
                (
                    "mt.sch1.other_additions",
                    "Other Schedule I additions",
                    CITE_SCH1,
                ),
                (
                    "mt.sch1.other_subtractions",
                    "Other Schedule I subtractions",
                    CITE_SCH1,
                ),
                (
                    "mt.sch3.other_credits",
                    "Other Schedule III credits",
                    CITE_SCH3,
                ),
                (
                    "mt.sch2ec_claimed",
                    "Elderly Homeowner/Renter Credit (Schedule 2EC)",
                    CITE_SCOPE,
                ),
                (
                    "mt.k1_ptet_withholding",
                    "Schedule K-1 / PTET / LOWCERT withholding",
                    CITE_F2,
                ),
                (
                    "mt.sch4_penalties_contributions",
                    "Schedule IV penalties, interest, or contributions",
                    CITE_SCOPE,
                ),
            ] {
                if is_active_unsupported_value(ctx.get(fact_id)) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{desc} is outside Tier 1 Montana scope"),
                        vec![fact_id.into()],
                        Some(cite.into()),
                    );
                }
            }

            for (key, val) in ctx.query("mt.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Montana Tier 1 scope"),
                        vec![key.to_string()],
                        Some(CITE_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Montana TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Montana2025)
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
        m.register_rules(&mut graph).expect("mt register_rules");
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
            p.senior_subtraction.per_taxpayer_65_plus,
            Money::from_dollars(5_660)
        );
        assert_eq!(
            p.senior_subtraction.mfj_both_65_plus,
            Money::from_dollars(11_320)
        );
        assert_eq!(
            p.capital_gains_brackets.low_rate,
            Rate::percent("3.0").unwrap()
        );
        assert_eq!(
            p.capital_gains_brackets.high_rate,
            Rate::percent("4.1").unwrap()
        );
        assert_eq!(p.eitc.rate, Rate::percent("10").unwrap());
        assert!(!p.conformity.includes_fed_qbi_deduction);
        assert!(p.conformity.includes_fed_sch1a_deduction);

        let bad = PARAMS_TOML.replace("per_taxpayer_65_plus =", "senior_amt =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "mt");
        assert_eq!(m.display_name(), "Montana");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
        assert_eq!(m.primary_form(), Some("mt.f2"));
        assert_eq!(m.forms().len(), 4);
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("mt.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("mt.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("mt.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("mt.residency"));
        assert!(interview.asks("mt.estimated_payments"));
        assert!(interview.asks("mt.other_state_credit_claimed"));
        assert!(interview.asks("mt.muni_interest_non_mt"));
        assert!(interview.asks("mt.rrb_tier2"));
    }

    #[test]
    fn worksheet_b_addback_and_rrb_tier1_tier2_subtractions() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("mt.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("MT".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(18_000)));
        g.set_value(
            "us.scha.charity.cash_first.0.amount",
            Value::Money(Money::from_dollars(4_000)),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.is_eligible",
            Value::Bool(true),
        );
        g.set_value(
            "us.scha.charity.cash_first.0.has_acknowledgment",
            Value::Bool(true),
        );
        // Itemized = $18,000 state income tax + $4,000 charity = $22,000; fed std = $15,750
        // Worksheet B addback = min($18,000, $22,000 - $15,750) = $6,250
        assert_eq!(
            g.get_value("mt.sch1.l4").as_money(),
            Some(Money::from_dollars(6_250))
        );

        // RRB Tier I ($10,000) + SSA ($10,000) -> 50% of taxable SS/RRB goes to Line 22; Tier II ($4,000) -> Line 23
        g.set_value(
            "us.ssa-1099.0.box5",
            Value::Money(Money::from_dollars(10_000)),
        );
        g.set_value(
            "us.rrb-1099.0.box5",
            Value::Money(Money::from_dollars(10_000)),
        );
        g.set_value("mt.rrb_tier2", Value::Money(Money::from_dollars(4_000)));
        let l6b = g.get_value("us.f1040.l6b").as_money().unwrap();
        assert_eq!(
            g.get_value("mt.sch1.l22").as_money(),
            Some(l6b.mul_rate_dollars(Rate::new(1, 2)))
        );
        assert_eq!(
            g.get_value("mt.sch1.l23").as_money(),
            Some(Money::from_dollars(4_000))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mt/mt-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mt/mt-mfj-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_65plus_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mt/mt-senior-65plus-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_ltcg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mt/mt-investor-treasury-ltcg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_other_state_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mt/mt-high-earner-other-state-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["mt.other_state_credit_claimed".to_string()]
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
            "../../../fixtures/states/2025/mt/mt-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["mt.residency".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Montana2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert_eq!(m.form_required("f2", &g), Some(true));
        assert_eq!(m.form_required("mt.f2", &g), Some(true));
        assert_eq!(m.form_required("sch1", &g), Some(false));
        assert_eq!(m.form_required("sch3", &g), Some(false));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("mt.sch1.l7", Value::Money(Money::from_dollars(100)));
        assert_eq!(m.form_required("sch1", &g), Some(true));

        g.set_value("mt.f2.l22", Value::Money(Money::ZERO));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 6577")),
            "expected refund PO Box 6577: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("mt.f2.l22", Value::Money(Money::from_dollars(250)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 6308")),
            "expected balance-due PO Box 6308: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Montana Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
