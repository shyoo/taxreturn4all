//! Hawaii tax year 2025 module (`hi` — Form N-11, full-year resident Tier 1).
//!
//! Implements Tier 1 full-year resident Hawaii individual income tax
//! (`StateTaxRegime::Progressive`) per `research/specs/2025/hi/resident.md` and
//! `crates/t4a-states-2025/params/hi.toml`:
//! - Federal AGI starting point (`us.f1040.l11a` -> Form N-11 Line 7)
//! - Hawaii additions (`Line 8` state/federal wage difference, `Line 9` out-of-state muni interest)
//! - Hawaii subtractions (`Line 13` qualifying employer/government pensions, `Line 14` 100% Social
//!   Security / Tier 1 RRB benefits, `Line 15` up to `$8,636` military reserve / Hawaii National
//!   Guard pay, `Line 18` U.S. government obligations interest net of Form 8815)
//! - Standard deduction (`$4,400` / `$6,424` / `$8,800`, dependent earned-income floor `$500`)
//! - Regular personal/spouse/dependent/age-65+ exemptions (`$1,144` each) and Form N-172 certified
//!   disability exemptions (`$7,000` / `$8,144` / `$9,288` / `$14,000`)
//! - Act 46, SLH 2024 widened 12-bracket progressive tax schedule (`1.40%`–`11.00%`; `$50`-band Tax
//!   Table `< $100,000` and Tax Rate Schedules `>= $100,000`) and `7.25%` alternative maximum net
//!   capital gains rate (`Tax on Capital Gains Worksheet` / `Line 27a`)
//! - Hawaii W-2 / 1099 / W-2G withholding (`Line 37`), estimated/prior-year/extension payments
//!   (`Lines 38–40`), voluntary contributions (`Line 44`), overpayment/refund/balance due, and
//!   explicit `Unsupported` scope gates (`hi.scope`).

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

/// The Hawaii TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/hi.toml");

const CITE_N11: &str = "hidotax.n11.2025 pp.1-4; hidotax.n11ins.2025 pp.2-23";
const CITE_EXEMPTIONS: &str = "hidotax.n11.2025 p.1 Lines 6a-6e, p.3 Line 25; hidotax.n11ins.2025 pp.9, 20; hileg.hrs235_54.2025";
const CITE_EXCLUSIONS: &str =
    "hidotax.n11.2025 p.2 Lines 13-18; hidotax.n11ins.2025 pp.2, 13-15, 31; hileg.hrs235_7.2025";
const CITE_STD_DED: &str =
    "hidotax.n11.2025 p.2 Line 23; hidotax.n11ins.2025 p.20; hileg.hrs235_2_4.2025";
const CITE_TAX: &str =
    "hidotax.n11.2025 p.3 Lines 27-27a; hidotax.n11ins.2025 pp.21, 33, 36-48; hileg.hrs235_51.2025";
const CITE_PAYMENTS: &str = "hidotax.n11.2025 pp.3-4 Lines 37-49; hidotax.n11ins.2025 pp.21-23";
const CITE_SCOPE: &str =
    "hidotax.n11ins.2025 pp.5, 11-22, 33; hidotax.n15ins.2025; hidotax.schcrins.2025";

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
pub struct TaxTableParams {
    pub source: String,
    pub note: String,
    pub use_table_below: Money,
    pub band_width: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub alt_rate: Rate,
    pub ordinary_floor: ByStatus<Money>,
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
    pub dependent_min: Money,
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
    pub personal: Money,
    pub age_65_plus: Money,
    pub dependent: Money,
    pub disability: Money,
    pub aged_born_before: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionsParams {
    pub source: String,
    pub military_reserve_guard_max: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirementsParams {
    pub source: String,
    pub single_under_65: Money,
    pub single_65_plus: Money,
    pub mfs_under_65: Money,
    pub mfs_65_plus: Money,
    pub hoh_under_65: Money,
    pub hoh_65_plus: Money,
    pub qss_under_65: Money,
    pub qss_65_plus: Money,
    pub mfj_under_65: Money,
    pub mfj_one_65_plus: Money,
    pub mfj_both_65_plus: Money,
}

/// Verified TY2025 Hawaii tax parameters from `params/hi.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub capital_gains: CapitalGainsParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub exclusions: ExclusionsParams,
    pub filing_requirements: FilingRequirementsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/hi.toml"))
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

fn is_active_unsupported_value(val: &Value) -> bool {
    match val {
        Value::Absent => false,
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && s != "false" && s != "0",
        _ => true,
    }
}

fn dependent_children_count(ctx: &EvalContext) -> i64 {
    let total_deps = ctx.get_integer("us.dependents.count").max(0);
    if total_deps == 0 {
        return 0;
    }
    let mut children = 0i64;
    for i in 0..4usize {
        let is_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.lived"));
        if !is_dep {
            continue;
        }
        let rel = ctx
            .get_str(&format!("us.person.{i}.relationship"))
            .unwrap_or("");
        if matches!(rel, "son" | "daughter" | "stepchild" | "foster_child") {
            children += 1;
        }
    }
    children.min(total_deps)
}

fn earned_income(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.ws.std_ded_dep.earned_income").is_absent() {
        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
    } else {
        ctx.get_money("us.f1040.l1z")
    }
    .non_negative()
    .round_dollars()
}

/// Evaluates regular Hawaii tax using the `$50`-band Tax Table (`< $100,000`) and
/// Act 46 Tax Rate Schedules I/II/III (`>= $100,000`).
fn compute_hi_regular_tax(p: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.for_status(status);
    if ti < p.tax_table.use_table_below {
        let bw = p.tax_table.band_width.whole_dollars().unwrap_or(50).max(1);
        let dollars = ti.whole_dollars().unwrap_or(0);
        let lo = (dollars / bw) * bw;
        let midpoint = Money::from_dollars(lo) + Money::from_cents(bw.saturating_mul(50));
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(ti, brackets).round_dollars()
    }
}

/// Evaluates Form N-11 Lines 27a and 27 using the Tax on Capital Gains Worksheet (`7.25%` alt max).
fn compute_hi_tax_and_cg(
    p: &Params,
    status: FilingStatus,
    taxable_income: Money,
    hawaii_net_cg: Money,
) -> (Money, Money) {
    let ti = taxable_income.non_negative().round_dollars();
    let reg_tax = compute_hi_regular_tax(p, status, ti);
    let floor = *p.capital_gains.ordinary_floor.get(status);
    let net_cg = hawaii_net_cg.non_negative().round_dollars();

    if ti > floor && net_cg > Money::ZERO {
        let ordinary_floor_ti = (ti - net_cg).max(floor);
        let cg_taxed = (ti - ordinary_floor_ti).non_negative();
        let alt_tax = compute_hi_regular_tax(p, status, ordinary_floor_ti)
            + cg_taxed.mul_rate_dollars(p.capital_gains.alt_rate);
        if alt_tax < reg_tax {
            return (cg_taxed, alt_tax);
        }
    }
    (Money::ZERO, reg_tax)
}

fn hawaii_net_capital_gain(ctx: &EvalContext) -> Money {
    if !ctx.get("us.schd.l15").is_absent() || !ctx.get("us.schd.l16").is_absent() {
        ctx.get_money("us.schd.l15")
            .min(ctx.get_money("us.schd.l16"))
            .non_negative()
            .round_dollars()
    } else {
        ctx.get_money("us.f1040.l7a").non_negative().round_dollars()
    }
}

/// Hawaii TY2025 [`StateModule`] (`Form N-11` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Hawaii2025;

impl StateModule for Hawaii2025 {
    fn state_code(&self) -> &str {
        "hi"
    }

