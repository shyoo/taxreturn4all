//! Vermont tax year 2025 module (`vt` — Form IN-111, Schedules IN-112 and IN-153).
//!
//! Implements TY2025 Vermont full-year resident individual income tax per
//! `research/specs/2025/vt/resident.md` and `crates/t4a-states-2025/params/vt.toml`:
//! - Federal AGI starting point (`Form IN-111` Line 1 = `us.f1040.l11a`)
//! - Schedule IN-112 Part I modifications: non-VT municipal bond interest (`l3`), U.S. government
//!   obligations interest (`l7`), Schedule IN-153 Part I `$5,000` flat capital gains exclusion
//!   capped at `40%` of FTI (`l8`), taxable state income tax refund (`l10`), Social Security
//!   exemption (`l12`, `$55k–$65k` / `$70k–$80k` AGI phaseout with 2-decimal rounded ratio) or
//!   `$10,000` non-SS government pension alternative, Act 71 military retirement exemption (`l13`),
//!   and Railroad Retirement (`l14`)
//! - Vermont standard deduction (`$7,650`/`$15,300`/`$11,450` + `$1,250` per age 65+ or blind
//!   federal box) and `$5,300` personal exemptions (`Lines 5a–5e`)
//! - TY2025 4-bracket schedules (`3.35%`/`6.60%`/`7.60%`/`8.75%`) via 2025 VT Tax Tables
//!   (`< $75,000`) and Tax Rate Schedules (`>= $75,000`) with printed Base Tax amounts, plus
//!   `3%` minimum tax on `(Federal AGI - U.S. obligations interest)` when `Federal AGI > $150,000`
//! - Nonrefundable `5%` charitable contribution credit (max `$1,000`), VT withholding & estimated
//!   payments (`l26a`, `l26b`), and Schedule IN-112 Part II refundable credits (`72%` Child &
//!   Dependent Care Credit, `$1,000`/child VT Child Tax Credit for children born `2019–2025`, and
//!   VT EITC at `38%` with qualifying children or `100%` childless)
//! - Explicit `Unsupported` scope gates (`vt.scope`)

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    register_tier1_resident_interview, sum_state_1099_withholding, sum_state_w2_withholding,
};

/// The Vermont TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/vt.toml");

const CITE_IN111: &str = "vt-tax.in111.2025; vt-tax.in111-instr.2025 pp.5-10";
const CITE_IN112: &str =
    "vt-tax.in112.2025; vt-tax.in112-instr.2025 pp.1-5; 32 V.S.A. §§ 5828b, 5830e, 5830f";
const CITE_IN153: &str = "vt-tax.in153.2025 pp.1-2; vt-tax.in153-instr.2025 p.1";
const CITE_TAX: &str =
    "vt-tax.rate-sched.2025 p.1; vt-tax.tax-tables.2025; vt-leg.vsa32-5822.2025 (32 V.S.A. § 5822)";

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
pub struct MinimumTaxParams {
    pub source: String,
    pub agi_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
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
    pub additional_65_or_blind: Money,
    pub aged_born_before: String,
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
    pub per_exemption: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub note: String,
    pub us_govt_interest_exempt: bool,
    pub railroad_retirement_exempt: bool,
    pub capital_gains_flat_exclusion_max: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub capital_gains_fti_cap_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub capital_gains_percentage_rate: Rate,
    pub capital_gains_percentage_cap: Money,
    pub ss_full_threshold_mfj: Money,
    pub ss_zero_threshold_mfj: Money,
    pub ss_full_threshold_other: Money,
    pub ss_zero_threshold_other: Money,
    pub ss_phaseout_width: Money,
    pub govt_pension_non_ss_max: Money,
    pub military_retirement_full_agi: Money,
    pub military_retirement_zero_agi: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub charitable_credit_rate: Rate,
    pub charitable_eligible_cap: Money,
    pub charitable_credit_cap: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_rate: Rate,
    pub ctc_per_child: Money,
    pub ctc_born_min_year: i32,
    pub ctc_born_max_year: i32,
    pub ctc_phaseout_start: Money,
    pub ctc_phaseout_step: Money,
    pub ctc_phaseout_reduction_per_step: Money,
    pub ctc_phaseout_zero_above: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub vt_eitc_rate_with_children: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub vt_eitc_rate_no_children: Rate,
    pub veteran_credit_max: Money,
    pub veteran_agi_full: Money,
    pub veteran_agi_zero: Money,
}

/// Verified TY2025 Vermont tax parameters from `params/vt.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub minimum_tax: MinimumTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub modifications: ModificationsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/vt.toml"))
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

fn is_born_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob < cutoff)
}

fn eval_vt_schedule(status: FilingStatus, brackets: &[Bracket], amount: Money) -> Money {
    // Printed rounded VT Base Tax amounts per 2025 Vermont Tax Rate Schedules (X, Y-1, Y-2, Z):
    // Single (X):    $0 @ $0; $1,655 @ $49,400; $6,295 @ $119,700; $16,175 @ $249,700
    // MFJ/QSS (Y-1): $0 @ $0; $2,764 @ $82,500; $10,482 @ $199,450; $18,428 @ $304,000
    // MFS (Y-2):     $0 @ $0; $1,382 @ $41,250; $5,241 @ $99,725; $9,214 @ $152,000
    // HOH (Z):       $0 @ $0; $2,218 @ $66,200; $9,135 @ $171,000; $17,179 @ $276,850
    let bases: [Money; 4] = match status {
        FilingStatus::Single => [
            Money::ZERO,
            Money::from_dollars(1_655),
            Money::from_dollars(6_295),
            Money::from_dollars(16_175),
        ],
        FilingStatus::Mfj | FilingStatus::Qss => [
            Money::ZERO,
            Money::from_dollars(2_764),
            Money::from_dollars(10_482),
            Money::from_dollars(18_428),
        ],
        FilingStatus::Mfs => [
            Money::ZERO,
            Money::from_dollars(1_382),
            Money::from_dollars(5_241),
            Money::from_dollars(9_214),
        ],
        FilingStatus::Hoh => [
            Money::ZERO,
            Money::from_dollars(2_218),
            Money::from_dollars(9_135),
            Money::from_dollars(17_179),
        ],
    };

    let mut idx = 0usize;
    for (i, b) in brackets.iter().enumerate() {
        if amount > b.over {
            idx = i;
        }
    }
    let b = brackets[idx];
    (bases[idx] + (amount - b.over).mul_rate(b.rate)).round_dollars()
}

