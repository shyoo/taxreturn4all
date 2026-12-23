//! Hawaii tax year 2026 module (`hi` — Form N-11, Form N-15, and Schedule CR Part II Line 12).
//!
//! Implements Tier 2 full-year resident, part-year resident, and nonresident Hawaii individual
//! income tax (`StateTaxRegime::Progressive`) per `research/specs/2026/hi/resident.md`,
//! `research/specs/2026/hi/phase2.md`, and `crates/t4a-states-2026/params/hi.toml`:
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a` -> Form N-11 Line 7)
//! - Hawaii additions (`Line 8` state/federal wage difference, `Line 9` out-of-state muni interest)
//! - Hawaii subtractions (`Line 13` qualifying employer/government pensions, `Line 14` 100% Social
//!   Security / Tier 1 RRB benefits, `Line 15` up to `$9,030` military reserve / Hawaii National
//!   Guard pay under `EO 14368`, `Line 18` U.S. government obligations interest net of Form 8815)
//! - TY2026 statutory standard deduction (`$8,000` / `$12,000` / `$16,000`, dependent floor `$500`)
//! - Regular personal/spouse/dependent/age-65+ exemptions (`$1,144` each, `dob < 1962-01-02`)
//!   and Form N-172 certified disability exemptions (`$7,000` / `$8,144` / `$9,288` / `$14,000`)
//! - Act 46, SLH 2024 widened 12-bracket progressive tax schedule (`1.40%`–`11.00%`; `$50`-band Tax
//!   Table `< $100,000` and Tax Rate Schedules `>= $100,000`) and `7.25%` alternative maximum net
//!   capital gains rate (`Tax on Capital Gains Worksheet` / `Line 27a`)
//! - Form N-15 (`hi.n15.*`) part-year resident and nonresident calculation with `Line 37` 2-decimal
//!   (`0.00`–`1.00`, `ROUND_HALF_UP`) ratio prorating TY2026 standard deduction (`Line 40b`) and
//!   `$1,144` exemptions (`Line 42b`), plus Schedule X (`Lines 46–47`) nonresident bar (`Error`)
//! - Schedule CR Part II Line 12 (`hi.schcr.*`, `hi.ostc.ws.*`) Other State and Foreign Tax Credit
//!   for full-year and part-year residents (net of federal FTC, `7.25%` LTCG split, excluding local
//!   and no-tax jurisdictions and barred for nonresidents with `Error`)
//! - Hawaii W-2 / 1099 / W-2G withholding, estimated/prior-year/extension payments, voluntary
//!   contributions, overpayment/refund/balance due, and explicit `Unsupported` scope gates
//!   (`hi.scope`, incl. Act 35 SLH 2026 unmapped OBBBA items, `hi.nr.joint_mixed_residency`, and
//!   `hi.n15.nonresident_alien`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS,
    compute_apportionment_ratio, deserialize_percent_rate, eval_brackets, prorate_by_ratio,
    register_tier1_resident_interview, register_tier2_ostc_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Hawaii TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/hi.toml");

const CITE_N11: &str = "hidotax.ann2026_06.2026; hidotax.n11.2025 pp.1-4 baseline; hidotax.n11ins.2025 pp.2-23 baseline";
const CITE_N15: &str = "hidotax.ann2026_06.2026; hileg.hrs235_2_4.2026; hidotax.n15.2025 pp.1-4 baseline; hidotax.n15ins.2025 pp.5-34 baseline";
const CITE_SCHCR: &str = "hidotax.schcr.2025 pp.1,3 Line 12 baseline; hidotax.schcrins.2025 pp.1-4 baseline; hidotax.n11ins.2025 p.33 baseline; hidotax.n15ins.2025 p.41 baseline";
const CITE_SCHX: &str = "hidotax.schx.2025 baseline; hidotax.n15ins.2025 pp.28-29, 33-34 baseline";
const CITE_EXEMPTIONS: &str = "hileg.hrs235_54.2026; hidotax.n11.2025 p.1 Lines 6a-6e, p.3 Line 25 baseline; hidotax.n11ins.2025 pp.9, 20";
const CITE_EXCLUSIONS: &str = "hileg.hrs235_7.2026; hileg.hrs235_2_3.2026; treasury.eo14368.2026 Sch. 8; hidotax.ann2026_06.2026 pp.2-3";
const CITE_STD_DED: &str =
    "hileg.hrs235_2_4.2026 (a)(2)(F), (a)(3); hidotax.n11.2025 p.2 Line 23 baseline";
const CITE_TAX: &str = "hileg.hrs235_51.2026; hidotax.ann2026_06.2026 pp.1-2; hidotax.n11ins.2025 pp.21, 33, 36-48 baseline";
const CITE_PAYMENTS: &str =
    "hidotax.n11.2025 pp.3-4 Lines 37-49 baseline; hidotax.n11ins.2025 pp.21-23 baseline";
const CITE_SCOPE: &str = "hidotax.ann2026_06.2026 pp.2-3; hileg.hb2329.2026; hidotax.n11ins.2025 pp.5, 11-22 baseline; hidotax.n15ins.2025 pp.8-9, 27-34 baseline";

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

/// Verified TY2026 Hawaii tax parameters from `params/hi.toml`.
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

fn total_dependents(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn dependent_children_count(ctx: &EvalContext) -> i64 {
    let total_deps = total_dependents(ctx);
    if total_deps == 0 {
        return 0;
    }
    let has_l0_dep = !ctx.query("us.f1040.l0.dependent.*").is_empty();
    let mut children = 0i64;
    for i in 0..8usize {
        if has_l0_dep {
            let is_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
                || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"))
                || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.lived"));
            if !is_dep {
                continue;
            }
        } else if ctx.get_bool(&format!("us.person.{i}.child_for_care_or_hoh_only")) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("hi.residency").map(str::trim) {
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

fn effective_hi_wages(ctx: &EvalContext) -> Money {
    if !ctx.get("hi.n15.hi_wages").is_absent() {
        return ctx
            .get_money("hi.n15.hi_wages")
            .non_negative()
            .round_dollars();
    }
    let mut hi_wages = Money::ZERO;
    for (id, value) in ctx.query("us.w2.*.box15") {
        let Some(prefix) = id.strip_suffix(".box15") else {
            continue;
        };
        let is_hi = value
            .as_str()
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("HI"));
        if !is_hi {
            continue;
        }
        let box16_id = format!("{prefix}.box16");
        let w = if !ctx.get(&box16_id).is_absent() {
            ctx.get_money(&box16_id)
        } else {
            ctx.get_money(&format!("{prefix}.box1"))
        };
        hi_wages += w;
    }
    if hi_wages.is_zero()
        && Residency::from_ctx(ctx) == Residency::PartYear
        && !has_any_w2_state_code(ctx)
    {
        return ctx.get_money("us.f1040.l1z").non_negative().round_dollars();
    }
    hi_wages.non_negative().round_dollars()
}

fn effective_hi_capital_gain(ctx: &EvalContext) -> Money {
    if Residency::from_ctx(ctx) == Residency::FullYear {
        hawaii_net_capital_gain(ctx)
    } else {
        ctx.get_money("hi.n15.hi_capital_gain")
            .non_negative()
            .round_dollars()
    }
}

struct OstcEligibility {
    residency: Residency,
    is_local_tax: bool,
    no_tax_jurisdiction: bool,
    is_foreign_or_possession: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("hi.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let is_local_tax = ctx.get_bool("hi.ostc.is_local_tax");
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "HI"
        );
        let is_foreign_or_possession = ctx.get_bool("hi.ostc.is_foreign_or_possession")
            || matches!(
                other_upper.as_str(),
                "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
            );
        Self {
            residency,
            is_local_tax,
            no_tax_jurisdiction,
            is_foreign_or_possession,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident || self.is_local_tax || self.no_tax_jurisdiction
    }
}

/// Hawaii TY2026 [`StateModule`] (`Form N-11`, `Form N-15`, and `Schedule CR`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Hawaii2026;

impl StateModule for Hawaii2026 {
    fn state_code(&self) -> &str {
        "hi"
    }

    fn display_name(&self) -> &str {
        "Hawaii"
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
        Some("hi.n11")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "hi.n11",
                "Form N-11 — Hawaii Individual Income Tax Return (Resident)",
            ),
            StateFormMeta::new(
                "hi.n15",
                "Form N-15 — Hawaii Individual Income Tax Return (Nonresident and Part-Year Resident)",
            ),
            StateFormMeta::new("hi.schcr", "Schedule CR — Schedule of Tax Credits"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("hi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("hi.summary.refund_or_owed".to_string()),
            agi_line: Some("hi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form N-11 / N-15 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_pynr = matches!(
            graph.get_value("hi.residency").as_str().map(str::trim),
            Some("part_year_resident" | "nonresident")
        );
        let due_line = if is_pynr { "hi.n15.l65" } else { "hi.n11.l48" };
        let form_name = if is_pynr { "Form N-15" } else { "Form N-11" };
        let due = graph.get_value(due_line).as_money().unwrap_or(Money::ZERO);
        // Mailing addresses carried from hidotax.n11ins.2025 pp.6, 23-25 pending 2026 release.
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
            format!(
                "TY2026 paper {form_name} PDF export is disabled pending 2026 HI-DOTAX forms release."
            ),
            format!(
                "Assemble {form_name} (pp.1-4) and any required Hawaii schedules/statements behind {form_name} (federal Schedules C, E, F are not required)."
            ),
            format!(
                "Attach Copy 2 of Forms HW-2, W-2, and 1099-G showing Hawaii withholding to the front of {form_name}."
            ),
            format!(
                "Sign and date {form_name} page 4 in ink (both spouses must sign if filing jointly)."
            ),
        ];
        if due > Money::ZERO {
            attachments.push(format!(
                "Make check or money order payable to \"Hawaii State Tax Collector\" and attach to the front of {form_name}."
            ));
            attachments.push(format!(
                "Write your SSN and \"2026 {form_name}\" on the check or money order."
            ));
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
                "0 if claimable as dependent; else 1 + (1 if born before 1962-01-02)",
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
                "If MFJ and not claimable as dependent: 1 + (1 if born before 1962-01-02)",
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
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*",
                    "us.person.*.relationship",
                    "us.person.*.child_for_care_or_hoh_only",
                ],
                dependent_children_count,
            )?;

            int_node(
                g,
                "hi.n11.l6d",
                "Other dependents",
                "max(0, total_dependents - hi.n11.l6c)",
                CITE_EXEMPTIONS,
                &["us.dependents.total", "us.dependents.count", "hi.n11.l6c"],
                |ctx| {
                    let total = total_dependents(ctx);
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
                "us.f1040.l11b (fallback us.f1040.l11a)",
                CITE_N11,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| {
                    let val = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    val.round_dollars()
                },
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
                "min($9,030, hi.military_reserve_guard_pay)",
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
                "$8,000 Single/MFS, $12,000 HoH, $16,000 MFJ/QSS; dependent limited to min(std, max($500, earned))",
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
                "hi.schcr.l33",
                CITE_SCHCR,
                &["hi.schcr.l33"],
                |ctx| ctx.get_money("hi.schcr.l33"),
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
                "2026 estimated tax payments",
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
                "2025 overpayment applied to 2026 estimated tax",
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

            // Form N-15 Nonresident / Part-Year Resident (Lines 35-65)
            money_node(
                g,
                "hi.n15.l35_a",
                "Total AGI as if full-year Hawaii resident (Form N-15 Line 35 Col A)",
                "$0 if hi.n15.col_a_omitted, else hi.n11.l20",
                CITE_N15,
                &["hi.n15.col_a_omitted", "hi.n11.l20"],
                |ctx| {
                    if ctx.get_bool("hi.n15.col_a_omitted") {
                        Money::ZERO
                    } else {
                        ctx.get_money("hi.n11.l20")
                    }
                },
            )?;

            money_node(
                g,
                "hi.n15.l35_b",
                "Hawaii AGI (Form N-15 Line 35 Col B)",
                "FY: hi.n11.l20; PY/NR: round_dollars(effective_hi_wages + hi.n15.hi_other_income)",
                CITE_N15,
                &[
                    "hi.residency",
                    "hi.n11.l20",
                    "hi.n15.hi_wages",
                    "hi.n15.hi_other_income",
                    "us.w2.*.box1",
                    "us.w2.*.box15",
                    "us.w2.*.box16",
                    "us.f1040.l1z",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return ctx.get_money("hi.n11.l20");
                    }
                    let wages = effective_hi_wages(ctx);
                    let other = ctx.get_money("hi.n15.hi_other_income");
                    (wages + other).round_dollars()
                },
            )?;

            node(
                g,
                "hi.n15.l37",
                "Ratio of Hawaii AGI to Total AGI (Form N-15 Line 37)",
                "FY: 1.00; PY/NR: 0.00 if col_a_omitted or l35_b <= 0; 1.00 if l35_b > 0 && (l35_a <= 0 || l35_b >= l35_a); else round_2(l35_b / l35_a)",
                CITE_N15,
                &[
                    "hi.residency",
                    "hi.n15.col_a_omitted",
                    "hi.n15.l35_a",
                    "hi.n15.l35_b",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    if ctx.get_bool("hi.n15.col_a_omitted") {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l35_a = ctx.get_money("hi.n15.l35_a");
                    let l35_b = ctx.get_money("hi.n15.l35_b");
                    if l35_b <= Money::ZERO {
                        return Value::Rate(Rate::ZERO);
                    }
                    if l35_a <= Money::ZERO || l35_b >= l35_a {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(compute_apportionment_ratio(
                        l35_b,
                        l35_a,
                        ApportionmentRatioConfig {
                            decimal_places: 2,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "hi.n15.l40a",
                "Full Hawaii standard deduction (Form N-15 Line 40a)",
                "hi.n11.l23 ($8,000 Single/MFS, $12,000 HoH, $16,000 MFJ/QSS; dependent limit)",
                CITE_STD_DED,
                &["hi.n11.l23"],
                |ctx| ctx.get_money("hi.n11.l23"),
            )?;

            money_node(
                g,
                "hi.n15.l40b",
                "Prorated Hawaii standard deduction (Form N-15 Line 40b)",
                "round_dollars(hi.n15.l40a * hi.n15.l37)",
                CITE_N15,
                &["hi.n15.l40a", "hi.n15.l37"],
                |ctx| {
                    let ratio = ctx.get_rate("hi.n15.l37").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("hi.n15.l40a"), ratio, true)
                },
            )?;

            money_node(
                g,
                "hi.n15.l41",
                "Hawaii AGI minus deduction (Form N-15 Line 41)",
                "hi.n15.l35_b - hi.n15.l40b",
                CITE_N15,
                &["hi.n15.l35_b", "hi.n15.l40b"],
                |ctx| ctx.get_money("hi.n15.l35_b") - ctx.get_money("hi.n15.l40b"),
            )?;

            money_node(
                g,
                "hi.n15.l42a",
                "Full Hawaii exemptions (Form N-15 Line 42a)",
                "hi.n11.l25 ($1,144 per exemption or Form N-172 disability)",
                CITE_EXEMPTIONS,
                &["hi.n11.l25"],
                |ctx| ctx.get_money("hi.n11.l25"),
            )?;

            money_node(
                g,
                "hi.n15.l42b",
                "Prorated Hawaii exemptions (Form N-15 Line 42b)",
                "round_dollars(hi.n15.l42a * hi.n15.l37)",
                CITE_N15,
                &["hi.n15.l42a", "hi.n15.l37"],
                |ctx| {
                    let ratio = ctx.get_rate("hi.n15.l37").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("hi.n15.l42a"), ratio, true)
                },
            )?;

            money_node(
                g,
                "hi.n15.l43",
                "Hawaii taxable income (Form N-15 Line 43)",
                "max(0, hi.n15.l41 - hi.n15.l42b)",
                CITE_N15,
                &["hi.n15.l41", "hi.n15.l42b"],
                |ctx| (ctx.get_money("hi.n15.l41") - ctx.get_money("hi.n15.l42b")).non_negative(),
            )?;

            let n15_tax_deps = &[
                "us.filing_status",
                "hi.residency",
                "hi.n15.l43",
                "hi.n15.hi_capital_gain",
                "us.schd.l15",
                "us.schd.l16",
                "us.f1040.l7a",
            ];
            money_node(
                g,
                "hi.n15.l44a",
                "Form N-15 net capital gain taxed at 7.25% alternative rate",
                "Tax on Capital Gains Worksheet Line 14 using Form N-15 taxable income and HI LTCG",
                CITE_TAX,
                n15_tax_deps,
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("hi.n15.l43");
                    let net_cg = effective_hi_capital_gain(ctx);
                    compute_hi_tax_and_cg(p, status, ti, net_cg).0
                },
            )?;

            money_node(
                g,
                "hi.n15.l44",
                "Hawaii tax (Form N-15 Line 44)",
                "min(regular Tax Table / Rate Schedule tax, 7.25% Capital Gains Worksheet tax) on hi.n15.l43",
                CITE_TAX,
                n15_tax_deps,
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("hi.n15.l43");
                    let net_cg = effective_hi_capital_gain(ctx);
                    compute_hi_tax_and_cg(p, status, ti, net_cg).1
                },
            )?;

            money_node(
                g,
                "hi.n15.l46",
                "Credit for low-income household renters (Form N-15 Line 46 / Sch. X Part I)",
                "$0 in Tier 2 (Error if nonresident claims Schedule X Line 46; Unsupported for FY/PY)",
                CITE_SCHX,
                &["hi.residency", "hi.schx.renters_claimed"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        && ctx.get_bool("hi.schx.renters_claimed")
                    {
                        ctx.emit_error(
                            "Hawaii Form N-15 Line 46 (Schedule X Part I Low-Income Household Renters Credit) cannot be claimed by nonresidents",
                            vec![
                                "hi.schx.renters_claimed".to_string(),
                                "hi.residency".to_string(),
                            ],
                            Some(CITE_SCHX.to_string()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "hi.n15.l47",
                "Credit for child and dependent care expenses (Form N-15 Line 47 / Sch. X Part II)",
                "$0 in Tier 2 (Error if nonresident claims Schedule X Line 47; Unsupported for FY/PY)",
                CITE_SCHX,
                &["hi.residency", "hi.schx.care_claimed"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        && ctx.get_bool("hi.schx.care_claimed")
                    {
                        ctx.emit_error(
                            "Hawaii Form N-15 Line 47 (Schedule X Part II Child and Dependent Care Expenses Credit) cannot be claimed by nonresidents",
                            vec![
                                "hi.schx.care_claimed".to_string(),
                                "hi.residency".to_string(),
                            ],
                            Some(CITE_SCHX.to_string()),
                        );
                    }
                    Money::ZERO
                },
            )?;

            money_node(
                g,
                "hi.n15.l50",
                "Total refundable credits (Form N-15 Line 50)",
                "hi.n15.l46 + hi.n15.l47 ($0 in Tier 2; Unsupported if hi.refundable_credits_claimed)",
                CITE_N15,
                &["hi.n15.l46", "hi.n15.l47"],
                |ctx| ctx.get_money("hi.n15.l46") + ctx.get_money("hi.n15.l47"),
            )?;

            money_node(
                g,
                "hi.n15.l51",
                "Adjusted tax liability (Form N-15 Line 51)",
                "hi.n15.l44 - hi.n15.l50",
                CITE_N15,
                &["hi.n15.l44", "hi.n15.l50"],
                |ctx| ctx.get_money("hi.n15.l44") - ctx.get_money("hi.n15.l50"),
            )?;

            money_node(
                g,
                "hi.n15.l52",
                "Total nonrefundable tax credits (Form N-15 Line 52 / Schedule CR Part II)",
                "hi.schcr.l33",
                CITE_SCHCR,
                &["hi.schcr.l33"],
                |ctx| ctx.get_money("hi.schcr.l33"),
            )?;

            money_node(
                g,
                "hi.n15.l53",
                "Balance (Form N-15 Line 53)",
                "hi.n15.l51 - hi.n15.l52",
                CITE_N15,
                &["hi.n15.l51", "hi.n15.l52"],
                |ctx| ctx.get_money("hi.n15.l51") - ctx.get_money("hi.n15.l52"),
            )?;

            money_node(
                g,
                "hi.n15.l54",
                "Hawaii income tax withheld (Form N-15 Line 54)",
                "sum_state_w2_withholding(\"HI\") + sum_state_1099_withholding(\"HI\")",
                CITE_N15,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "HI") + sum_state_1099_withholding(ctx, "HI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n15.l55",
                "2026 estimated tax payments (Form N-15 Line 55)",
                "hi.estimated_payments",
                CITE_N15,
                &["hi.estimated_payments"],
                |ctx| {
                    ctx.get_money("hi.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n15.l56",
                "2025 overpayment applied to 2026 estimated tax (Form N-15 Line 56)",
                "hi.prior_year_overpayment_applied",
                CITE_N15,
                &["hi.prior_year_overpayment_applied"],
                |ctx| {
                    ctx.get_money("hi.prior_year_overpayment_applied")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n15.l57",
                "Amount paid with extension (Form N-15 Line 57)",
                "hi.extension_payments",
                CITE_N15,
                &["hi.extension_payments"],
                |ctx| {
                    ctx.get_money("hi.extension_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.n15.l58",
                "Total payments (Form N-15 Line 58)",
                "hi.n15.l54 + hi.n15.l55 + hi.n15.l56 + hi.n15.l57",
                CITE_N15,
                &["hi.n15.l54", "hi.n15.l55", "hi.n15.l56", "hi.n15.l57"],
                |ctx| {
                    ctx.get_money("hi.n15.l54")
                        + ctx.get_money("hi.n15.l55")
                        + ctx.get_money("hi.n15.l56")
                        + ctx.get_money("hi.n15.l57")
                },
            )?;

            money_node(
                g,
                "hi.n15.l59",
                "Amount overpaid (Form N-15 Line 59)",
                "max(0, hi.n15.l58 - hi.n15.l53)",
                CITE_N15,
                &["hi.n15.l58", "hi.n15.l53"],
                |ctx| (ctx.get_money("hi.n15.l58") - ctx.get_money("hi.n15.l53")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n15.l61",
                "Voluntary contributions total (Form N-15 Line 61)",
                "hi.n11.l44 (sum of hi.donations.* checkoffs)",
                CITE_N15,
                &["hi.n11.l44"],
                |ctx| ctx.get_money("hi.n11.l44"),
            )?;

            money_node(
                g,
                "hi.n15.l62",
                "Overpayment after voluntary contributions (Form N-15 Line 62)",
                "max(0, hi.n15.l59 - hi.n15.l61)",
                CITE_N15,
                &["hi.n15.l59", "hi.n15.l61"],
                |ctx| (ctx.get_money("hi.n15.l59") - ctx.get_money("hi.n15.l61")).non_negative(),
            )?;

            money_node(
                g,
                "hi.n15.l63",
                "Overpayment applied to 2027 estimated tax (Form N-15 Line 63)",
                "min(hi.n15.l62, max(0, hi.refund.apply_to_estimated_tax))",
                CITE_N15,
                &["hi.n15.l62", "hi.refund.apply_to_estimated_tax"],
                |ctx| {
                    ctx.get_money("hi.n15.l62").min(
                        ctx.get_money("hi.refund.apply_to_estimated_tax")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            )?;

            money_node(
                g,
                "hi.n15.l64a",
                "Refund (Form N-15 Line 64a)",
                "max(0, hi.n15.l59 - hi.n15.l61 - hi.n15.l63) (issued if >= $1)",
                CITE_N15,
                &["hi.n15.l59", "hi.n15.l61", "hi.n15.l63"],
                |ctx| {
                    let net = (ctx.get_money("hi.n15.l59")
                        - ctx.get_money("hi.n15.l61")
                        - ctx.get_money("hi.n15.l63"))
                    .non_negative();
                    if net >= Money::from_dollars(1) {
                        net
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "hi.n15.l65",
                "Amount you owe (Form N-15 Line 65)",
                "max(0, hi.n15.l53 - hi.n15.l58)",
                CITE_N15,
                &["hi.n15.l53", "hi.n15.l58"],
                |ctx| (ctx.get_money("hi.n15.l53") - ctx.get_money("hi.n15.l58")).non_negative(),
            )?;

            // Other State and Foreign Tax Credit Worksheet & Schedule CR Part II Line 12
            money_node(
                g,
                "hi.ostc.ws.l1",
                "Hawaii taxable income (OSTC Worksheet Line 1)",
                "FY: hi.n11.l26; PY: hi.n15.l43; NR: $0",
                CITE_SCHCR,
                &["hi.residency", "hi.n11.l26", "hi.n15.l43"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("hi.n11.l26"),
                    Residency::PartYear => ctx.get_money("hi.n15.l43"),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l2",
                "Hawaii net long-term capital gain taxed at 7.25% (OSTC Worksheet Line 2)",
                "FY: hi.n11.l27a; PY: hi.n15.l44a; NR: $0",
                CITE_SCHCR,
                &["hi.residency", "hi.n11.l27a", "hi.n15.l44a"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("hi.n11.l27a"),
                    Residency::PartYear => ctx.get_money("hi.n15.l44a"),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l3",
                "Out-of-state taxable income taxed by both jurisdictions (OSTC Worksheet Line 3)",
                "min(max(0, hi.ostc.qualifying_income), hi.ostc.ws.l1) ($0 if unclaimed or ineligible)",
                CITE_SCHCR,
                &[
                    "hi.residency",
                    "hi.other_state_credit_claimed",
                    "hi.ostc.other_state",
                    "hi.ostc.is_local_tax",
                    "hi.ostc.is_foreign_or_possession",
                    "hi.ostc.qualifying_income",
                    "hi.ostc.ws.l1",
                ],
                |ctx| {
                    if !ctx.get_bool("hi.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("hi.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("hi.ostc.ws.l1"))
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l4",
                "Out-of-state 7.25% LTCG included in Line 3 (OSTC Worksheet Line 4)",
                "min(max(0, hi.ostc.qualifying_ltcg), hi.ostc.ws.l2, hi.ostc.ws.l3)",
                CITE_SCHCR,
                &["hi.ostc.qualifying_ltcg", "hi.ostc.ws.l2", "hi.ostc.ws.l3"],
                |ctx| {
                    ctx.get_money("hi.ostc.qualifying_ltcg")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("hi.ostc.ws.l2"))
                        .min(ctx.get_money("hi.ostc.ws.l3"))
                },
            )?;

            let ostc_tax_deps = &[
                "hi.residency",
                "hi.other_state_credit_claimed",
                "hi.ostc.other_state",
                "hi.ostc.is_local_tax",
                "hi.ostc.is_foreign_or_possession",
                "hi.ostc.tax_paid",
            ];
            money_node(
                g,
                "hi.ostc.ws.l5",
                "Net income tax paid to another U.S. state or D.C. (OSTC Worksheet Line 5)",
                "max(0, hi.ostc.tax_paid) if eligible U.S. state/D.C., else $0",
                CITE_SCHCR,
                ostc_tax_deps,
                |ctx| {
                    if !ctx.get_bool("hi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.is_blocked() || elig.is_foreign_or_possession {
                        return Money::ZERO;
                    }
                    ctx.get_money("hi.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l6",
                "Gross income tax paid to foreign country or U.S. possession (OSTC Worksheet Line 6)",
                "max(0, hi.ostc.tax_paid) if eligible foreign/U.S. possession, else $0",
                CITE_SCHCR,
                ostc_tax_deps,
                |ctx| {
                    if !ctx.get_bool("hi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.is_blocked() || !elig.is_foreign_or_possession {
                        return Money::ZERO;
                    }
                    ctx.get_money("hi.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l7",
                "Federal Foreign Tax Credit allowed this year (OSTC Worksheet Line 7)",
                "max(0, hi.ostc.federal_ftc_allowed) if eligible foreign/U.S. possession, else $0",
                CITE_SCHCR,
                &[
                    "hi.residency",
                    "hi.other_state_credit_claimed",
                    "hi.ostc.other_state",
                    "hi.ostc.is_local_tax",
                    "hi.ostc.is_foreign_or_possession",
                    "hi.ostc.federal_ftc_allowed",
                ],
                |ctx| {
                    if !ctx.get_bool("hi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.is_blocked() || !elig.is_foreign_or_possession {
                        return Money::ZERO;
                    }
                    ctx.get_money("hi.ostc.federal_ftc_allowed")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l8",
                "Net foreign or U.S. possession tax eligible for credit (OSTC Worksheet Line 8)",
                "max(0, hi.ostc.ws.l6 - hi.ostc.ws.l7)",
                CITE_SCHCR,
                &["hi.ostc.ws.l6", "hi.ostc.ws.l7"],
                |ctx| (ctx.get_money("hi.ostc.ws.l6") - ctx.get_money("hi.ostc.ws.l7")).non_negative(),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l9",
                "Total eligible other-state / foreign income tax (OSTC Worksheet Line 9)",
                "hi.ostc.ws.l5 + hi.ostc.ws.l8",
                CITE_SCHCR,
                &["hi.ostc.ws.l5", "hi.ostc.ws.l8"],
                |ctx| ctx.get_money("hi.ostc.ws.l5") + ctx.get_money("hi.ostc.ws.l8"),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l10",
                "Hawaii-source taxable income (OSTC Worksheet Line 10)",
                "max(0, hi.ostc.ws.l1 - hi.ostc.ws.l3)",
                CITE_SCHCR,
                &["hi.ostc.ws.l1", "hi.ostc.ws.l3"],
                |ctx| (ctx.get_money("hi.ostc.ws.l1") - ctx.get_money("hi.ostc.ws.l3")).non_negative(),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l11",
                "Hawaii-source LTCG taxed at 7.25% (OSTC Worksheet Line 11)",
                "max(0, hi.ostc.ws.l2 - hi.ostc.ws.l4)",
                CITE_SCHCR,
                &["hi.ostc.ws.l2", "hi.ostc.ws.l4"],
                |ctx| (ctx.get_money("hi.ostc.ws.l2") - ctx.get_money("hi.ostc.ws.l4")).non_negative(),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l12",
                "Hawaii-source ordinary taxable income (OSTC Worksheet Line 12)",
                "max(0, hi.ostc.ws.l10 - hi.ostc.ws.l11)",
                CITE_SCHCR,
                &["hi.ostc.ws.l10", "hi.ostc.ws.l11"],
                |ctx| (ctx.get_money("hi.ostc.ws.l10") - ctx.get_money("hi.ostc.ws.l11")).non_negative(),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l13",
                "Hawaii tax before credits (OSTC Worksheet Line 13)",
                "FY: hi.n11.l27; PY: hi.n15.l44; NR: $0",
                CITE_SCHCR,
                &["hi.residency", "hi.n11.l27", "hi.n15.l44"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("hi.n11.l27"),
                    Residency::PartYear => ctx.get_money("hi.n15.l44"),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l14",
                "Hawaii regular tax on Hawaii-source ordinary taxable income (OSTC Worksheet Line 14)",
                "compute_hi_regular_tax(status, hi.ostc.ws.l12)",
                CITE_SCHCR,
                &["us.filing_status", "hi.ostc.ws.l12"],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    compute_hi_regular_tax(p, status, ctx.get_money("hi.ostc.ws.l12"))
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l15",
                "Hawaii 7.25% tax on Hawaii-source LTCG (OSTC Worksheet Line 15)",
                "round_dollars(hi.ostc.ws.l11 * 7.25%)",
                CITE_SCHCR,
                &["hi.ostc.ws.l11"],
                move |ctx| {
                    ctx.get_money("hi.ostc.ws.l11")
                        .mul_rate_dollars(p.capital_gains.alt_rate)
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l16",
                "Hawaii tax on Hawaii-source income (OSTC Worksheet Line 16)",
                "hi.ostc.ws.l14 + hi.ostc.ws.l15",
                CITE_SCHCR,
                &["hi.ostc.ws.l14", "hi.ostc.ws.l15"],
                |ctx| ctx.get_money("hi.ostc.ws.l14") + ctx.get_money("hi.ostc.ws.l15"),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l17",
                "Hawaii incremental tax savings on out-of-state income (OSTC Worksheet Line 17)",
                "max(0, hi.ostc.ws.l13 - hi.ostc.ws.l16)",
                CITE_SCHCR,
                &["hi.ostc.ws.l13", "hi.ostc.ws.l16"],
                |ctx| (ctx.get_money("hi.ostc.ws.l13") - ctx.get_money("hi.ostc.ws.l16")).non_negative(),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l18",
                "Smaller of eligible tax paid and Hawaii incremental tax (OSTC Worksheet Line 18)",
                "min(hi.ostc.ws.l9, hi.ostc.ws.l17)",
                CITE_SCHCR,
                &["hi.ostc.ws.l9", "hi.ostc.ws.l17"],
                |ctx| ctx.get_money("hi.ostc.ws.l9").min(ctx.get_money("hi.ostc.ws.l17")),
            )?;

            money_node(
                g,
                "hi.ostc.ws.l19",
                "Adjusted Hawaii tax liability limit (OSTC Worksheet Line 19)",
                "FY: max(0, hi.n11.l34); PY: max(0, hi.n15.l51); NR: $0",
                CITE_SCHCR,
                &["hi.residency", "hi.n11.l34", "hi.n15.l51"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("hi.n11.l34").non_negative(),
                    Residency::PartYear => ctx.get_money("hi.n15.l51").non_negative(),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "hi.ostc.ws.l20",
                "Allowable Other State and Foreign Tax Credit (OSTC Worksheet Line 20)",
                "min(hi.ostc.ws.l18, hi.ostc.ws.l19) ($0 with Error if nonresident, local tax, or no-tax state)",
                CITE_SCHCR,
                &[
                    "hi.residency",
                    "hi.other_state_credit_claimed",
                    "hi.ostc.other_state",
                    "hi.ostc.is_local_tax",
                    "hi.ostc.is_foreign_or_possession",
                    "hi.ostc.ws.l18",
                    "hi.ostc.ws.l19",
                ],
                |ctx| {
                    if !ctx.get_bool("hi.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency == Residency::Nonresident {
                        ctx.emit_error(
                            "Hawaii Schedule CR Line 12 credit for income taxes paid to another state or country cannot be claimed by nonresidents",
                            vec![
                                "hi.other_state_credit_claimed".to_string(),
                                "hi.residency".to_string(),
                            ],
                            Some(CITE_SCHCR.to_string()),
                        );
                    }
                    if elig.is_local_tax {
                        ctx.emit_error(
                            "Hawaii Schedule CR Line 12 does not allow a credit for city or local income taxes",
                            vec![
                                "hi.ostc.is_local_tax".to_string(),
                                "hi.other_state_credit_claimed".to_string(),
                            ],
                            Some(CITE_SCHCR.to_string()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Hawaii Schedule CR Line 12 does not allow a credit for {} because it does not impose a qualifying individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "hi.ostc.other_state".to_string(),
                                "hi.other_state_credit_claimed".to_string(),
                            ],
                            Some(CITE_SCHCR.to_string()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("hi.ostc.ws.l18")
                        .min(ctx.get_money("hi.ostc.ws.l19"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "hi.schcr.l12",
                "Credit for income taxes paid to another state or country (Schedule CR Part II Line 12)",
                "hi.ostc.ws.l20",
                CITE_SCHCR,
                &["hi.ostc.ws.l20"],
                |ctx| ctx.get_money("hi.ostc.ws.l20"),
            )?;

            money_node(
                g,
                "hi.schcr.l33",
                "Total nonrefundable tax credits (Schedule CR Part II Line 33)",
                "hi.schcr.l12",
                CITE_SCHCR,
                &["hi.schcr.l12"],
                |ctx| ctx.get_money("hi.schcr.l12"),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "hi.summary.agi",
                "Hawaii AGI",
                "FY: hi.n11.l20; PY/NR: hi.n15.l35_b",
                CITE_N11,
                &["hi.residency", "hi.n11.l20", "hi.n15.l35_b"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("hi.n15.l35_b")
                    } else {
                        ctx.get_money("hi.n11.l20")
                    }
                },
            )?;

            money_node(
                g,
                "hi.summary.taxable_income",
                "Hawaii taxable income",
                "FY: hi.n11.l26; PY/NR: hi.n15.l43",
                CITE_N11,
                &["hi.residency", "hi.n11.l26", "hi.n15.l43"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("hi.n15.l43")
                    } else {
                        ctx.get_money("hi.n11.l26")
                    }
                },
            )?;

            money_node(
                g,
                "hi.summary.total_tax",
                "Hawaii total tax after nonrefundable credits",
                "FY: max(0, hi.n11.l36); PY/NR: max(0, hi.n15.l53)",
                CITE_N11,
                &["hi.residency", "hi.n11.l36", "hi.n15.l53"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("hi.n15.l53").non_negative()
                    } else {
                        ctx.get_money("hi.n11.l36").non_negative()
                    }
                },
            )?;

            money_node(
                g,
                "hi.summary.refund_or_owed",
                "Hawaii refund (+) or amount owed (-)",
                "FY: hi.n11.l41 - hi.n11.l36; PY/NR: hi.n15.l58 - hi.n15.l53",
                CITE_PAYMENTS,
                &[
                    "hi.residency",
                    "hi.n11.l41",
                    "hi.n11.l36",
                    "hi.n15.l58",
                    "hi.n15.l53",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("hi.n15.l58") - ctx.get_money("hi.n15.l53")
                    } else {
                        ctx.get_money("hi.n11.l41") - ctx.get_money("hi.n11.l36")
                    }
                },
            )?;

            // Scope gate
            node(
                g,
                "hi.scope",
                "Hawaii Tier 2 scope gate",
                "Validates residency (N-11 vs N-15), mixed spousal residency, nonresident alien status, itemized deductions, NOL, out-of-scope additions/subtractions/credits, Act 35 items, and hi.unsupported.*",
                CITE_SCOPE,
                &[
                    "hi.residency",
                    "hi.nr.joint_mixed_residency",
                    "hi.n15.nonresident_alien",
                    "hi.schx.renters_claimed",
                    "hi.schx.care_claimed",
                    "us.filing_status",
                    "us.spouse.itemizes_separate",
                    "hi.itemized_deductions",
                    "hi.n11.itemizes",
                    "hi.n11.l20",
                    "hi.n15.l35_b",
                    "hi.other_additions",
                    "hi.iha_deduction",
                    "hi.exceptional_trees_deduction",
                    "hi.other_subtractions",
                    "hi.refundable_credits_claimed",
                    "hi.nonrefundable_credits_claimed",
                    "us.sch1a.l13",
                    "us.f1040.charity_non_itemizer",
                    "us.f1040.irc139k_scholarship",
                    "hi.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;
                    let res = Residency::from_ctx(ctx);

                    if let Some(raw_res) = ctx.get_str("hi.residency")
                        && !raw_res.trim().is_empty()
                        && !matches!(
                            raw_res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            format!("Unrecognized Hawaii residency status {raw_res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["hi.residency".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.nr.joint_mixed_residency") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii Form N-15 joint return with mixed spousal residency requiring dual sourcing is outside Tier 2 scope",
                            vec!["hi.nr.joint_mixed_residency".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.n15.nonresident_alien") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Nonresident alien or dual-status alien Form N-15 returns (required to itemize deductions) are outside Tier 2 scope",
                            vec!["hi.n15.nonresident_alien".to_string()],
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
                            "Hawaii itemized deductions (Form N-11 Lines 21a-22 / Form N-15 Lines 38-39) are outside Tier 2 scope",
                            vec!["hi.n11.l22".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.n11.l20") < Money::ZERO
                        || (res.is_py_or_nr() && ctx.get_money("hi.n15.l35_b") < Money::ZERO)
                    {
                        in_scope = false;
                        let line_id = if res.is_py_or_nr() {
                            "hi.n15.l35_b"
                        } else {
                            "hi.n11.l20"
                        };
                        ctx.emit_unsupported(
                            "Negative Hawaii AGI / net operating loss carryback or carryover is outside Tier 2 scope",
                            vec![line_id.to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.other_additions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii Form N-11 Line 10 other additions worksheet items are outside Tier 2 scope",
                            vec!["hi.n11.l10".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.iha_deduction") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Individual Housing Account deduction (Form N-11 Line 16) is outside Tier 2 scope",
                            vec!["hi.n11.l16".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.exceptional_trees_deduction") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Exceptional trees deduction (Form N-11 Line 17) is outside Tier 2 scope",
                            vec!["hi.n11.l17".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("hi.other_subtractions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Hawaii Form N-11 Line 18 other subtractions worksheet items are outside Tier 2 scope",
                            vec!["hi.n11.l18".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.refundable_credits_claimed")
                        || (res != Residency::Nonresident
                            && (ctx.get_bool("hi.schx.renters_claimed")
                                || ctx.get_bool("hi.schx.care_claimed")))
                    {
                        in_scope = false;
                        let line_id = if res.is_py_or_nr() {
                            "hi.n15.l50"
                        } else {
                            "hi.n11.l33"
                        };
                        ctx.emit_unsupported(
                            "Hawaii refundable credits (Form N-311, Schedule X, Schedule CR Part I, Hawaii EITC) are outside Tier 2 scope",
                            vec![line_id.to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("hi.nonrefundable_credits_claimed") {
                        in_scope = false;
                        let line_id = if res.is_py_or_nr() {
                            "hi.n15.l52"
                        } else {
                            "hi.n11.l35"
                        };
                        ctx.emit_unsupported(
                            "Hawaii nonrefundable credits other than Schedule CR Line 12 OSTC are outside Tier 2 scope",
                            vec![line_id.to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("us.sch1a.l13") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Act 35 SLH 2026 IRC § 224 qualified tips deduction pending 2026 Form N-11 line placement",
                            vec!["hi.n11.l18".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.charity_non_itemizer") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Act 35 SLH 2026 IRC § 170(p) non-itemizer charitable deduction pending 2026 Form N-11 line placement",
                            vec!["hi.n11.l18".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.irc139k_scholarship") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Act 35 SLH 2026 IRC § 139K scholarship exclusion decoupling addback pending 2026 Form N-11 line placement",
                            vec!["hi.n11.l10".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("hi.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Hawaii Tier 2 scope"),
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
        register_tier2_ostc_interview(registry, "hi", "Hawaii", CITE_SCHCR);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("hi.residency").as_str().map(str::trim),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_nr(g: &Graph) -> bool {
            g.get_value("hi.residency").as_str().map(str::trim) == Some("nonresident")
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("hi.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "hi.n15.hi_wages",
                QuestionKind::Money,
                "hi",
                "Hawaii-sourced wages (Form N-15 Line 7 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Hawaii-sourced W-2 wages; defaults to HI W-2 wages (or total wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.n15.hi_other_income",
                QuestionKind::Money,
                "hi",
                "Hawaii-sourced non-wage income net of HI adjustments (Form N-15 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed override for Hawaii-sourced non-wage income net of Hawaii-sourced adjustments (Form N-15 Lines 8-19 Col B minus Lines 21-34 Col B).")
            .with_condition(is_pynr)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.n15.hi_capital_gain",
                QuestionKind::Money,
                "hi",
                "Hawaii-sourced net long-term capital gain for 7.25% alternative tax (Form N-15)",
            )
            .with_topic("state_nonresident")
            .with_help("Hawaii-sourced net long-term capital gain eligible for Hawaii's 7.25% alternative capital gains tax rate on Form N-15 Line 44.")
            .with_condition(is_pynr)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.n15.col_a_omitted",
                QuestionKind::Bool,
                "hi",
                "Nonresident electing to omit worldwide income (Form N-15 Col A)",
            )
            .with_topic("state_nonresident")
            .with_help("Forces Form N-15 Line 37 ratio to 0.00, disallowing prorated standard deduction and exemptions.")
            .with_condition(is_nr)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.n15.nonresident_alien",
                QuestionKind::Bool,
                "hi",
                "Nonresident alien or dual-status alien filer (Form N-15)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresident/dual-status aliens cannot claim the Hawaii standard deduction and must itemize (outside Tier 2 scope).")
            .with_condition(is_pynr)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "hi",
                "Filing jointly with mixed spousal Hawaii residency needing dual sourcing",
            )
            .with_topic("state_nonresident")
            .with_help("Check if spouses have differing Hawaii residency statuses requiring separate/dual Column B sourcing beyond uniform input.")
            .with_condition(is_pynr_mfj)
            .with_citation(CITE_N15),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.schx.renters_claimed",
                QuestionKind::Bool,
                "hi",
                "Claiming Schedule X Part I Low-Income Household Renters Credit (Line 46)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresidents are barred from claiming Schedule X Part I renters credit (Error); part-year claims remain outside Tier 2 scope.")
            .with_condition(is_pynr)
            .with_citation(CITE_SCHX),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.schx.care_claimed",
                QuestionKind::Bool,
                "hi",
                "Claiming Schedule X Part II Child and Dependent Care Expenses Credit (Line 47)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresidents are barred from claiming Schedule X Part II dependent care credit (Error); part-year claims remain outside Tier 2 scope.")
            .with_condition(is_pynr)
            .with_citation(CITE_SCHX),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.ostc.qualifying_ltcg",
                QuestionKind::Money,
                "hi",
                "Out-of-state long-term capital gain included in qualifying income (OSTC Worksheet Line 4)",
            )
            .with_topic("state_credits")
            .with_help("Long-term capital gains from sources outside Hawaii included in hi.ostc.qualifying_income for the 7.25% LTCG split.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHCR),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.ostc.is_foreign_or_possession",
                QuestionKind::Bool,
                "hi",
                "Other-state tax was paid to a foreign country or U.S. possession",
            )
            .with_topic("state_credits")
            .with_help("Check if tax was paid to a foreign country or U.S. territory/possession (OSTC Worksheet Line 6, reduced by federal FTC on Line 7).")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHCR),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.ostc.federal_ftc_allowed",
                QuestionKind::Money,
                "hi",
                "Federal Foreign Tax Credit allowed this year (OSTC Worksheet Line 7)",
            )
            .with_topic("state_credits")
            .with_help("Federal Foreign Tax Credit allowed for the current tax year (excluding carryovers), subtracted from foreign/possession tax paid.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHCR),
        );

        registry.register_question(
            QuestionDef::new(
                "hi.ostc.is_local_tax",
                QuestionKind::Bool,
                "hi",
                "Tax was paid to a city or local government",
            )
            .with_topic("state_credits")
            .with_help("Hawaii Schedule CR Line 12 does not allow a credit for city or local income taxes.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_SCHCR),
        );

        for (fact, kind, label, help, cite) in [
            (
                "hi.prior_year_overpayment_applied",
                QuestionKind::Money,
                "2025 Hawaii overpayment applied to 2026 estimated tax",
                "Amount from your 2025 Form N-11 applied toward 2026 estimated tax (Form N-11 Line 39 / Form N-15 Line 56).",
                CITE_PAYMENTS,
            ),
            (
                "hi.extension_payments",
                QuestionKind::Money,
                "Amount paid with Hawaii Form N-200V extension",
                "Payments submitted with Form N-200V for a 2026 filing extension (Form N-11 Line 40 / Form N-15 Line 57).",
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
                "Duty pay for reserve components or Hawaii National Guard, excluded up to $9,030 on Form N-11 Line 15.",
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
                "Hawaii overpayment applied to 2027 estimated tax",
                "Portion of your 2026 Hawaii overpayment to credit forward to 2027 estimated tax (Form N-11 Line 46 / Form N-15 Line 63).",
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
                "Electing to itemize deductions on Hawaii Form N-11 / N-15",
                "Hawaii itemized deductions (Lines 21a-22 / Lines 38-39) are outside Tier 2 scope.",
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
                "Refundable credits are outside Tier 2 scope.",
                CITE_SCOPE,
            ),
            (
                "hi.nonrefundable_credits_claimed",
                QuestionKind::Bool,
                "Claiming other Hawaii nonrefundable credits (Schedule CR Part II other than Line 12 OSTC)",
                "Nonrefundable credits other than Schedule CR Part II Line 12 OSTC are outside Tier 2 scope.",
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

/// Builds the Hawaii TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Hawaii2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("hi", module().as_ref());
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
        assert_eq!(p.standard_deduction.single, Money::from_dollars(8_000));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(12_000));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(16_000));
        assert_eq!(p.exemptions.personal, Money::from_dollars(1_144));
        assert_eq!(p.exemptions.disability, Money::from_dollars(7_000));
        assert_eq!(p.capital_gains.alt_rate, Rate::percent("7.25").unwrap());
        assert_eq!(
            p.exclusions.military_reserve_guard_max,
            Money::from_dollars(9_030)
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
        let (mut g, _) = crate::cached_fed_state_graph("hi", module().as_ref());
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
            Some(Money::from_dollars(8_000))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/hi/hi-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/hi/hi-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_military_guard_9030() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/hi/hi-military-guard-9030.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/hi/hi-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_act35_tips_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/hi/hi-act35-tips-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["hi.n11.l18".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Hawaii2026;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("n11", &g), Some(false));
        assert_eq!(m.form_required("hi.n11", &g), Some(false));
        assert_eq!(m.form_required("other", &g), Some(false));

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

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_hi_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for id in ["hi.n11", "hi.n15", "hi.schcr"] {
            assert!(
                form_ids.contains(&id.to_string()),
                "missing form {id} in {form_ids:?}"
            );
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "hi.residency",
            "hi.n15.hi_wages",
            "hi.n15.hi_other_income",
            "hi.n15.hi_capital_gain",
            "hi.n15.col_a_omitted",
            "hi.n15.nonresident_alien",
            "hi.nr.joint_mixed_residency",
            "hi.schx.renters_claimed",
            "hi.schx.care_claimed",
            "hi.other_state_credit_claimed",
            "hi.ostc.other_state",
            "hi.ostc.qualifying_income",
            "hi.ostc.qualifying_ltcg",
            "hi.ostc.tax_paid",
            "hi.ostc.is_foreign_or_possession",
            "hi.ostc.federal_ftc_allowed",
            "hi.ostc.is_local_tax",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_hi_graph();
        g.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("hi.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("hi"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"hi.n15.hi_wages"));
        assert!(!fy_facts.contains(&"hi.n15.hi_other_income"));
        assert!(!fy_facts.contains(&"hi.n15.col_a_omitted"));
        assert!(!fy_facts.contains(&"hi.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"hi.ostc.is_local_tax"));

        g.set_value("hi.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("hi"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        for expected in [
            "hi.n15.hi_wages",
            "hi.n15.hi_other_income",
            "hi.n15.hi_capital_gain",
            "hi.n15.col_a_omitted",
            "hi.n15.nonresident_alien",
            "hi.nr.joint_mixed_residency",
            "hi.schx.renters_claimed",
            "hi.schx.care_claimed",
        ] {
            assert!(
                nr_facts.contains(&expected),
                "missing NR question {expected}"
            );
        }
        for q in nr_page.questions.iter().filter(|q| {
            q.fact.starts_with("hi.n15.")
                || q.fact.starts_with("hi.nr.")
                || q.fact.starts_with("hi.schx.")
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("hi.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("hi"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        for expected in [
            "hi.ostc.other_state",
            "hi.ostc.qualifying_income",
            "hi.ostc.qualifying_ltcg",
            "hi.ostc.tax_paid",
            "hi.ostc.is_foreign_or_possession",
            "hi.ostc.federal_ftc_allowed",
            "hi.ostc.is_local_tax",
        ] {
            assert!(
                ostc_facts.contains(&expected),
                "missing OSTC question {expected}"
            );
        }
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("hi.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_exact_rates_and_boundaries() {
        // Worked Example 1: Nonresident zero HI source
        let mut g1 = setup_hi_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("hi.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g1.get_value("hi.n15.l35_a").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("hi.n15.l35_b").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("hi.n15.l37").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("hi.n15.l40b").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("hi.n15.l42b").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("hi.n15.l43").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("hi.n15.l44").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("hi.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: Nonresident mixed CA + HI W-2s (0.40 ratio)
        let mut g2 = setup_hi_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("hi.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("CA".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box15", Value::Text("HI".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(d(2_000)));

        assert_eq!(g2.get_value("hi.n15.l35_a").as_money(), Some(d(100_000)));
        assert_eq!(g2.get_value("hi.n15.l35_b").as_money(), Some(d(40_000)));
        assert_eq!(
            g2.get_value("hi.n15.l37").as_rate(),
            Some(Rate::decimal("0.40").unwrap())
        );
        assert_eq!(g2.get_value("hi.n15.l40b").as_money(), Some(d(3_200)));
        assert_eq!(g2.get_value("hi.n15.l41").as_money(), Some(d(36_800)));
        assert_eq!(g2.get_value("hi.n15.l42b").as_money(), Some(d(458)));
        assert_eq!(g2.get_value("hi.n15.l43").as_money(), Some(d(36_342)));
        assert_eq!(g2.get_value("hi.n15.l44").as_money(), Some(d(1_699)));
        assert_eq!(
            g2.get_value("hi.summary.total_tax").as_money(),
            Some(d(1_699))
        );
        assert_eq!(
            g2.get_value("hi.summary.refund_or_owed").as_money(),
            Some(d(301))
        );

        // Worked Example 3: Part-Year MFJ + 2 dependents, 60k / 90k = 0.666 -> 0.67
        let mut g3 = setup_hi_graph();
        g3.set_value("us.filing_status", Value::Enum("mfj".into()));
        g3.set_value("us.dependents.total", Value::Integer(2));
        g3.set_value("hi.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11a", Value::Money(d(90_000)));
        g3.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.0.box15", Value::Text("HI".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g3.set_value("us.w2.0.box17", Value::Money(d(2_500)));
        g3.set_value("us.w2.1.box1", Value::Money(d(30_000)));
        g3.set_value("us.w2.1.box15", Value::Text("WA".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(30_000)));

        assert_eq!(g3.get_value("hi.n15.l35_a").as_money(), Some(d(90_000)));
        assert_eq!(g3.get_value("hi.n15.l35_b").as_money(), Some(d(60_000)));
        assert_eq!(
            g3.get_value("hi.n15.l37").as_rate(),
            Some(Rate::new(67, 100))
        );
        assert_eq!(g3.get_value("hi.n15.l40a").as_money(), Some(d(16_000)));
        assert_eq!(g3.get_value("hi.n15.l40b").as_money(), Some(d(10_720)));
        assert_eq!(g3.get_value("hi.n15.l42a").as_money(), Some(d(4_576)));
        assert_eq!(g3.get_value("hi.n15.l42b").as_money(), Some(d(3_066)));
        assert_eq!(g3.get_value("hi.n15.l43").as_money(), Some(d(46_214)));
        assert_eq!(g3.get_value("hi.n15.l44").as_money(), Some(d(1_605)));
        assert_eq!(
            g3.get_value("hi.summary.total_tax").as_money(),
            Some(d(1_605))
        );
        assert_eq!(
            g3.get_value("hi.summary.refund_or_owed").as_money(),
            Some(d(895))
        );

        // Worked Example 4: Full-Year Resident Schedule CR Line 12 OSTC (CA)
        let mut g4 = setup_hi_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g4.set_value("hi.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("hi.ostc.other_state", Value::Text("CA".into()));
        g4.set_value("hi.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("hi.ostc.tax_paid", Value::Money(d(3_500)));

        assert_eq!(g4.get_value("hi.n15.l37").as_rate(), Some(Rate::ONE));
        assert_eq!(g4.get_value("hi.n11.l26").as_money(), Some(d(90_856)));
        assert_eq!(g4.get_value("hi.n11.l27").as_money(), Some(d(5_798)));
        assert_eq!(g4.get_value("hi.ostc.ws.l10").as_money(), Some(d(50_856)));
        assert_eq!(g4.get_value("hi.ostc.ws.l14").as_money(), Some(d(2_758)));
        assert_eq!(g4.get_value("hi.ostc.ws.l17").as_money(), Some(d(3_040)));
        assert_eq!(g4.get_value("hi.schcr.l12").as_money(), Some(d(3_040)));
        assert_eq!(g4.get_value("hi.n11.l35").as_money(), Some(d(3_040)));
        assert_eq!(
            g4.get_value("hi.summary.total_tax").as_money(),
            Some(d(2_758))
        );

        // Line 37 boundary cases (N-15 Ins p.22):
        // (a) 0.664 -> 0.66 and 0.665 -> 0.67 (ROUND_HALF_UP to 2 decimals)
        let mut g_edge = setup_hi_graph();
        g_edge.set_value("us.filing_status", Value::Enum("single".into()));
        g_edge.set_value("hi.residency", Value::Enum("nonresident".into()));
        g_edge.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g_edge.set_value("hi.n15.hi_wages", Value::Money(d(66_400)));
        assert_eq!(
            g_edge.get_value("hi.n15.l37").as_rate(),
            Some(Rate::new(66, 100))
        );
        g_edge.set_value("hi.n15.hi_wages", Value::Money(d(66_500)));
        assert_eq!(
            g_edge.get_value("hi.n15.l37").as_rate(),
            Some(Rate::new(67, 100))
        );

        // (b) Col B > Col A > 0 -> 1.00
        g_edge.set_value("hi.n15.hi_wages", Value::Money(d(120_000)));
        assert_eq!(g_edge.get_value("hi.n15.l37").as_rate(), Some(Rate::ONE));

        // (c) Col A <= 0 while Col B > 0 -> 1.00
        g_edge.set_value("us.f1040.l11a", Value::Money(d(-5_000)));
        assert_eq!(g_edge.get_value("hi.n15.l37").as_rate(), Some(Rate::ONE));

        // (d) col_a_omitted -> 0.00 (disallowing prorated std ded & exemptions)
        g_edge.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g_edge.set_value("hi.n15.hi_wages", Value::Money(d(40_000)));
        g_edge.set_value("hi.n15.col_a_omitted", Value::Bool(true));
        assert_eq!(
            g_edge.get_value("hi.n15.l35_a").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g_edge.get_value("hi.n15.l37").as_rate(), Some(Rate::ZERO));
        assert_eq!(
            g_edge.get_value("hi.n15.l40b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_edge.get_value("hi.n15.l42b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g_edge.get_value("hi.n15.l43").as_money(), Some(d(40_000)));

        // (e) box16 omitted on HI W-2 falls back to box1; PY with no W-2 state codes falls back to l1z;
        //     l41 may be negative on form while l43 floors at $0
        let mut g_fb = setup_hi_graph();
        g_fb.set_value("us.filing_status", Value::Enum("single".into()));
        g_fb.set_value("hi.residency", Value::Enum("nonresident".into()));
        g_fb.set_value("us.f1040.l11a", Value::Money(d(10_000)));
        g_fb.set_value("us.w2.0.box15", Value::Text("HI".into()));
        g_fb.set_value("us.w2.0.box1", Value::Money(d(3_000)));
        assert_eq!(g_fb.get_value("hi.n15.l35_b").as_money(), Some(d(3_000)));
        assert_eq!(g_fb.get_value("hi.n15.l40b").as_money(), Some(d(2_400)));
        assert_eq!(g_fb.get_value("hi.n15.l41").as_money(), Some(d(600)));

        let mut g_py = setup_hi_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("hi.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l1z", Value::Money(d(4_000)));
        g_py.set_value("us.f1040.l11a", Value::Money(d(4_000)));
        assert_eq!(g_py.get_value("hi.n15.l35_b").as_money(), Some(d(4_000)));
        assert_eq!(g_py.get_value("hi.n15.l41").as_money(), Some(d(-4_000)));
        assert_eq!(g_py.get_value("hi.n15.l43").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn ostc_foreign_possession_ltcg_split_and_error_scope_guards() {
        // Foreign / U.S. possession OSTC with federal FTC netting (Worksheet Lines 6-8)
        let mut g = setup_hi_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("hi.other_state_credit_claimed", Value::Bool(true));
        g.set_value("hi.ostc.other_state", Value::Text("FOREIGN".into()));
        g.set_value("hi.ostc.is_foreign_or_possession", Value::Bool(true));
        g.set_value("hi.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("hi.ostc.tax_paid", Value::Money(d(4_000)));
        g.set_value("hi.ostc.federal_ftc_allowed", Value::Money(d(1_500)));

        assert_eq!(g.get_value("hi.ostc.ws.l5").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("hi.ostc.ws.l6").as_money(), Some(d(4_000)));
        assert_eq!(g.get_value("hi.ostc.ws.l7").as_money(), Some(d(1_500)));
        assert_eq!(g.get_value("hi.ostc.ws.l8").as_money(), Some(d(2_500)));
        assert_eq!(g.get_value("hi.ostc.ws.l9").as_money(), Some(d(2_500)));
        assert_eq!(g.get_value("hi.ostc.ws.l17").as_money(), Some(d(3_040)));
        assert_eq!(g.get_value("hi.ostc.ws.l20").as_money(), Some(d(2_500)));
        assert_eq!(g.get_value("hi.schcr.l12").as_money(), Some(d(2_500)));
        assert_eq!(
            g.get_value("hi.summary.total_tax").as_money(),
            Some(d(3_298))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Full-year LTCG split on OSTC Worksheet (Lines 2, 4, 11, 15):
        // $87,619 FAGI ($4k Treasury int exempt -> $83,619 HI AGI, $74,475 TI, $30,000 LTCG at 7.25%)
        // $10,000 out-of-state LTCG taxed by CA ($1,000 tax paid) -> HI saves exact 7.25% = $725
        let mut g_cg = setup_hi_graph();
        g_cg.set_value("us.filing_status", Value::Enum("single".into()));
        g_cg.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g_cg.set_value("us.f1040.l11a", Value::Money(d(87_619)));
        g_cg.set_value("us.1099-int.0.box3", Value::Money(d(4_000)));
        g_cg.set_value("us.schd.l15", Value::Money(d(30_000)));
        g_cg.set_value("us.schd.l16", Value::Money(d(30_000)));
        g_cg.set_value("hi.other_state_credit_claimed", Value::Bool(true));
        g_cg.set_value("hi.ostc.other_state", Value::Text("CA".into()));
        g_cg.set_value("hi.ostc.qualifying_income", Value::Money(d(10_000)));
        g_cg.set_value("hi.ostc.qualifying_ltcg", Value::Money(d(10_000)));
        g_cg.set_value("hi.ostc.tax_paid", Value::Money(d(1_000)));

        assert_eq!(g_cg.get_value("hi.n11.l27a").as_money(), Some(d(30_000)));
        assert_eq!(g_cg.get_value("hi.n11.l27").as_money(), Some(d(4_460)));
        assert_eq!(g_cg.get_value("hi.ostc.ws.l11").as_money(), Some(d(20_000)));
        assert_eq!(g_cg.get_value("hi.ostc.ws.l12").as_money(), Some(d(44_475)));
        assert_eq!(g_cg.get_value("hi.ostc.ws.l15").as_money(), Some(d(1_450)));
        assert_eq!(g_cg.get_value("hi.ostc.ws.l17").as_money(), Some(d(725)));
        assert_eq!(g_cg.get_value("hi.schcr.l12").as_money(), Some(d(725)));

        // Nonresident claiming Schedule CR Line 12 OSTC emits Error + $0
        g.set_value("hi.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("hi.ostc.ws.l20").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("hi.schcr.l12").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "hi.other_state_credit_claimed")
        }));

        // Local city/county tax emits Error + $0
        g.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        g.set_value("hi.ostc.other_state", Value::Text("NY".into()));
        g.set_value("hi.ostc.is_foreign_or_possession", Value::Bool(false));
        g.set_value("hi.ostc.is_local_tax", Value::Bool(true));
        assert_eq!(g.get_value("hi.ostc.ws.l20").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "hi.ostc.is_local_tax")
        }));

        // No-income-tax state (TX) and Hawaii itself (HI) emit Error + $0
        g.set_value("hi.ostc.is_local_tax", Value::Bool(false));
        for bad_state in ["TX", "HI"] {
            g.set_value("hi.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("hi.ostc.ws.l20").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "hi.ostc.other_state")
            }));
        }

        // Nonresident claiming Schedule X Lines 46 / 47 emits Error + $0
        let mut g_schx = setup_hi_graph();
        g_schx.set_value("hi.residency", Value::Enum("nonresident".into()));
        g_schx.set_value("hi.schx.renters_claimed", Value::Bool(true));
        assert_eq!(g_schx.get_value("hi.n15.l46").as_money(), Some(Money::ZERO));
        assert!(g_schx.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "hi.schx.renters_claimed")
        }));
        g_schx.set_value("hi.schx.renters_claimed", Value::Bool(false));
        g_schx.set_value("hi.schx.care_claimed", Value::Bool(true));
        assert_eq!(g_schx.get_value("hi.n15.l47").as_money(), Some(Money::ZERO));
        assert!(g_schx.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "hi.schx.care_claimed")
        }));

        // Part-year Schedule X remains Unsupported in hi.scope (no Error)
        g_schx.set_value("hi.residency", Value::Enum("part_year_resident".into()));
        assert!(
            !g_schx
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
        assert_eq!(g_schx.get_value("hi.scope").as_bool(), Some(false));
        assert!(g_schx.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "hi.n15.l50")
        }));

        // Tier 2 scope guards: joint_mixed_residency, nonresident_alien, negative HI AGI, nonrefundable_credits_claimed
        let mut g_scope = setup_hi_graph();
        g_scope.set_value("hi.residency", Value::Enum("part_year_resident".into()));
        g_scope.set_value("hi.nr.joint_mixed_residency", Value::Bool(true));
        assert_eq!(g_scope.get_value("hi.scope").as_bool(), Some(false));
        assert!(g_scope.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "hi.nr.joint_mixed_residency")
        }));
        g_scope.set_value("hi.nr.joint_mixed_residency", Value::Bool(false));

        g_scope.set_value("hi.n15.nonresident_alien", Value::Bool(true));
        assert_eq!(g_scope.get_value("hi.scope").as_bool(), Some(false));
        assert!(g_scope.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "hi.n15.nonresident_alien")
        }));
        g_scope.set_value("hi.n15.nonresident_alien", Value::Bool(false));

        g_scope.set_value("hi.n15.hi_other_income", Value::Money(d(-5_000)));
        assert_eq!(g_scope.get_value("hi.scope").as_bool(), Some(false));
        assert!(g_scope.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "hi.n15.l35_b")
        }));
        g_scope.set_value("hi.n15.hi_other_income", Value::Money(Money::ZERO));

        g_scope.set_value("hi.nonrefundable_credits_claimed", Value::Bool(true));
        assert_eq!(g_scope.get_value("hi.scope").as_bool(), Some(false));
        assert!(g_scope.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "hi.n15.l52")
        }));
    }

    #[test]
    fn tier2_pynr_ostc_invariants_and_incremental_parity() {
        // Mirrors assert_tier2_pynr_and_ostc_invariants_for_year(2026, "hi")
        // 1. Zero-source nonresident ($100,000 TX W-2)
        let mut nr_zero = setup_hi_graph();
        nr_zero.set_value("us.filing_status", Value::Enum("single".into()));
        nr_zero.set_value("hi.residency", Value::Enum("nonresident".into()));
        nr_zero.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        nr_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        nr_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            nr_zero.get_value("hi.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !nr_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 2 & 3 & 4. Full-year resident -> full-source NR -> part-year -> resident OSTC -> clear OSTC
        let mut live = setup_hi_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("HI".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let resident_tax = live.get_value("hi.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        live.set_value("hi.residency", Value::Enum("nonresident".into()));
        let mut cold_nr = live.clone();
        cold_nr.recompute_all();
        assert_eq!(
            live.get_value("hi.summary.total_tax"),
            cold_nr.get_value("hi.summary.total_tax")
        );
        assert_eq!(
            live.get_value("hi.summary.agi"),
            cold_nr.get_value("hi.summary.agi")
        );
        let nr_tax = live.get_value("hi.summary.total_tax").as_money().unwrap();
        assert!(nr_tax > Money::ZERO && nr_tax <= resident_tax);

        live.set_value("hi.residency", Value::Enum("part_year_resident".into()));
        let mut cold_py = live.clone();
        cold_py.recompute_all();
        assert_eq!(
            live.get_value("hi.summary.total_tax"),
            cold_py.get_value("hi.summary.total_tax")
        );

        live.set_value("hi.residency", Value::Enum("full_year_resident".into()));
        live.set_value("hi.other_state_credit_claimed", Value::Bool(true));
        live.set_value("hi.ostc.other_state", Value::Text("NY".into()));
        live.set_value("hi.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("hi.ostc.tax_paid", Value::Money(d(3_000)));
        let mut cold_ostc = live.clone();
        cold_ostc.recompute_all();
        assert_eq!(
            live.get_value("hi.summary.total_tax"),
            cold_ostc.get_value("hi.summary.total_tax")
        );
        let net_with_ostc = live.get_value("hi.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);
        assert!(
            !live
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        live.set_value("hi.other_state_credit_claimed", Value::Bool(false));
        let mut cold_clear = live.clone();
        cold_clear.recompute_all();
        assert_eq!(
            live.get_value("hi.summary.total_tax"),
            cold_clear.get_value("hi.summary.total_tax")
        );
        assert_eq!(
            live.get_value("hi.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn tier2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/hi/hi-resident-ostc-ca.toml"),
            include_str!("../../../fixtures/states/2026/hi/hi-part-year-mfj-ratio-067.toml"),
            include_str!("../../../fixtures/states/2026/hi/hi-nonresident-mixed-w2.toml"),
            include_str!("../../../fixtures/states/2026/hi/hi-part-year-ostc-ltcg-split.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                diags.is_empty(),
                "unexpected diagnostics in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }
}