    fn display_name(&self) -> &str {
        "Hawaii"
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
        Some("hi.n11")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![StateFormMeta::new(
            "hi.n11",
            "Form N-11 — Hawaii Individual Income Tax Return (Resident)",
        )]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("hi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("hi.summary.refund_or_owed".to_string()),
            agi_line: Some("hi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "n11" | "hi.n11" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("hi.n11.l48")
            .as_money()
            .unwrap_or(Money::ZERO);
        // hidotax.n11ins.2025 pp.6, 23-25 ("Where to File", "Line 49", "Attachments", "How to Pay")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Hawaii Department of Taxation".into(),
                "Attn: Payment Section".into(),
                "P.O. Box 1530".into(),
                "Honolulu, HI 96806-1530".into(),
            ]
        } else {
            vec![
                "Hawaii Department of Taxation".into(),
                "P.O. Box 3559".into(),
                "Honolulu, HI 96811-3559".into(),
            ]
        };
        let mut attachments = vec![
            "Assemble Form N-11 (pp.1-4) and any required Hawaii schedules/statements behind Form N-11 (federal Schedules C, E, F are not required).".into(),
            "Attach Copy 2 of Forms HW-2, W-2, and 1099-G showing Hawaii withholding to the front of Form N-11.".into(),
            "Sign and date Form N-11 page 4 in ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Hawaii State Tax Collector\" and attach to the front of Form N-11.".into(),
            );
            attachments
                .push("Write your SSN and \"2025 Form N-11\" on the check or money order.".into());
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            // Exemptions (Lines 6a-6e)
            int_node(
                g,
                "hi.n11.l6a",
                "Exemptions: Yourself (+ 65 or over)",
                "0 if claimable as dependent; else 1 + (1 if born before 1961-01-02)",
                CITE_EXEMPTIONS,
                &["us.taxpayer.can_be_claimed_as_dependent", "us.taxpayer.dob"],
                |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        return 0;
                    }
                    let aged = i64::from(is_born_before(
                        ctx,
                        "us.taxpayer.dob",
                        &Params::load().exemptions.aged_born_before,
                    ));
                    1 + aged
                },
            )?;

