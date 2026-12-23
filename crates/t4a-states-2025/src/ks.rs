//! Kansas tax year 2025 module (`ks` — Form K-40 & Schedule S, full-year resident Tier 1).
//!
//! Implements Tier 1 full-year resident Kansas individual income tax
//! (`StateTaxRegime::Progressive`) per `research/specs/2025/ks/resident.md` and
//! `crates/t4a-states-2025/params/ks.toml`:
//! - Federal AGI starting point (`us.f1040.l11a` -> Form K-40 Line 1)
//! - Schedule S Part A additions (`A1` non-Kansas state/muni bond interest, `A2` KPERS employee
//!   contributions) and subtractions (`A10` 100% Social Security regardless of AGI per 2024 SB 1,
//!   `A11` KPERS lump-sum rollovers, `A12` U.S. government obligations interest, `A13` state/local
//!   income tax refund in FAGI, `A14` exempt KPERS / federal / military / RRB / Regents retirement)
//! - Kansas standard deduction (`$3,605` Single, `$8,240` MFJ, `$4,120` MFS, `$6,180` HoH/QSS, plus
//!   `$850` / `$700` per 65+ or blind box)
//! - 2024 SB 1 personal exemptions (`$18,320` MFJ, `$9,160` Single/MFS/HoH/QSS, `+$2,320` HoH/QSS,
//!   `+$2,320` per dependent, `+$2,320` per 2025 newborn / stillbirth / 100% VA disabled veteran)
//! - 2024 SB 1 two-bracket progressive schedule (`5.20%` / `5.58%`; Tax Table `<= $100,000` and
//!   Tax Computation Worksheet `> $100,000`)
//! - 50% resident Child and Dependent Care Credit (`Line 14`) and 17% Kansas Earned Income Tax
//!   Credit (`Line 17` nonrefundable + `Line 22` refundable excess)
//! - Kansas W-2 / 1099 / W-2G withholding (`Line 19`), estimated/extension payments (`Lines 20–21`),
//!   voluntary checkoffs (`Lines 35–42`), balance due / overpayment / refund, and explicit
//!   `Unsupported` scope gates (`ks.scope`).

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

/// The Kansas TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ks.toml");

const AGED_BORN_BEFORE: &str = "1961-01-02";

const CITE_K40: &str = "ksdor.k40.2025 pp.1-2; ksdor.ip25.2025 pp.6-9";
const CITE_SCHS: &str =
    "ksdor.schs.2025 p.1 Lines A1-A27; ksdor.ip25.2025 pp.11-12; ksleg.ksa79_32_117.2025";
const CITE_STD_DED: &str =
    "ksdor.k40.2025 p.2 Line 4; ksdor.ip25.2025 p.6; ksleg.ksa79_32_119.2025";
const CITE_EXEMPTIONS: &str =
    "ksdor.k40.2025 pp.1-2 Line 5; ksdor.ip25.2025 p.6; ksleg.ksa79_32_121.2025";
const CITE_TAX: &str =
    "ksdor.k40.2025 p.2 Line 8; ksdor.ip25.2025 pp.7, 27-34; ksleg.ksa79_32_110.2025";
const CITE_CREDITS: &str =
    "ksdor.k40.2025 p.2 Lines 14, 17, 22; ksdor.ip25.2025 p.8; ksleg.ksa79_32_205.2025";
const CITE_PAYMENTS: &str = "ksdor.k40.2025 p.2 Lines 19-43; ksdor.ip25.2025 pp.8-9";
const CITE_SCOPE: &str =
    "ksdor.k40.2025; ksdor.schs.2025; ksdor.scha.2025; ksdor.ip25.2025 pp.6-12";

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

/// Verified TY2025 Kansas tax parameters from `params/ks.toml`.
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

