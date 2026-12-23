//! Rhode Island tax year 2025 module (`ri` — Form RI-1040, Schedules M, E, I, EIC, W).
//!
//! Implements TY2025 Rhode Island full-year resident individual income tax per
//! `research/specs/2025/ri/resident.md` and `crates/t4a-states-2025/params/ri.toml`:
//! - Federal AGI starting point (`Form RI-1040` Line 1 = `us.f1040.l11a`)
//! - Schedule M modifications: U.S. government obligations interest (`l1a`), Railroad Retirement
//!   (`l1d`), Social Security modification (`l1s`, born `<= 1959-03-01` and Fed AGI `< $107k/$133.75k`),
//!   TY2025 `$50,000` per-person non-IRA pension/annuity exclusion (`l1t`, born `<= 1959-03-01`
//!   and Fed AGI `<= $107k/$133.75k`), military pension (`l1v`), and non-RI muni bond interest (`l2a`)
//! - RI standard deduction (`$10,900`/`$21,800`/`$16,350`, no federal itemized deductions allowed)
//!   and `$5,100` exemptions (`Schedule E`), both with 20% step-down phaseout from `$254,250`
//!   to `$283,250` Modified Federal AGI
//! - Uniform `3.75%`/`4.75%`/`5.99%` brackets via 2025 RI Tax Table (`< $100,000`) and
//!   Tax Computation Worksheet (`>= $100,000`)
//! - Schedule I Child & Dependent Care Credit (`25%` of Fed Schedule 3 line 2), Schedule EIC
//!   (`16%` refundable RI EIC), Schedule W withholding, and Individual Mandate guard (`l12b`)
//! - Explicit `Unsupported` scope gates (`ri.scope`)

use std::collections::BTreeSet;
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

/// The Rhode Island TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ri.toml");

const CITE_RI1040: &str = "ri-dot.ri1040.2025 pp.1-5; ri-dot.i1040.2025 pp.I-1..I-12";
const CITE_TAX: &str =
    "ri-dot.rate-ws.2025 p.1; ri-dot.tax-tables.2025 pp.T-1..T-7; ri-dot.i1040.2025 p.I-13";
const CITE_SCHM: &str = "ri-dot.sch-m.2025 pp.1-2; ri-dot.ss-ws.2025 p.18; ri-dot.i1040.2025 pp.I-9..I-11; RIGL § 44-30-12";
const CITE_HEALTH: &str = "ri-dot.ri1040.2025 p.1 Line 12b; ri-dot.ind-health.2025; ri-dot.ind-health-instr.2025 pp.IND-1..IND-8";