            int_node(
                g,
                "hi.n11.l6b",
                "Exemptions: Spouse (+ 65 or over)",
                "If MFJ and not claimable as dependent: 1 + (1 if born before 1961-01-02)",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.spouse.dob",
                ],
                |ctx| {
                    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj
                        || ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
                    {
                        return 0;
                    }
                    let aged = i64::from(is_born_before(
                        ctx,
                        "us.spouse.dob",
                        &Params::load().exemptions.aged_born_before,
                    ));
                    1 + aged
                },
            )?;

            int_node(
                g,
                "hi.n11.l6c",
                "Dependent children",
                "Qualifying dependent children from federal dependents",
                CITE_EXEMPTIONS,
                &[
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*.ctc",
                    "us.f1040.l0.dependent.*.odc",
                    "us.f1040.l0.dependent.*.lived",
                    "us.person.*.relationship",
                ],
                dependent_children_count,
            )?;

            int_node(
                g,
                "hi.n11.l6d",
                "Other dependents",
                "max(0, us.dependents.count - hi.n11.l6c)",
                CITE_EXEMPTIONS,
                &["us.dependents.count", "hi.n11.l6c"],
                |ctx| {
                    let total = ctx.get_integer("us.dependents.count").max(0);
                    let children = ctx.get_integer("hi.n11.l6c").max(0);
                    (total - children).max(0)
                },
            )?;

            int_node(
                g,
                "hi.n11.l6e",
                "Total exemptions claimed",
                "hi.n11.l6a + hi.n11.l6b + hi.n11.l6c + hi.n11.l6d",
                CITE_EXEMPTIONS,
                &["hi.n11.l6a", "hi.n11.l6b", "hi.n11.l6c", "hi.n11.l6d"],
                |ctx| {
                    ctx.get_integer("hi.n11.l6a")
                        + ctx.get_integer("hi.n11.l6b")
                        + ctx.get_integer("hi.n11.l6c")
                        + ctx.get_integer("hi.n11.l6d")
                },
            )?;

            // Income and Hawaii modifications (Lines 7-20)
            money_node(
                g,
                "hi.n11.l7",
                "Federal adjusted gross income",
                "us.f1040.l11a",
                CITE_N11,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
            )?;

            money_node(
                g,
                "hi.n11.l8",
                "Difference in state/federal wages",
                "Sum over HI W-2s of max(0, box16 - box1)",
                CITE_N11,
                &["us.w2.*.box1", "us.w2.*.box15", "us.w2.*.box16"],
                |ctx| {
                    let mut diff = Money::ZERO;
                    for (id, value) in ctx.query("us.w2.*.box16") {
                        let Some(prefix) = id.strip_suffix(".box16") else {
                            continue;
                        };
                        let is_hi = ctx
                            .get_str(&format!("{prefix}.box15"))
                            .is_some_and(|st| st.trim().eq_ignore_ascii_case("HI"));
                        if !is_hi {
                            continue;
                        }
                        let box16 = value.as_money().unwrap_or(Money::ZERO);
                        let box1 = ctx.get_money(&format!("{prefix}.box1"));
                        diff += (box16 - box1).non_negative();
                    }
                    diff.round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l9",
                "Interest on out-of-state bonds",
                "hi.oos_muni_interest",
                CITE_N11,
                &["hi.oos_muni_interest"],
                |ctx| {
                    ctx.get_money("hi.oos_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l10",
                "Other Hawaii additions to federal AGI",
                "$0 in Tier 1 (Unsupported if hi.other_additions > 0)",
                CITE_N11,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "hi.n11.l11",
                "Total Hawaii additions to federal AGI",
                "hi.n11.l8 + hi.n11.l9 + hi.n11.l10",
                CITE_N11,
                &["hi.n11.l8", "hi.n11.l9", "hi.n11.l10"],
                |ctx| {
                    ctx.get_money("hi.n11.l8")
                        + ctx.get_money("hi.n11.l9")
                        + ctx.get_money("hi.n11.l10")
                },
            )?;

            money_node(
                g,
                "hi.n11.l12",
                "Federal AGI plus Hawaii additions",
                "hi.n11.l7 + hi.n11.l11",
                CITE_N11,
                &["hi.n11.l7", "hi.n11.l11"],
                |ctx| ctx.get_money("hi.n11.l7") + ctx.get_money("hi.n11.l11"),
            )?;

            money_node(
                g,
                "hi.n11.l13",
                "Pensions taxed federally but not by Hawaii",
                "hi.exempt_pension",
                CITE_EXCLUSIONS,
                &["hi.exempt_pension"],
                |ctx| {
                    ctx.get_money("hi.exempt_pension")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l14",
                "Social Security benefits taxed federally",
                "us.f1040.l6b * 100%",
                CITE_EXCLUSIONS,
                &["us.f1040.l6b"],
                move |ctx| {
                    ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate_dollars(p.exclusions.social_security_exempt_rate)
                },
            )?;

            money_node(
                g,
                "hi.n11.l15",
                "Military reserve / Hawaii National Guard duty pay",
                "min($8,636, hi.military_reserve_guard_pay)",
                CITE_EXCLUSIONS,
                &["hi.military_reserve_guard_pay"],
                move |ctx| {
                    ctx.get_money("hi.military_reserve_guard_pay")
                        .non_negative()
                        .min(p.exclusions.military_reserve_guard_max)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l16",
                "Payments to an Individual Housing Account",
                "$0 in Tier 1 (Unsupported if hi.iha_deduction > 0)",
                CITE_EXCLUSIONS,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "hi.n11.l17",
                "Exceptional trees deduction",
                "$0 in Tier 1 (Unsupported if hi.exceptional_trees_deduction > 0)",
                CITE_EXCLUSIONS,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "hi.n11.l18",
                "Other Hawaii subtractions from federal AGI",
                "max(0, sum(1099-int.*.box3) + sum(1099-oid.*.box8) - us.f8815.l14)",
                CITE_EXCLUSIONS,
                &["us.1099-int.*.box3", "us.1099-oid.*.box8", "us.f8815.l14"],
                move |ctx| {
                    let us_int = ctx.sum_money("us.1099-int.*.box3")
                        + ctx.sum_money("us.1099-oid.*.box8")
                        - ctx.get_money("us.f8815.l14");
                    us_int
                        .non_negative()
                        .mul_rate_dollars(p.exclusions.us_obligations_exempt_rate)
                },
            )?;

            money_node(
                g,
                "hi.n11.l19",
                "Total Hawaii subtractions",
                "l13 + l14 + l15 + l16 + l17 + l18",
                CITE_N11,
                &[
                    "hi.n11.l13",
                    "hi.n11.l14",
                    "hi.n11.l15",
                    "hi.n11.l16",
                    "hi.n11.l17",
                    "hi.n11.l18",
                ],
                |ctx| {
                    ctx.get_money("hi.n11.l13")
                        + ctx.get_money("hi.n11.l14")
                        + ctx.get_money("hi.n11.l15")
                        + ctx.get_money("hi.n11.l16")
                        + ctx.get_money("hi.n11.l17")
                        + ctx.get_money("hi.n11.l18")
                },
            )?;

            money_node(
                g,
                "hi.n11.l20",
                "Hawaii Adjusted Gross Income",
                "hi.n11.l12 - hi.n11.l19",
                CITE_N11,
                &["hi.n11.l12", "hi.n11.l19"],
                |ctx| ctx.get_money("hi.n11.l12") - ctx.get_money("hi.n11.l19"),
            )?;

            // Deductions, exemptions, taxable income, and tax (Lines 22-27)
            money_node(
                g,
                "hi.n11.l22",
                "Total Hawaii itemized deductions",
                "$0 in Tier 1 (Unsupported if itemizing)",
                CITE_N11,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "hi.n11.l23",
                "Hawaii standard deduction",
                "$4,400 Single/MFS, $6,424 HoH, $8,800 MFJ/QSS; dependent limited to min(std, max($500, earned))",
                CITE_STD_DED,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.f1040.ws.std_ded_dep.earned_income",
                    "us.f1040.l1z",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let base = p.standard_deduction.for_status(status);
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        let earned = earned_income(ctx);
                        base.min(p.standard_deduction.dependent_min.max(earned))
                    } else {
                        base
                    }
                },
            )?;

            money_node(
                g,
                "hi.n11.l24",
                "Hawaii AGI minus deduction",
                "max(0, hi.n11.l20 - hi.n11.l23)",
                CITE_N11,
                &["hi.n11.l20", "hi.n11.l23"],
                |ctx| (ctx.get_money("hi.n11.l20") - ctx.get_money("hi.n11.l23")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n11.l25",
                "Hawaii exemptions",
                "Form N-172 disability ($7,000/$8,144/$9,288/$14,000) or hi.n11.l6e * $1,144",
                CITE_EXEMPTIONS,
                &[
                    "hi.n11.l6e",
                    "hi.taxpayer.is_disabled_n172",
                    "hi.spouse.is_disabled_n172",
                    "us.filing_status",
                    "us.spouse.dob",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let tp_dis = ctx.get_bool("hi.taxpayer.is_disabled_n172");
                    let sp_dis =
                        status == FilingStatus::Mfj && ctx.get_bool("hi.spouse.is_disabled_n172");
                    if tp_dis || sp_dis {
                        if tp_dis && sp_dis {
                            mul_money_i64(p.exemptions.disability, 2)
                        } else if status == FilingStatus::Mfj {
                            let sp_ex = if ctx.get_bool("us.spouse.can_be_claimed_as_dependent") {
                                0
                            } else {
                                1 + i64::from(is_born_before(
                                    ctx,
                                    "us.spouse.dob",
                                    &p.exemptions.aged_born_before,
                                ))
                            };
                            p.exemptions.disability + mul_money_i64(p.exemptions.personal, sp_ex)
                        } else {
                            p.exemptions.disability
                        }
                    } else {
                        mul_money_i64(
                            p.exemptions.personal,
                            ctx.get_integer("hi.n11.l6e").max(0),
                        )
                    }
                },
            )?;

            money_node(
                g,
                "hi.n11.l26",
                "Hawaii taxable income",
                "max(0, hi.n11.l24 - hi.n11.l25)",
                CITE_N11,
                &["hi.n11.l24", "hi.n11.l25"],
                |ctx| (ctx.get_money("hi.n11.l24") - ctx.get_money("hi.n11.l25")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n11.l27a",
                "Net capital gain taxed at 7.25% alternative rate",
                "Tax on Capital Gains Worksheet Line 14 when 7.25% alternative tax is lower than regular tax",
                CITE_TAX,
                &[
                    "us.filing_status",
                    "hi.n11.l26",
                    "us.schd.l15",
                    "us.schd.l16",
                    "us.f1040.l7a",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("hi.n11.l26");
                    let net_cg = hawaii_net_capital_gain(ctx);
                    compute_hi_tax_and_cg(p, status, ti, net_cg).0
                },
            )?;

            money_node(
                g,
                "hi.n11.l27",
                "Hawaii tax",
                "min(regular Tax Table / Rate Schedule tax, 7.25% Capital Gains Worksheet tax)",
                CITE_TAX,
                &[
                    "us.filing_status",
                    "hi.n11.l26",
                    "us.schd.l15",
                    "us.schd.l16",
                    "us.f1040.l7a",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("hi.n11.l26");
                    let net_cg = hawaii_net_capital_gain(ctx);
                    compute_hi_tax_and_cg(p, status, ti, net_cg).1
                },
            )?;

            // Credits, payments, and settlement (Lines 28-48)
            for (line, label) in [
                ("hi.n11.l28", "Refundable Food/Excise Tax Credit (Form N-311)"),
                ("hi.n11.l29", "Credit for low-income household renters (Sch. X)"),
                ("hi.n11.l30", "Credit for child and dependent care expenses (Sch. X)"),
                ("hi.n11.l31", "Credit for child passenger restraint system"),
                ("hi.n11.l32", "Total refundable tax credits from Schedule CR Part I"),
            ] {
                money_node(
                    g,
                    line,
                    label,
                    "$0 in Tier 1 (Unsupported if claimed)",
                    CITE_N11,
                    &[],
                    |_ctx| Money::ZERO,
                )?;
            }

            money_node(
                g,
                "hi.n11.l33",
                "Total refundable credits",
                "l28 + l29 + l30 + l31 + l32",
                CITE_N11,
                &[
                    "hi.n11.l28",
                    "hi.n11.l29",
                    "hi.n11.l30",
                    "hi.n11.l31",
                    "hi.n11.l32",
                ],
                |ctx| {
                    ctx.get_money("hi.n11.l28")
                        + ctx.get_money("hi.n11.l29")
                        + ctx.get_money("hi.n11.l30")
                        + ctx.get_money("hi.n11.l31")
                        + ctx.get_money("hi.n11.l32")
                },
            )?;

            money_node(
                g,
                "hi.n11.l34",
                "Adjusted tax liability",
                "hi.n11.l27 - hi.n11.l33",
                CITE_N11,
                &["hi.n11.l27", "hi.n11.l33"],
                |ctx| ctx.get_money("hi.n11.l27") - ctx.get_money("hi.n11.l33"),
            )?;

            money_node(
                g,
                "hi.n11.l35",
                "Total nonrefundable credits (Schedule CR Part II)",
                "$0 in Tier 1 (Unsupported if claimed)",
                CITE_N11,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "hi.n11.l36",
                "Balance",
                "hi.n11.l34 - hi.n11.l35",
                CITE_N11,
                &["hi.n11.l34", "hi.n11.l35"],
                |ctx| ctx.get_money("hi.n11.l34") - ctx.get_money("hi.n11.l35"),
            )?;

            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "hi.n11.l37",
                "Hawaii income tax withheld",
                "sum_state_w2_withholding(\"HI\") + sum_state_1099_withholding(\"HI\")",
                CITE_PAYMENTS,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "HI") + sum_state_1099_withholding(ctx, "HI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l38",
                "2025 estimated tax payments",
                "hi.estimated_payments",
                CITE_PAYMENTS,
                &["hi.estimated_payments"],
                |ctx| {
                    ctx.get_money("hi.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l39",
                "2024 overpayment applied to 2025 estimated tax",
                "hi.prior_year_overpayment_applied",
                CITE_PAYMENTS,
                &["hi.prior_year_overpayment_applied"],
                |ctx| {
                    ctx.get_money("hi.prior_year_overpayment_applied")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l40",
                "Amount paid with extension",
                "hi.extension_payments",
                CITE_PAYMENTS,
                &["hi.extension_payments"],
                |ctx| {
                    ctx.get_money("hi.extension_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l41",
                "Total payments",
                "l37 + l38 + l39 + l40",
                CITE_PAYMENTS,
                &["hi.n11.l37", "hi.n11.l38", "hi.n11.l39", "hi.n11.l40"],
                |ctx| {
                    ctx.get_money("hi.n11.l37")
                        + ctx.get_money("hi.n11.l38")
                        + ctx.get_money("hi.n11.l39")
                        + ctx.get_money("hi.n11.l40")
                },
            )?;

            money_node(
                g,
                "hi.n11.l42",
                "Amount overpaid",
                "max(0, hi.n11.l41 - hi.n11.l36)",
                CITE_PAYMENTS,
                &["hi.n11.l41", "hi.n11.l36"],
                |ctx| (ctx.get_money("hi.n11.l41") - ctx.get_money("hi.n11.l36")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n11.l44",
                "Voluntary contributions total",
                "Sum of hi.donations.* checkoffs",
                CITE_PAYMENTS,
                &["hi.donations.*"],
                |ctx| {
                    ctx.query("hi.donations.*")
                        .into_iter()
                        .map(|(_, v)| v.as_money().unwrap_or(Money::ZERO).non_negative())
                        .sum::<Money>()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n11.l45",
                "Overpayment after voluntary contributions",
                "max(0, hi.n11.l42 - hi.n11.l44)",
                CITE_PAYMENTS,
                &["hi.n11.l42", "hi.n11.l44"],
                |ctx| (ctx.get_money("hi.n11.l42") - ctx.get_money("hi.n11.l44")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n11.l46",
                "Overpayment applied to 2026 estimated tax",
                "min(hi.n11.l45, max(0, hi.refund.apply_to_estimated_tax))",
                CITE_PAYMENTS,
                &["hi.n11.l45", "hi.refund.apply_to_estimated_tax"],
                |ctx| {
                    ctx.get_money("hi.n11.l45").min(
                        ctx.get_money("hi.refund.apply_to_estimated_tax")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            )?;

            money_node(
                g,
                "hi.n11.l47a",
                "Refund",
                "hi.n11.l45 - hi.n11.l46 (issued if >= $1)",
                CITE_PAYMENTS,
                &["hi.n11.l45", "hi.n11.l46"],
                |ctx| {
                    let net =
                        (ctx.get_money("hi.n11.l45") - ctx.get_money("hi.n11.l46")).non_negative();
                    if net >= Money::from_dollars(1) {
                        net
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "hi.n11.l48",
                "Amount you owe",
                "max(0, hi.n11.l36 - hi.n11.l41)",
                CITE_PAYMENTS,
                &["hi.n11.l36", "hi.n11.l41"],
                |ctx| (ctx.get_money("hi.n11.l36") - ctx.get_money("hi.n11.l41")).non_negative(),
            )?;

            // Printed form checkboxes, negative signs, and header/footer lines
            for (id, label, target) in [
                ("hi.n11.l0.filing.single", "Filing status: Single", FilingStatus::Single),
                ("hi.n11.l0.filing.mfj", "Filing status: Married filing jointly", FilingStatus::Mfj),
                ("hi.n11.l0.filing.mfs", "Filing status: Married filing separately", FilingStatus::Mfs),
                ("hi.n11.l0.filing.hoh", "Filing status: Head of household", FilingStatus::Hoh),
                ("hi.n11.l0.filing.qss", "Filing status: Qualifying surviving spouse", FilingStatus::Qss),
            ] {
                node(
                    g,
                    id,
                    label,
                    "true if us.filing_status matches",
                    CITE_N11,
                    &["us.filing_status"],
                    move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == target),
                )?;
            }

            node(
                g,
                "hi.n11.l6a.yourself",
                "Line 6a Yourself box",
                "!us.taxpayer.can_be_claimed_as_dependent",
                CITE_EXEMPTIONS,
                &["us.taxpayer.can_be_claimed_as_dependent"],
                |ctx| Value::Bool(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
            )?;
            node(
                g,
                "hi.n11.l6a.age65",
                "Line 6a Age 65 or over box",
                "hi.n11.l6a.yourself && taxpayer born before 1961-01-02",
                CITE_EXEMPTIONS,
                &["us.taxpayer.can_be_claimed_as_dependent", "us.taxpayer.dob"],
                |ctx| {
                    Value::Bool(
                        !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                            && is_born_before(
                                ctx,
                                "us.taxpayer.dob",
                                &Params::load().exemptions.aged_born_before,
                            ),
                    )
                },
            )?;
            node(
                g,
                "hi.n11.l6b.spouse",
                "Line 6b Spouse box",
                "MFJ && !us.spouse.can_be_claimed_as_dependent",
                CITE_EXEMPTIONS,
                &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
                |ctx| {
                    Value::Bool(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    )
                },
            )?;
            node(
                g,
                "hi.n11.l6b.age65",
                "Line 6b Spouse age 65 or over box",
                "hi.n11.l6b.spouse && spouse born before 1961-01-02",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.spouse.dob",
                ],
                |ctx| {
                    Value::Bool(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
                            && is_born_before(
                                ctx,
                                "us.spouse.dob",
                                &Params::load().exemptions.aged_born_before,
                            ),
                    )
                },
            )?;
            int_node(
                g,
                "hi.n11.l6a.ab_count",
                "Lines 6a and 6b total boxes checked",
                "hi.n11.l6a + hi.n11.l6b",
                CITE_EXEMPTIONS,
                &["hi.n11.l6a", "hi.n11.l6b"],
                |ctx| ctx.get_integer("hi.n11.l6a") + ctx.get_integer("hi.n11.l6b"),
            )?;
            node(
                g,
                "hi.n11.l0.claimed_as_dependent",
                "Line 21 dependent checkbox",
                "taxpayer (or MFJ spouse) can be claimed as a dependent",
                CITE_STD_DED,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    Value::Bool(
                        ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                            || (FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                                && ctx.get_bool("us.spouse.can_be_claimed_as_dependent")),
                    )
                },
            )?;

            for (neg_id, src_id, label) in [
                ("hi.n11.l7.negative", "hi.n11.l7", "Line 7 minus sign indicator"),
                ("hi.n11.l12.negative", "hi.n11.l12", "Line 12 minus sign indicator"),
                ("hi.n11.l20.negative", "hi.n11.l20", "Line 20 minus sign indicator"),
                ("hi.n11.l24.negative", "hi.n11.l24", "Line 24 minus sign indicator"),
                ("hi.n11.l34.negative", "hi.n11.l34", "Line 34 minus sign indicator"),
                ("hi.n11.l36.negative", "hi.n11.l36", "Line 36 minus sign indicator"),
            ] {
                node(
                    g,
                    neg_id,
                    label,
                    "\"-\" if line < 0, else \"\"",
                    CITE_N11,
                    &[src_id],
                    move |ctx| {
                        Value::Text(if ctx.get_money(src_id) < Money::ZERO {
                            "-".into()
                        } else {
                            String::new()
                        })
                    },
                )?;
            }

            node(
                g,
                "hi.n11.l25.disabled_yourself",
                "Line 25 disabled exemption: Yourself",
                "hi.taxpayer.is_disabled_n172",
                CITE_EXEMPTIONS,
                &["hi.taxpayer.is_disabled_n172"],
                |ctx| Value::Bool(ctx.get_bool("hi.taxpayer.is_disabled_n172")),
            )?;
            node(
                g,
                "hi.n11.l25.disabled_spouse",
                "Line 25 disabled exemption: Spouse",
                "MFJ && hi.spouse.is_disabled_n172",
                CITE_EXEMPTIONS,
                &["us.filing_status", "hi.spouse.is_disabled_n172"],
                |ctx| {
                    Value::Bool(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                            && ctx.get_bool("hi.spouse.is_disabled_n172"),
                    )
                },
            )?;
            node(
                g,
                "hi.n11.l27.tax_table",
                "Line 27 tax method: Tax Table",
                "hi.n11.l27a == 0 && hi.n11.l26 < $100,000",
                CITE_TAX,
                &["hi.n11.l26", "hi.n11.l27a"],
                move |ctx| {
                    Value::Bool(
                        ctx.get_money("hi.n11.l27a").is_zero()
                            && ctx.get_money("hi.n11.l26").non_negative().round_dollars()
                                < p.tax_table.use_table_below,
                    )
                },
            )?;
            node(
                g,
                "hi.n11.l27.rate_schedule",
                "Line 27 tax method: Tax Rate Schedule",
                "hi.n11.l27a == 0 && hi.n11.l26 >= $100,000",
                CITE_TAX,
                &["hi.n11.l26", "hi.n11.l27a"],
                move |ctx| {
                    Value::Bool(
                        ctx.get_money("hi.n11.l27a").is_zero()
                            && ctx.get_money("hi.n11.l26").non_negative().round_dollars()
                                >= p.tax_table.use_table_below,
                    )
                },
            )?;
            node(
                g,
                "hi.n11.l27.capital_gains",
                "Line 27 tax method: Capital Gains Tax",
                "hi.n11.l27a > 0",
                CITE_TAX,
                &["hi.n11.l27a"],
                |ctx| Value::Bool(ctx.get_money("hi.n11.l27a") > Money::ZERO),
            )?;

            money_node(
                g,
                "hi.n11.l49",
                "Payment amount",
                "hi.n11.l48",
                CITE_PAYMENTS,
                &["hi.n11.l48"],
                |ctx| ctx.get_money("hi.n11.l48"),
            )?;
            money_node(
                g,
                "hi.n11.l50",
                "Estimated tax penalty",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                &[],
                |_ctx| Money::ZERO,
            )?;

            for (yes_id, no_id, fed_id, label) in [
                ("hi.n11.l51.yes", "hi.n11.l51.no", "us.sch1.l3", "Line 51 Schedule C"),
                ("hi.n11.l52.yes", "hi.n11.l52.no", "us.sch1.l5", "Line 52 Schedule E"),
                ("hi.n11.l53.yes", "hi.n11.l53.no", "us.sch1.l6", "Line 53 Schedule F"),
            ] {
                node(
                    g,
                    yes_id,
                    format!("{label}: Yes"),
                    format!("{fed_id} != 0"),
                    CITE_N11,
                    &[fed_id],
                    move |ctx| Value::Bool(!ctx.get_money(fed_id).is_zero()),
                )?;
                node(
                    g,
                    no_id,
                    format!("{label}: No"),
                    format!("{fed_id} == 0"),
                    CITE_N11,
                    &[fed_id],
                    move |ctx| Value::Bool(ctx.get_money(fed_id).is_zero()),
                )?;
            }

            // Summary adapter nodes
            money_node(
                g,
                "hi.summary.agi",
                "Hawaii AGI",
                "hi.n11.l20",
                CITE_N11,
                &["hi.n11.l20"],
                |ctx| ctx.get_money("hi.n11.l20"),
            )?;

            money_node(
                g,
                "hi.summary.taxable_income",
                "Hawaii taxable income",
                "hi.n11.l26",
                CITE_N11,
                &["hi.n11.l26"],
                |ctx| ctx.get_money("hi.n11.l26"),
            )?;

            money_node(
                g,
                "hi.summary.total_tax",
                "Hawaii total tax after nonrefundable credits",
                "max(0, hi.n11.l36)",
                CITE_N11,
                &["hi.n11.l36"],
                |ctx| ctx.get_money("hi.n11.l36").non_negative(),
            )?;

            money_node(
                g,
                "hi.summary.refund_or_owed",
                "Hawaii refund (+) or amount owed (-)",
                "hi.n11.l41 - hi.n11.l36",
                CITE_PAYMENTS,
                &["hi.n11.l41", "hi.n11.l36"],
                |ctx| ctx.get_money("hi.n11.l41") - ctx.get_money("hi.n11.l36"),
            )?;

            // Scope gate
            node(
                g,
                "hi.scope",
                "Hawaii Tier 1 full-year resident scope gate",
                "Validates full-year residency (Form N-11 vs N-15), other-state credit, itemized deductions, NOL, out-of-scope additions/subtractions/credits, and hi.unsupported.*",
                CITE_SCOPE,
                &[
                    "hi.residency",
                    "hi.other_state_credit_claimed",
                    "us.filing_status",
                    "us.spouse.itemizes_separate",
                    "hi.itemized_deductions",
                    "hi.n11.itemizes",
                    "hi.n11.l20",
                    "hi.other_additions",
                    "hi.iha_deduction",
                    "hi.exceptional_trees_deduction",
                    "hi.other_subtractions",
                    "hi.refundable_credits_claimed",
                    "hi.nonrefundable_credits_claimed",
                    "hi.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("hi.residency")
                        && res != "full_year_resident"
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Hawaii returns (Form N-15) are outside Tier 1 Form N-11 scope",
                            vec!["hi.residency".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.other_state_credit_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii credit for income taxes paid to another state or foreign country (Schedule CR Line 12) is outside Tier 1 scope",
                            vec!["hi.other_state_credit_claimed".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if (FilingStatus::from_ctx(ctx) == FilingStatus::Mfs
                        && ctx.get_bool("us.spouse.itemizes_separate"))
                        || ctx.get_money("hi.itemized_deductions") > Money::ZERO
                        || ctx.get_bool("hi.n11.itemizes")
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii itemized deductions (Form N-11 Lines 21a-22) are outside Tier 1 scope",
                            vec!["hi.n11.l22".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.n11.l20") < Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Negative Hawaii AGI / net operating loss carryback or carryover is outside Tier 1 scope",
                            vec!["hi.n11.l20".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.other_additions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii Form N-11 Line 10 other additions worksheet items are outside Tier 1 scope",
                            vec!["hi.n11.l10".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.iha_deduction") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Individual Housing Account deduction (Form N-11 Line 16) is outside Tier 1 scope",
                            vec!["hi.n11.l16".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.exceptional_trees_deduction") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Exceptional trees deduction (Form N-11 Line 17) is outside Tier 1 scope",
                            vec!["hi.n11.l17".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.other_subtractions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii Form N-11 Line 18 other subtractions worksheet items are outside Tier 1 scope",
                            vec!["hi.n11.l18".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.refundable_credits_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii refundable credits (Form N-311, Schedule X, Schedule CR Part I, Hawaii EITC) are outside Tier 1 scope",
                            vec!["hi.n11.l33".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.nonrefundable_credits_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii nonrefundable credits (Schedule CR Part II) are outside Tier 1 scope",
                            vec!["hi.n11.l35".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("hi.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Hawaii Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.to_string()),
                            );
                        }
                    }

                    Value::Bool(in_scope)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "hi", "Hawaii", CITE_N11, false);

        for (fact, kind, label, help, cite) in [
            (
                "hi.prior_year_overpayment_applied",
                QuestionKind::Money,
                "2024 Hawaii overpayment applied to 2025 estimated tax",
                "Amount from your 2024 Form N-11 applied toward 2025 estimated tax (Form N-11 Line 39).",
                CITE_PAYMENTS,
            ),
            (
                "hi.extension_payments",
                QuestionKind::Money,
                "Amount paid with Hawaii Form N-200V extension",
                "Payments submitted with Form N-200V for a 2025 filing extension (Form N-11 Line 40).",
                CITE_PAYMENTS,
            ),
            (
                "hi.oos_muni_interest",
                QuestionKind::Money,
                "Interest on out-of-state municipal bonds",
                "Tax-exempt interest from bonds issued by states or localities outside Hawaii, PR, USVI, Guam, or American Samoa (Form N-11 Line 9).",
                CITE_N11,
            ),
            (
                "hi.exempt_pension",
                QuestionKind::Money,
                "Qualifying employer-funded or government pension excluded by Hawaii",
                "Non-contributory employer-funded pension or government/military retirement distribution excluded on Form N-11 Line 13 (excludes 401(k)/457/TSP/IRA).",
                CITE_EXCLUSIONS,
            ),
            (
                "hi.military_reserve_guard_pay",
                QuestionKind::Money,
                "Qualifying military reserve or Hawaii National Guard duty pay",
                "Duty pay for reserve components or Hawaii National Guard, excluded up to $8,636 on Form N-11 Line 15.",
                CITE_EXCLUSIONS,
            ),
            (
                "hi.taxpayer.is_disabled_n172",
                QuestionKind::Bool,
                "Taxpayer certified blind, deaf, or totally disabled (Form N-172)",
                "Qualifies for Hawaii's $7,000 disability exemption on Form N-11 Line 25 in lieu of regular/age/dependent exemptions.",
                CITE_EXEMPTIONS,
            ),
            (
                "hi.spouse.is_disabled_n172",
                QuestionKind::Bool,
                "Spouse certified blind, deaf, or totally disabled (Form N-172)",
                "Qualifies for Hawaii's $7,000 spouse disability exemption on a joint Form N-11 Line 25.",
                CITE_EXEMPTIONS,
            ),
            (
                "hi.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Hawaii overpayment applied to 2026 estimated tax",
                "Portion of your 2025 Hawaii overpayment to credit forward to 2026 estimated tax (Form N-11 Line 46).",
                CITE_PAYMENTS,
            ),
            (
                "hi.itemized_deductions",
                QuestionKind::Money,
                "Hawaii itemized deductions amount",
                "Leave blank or $0 to use the Hawaii standard deduction; non-zero itemized deductions trigger an out-of-scope diagnostic.",
                CITE_SCOPE,
            ),
            (
                "hi.n11.itemizes",
                QuestionKind::Bool,
                "Electing to itemize deductions on Hawaii Form N-11",
                "Hawaii itemized deductions (Lines 21a-22) are outside Tier 1 scope.",
                CITE_SCOPE,
            ),
            (
                "hi.other_additions",
                QuestionKind::Money,
                "Other Hawaii additions to federal AGI (Line 10)",
                "Out-of-scope Hawaii additions worksheet items.",
                CITE_SCOPE,
            ),
            (
                "hi.iha_deduction",
                QuestionKind::Money,
                "Individual Housing Account payments (Line 16)",
                "Out-of-scope Individual Housing Account deduction.",
                CITE_SCOPE,
            ),
            (
                "hi.exceptional_trees_deduction",
                QuestionKind::Money,
                "Exceptional trees deduction (Line 17)",
                "Out-of-scope exceptional trees maintenance deduction.",
                CITE_SCOPE,
            ),
            (
                "hi.other_subtractions",
                QuestionKind::Money,
                "Other Hawaii subtractions from federal AGI (Line 18 worksheet)",
                "Out-of-scope Hawaii subtractions beyond U.S. government interest.",
                CITE_SCOPE,
            ),
            (
                "hi.refundable_credits_claimed",
                QuestionKind::Bool,
                "Claiming Hawaii refundable credits (Form N-311 / Sch. X / Sch. CR Part I)",
                "Refundable credits are outside Tier 1 scope.",
                CITE_SCOPE,
            ),
            (
                "hi.nonrefundable_credits_claimed",
                QuestionKind::Bool,
                "Claiming Hawaii nonrefundable credits (Schedule CR Part II)",
                "Nonrefundable credits are outside Tier 1 scope.",
                CITE_SCOPE,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "hi", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Hawaii TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Hawaii2025)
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
        m.register_rules(&mut graph).expect("hi register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 12);
        assert_eq!(p.tax_brackets.mfj.len(), 12);
        assert_eq!(p.tax_brackets.hoh.len(), 12);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(4_400));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(6_424));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(8_800));
        assert_eq!(p.exemptions.personal, Money::from_dollars(1_144));
        assert_eq!(p.exemptions.disability, Money::from_dollars(7_000));
        assert_eq!(p.capital_gains.alt_rate, Rate::percent("7.25").unwrap());
        assert_eq!(
            p.exclusions.military_reserve_guard_max,
            Money::from_dollars(8_636)
        );

        let bad = PARAMS_TOML.replace("dependent_min", "dep_floor");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_schedule_monotonicity_and_boundaries() {
        let p = Params::load();
        for status in [
            FilingStatus::Single,
            FilingStatus::Mfj,
            FilingStatus::Mfs,
            FilingStatus::Hoh,
            FilingStatus::Qss,
        ] {
            let mut prev = Money::ZERO;
            for ti_dollars in (0..=150_000).step_by(25) {
                let tax = compute_hi_regular_tax(p, status, Money::from_dollars(ti_dollars));
                assert!(
                    tax >= prev,
                    "monotonicity violation for {status:?} at ${ti_dollars}: {prev} -> {tax}"
                );
                prev = tax;
            }
        }
        assert_eq!(
            compute_hi_regular_tax(p, FilingStatus::Single, Money::from_dollars(54_475)),
            Money::from_dollars(3_031)
        );
        assert_eq!(
            compute_hi_regular_tax(p, FilingStatus::Single, Money::from_dollars(45_475)),
            Money::from_dollars(2_357)
        );
        assert_eq!(
            compute_hi_regular_tax(p, FilingStatus::Single, Money::from_dollars(14_375)),
            Money::from_dollars(287)
        );
        assert_eq!(
            compute_hi_regular_tax(p, FilingStatus::Mfj, Money::from_dollars(106_629)),
            Money::from_dollars(5_886)
        );
        assert_eq!(
            compute_hi_regular_tax(p, FilingStatus::Mfj, Money::from_dollars(737_773)),
            Money::from_dollars(61_587)
        );
    }

    #[test]
    fn n172_disability_and_dependent_std_deduction_rules() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut iv);
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.dob",
            Value::Date("1980-01-01".parse().unwrap()),
        );
        g.set_value("us.spouse.dob", Value::Date("1958-01-01".parse().unwrap()));
        g.set_value("hi.taxpayer.is_disabled_n172", Value::Bool(true));
        g.recompute_all();
        assert_eq!(
            g.get_value("hi.n11.l25").as_money(),
            Some(Money::from_dollars(9_288))
        );

        g.set_value("hi.spouse.is_disabled_n172", Value::Bool(true));
        assert_eq!(
            g.get_value("hi.n11.l25").as_money(),
            Some(Money::from_dollars(14_000))
        );

        // Dependent standard deduction floor
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(200)));
        assert_eq!(
            g.get_value("hi.n11.l23").as_money(),
            Some(Money::from_dollars(500))
        );
        g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(2_500)));
        assert_eq!(
            g.get_value("hi.n11.l23").as_money(),
            Some(Money::from_dollars(2_500))
        );
        g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(10_000)));
        assert_eq!(
            g.get_value("hi.n11.l23").as_money(),
            Some(Money::from_dollars(4_400))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-high-earner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/hi/hi-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["hi.residency".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Hawaii2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("n11", &g), Some(true));
        assert_eq!(m.form_required("hi.n11", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        // Refund / zero due -> PO Box 3559
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("HI".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(5_000)));
        let cover_ref = m.export_cover(&g).expect("export cover");
        assert!(
            cover_ref.mailing_address.iter().any(|s| s.contains("3559")),
            "expected refund address: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        // Balance due -> PO Box 1530 + check instructions
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        let cover_due = m.export_cover(&g).expect("export cover");
        assert!(
            cover_due.mailing_address.iter().any(|s| s.contains("1530")),
            "expected balance due address: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Hawaii State Tax Collector"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