/// Computes Form IN-111 Line 8 base tax using the 2025 VT Tax Tables (`< $75,000`)
/// and Tax Rate Schedules X/Y-1/Y-2/Z (`>= $75,000`).
fn compute_vt_base_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let table_limit = Money::from_dollars(75_000);

    if ti < table_limit {
        if ti < Money::from_dollars(100) {
            return Money::ZERO;
        }
        let dollars = ti.whole_dollars().unwrap_or(0);
        let bucket_lo = (dollars / 100) * 100;
        let midpoint = Money::from_dollars(bucket_lo + 50);
        eval_vt_schedule(status, brackets, midpoint)
    } else {
        eval_vt_schedule(status, brackets, ti)
    }
}

fn count_vt_ctc_children(ctx: &EvalContext, min_year: i32, max_year: i32) -> i64 {
    let mut count = 0i64;
    for (id, _) in ctx.query("us.person.*.dob") {
        let Some(prefix) = id.strip_suffix("dob") else {
            continue;
        };
        let Some(dob) = ctx.get_date(id) else {
            continue;
        };
        if dob.year < min_year || dob.year > max_year {
            continue;
        }
        let rel = ctx.get_str(&format!("{prefix}relationship")).unwrap_or("");
        let is_child_rel = matches!(
            rel,
            "son"
                | "daughter"
                | "stepchild"
                | "foster_child"
                | "brother"
                | "sister"
                | "half_sibling"
                | "step_sibling"
                | "grandchild"
                | "niece"
                | "nephew"
        );
        if !is_child_rel {
            continue;
        }
        if let Some(cit) = ctx.get_str(&format!("{prefix}citizenship"))
            && !matches!(cit, "us_citizen" | "us_national" | "us_resident_alien")
        {
            continue;
        }
        if ctx.get_bool(&format!("{prefix}files_joint_return"))
            && !ctx.get_bool(&format!("{prefix}joint_return_filed_only_for_refund"))
        {
            continue;
        }
        if ctx.get_bool(&format!("{prefix}is_qc_of_other_taxpayer")) {
            continue;
        }
        let months_val = ctx.get(&format!("{prefix}months_lived_with_taxpayer"));
        let res_ok = months_val.is_absent()
            || months_val.as_integer().unwrap_or(0) >= 7
            || ctx.get_bool(&format!(
                "{prefix}residency_birth_death_exception_confirmed"
            ));
        if !res_ok {
            continue;
        }
        count += 1;
    }
    count
}

/// Vermont TY2025 [`StateModule`] (`Form IN-111` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Vermont2025;

impl StateModule for Vermont2025 {
    fn state_code(&self) -> &str {
        "vt"
    }