fn has_resident_credit_ssns(ctx: &EvalContext, status: FilingStatus) -> bool {
    let res = ctx.get_str("ks.residency");
    if !matches!(res, None | Some("" | "full_year_resident")) {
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

fn count_born_in_2025_dependent_children(ctx: &EvalContext) -> i64 {
    let total_deps = ctx.get_integer("us.dependents.count").max(0);
    if total_deps == 0 {
        return 0;
    }
    let mut count = 0i64;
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
        if matches!(rel, "son" | "daughter" | "stepchild" | "foster_child")
            && ctx
                .get_date(&format!("us.person.{i}.dob"))
                .is_some_and(|dob| dob.year == 2025)
        {
            count += 1;
        }
    }
    count.min(total_deps)
}

/// Evaluates Kansas income tax using the 2025 Kansas Tax Table (`<= $100,000`) and
/// SB 1 2-bracket schedule (`> $100,000`).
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

/// Kansas TY2025 [`StateModule`] (`Form K-40` and `Schedule S` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Kansas2025;

impl StateModule for Kansas2025 {
    fn state_code(&self) -> &str {
        "ks"
    }

    fn display_name(&self) -> &str {
        "Kansas"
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
        Some("ks.k40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ks.k40", "Form K-40 — Kansas Individual Income Tax Return"),
            StateFormMeta::new("ks.schs", "Schedule S — Kansas Supplemental Schedule"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ks.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ks.summary.refund_or_owed".to_string()),
            agi_line: Some("ks.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "k40" | "ks.k40" => Some(true),
            "schs" | "ks.schs" => {
                Some(m("ks.schs.a9") != Money::ZERO || m("ks.schs.a26") != Money::ZERO)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ks.k40.l32")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ksdor.ip25.2025 p.4 ("Where to File") & ksdor.k40.2025 p.1
        let mailing_address = vec![
            "Individual Income Tax".into(),
            "Kansas Department of Revenue".into(),
            "PO Box 750260".into(),
            "Topeka, KS 66699-0260".into(),
        ];
        // ksdor.ip25.2025 pp.4, 8-10 ("Mailing your return", "Your Federal Return") & ksdor.k40.2025 p.2
        let mut attachments = vec![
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
                "us.f1040.l11a",
                CITE_K40,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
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
                "SB 1 base ($18,320 MFJ / $9,160 other) + $2,320 HoH/QSS + $2,320 * (dependents + 2025 newborns + stillborn + disabled veterans)",
                CITE_EXEMPTIONS,
                &[
                    "us.filing_status",
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*.ctc",
                    "us.f1040.l0.dependent.*.odc",
                    "us.f1040.l0.dependent.*.lived",
                    "us.person.*.relationship",
                    "us.person.*.dob",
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
                    let deps = ctx.get_integer("us.dependents.count").max(0);
                    let newborns = count_born_in_2025_dependent_children(ctx);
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
                "2025 Kansas Tax Table (<= $100,000) or SB 1 5.20%/5.58% Tax Computation Worksheet (> $100,000)",
                CITE_TAX,
                &["us.filing_status", "ks.k40.l7"],
                move |ctx| {
                    compute_ks_tax(p, FilingStatus::from_ctx(ctx), ctx.get_money("ks.k40.l7"))
                },
            )?;

            // Credits, payments, and settlement (Lines 11-43)
            money_node(
                g,
                "ks.k40.l11",
                "Kansas tax on lump-sum distributions",
                "$0 in Tier 1 (Unsupported if Form 4972 tax supplied)",
                CITE_K40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ks.k40.l12",
                "Total income tax",
                "ks.k40.l8 + ks.k40.l11",
                CITE_K40,
                &["ks.k40.l8", "ks.k40.l11"],
                |ctx| ctx.get_money("ks.k40.l8") + ctx.get_money("ks.k40.l11"),
            )?;

            money_node(
                g,
                "ks.k40.l13",
                "Credit for taxes paid to other states",
                "$0 in Tier 1 (Unsupported if ks.other_state_credit_claimed)",
                CITE_K40,
                &[],
                |_ctx| Money::ZERO,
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
                "$2,320 * us.dependents.count",
                CITE_EXEMPTIONS,
                &["us.dependents.count"],
                move |ctx| {
                    mul_money_i64(
                        p.exemptions.dependent,
                        ctx.get_integer("us.dependents.count").max(0),
                    )
                },
            )?;
            node(
                g,
                "ks.k40.l5.newborn_count",
                "Form K-40 Page 1 newborn dependent count",
                "Born in 2025 dependent count (when > 0)",
                CITE_EXEMPTIONS,
                &[
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*.ctc",
                    "us.f1040.l0.dependent.*.odc",
                    "us.f1040.l0.dependent.*.lived",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                ],
                |ctx| {
                    let c = count_born_in_2025_dependent_children(ctx);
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
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*.ctc",
                    "us.f1040.l0.dependent.*.odc",
                    "us.f1040.l0.dependent.*.lived",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                ],
                move |ctx| {
                    let c = count_born_in_2025_dependent_children(ctx);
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
                    "us.dependents.count",
                    "us.f1040.l0.dependent.*.ctc",
                    "us.f1040.l0.dependent.*.odc",
                    "us.f1040.l0.dependent.*.lived",
                    "us.person.*.relationship",
                    "us.person.*.dob",
                    "ks.stillborn_exemptions",
                    "ks.disabled_veteran_exemptions",
                ],
                |ctx| {
                    let base = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        2
                    } else {
                        1
                    };
                    let deps = ctx.get_integer("us.dependents.count").max(0);
                    let newborns = count_born_in_2025_dependent_children(ctx);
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
                "Kansas Tier 1 full-year resident scope gate",
                "Validates full-year residency, local intangibles tax, other-state credit, Schedule A itemizing, out-of-scope Schedule S/K/Form 4972 items, and ks.unsupported.*",
                CITE_SCOPE,
                &[
                    "ks.residency",
                    "ks.other_state_credit_claimed",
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
                        && res != "full_year_resident"
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Kansas returns (Schedule S Part B) are outside Tier 1 full-year resident scope",
                            vec!["ks.residency".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("ks.other_state_credit_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Kansas credit for taxes paid to another state (Form K-40 Line 13) is outside Tier 1 scope",
                            vec!["ks.other_state_credit_claimed".to_string()],
                            Some(CITE_SCOPE.to_string()),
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
                            "Kansas Schedule K / Form K-9 credits (Form K-40 Lines 15, 23, 25) are outside Tier 1 scope",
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
                "Qualifying 2025 stillbirths with certificate",
                "Additional $2,320 Kansas exemption per qualifying 2025 stillbirth (Form K-40 p.1).",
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
                "Kansas overpayment applied to 2026 estimated tax",
                "Portion of your 2025 Kansas overpayment to credit forward to 2026 estimated tax (Form K-40 Line 34).",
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

/// Builds the Kansas TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Kansas2025)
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
        m.register_rules(&mut graph).expect("ks register_rules");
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
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut iv);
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
            Value::Date("2025-03-15".parse().unwrap()),
        );
        g.set_value("us.person.0.citizenship", Value::Text("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value(
            "us.person.0.lived_with_taxpayer_more_than_half_year",
            Value::Bool(true),
        );
        g.set_value("ks.disabled_veteran_exemptions", Value::Integer(1));
        g.set_value("ks.stillborn_exemptions", Value::Integer(1));
        g.recompute_all();

        // $18,320 + $2,320 (dep) + $2,320 (2025 newborn) + $2,320 (stillborn) + $2,320 (vet) = $27,600
        assert_eq!(
            g.get_value("ks.k40.l5").as_money(),
            Some(Money::from_dollars(27_600))
        );

        // Verify 50% Child & Dependent Care Credit (Line 14) on standalone state graph
        let mut g_care = Graph::new();
        m.register_rules(&mut g_care).unwrap();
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
            "../../../fixtures/states/2025/ks/ks-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ks/ks-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_kpers() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ks/ks-senior-ss-kpers.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ks/ks-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ks/ks-high-earner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_local_intangibles_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ks/ks-local-intangibles-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ks.local_tax_applicable".to_string()]
        );
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_match_k40_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("k40", &graph), Some(true));
        assert_eq!(m.form_required("ks.k40", &graph), Some(true));
        assert_eq!(m.form_required("schs", &graph), Some(false));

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
}