const TREASURY_INT_DEPS: &[&str] = &[
    "us.1099-int.*.box3",
    "us.1099-int.*.box12",
    "us.1099-int.*.is_interest_net_of_premium",
    "us.1099-int.*.is_amortization_elected",
    "us.1099-int.*.previously_reported_interest",
];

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
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub starting_point: String,
    pub primary_form: String,
    pub filing_due_date: String,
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
    pub phaseout_start: Money,
    pub phaseout_step: Money,
    pub phaseout_max_excess: Money,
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
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub per_exemption: Money,
    pub phaseout_start: Money,
    pub phaseout_step: Money,
    pub phaseout_max_excess: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub note: String,
    pub us_govt_interest_exempt: bool,
    pub railroad_retirement_exempt: bool,
    pub military_pension_exempt: bool,
    pub full_retirement_age_born_on_or_before: String,
    pub ss_and_pension_agi_limit: ByStatus<Money>,
    pub pension_annuity_max_per_person: Money,
    pub tuition_529_limit_single: Money,
    pub tuition_529_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ri_eic_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthMandateParams {
    pub source: String,
    pub adult_monthly_penalty: Money,
    pub child_monthly_penalty: Money,
    pub flat_fee_max_cap: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub percentage_of_income_rate: Rate,
    pub bronze_plan_monthly_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2025 Rhode Island tax parameters from `params/ri.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub modifications: ModificationsParams,
    pub credits: CreditsParams,
    pub health_mandate: HealthMandateParams,
    pub payment_thresholds: PaymentThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ri.toml"))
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

fn int_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> i64 + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Integer(compute(ctx))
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

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut bases = BTreeSet::new();
    for (id, _) in ctx.query("us.1099-int.*.box3") {
        if let Some(base) = id.strip_suffix(".box3") {
            bases.insert(base.to_string());
        }
    }
    let mut total = Money::ZERO;
    for base in bases {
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

fn is_born_on_or_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob <= cutoff)
}

fn compute_phaseout_factor(mod_agi: Money, start: Money, step: Money, max_excess: Money) -> Rate {
    if mod_agi <= start {
        return Rate::ONE;
    }
    let excess = mod_agi - start;
    if excess > max_excess {
        return Rate::ZERO;
    }
    let step_cents = step.cents().max(1);
    let steps = (excess.cents() + step_cents - 1) / step_cents;
    let remaining_fifths = (5_i128 - steps as i128).max(0);
    Rate::new(remaining_fifths, 5)
}

/// Computes Form RI-1040 Line 8 using the 2025 RI Tax Table (`< $100,000`)
/// and Tax Computation Worksheet (`>= $100,000`).
fn compute_ri_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let table_limit = Money::from_dollars(100_000);

    if ti < table_limit {
        if ti < Money::from_dollars(50) {
            return Money::ZERO;
        }
        let dollars = ti.whole_dollars().unwrap_or(0);
        let bucket_lo = (dollars / 50) * 50;
        let midpoint = Money::from_dollars(bucket_lo + 25);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        // Tax Computation Worksheet (2025 Tax Rate & Worksheets p. 1):
        // $100,000..=$181,650: TI * 4.75% - $799.00
        // > $181,650:           TI * 5.99% - $3,051.46
        let r1 = brackets[0].rate;
        let t1 = brackets[1].over;
        let r2 = brackets[1].rate;
        let t2 = brackets[2].over;
        let r3 = brackets[2].rate;

        let sub1 = t1.mul_rate(r2) - t1.mul_rate(r1);
        if ti <= t2 {
            (ti.mul_rate(r2) - sub1).round_dollars()
        } else {
            let sub2 = sub1 + (t2.mul_rate(r3) - t2.mul_rate(r2));
            (ti.mul_rate(r3) - sub2).round_dollars()
        }
    }
}

fn register_ri_printed_fields(g: &mut Graph) -> Result<(), GraphError> {
    for (suffix, status) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            format!("ri.ri1040.l0.filing.{suffix}"),
            format!("Form RI-1040 filing status checkbox ({suffix})"),
            format!("us.filing_status == {suffix}"),
            CITE_RI1040,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    node(
        g,
        "ri.ri1040.l6.count",
        "Form RI-1040 Line 6 exemption count box",
        "ri.sche.l5",
        CITE_RI1040,
        &["ri.sche.l5"],
        |ctx| Value::Text(ctx.get_integer("ri.sche.l5").max(0).to_string()),
    )?;

    node(
        g,
        "ri.ri1040.l12b.full_year_coverage",
        "Form RI-1040 Line 12b full-year health coverage checkbox",
        "ri.health_coverage.full_year != false",
        CITE_HEALTH,
        &["ri.health_coverage.full_year"],
        |ctx| {
            Value::Bool(!matches!(
                ctx.get("ri.health_coverage.full_year"),
                Value::Bool(false)
            ))
        },
    )?;

    for (line, label) in [
        ("l9b", "Credit for income taxes paid to other states"),
        ("l9c", "Historic preservation / other RI credits"),
        ("l10b", "Other Rhode Island tax / recapture"),
        ("l11", "Contributions / checkoffs (Lines 30-37)"),
        ("l14c", "Property tax relief credit (Form RI-1040H)"),
        ("l14e", "RI Residential Lead Paint Credit (Form RI-6238)"),
        ("l14f", "Other payments"),
        (
            "l14h",
            "Previously issued overpayments (amended return only)",
        ),
        ("l15b", "Underestimating interest due (Form RI-2210)"),
        ("l18", "Overpayment applied to 2026 estimated tax"),
    ] {
        money_node(
            g,
            format!("ri.ri1040.{line}"),
            label,
            "$0 (Tier 1 resident scope)",
            CITE_RI1040,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "ri.ri1040.schi.l19",
        "Schedule I Line 19 RI income tax",
        "ri.ri1040.l8",
        CITE_RI1040,
        &["ri.ri1040.l8"],
        |ctx| ctx.get_money("ri.ri1040.l8"),
    )?;
    money_node(
        g,
        "ri.ri1040.schi.l20",
        "Schedule I Line 20 federal child/dependent care credit",
        "us.f2441.l11",
        CITE_RI1040,
        &["us.f2441.l11"],
        |ctx| ctx.get_money("us.f2441.l11").non_negative().round_dollars(),
    )?;
    money_node(
        g,
        "ri.ri1040.schi.l21",
        "Schedule I Line 21 tentative allowable credit (25%)",
        "25% * ri.ri1040.schi.l20",
        CITE_RI1040,
        &["ri.ri1040.schi.l20"],
        |ctx| {
            ctx.get_money("ri.ri1040.schi.l20")
                .non_negative()
                .mul_rate_dollars(Params::load().credits.child_care_rate)
        },
    )?;
    money_node(
        g,
        "ri.ri1040.schi.l22",
        "Schedule I Line 22 allowable child/dependent care credit",
        "ri.schi.l22",
        CITE_RI1040,
        &["ri.schi.l22"],
        |ctx| ctx.get_money("ri.schi.l22"),
    )?;

    money_node(
        g,
        "ri.ri1040.scheic.l39",
        "Schedule EIC Line 39 federal earned income credit",
        "us.f1040.l27a (if not opted out)",
        CITE_RI1040,
        &["us.eic.opt_out", "us.f1040.l27a"],
        |ctx| {
            if ctx.get_bool("us.eic.opt_out") {
                Money::ZERO
            } else {
                ctx.get_money("us.f1040.l27a")
                    .non_negative()
                    .round_dollars()
            }
        },
    )?;
    money_node(
        g,
        "ri.ri1040.scheic.l41",
        "Schedule EIC Line 41 RI earned income credit",
        "ri.scheic.l41",
        CITE_RI1040,
        &["ri.scheic.l41"],
        |ctx| ctx.get_money("ri.scheic.l41"),
    )?;

    money_node(
        g,
        "ri.ri1040.schw.l16",
        "Schedule W Line 16 total RI income tax withheld",
        "ri.ri1040.l14a",
        CITE_RI1040,
        &["ri.ri1040.l14a"],
        |ctx| ctx.get_money("ri.ri1040.l14a"),
    )?;

    node(
        g,
        "ri.ri1040.sche.l1a",
        "Schedule E Line 1a yourself exemption checkbox",
        "!us.taxpayer.can_be_claimed_as_dependent",
        CITE_RI1040,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| Value::Bool(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;
    node(
        g,
        "ri.ri1040.sche.l1b",
        "Schedule E Line 1b spouse exemption checkbox",
        "!tp_dep && MFJ && !sp_dep",
        CITE_RI1040,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        |ctx| {
            Value::Bool(
                !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                    && FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
            )
        },
    )?;
    node(
        g,
        "ri.ri1040.sche.l3",
        "Schedule E Line 3 number of boxes checked on Lines 1a and 1b",
        "0 if tp_dep else 1 + spouse",
        CITE_RI1040,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        |ctx| {
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                return Value::Text("0".to_string());
            }
            let spouse = i64::from(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
            );
            Value::Text((1 + spouse).to_string())
        },
    )?;
    node(
        g,
        "ri.ri1040.sche.l5",
        "Schedule E Line 5 total exemptions",
        "ri.sche.l5",
        CITE_RI1040,
        &["ri.sche.l5"],
        |ctx| Value::Text(ctx.get_integer("ri.sche.l5").max(0).to_string()),
    )?;

    money_node(
        g,
        "ri.schm.l1y.page2",
        "Schedule M page 2 subtotal of decreasing modifications",
        "ri.schm.l1y",
        CITE_SCHM,
        &["ri.schm.l1y"],
        |ctx| ctx.get_money("ri.schm.l1y"),
    )?;
    money_node(
        g,
        "ri.schm.l2m.page2",
        "Schedule M page 2 subtotal of increasing modifications",
        "ri.schm.l2m",
        CITE_SCHM,
        &["ri.schm.l2m"],
        |ctx| ctx.get_money("ri.schm.l2m"),
    )?;

    Ok(())
}

/// Rhode Island TY2025 [`StateModule`] (`Form RI-1040` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct RhodeIsland2025;

impl StateModule for RhodeIsland2025 {
    fn state_code(&self) -> &str {
        "ri"
    }

    fn display_name(&self) -> &str {
        "Rhode Island"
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
        Some("ri.ri1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ri.ri1040",
                "Form RI-1040 — Rhode Island Resident Individual Income Tax Return",
            ),
            StateFormMeta::new("ri.schm", "Schedule M — Modifications to Federal AGI"),
            StateFormMeta::new("ri.sche", "Schedule E — Exemption Schedule"),
            StateFormMeta::new(
                "ri.schi",
                "Schedule I — Allowable Federal Credit for Child and Dependent Care Expenses",
            ),
            StateFormMeta::new(
                "ri.scheic",
                "Schedule EIC — Rhode Island Earned Income Credit",
            ),
            StateFormMeta::new("ri.schw", "Schedule W — Rhode Island Tax Withheld"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ri.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ri.summary.refund_or_owed".to_string()),
            agi_line: Some("ri.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "ri1040" | "ri.ri1040" => Some(true),
            "schm" | "ri.schm" => {
                Some(m("ri.schm.l1y") != Money::ZERO || m("ri.schm.l2m") != Money::ZERO)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let balance_due = m("ri.ri1040.l15c") > Money::ZERO || m("ri.ri1040.l15a") > Money::ZERO;
        let mailing_address = if balance_due {
            vec![
                "Rhode Island Division of Taxation".to_string(),
                "One Capitol Hill".to_string(),
                "Providence, RI 02908-5807".to_string(),
            ]
        } else {
            vec![
                "Rhode Island Division of Taxation".to_string(),
                "One Capitol Hill".to_string(),
                "Providence, RI 02908-5806".to_string(),
            ]
        };
        let mut attachments = vec![
            "Sign and date Form RI-1040 page 2 in ink (both spouses must sign if filing jointly)."
                .to_string(),
            "Paper clip (do not staple) W-2 and 1099 forms showing Rhode Island withholding to page 1 of Form RI-1040."
                .to_string(),
            "Include Schedule W (page 4) and Schedule E (page 5) with Form RI-1040.".to_string(),
        ];
        if m("ri.schm.l1y") != Money::ZERO || m("ri.schm.l2m") != Money::ZERO {
            attachments.push(
                "Include RI Schedule M (Modifications to Federal AGI) with your return."
                    .to_string(),
            );
        }
        if balance_due {
            attachments.push(
                "If tax due is $5 or more, enclose payment payable to \"R.I. Division of Taxation\" with Form RI-1040V."
                    .to_string(),
            );
        }
        attachments
            .push("Source: ri-dot.i1040.2025 pp.I-1 to I-3; ri-dot.ri1040.2025 p.1.".to_string());
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            // Line 1: Federal AGI
            money_node(
                g,
                "ri.ri1040.l1",
                "Federal adjusted gross income",
                "us.f1040.l11a rounded to whole dollars",
                CITE_RI1040,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
            )?;

            // Schedule M Modifications
            money_node(
                g,
                "ri.schm.l1a",
                "Interest on U.S. government obligations",
                "sum(us.1099-int.*.box3) net of amortizable bond premium if elected",
                CITE_SCHM,
                TREASURY_INT_DEPS,
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "ri.schm.l1d",
                "Railroad Retirement benefits",
                "ri.railroad_retirement",
                CITE_SCHM,
                &["ri.railroad_retirement"],
                |ctx| {
                    ctx.get_money("ri.railroad_retirement")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.schm.l1s",
                "Social Security income modification",
                "us.f1040.l6b when born <= 1959-03-01 and Federal AGI strictly < $107,000 ($133,750 MFJ/QSS), prorated if only one MFJ spouse qualifies",
                CITE_SCHM,
                &[
                    "us.filing_status",
                    "ri.ri1040.l1",
                    "us.f1040.l6b",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.ssa-1099.*.**",
                ],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let status = FilingStatus::from_ctx(ctx);
                    let fed_agi = ctx.get_money("ri.ri1040.l1");
                    let limit = *mods.ss_and_pension_agi_limit.get(status);
                    if fed_agi >= limit {
                        return Money::ZERO;
                    }
                    let taxable_ss = ctx.get_money("us.f1040.l6b").non_negative();
                    if taxable_ss.is_zero() {
                        return Money::ZERO;
                    }
                    let cutoff = &mods.full_retirement_age_born_on_or_before;
                    let tp_elig = is_born_on_or_before(ctx, "us.taxpayer.dob", cutoff);
                    let sp_elig = status == FilingStatus::Mfj
                        && is_born_on_or_before(ctx, "us.spouse.dob", cutoff);
                    if !tp_elig && !sp_elig {
                        return Money::ZERO;
                    }
                    if status != FilingStatus::Mfj || (tp_elig && sp_elig) {
                        return taxable_ss.round_dollars();
                    }
                    let mut tp_ssa = Money::ZERO;
                    let mut sp_ssa = Money::ZERO;
                    for base in doc_bases(ctx, "ssa-1099") {
                        let amt = ctx.get_money(&format!("{base}.box5")).non_negative();
                        if ctx.get_str(&format!("{base}.owner")) == Some("spouse") {
                            sp_ssa += amt;
                        } else {
                            tp_ssa += amt;
                        }
                    }
                    let total_ssa = tp_ssa + sp_ssa;
                    if total_ssa <= Money::ZERO {
                        return if tp_elig {
                            taxable_ss.round_dollars()
                        } else {
                            Money::ZERO
                        };
                    }
                    let elig_ssa = if tp_elig { tp_ssa } else { sp_ssa };
                    let share = elig_ssa.ratio(total_ssa).unwrap_or(Rate::ZERO).clamp_unit();
                    taxable_ss.mul_rate_dollars(share)
                },
            )?;

            money_node(
                g,
                "ri.schm.l1t",
                "Pension and annuity income modification",
                "Up to $50,000 per spouse born <= 1959-03-01 on non-IRA pensions/annuities when Federal AGI <= $107,000 ($133,750 MFJ/QSS)",
                CITE_SCHM,
                &[
                    "us.filing_status",
                    "ri.ri1040.l1",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.1099-r.*.**",
                    "ri.military_pension",
                ],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let status = FilingStatus::from_ctx(ctx);
                    let fed_agi = ctx.get_money("ri.ri1040.l1");
                    let limit = *mods.ss_and_pension_agi_limit.get(status);
                    if fed_agi > limit {
                        return Money::ZERO;
                    }
                    let cutoff = &mods.full_retirement_age_born_on_or_before;
                    let tp_elig = is_born_on_or_before(ctx, "us.taxpayer.dob", cutoff);
                    let sp_elig = status == FilingStatus::Mfj
                        && is_born_on_or_before(ctx, "us.spouse.dob", cutoff);
                    if !tp_elig && !sp_elig {
                        return Money::ZERO;
                    }

                    let mut tp_pension = Money::ZERO;
                    let mut sp_pension = Money::ZERO;
                    for base in doc_bases(ctx, "1099-r") {
                        if ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
                            || ctx.get_bool(&format!("{base}.is_roth"))
                        {
                            continue;
                        }
                        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
                        if !matches!(code, "1" | "2" | "7") {
                            continue;
                        }
                        let amt = ctx.get_money(&format!("{base}.box2a")).non_negative();
                        if ctx.get_str(&format!("{base}.owner")) == Some("spouse") {
                            sp_pension += amt;
                        } else {
                            tp_pension += amt;
                        }
                    }

                    let mil = ctx.get_money("ri.military_pension").non_negative();
                    let tp_adj = (tp_pension - mil).non_negative();
                    let mil_rem = (mil - tp_pension).non_negative();
                    let sp_adj = (sp_pension - mil_rem).non_negative();

                    let cap = mods.pension_annuity_max_per_person;
                    let tp_excl = if tp_elig {
                        tp_adj.min(cap)
                    } else {
                        Money::ZERO
                    };
                    let sp_excl = if sp_elig {
                        sp_adj.min(cap)
                    } else {
                        Money::ZERO
                    };
                    (tp_excl + sp_excl).round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.schm.l1v",
                "Military service pension modification",
                "ri.military_pension",
                CITE_SCHM,
                &["ri.military_pension"],
                |ctx| {
                    ctx.get_money("ri.military_pension")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.schm.l1y",
                "Total modifications decreasing Federal AGI",
                "-(l1a + l1d + l1s + l1t + l1v)",
                CITE_SCHM,
                &[
                    "ri.schm.l1a",
                    "ri.schm.l1d",
                    "ri.schm.l1s",
                    "ri.schm.l1t",
                    "ri.schm.l1v",
                ],
                |ctx| {
                    -(ctx.get_money("ri.schm.l1a")
                        + ctx.get_money("ri.schm.l1d")
                        + ctx.get_money("ri.schm.l1s")
                        + ctx.get_money("ri.schm.l1t")
                        + ctx.get_money("ri.schm.l1v"))
                },
            )?;

            money_node(
                g,
                "ri.schm.l2a",
                "Non-Rhode Island state and municipal bond interest",
                "ri.non_ri_muni_interest",
                CITE_SCHM,
                &["ri.non_ri_muni_interest"],
                |ctx| {
                    ctx.get_money("ri.non_ri_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.schm.l2m",
                "Total modifications increasing Federal AGI",
                "ri.schm.l2a",
                CITE_SCHM,
                &["ri.schm.l2a"],
                |ctx| ctx.get_money("ri.schm.l2a"),
            )?;

            money_node(
                g,
                "ri.schm.l3",
                "Net modifications to Federal AGI",
                "ri.schm.l1y + ri.schm.l2m",
                CITE_SCHM,
                &["ri.schm.l1y", "ri.schm.l2m"],
                |ctx| ctx.get_money("ri.schm.l1y") + ctx.get_money("ri.schm.l2m"),
            )?;

            money_node(
                g,
                "ri.ri1040.l2",
                "Net modifications to Federal AGI",
                "ri.schm.l3",
                CITE_RI1040,
                &["ri.schm.l3"],
                |ctx| ctx.get_money("ri.schm.l3"),
            )?;

            money_node(
                g,
                "ri.ri1040.l3",
                "Modified Federal AGI",
                "ri.ri1040.l1 + ri.ri1040.l2",
                CITE_RI1040,
                &["ri.ri1040.l1", "ri.ri1040.l2"],
                |ctx| ctx.get_money("ri.ri1040.l1") + ctx.get_money("ri.ri1040.l2"),
            )?;

            // Phaseout factor for standard deduction and exemptions ($254,250 - $283,250)
            let sd_cite = p.standard_deduction.source.clone();
            node(
                g,
                "ri.ri1040.phaseout_factor",
                "Standard deduction and exemption phaseout factor",
                "1.00 <= $254,250; 20% step-down per $7,250 excess; 0.00 > $283,250",
                sd_cite.clone(),
                &["ri.ri1040.l3"],
                |ctx| {
                    let sd = &Params::load().standard_deduction;
                    Value::Rate(compute_phaseout_factor(
                        ctx.get_money("ri.ri1040.l3"),
                        sd.phaseout_start,
                        sd.phaseout_step,
                        sd.phaseout_max_excess,
                    ))
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l4",
                "Rhode Island standard deduction",
                "Base ($10,900/$21,800/$16,350) * ri.ri1040.phaseout_factor",
                sd_cite,
                &["us.filing_status", "ri.ri1040.phaseout_factor"],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let base = Params::load().standard_deduction.for_status(status);
                    let factor = ctx
                        .get_rate("ri.ri1040.phaseout_factor")
                        .unwrap_or(Rate::ONE);
                    base.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l5",
                "Modified AGI minus standard deduction",
                "max(0, ri.ri1040.l3 - ri.ri1040.l4)",
                CITE_RI1040,
                &["ri.ri1040.l3", "ri.ri1040.l4"],
                |ctx| (ctx.get_money("ri.ri1040.l3") - ctx.get_money("ri.ri1040.l4")).non_negative(),
            )?;

            let ex_cite = p.exemptions.source.clone();
            int_node(
                g,
                "ri.sche.l5",
                "Total Rhode Island exemptions",
                "0 if taxpayer claimable as dependent; else 1 + (1 if MFJ and spouse not dependent) + us.dependents.count",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.dependents.count",
                ],
                |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        return 0;
                    }
                    let status = FilingStatus::from_ctx(ctx);
                    let spouse = i64::from(
                        status == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    1 + spouse + ctx.get_integer("us.dependents.count").max(0)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l6",
                "Rhode Island exemption amount",
                "(ri.sche.l5 * $5,100) * ri.ri1040.phaseout_factor",
                ex_cite,
                &["ri.sche.l5", "ri.ri1040.phaseout_factor"],
                |ctx| {
                    let count = ctx.get_integer("ri.sche.l5").max(0);
                    let raw =
                        Money::from_cents(Params::load().exemptions.per_exemption.cents() * count);
                    let factor = ctx
                        .get_rate("ri.ri1040.phaseout_factor")
                        .unwrap_or(Rate::ONE);
                    raw.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l7",
                "Rhode Island taxable income",
                "max(0, ri.ri1040.l5 - ri.ri1040.l6)",
                CITE_RI1040,
                &["ri.ri1040.l5", "ri.ri1040.l6"],
                |ctx| {
                    (ctx.get_money("ri.ri1040.l5") - ctx.get_money("ri.ri1040.l6"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Line 8: RI Income Tax
            money_node(
                g,
                "ri.ri1040.l8",
                "Rhode Island income tax",
                "2025 RI Tax Table (< $100,000) or Tax Computation Worksheet (>= $100,000)",
                CITE_TAX,
                &["us.filing_status", "ri.ri1040.l7"],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("ri.ri1040.l7");
                    compute_ri_tax(Params::load(), status, ti)
                },
            )?;

            // Credits (Schedule I)
            let cr_cite = p.credits.source.clone();
            money_node(
                g,
                "ri.schi.l22",
                "Rhode Island allowable federal child and dependent care credit",
                "min(ri.ri1040.l8, 25% * us.f2441.l11)",
                cr_cite.clone(),
                &["ri.ri1040.l8", "us.f2441.l11"],
                |ctx| {
                    let credit = ctx
                        .get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate_dollars(Params::load().credits.child_care_rate);
                    credit.min(ctx.get_money("ri.ri1040.l8"))
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l9a",
                "Rhode Island percentage of allowable federal credit",
                "ri.schi.l22",
                CITE_RI1040,
                &["ri.schi.l22"],
                |ctx| ctx.get_money("ri.schi.l22"),
            )?;

            money_node(
                g,
                "ri.ri1040.l9d",
                "Total Rhode Island credits",
                "ri.ri1040.l9a",
                CITE_RI1040,
                &["ri.ri1040.l9a"],
                |ctx| ctx.get_money("ri.ri1040.l9a"),
            )?;

            money_node(
                g,
                "ri.ri1040.l10a",
                "Rhode Island income tax after credits",
                "max(0, ri.ri1040.l8 - ri.ri1040.l9d)",
                CITE_RI1040,
                &["ri.ri1040.l8", "ri.ri1040.l9d"],
                |ctx| {
                    (ctx.get_money("ri.ri1040.l8") - ctx.get_money("ri.ri1040.l9d")).non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l12a",
                "Rhode Island use/sales tax due",
                "ri.use_tax_due",
                CITE_RI1040,
                &["ri.use_tax_due"],
                |ctx| {
                    ctx.get_money("ri.use_tax_due")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l12b",
                "Rhode Island Individual Mandate Penalty (Form IND-HEALTH)",
                "$0 when full-year coverage applies (ri.health_coverage.full_year != false); Unsupported flagged in ri.scope when false",
                CITE_HEALTH,
                &["ri.health_coverage.full_year"],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.ri1040.l13a",
                "Total Rhode Island tax",
                "ri.ri1040.l10a + ri.ri1040.l12a + ri.ri1040.l12b",
                CITE_RI1040,
                &["ri.ri1040.l10a", "ri.ri1040.l12a", "ri.ri1040.l12b"],
                |ctx| {
                    ctx.get_money("ri.ri1040.l10a")
                        + ctx.get_money("ri.ri1040.l12a")
                        + ctx.get_money("ri.ri1040.l12b")
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l13b",
                "Total Rhode Island tax and contributions",
                "ri.ri1040.l13a",
                CITE_RI1040,
                &["ri.ri1040.l13a"],
                |ctx| ctx.get_money("ri.ri1040.l13a"),
            )?;

            // Payments & Refundable Credits
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ri.ri1040.l14a",
                "Rhode Island income tax withheld (Schedule W)",
                "sum of W-2 box 17 and 1099/W-2G Rhode Island state withholding",
                CITE_RI1040,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "RI") + sum_state_1099_withholding(ctx, "RI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l14b",
                "2025 Rhode Island estimated and extension payments",
                "ri.estimated_payments",
                CITE_RI1040,
                &["ri.estimated_payments"],
                |ctx| {
                    ctx.get_money("ri.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.scheic.l41",
                "Rhode Island earned income credit (16%)",
                "16% * us.f1040.l27a (unless opted out)",
                cr_cite,
                &["us.eic.opt_out", "us.f1040.l27a"],
                |ctx| {
                    if ctx.get_bool("us.eic.opt_out") {
                        return Money::ZERO;
                    }
                    ctx.get_money("us.f1040.l27a")
                        .non_negative()
                        .mul_rate_dollars(Params::load().credits.ri_eic_rate)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l14d",
                "Rhode Island earned income credit",
                "ri.scheic.l41",
                CITE_RI1040,
                &["ri.scheic.l41"],
                |ctx| ctx.get_money("ri.scheic.l41"),
            )?;

            money_node(
                g,
                "ri.ri1040.l14g",
                "Total payments and credits",
                "ri.ri1040.l14a + ri.ri1040.l14b + ri.ri1040.l14d",
                CITE_RI1040,
                &["ri.ri1040.l14a", "ri.ri1040.l14b", "ri.ri1040.l14d"],
                |ctx| {
                    ctx.get_money("ri.ri1040.l14a")
                        + ctx.get_money("ri.ri1040.l14b")
                        + ctx.get_money("ri.ri1040.l14d")
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l14i",
                "Net payments and credits",
                "ri.ri1040.l14g",
                CITE_RI1040,
                &["ri.ri1040.l14g"],
                |ctx| ctx.get_money("ri.ri1040.l14g"),
            )?;

            money_node(
                g,
                "ri.ri1040.l15a",
                "Amount due",
                "max(0, ri.ri1040.l13b - ri.ri1040.l14i)",
                CITE_RI1040,
                &["ri.ri1040.l13b", "ri.ri1040.l14i"],
                |ctx| {
                    (ctx.get_money("ri.ri1040.l13b") - ctx.get_money("ri.ri1040.l14i"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l15c",
                "Total amount due",
                "ri.ri1040.l15a",
                CITE_RI1040,
                &["ri.ri1040.l15a"],
                |ctx| ctx.get_money("ri.ri1040.l15a"),
            )?;

            money_node(
                g,
                "ri.ri1040.l16",
                "Overpayment",
                "max(0, ri.ri1040.l14i - ri.ri1040.l13b)",
                CITE_RI1040,
                &["ri.ri1040.l14i", "ri.ri1040.l13b"],
                |ctx| {
                    (ctx.get_money("ri.ri1040.l14i") - ctx.get_money("ri.ri1040.l13b"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l17",
                "Refund",
                "ri.ri1040.l16",
                CITE_RI1040,
                &["ri.ri1040.l16"],
                |ctx| ctx.get_money("ri.ri1040.l16"),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "ri.summary.agi",
                "Rhode Island Modified Federal AGI",
                "ri.ri1040.l3",
                CITE_RI1040,
                &["ri.ri1040.l3"],
                |ctx| ctx.get_money("ri.ri1040.l3"),
            )?;

            money_node(
                g,
                "ri.summary.taxable_income",
                "Rhode Island taxable income",
                "ri.ri1040.l7",
                CITE_RI1040,
                &["ri.ri1040.l7"],
                |ctx| ctx.get_money("ri.ri1040.l7"),
            )?;

            money_node(
                g,
                "ri.summary.total_tax",
                "Rhode Island total tax",
                "ri.ri1040.l13b",
                CITE_RI1040,
                &["ri.ri1040.l13b"],
                |ctx| ctx.get_money("ri.ri1040.l13b"),
            )?;

            money_node(
                g,
                "ri.summary.refund_or_owed",
                "Rhode Island refund (+) or amount due (-)",
                "ri.ri1040.l14i - ri.ri1040.l13b",
                CITE_RI1040,
                &["ri.ri1040.l14i", "ri.ri1040.l13b"],
                |ctx| ctx.get_money("ri.ri1040.l14i") - ctx.get_money("ri.ri1040.l13b"),
            )?;

            register_ri_printed_fields(g)?;

            // Scope gate
            node(
                g,
                "ri.scope",
                "Rhode Island Tier 1 scope validation",
                "Enforces full-year resident Form RI-1040 scope and guards nonresidents, IND-HEALTH penalty, other-state credits, unsplit muni interest, and ri.unsupported.*",
                CITE_RI1040,
                &[
                    "ri.residency",
                    "ri.health_coverage.full_year",
                    "ri.other_state_credit_claimed",
                    "ri.non_ri_muni_interest",
                    "us.f1040.l2a",
                    "ri.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ri.residency")
                        && res != "full_year_resident"
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Rhode Island returns (Form RI-1040NR) are outside Tier 1 scope",
                            vec!["ri.nonresident".to_string()],
                            Some("ri-dot.i1040nr.2025; ri-dot.i1040.2025 p.I-1".to_string()),
                        );
                    }

                    if matches!(ctx.get("ri.health_coverage.full_year"), Value::Bool(false)) {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Rhode Island Individual Mandate Shared Responsibility Penalty (Form IND-HEALTH) is outside Tier 1 scope",
                            vec!["ri.health_mandate_penalty".to_string()],
                            Some(CITE_HEALTH.to_string()),
                        );
                    }

                    if ctx.get_bool("ri.other_state_credit_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Rhode Island credit for income taxes paid to another state (Schedule II / RI-1040MU) is outside Tier 1 scope",
                            vec!["ri.other_state_credit".to_string()],
                            Some(CITE_RI1040.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("ri.non_ri_muni_interest").is_absent()
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) requires explicit ri.non_ri_muni_interest for Schedule M Line 2a",
                            vec!["ri.non_ri_muni_interest".to_string()],
                            Some(CITE_SCHM.to_string()),
                        );
                    }

                    for (key, _) in ctx.query("ri.unsupported.*") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Rhode Island Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_RI1040.to_string()),
                        );
                    }

                    Value::Bool(in_scope)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ri", "Rhode Island", CITE_RI1040, false);

        for (fact, kind, label, help, cite) in [
            (
                "ri.health_coverage.full_year",
                QuestionKind::Bool,
                "Full-year Minimum Essential Health Coverage (Form IND-HEALTH)",
                "Whether all members of your tax household had qualifying health coverage for all 12 months of 2025 (defaults to full-year coverage if blank).",
                CITE_HEALTH,
            ),
            (
                "ri.non_ri_muni_interest",
                QuestionKind::Money,
                "Non-Rhode Island state and municipal bond interest",
                "Tax-exempt interest from bonds issued by states other than Rhode Island (Schedule M Line 2a).",
                CITE_SCHM,
            ),
            (
                "ri.use_tax_due",
                QuestionKind::Money,
                "Rhode Island use tax due (Schedule U)",
                "Use tax on out-of-state purchases where Rhode Island sales tax was not collected (Form RI-1040 Line 12a).",
                CITE_RI1040,
            ),
            (
                "ri.military_pension",
                QuestionKind::Money,
                "Military service pension included in Federal AGI",
                "100% exempt on Schedule M Line 1v.",
                CITE_SCHM,
            ),
            (
                "ri.railroad_retirement",
                QuestionKind::Money,
                "Railroad Retirement benefits included in Federal AGI",
                "100% exempt on Schedule M Line 1d.",
                CITE_SCHM,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ri", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Rhode Island TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(RhodeIsland2025)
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
        m.register_rules(&mut graph).expect("ri register_rules");
        m.register_interview(&mut interview);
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
            if let Ok(expected_int) = expected_str.parse::<i64>()
                && graph.get_value(line_id).as_integer().is_some()
            {
                assert_eq!(
                    graph.get_value(line_id).as_integer(),
                    Some(expected_int),
                    "integer line {line_id} mismatch in {}",
                    scenario.meta.id
                );
                continue;
            }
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
        assert_eq!(p.standard_deduction.single, Money::from_dollars(10_900));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(21_800));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(16_350));
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(5_100));
        assert_eq!(
            p.modifications.pension_annuity_max_per_person,
            Money::from_dollars(50_000)
        );
        assert_eq!(p.credits.child_care_rate, Rate::percent("25").unwrap());
        assert_eq!(p.credits.ri_eic_rate, Rate::percent("16").unwrap());

        let bad = PARAMS_TOML.replace("per_exemption", "exemption_amount");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_computation_worksheet_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(49)),
            Money::ZERO
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(59_000)),
            Money::from_dollars(2_213)
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(89_000)),
            Money::from_dollars(3_430)
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(99_950)),
            Money::from_dollars(3_950)
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(3_951)
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Mfj, Money::from_dollars(295_000)),
            Money::from_dollars(14_619)
        );
    }

    #[test]
    fn phaseout_factor_step_down() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(254_250)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(10_900))
        );

        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(254_251)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(8_720))
        );

        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(283_250)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(2_180))
        );

        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(283_251)));
        assert_eq!(g.get_value("ri.ri1040.l4").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ri.ri1040.l6").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn health_coverage_absent_defaults_clean_and_false_emits_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("ri.health_coverage.full_year", Value::Bool(false));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(
            unsupported[0].ids,
            vec!["ri.health_mandate_penalty".to_string()]
        );
    }

    #[test]
    fn fixture_ri_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_high_earner_phaseout() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-high-earner-phaseout.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_mandate_penalty_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ri/ri-mandate-penalty-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ri.health_mandate_penalty".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