    fn display_name(&self) -> &str {
        "Vermont"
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
        Some("vt.in111")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("vt.in111", "Form IN-111 — Vermont Income Tax Return"),
            StateFormMeta::new(
                "vt.in112",
                "Schedule IN-112 — Vermont Tax Adjustments and Credits",
            ),
            StateFormMeta::new(
                "vt.in153",
                "Schedule IN-153 — Capital Gains Exclusion Calculation",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("vt.summary.total_tax".to_string()),
            refund_or_owed_line: Some("vt.summary.refund_or_owed".to_string()),
            agi_line: Some("vt.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "in111" | "vt.in111" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("vt.in111.l32")
            .as_money()
            .unwrap_or(Money::ZERO);
        // vt-tax.in111-instr.2025 pp.4-5, 8-11 ("Where to Mail Your Return", "Payment of Tax Due")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Vermont Department of Taxes".into(),
                "PO Box 1779".into(),
                "Montpelier, VT 05601-1779".into(),
            ]
        } else {
            vec![
                "Vermont Department of Taxes".into(),
                "PO Box 1881".into(),
                "Montpelier, VT 05601-1881".into(),
            ]
        };
        let mut attachments = vec![
            "Print Form IN-111 (pp.1-2) on original paper (no photocopies) and include Schedule IN-112 if claiming VT credits/modifications.".into(),
            "Attach a complete copy of federal Form 1040 (and schedules) plus state copies of Forms W-2 and 1099 showing VT tax withheld.".into(),
            "Sign and date Form IN-111 page 2 in blue or black ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Vermont Department of Taxes\" and include 2025 Form IN-116.".into(),
            );
            attachments.push(
                "Attach your check to the lower left side of Form IN-111 (or pay online at myVTax.vermont.gov).".into(),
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
            // Line 1: Federal Adjusted Gross Income
            money_node(
                g,
                "vt.in111.l1",
                "Federal adjusted gross income",
                "us.f1040.l11a rounded to whole dollars",
                CITE_IN111,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
            )?;

            // Schedule IN-112 Part I Additions
            money_node(
                g,
                "vt.in112.l3",
                "Non-Vermont state and local obligations interest",
                "vt.non_vt_muni_interest",
                CITE_IN112,
                &["vt.non_vt_muni_interest"],
                |ctx| {
                    ctx.get_money("vt.non_vt_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in112.l6",
                "Total additions",
                "vt.in112.l3",
                CITE_IN112,
                &["vt.in112.l3"],
                |ctx| ctx.get_money("vt.in112.l3"),
            )?;

            // Schedule IN-112 Part I Subtractions & Schedule IN-153
            money_node(
                g,
                "vt.in112.l7",
                "Interest income from U.S. obligations",
                "sum(us.1099-int.*.box3) net of amortizable bond premium if elected",
                CITE_IN112,
                TREASURY_INT_DEPS,
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "vt.in153.l9",
                "Vermont capital gains flat exclusion (Schedule IN-153 Part I)",
                "If min(Sch D l15, l16) > 0: min($5,000, max(0, min(l15, l16) - (l18 + l19)))",
                CITE_IN153,
                &["us.schd.l15", "us.schd.l16", "us.schd.l18", "us.schd.l19"],
                |ctx| {
                    let net_ltcg = ctx
                        .get_money("us.schd.l15")
                        .min(ctx.get_money("us.schd.l16"));
                    if net_ltcg <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let exclusions = ctx.get_money("us.schd.l18").non_negative()
                        + ctx.get_money("us.schd.l19").non_negative();
                    let eligible = (net_ltcg - exclusions).non_negative();
                    eligible
                        .min(Params::load().modifications.capital_gains_flat_exclusion_max)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in153.l21",
                "Allowable capital gains exclusion (Schedule IN-153 Part III)",
                "min(vt.in153.l9, 40% * us.f1040.l15)",
                CITE_IN153,
                &["vt.in153.l9", "us.f1040.l15"],
                |ctx| {
                    let fti = ctx.get_money("us.f1040.l15");
                    if fti <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let cap = fti.mul_rate_dollars(
                        Params::load().modifications.capital_gains_fti_cap_rate,
                    );
                    ctx.get_money("vt.in153.l9").min(cap)
                },
            )?;

            money_node(
                g,
                "vt.in112.l8",
                "Capital gains exclusion",
                "vt.in153.l21",
                CITE_IN112,
                &["vt.in153.l21"],
                |ctx| ctx.get_money("vt.in153.l21"),
            )?;

            money_node(
                g,
                "vt.in112.l10",
                "Taxable state or local income tax refunds",
                "us.sch1.l1",
                CITE_IN112,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "vt.in112.l12",
                "Social Security or non-SS government pension exemption (32 V.S.A. § 5830e)",
                "Phaseout factor * us.f1040.l6b (or alternative non-SS govt pension up to $10,000)",
                CITE_IN112,
                &[
                    "us.filing_status",
                    "vt.in111.l1",
                    "us.f1040.l6b",
                    "vt.govt_pension_non_ss_amount",
                ],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("vt.in111.l1");
                    let (full, zero) = if status == FilingStatus::Mfj {
                        (mods.ss_full_threshold_mfj, mods.ss_zero_threshold_mfj)
                    } else {
                        (mods.ss_full_threshold_other, mods.ss_zero_threshold_other)
                    };
                    let factor = if agi < full {
                        Rate::ONE
                    } else if agi >= zero {
                        Rate::ZERO
                    } else {
                        (zero - agi)
                            .ratio(mods.ss_phaseout_width)
                            .unwrap_or(Rate::ZERO)
                            .round_places(2)
                            .clamp_unit()
                    };
                    if factor == Rate::ZERO {
                        return Money::ZERO;
                    }
                    let ss_exempt = ctx
                        .get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate_dollars(factor);
                    let govt_exempt = ctx
                        .get_money("vt.govt_pension_non_ss_amount")
                        .non_negative()
                        .min(mods.govt_pension_non_ss_max)
                        .mul_rate_dollars(factor);
                    ss_exempt.max(govt_exempt)
                },
            )?;

            money_node(
                g,
                "vt.in112.l13",
                "Military retirement income exemption (Act 71)",
                "Full exclusion <= $125,000 AGI phasing out to $0 at $175,000 AGI",
                CITE_IN112,
                &["vt.in111.l1", "vt.military_retirement"],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let mil = ctx.get_money("vt.military_retirement").non_negative();
                    if mil.is_zero() {
                        return Money::ZERO;
                    }
                    let agi = ctx.get_money("vt.in111.l1");
                    if agi <= mods.military_retirement_full_agi {
                        mil.round_dollars()
                    } else if agi >= mods.military_retirement_zero_agi {
                        Money::ZERO
                    } else {
                        let width =
                            mods.military_retirement_zero_agi - mods.military_retirement_full_agi;
                        let factor = (mods.military_retirement_zero_agi - agi)
                            .ratio(width)
                            .unwrap_or(Rate::ZERO)
                            .clamp_unit();
                        mil.mul_rate_dollars(factor)
                    }
                },
            )?;

            money_node(
                g,
                "vt.in112.l14",
                "Railroad Retirement benefits",
                "vt.railroad_retirement",
                CITE_IN112,
                &["vt.railroad_retirement"],
                |ctx| {
                    ctx.get_money("vt.railroad_retirement")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in112.l18",
                "Total subtractions",
                "l7 + l8 + l10 + l12 + l13 + l14",
                CITE_IN112,
                &[
                    "vt.in112.l7",
                    "vt.in112.l8",
                    "vt.in112.l10",
                    "vt.in112.l12",
                    "vt.in112.l13",
                    "vt.in112.l14",
                ],
                |ctx| {
                    ctx.get_money("vt.in112.l7")
                        + ctx.get_money("vt.in112.l8")
                        + ctx.get_money("vt.in112.l10")
                        + ctx.get_money("vt.in112.l12")
                        + ctx.get_money("vt.in112.l13")
                        + ctx.get_money("vt.in112.l14")
                },
            )?;

            money_node(
                g,
                "vt.in112.l19",
                "Net modifications to Federal AGI",
                "vt.in112.l6 - vt.in112.l18",
                CITE_IN112,
                &["vt.in112.l6", "vt.in112.l18"],
                |ctx| ctx.get_money("vt.in112.l6") - ctx.get_money("vt.in112.l18"),
            )?;

            money_node(
                g,
                "vt.in111.l2",
                "Net modifications to Federal AGI",
                "vt.in112.l19",
                CITE_IN111,
                &["vt.in112.l19"],
                |ctx| ctx.get_money("vt.in112.l19"),
            )?;

            money_node(
                g,
                "vt.in111.l3",
                "Federal AGI with Vermont modifications",
                "vt.in111.l1 + vt.in111.l2",
                CITE_IN111,
                &["vt.in111.l1", "vt.in111.l2"],
                |ctx| ctx.get_money("vt.in111.l1") + ctx.get_money("vt.in111.l2"),
            )?;

            // Standard deduction and exemptions
            let sd_cite = p.standard_deduction.source.clone();
            money_node(
                g,
                "vt.in111.l4",
                "Vermont standard deduction",
                "Base ($7,650/$15,300/$11,450) + $1,250 per federal age 65+ or blind box",
                sd_cite,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                    "us.spouse.mfs_no_income_not_dependent",
                ],
                |ctx| {
                    let sd = &Params::load().standard_deduction;
                    let status = FilingStatus::from_ctx(ctx);
                    let base = sd.for_status(status);
                    let tp_65 = is_born_before(ctx, "us.taxpayer.dob", &sd.aged_born_before);
                    let tp_blind = ctx.get_bool("us.taxpayer.is_blind");
                    let include_spouse = status == FilingStatus::Mfj
                        || (status == FilingStatus::Mfs
                            && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
                    let sp_65 =
                        include_spouse && is_born_before(ctx, "us.spouse.dob", &sd.aged_born_before);
                    let sp_blind = include_spouse && ctx.get_bool("us.spouse.is_blind");
                    let boxes = i64::from(tp_65)
                        + i64::from(tp_blind)
                        + i64::from(sp_65)
                        + i64::from(sp_blind);
                    base + Money::from_cents(sd.additional_65_or_blind.cents() * boxes)
                },
            )?;

            let ex_cite = p.exemptions.source.clone();
            int_node(
                g,
                "vt.in111.l5d",
                "Total personal exemptions",
                "1 (if taxpayer not dependent) + 1 (if MFJ and spouse not dependent) + us.dependents.count",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.dependents.count",
                ],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let p_tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let p_sp = i64::from(
                        status == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    let deps = ctx.get_integer("us.dependents.count").max(0);
                    p_tp + p_sp + deps
                },
            )?;

            money_node(
                g,
                "vt.in111.l5e",
                "Vermont personal exemption deduction",
                "vt.in111.l5d * $5,300",
                ex_cite,
                &["vt.in111.l5d"],
                |ctx| {
                    let count = ctx.get_integer("vt.in111.l5d").max(0);
                    Money::from_cents(Params::load().exemptions.per_exemption.cents() * count)
                },
            )?;

            money_node(
                g,
                "vt.in111.l6",
                "Standard deduction plus personal exemptions",
                "vt.in111.l4 + vt.in111.l5e",
                CITE_IN111,
                &["vt.in111.l4", "vt.in111.l5e"],
                |ctx| ctx.get_money("vt.in111.l4") + ctx.get_money("vt.in111.l5e"),
            )?;

            money_node(
                g,
                "vt.in111.l7",
                "Vermont taxable income",
                "max(0, vt.in111.l3 - vt.in111.l6)",
                CITE_IN111,
                &["vt.in111.l3", "vt.in111.l6"],
                |ctx| {
                    (ctx.get_money("vt.in111.l3") - ctx.get_money("vt.in111.l6"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Line 8: Vermont Income Tax + 3% Minimum Tax over $150,000 AGI
            money_node(
                g,
                "vt.in111.l8",
                "Vermont income tax",
                "2025 VT Tax Tables (< $75k) / Rate Schedules (>= $75k), floored at 3% * (Fed AGI - US obligations) if Fed AGI > $150,000",
                CITE_TAX,
                &["us.filing_status", "vt.in111.l7", "vt.in111.l1", "vt.in112.l7"],
                |ctx| {
                    let params = Params::load();
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("vt.in111.l7");
                    let base_tax = compute_vt_base_tax(params, status, ti);
                    let agi = ctx.get_money("vt.in111.l1");
                    if agi > params.minimum_tax.agi_threshold {
                        let min_base = (agi - ctx.get_money("vt.in112.l7")).non_negative();
                        let min_tax = min_base.mul_rate_dollars(params.minimum_tax.rate);
                        base_tax.max(min_tax)
                    } else {
                        base_tax
                    }
                },
            )?;

            money_node(
                g,
                "vt.in111.l10",
                "Vermont income tax with adjustment",
                "vt.in111.l8",
                CITE_IN111,
                &["vt.in111.l8"],
                |ctx| ctx.get_money("vt.in111.l8"),
            )?;

            money_node(
                g,
                "vt.in111.l13",
                "Charitable contribution credit",
                "min($1,000, 5% * min($20,000, max(us.scha.l14, vt.charitable_contributions)))",
                CITE_IN111,
                &["us.scha.l14", "vt.charitable_contributions"],
                |ctx| {
                    let cp = &Params::load().credits;
                    let gifts = ctx
                        .get_money("us.scha.l14")
                        .max(ctx.get_money("vt.charitable_contributions"))
                        .non_negative()
                        .min(cp.charitable_eligible_cap);
                    gifts
                        .mul_rate_dollars(cp.charitable_credit_rate)
                        .min(cp.charitable_credit_cap)
                },
            )?;

            money_node(
                g,
                "vt.in111.l14",
                "Adjusted Vermont income tax",
                "max(0, vt.in111.l10 - vt.in111.l13)",
                CITE_IN111,
                &["vt.in111.l10", "vt.in111.l13"],
                |ctx| {
                    (ctx.get_money("vt.in111.l10") - ctx.get_money("vt.in111.l13")).non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in111.l16",
                "Vermont income tax (100% full-year resident)",
                "vt.in111.l14",
                CITE_IN111,
                &["vt.in111.l14"],
                |ctx| ctx.get_money("vt.in111.l14"),
            )?;

            money_node(
                g,
                "vt.in111.l20",
                "Vermont income tax after credits",
                "vt.in111.l16",
                CITE_IN111,
                &["vt.in111.l16"],
                |ctx| ctx.get_money("vt.in111.l16"),
            )?;

            money_node(
                g,
                "vt.in111.l22",
                "Vermont use tax due",
                "vt.use_tax_due",
                CITE_IN111,
                &["vt.use_tax_due"],
                |ctx| {
                    ctx.get_money("vt.use_tax_due")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in111.l23",
                "Vermont tax and use tax",
                "vt.in111.l20 + vt.in111.l22",
                CITE_IN111,
                &["vt.in111.l20", "vt.in111.l22"],
                |ctx| ctx.get_money("vt.in111.l20") + ctx.get_money("vt.in111.l22"),
            )?;

            money_node(
                g,
                "vt.in111.l25",
                "Total Vermont taxes",
                "vt.in111.l23",
                CITE_IN111,
                &["vt.in111.l23"],
                |ctx| ctx.get_money("vt.in111.l23"),
            )?;

            // Schedule IN-112 Part II Refundable Credits
            money_node(
                g,
                "vt.in112.ii.l2",
                "Vermont child and dependent care credit",
                "72% * us.f2441.l11",
                CITE_IN112,
                &["us.f2441.l11"],
                |ctx| {
                    ctx.get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate_dollars(Params::load().credits.child_care_rate)
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l4",
                "Vermont child tax credit (32 V.S.A. § 5830f)",
                "$1,000 per child born 2019-2025, phased down $20 per $1,000 over $125,000 AGI ($0 > $174,000)",
                CITE_IN112,
                &["vt.in111.l1", "us.person.*.**"],
                |ctx| {
                    let cp = &Params::load().credits;
                    let agi = ctx.get_money("vt.in111.l1");
                    if agi > cp.ctc_phaseout_zero_above {
                        return Money::ZERO;
                    }
                    let count = count_vt_ctc_children(ctx, cp.ctc_born_min_year, cp.ctc_born_max_year);
                    if count == 0 {
                        return Money::ZERO;
                    }
                    let per_child = if agi <= cp.ctc_phaseout_start {
                        cp.ctc_per_child
                    } else {
                        let excess = agi - cp.ctc_phaseout_start;
                        let step_cents = cp.ctc_phaseout_step.cents().max(1);
                        let steps = (excess.cents() + step_cents - 1) / step_cents;
                        let reduction = Money::from_cents(
                            cp.ctc_phaseout_reduction_per_step.cents() * steps,
                        );
                        (cp.ctc_per_child - reduction).non_negative()
                    };
                    Money::from_cents(per_child.cents() * count)
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l7",
                "Vermont earned income tax credit (32 V.S.A. § 5828b)",
                "38% of federal EIC with qualifying children, or 100% with 0 qualifying children",
                CITE_IN112,
                &[
                    "us.eic.opt_out",
                    "us.f1040.l27a",
                    "us.eic.qualifying_children",
                ],
                |ctx| {
                    if ctx.get_bool("us.eic.opt_out") {
                        return Money::ZERO;
                    }
                    let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
                    if fed_eic.is_zero() {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let rate = if ctx.get_integer("us.eic.qualifying_children") > 0 {
                        cp.vt_eitc_rate_with_children
                    } else {
                        cp.vt_eitc_rate_no_children
                    };
                    fed_eic.mul_rate_dollars(rate)
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l12",
                "Vermont veteran tax credit (Act 71)",
                "$250 if vt.veteran_credit_eligible and AGI <= $25,000, phasing out to $0 at $30,000",
                CITE_IN112,
                &["vt.veteran_credit_eligible", "vt.in111.l1"],
                |ctx| {
                    if !ctx.get_bool("vt.veteran_credit_eligible") {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let agi = ctx.get_money("vt.in111.l1");
                    if agi <= cp.veteran_agi_full {
                        cp.veteran_credit_max
                    } else if agi >= cp.veteran_agi_zero {
                        Money::ZERO
                    } else {
                        let width = cp.veteran_agi_zero - cp.veteran_agi_full;
                        let factor = (cp.veteran_agi_zero - agi)
                            .ratio(width)
                            .unwrap_or(Rate::ZERO)
                            .clamp_unit();
                        cp.veteran_credit_max.mul_rate_dollars(factor)
                    }
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l13",
                "Total Vermont refundable tax credits",
                "l2 + l4 + l7 + l12",
                CITE_IN112,
                &[
                    "vt.in112.ii.l2",
                    "vt.in112.ii.l4",
                    "vt.in112.ii.l7",
                    "vt.in112.ii.l12",
                ],
                |ctx| {
                    ctx.get_money("vt.in112.ii.l2")
                        + ctx.get_money("vt.in112.ii.l4")
                        + ctx.get_money("vt.in112.ii.l7")
                        + ctx.get_money("vt.in112.ii.l12")
                },
            )?;

            // Payments & Refund / Owed
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "vt.in111.l26a",
                "2025 Vermont income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G Vermont state withholding",
                CITE_IN111,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "VT") + sum_state_1099_withholding(ctx, "VT"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in111.l26b",
                "2025 estimated and extension payments",
                "vt.estimated_payments",
                CITE_IN111,
                &["vt.estimated_payments"],
                |ctx| {
                    ctx.get_money("vt.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in111.l26c",
                "Vermont refundable credits",
                "vt.in112.ii.l13",
                CITE_IN111,
                &["vt.in112.ii.l13"],
                |ctx| ctx.get_money("vt.in112.ii.l13"),
            )?;

            money_node(
                g,
                "vt.in111.l26f",
                "Total payments and credits",
                "l26a + l26b + l26c",
                CITE_IN111,
                &["vt.in111.l26a", "vt.in111.l26b", "vt.in111.l26c"],
                |ctx| {
                    ctx.get_money("vt.in111.l26a")
                        + ctx.get_money("vt.in111.l26b")
                        + ctx.get_money("vt.in111.l26c")
                },
            )?;

            money_node(
                g,
                "vt.in111.l27",
                "Overpayment",
                "max(0, vt.in111.l26f - vt.in111.l25)",
                CITE_IN111,
                &["vt.in111.l26f", "vt.in111.l25"],
                |ctx| (ctx.get_money("vt.in111.l26f") - ctx.get_money("vt.in111.l25")).non_negative(),
            )?;

            money_node(
                g,
                "vt.in111.l29",
                "Refund",
                "vt.in111.l27",
                CITE_IN111,
                &["vt.in111.l27"],
                |ctx| ctx.get_money("vt.in111.l27"),
            )?;

            money_node(
                g,
                "vt.in111.l30",
                "Amount due",
                "max(0, vt.in111.l25 - vt.in111.l26f)",
                CITE_IN111,
                &["vt.in111.l25", "vt.in111.l26f"],
                |ctx| (ctx.get_money("vt.in111.l25") - ctx.get_money("vt.in111.l26f")).non_negative(),
            )?;

            money_node(
                g,
                "vt.in111.l32",
                "Total balance due",
                "vt.in111.l30",
                CITE_IN111,
                &["vt.in111.l30"],
                |ctx| ctx.get_money("vt.in111.l30"),
            )?;

            // Printed form checkboxes, exemptions breakdown, and page 2 lines
            node(
                g,
                "vt.in111.l0.residency.resident",
                "Residency status: Resident",
                "vt.residency absent or full_year_resident",
                CITE_IN111,
                &["vt.residency"],
                |ctx| {
                    let r = ctx.get_str("vt.residency").unwrap_or("full_year_resident");
                    Value::Bool(r == "full_year_resident")
                },
            )?;
            node(
                g,
                "vt.in111.l0.residency.part_year",
                "Residency status: Part-Year Resident",
                "vt.residency is part_year_resident or part_year",
                CITE_IN111,
                &["vt.residency"],
                |ctx| {
                    Value::Bool(matches!(
                        ctx.get_str("vt.residency"),
                        Some("part_year_resident" | "part_year")
                    ))
                },
            )?;
            node(
                g,
                "vt.in111.l0.residency.nonresident",
                "Residency status: Nonresident",
                "vt.residency is nonresident",
                CITE_IN111,
                &["vt.residency"],
                |ctx| Value::Bool(ctx.get_str("vt.residency") == Some("nonresident")),
            )?;

            for (id, label, target) in [
                ("vt.in111.l0.filing.single", "Filing status: Single", FilingStatus::Single),
                ("vt.in111.l0.filing.mfj", "Filing status: Married/Civil Union Filing Jointly", FilingStatus::Mfj),
                ("vt.in111.l0.filing.mfs", "Filing status: Married/Civil Union Filing Separately", FilingStatus::Mfs),
                ("vt.in111.l0.filing.hoh", "Filing status: Head of Household", FilingStatus::Hoh),
                ("vt.in111.l0.filing.qss", "Filing status: Qualifying Surviving Spouse", FilingStatus::Qss),
            ] {
                node(
                    g,
                    id,
                    label,
                    "true if us.filing_status matches",
                    CITE_IN111,
                    &["us.filing_status"],
                    move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == target),
                )?;
            }

            money_node(
                g,
                "vt.in111.l32.header",
                "Amount due header box (from Line 32)",
                "vt.in111.l32",
                CITE_IN111,
                &["vt.in111.l32"],
                |ctx| ctx.get_money("vt.in111.l32"),
            )?;

            node(
                g,
                "vt.in111.l5a",
                "Personal exemptions: Yourself",
                "1 if not claimed as a dependent, else 0",
                CITE_IN111,
                &["us.taxpayer.can_be_claimed_as_dependent"],
                |ctx| {
                    let v = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    Value::Text(v.to_string())
                },
            )?;
            node(
                g,
                "vt.in111.l5b",
                "Personal exemptions: Spouse",
                "1 if MFJ and spouse not claimed as a dependent, else 0",
                CITE_IN111,
                &["us.filing_status", "us.spouse.can_be_claimed_as_dependent"],
                |ctx| {
                    let v = i64::from(
                        FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    Value::Text(v.to_string())
                },
            )?;
            int_node(
                g,
                "vt.in111.l5c",
                "Personal exemptions: Dependents",
                "us.dependents.count",
                CITE_IN111,
                &["us.dependents.count"],
                |ctx| ctx.get_integer("us.dependents.count").max(0),
            )?;

            money_node(
                g,
                "vt.in111.l9",
                "Net adjustment to Vermont tax (Schedule IN-119 Part I)",
                "$0 in Tier 1",
                CITE_IN111,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "vt.in111.l11",
                "Tax-deductible charitable contributions",
                "max(us.scha.l14, vt.charitable_contributions)",
                CITE_IN111,
                &["us.scha.l14", "vt.charitable_contributions"],
                |ctx| {
                    ctx.get_money("us.scha.l14")
                        .max(ctx.get_money("vt.charitable_contributions"))
                        .non_negative()
                        .round_dollars()
                },
            )?;
            money_node(
                g,
                "vt.in111.l12",
                "5% of charitable contributions",
                "vt.in111.l11 * 5%",
                CITE_IN111,
                &["vt.in111.l11"],
                |ctx| {
                    let cp = &Params::load().credits;
                    ctx.get_money("vt.in111.l11")
                        .mul_rate_dollars(cp.charitable_credit_rate)
                },
            )?;

            node(
                g,
                "vt.in111.l15.integer",
                "Income adjustment percentage integer part",
                "100 for full-year residents",
                CITE_IN111,
                &[],
                |_ctx| Value::Text("100".into()),
            )?;
            node(
                g,
                "vt.in111.l15.fraction",
                "Income adjustment percentage fractional part",
                "0000 for full-year residents",
                CITE_IN111,
                &[],
                |_ctx| Value::Text("0000".into()),
            )?;

            money_node(
                g,
                "vt.in111.l16.page2",
                "Adjusted Vermont income tax carried to page 2",
                "vt.in111.l16",
                CITE_IN111,
                &["vt.in111.l16"],
                |ctx| ctx.get_money("vt.in111.l16"),
            )?;

            for (id, label) in [
                ("vt.in111.l17", "Other state credit (Schedule IN-117)"),
                ("vt.in111.l18", "Vermont tax credits (Schedule IN-119 Part II)"),
                ("vt.in111.l19", "Total Vermont credits (Lines 17 + 18)"),
                ("vt.in111.l21", "Child Care Contributions for self-employed individuals"),
                ("vt.in111.l24e", "Total voluntary contributions"),
                ("vt.in111.l26d", "2025 Vermont real estate withholding (Form RW-171)"),
                ("vt.in111.l26e", "2025 nonresident estimated tax payments (Schedule K-1VT)"),
                ("vt.in111.l28a", "Refund credited to 2026 estimated tax"),
                ("vt.in111.l28b", "Refund credited to 2026 property tax bill"),
                ("vt.in111.l31", "Interest and penalty on underpayment of estimated tax"),
            ] {
                money_node(
                    g,
                    id,
                    label,
                    "$0 in Tier 1",
                    CITE_IN111,
                    &[],
                    |_ctx| Money::ZERO,
                )?;
            }

            node(
                g,
                "vt.in111.l22.no_use_tax",
                "Line 22 checkbox: no Vermont use tax due",
                "vt.in111.l22 == 0",
                CITE_IN111,
                &["vt.in111.l22"],
                |ctx| Value::Bool(ctx.get_money("vt.in111.l22").is_zero()),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "vt.summary.agi",
                "Vermont AGI with modifications",
                "vt.in111.l3",
                CITE_IN111,
                &["vt.in111.l3"],
                |ctx| ctx.get_money("vt.in111.l3"),
            )?;

            money_node(
                g,
                "vt.summary.taxable_income",
                "Vermont taxable income",
                "vt.in111.l7",
                CITE_IN111,
                &["vt.in111.l7"],
                |ctx| ctx.get_money("vt.in111.l7"),
            )?;

            money_node(
                g,
                "vt.summary.total_tax",
                "Vermont total tax",
                "vt.in111.l25",
                CITE_IN111,
                &["vt.in111.l25"],
                |ctx| ctx.get_money("vt.in111.l25"),
            )?;

            money_node(
                g,
                "vt.summary.refund_or_owed",
                "Vermont refund (+) or amount due (-)",
                "vt.in111.l26f - vt.in111.l25",
                CITE_IN111,
                &["vt.in111.l26f", "vt.in111.l25"],
                |ctx| ctx.get_money("vt.in111.l26f") - ctx.get_money("vt.in111.l25"),
            )?;

            // Scope gate
            node(
                g,
                "vt.scope",
                "Vermont Tier 1 scope validation",
                "Enforces full-year resident Form IN-111 scope and guards nonresidents, other-state credits, IN-153 Part II 40% CG exclusion, IN-119, SE Child Care Contribution, unsplit muni interest, and vt.unsupported.*",
                CITE_IN111,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.capital_gains.percentage_exclusion_claimed",
                    "vt.non_vt_muni_interest",
                    "vt.in119_adjustments_claimed",
                    "vt.child_care_contribution_se",
                    "us.f1040.l2a",
                    "vt.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("vt.residency")
                        && res != "full_year_resident"
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Vermont returns (Schedule IN-113) are outside Tier 1 scope",
                            vec!["vt.nonresident".to_string()],
                            Some("vt-tax.in113.2025; vt-tax.in111-instr.2025 pp.5-6".to_string()),
                        );
                    }

                    if ctx.get_bool("vt.other_state_credit_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont credit for income taxes paid to another state/province (Schedule IN-117 / Line 17) is outside Tier 1 scope",
                            vec!["vt.other_state_credit".to_string()],
                            Some(CITE_IN111.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.capital_gains.percentage_exclusion_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont Schedule IN-153 Part II 40% percentage capital gains exclusion is outside Tier 1 scope",
                            vec!["vt.capital_gain_percentage_exclusion".to_string()],
                            Some(CITE_IN153.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("vt.non_vt_muni_interest").is_absent()
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) requires explicit vt.non_vt_muni_interest for Schedule IN-112 Line 3",
                            vec!["vt.non_vt_muni_interest".to_string()],
                            Some(CITE_IN112.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.in119_adjustments_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont Schedule IN-119 adjustments and credits are outside Tier 1 scope",
                            vec!["vt.in119_adjustments".to_string()],
                            Some(CITE_IN111.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.child_care_contribution_se") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont self-employed Child Care Contribution (Form IN-111 Line 21) is outside Tier 1 scope",
                            vec!["vt.child_care_contribution".to_string()],
                            Some(CITE_IN111.to_string()),
                        );
                    }

                    for (key, _) in ctx.query("vt.unsupported.*") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Vermont Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_IN111.to_string()),
                        );
                    }

                    Value::Bool(in_scope)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "vt", "Vermont", CITE_IN111, false);

        for (fact, kind, label, help, cite) in [
            (
                "vt.non_vt_muni_interest",
                QuestionKind::Money,
                "Non-Vermont state and municipal bond interest",
                "Tax-exempt interest from state/local obligations outside Vermont (Schedule IN-112 Line 3).",
                CITE_IN112,
            ),
            (
                "vt.charitable_contributions",
                QuestionKind::Money,
                "Charitable contributions (if not itemizing federally)",
                "Eligible for the 5% nonrefundable Vermont charitable contribution credit up to $1,000 on Form IN-111 Lines 11-13.",
                CITE_IN111,
            ),
            (
                "vt.use_tax_due",
                QuestionKind::Money,
                "Vermont use tax due",
                "Use tax on out-of-state purchases where Vermont sales tax was not collected (Form IN-111 Line 22).",
                CITE_IN111,
            ),
            (
                "vt.capital_gains.percentage_exclusion_claimed",
                QuestionKind::Bool,
                "Claim Schedule IN-153 Part II 40% percentage capital gains exclusion",
                "Leave unchecked to use the automatic Schedule IN-153 Part I $5,000 flat capital gains exclusion; Part II 40% exclusion triggers an out-of-scope diagnostic.",
                CITE_IN153,
            ),
            (
                "vt.govt_pension_non_ss_amount",
                QuestionKind::Money,
                "Contributory non-SS government pension (alternative to Social Security exemption)",
                "Up to $10,000 exemption under 32 V.S.A. § 5830e if greater than your Social Security exemption.",
                CITE_IN112,
            ),
            (
                "vt.military_retirement",
                QuestionKind::Money,
                "Military retirement income included in Federal AGI (Act 71)",
                "Full exclusion <= $125,000 Federal AGI, phasing out to $0 at $175,000 AGI (Schedule IN-112 Line 13).",
                CITE_IN112,
            ),
            (
                "vt.railroad_retirement",
                QuestionKind::Money,
                "Railroad Retirement benefits included in Federal AGI",
                "Exempt on Schedule IN-112 Line 14.",
                CITE_IN112,
            ),
            (
                "vt.veteran_credit_eligible",
                QuestionKind::Bool,
                "Eligible for Vermont Veteran Tax Credit (Act 71)",
                "Refundable $250 credit if Federal AGI <= $25,000 (phasing out to $0 at $30,000).",
                CITE_IN112,
            ),
            (
                "vt.in119_adjustments_claimed",
                QuestionKind::Bool,
                "Schedule IN-119 federal tax adjustments or credits claimed",
                "Triggers out-of-scope diagnostic for Schedule IN-119.",
                CITE_IN111,
            ),
            (
                "vt.child_care_contribution_se",
                QuestionKind::Bool,
                "Subject to Vermont self-employed Child Care Contribution (Line 21)",
                "Triggers out-of-scope diagnostic for the 0.11% self-employed Child Care Contribution.",
                CITE_IN111,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "vt", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Vermont TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Vermont2025)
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
        m.register_rules(&mut graph).expect("vt register_rules");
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
        assert_eq!(p.standard_deduction.single, Money::from_dollars(7_650));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(15_300));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(11_450));
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(5_300));
        assert_eq!(p.minimum_tax.agi_threshold, Money::from_dollars(150_000));
        assert_eq!(p.minimum_tax.rate, Rate::percent("3").unwrap());
        assert_eq!(p.credits.ctc_per_child, Money::from_dollars(1_000));
        assert_eq!(
            p.credits.vt_eitc_rate_with_children,
            Rate::percent("38").unwrap()
        );
        assert_eq!(
            p.credits.vt_eitc_rate_no_children,
            Rate::percent("100").unwrap()
        );

        let bad = PARAMS_TOML.replace("per_exemption", "exemption_amount");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_rate_schedules_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(99)),
            Money::ZERO
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(62_050)),
            Money::from_dollars(2_490)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(74_950)),
            Money::from_dollars(3_341)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(75_000)),
            Money::from_dollars(3_345)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(87_050)),
            Money::from_dollars(4_140)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfj, Money::from_dollars(8_500)),
            Money::from_dollars(286)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfj, Money::from_dollars(22_416)),
            Money::from_dollars(752)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfj, Money::from_dollars(324_100)),
            Money::from_dollars(20_187)
        );
    }

    #[test]
    fn fixture_vt_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_mfj_dependents_ctc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-mfj-dependents-ctc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_high_earner_minimum_tax() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-high-earner-minimum-tax.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_nonresident_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/vt/vt-nonresident-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["vt.nonresident".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn minimum_tax_eitc_100_pct_ctc_phaseout_and_charitable_credit() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // 3% minimum tax when AGI > $150,000 and taxable income is reduced (e.g. U.S. Treasury or capital loss)
        // Here Fed AGI = $160,000, Treasury int = $10,000 -> min tax = 3% * ($160k - $10k) = $4,500
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(160_000)));
        g.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(10_000)),
        );
        // VT TI = 150,000 - 7,650 - 5,300 = 137,050 -> Schedule X = $7,614 > $4,500
        assert_eq!(
            g.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(7_614))
        );

        // Childless 100% VT EITC & charitable credit (5% up to $1,000)
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(12_000)));
        g.set_value("us.1099-int.0.box3", Value::Money(Money::ZERO));
        g.set_value("us.eic.opt_out", Value::Bool(false));
        g.set_value("us.eic.qualifying_children", Value::Integer(0));
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(632)));
        assert_eq!(
            g.get_value("vt.in112.ii.l7").as_money(),
            Some(Money::from_dollars(632))
        );
        g.set_value(
            "vt.charitable_contributions",
            Value::Money(Money::from_dollars(25_000)),
        );
        assert_eq!(
            g.get_value("vt.in111.l13").as_money(),
            Some(Money::from_dollars(1_000))
        );

        // VT CTC phaseout ($125,000 - $174,000)
        g.set_value("us.person.0.relationship", Value::Enum("son".into()));
        g.set_value("us.person.0.dob", Value::Date(Date::new(2022, 5, 1)));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(125_001)));
        // 1 step -> $1,000 - $20 = $980
        assert_eq!(
            g.get_value("vt.in112.ii.l4").as_money(),
            Some(Money::from_dollars(980))
        );
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(174_001)));
        assert_eq!(g.get_value("vt.in112.ii.l4").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Vermont2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("in111", &g), Some(true));
        assert_eq!(m.form_required("vt.in111", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        // Refund / zero due -> PO Box 1881
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("VT".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(5_000)));
        let cover_ref = m.export_cover(&g).expect("export cover");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 1881")),
            "expected refund address: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        // Balance due -> PO Box 1779 + check instructions
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        let cover_due = m.export_cover(&g).expect("export cover");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 1779")),
            "expected balance due address: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Vermont Department of Taxes"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
