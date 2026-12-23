//! Kansas tax year 2026 module (`ks` — Form K-40 & Schedule S Parts A/B + Line 13 OSTC).
//!
//! Implements Tier 1 full-year resident and Tier 2 PY/NR + OSTC Kansas individual income tax
//! (`StateTaxRegime::Progressive`) per `research/specs/2026/ks/resident.md`,
//! `research/specs/2026/ks/phase2.md`, and `crates/t4a-states-2026/params/ks.toml`:
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a` -> Form K-40 Line 1)
//! - Schedule S Part A additions (`A1` non-Kansas state/muni bond interest, `A2` KPERS employee
//!   contributions) and subtractions (`A10` 100% Social Security regardless of AGI per 2024 SB 1,
//!   `A11` KPERS lump-sum rollovers, `A12` U.S. government obligations interest, `A13` state/local
//!   income tax refund in FAGI, `A14` exempt KPERS / federal / military / RRB / Regents retirement)
//! - Schedule S Part B & Form K-40 Lines 9–12 (`Part-Year Resident` and `Nonresident` apportioned
//!   Kansas tax using 4-decimal-percent = 6-decimal-ratio `B21 / B22` clamped `[0, 1]`, full
//!   unprorated standard deduction and exemptions; Kansas has no wage reciprocity agreements)
//! - Form K-40 Line 13 Credit for Taxes Paid to Other States (`Worksheet for Residents` for FY and
//!   `Worksheet for Part-Year Residents filing as Nonresidents` for PY, allowing local political
//!   subdivision and net-of-FTC foreign taxes while blocking nonresidents and no-income-tax states)
//! - Kansas standard deduction (`$3,605` Single, `$8,240` MFJ, `$4,120` MFS, `$6,180` HoH/QSS, plus
//!   `$850` / `$700` per 65+ or blind box)
//! - Personal exemptions (`$18,320` MFJ, `$9,160` Single/MFS/HoH/QSS, `+$2,320` HoH/QSS,
//!   `+$2,320` per dependent, `+$2,320` per 2026 newborn / stillbirth / 100% VA disabled veteran)
//! - Two-bracket progressive schedule (`5.20%` / `5.58%` confirmed by `Notice 26-11`; Tax Table
//!   `<= $100,000` and Tax Computation Worksheet `> $100,000`)
//! - Resident-only 50% Child and Dependent Care Credit (`Line 14`) and 17% Kansas Earned Income Tax
//!   Credit (`Line 17` nonrefundable + `Line 22` refundable excess; `$0` for PY/NR)
//! - Kansas W-2 / 1099 / W-2G withholding (`Line 19`), estimated/extension payments (`Lines 20–21`),
//!   voluntary checkoffs (`Lines 35–42`), balance due / overpayment / refund, and explicit
//!   `Unsupported` scope gates (`ks.scope`, incl. `Notice 26-06` Gun & Ammunition Storage credit
//!   and `ks.nr.joint_mixed_residency`).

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

/// The Kansas TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ks.toml");

const AGED_BORN_BEFORE: &str = "1962-01-02";
const RATIO_DECIMAL_PLACES: u32 = 6;

const CITE_K40: &str =
    "ksdor.k40es.2026 p.2; ksdor.k40.2025 pp.1-2 baseline; ksdor.ip25.2025 pp.6-9";
const CITE_SCHS: &str =
    "ksleg.ksa79_32_117.2026; ksdor.schs.2025 p.1 Lines A1-A27 baseline; ksdor.ip25.2025 pp.11-12";
const CITE_PART_B: &str = "ksleg.ksa79_32_110.2026 (b); ksdor.schs.2025 p.2 Lines B1-B23 baseline; ksdor.k40.2025 pp.1-2 Lines 9-12; ksdor.ip25.2025 pp.3, 6-7, 13-14";
const CITE_OSTC: &str = "ksdor.k40.2025 p.2 Line 13 baseline; ksdor.ip25.2025 pp.7-8 Worksheets";
const CITE_STD_DED: &str =
    "ksdor.k40es.2026 p.2; ksleg.ksa79_32_119.2026; ksdor.k40.2025 p.2 Line 4 baseline";
const CITE_EXEMPTIONS: &str =
    "ksleg.ksa79_32_121.2026; ksdor.k40.2025 pp.1-2 Line 5 baseline; ksdor.ip25.2025 p.6";
const CITE_TAX: &str = "ksdor.notice26_11.2026; ksdor.k40es.2026 p.2; ksleg.ksa79_32_110.2026; ksdor.ip25.2025 pp.7, 27-34";
const CITE_CREDITS: &str = "ksleg.ksa79_32_205.2026; ksdor.notice26_06.2026; ksdor.k40.2025 p.2 Lines 14, 17, 22 baseline; ksdor.ip25.2025 p.8";
const CITE_PAYMENTS: &str = "ksdor.k40.2025 p.2 Lines 19-43 baseline; ksdor.ip25.2025 pp.8-9";
const CITE_SCOPE: &str =
    "ksdor.notice26_06.2026; ksdor.k40.2025 baseline; ksdor.schs.2025; ksdor.ip25.2025 pp.3, 6-14";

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

    fn is_married_box(self) -> bool {
        matches!(self, Self::Mfj | Self::Mfs)
    }

    fn is_hoh_or_qss(self) -> bool {
        matches!(self, Self::Hoh | Self::Qss)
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
    pub use_table_at_or_below: Money,
    pub zero_tax_max: Money,
    pub band_width: Money,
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
    pub additional_unmarried: Money,
    pub additional_married: Money,
}

impl StandardDeductionParams {
    fn base_for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }

    fn box_addition_for_status(&self, status: FilingStatus) -> Money {
        if status.is_married_box() {
            self.additional_married
        } else {
            self.additional_unmarried
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub hoh_additional: Money,
    pub dependent: Money,
    pub born_in_year_additional: Money,
    pub stillborn_additional: Money,
    pub disabled_veteran_additional: Money,
}

impl ExemptionsParams {
    fn base_for_status(&self, status: FilingStatus) -> Money {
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
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ks_eitc_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_dependent_care_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_exempt_rate: Rate,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub note: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2026 Kansas tax parameters from `params/ks.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub credits: CreditsParams,
    pub modifications: ModificationsParams,
    pub payment_thresholds: PaymentThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ks.toml"))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ks.residency").map(str::trim) {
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

fn effective_ks_wages(ctx: &EvalContext, res: Residency) -> Money {
    if !ctx.get("ks.schs.ks_wages").is_absent() {
        return ctx
            .get_money("ks.schs.ks_wages")
            .non_negative()
            .round_dollars();
    }
    match res {
        Residency::FullYear => Money::ZERO,
        Residency::Nonresident => sum_state_w2_wages(ctx, "KS").non_negative().round_dollars(),
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "KS").non_negative().round_dollars()
            } else if !ctx.get("us.f1040.l1z").is_absent() {
                ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
            } else {
                ctx.sum_money("us.w2.*.box1").non_negative().round_dollars()
            }
        }
    }
}

fn effective_other_state_total_income(ctx: &EvalContext) -> Money {
    if !ctx.get("ks.ostc.other_state_total_income").is_absent() {
        ctx.get_money("ks.ostc.other_state_total_income")
            .non_negative()
            .round_dollars()
    } else {
        ctx.get_money("ks.ostc.qualifying_income")
            .non_negative()
            .round_dollars()
    }
}

struct OstcEligibility {
    residency: Residency,
    is_foreign: bool,
    foreign_itemized: bool,
    no_tax_state: bool,
    self_state: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ks.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let is_local_tax = ctx.get_bool("ks.ostc.is_local_tax");
        let is_foreign = ctx.get_bool("ks.ostc.is_foreign");
        let foreign_itemized = ctx.get_bool("ks.ostc.foreign_tax_itemized_deduction");
        let no_tax_state = !is_local_tax
            && !is_foreign
            && matches!(
                other_upper.as_str(),
                "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY"
            );
        let self_state = !is_foreign && other_upper == "KS";
        Self {
            residency,
            is_foreign,
            foreign_itemized,
            no_tax_state,
            self_state,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.foreign_itemized
            || self.no_tax_state
            || self.self_state
    }
}

fn has_resident_credit_ssns(ctx: &EvalContext, status: FilingStatus) -> bool {
    if Residency::from_ctx(ctx) != Residency::FullYear {
        return false;
    }
    if !ctx.get_bool("us.taxpayer.ssn_valid_for_employment") {
        return false;
    }
    if status == FilingStatus::Mfj && !ctx.get_bool("us.spouse.ssn_valid_for_employment") {
        return false;
    }
    true
}

fn total_dependents(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn count_born_in_2026_dependent_children(ctx: &EvalContext) -> i64 {
    let total_deps = total_dependents(ctx);
    if total_deps == 0 {
        return 0;
    }
    let has_l0_dep = !ctx.query("us.f1040.l0.dependent.*").is_empty();
    let mut count = 0i64;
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
        if matches!(rel, "son" | "daughter" | "stepchild" | "foster_child")
            && ctx
                .get_date(&format!("us.person.{i}.dob"))
                .is_some_and(|dob| dob.year == 2026)
        {
            count += 1;
        }
    }
    count.min(total_deps)
}

