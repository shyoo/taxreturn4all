//! District of Columbia tax year 2025 module (`dc` — Form D-40, Schedule I & Schedule S).
//!
//! Implements Tier 1 full-year resident District of Columbia individual income tax
//! (`StateTaxRegime::Progressive`: 7-bracket `4%..10.75%` `D.C. Code § 47-1806.03(a)(11)` +
//! OTR Tax Table `<= $100,000` / Calculation I `> $100,000`), starting from Federal AGI
//! (`D-40 Line 4`, excluding Federal Schedule 1-A OBBBA deductions), Schedule I adjustments
//! (taxable out-of-state municipal bond interest effective TY2025; U.S. Treasury obligation
//! interest subtraction), Form D-40 subtractions (state tax refunds, 100% Social Security,
//! unemployment compensation), OBBBA-decoupled DC standard deduction (`$15,000 / $22,500 / $30,000`
//! plus Schedule S `Calculation G-1` `$2,000 / $1,600` age 65+/blind additions) or `Calculation F`
//! itemized deductions (uncapped real estate taxes, 5% reduction over `$200,000` / `$100,000` MFS),
//! `$0` personal exemptions (`D.C. Code § 47-1806.02`), `32%` Child & Dependent Care Credit,
//! `100%` refundable DC EITC (`Line 27d`) and Childless Worker EITC (`Line 27e`, max `$649`),
//! withholding, and `dc.scope` boundaries.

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

/// The District of Columbia TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/dc.toml");

const TAX_YEAR: i32 = 2025;
const C_D40: &str = "DC Form D-40 (2025) pp.1-3; DC 2025 D-40 Booklet pp.4, 11-22";
const C_SCHI: &str = "DC Schedule I (2025) p.1; DC 2025 D-40 Booklet pp.4, 65-66";
const C_SCHS: &str = "DC Schedule S (2025) p.2; DC 2025 D-40 Booklet pp.4, 13";
const C_CALC_F: &str = "DC 2025 D-40 Booklet pp.4, 20 (Calculation F); D.C. Code § 47-1803.03(b-4)";
const C_TAX: &str =
    "DC 2025 D-40 Booklet pp.5, 20 (Calculation I), 93-102; D.C. Code § 47-1806.03(a)(11)";
const C_CREDITS: &str = "DC 2025 D-40 Booklet pp.4, 13-14, 20-26; D.C. Code § 47-1806.04";
const C_PAYMENTS: &str = "DC 2025 D-40 Booklet p.22, Lines 31-43";
const C_SCOPE: &str = "DC 2025 D-40 Booklet pp.5, 7, 16-22; Form D-40B (2025); Schedule HSR (2025)";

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
pub struct ByStatusMoney {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl ByStatusMoney {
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
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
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
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub dependent: Money,
    pub age_65_born_before: String,
    pub additional_unmarried: Money,
    pub additional_married: Money,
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
pub struct ItemizedDeductionsParams {
    pub source: String,
    pub note: String,
    pub phaseout_threshold: ByStatusMoney,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_rate: Rate,
    pub eitc_investment_income_limit: Money,
    pub eitc_childless_max: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_childless_phasein_rate: Rate,
    pub eitc_childless_phasein_cap_earned: Money,
    pub eitc_childless_phaseout_start: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_childless_phaseout_rate: Rate,
    pub eitc_childless_phaseout_end: Money,
    pub eitc_childless_min_age: i32,
    pub eitc_childless_max_age_exclusive: i32,
}

/// Verified TY2025 District of Columbia tax parameters from `params/dc.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/dc.toml"))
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

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

fn is_born_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid parameter cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob < cutoff)
}

fn is_age_in_range(ctx: &EvalContext, dob_id: &str, min_age: i32, max_exclusive: i32) -> bool {
    ctx.get_date(dob_id).is_some_and(|dob| {
        let age = dob.age_on(TAX_YEAR, 12, 31);
        age >= min_age && age < max_exclusive
    })
}