/// Evaluates Kansas income tax using the 2026 Kansas Tax Table (`<= $100,000`) and
/// Notice 26-11 / SB 1 2-bracket schedule (`> $100,000`).
fn compute_ks_tax(p: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= p.tax_table.zero_tax_max {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.for_status(status);
    if ti <= p.tax_table.band_width {
        // $26-$50 band: midpoint $38 -> round($38 * 5.20%) = $2
        return Money::from_dollars(38)
            .mul_rate(brackets[0].rate)
            .round_dollars();
    }
    if ti <= p.tax_table.use_table_at_or_below {
        let bw = p.tax_table.band_width.whole_dollars().unwrap_or(50).max(1);
        let dollars = ti.whole_dollars().unwrap_or(0);
        let band_idx = (dollars - 1) / bw;
        let lo = band_idx * bw + 1;
        let hi = (band_idx + 1) * bw;
        let midpoint = Money::from_cents((lo + hi).saturating_mul(50));
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(ti, brackets).round_dollars()
    }
}

fn total_ks_eitc(ctx: &EvalContext, p: &Params) -> Money {
    if ctx.get_bool("us.eic.opt_out") {
        return Money::ZERO;
    }
    let status = FilingStatus::from_ctx(ctx);
    if !has_resident_credit_ssns(ctx, status) {
        return Money::ZERO;
    }
    ctx.get_money("us.f1040.l27a")
        .non_negative()
        .mul_rate_dollars(p.credits.ks_eitc_rate)
}

/// Kansas TY2026 [`StateModule`] (`Form K-40`, `Schedule S` Parts A & B, and Line 13 OSTC Worksheets).
#[derive(Debug, Clone, Copy, Default)]
pub struct Kansas2026;

impl StateModule for Kansas2026 {
    fn state_code(&self) -> &str {
        "ks"
    }

    fn display_name(&self) -> &str {
        "Kansas"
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
        Some("ks.k40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ks.k40", "Form K-40 — Kansas Individual Income Tax Return"),
            StateFormMeta::new(
                "ks.schs",
                "Schedule S — Kansas Supplemental Schedule (Part A Modifications & Part B Allocation)",
            ),
            StateFormMeta::new(
                "ks.ostc",
                "Form K-40 Line 13 Worksheets — Credit for Taxes Paid to Other States",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ks.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ks.summary.refund_or_owed".to_string()),
            agi_line: Some("ks.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form K-40 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ks.k40.l32")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing address carried from ksdor.ip25.2025 p.4 pending 2026 Form K-40 release.
        let mailing_address = vec![
            "Individual Income Tax".into(),
            "Kansas Department of Revenue".into(),
            "PO Box 750260".into(),
            "Topeka, KS 66699-0260".into(),
        ];
        let mut attachments = vec![
            "TY2026 paper Form K-40 PDF export is disabled pending 2026 KS-DOR forms release.".into(),
            "If your Form K-40 address is outside Kansas, enclose a copy of your federal Form 1040 and schedules.".into(),
            "With a Kansas address, keep your federal return, W-2s, and 1099s for your records.".into(),
            "Enclose Schedule S if you have a modification on Line 2 (or Schedule A if itemizing deductions).".into(),
            "Do not staple documents together; sign and date Form K-40 page 2 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, make payable to Kansas Income Tax and enclose loosely with Form K-40V.".into(),
            );
            attachments.push(
                "Write the last 4 digits of your SSN and a daytime phone number on your check or money order.".into(),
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
            // Schedule S Part A: Modifications to Federal AGI
            money_node(
                g,
                "ks.schs.a1",
                "Non-Kansas state and municipal bond interest",
                "ks.oos_muni_interest",
                CITE_SCHS,
                &["ks.oos_muni_interest"],
                |ctx| {
                    ctx.get_money("ks.oos_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.a2",
                "KPERS employee contributions",
                "ks.kpers_contributions",
                CITE_SCHS,
                &["ks.kpers_contributions"],
                |ctx| {
                    ctx.get_money("ks.kpers_contributions")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.a9",
                "Total additions to federal AGI",
                "ks.schs.a1 + ks.schs.a2",
                CITE_SCHS,
                &["ks.schs.a1", "ks.schs.a2"],
                |ctx| ctx.get_money("ks.schs.a1") + ctx.get_money("ks.schs.a2"),
            )?;

            money_node(
                g,
                "ks.schs.a10",
                "Social Security benefits subtraction",
                "100% of federally taxable Social Security benefits (us.f1040.l6b)",
                CITE_SCHS,
                &["us.f1040.l6b"],
                move |ctx| {
                    ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate_dollars(p.modifications.social_security_exempt_rate)
                },
            )?;

            money_node(
                g,
                "ks.schs.a11",
                "KPERS lump-sum rollover distributions",
                "ks.kpers_lump_sum_rollover",
                CITE_SCHS,
                &["ks.kpers_lump_sum_rollover"],
                |ctx| {
                    ctx.get_money("ks.kpers_lump_sum_rollover")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.a12",
                "Interest on U.S. government obligations",
                "sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)",
                CITE_SCHS,
                &["us.1099-int.*.box3", "us.1099-oid.*.box8"],
                move |ctx| {
                    (ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8"))
                        .non_negative()
                        .mul_rate_dollars(p.modifications.us_obligations_exempt_rate)
                },
            )?;

            money_node(
                g,
                "ks.schs.a13",
                "State or local income tax refund included in FAGI",
                "us.sch1.l1",
                CITE_SCHS,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ks.schs.a14",
                "Exempt Kansas / federal / military retirement benefits",
                "ks.exempt_pension",
                CITE_SCHS,
                &["ks.exempt_pension"],
                |ctx| {
                    ctx.get_money("ks.exempt_pension")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.a26",
                "Total subtractions from federal AGI",
                "a10 + a11 + a12 + a13 + a14",
                CITE_SCHS,
                &[
                    "ks.schs.a10",
                    "ks.schs.a11",
                    "ks.schs.a12",
                    "ks.schs.a13",
                    "ks.schs.a14",
                ],
                |ctx| {
                    ctx.get_money("ks.schs.a10")
                        + ctx.get_money("ks.schs.a11")
                        + ctx.get_money("ks.schs.a12")
                        + ctx.get_money("ks.schs.a13")
                        + ctx.get_money("ks.schs.a14")
                },
            )?;

            money_node(
                g,
                "ks.schs.a27",
                "Net modification to federal AGI",
                "ks.schs.a9 - ks.schs.a26",
                CITE_SCHS,
                &["ks.schs.a9", "ks.schs.a26"],
                |ctx| ctx.get_money("ks.schs.a9") - ctx.get_money("ks.schs.a26"),
            )?;

            // Form K-40 Lines 1-8
            money_node(
                g,
                "ks.k40.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b (fallback us.f1040.l11a)",
                CITE_K40,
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
                "ks.k40.l2",
                "Modifications (from Schedule S line A27)",
                "ks.schs.a27",
                CITE_K40,
                &["ks.schs.a27"],
                |ctx| ctx.get_money("ks.schs.a27"),
            )?;

            money_node(
                g,
                "ks.k40.l3",
                "Kansas adjusted gross income (KAGI)",
                "ks.k40.l1 + ks.k40.l2",
                CITE_K40,
                &["ks.k40.l1", "ks.k40.l2"],
                |ctx| ctx.get_money("ks.k40.l1") + ctx.get_money("ks.k40.l2"),
            )?;

            money_node(
                g,
                "ks.k40.l4",
                "Kansas standard deduction",
                "Base ($3,605 S / $8,240 MFJ / $4,120 MFS / $6,180 HoH/QSS) + $850/$700 per 65+ or blind box",
                CITE_STD_DED,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.dob",
                    "us.spouse.is_blind",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let mut boxes = i64::from(is_born_before(ctx, "us.taxpayer.dob", AGED_BORN_BEFORE))
                        + i64::from(ctx.get_bool("us.taxpayer.is_blind"));
                    if status == FilingStatus::Mfj {
                        boxes += i64::from(is_born_before(ctx, "us.spouse.dob", AGED_BORN_BEFORE))
                            + i64::from(ctx.get_bool("us.spouse.is_blind"));
                    }
                    p.standard_deduction.base_for_status(status)
                        + mul_money_i64(p.standard_deduction.box_addition_for_status(status), boxes)
                },
            )?;

            money_node(
                g,
                "ks.k40.l5",
                "Kansas exemption allowance",
                "Base ($18,320 MFJ / $9,160 other) + $2,320 HoH/QSS + $2,320 * (dependents + 2026 newborns + stillborn + disabled veterans)",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                    "us.person.*.child_for_care_or_hoh_only",
                    "ks.stillborn_exemptions",
                    "ks.disabled_veteran_exemptions",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let base = p.exemptions.base_for_status(status);
                    let hoh_add = if status.is_hoh_or_qss() {
                        p.exemptions.hoh_additional
                    } else {
                        Money::ZERO
                    };
                    let deps = total_dependents(ctx);
                    let newborns = count_born_in_2026_dependent_children(ctx);
                    let stillborn = ctx.get_integer("ks.stillborn_exemptions").max(0);
                    let disabled_vet = ctx.get_integer("ks.disabled_veteran_exemptions").max(0);

                    base + hoh_add
                        + mul_money_i64(p.exemptions.dependent, deps)
                        + mul_money_i64(p.exemptions.born_in_year_additional, newborns)
                        + mul_money_i64(p.exemptions.stillborn_additional, stillborn)
                        + mul_money_i64(p.exemptions.disabled_veteran_additional, disabled_vet)
                },
            )?;

            money_node(
                g,
                "ks.k40.l6",
                "Total deductions",
                "ks.k40.l4 + ks.k40.l5",
                CITE_K40,
                &["ks.k40.l4", "ks.k40.l5"],
                |ctx| ctx.get_money("ks.k40.l4") + ctx.get_money("ks.k40.l5"),
            )?;

            money_node(
                g,
                "ks.k40.l7",
                "Kansas taxable income",
                "max(0, ks.k40.l3 - ks.k40.l6)",
                CITE_K40,
                &["ks.k40.l3", "ks.k40.l6"],
                |ctx| (ctx.get_money("ks.k40.l3") - ctx.get_money("ks.k40.l6")).non_negative(),
            )?;

            money_node(
                g,
                "ks.k40.l8",
                "Kansas tax",
                "2026 Kansas Tax Table (<= $100,000) or Notice 26-11 5.20%/5.58% Tax Computation Worksheet (> $100,000)",
                CITE_TAX,
                &["us.filing_status", "ks.k40.l7"],
                move |ctx| {
                    compute_ks_tax(p, FilingStatus::from_ctx(ctx), ctx.get_money("ks.k40.l7"))
                },
            )?;

            // Schedule S Part B: Nonresident / Part-Year Allocation (Lines B12-B23) & Form K-40 Lines 9-12
            let mut b12_deps: Vec<&str> = vec![
                "ks.residency",
                "ks.schs.ks_wages",
                "ks.schs.ks_other_income",
                "us.f1040.l1z",
                "us.w2.*.box1",
            ];
            b12_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "ks.schs.b12",
                "Total income from Kansas sources (Schedule S Line B12)",
                "PY/NR: round_dollars(effective_ks_wages + ks.schs.ks_other_income); FY: $0",
                CITE_PART_B,
                &b12_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let wages = effective_ks_wages(ctx, res);
                    let other = ctx.get_money("ks.schs.ks_other_income");
                    (wages + other).round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.b18",
                "Total federal adjustments to KS income (Schedule S Line B18)",
                "PY/NR: round_dollars(max(0, ks.schs.ks_adjustments)); FY: $0",
                CITE_PART_B,
                &["ks.residency", "ks.schs.ks_adjustments"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ks.schs.ks_adjustments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.b19",
                "Kansas source income after federal adjustments (Schedule S Line B19)",
                "PY/NR: round_dollars(ks.schs.b12 - ks.schs.b18); FY: $0",
                CITE_PART_B,
                &["ks.residency", "ks.schs.b12", "ks.schs.b18"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("ks.schs.b12") - ctx.get_money("ks.schs.b18")).round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.b20",
                "Net Part A modifications for Kansas source income (Schedule S Line B20)",
                "PY/NR: round_dollars(ks.schs.ks_modifications); FY: $0",
                CITE_PART_B,
                &["ks.residency", "ks.schs.ks_modifications"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ks.schs.ks_modifications").round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.schs.b21",
                "Modified Kansas source income (Schedule S Line B21)",
                "PY/NR: ks.schs.b19 + ks.schs.b20; FY: $0",
                CITE_PART_B,
                &["ks.residency", "ks.schs.b19", "ks.schs.b20"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ks.schs.b19") + ctx.get_money("ks.schs.b20")
                },
            )?;

            money_node(
                g,
                "ks.schs.b22",
                "Kansas adjusted gross income (Schedule S Line B22)",
                "ks.k40.l3",
                CITE_PART_B,
                &["ks.k40.l3"],
                |ctx| ctx.get_money("ks.k40.l3"),
            )?;

            node(
                g,
                "ks.schs.b23",
                "Nonresident allocation percentage (Schedule S Line B23)",
                "FY: 1.000000; PY/NR: 0.000000 if b21 <= 0, 1.000000 if b21 > 0 && b22 <= 0 or b21 >= b22, else clamp_unit(round_6(b21 / b22))",
                CITE_PART_B,
                &["ks.residency", "ks.schs.b21", "ks.schs.b22"],
                |ctx| {
                    let ratio = if !Residency::from_ctx(ctx).is_py_or_nr() {
                        Rate::ONE
                    } else {
                        let b21 = ctx.get_money("ks.schs.b21");
                        let b22 = ctx.get_money("ks.schs.b22");
                        if b21 <= Money::ZERO {
                            Rate::ZERO
                        } else if b22 <= Money::ZERO || b21 >= b22 {
                            Rate::ONE
                        } else {
                            compute_apportionment_ratio(
                                b21,
                                b22,
                                ApportionmentRatioConfig {
                                    decimal_places: RATIO_DECIMAL_PLACES,
                                    cap_at_one: true,
                                },
                            )
                        }
                    };
                    Value::Rate(ratio)
                },
            )?;

            node(
                g,
                "ks.k40.l9",
                "Nonresident percentage (Form K-40 Line 9)",
                "ks.schs.b23",
                CITE_PART_B,
                &["ks.schs.b23"],
                |ctx| Value::Rate(ctx.get_rate("ks.schs.b23").unwrap_or(Rate::ZERO)),
            )?;

            money_node(
                g,
                "ks.k40.l10",
                "Nonresident tax (Form K-40 Line 10)",
                "PY/NR: round_dollars(ks.k40.l8 * ks.k40.l9); FY: $0",
                CITE_PART_B,
                &["ks.residency", "ks.k40.l8", "ks.k40.l9"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("ks.k40.l9").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ks.k40.l8"), ratio, true)
                },
            )?;

            // Credits, payments, and settlement (Lines 11-43)
            money_node(
                g,
                "ks.k40.l11",
                "Kansas tax on lump-sum distributions",
                "$0 in scope (residents only; Unsupported if Form 4972 tax supplied)",
                CITE_K40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ks.k40.l12",
                "Total income tax",
                "FY: ks.k40.l8 + ks.k40.l11; PY/NR: ks.k40.l10",
                CITE_PART_B,
                &["ks.residency", "ks.k40.l8", "ks.k40.l10", "ks.k40.l11"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ks.k40.l10")
                    } else {
                        ctx.get_money("ks.k40.l8") + ctx.get_money("ks.k40.l11")
                    }
                },
            )?;

            // Form K-40 Line 13 Worksheets: Credit for Taxes Paid to Other States
            money_node(
                g,
                "ks.ostc.eligible_tax_paid",
                "Net other-state / foreign tax (Worksheet Line 1)",
                "max(0, tax_paid - fed_foreign_tax_credit) if foreign else max(0, tax_paid); $0 if ineligible",
                CITE_OSTC,
                &[
                    "ks.residency",
                    "ks.other_state_credit_claimed",
                    "ks.ostc.other_state",
                    "ks.ostc.is_local_tax",
                    "ks.ostc.is_foreign",
                    "ks.ostc.tax_paid",
                    "ks.ostc.fed_foreign_tax_credit",
                    "ks.ostc.foreign_tax_itemized_deduction",
                ],
                |ctx| {
                    let elig = OstcEligibility::from_ctx(ctx);
                    if !ctx.get_bool("ks.other_state_credit_claimed") || elig.is_blocked() {
                        return Money::ZERO;
                    }
                    let tax_paid = ctx
                        .get_money("ks.ostc.tax_paid")
                        .non_negative()
                        .round_dollars();
                    if elig.is_foreign {
                        let fed_ftc = ctx
                            .get_money("ks.ostc.fed_foreign_tax_credit")
                            .non_negative()
                            .round_dollars();
                        (tax_paid - fed_ftc).non_negative()
                    } else {
                        tax_paid
                    }
                },
            )?;

            money_node(
                g,
                "ks.ostc.double_taxed_income",
                "Double-taxed income in KAGI (FY Line 3 / PY Line 5)",
                "FY: min(max(0, qualifying_income), max(0, l3)); PY: min(max(0, qualifying_income), max(0, other_state_total_income), max(0, b21)); $0 if ineligible",
                CITE_OSTC,
                &[
                    "ks.residency",
                    "ks.other_state_credit_claimed",
                    "ks.ostc.other_state",
                    "ks.ostc.is_local_tax",
                    "ks.ostc.is_foreign",
                    "ks.ostc.foreign_tax_itemized_deduction",
                    "ks.ostc.qualifying_income",
                    "ks.ostc.other_state_total_income",
                    "ks.k40.l3",
                    "ks.schs.b21",
                ],
                |ctx| {
                    let elig = OstcEligibility::from_ctx(ctx);
                    if !ctx.get_bool("ks.other_state_credit_claimed") || elig.is_blocked() {
                        return Money::ZERO;
                    }
                    let qual = ctx
                        .get_money("ks.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars();
                    match elig.residency {
                        Residency::FullYear => qual.min(ctx.get_money("ks.k40.l3").non_negative()),
                        Residency::PartYear => {
                            let other_total = effective_other_state_total_income(ctx);
                            qual.min(other_total)
                                .min(ctx.get_money("ks.schs.b21").non_negative())
                        }
                        Residency::Nonresident => Money::ZERO,
                    }
                },
            )?;

            node(
                g,
                "ks.ostc.other_state_ratio",
                "Part-year other-state share (PY Worksheet Line 6)",
                "FY: 1.000000; PY: clamp_unit(round_6(double_taxed_income / other_state_total_income)); NR: 0.000000",
                CITE_OSTC,
                &[
                    "ks.residency",
                    "ks.ostc.double_taxed_income",
                    "ks.ostc.other_state_total_income",
                    "ks.ostc.qualifying_income",
                ],
                |ctx| {
                    let ratio = match Residency::from_ctx(ctx) {
                        Residency::FullYear => Rate::ONE,
                        Residency::PartYear => compute_apportionment_ratio(
                            ctx.get_money("ks.ostc.double_taxed_income"),
                            effective_other_state_total_income(ctx),
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        ),
                        Residency::Nonresident => Rate::ZERO,
                    };
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "ks.ostc.attributable_other_tax",
                "Other-state tax on KS income (FY Line 1 / PY Line 7)",
                "round_dollars(ks.ostc.eligible_tax_paid * ks.ostc.other_state_ratio)",
                CITE_OSTC,
                &["ks.ostc.eligible_tax_paid", "ks.ostc.other_state_ratio"],
                |ctx| {
                    let ratio = ctx
                        .get_rate("ks.ostc.other_state_ratio")
                        .unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ks.ostc.eligible_tax_paid"), ratio, true)
                },
            )?;

            node(
                g,
                "ks.ostc.ks_ratio",
                "Kansas income share (FY Line 5 / PY Line 8)",
                "FY: clamp_unit(round_6(double_taxed_income / max(0, l3))); PY: clamp_unit(round_6(double_taxed_income / max(0, b21))); NR: 0.000000",
                CITE_OSTC,
                &[
                    "ks.residency",
                    "ks.ostc.double_taxed_income",
                    "ks.k40.l3",
                    "ks.schs.b21",
                ],
                |ctx| {
                    let ratio = match Residency::from_ctx(ctx) {
                        Residency::FullYear => compute_apportionment_ratio(
                            ctx.get_money("ks.ostc.double_taxed_income"),
                            ctx.get_money("ks.k40.l3").non_negative(),
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        ),
                        Residency::PartYear => compute_apportionment_ratio(
                            ctx.get_money("ks.ostc.double_taxed_income"),
                            ctx.get_money("ks.schs.b21").non_negative(),
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        ),
                        Residency::Nonresident => Rate::ZERO,
                    };
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "ks.ostc.max_credit",
                "Maximum KS credit allowable (FY Line 6 / PY Line 9)",
                "round_dollars(ks.k40.l12 * ks.ostc.ks_ratio)",
                CITE_OSTC,
                &["ks.k40.l12", "ks.ostc.ks_ratio"],
                |ctx| {
                    let ratio = ctx.get_rate("ks.ostc.ks_ratio").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ks.k40.l12"), ratio, true)
                },
            )?;

            money_node(
                g,
                "ks.k40.l13",
                "Credit for taxes paid to other states",
                "FY & PY: min(ks.ostc.attributable_other_tax, ks.ostc.max_credit); NR: $0 (Error if claimed)",
                CITE_OSTC,
                &[
                    "ks.residency",
                    "ks.other_state_credit_claimed",
                    "ks.ostc.other_state",
                    "ks.ostc.is_local_tax",
                    "ks.ostc.is_foreign",
                    "ks.ostc.foreign_tax_itemized_deduction",
                    "ks.ostc.attributable_other_tax",
                    "ks.ostc.max_credit",
                ],
                |ctx| {
                    if !ctx.get_bool("ks.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency == Residency::Nonresident {
                        ctx.emit_error(
                            "Kansas Form K-40 Line 13 credit for taxes paid to other states is available only to full-year and part-year residents, not nonresidents",
                            vec![
                                "ks.other_state_credit_claimed".into(),
                                "ks.residency".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                    }
                    if elig.no_tax_state {
                        ctx.emit_error(
                            format!(
                                "Kansas Form K-40 Line 13 does not allow a credit for {} because it does not impose a state income tax (unless local or foreign income tax applies)",
                                elig.other_state
                            ),
                            vec![
                                "ks.ostc.other_state".into(),
                                "ks.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                    }
                    if elig.self_state {
                        ctx.emit_error(
                            "Kansas Form K-40 Line 13 credit applies only to taxes paid to another state or jurisdiction, not Kansas",
                            vec![
                                "ks.ostc.other_state".into(),
                                "ks.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                    }
                    if elig.foreign_itemized {
                        ctx.emit_warning(
                            "Foreign taxes claimed as a federal itemized deduction are not eligible for Kansas Form K-40 Line 13 credit ($0 allowed)",
                            vec![
                                "ks.ostc.foreign_tax_itemized_deduction".into(),
                                "ks.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_OSTC.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ks.ostc.attributable_other_tax")
                        .min(ctx.get_money("ks.ostc.max_credit"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ks.k40.l14",
                "Credit for child and dependent care expenses",
                "round_dollars(us.f2441.l11 * 50%) for full-year residents with valid SSNs",
                CITE_CREDITS,
                &[
                    "us.f2441.l11",
                    "us.filing_status",
                    "ks.residency",
                    "us.taxpayer.ssn_valid_for_employment",
                    "us.spouse.ssn_valid_for_employment",
                ],
                move |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    if !has_resident_credit_ssns(ctx, status) {
                        return Money::ZERO;
                    }
                    ctx.get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate_dollars(p.credits.child_dependent_care_rate)
                },
            )?;

            money_node(
                g,
                "ks.k40.l15",
                "Other nonrefundable credits (Schedules K-*)",
                "$0 in Tier 1 (Unsupported if claimed)",
                CITE_K40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ks.k40.l16",
                "Subtotal",
                "max(0, ks.k40.l12 - l13 - l14 - l15)",
                CITE_K40,
                &["ks.k40.l12", "ks.k40.l13", "ks.k40.l14", "ks.k40.l15"],
                |ctx| {
                    (ctx.get_money("ks.k40.l12")
                        - ctx.get_money("ks.k40.l13")
                        - ctx.get_money("ks.k40.l14")
                        - ctx.get_money("ks.k40.l15"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "ks.k40.l17",
                "Kansas Earned Income Tax Credit (nonrefundable portion)",
                "min(ks.k40.l16, round_dollars(us.f1040.l27a * 17%))",
                CITE_CREDITS,
                &[
                    "ks.k40.l16",
                    "us.f1040.l27a",
                    "us.eic.opt_out",
                    "us.filing_status",
                    "ks.residency",
                    "us.taxpayer.ssn_valid_for_employment",
                    "us.spouse.ssn_valid_for_employment",
                ],
                move |ctx| ctx.get_money("ks.k40.l16").min(total_ks_eitc(ctx, p)),
            )?;

            money_node(
                g,
                "ks.k40.l18",
                "Total tax balance",
                "max(0, ks.k40.l16 - ks.k40.l17)",
                CITE_K40,
                &["ks.k40.l16", "ks.k40.l17"],
                |ctx| (ctx.get_money("ks.k40.l16") - ctx.get_money("ks.k40.l17")).non_negative(),
            )?;

            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ks.k40.l19",
                "Kansas income tax withheld",
                "sum_state_w2_withholding(\"KS\") + sum_state_1099_withholding(\"KS\")",
                CITE_PAYMENTS,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "KS") + sum_state_1099_withholding(ctx, "KS"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.k40.l20",
                "Estimated tax paid",
                "ks.estimated_payments",
                CITE_PAYMENTS,
                &["ks.estimated_payments"],
                |ctx| {
                    ctx.get_money("ks.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.k40.l21",
                "Amount paid with Kansas extension",
                "ks.extension_payments",
                CITE_PAYMENTS,
                &["ks.extension_payments"],
                |ctx| {
                    ctx.get_money("ks.extension_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ks.k40.l22",
                "Refundable portion of Kansas Earned Income Tax Credit",
                "max(0, round_dollars(us.f1040.l27a * 17%) - ks.k40.l16)",
                CITE_CREDITS,
                &[
                    "ks.k40.l16",
                    "us.f1040.l27a",
                    "us.eic.opt_out",
                    "us.filing_status",
                    "ks.residency",
                    "us.taxpayer.ssn_valid_for_employment",
                    "us.spouse.ssn_valid_for_employment",
                ],
                move |ctx| (total_ks_eitc(ctx, p) - ctx.get_money("ks.k40.l16")).non_negative(),
            )?;

            for (line, label) in [
                ("ks.k40.l23", "Refundable food sales / other Schedule K credits"),
                ("ks.k40.l24", "Payments remitted with original return"),
                ("ks.k40.l25", "Pass-through entity tax credit (Form K-9)"),
                ("ks.k40.l26", "Overpayment from original return (amended)"),
            ] {
                money_node(
                    g,
                    line,
                    label,
                    "$0 in Tier 1 (Unsupported if claimed)",
                    CITE_PAYMENTS,
                    &[],
                    |_ctx| Money::ZERO,
                )?;
            }

            money_node(
                g,
                "ks.k40.l27",
                "Total refundable credits and payments",
                "l19 + l20 + l21 + l22 + l23 + l24 + l25 - l26",
                CITE_PAYMENTS,
                &[
                    "ks.k40.l19",
                    "ks.k40.l20",
                    "ks.k40.l21",
                    "ks.k40.l22",
                    "ks.k40.l23",
                    "ks.k40.l24",
                    "ks.k40.l25",
                    "ks.k40.l26",
                ],
                |ctx| {
                    ctx.get_money("ks.k40.l19")
                        + ctx.get_money("ks.k40.l20")
                        + ctx.get_money("ks.k40.l21")
                        + ctx.get_money("ks.k40.l22")
                        + ctx.get_money("ks.k40.l23")
                        + ctx.get_money("ks.k40.l24")
                        + ctx.get_money("ks.k40.l25")
                        - ctx.get_money("ks.k40.l26")
                },
            )?;

            money_node(
                g,
                "ks.k40.l28",
                "Underpayment",
                "max(0, ks.k40.l18 - ks.k40.l27)",
                CITE_PAYMENTS,
                &["ks.k40.l18", "ks.k40.l27"],
                |ctx| (ctx.get_money("ks.k40.l18") - ctx.get_money("ks.k40.l27")).non_negative(),
            )?;

            money_node(
                g,
                "ks.k40.l32",
                "Amount you owe",
                "ks.k40.l28 + donations (l29..l31 = $0 in Tier 1)",
                CITE_PAYMENTS,
                &["ks.k40.l28", "ks.donations.*"],
                |ctx| {
                    let donations: Money = ctx
                        .query("ks.donations.*")
                        .into_iter()
                        .map(|(_, v)| v.as_money().unwrap_or(Money::ZERO).non_negative())
                        .sum::<Money>()
                        .round_dollars();
                    ctx.get_money("ks.k40.l28") + donations
                },
            )?;

            money_node(
                g,
                "ks.k40.l33",
                "Overpayment",
                "max(0, ks.k40.l27 - ks.k40.l18)",
                CITE_PAYMENTS,
                &["ks.k40.l27", "ks.k40.l18"],
                |ctx| (ctx.get_money("ks.k40.l27") - ctx.get_money("ks.k40.l18")).non_negative(),
            )?;

            money_node(
                g,
                "ks.k40.l34",
                "Credit forward to 2026 estimated tax",
                "min(ks.k40.l33, max(0, ks.refund.apply_to_estimated_tax))",
                CITE_PAYMENTS,
                &["ks.k40.l33", "ks.refund.apply_to_estimated_tax"],
                |ctx| {
                    ctx.get_money("ks.k40.l33").min(
                        ctx.get_money("ks.refund.apply_to_estimated_tax")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            )?;

            money_node(
                g,
                "ks.k40.l43",
                "Refund",
                "max(0, ks.k40.l33 - ks.k40.l34 - donations)",
                CITE_PAYMENTS,
                &["ks.k40.l33", "ks.k40.l34", "ks.donations.*"],
                |ctx| {
                    let donations: Money = ctx
                        .query("ks.donations.*")
                        .into_iter()
                        .map(|(_, v)| v.as_money().unwrap_or(Money::ZERO).non_negative())
                        .sum::<Money>()
                        .round_dollars();
                    (ctx.get_money("ks.k40.l33") - ctx.get_money("ks.k40.l34") - donations)
                        .non_negative()
                },
            )?;

            // Form K-40 PDF header, exemption breakdown, and negative-sign checkboxes
            for (suffix, status_matches, label) in [
                ("single", [true, false, false, false, false], "Single"),
                ("mfj", [false, true, false, false, false], "Married filing joint"),
                ("mfs", [false, false, true, false, false], "Married filing separate"),
                ("hoh", [false, false, false, true, true], "Head of household (including QSS)"),
            ] {
                node(
                    g,
                    format!("ks.k40.l0.filing.{suffix}"),
                    format!("Form K-40 filing status checkbox: {label}"),
                    "Matches federal filing status (QSS checks HoH per IP-25 p.6)",
                    CITE_K40,
                    &["us.filing_status"],
                    move |ctx| {
                        let idx = match FilingStatus::from_ctx(ctx) {
                            FilingStatus::Single => 0,
                            FilingStatus::Mfj => 1,
                            FilingStatus::Mfs => 2,
                            FilingStatus::Hoh => 3,
                            FilingStatus::Qss => 4,
                        };
                        Value::Bool(status_matches[idx])
                    },
                )?;
            }

            for (suffix, expected, label) in [
                ("resident", "full_year_resident", "Resident"),
                ("part_year", "part_year_resident", "Part-year resident"),
                ("nonresident", "nonresident", "Nonresident"),
            ] {
                node(
                    g,
                    format!("ks.k40.l0.residency.{suffix}"),
                    format!("Form K-40 residency checkbox: {label}"),
                    format!("ks.residency == \"{expected}\""),
                    CITE_K40,
                    &["ks.residency"],
                    move |ctx| {
                        let actual = ctx.get_str("ks.residency").unwrap_or("full_year_resident");
                        Value::Bool(actual == expected)
                    },
                )?;
            }

            node(
                g,
                "ks.k40.l5.mfj_box",
                "Form K-40 Page 1 MFJ exemption box",
                "FilingStatus == MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == FilingStatus::Mfj),
            )?;
            node(
                g,
                "ks.k40.l5.mfj_count",
                "Form K-40 Page 1 MFJ exemption count (2 if MFJ)",
                "2 if MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                |ctx| {
                    if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        Value::Integer(2)
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.mfj_amount",
                "Form K-40 Page 1 MFJ exemption amount",
                "SB 1 $18,320 if MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                move |ctx| {
                    if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        Value::Money(p.exemptions.mfj)
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.single_other_box",
                "Form K-40 Page 1 Single/MFS/HoH exemption box",
                "FilingStatus != MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                |ctx| Value::Bool(FilingStatus::from_ctx(ctx) != FilingStatus::Mfj),
            )?;
            node(
                g,
                "ks.k40.l5.single_other_count",
                "Form K-40 Page 1 Single/MFS/HoH exemption count (1 if not MFJ)",
                "1 if not MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                |ctx| {
                    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                        Value::Integer(1)
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.single_other_amount",
                "Form K-40 Page 1 Single/MFS/HoH exemption amount",
                "SB 1 $9,160 if not MFJ",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                move |ctx| {
                    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                        Value::Money(p.exemptions.single)
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.hoh_amount",
                "Form K-40 Page 1 Head of Household additional exemption",
                "$2,320 if HoH/QSS",
                CITE_EXEMPTIONS,
                &["us.filing_status"],
                move |ctx| {
                    if FilingStatus::from_ctx(ctx).is_hoh_or_qss() {
                        Value::Money(p.exemptions.hoh_additional)
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.dependent_count",
                "Form K-40 Page 1 dependent exemptions count",
                "us.dependents.count",
                CITE_EXEMPTIONS,
                &["us.dependents.count"],
                |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
            )?;
            money_node(
                g,
                "ks.k40.l5.dependent_amount",
                "Form K-40 Page 1 dependent exemptions amount",
                "$2,320 * total dependents",
                CITE_EXEMPTIONS,
                &["us.dependents.total", "us.dependents.count"],
                move |ctx| {
                    mul_money_i64(
                        p.exemptions.dependent,
                        total_dependents(ctx),
                    )
                },
            )?;
            node(
                g,
                "ks.k40.l5.newborn_count",
                "Form K-40 Page 1 newborn dependent count",
                "Born in 2026 dependent count (when > 0)",
                CITE_EXEMPTIONS,
                &[
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                    "us.person.*.child_for_care_or_hoh_only",
                ],
                |ctx| {
                    let c = count_born_in_2026_dependent_children(ctx);
                    if c > 0 { Value::Integer(c) } else { Value::Absent }
                },
            )?;
            node(
                g,
                "ks.k40.l5.newborn_amount",
                "Form K-40 Page 1 newborn dependent exemption amount",
                "$2,320 * newborn_count (when > 0)",
                CITE_EXEMPTIONS,
                &[
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                    "us.person.*.child_for_care_or_hoh_only",
                ],
                move |ctx| {
                    let c = count_born_in_2026_dependent_children(ctx);
                    if c > 0 {
                        Value::Money(mul_money_i64(p.exemptions.born_in_year_additional, c))
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.stillborn_count",
                "Form K-40 Page 1 stillborn exemption count",
                "ks.stillborn_exemptions (when > 0)",
                CITE_EXEMPTIONS,
                &["ks.stillborn_exemptions"],
                |ctx| {
                    let c = ctx.get_integer("ks.stillborn_exemptions").max(0);
                    if c > 0 { Value::Integer(c) } else { Value::Absent }
                },
            )?;
            node(
                g,
                "ks.k40.l5.stillborn_amount",
                "Form K-40 Page 1 stillborn exemption amount",
                "$2,320 * ks.stillborn_exemptions (when > 0)",
                CITE_EXEMPTIONS,
                &["ks.stillborn_exemptions"],
                move |ctx| {
                    let c = ctx.get_integer("ks.stillborn_exemptions").max(0);
                    if c > 0 {
                        Value::Money(mul_money_i64(p.exemptions.stillborn_additional, c))
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.disabled_vet_count",
                "Form K-40 Page 1 disabled veteran exemption count",
                "ks.disabled_veteran_exemptions (when > 0)",
                CITE_EXEMPTIONS,
                &["ks.disabled_veteran_exemptions"],
                |ctx| {
                    let c = ctx.get_integer("ks.disabled_veteran_exemptions").max(0);
                    if c > 0 { Value::Integer(c) } else { Value::Absent }
                },
            )?;
            node(
                g,
                "ks.k40.l5.disabled_vet_amount",
                "Form K-40 Page 1 disabled veteran exemption amount",
                "$2,320 * ks.disabled_veteran_exemptions (when > 0)",
                CITE_EXEMPTIONS,
                &["ks.disabled_veteran_exemptions"],
                move |ctx| {
                    let c = ctx.get_integer("ks.disabled_veteran_exemptions").max(0);
                    if c > 0 {
                        Value::Money(mul_money_i64(p.exemptions.disabled_veteran_additional, c))
                    } else {
                        Value::Absent
                    }
                },
            )?;
            node(
                g,
                "ks.k40.l5.total_count",
                "Total Kansas exemptions box count",
                "base_count + deps + newborns + stillborn + disabled_vet",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                    "us.person.*.child_for_care_or_hoh_only",
                    "ks.stillborn_exemptions",
                    "ks.disabled_veteran_exemptions",
                ],
                |ctx| {
                    let base = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        2
                    } else {
                        1
                    };
                    let deps = total_dependents(ctx);
                    let newborns = count_born_in_2026_dependent_children(ctx);
                    let stillborn = ctx.get_integer("ks.stillborn_exemptions").max(0);
                    let disabled_vet = ctx.get_integer("ks.disabled_veteran_exemptions").max(0);
                    Value::Integer(base + deps + newborns + stillborn + disabled_vet)
                },
            )?;
            money_node(
                g,
                "ks.k40.l5.total",
                "Total Kansas exemption amount (Form K-40 Page 1)",
                "ks.k40.l5",
                CITE_EXEMPTIONS,
                &["ks.k40.l5"],
                |ctx| ctx.get_money("ks.k40.l5"),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "ks.summary.agi",
                "Kansas AGI",
                "ks.k40.l3",
                CITE_K40,
                &["ks.k40.l3"],
                |ctx| ctx.get_money("ks.k40.l3"),
            )?;

            money_node(
                g,
                "ks.summary.taxable_income",
                "Kansas taxable income",
                "ks.k40.l7",
                CITE_K40,
                &["ks.k40.l7"],
                |ctx| ctx.get_money("ks.k40.l7"),
            )?;

            money_node(
                g,
                "ks.summary.total_tax",
                "Kansas total tax balance",
                "ks.k40.l18",
                CITE_K40,
                &["ks.k40.l18"],
                |ctx| ctx.get_money("ks.k40.l18"),
            )?;

            money_node(
                g,
                "ks.summary.refund_or_owed",
                "Kansas refund (+) or amount owed (-)",
                "ks.k40.l27 - ks.k40.l18",
                CITE_PAYMENTS,
                &["ks.k40.l27", "ks.k40.l18"],
                |ctx| ctx.get_money("ks.k40.l27") - ctx.get_money("ks.k40.l18"),
            )?;

            // Scope gate
            node(
                g,
                "ks.scope",
                "Kansas Tier 2 scope gate",
                "Validates residency values, mixed spousal residency, local intangibles tax, Schedule A itemizing, out-of-scope Schedule S/K/Form 4972 items, and ks.unsupported.*",
                CITE_SCOPE,
                &[
                    "ks.residency",
                    "ks.nr.joint_mixed_residency",
                    "ks.local_tax_applicable",
                    "us.filing_status",
                    "us.spouse.itemizes_separate",
                    "ks.itemized_deductions",
                    "ks.k40.itemizes",
                    "ks.other_additions",
                    "ks.other_subtractions",
                    "ks.lump_sum_distribution_tax",
                    "ks.other_credits_claimed",
                    "ks.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ks.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            format!("Unrecognized Kansas residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["ks.residency".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("ks.nr.joint_mixed_residency") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas joint return with one resident spouse and one nonresident spouse (combined resident-period + Schedule S Part B) is outside Tier 2 scope",
                            vec!["ks.nr.joint_mixed_residency".to_string()],
                            Some(CITE_PART_B.to_string()),
                        );
                    }

                    if ctx.get_bool("ks.local_tax_applicable") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas local intangibles tax (Form 200) is administered locally outside Form K-40 Tier 1 scope",
                            vec!["ks.local_tax_applicable".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if (FilingStatus::from_ctx(ctx) == FilingStatus::Mfs
                        && ctx.get_bool("us.spouse.itemizes_separate"))
                        || ctx.get_money("ks.itemized_deductions") > Money::ZERO
                        || ctx.get_bool("ks.k40.itemizes")
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas Schedule A itemized deductions (Form K-40 Line 4) are outside Tier 1 scope",
                            vec!["ks.k40.l4".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("ks.other_additions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas Schedule S Part A additions A3-A8 are outside Tier 1 scope",
                            vec!["ks.schs.a9".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("ks.other_subtractions") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas Schedule S Part A subtractions A15-A25 are outside Tier 1 scope",
                            vec!["ks.schs.a26".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_money("ks.lump_sum_distribution_tax") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas tax on lump-sum distributions (Form 4972, Form K-40 Line 11) is outside Tier 1 scope",
                            vec!["ks.k40.l11".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("ks.other_credits_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas Schedule K / Form K-9 credits (Form K-40 Lines 15, 23, 25, including TY2026-2028 Notice 26-06 Gun & Ammunition Storage credit) are outside Tier 1 scope",
                            vec!["ks.k40.l15".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("ks.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Kansas Tier 1 scope"),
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
        register_tier1_resident_interview(registry, "ks", "Kansas", CITE_K40, true);
        register_tier2_ostc_interview(registry, "ks", "Kansas", CITE_OSTC);

        fn is_py_or_nr(g: &Graph) -> bool {
            matches!(
                g.get_value("ks.residency").as_str().map(str::trim),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_py_or_nr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ks.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_part_year_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ks.residency").as_str().map(str::trim) == Some("part_year_resident")
                && is_ostc_claimed(g)
        }
        fn is_foreign_ostc_claimed(g: &Graph) -> bool {
            is_ostc_claimed(g) && g.get_value("ks.ostc.is_foreign").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ks.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "ks",
                "Filing jointly with one Kansas resident spouse and one nonresident spouse",
            )
            .with_topic("state_nonresident")
            .with_help("Mixed spousal residency joint returns requiring combined resident-period and Kansas-source Part B allocation are outside Tier 2 scope.")
            .with_condition(is_pynr_mfj)
            .with_citation(CITE_PART_B),
        );

        for (fact, label, help) in [
            (
                "ks.schs.ks_wages",
                "Kansas-source W-2 wages (Schedule S Line B1 Col B)",
                "Override for Kansas-source W-2 wages; defaults to KS W-2 Box 16 wages (or federal Line 1z for part-year residents when no W-2 state codes are present).",
            ),
            (
                "ks.schs.ks_other_income",
                "Kansas-source non-wage income (Schedule S Lines B2-B11 Col B)",
                "Signed Kansas-source interest, dividends, business/rental income, and income received while a Kansas resident.",
            ),
            (
                "ks.schs.ks_adjustments",
                "Federal adjustments attributable to Kansas income (Schedule S Line B18)",
                "Portion of federal Schedule 1 adjustments attributable to Kansas-source income.",
            ),
            (
                "ks.schs.ks_modifications",
                "Net Schedule S Part A modifications for Kansas income (Schedule S Line B20)",
                "Signed net Part A additions minus subtractions applicable to Kansas-source income.",
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, QuestionKind::Money, "ks", label)
                    .with_topic("state_nonresident")
                    .with_help(help)
                    .with_condition(is_py_or_nr)
                    .with_citation(CITE_PART_B),
            );
        }

        registry.register_question(
            QuestionDef::new(
                "ks.ostc.other_state_total_income",
                QuestionKind::Money,
                "ks",
                "Other state's adjusted source income (Part-Year Line 13 Worksheet Line 3)",
            )
            .with_topic("state_credits")
            .with_help("Part-year residents only: total income taxed by the other state (defaults to ks.ostc.qualifying_income if omitted).")
            .with_condition(is_part_year_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "ks.ostc.is_local_tax",
                QuestionKind::Bool,
                "ks",
                "Tax was paid to a local political subdivision of another state",
            )
            .with_topic("state_credits")
            .with_help("Kansas Form K-40 Line 13 allows income tax paid to a local political subdivision of another state.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "ks.ostc.is_foreign",
                QuestionKind::Bool,
                "ks",
                "Tax was paid to a foreign country or political subdivision thereof",
            )
            .with_topic("state_credits")
            .with_help("Kansas Form K-40 Line 13 allows foreign income taxes net of any federal Foreign Tax Credit, unless claimed as a federal itemized deduction.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "ks.ostc.fed_foreign_tax_credit",
                QuestionKind::Money,
                "ks",
                "Federal Foreign Tax Credit allowed on federal return",
            )
            .with_topic("state_credits")
            .with_help(
                "Subtracted from foreign tax paid on the Kansas Worksheet for Foreign Tax Credit.",
            )
            .with_condition(is_foreign_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "ks.ostc.foreign_tax_itemized_deduction",
                QuestionKind::Bool,
                "ks",
                "Foreign tax was claimed as a federal itemized deduction",
            )
            .with_topic("state_credits")
            .with_help("If foreign tax was deducted on federal Schedule A instead of claimed for federal FTC, Kansas Line 13 credit is $0.")
            .with_condition(is_foreign_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        for (fact, kind, label, help, cite) in [
            (
                "ks.extension_payments",
                QuestionKind::Money,
                "Amount paid with Kansas extension",
                "Tax paid with a Kansas extension request (Form K-40 Line 21).",
                CITE_PAYMENTS,
            ),
            (
                "ks.oos_muni_interest",
                QuestionKind::Money,
                "Non-Kansas state and municipal bond interest",
                "Interest from bonds issued by states or political subdivisions outside Kansas not exempt under Kansas law (Schedule S Line A1).",
                CITE_SCHS,
            ),
            (
                "ks.kpers_contributions",
                QuestionKind::Money,
                "KPERS employee contributions shown on W-2",
                "Employee contributions to Kansas Public Employees Retirement System added back on Schedule S Line A2.",
                CITE_SCHS,
            ),
            (
                "ks.exempt_pension",
                QuestionKind::Money,
                "Exempt KPERS, federal, military, or railroad retirement benefits",
                "Qualifying public retirement benefits (KPERS, CSRS/FERS, TSP, military, RRB, Kansas Regents/Washburn) subtracted on Schedule S Line A14.",
                CITE_SCHS,
            ),
            (
                "ks.kpers_lump_sum_rollover",
                QuestionKind::Money,
                "KPERS lump-sum rollover distributions",
                "Qualifying KPERS lump-sum rollover amounts subtracted on Schedule S Line A11.",
                CITE_SCHS,
            ),
            (
                "ks.stillborn_exemptions",
                QuestionKind::Count,
                "Qualifying 2026 stillbirths with certificate",
                "Additional $2,320 Kansas exemption per qualifying 2026 stillbirth (Form K-40 p.1).",
                CITE_EXEMPTIONS,
            ),
            (
                "ks.disabled_veteran_exemptions",
                QuestionKind::Count,
                "100% permanently VA-rated disabled veterans",
                "Additional $2,320 Kansas exemption per 100% permanently VA-rated service-connected disabled veteran (Form K-40 p.1).",
                CITE_EXEMPTIONS,
            ),
            (
                "ks.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Kansas overpayment applied to 2027 estimated tax",
                "Portion of your 2026 Kansas overpayment to credit forward to 2027 estimated tax (Form K-40 Line 34).",
                CITE_PAYMENTS,
            ),
            (
                "ks.itemized_deductions",
                QuestionKind::Money,
                "Kansas Schedule A itemized deductions",
                "Leave blank or $0 to use the Kansas standard deduction; non-zero itemized deductions trigger an out-of-scope diagnostic.",
                CITE_SCOPE,
            ),
            (
                "ks.k40.itemizes",
                QuestionKind::Bool,
                "Electing to itemize deductions on Kansas Schedule A",
                "Kansas itemized deductions (Form K-40 Line 4) are outside Tier 1 scope.",
                CITE_SCOPE,
            ),
            (
                "ks.other_additions",
                QuestionKind::Money,
                "Other Kansas Schedule S additions (Lines A3-A8)",
                "Out-of-scope Schedule S Part A additions.",
                CITE_SCOPE,
            ),
            (
                "ks.other_subtractions",
                QuestionKind::Money,
                "Other Kansas Schedule S subtractions (Lines A15-A25)",
                "Out-of-scope Schedule S Part A subtractions.",
                CITE_SCOPE,
            ),
            (
                "ks.lump_sum_distribution_tax",
                QuestionKind::Money,
                "Kansas tax on lump-sum distributions (Form 4972, Line 11)",
                "Out-of-scope Form 4972 lump-sum distribution tax.",
                CITE_SCOPE,
            ),
            (
                "ks.other_credits_claimed",
                QuestionKind::Bool,
                "Claiming other Kansas Schedule K or Form K-9 credits",
                "Schedule K and Form K-9 credits are outside Tier 1 scope.",
                CITE_SCOPE,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ks", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Kansas TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Kansas2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ks", module().as_ref());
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
        assert_eq!(p.tax_brackets.single.len(), 2);
        assert_eq!(p.tax_brackets.mfj.len(), 2);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(3_605));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(8_240));
        assert_eq!(p.standard_deduction.mfs, Money::from_dollars(4_120));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(6_180));
        assert_eq!(p.exemptions.single, Money::from_dollars(9_160));
        assert_eq!(p.exemptions.mfj, Money::from_dollars(18_320));
        assert_eq!(p.exemptions.dependent, Money::from_dollars(2_320));
        assert_eq!(p.credits.ks_eitc_rate, Rate::percent("17").unwrap());
        assert_eq!(
            p.credits.child_dependent_care_rate,
            Rate::percent("50").unwrap()
        );

        let bad = PARAMS_TOML.replace("zero_tax_max", "min_zero_tax");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_worksheet_monotonicity_and_boundaries() {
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
                let tax = compute_ks_tax(p, status, Money::from_dollars(ti_dollars));
                assert!(
                    tax >= prev,
                    "monotonicity violation for {status:?} at ${ti_dollars}: {prev} -> {tax}"
                );
                prev = tax;
            }
        }
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Single, Money::from_dollars(25)),
            Money::ZERO
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Single, Money::from_dollars(26)),
            Money::from_dollars(2)
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Mfj, Money::from_dollars(1_075)),
            Money::from_dollars(56)
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Single, Money::from_dollars(36_375)),
            Money::from_dollars(1_942)
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Single, Money::from_dollars(47_275)),
            Money::from_dollars(2_551)
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Hoh, Money::from_dollars(66_025)),
            Money::from_dollars(3_597)
        );
        assert_eq!(
            compute_ks_tax(p, FilingStatus::Mfj, Money::from_dollars(200_000)),
            Money::from_dollars(10_985)
        );
    }

    #[test]
    fn newborn_stillborn_disabled_vet_and_care_credit_rules() {
        let (mut g, _) = crate::cached_fed_state_graph("ks", module().as_ref());
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.dob",
            Value::Date("1990-01-01".parse().unwrap()),
        );
        g.set_value("us.spouse.dob", Value::Date("1991-01-01".parse().unwrap()));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.person.0.relationship", Value::Text("son".into()));
        g.set_value(
            "us.person.0.dob",
            Value::Date("2026-03-15".parse().unwrap()),
        );
        g.set_value("us.person.0.citizenship", Value::Text("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.0.gross_income", Value::Money(Money::ZERO));
        g.set_value(
            "us.person.0.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );
        g.set_value("ks.disabled_veteran_exemptions", Value::Integer(1));
        g.set_value("ks.stillborn_exemptions", Value::Integer(1));
        g.recompute_all();

        // $18,320 + $2,320 (dep) + $2,320 (2026 newborn) + $2,320 (stillborn) + $2,320 (vet) = $27,600
        assert_eq!(
            g.get_value("ks.k40.l5").as_money(),
            Some(Money::from_dollars(27_600))
        );

        // Verify 50% Child & Dependent Care Credit (Line 14) on standalone state graph
        let mut g_care = Graph::new();
        module().register_rules(&mut g_care).unwrap();
        g_care.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_care.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g_care.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        g_care.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g_care.set_value("us.f2441.l11", Value::Money(Money::from_dollars(1_200)));
        g_care.recompute_all();
        assert_eq!(
            g_care.get_value("ks.k40.l14").as_money(),
            Some(Money::from_dollars(600))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_kpers() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-senior-ss-kpers.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-high-earner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_gun_storage_credit_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-gun-storage-credit-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["ks.k40.l15".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_resident_ostc_mo() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-resident-ostc-mo.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_ostc_mo() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-part-year-ostc-mo.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_nonresident_mixed_w2_no_reciprocity() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-nonresident-mixed-w2-no-reciprocity.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_nonresident_partb_credits_zero() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ks/ks-nonresident-partb-credits-zero.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    fn setup_graph() -> Graph {
        crate::cached_fed_state_graph("ks", module().as_ref()).0
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn form_required_and_export_cover_match_k40_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("k40", &graph), Some(false));
        assert_eq!(m.form_required("ks.k40", &graph), Some(false));
        assert_eq!(m.form_required("schs", &graph), Some(false));
        assert_eq!(m.form_required("ks.ostc", &graph), Some(false));

        let cover_zero = m.export_cover(&graph).unwrap();
        assert_eq!(
            cover_zero.mailing_address,
            vec![
                "Individual Income Tax",
                "Kansas Department of Revenue",
                "PO Box 750260",
                "Topeka, KS 66699-0260",
            ]
        );
        assert!(
            !cover_zero
                .attachments
                .iter()
                .any(|a| a.contains("Form K-40V"))
        );

        let mut due_graph = Graph::new();
        m.register_rules(&mut due_graph).unwrap();
        due_graph.set_value("us.filing_status", Value::Text("single".into()));
        due_graph.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(50_000)));
        due_graph.recompute_all();
        let cover_due = m.export_cover(&due_graph).unwrap();
        assert_eq!(cover_due.mailing_address, cover_zero.mailing_address);
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|a| a.contains("Form K-40V"))
        );
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for expected in ["ks.k40", "ks.schs", "ks.ostc"] {
            assert!(
                form_ids.contains(&expected.to_string()),
                "missing form {expected}"
            );
            assert_eq!(m.form_required(expected, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ks.residency",
            "ks.nr.joint_mixed_residency",
            "ks.schs.ks_wages",
            "ks.schs.ks_other_income",
            "ks.schs.ks_adjustments",
            "ks.schs.ks_modifications",
            "ks.other_state_credit_claimed",
            "ks.ostc.other_state",
            "ks.ostc.qualifying_income",
            "ks.ostc.other_state_total_income",
            "ks.ostc.tax_paid",
            "ks.ostc.is_local_tax",
            "ks.ostc.is_foreign",
            "ks.ostc.fed_foreign_tax_credit",
            "ks.ostc.foreign_tax_itemized_deduction",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ks.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ks"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ks.schs.ks_wages"));
        assert!(!fy_facts.contains(&"ks.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"ks.ostc.is_local_tax"));
        assert!(!fy_facts.contains(&"ks.ostc.other_state_total_income"));

        g.set_value("ks.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("ks"), &g).unwrap();
        for q in &nr_page.questions {
            if matches!(
                q.fact.as_str(),
                "ks.nr.joint_mixed_residency"
                    | "ks.schs.ks_wages"
                    | "ks.schs.ks_other_income"
                    | "ks.schs.ks_adjustments"
                    | "ks.schs.ks_modifications"
            ) {
                assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
            }
        }
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ks.nr.joint_mixed_residency"));
        assert!(nr_facts.contains(&"ks.schs.ks_wages"));
        assert!(!nr_facts.contains(&"ks.ostc.other_state_total_income"));

        g.set_value("ks.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ks.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ks.ostc.is_foreign", Value::Bool(true));
        let py_page = reg.get_page(Some("ks"), &g).unwrap();
        let py_facts: Vec<&str> = py_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(py_facts.contains(&"ks.ostc.other_state_total_income"));
        assert!(py_facts.contains(&"ks.ostc.is_local_tax"));
        assert!(py_facts.contains(&"ks.ostc.is_foreign"));
        assert!(py_facts.contains(&"ks.ostc.fed_foreign_tax_credit"));
        assert!(py_facts.contains(&"ks.ostc.foreign_tax_itemized_deduction"));
        for q in &py_page.questions {
            if q.fact.starts_with("ks.ostc.") {
                assert_eq!(q.topic.as_deref(), Some("state_credits"));
            }
        }
    }

    #[test]
    fn phase2_worked_examples_and_rate_precision() {
        // Example 1: KS Nonresident (zero KS source) — Single, TX W-2 $100k
        let mut g1 = setup_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ks.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("ks.k40.l3").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("ks.k40.l7").as_money(), Some(d(87_235)));
        assert_eq!(g1.get_value("ks.k40.l8").as_money(), Some(d(4_780)));
        assert_eq!(g1.get_value("ks.schs.b21").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ks.schs.b23").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ks.k40.l9").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ks.k40.l10").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ks.k40.l12").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("ks.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Example 2: KS Nonresident (mixed MO $60k + KS $40k, $1,500 KS wh, no reciprocity)
        let mut g2 = setup_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ks.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("MO".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box15", Value::Text("KS".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(d(1_500)));
        assert_eq!(g2.get_value("ks.schs.b21").as_money(), Some(d(40_000)));
        assert_eq!(
            g2.get_value("ks.schs.b23").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(
            g2.get_value("ks.k40.l9").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(g2.get_value("ks.k40.l10").as_money(), Some(d(1_912)));
        assert_eq!(g2.get_value("ks.k40.l12").as_money(), Some(d(1_912)));
        assert_eq!(
            g2.get_value("ks.summary.refund_or_owed").as_money(),
            Some(d(-412))
        );

        // Example 3: KS Part-Year Resident + Line 13 (MO)
        let mut g3 = setup_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ks.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g3.set_value("us.w2.0.box15", Value::Text("KS".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.1.box15", Value::Text("MO".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        g3.set_value("ks.schs.ks_wages", Value::Money(d(60_000)));
        g3.set_value("ks.other_state_credit_claimed", Value::Bool(true));
        g3.set_value("ks.ostc.other_state", Value::Text("MO".into()));
        g3.set_value("ks.ostc.qualifying_income", Value::Money(d(20_000)));
        g3.set_value("ks.ostc.other_state_total_income", Value::Money(d(60_000)));
        g3.set_value("ks.ostc.tax_paid", Value::Money(d(2_400)));
        assert_eq!(
            g3.get_value("ks.schs.b23").as_rate(),
            Some(Rate::decimal("0.600000").unwrap())
        );
        assert_eq!(g3.get_value("ks.k40.l10").as_money(), Some(d(2_868)));
        assert_eq!(
            g3.get_value("ks.ostc.other_state_ratio").as_rate(),
            Some(Rate::decimal("0.333333").unwrap())
        );
        assert_eq!(
            g3.get_value("ks.ostc.attributable_other_tax").as_money(),
            Some(d(800))
        );
        assert_eq!(
            g3.get_value("ks.ostc.ks_ratio").as_rate(),
            Some(Rate::decimal("0.333333").unwrap())
        );
        assert_eq!(g3.get_value("ks.ostc.max_credit").as_money(), Some(d(956)));
        assert_eq!(g3.get_value("ks.k40.l13").as_money(), Some(d(800)));
        assert_eq!(g3.get_value("ks.k40.l16").as_money(), Some(d(2_068)));
        assert_eq!(
            g3.get_value("ks.summary.total_tax").as_money(),
            Some(d(2_068))
        );

        // Example 4: KS Full-Year Resident Line 13 (MO)
        let mut g4 = setup_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g4.set_value("us.w2.0.box15", Value::Text("KS".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g4.set_value("us.w2.1.box15", Value::Text("MO".into()));
        g4.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g4.set_value("ks.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ks.ostc.other_state", Value::Text("MO".into()));
        g4.set_value("ks.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ks.ostc.tax_paid", Value::Money(d(1_900)));
        assert_eq!(
            g4.get_value("ks.ostc.other_state_ratio").as_rate(),
            Some(Rate::ONE)
        );
        assert_eq!(
            g4.get_value("ks.ostc.ks_ratio").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(
            g4.get_value("ks.ostc.max_credit").as_money(),
            Some(d(1_912))
        );
        assert_eq!(g4.get_value("ks.k40.l13").as_money(), Some(d(1_900)));
        assert_eq!(
            g4.get_value("ks.summary.total_tax").as_money(),
            Some(d(2_880))
        );

        // Example 5: KS Nonresident > $100k Brackets ($120k KAGI, $40k KS)
        let mut g5 = setup_graph();
        g5.set_value("us.filing_status", Value::Enum("single".into()));
        g5.set_value("ks.residency", Value::Enum("nonresident".into()));
        g5.set_value("us.w2.0.box1", Value::Money(d(80_000)));
        g5.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g5.set_value("us.w2.0.box16", Value::Money(d(80_000)));
        g5.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g5.set_value("us.w2.1.box15", Value::Text("KS".into()));
        g5.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        assert_eq!(g5.get_value("ks.k40.l7").as_money(), Some(d(107_235)));
        assert_eq!(g5.get_value("ks.k40.l8").as_money(), Some(d(5_896)));
        assert_eq!(
            g5.get_value("ks.schs.b23").as_rate(),
            Some(Rate::decimal("0.333333").unwrap())
        );
        assert_eq!(g5.get_value("ks.k40.l10").as_money(), Some(d(1_965)));
        assert_eq!(
            g5.get_value("ks.summary.total_tax").as_money(),
            Some(d(1_965))
        );
    }

    #[test]
    fn part_b_edge_ratios_py_fallbacks_and_credit_zeroing() {
        // Out-of-state loss makes b22 <= 0 while b21 > 0 -> b23 = 1.000000
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ks.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("KS".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g.set_value("us.sch1.other_income", Value::Money(d(-60_000)));
        assert_eq!(g.get_value("ks.schs.b21").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("ks.schs.b22").as_money(), Some(d(-20_000)));
        assert_eq!(g.get_value("ks.schs.b23").as_rate(), Some(Rate::ONE));

        // Negative KS source income -> b23 = 0.000000, tax = $0
        g.set_value("us.sch1.other_income", Value::Money(Money::ZERO));
        g.set_value("ks.schs.ks_other_income", Value::Money(d(-50_000)));
        assert_eq!(g.get_value("ks.schs.b21").as_money(), Some(d(-10_000)));
        assert_eq!(g.get_value("ks.schs.b23").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ks.k40.l10").as_money(), Some(Money::ZERO));

        // Part-year fallback to us.f1040.l1z when no W-2 state codes exist, plus adjustments/mods
        let mut g_py = setup_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("ks.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.w2.0.box1", Value::Money(d(50_000)));
        g_py.set_value("ks.schs.ks_other_income", Value::Money(d(10_000)));
        g_py.set_value("ks.schs.ks_adjustments", Value::Money(d(3_000)));
        g_py.set_value("ks.schs.ks_modifications", Value::Money(d(-2_000)));
        assert_eq!(g_py.get_value("ks.schs.b12").as_money(), Some(d(60_000)));
        assert_eq!(g_py.get_value("ks.schs.b18").as_money(), Some(d(3_000)));
        assert_eq!(g_py.get_value("ks.schs.b19").as_money(), Some(d(57_000)));
        assert_eq!(g_py.get_value("ks.schs.b20").as_money(), Some(d(-2_000)));
        assert_eq!(g_py.get_value("ks.schs.b21").as_money(), Some(d(55_000)));

        // Resident-only Line 14 CDCTC & Lines 17/22 EITC zero out for PY and NR
        let mut g_cred = Graph::new();
        module().register_rules(&mut g_cred).unwrap();
        g_cred.set_value("us.filing_status", Value::Enum("single".into()));
        g_cred.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g_cred.set_value("us.f2441.l11", Value::Money(d(1_000)));
        g_cred.set_value("us.f1040.l27a", Value::Money(d(2_000)));
        g_cred.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g_cred.recompute_all();
        assert_eq!(g_cred.get_value("ks.k40.l14").as_money(), Some(d(500)));
        assert_eq!(g_cred.get_value("ks.k40.l22").as_money(), Some(d(340)));

        for res in ["part_year_resident", "nonresident"] {
            g_cred.set_value("ks.residency", Value::Enum(res.into()));
            assert_eq!(g_cred.get_value("ks.k40.l14").as_money(), Some(Money::ZERO));
            assert_eq!(g_cred.get_value("ks.k40.l17").as_money(), Some(Money::ZERO));
            assert_eq!(g_cred.get_value("ks.k40.l22").as_money(), Some(Money::ZERO));
        }

        // Verify no interstate wage reciprocity with MO
        assert!(!t4a_states_common::is_wage_reciprocal("ks", "mo"));
    }

    #[test]
    fn ostc_eligibility_local_foreign_territories_and_scope_guards() {
        let mut g = setup_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("KS".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("MO".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("ks.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ks.ostc.other_state", Value::Text("MO".into()));
        g.set_value("ks.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ks.ostc.tax_paid", Value::Money(d(2_000)));

        // Nonresident claiming OSTC -> Error + $0
        g.set_value("ks.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ks.other_state_credit_claimed")
        }));

        // No-tax state (TX) without local/foreign -> Error + $0
        g.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ks.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ks.ostc.other_state")
        }));

        // Self-state (KS) -> Error + $0
        g.set_value("ks.ostc.other_state", Value::Text("KS".into()));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ks.ostc.other_state")
        }));

        // Local political subdivision of another state (e.g. OH city tax) -> ALLOWED
        g.set_value("ks.ostc.other_state", Value::Text("OH".into()));
        g.set_value("ks.ostc.is_local_tax", Value::Bool(true));
        g.set_value("ks.ostc.tax_paid", Value::Money(d(1_000)));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(d(1_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // U.S. territory (PR) -> ALLOWED
        g.set_value("ks.ostc.is_local_tax", Value::Bool(false));
        g.set_value("ks.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(d(1_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Foreign tax -> ALLOWED net of federal FTC; $0 + Warning if claimed as itemized deduction
        g.set_value("ks.ostc.other_state", Value::Text("FOREIGN".into()));
        g.set_value("ks.ostc.is_foreign", Value::Bool(true));
        g.set_value("ks.ostc.tax_paid", Value::Money(d(2_000)));
        g.set_value("ks.ostc.fed_foreign_tax_credit", Value::Money(d(750)));
        assert_eq!(
            g.get_value("ks.ostc.eligible_tax_paid").as_money(),
            Some(d(1_250))
        );
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(d(1_250)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        g.set_value("ks.ostc.foreign_tax_itemized_deduction", Value::Bool(true));
        assert_eq!(g.get_value("ks.k40.l13").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Warning
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ks.ostc.foreign_tax_itemized_deduction")
        }));
        g.set_value("ks.ostc.foreign_tax_itemized_deduction", Value::Bool(false));
        g.set_value("ks.ostc.is_foreign", Value::Bool(false));
        g.set_value("ks.other_state_credit_claimed", Value::Bool(false));

        // Joint mixed spousal residency & unrecognized residency emit Unsupported
        g.set_value("ks.nr.joint_mixed_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ks.nr.joint_mixed_residency")
        }));
        g.set_value("ks.nr.joint_mixed_residency", Value::Bool(false));

        g.set_value("ks.residency", Value::Enum("unsupported_test".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "ks.residency")
        }));
    }

    #[test]
    fn tier2_conformance_invariants_and_incremental_parity() {
        // 1. Zero-source nonresident ($100k TX W-2) -> $0 tax, zero Error/Unsupported
        let mut nr_zero = setup_graph();
        nr_zero.set_value("us.filing_status", Value::Enum("single".into()));
        nr_zero.set_value("us.eic.opt_out", Value::Bool(true));
        nr_zero.set_value("ks.residency", Value::Enum("nonresident".into()));
        nr_zero.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        nr_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        nr_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            nr_zero.get_value("ks.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !nr_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 2-4. Full-source NR, PY transition, Resident OSTC NY, and incremental vs cold parity
        let mut live = setup_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("us.eic.opt_out", Value::Bool(true));
        live.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("KS".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let assert_parity = |g: &Graph, label: &str| {
            let mut cold = g.clone();
            cold.recompute_all();
            assert_eq!(g.values(), cold.values(), "values parity failed at {label}");
            assert_eq!(
                g.get_diagnostics(),
                cold.get_diagnostics(),
                "diags parity failed at {label}"
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
                "unexpected blocker at {label}: {:?}",
                g.get_diagnostics()
            );
        };

        assert_parity(&live, "full_year baseline");
        let resident_tax = live.get_value("ks.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        live.set_value("ks.residency", Value::Enum("nonresident".into()));
        assert_parity(&live, "full-source nonresident");
        let nr_full_tax = live.get_value("ks.summary.total_tax").as_money().unwrap();
        assert!(nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax);

        live.set_value("ks.residency", Value::Enum("part_year_resident".into()));
        assert_parity(&live, "part-year transition");

        live.set_value("ks.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ks.other_state_credit_claimed", Value::Bool(true));
        live.set_value("ks.ostc.other_state", Value::Text("NY".into()));
        live.set_value("ks.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("ks.ostc.tax_paid", Value::Money(d(3_000)));
        assert_parity(&live, "resident ostc NY");
        let net_with_ostc = live.get_value("ks.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        live.set_value("ks.other_state_credit_claimed", Value::Bool(false));
        assert_parity(&live, "ostc cleared");
        assert_eq!(
            live.get_value("ks.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }
}