/// Evaluates DC OTR Tax Table (`<= $100,000`) and Calculation I (`> $100,000`).
///
/// Per `2025_D40_Book_082026_v1.pdf` pp.93-102:
/// - `$0-$49`: `$0`
/// - `$50-$59,999`: `$50`-bin midpoint `round_dollars(eval_brackets(lo + $25))`
/// - `$60,000-$99,999`: `$50`-bin midpoint `round_dollars(eval_brackets(lo + $25)) - $1`
/// - `$100,000+`: continuous `round_dollars(eval_brackets(taxable))`
fn compute_dc_tax(taxable: Money, brackets: &[Bracket]) -> Money {
    if taxable < Money::from_dollars(50) {
        return Money::ZERO;
    }
    let sixty_k = Money::from_dollars(60_000);
    let hundred_k = Money::from_dollars(100_000);
    if taxable < hundred_k {
        let bin_cents = 5_000i64; // $50
        let floor_cents = (taxable.cents() / bin_cents) * bin_cents;
        let midpoint = Money::from_cents(floor_cents + 2_500);
        let raw = eval_brackets(midpoint, brackets).round_dollars();
        if taxable >= sixty_k {
            (raw - Money::from_dollars(1)).non_negative()
        } else {
            raw
        }
    } else {
        eval_brackets(taxable, brackets).round_dollars()
    }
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

/// District of Columbia TY2025 [`StateModule`] (`Form D-40`).
#[derive(Debug, Clone, Copy, Default)]
pub struct DistrictOfColumbia2025;

impl StateModule for DistrictOfColumbia2025 {
    fn state_code(&self) -> &str {
        "dc"
    }

    fn display_name(&self) -> &str {
        "District of Columbia"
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
        Some("dc.d40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "dc.d40",
                "Form D-40 — District of Columbia Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "dc.schi",
                "Schedule I — Additions to and Subtractions from Federal Adjusted Gross Income",
            ),
            StateFormMeta::new(
                "dc.schs",
                "Schedule S — Supplemental Information and Dependents",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("dc.summary.total_tax".into()),
            refund_or_owed_line: Some("dc.summary.refund_or_owed".into()),
            agi_line: Some("dc.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "d40" | "dc.d40" => Some(true),
            "schi" | "dc.schi" => {
                Some(m("dc.d40.l6") > Money::ZERO || m("dc.d40.l14") > Money::ZERO)
            }
            "schs" | "dc.schs" => Some(
                graph.get_value("dc.schs.g1.f").as_integer().unwrap_or(0) > 0
                    || graph
                        .get_value("us.dependents.count")
                        .as_integer()
                        .unwrap_or(0)
                        > 0,
            ),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("dc.d40.l42")
            .as_money()
            .unwrap_or(Money::ZERO);
        // dc-otr.d40-book.2025 pp.12, 15, 22, 89-90 ("Where to File", "Payments")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Office of Tax and Revenue".into(),
                "PO Box 96169".into(),
                "Washington, DC 20090-6169".into(),
            ]
        } else {
            vec![
                "Office of Tax and Revenue".into(),
                "PO Box 96145".into(),
                "Washington, DC 20090-6145".into(),
            ]
        };
        let mut attachments = vec![
            "Attach all W-2 and 1099 statements showing District of Columbia income tax withheld.".into(),
            "Include DC Schedule I and Schedule S if required for your return.".into(),
            "Sign and date Form D-40 page 3 (both spouses/registered domestic partners must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"DC Treasurer\" with your SSN, \"2025 Form D-40\", and daytime phone.".into(),
            );
            attachments.push(
                "Staple your payment to Form D-40P payment voucher and mail with Form D-40.".into(),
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
            register_schedules(g, p)?;
            register_d40_income_and_deductions(g, p)?;
            register_d40_tax_credits_payments(g, p)?;
            register_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "dc", "District of Columbia", C_D40, false);

        for (fact, kind, label, help, cite) in [
            (
                "dc.has_full_year_health_coverage",
                QuestionKind::Bool,
                "All household members had qualifying health coverage or exemption all year",
                "DC Form D-40 Line 3 / Schedule HSR health coverage confirmation (defaults to yes when omitted).",
                C_D40,
            ),
            (
                "dc.muni_interest_non_dc",
                QuestionKind::Money,
                "Non-DC state and municipal bond interest",
                "Interest on obligations of states or subdivisions other than DC, U.S. territories, WMATA, DCHFA, or DC Water (Schedule I Calc A Line 7).",
                C_SCHI,
            ),
            (
                "dc.extension_payment",
                QuestionKind::Money,
                "Tax paid with DC Form FR-127 extension",
                "Payment submitted with Form FR-127 extension of time to file (Form D-40 Line 33).",
                C_PAYMENTS,
            ),
            (
                "dc.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 DC estimated tax",
                "Amount of 2025 overpayment credited to 2026 DC estimated tax (Form D-40 Line 39).",
                C_PAYMENTS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "dc", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

fn register_schedules(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "dc.schi.calc_a.l7",
        "Schedule I Calc A Line 7: Non-DC municipal bond interest",
        "round_dollars(dc.muni_interest_non_dc)",
        C_SCHI,
        &["dc.muni_interest_non_dc"],
        |ctx| {
            ctx.get_money("dc.muni_interest_non_dc")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.schi.calc_a.l9",
        "Schedule I Calc A Line 9: Total additions to federal AGI",
        "dc.schi.calc_a.l7",
        C_SCHI,
        &["dc.schi.calc_a.l7"],
        |ctx| ctx.get_money("dc.schi.calc_a.l7"),
    )?;

    money_node(
        g,
        "dc.schi.calc_b.l1",
        "Schedule I Calc B Line 1: U.S. Treasury and obligation interest",
        "round_dollars(sum(us.1099-int.*.box3))",
        C_SCHI,
        &["us.1099-int.*.box3"],
        |ctx| {
            ctx.sum_money("us.1099-int.*.box3")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.schi.calc_b.l16",
        "Schedule I Calc B Line 16: Total subtractions from federal AGI",
        "dc.schi.calc_b.l1",
        C_SCHI,
        &["dc.schi.calc_b.l1"],
        |ctx| ctx.get_money("dc.schi.calc_b.l1"),
    )?;

    let sd = p.standard_deduction.clone();
    money_node(
        g,
        "dc.schs.g1.a",
        "Schedule S Calc G-1 Line a: Basic DC standard deduction",
        "$15,000 (Single/MFS/Dependent), $22,500 (HOH), $30,000 (MFJ/QSS); $0 if MFS spouse itemizes",
        C_SCHS,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if status == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate") {
                return Money::ZERO;
            }
            let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
            if is_dep {
                sd.dependent
            } else {
                sd.for_status(status)
            }
        },
    )?;

    let age_cutoff = p.standard_deduction.age_65_born_before.clone();
    node(
        g,
        "dc.schs.g1.f",
        "Schedule S Calc G-1 Line f: Count of age 65+ and blind conditions",
        "Count of (tp 65+, tp blind) plus (sp 65+, sp blind) if MFJ or qualifying MFS",
        C_SCHS,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let mut count = i64::from(is_born_before(ctx, "us.taxpayer.dob", &age_cutoff))
                + i64::from(ctx.get_bool("us.taxpayer.is_blind"));
            let include_spouse = status == FilingStatus::Mfj
                || (status == FilingStatus::Mfs
                    && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
            if include_spouse {
                count += i64::from(is_born_before(ctx, "us.spouse.dob", &age_cutoff))
                    + i64::from(ctx.get_bool("us.spouse.is_blind"));
            }
            Value::Integer(count)
        },
    )?;

    let add_unmarried = p.standard_deduction.additional_unmarried;
    let add_married = p.standard_deduction.additional_married;
    money_node(
        g,
        "dc.schs.g1.g",
        "Schedule S Calc G-1 Line g: Additional DC standard deduction",
        "g1.f * ($2,000 if Single/HOH else $1,600); $0 if MFS spouse itemizes",
        C_SCHS,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "dc.schs.g1.f",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if status == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate") {
                return Money::ZERO;
            }
            let per_cond = if matches!(status, FilingStatus::Single | FilingStatus::Hoh) {
                add_unmarried
            } else {
                add_married
            };
            mul_money_i64(per_cond, ctx.get_integer("dc.schs.g1.f")).round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.schs.g1.h",
        "Schedule S Calc G-1 Line h: Total DC standard deduction",
        "dc.schs.g1.a + dc.schs.g1.g",
        C_SCHS,
        &["dc.schs.g1.a", "dc.schs.g1.g"],
        |ctx| ctx.get_money("dc.schs.g1.a") + ctx.get_money("dc.schs.g1.g"),
    )
}

fn register_d40_income_and_deductions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "dc.d40.l4",
        "Federal adjusted gross income",
        "us.f1040.l11b (or us.f1040.l11a)",
        C_D40,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b").round_dollars()
            } else {
                ctx.get_money("us.f1040.l11a").round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "dc.d40.l5",
        "Franchise tax deducted on federal forms",
        "$0 in Tier 1",
        C_D40,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l6",
        "Other additions from DC Schedule I",
        "dc.schi.calc_a.l9",
        C_D40,
        &["dc.schi.calc_a.l9"],
        |ctx| ctx.get_money("dc.schi.calc_a.l9"),
    )?;

    money_node(
        g,
        "dc.d40.l7",
        "Total income and additions",
        "l4 + l5 + l6",
        C_D40,
        &["dc.d40.l4", "dc.d40.l5", "dc.d40.l6"],
        |ctx| ctx.get_money("dc.d40.l4") + ctx.get_money("dc.d40.l5") + ctx.get_money("dc.d40.l6"),
    )?;

    money_node(
        g,
        "dc.d40.l8",
        "Income during period of nonresidence",
        "$0 for full-year residents",
        C_D40,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l9",
        "Taxable refunds of state and local income tax",
        "round_dollars(us.sch1.l1)",
        C_D40,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "dc.d40.l10",
        "Taxable Social Security and Tier 1 Railroad Retirement benefits",
        "round_dollars(us.f1040.l6b)",
        "DC 2025 D-40 Booklet p.20, Line 10; D.C. Code § 47-1803.02(a)(2)(L)",
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "dc.d40.l11",
        "Income taxed on DC franchise/fiduciary return",
        "$0 in Tier 1",
        C_D40,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l12",
        "DC and federal government survivor benefits (62+)",
        "$0 in Tier 1",
        "DC 2025 D-40 Booklet p.20, Line 12; D.C. Code § 47-1803.02(a)(2)(N)",
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l13",
        "Unemployment insurance benefits",
        "round_dollars(us.sch1.l7)",
        C_D40,
        &["us.sch1.l7"],
        |ctx| ctx.get_money("us.sch1.l7").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "dc.d40.l14",
        "Other subtractions from DC Schedule I",
        "dc.schi.calc_b.l16",
        C_D40,
        &["dc.schi.calc_b.l16"],
        |ctx| ctx.get_money("dc.schi.calc_b.l16"),
    )?;

    money_node(
        g,
        "dc.d40.l15",
        "Total subtractions from DC income",
        "l8 + l9 + l10 + l11 + l12 + l13 + l14",
        C_D40,
        &[
            "dc.d40.l8",
            "dc.d40.l9",
            "dc.d40.l10",
            "dc.d40.l11",
            "dc.d40.l12",
            "dc.d40.l13",
            "dc.d40.l14",
        ],
        |ctx| {
            [
                "dc.d40.l8",
                "dc.d40.l9",
                "dc.d40.l10",
                "dc.d40.l11",
                "dc.d40.l12",
                "dc.d40.l13",
                "dc.d40.l14",
            ]
            .into_iter()
            .map(|id| ctx.get_money(id))
            .sum::<Money>()
        },
    )?;

    money_node(
        g,
        "dc.d40.l16",
        "DC adjusted gross income",
        "l7 - l15",
        C_D40,
        &["dc.d40.l7", "dc.d40.l15"],
        |ctx| (ctx.get_money("dc.d40.l7") - ctx.get_money("dc.d40.l15")).round_dollars(),
    )?;

    node(
        g,
        "dc.d40.l17",
        "DC deduction type",
        "\"itemized\" if us.f1040.itemizes (or MFS spouse itemizes), else \"standard\"",
        C_D40,
        &[
            "us.f1040.itemizes",
            "us.filing_status",
            "us.spouse.itemizes_separate",
        ],
        |ctx| {
            let itemizes = ctx.get_bool("us.f1040.itemizes")
                || (FilingStatus::from_ctx(ctx) == FilingStatus::Mfs
                    && ctx.get_bool("us.spouse.itemizes_separate"));
            Value::Enum(if itemizes {
                "itemized".into()
            } else {
                "standard".into()
            })
        },
    )?;

    let item_params = p.itemized_deductions.clone();
    money_node(
        g,
        "dc.d40.l18",
        "DC standard or itemized deduction (Calculation F)",
        "Schedule S Calc G-1 if standard; Calculation F (uncapped real estate taxes, 5% phaseout over $200k/$100k MFS) if itemized",
        C_CALC_F,
        &[
            "dc.d40.l17",
            "dc.schs.g1.h",
            "dc.d40.l16",
            "us.filing_status",
            "us.scha.l17",
            "us.scha.l7",
            "us.scha.l5b",
            "us.scha.l6",
            "us.scha.l4",
            "us.scha.l9",
            "us.scha.l15",
        ],
        move |ctx| {
            if ctx.get_str("dc.d40.l17") != Some("itemized") {
                return ctx.get_money("dc.schs.g1.h");
            }
            let base = (ctx.get_money("us.scha.l17") - ctx.get_money("us.scha.l7")).non_negative()
                + ctx.get_money("us.scha.l5b").non_negative()
                + ctx.get_money("us.scha.l6").non_negative();
            let l16 = ctx.get_money("dc.d40.l16");
            let thresh = item_params
                .phaseout_threshold
                .for_status(FilingStatus::from_ctx(ctx));
            if l16 <= thresh {
                return base.round_dollars();
            }
            let exempt = (ctx.get_money("us.scha.l4").non_negative()
                + ctx.get_money("us.scha.l9").non_negative()
                + ctx.get_money("us.scha.l15").non_negative())
            .min(base);
            let reduction = (l16 - thresh).mul_rate_dollars(item_params.phaseout_rate);
            let limited = ((base - exempt).non_negative() - reduction).non_negative();
            (exempt + limited).round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l19",
        "DC taxable income",
        "max(0, l16 - l18)",
        C_D40,
        &["dc.d40.l16", "dc.d40.l18"],
        |ctx| {
            (ctx.get_money("dc.d40.l16") - ctx.get_money("dc.d40.l18"))
                .non_negative()
                .round_dollars()
        },
    )
}

fn register_d40_tax_credits_payments(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "dc.d40.l20",
        "DC income tax",
        "OTR Tax Table (<= $100,000) / Calculation I (> $100,000): 4%..10.75% 7-bracket schedule",
        C_TAX,
        &["us.filing_status", "dc.d40.l19"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("dc.d40.l19");
            compute_dc_tax(taxable, brackets.for_status(status))
        },
    )?;

    let cc_rate = p.credits.child_care_rate;
    money_node(
        g,
        "dc.d40.l21",
        "Credit for child and dependent care expenses",
        "If not MFS: round_dollars(us.f2441.l9c * 32%); else $0",
        C_CREDITS,
        &["us.filing_status", "us.f2441.l9c"],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                return Money::ZERO;
            }
            ctx.get_money("us.f2441.l9c")
                .non_negative()
                .mul_rate_dollars(cc_rate)
        },
    )?;

    money_node(
        g,
        "dc.d40.l22",
        "Non-refundable credits from Schedule U",
        "$0 in Tier 1",
        C_D40,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l23",
        "Total non-refundable credits",
        "l21 + l22",
        C_D40,
        &["dc.d40.l21", "dc.d40.l22"],
        |ctx| ctx.get_money("dc.d40.l21") + ctx.get_money("dc.d40.l22"),
    )?;

    money_node(
        g,
        "dc.d40.l24",
        "Tax after non-refundable credits",
        "max(0, l20 - l23)",
        C_D40,
        &["dc.d40.l20", "dc.d40.l23"],
        |ctx| {
            (ctx.get_money("dc.d40.l20") - ctx.get_money("dc.d40.l23"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l25",
        "DC Health Care Shared Responsibility (Schedule HSR)",
        "$0 when full-year health coverage is true or unset",
        C_D40,
        &["dc.has_full_year_health_coverage"],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "dc.d40.l26",
        "Total tax and DC Health Care Shared Responsibility",
        "l24 + l25",
        C_D40,
        &["dc.d40.l24", "dc.d40.l25"],
        |ctx| ctx.get_money("dc.d40.l24") + ctx.get_money("dc.d40.l25"),
    )?;

    let eitc_rate = p.credits.eitc_rate;
    money_node(
        g,
        "dc.d40.l27d",
        "DC Earned Income Tax Credit (with qualifying children)",
        "100% of federal EIC (us.f1040.l27a) when eligible with qualifying children",
        C_CREDITS,
        &[
            "us.eic.opt_out",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.eic.n_children",
            "us.filing_status",
            "us.f1040.l27a",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if ctx.get_bool("us.eic.opt_out")
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                || ctx.get_integer("us.eic.n_children") <= 0
                || status == FilingStatus::Mfs
            {
                return Money::ZERO;
            }
            ctx.get_money("us.f1040.l27a")
                .non_negative()
                .mul_rate_dollars(eitc_rate)
        },
    )?;

    let c_params = p.credits.clone();
    money_node(
        g,
        "dc.d40.l27e",
        "DC Earned Income Tax Credit (without qualifying children)",
        "DC Childless Worker EITC Worksheet: max $649 (age 25-64, inv <= $11,950, max(earned, agi) <= $30,941)",
        C_CREDITS,
        &[
            "us.eic.opt_out",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.eic.n_children",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.eic.earned_income",
            "us.eic.investment_income",
            "dc.d40.l4",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if ctx.get_bool("us.eic.opt_out")
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                || ctx.get_integer("us.eic.n_children") != 0
                || status == FilingStatus::Mfs
            {
                return Money::ZERO;
            }
            let age_ok = is_age_in_range(
                ctx,
                "us.taxpayer.dob",
                c_params.eitc_childless_min_age,
                c_params.eitc_childless_max_age_exclusive,
            ) || (status == FilingStatus::Mfj
                && is_age_in_range(
                    ctx,
                    "us.spouse.dob",
                    c_params.eitc_childless_min_age,
                    c_params.eitc_childless_max_age_exclusive,
                ));
            if !age_ok {
                return Money::ZERO;
            }
            let inv_inc = ctx.get_money("us.eic.investment_income").non_negative();
            if inv_inc > c_params.eitc_investment_income_limit {
                return Money::ZERO;
            }
            let earned = ctx.get_money("us.eic.earned_income").non_negative();
            let agi = ctx.get_money("dc.d40.l4").non_negative();
            let basis = earned.max(agi);
            if earned <= Money::ZERO || basis > c_params.eitc_childless_phaseout_end {
                return Money::ZERO;
            }
            let tentative = earned
                .mul_rate_dollars(c_params.eitc_childless_phasein_rate)
                .min(c_params.eitc_childless_max);
            let excess = (basis - c_params.eitc_childless_phaseout_start).non_negative();
            let phaseout = excess.mul_rate_dollars(c_params.eitc_childless_phaseout_rate);
            (tentative - phaseout).non_negative()
        },
    )?;

    money_node(
        g,
        "dc.d40.l30",
        "Total refundable credits",
        "l27d + l27e",
        C_PAYMENTS,
        &["dc.d40.l27d", "dc.d40.l27e"],
        |ctx| ctx.get_money("dc.d40.l27d") + ctx.get_money("dc.d40.l27e"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "dc.d40.l31",
        "DC income tax withheld",
        "round_dollars(sum_state_w2_withholding(\"DC\") + sum_state_1099_withholding(\"DC\"))",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "DC") + sum_state_1099_withholding(ctx, "DC"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l32",
        "2025 Estimated tax payments and 2024 carryover",
        "round_dollars(dc.estimated_payments)",
        C_PAYMENTS,
        &["dc.estimated_payments"],
        |ctx| {
            ctx.get_money("dc.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l33",
        "Tax paid with Form FR-127 extension",
        "round_dollars(dc.extension_payment)",
        C_PAYMENTS,
        &["dc.extension_payment"],
        |ctx| {
            ctx.get_money("dc.extension_payment")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l36",
        "Total payments and refundable credits",
        "l30 + l31 + l32 + l33",
        C_PAYMENTS,
        &["dc.d40.l30", "dc.d40.l31", "dc.d40.l32", "dc.d40.l33"],
        |ctx| {
            ctx.get_money("dc.d40.l30")
                + ctx.get_money("dc.d40.l31")
                + ctx.get_money("dc.d40.l32")
                + ctx.get_money("dc.d40.l33")
        },
    )?;

    money_node(
        g,
        "dc.d40.l37",
        "Tax due",
        "max(0, l26 - l36)",
        C_PAYMENTS,
        &["dc.d40.l26", "dc.d40.l36"],
        |ctx| {
            (ctx.get_money("dc.d40.l26") - ctx.get_money("dc.d40.l36"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l38",
        "Amount overpaid",
        "max(0, l36 - l26)",
        C_PAYMENTS,
        &["dc.d40.l36", "dc.d40.l26"],
        |ctx| {
            (ctx.get_money("dc.d40.l36") - ctx.get_money("dc.d40.l26"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.d40.l39",
        "Overpayment applied to 2026 estimated tax",
        "min(l38, round_dollars(dc.apply_to_estimated_tax))",
        C_PAYMENTS,
        &["dc.d40.l38", "dc.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("dc.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("dc.d40.l38"))
        },
    )?;

    money_node(
        g,
        "dc.d40.l42",
        "Total amount due",
        "dc.d40.l37",
        C_PAYMENTS,
        &["dc.d40.l37"],
        |ctx| ctx.get_money("dc.d40.l37"),
    )?;

    money_node(
        g,
        "dc.d40.l43",
        "Net refund",
        "max(0, l38 - l39)",
        C_PAYMENTS,
        &["dc.d40.l38", "dc.d40.l39"],
        |ctx| {
            (ctx.get_money("dc.d40.l38") - ctx.get_money("dc.d40.l39"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "dc.summary.agi",
        "District of Columbia AGI summary",
        "dc.d40.l16",
        C_D40,
        &["dc.d40.l16"],
        |ctx| ctx.get_money("dc.d40.l16"),
    )?;

    money_node(
        g,
        "dc.summary.total_tax",
        "District of Columbia Total Tax summary",
        "dc.d40.l26",
        C_D40,
        &["dc.d40.l26"],
        |ctx| ctx.get_money("dc.d40.l26"),
    )?;

    money_node(
        g,
        "dc.summary.refund_or_owed",
        "District of Columbia Refund (+) or Amount Owed (-)",
        "dc.d40.l36 - dc.d40.l26",
        C_PAYMENTS,
        &["dc.d40.l36", "dc.d40.l26"],
        |ctx| ctx.get_money("dc.d40.l36") - ctx.get_money("dc.d40.l26"),
    )
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "dc.scope",
        "District of Columbia Tier 1 scope boundary check",
        "Guards non-full-year residency (D-40B), other-state credit (Schedule U Calc K), health coverage (Schedule HSR), and dc.unsupported.*",
        C_SCOPE,
        &[
            "dc.residency",
            "dc.other_state_credit_claimed",
            "dc.has_full_year_health_coverage",
            "dc.unsupported.*",
            "dc.estimated_payments",
            "dc.extension_payment",
            "dc.muni_interest_non_dc",
            "dc.apply_to_estimated_tax",
        ],
        |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("dc.residency")
                && !res.is_empty()
                && res != "full_year_resident"
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("DC residency {res:?} requires Form D-40B / part-year proration and is outside Tier 1 full-year resident scope"),
                    vec!["dc.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("dc.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "DC out-of-state tax credit (Schedule U Part 1a / Calculation K) is outside Tier 1 scope",
                    vec!["dc.other_state_credit_claimed".into()],
                    Some("DC 2025 D-40 Booklet pp.16-17, 21 (Schedule U Calculation K)".into()),
                );
            }

            // Optional fact: Value::Absent defaults cleanly to true; emit Unsupported ONLY on Value::Bool(false).
            if matches!(
                ctx.get("dc.has_full_year_health_coverage"),
                Value::Bool(false)
            ) {
                in_scope = false;
                ctx.emit_unsupported(
                    "DC Health Care Shared Responsibility Payment (Schedule HSR / D-40 Line 25) is outside Tier 1 scope",
                    vec!["dc.has_full_year_health_coverage".into()],
                    Some("DC Form D-40 (2025) Line 3, Line 25; Schedule HSR (2025)".into()),
                );
            }

            for money_id in [
                "dc.estimated_payments",
                "dc.extension_payment",
                "dc.muni_interest_non_dc",
                "dc.apply_to_estimated_tax",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_D40.into()),
                    );
                }
            }

            for (key, val) in ctx.query("dc.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported District of Columbia Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the District of Columbia TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(DistrictOfColumbia2025)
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
        m.register_rules(&mut graph).expect("dc register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(15_000));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(22_500));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(30_000));
        assert_eq!(p.credits.eitc_rate, Rate::percent("100").unwrap());
        assert_eq!(p.credits.eitc_childless_max, Money::from_dollars(649));

        let bad = PARAMS_TOML.replace("additional_unmarried", "add_unmarried");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn health_coverage_absent_defaults_true_and_false_emits_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("dc.has_full_year_health_coverage", Value::Bool(false));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(
            unsupported[0].ids,
            vec!["dc.has_full_year_health_coverage".to_string()]
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/dc/dc-single-w2.toml"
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
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/dc/dc-mfj-dependents-eitc.toml"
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
            "../../../fixtures/states/2025/dc/dc-senior-retirement.toml"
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
            "../../../fixtures/states/2025/dc/dc-investor-treasury.toml"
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
    fn fixture_high_earner_brackets() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/dc/dc-high-earner-brackets.toml"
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
    fn fixture_other_state_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/dc/dc-other-state-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["dc.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn childless_eitc_care_credit_and_calculation_f_itemized() {
        let m = module();

        // 1. Childless Worker EITC (max $649) and phaseout + Care Credit (32%)
        let mut g = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut interview).unwrap();
        m.register_rules(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 5, 1)));
        g.set_value("us.taxpayer.ssn_valid_for_eic", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(false));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(12_000)));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("dc.residency", Value::Enum("full_year_resident".into()));
        g.recompute_all();
        // Earned $12,000 -> min($649, round(12000 * 7.65%)) = $649; basis <= $23,288 -> $649
        assert_eq!(
            g.get_value("dc.d40.l27e").as_money(),
            Some(Money::from_dollars(649))
        );

        // Increase income into phaseout range ($25,000) -> $649 - round((25000 - 23288) * 8.48%) = $649 - $145 = $504
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(25_000)));
        assert_eq!(
            g.get_value("dc.d40.l27e").as_money(),
            Some(Money::from_dollars(504))
        );

        // 2. Calculation F itemized deductions: uncapped real estate taxes + 5% phaseout over $200,000
        let mut g2 = Graph::new();
        let mut i2 = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g2, &mut i2).unwrap();
        m.register_rules(&mut g2).unwrap();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(240_000)));
        g2.set_value("us.scha.itemize_election", Value::Bool(true));
        g2.set_value(
            "us.scha.taxes.income",
            Value::Money(Money::from_dollars(15_000)),
        );
        g2.set_value(
            "us.scha.taxes.real_estate",
            Value::Money(Money::from_dollars(28_000)),
        );
        g2.set_value(
            "us.scha.charity.cash_first.0.amount",
            Value::Money(Money::from_dollars(10_000)),
        );
        g2.set_value(
            "us.scha.charity.cash_first.0.is_eligible",
            Value::Bool(true),
        );
        g2.set_value(
            "us.scha.charity.cash_first.0.has_acknowledgment",
            Value::Bool(true),
        );
        g2.set_value("dc.residency", Value::Enum("full_year_resident".into()));
        g2.recompute_all();

        // Base = $28,000 (uncapped real estate) + $10,000 (charity) = $38,000; exempt = $0
        // Phaseout = ($240,000 - $200,000) * 5% = $2,000 -> $36,000
        assert_eq!(g2.get_value("dc.d40.l17").as_str(), Some("itemized"));
        assert_eq!(
            g2.get_value("dc.d40.l18").as_money(),
            Some(Money::from_dollars(36_000))
        );
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = DistrictOfColumbia2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("d40", &g), Some(true));
        assert_eq!(m.form_required("dc.d40", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("dc.d40.l42", Value::Money(Money::ZERO));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 96145")),
            "expected refund PO Box 96145: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("dc.d40.l42", Value::Money(Money::from_dollars(300)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 96169")),
            "expected balance-due PO Box 96169: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("DC Treasurer"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
