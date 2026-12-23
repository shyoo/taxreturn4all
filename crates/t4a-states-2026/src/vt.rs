//! Vermont tax year 2026 module (`vt` — Form IN-111, Schedules IN-112, IN-113, IN-117, and IN-153).
//!
//! Implements TY2026 Vermont full-year resident, part-year resident, and nonresident individual
//! income tax per `research/specs/2026/vt/resident.md`, `research/specs/2026/vt/phase2.md`,
//! `research/sources/vt-2026.toml`, and `research/sources/vt-2025.toml` (baseline structural forms
//! pending TY2026 PDFs):
//! - Federal AGI starting point (`Form IN-111` Line 1 = `us.f1040.l11b`, fallback `us.f1040.l11a`)
//! - Act 164 (H.933) `2025-12-31` IRC tie-in, with explicit `Unsupported` scope gates for
//!   `IRC §§ 168(k)/(n)` & large-business `§ 174A` decoupling (`vt.act164_business_depreciation_or_re`)
//!   and TY2026 `IRC § 1202(a)` QSBS exclusion add-back (`vt.act164_qsbs_addback`)
//! - Schedule IN-112 Part I modifications: non-VT municipal bond interest (`l3`), U.S. government
//!   obligations interest (`l7`), Schedule IN-153 Part I `$5,000` flat capital gains exclusion
//!   capped at `40%` of FTI (`l8`), taxable state income tax refund (`l10`), Social Security
//!   exemption (`l12`, `$55k–$65k` / `$70k–$80k` AGI phaseout with 2-decimal rounded ratio, `qss`
//!   in `$55k–$65k` tier) or mutually exclusive `$10,000` non-SS government pension alternative
//!   (`32 V.S.A. § 5830e(e)(1)`), Act 71 military retirement exemption (`l13`, `$125k–$175k`
//!   2-decimal rounded phaseout, combinable under `§ 5830e(e)(2)`), Railroad Retirement (`l14`),
//!   and TY2026 Student Loan Interest Deduction (`Lines 17(a)–(c)`, AGI `<= $120,000` Single/other
//!   or `<= $200,000` Joint), flowing through `Schedule IN-112 Line 20` to `Form IN-111 Line 2`
//! - TY2026 Vermont standard deduction (`$7,850` Single/MFS, `$11,800` HoH, `$15,700` MFJ/QSS +
//!   `$1,300` per age 65+ `dob < 1962-01-02` or blind federal box) and `$5,400` personal
//!   exemptions (`Lines 5a–5e`, separating taxpayer and spouse dependent claim status)
//! - TY2026 4-bracket schedules (`3.35%`/`6.60%`/`7.60%`/`8.75%`) via `$100`-bucket Tax Tables
//!   (`< $75,000`) and Tax Rate Schedules `X`, `Y-1`, `Y-2`, `Z` (`>= $75,000`) with printed Base
//!   Tax amounts, plus `3%` Minimum Tax on `max(0, Federal AGI - U.S. obligations interest)` when
//!   `Federal AGI > $150,000` (`32 V.S.A. § 5822(a)(6)`)
//! - Nonrefundable `5%` charitable contribution credit (`Lines 11–13`, max `$1,000`), VT
//!   withholding & estimated payments (`l26a`, `l26b`), and Schedule IN-112 Part II refundable
//!   credits (`72%` Child & Dependent Care Credit, `$1,000`/child VT Child Tax Credit for children
//!   age 6 or under `dob >= 2020-01-01` phased out `$20/$1,000` over `$125,000` AGI, VT EITC at
//!   `38%` with qualifying children or `100%` childless, and `$250` Veteran Tax Credit)
//! - Explicit `Unsupported` scope gates (`vt.scope`)

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    prorate_by_ratio, register_tier1_resident_interview, register_tier2_ostc_interview,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
};

/// Embedded TY2026 Vermont parameters (no separate `params/vt.toml` needed).
pub const PARAMS_TOML: &str = r#"# Vermont parameters for tax year 2026 (returns filed in 2027).
#
# Every group carries `source`: citations into documents registered in
# research/sources/vt-2026.toml and baseline structural forms in research/sources/vt-2025.toml.
# Amounts are dollar strings (parsed into Money); rates are percent strings ("8.75" = 8.75%).
# Filing-status keys: single | mfj | mfs | hoh | qss.

[regime]
source = "vt-leg.vsa32-5822.2026; vt-leg.vsa32-5824.2026; vt-tax.in111.2025 p.1; vt-tax.in111-instr.2025 p.3"
regime = "progressive_brackets"
starting_point = "federal_agi"
primary_form = "Form IN-111"
filing_due_date = "2027-04-15"
irc_conformity_date = "2025-12-31"

[tax_brackets]
source = "vt-tax.in114-instr.2026 p.2; vt-tax.withholding-tables.2026 pp.1-2; vt-leg.vsa32-5822.2026; vt-tax.tax-tables.2025"
note = "Indexed TY2026 Vermont brackets (3.35% / 6.60% / 7.60% / 8.75%). Taxable income < $75,000 uses $100-bucket Tax Tables ([0, 100) = $0); >= $75,000 uses Schedules X, Y-1, Y-2, Z with printed Base Tax constants. For Federal AGI > $150,000, Form IN-111 Line 8 is max(bracket tax, 3% of max(0, Federal AGI - U.S. obligations interest))."
table_cutoff = "75000"
single = [
    { over = "0", rate = "3.35" },
    { over = "50750", rate = "6.60" },
    { over = "122850", rate = "7.60" },
    { over = "256300", rate = "8.75" },
]
mfj = [
    { over = "0", rate = "3.35" },
    { over = "84700", rate = "6.60" },
    { over = "204750", rate = "7.60" },
    { over = "312050", rate = "8.75" },
]
mfs = [
    { over = "0", rate = "3.35" },
    { over = "42350", rate = "6.60" },
    { over = "102375", rate = "7.60" },
    { over = "156025", rate = "8.75" },
]
hoh = [
    { over = "0", rate = "3.35" },
    { over = "68000", rate = "6.60" },
    { over = "175500", rate = "7.60" },
    { over = "284150", rate = "8.75" },
]
qss = [
    { over = "0", rate = "3.35" },
    { over = "84700", rate = "6.60" },
    { over = "204750", rate = "7.60" },
    { over = "312050", rate = "8.75" },
]

[minimum_tax]
source = "vt-leg.vsa32-5822.2026 (32 V.S.A. § 5822(a)(6)); vt-tax.in111.2025 p.1 Line 8; vt-tax.in111-instr.2025 p.7 Line 8"
agi_threshold = "150000"
rate = "3"

[standard_deduction]
source = "vt-tax.fall-symposium.2026 p.133; vt-tax.in111.2025 p.1; vt-tax.in111-instr.2025 p.7 Line 4"
note = "Plus $1,300 for each federal Form 1040 age 65+ (born before Jan 2, 1962) or blind box checked."
single = "7850"
mfj = "15700"
mfs = "7850"
hoh = "11800"
qss = "15700"
additional_65_or_blind = "1300"
aged_born_before = "1962-01-02"

[exemptions]
source = "vt-tax.fall-symposium.2026 p.134; vt-tax.gb1210.2026; vt-tax.withholding-tables.2026 p.2; vt-tax.in111.2025 Lines 5a-5e; vt-tax.in111-instr.2025 p.7"
per_exemption = "5400"

[modifications]
source = "vt-tax.fall-symposium.2026 pp.134-135; vt-leg.vsa32-5830e.2026; vt-tax.in112.2025 p.1; vt-tax.in112-instr.2025 pp.1-4; vt-tax.in153.2025 pp.1-2; vt-tax.in153-instr.2025 p.1"
note = "Under 32 V.S.A. § 5830e, taxpayer may choose either Social Security exemption OR contributory non-SS-covered government pension exemption (max $10,000), both using a 2-decimal rounded phaseout factor (qss in $55k-$65k tier). Act 71 military retirement exemption (Line 13) is combinable with one other § 5830e exemption and phases out over $125,000-$175,000 AGI (2-decimal rounded). Railroad Retirement is 100% exempt. Schedule IN-153 allows a $5,000 flat capital gains exclusion (or Part II 40% up to $350,000), capped at 40% of Federal Taxable Income. Schedule IN-112 Part I Lines 17(a)-(c) allow excess student loan interest for AGI <= $120,000 (Single/other) or <= $200,000 (Joint)."
us_govt_interest_exempt = true
railroad_retirement_exempt = true
capital_gains_flat_exclusion_max = "5000"
capital_gains_fti_cap_rate = "40"
capital_gains_percentage_rate = "40"
capital_gains_percentage_cap = "350000"
ss_full_threshold_mfj = "70000"
ss_zero_threshold_mfj = "80000"
ss_full_threshold_other = "55000"
ss_zero_threshold_other = "65000"
ss_phaseout_width = "10000"
govt_pension_non_ss_max = "10000"
military_retirement_full_agi = "125000"
military_retirement_zero_agi = "175000"
student_loan_agi_limit_joint = "200000"
student_loan_agi_limit_other = "120000"

[credits]
source = "vt-leg.vsa32-5828b.2026; vt-leg.vsa32-5830f.2026; vt-tax.in111-instr.2025 p.7 Lines 11-13; vt-tax.in112-instr.2025 pp.4-5"
note = "Charitable credit is nonrefundable 5% of first $20,000 (max $1,000). Refundable credits (Schedule IN-112 Part II): 72% fed Child & Dependent Care Credit; VT Child Tax Credit $1,000 per child age 6 or under on Dec. 31, 2026 (born 2020-2026, phased out by $20 per $1,000 or fraction over $125,000 AGI, $0 above $174,000); VT EITC is 38% of fed EITC with >=1 qualifying child and 100% of fed EITC with 0 qualifying children; Veteran Tax Credit $250 (AGI <= $25,000, phasing out to $0 at $30,000)."
charitable_credit_rate = "5"
charitable_eligible_cap = "20000"
charitable_credit_cap = "1000"
child_care_rate = "72"
ctc_per_child = "1000"
ctc_born_min_year = 2020
ctc_born_max_year = 2026
ctc_phaseout_start = "125000"
ctc_phaseout_step = "1000"
ctc_phaseout_reduction_per_step = "20"
ctc_phaseout_zero_above = "174000"
vt_eitc_rate_with_children = "38"
vt_eitc_rate_no_children = "100"
veteran_credit_max = "250"
veteran_agi_full = "25000"
veteran_agi_zero = "30000"
"#;

const CITE_IN111: &str =
    "vt-tax.fall-symposium.2026 pp.133-134; vt-tax.in111.2025; vt-tax.in111-instr.2025 pp.5-10";
const CITE_IN112: &str = "vt-tax.fall-symposium.2026 pp.134-135; vt-leg.vsa32-5828b.2026; vt-leg.vsa32-5830e.2026; vt-leg.vsa32-5830f.2026; vt-tax.in112.2025; vt-tax.in112-instr.2025 pp.1-5";
const CITE_IN113: &str = "vt-leg.vsa32-5822.2026; vt-tax.fall-symposium.2026 p.23; vt-tax.in113.2025 pp.1-2; vt-tax.in113-instr.2025 pp.1-2";
const CITE_IN117: &str = "vt-tax.fall-symposium.2026 pp.36-40, 134; vt-tax.in117.2025 p.1; vt-tax.in117-instr.2025 pp.1-2";
const CITE_IN153: &str = "vt-tax.in153.2025 pp.1-2; vt-tax.in153-instr.2025 p.1";
const CITE_TAX: &str = "vt-tax.in114-instr.2026 p.2; vt-tax.withholding-tables.2026 pp.1-2; vt-leg.vsa32-5822.2026; vt-tax.tax-tables.2025";
const CITE_ACT164: &str = "vt-tax.legislative-highlights.2026 pp.4-5, 7; vt-tax.legislative-highlights-web.2026; vt-tax.fall-symposium.2026 pp.4, 25-28, 31; vt-leg.vsa32-5824.2026";
const CITE_SCOPE: &str = "vt-tax.in113.2025; vt-tax.in119.2025; vt-tax.in119-instr.2025; vt-tax.in114-instr.2026 p.1; vt-tax.in111-instr.2025 pp.5-8";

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
    pub irc_conformity_date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
    pub table_cutoff: Money,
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
    pub student_loan_agi_limit_joint: Money,
    pub student_loan_agi_limit_other: Money,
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

/// Verified TY2026 Vermont tax parameters.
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
    /// Parses a Vermont TOML parameter string into [`Params`].
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    /// Loads and caches the embedded TY2026 Vermont [`Params`].
    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid TY2026 vt PARAMS_TOML"))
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

fn first_present_money(ctx: &EvalContext, primary: &str, fallback: &str) -> Money {
    if !ctx.get(primary).is_absent() {
        ctx.get_money(primary)
    } else {
        ctx.get_money(fallback)
    }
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

/// Computes a 2-decimal rounded phaseout factor `round_2((zero - agi) / width)` clamped to `[0, 1]`.
fn phaseout_factor_2dec(agi: Money, full: Money, zero: Money) -> Rate {
    if agi <= full {
        Rate::ONE
    } else if agi >= zero {
        Rate::ZERO
    } else {
        let width = zero - full;
        (zero - agi)
            .ratio(width)
            .unwrap_or(Rate::ZERO)
            .round_places(2)
            .clamp_unit()
    }
}

fn dependents_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn value_is_active(val: &Value) -> bool {
    match val {
        Value::Absent => false,
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Text(s) | Value::Enum(s) => !s.is_empty(),
        Value::Date(_) => true,
    }
}

fn eval_vt_schedule(status: FilingStatus, brackets: &[Bracket], amount: Money) -> Money {
    // Printed rounded VT Base Tax amounts per 2026 Form IN-114 Instructions p. 2 (Schedules X, Y-1, Y-2, Z):
    // Single (X):    $0 @ $0; $1,700 @ $50,750; $6,459 @ $122,850; $16,601 @ $256,300
    // MFJ/QSS (Y-1): $0 @ $0; $2,837 @ $84,700; $10,761 @ $204,750; $18,916 @ $312,050
    // MFS (Y-2):     $0 @ $0; $1,419 @ $42,350; $5,380 @ $102,375; $9,458 @ $156,025
    // HOH (Z):       $0 @ $0; $2,278 @ $68,000; $9,373 @ $175,500; $17,630 @ $284,150
    let bases: [Money; 4] = match status {
        FilingStatus::Single => [
            Money::ZERO,
            Money::from_dollars(1_700),
            Money::from_dollars(6_459),
            Money::from_dollars(16_601),
        ],
        FilingStatus::Mfj | FilingStatus::Qss => [
            Money::ZERO,
            Money::from_dollars(2_837),
            Money::from_dollars(10_761),
            Money::from_dollars(18_916),
        ],
        FilingStatus::Mfs => [
            Money::ZERO,
            Money::from_dollars(1_419),
            Money::from_dollars(5_380),
            Money::from_dollars(9_458),
        ],
        FilingStatus::Hoh => [
            Money::ZERO,
            Money::from_dollars(2_278),
            Money::from_dollars(9_373),
            Money::from_dollars(17_630),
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

/// Computes Form IN-111 Line 8 base tax using the VT `$100`-bucket Tax Tables (`< $75,000`,
/// `[0, 100) = $0`) and TY2026 Tax Rate Schedules X/Y-1/Y-2/Z (`>= $75,000`).
fn compute_vt_base_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let table_limit = params.tax_brackets.table_cutoff;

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
                | "adopted_child"
                | "brother"
                | "sister"
                | "half_brother"
                | "half_sister"
                | "half_sibling"
                | "stepbrother"
                | "stepsister"
                | "step_sibling"
                | "grandchild"
                | "niece"
                | "nephew"
                | "niece_nephew"
                | "descendant"
        );
        if !is_child_rel {
            continue;
        }
        if let Some(cit) = ctx.get_str(&format!("{prefix}citizenship"))
            && !matches!(
                cit,
                "us_citizen" | "us_national" | "us_resident_alien" | "us_resident"
            )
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
            || ctx.get_bool(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
            || ctx.get_bool(&format!("{prefix}lived_with_taxpayer_all_year"))
            || (dob.year == max_year && months_val.as_integer().unwrap_or(0) > 0)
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

fn compute_student_loan_interest_excess(ctx: &EvalContext) -> Money {
    if !ctx.get("vt.student_loan_interest_excess").is_absent() {
        return ctx
            .get_money("vt.student_loan_interest_excess")
            .non_negative()
            .round_dollars();
    }
    let paid = if !ctx.get("vt.student_loan_interest_paid").is_absent() {
        ctx.get_money("vt.student_loan_interest_paid")
            .non_negative()
    } else {
        (ctx.sum_money("us.1098-e.*.box1") + ctx.get_money("us.sch1.student_loan_interest_paid"))
            .non_negative()
    };
    let fed_ded = ctx.get_money("us.sch1.l21").non_negative();
    (paid - fed_ded).non_negative().round_dollars()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("vt.residency").map(str::trim) {
            Some("part_year_resident" | "part_year") => Self::PartYear,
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

fn effective_vt_wages(ctx: &EvalContext, res: Residency) -> Money {
    if !ctx.get("vt.in113.vt_wages").is_absent() {
        return ctx.get_money("vt.in113.vt_wages").non_negative();
    }
    match res {
        Residency::FullYear => Money::ZERO,
        Residency::Nonresident => sum_state_w2_wages(ctx, "VT").non_negative(),
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "VT").non_negative()
            } else {
                ctx.get_money("us.f1040.l1z").non_negative()
            }
        }
    }
}

fn is_qualifying_in117_jurisdiction(code: &str) -> bool {
    matches!(
        code,
        // 41 income-taxing U.S. states (excluding VT and 9 no-tax states) + D.C.
        "AL" | "AR"
            | "AZ"
            | "CA"
            | "CO"
            | "CT"
            | "DC"
            | "DE"
            | "GA"
            | "HI"
            | "IA"
            | "ID"
            | "IL"
            | "IN"
            | "KS"
            | "KY"
            | "LA"
            | "MA"
            | "MD"
            | "ME"
            | "MI"
            | "MN"
            | "MO"
            | "MS"
            | "MT"
            | "NC"
            | "ND"
            | "NE"
            | "NJ"
            | "NM"
            | "NY"
            | "OH"
            | "OK"
            | "OR"
            | "PA"
            | "RI"
            | "SC"
            | "UT"
            | "VA"
            | "WI"
            | "WV"
            // Canadian provinces (Schedule IN-117 allows taxes paid to a Canadian province net of Form 1116 credit)
            | "AB"
            | "BC"
            | "MB"
            | "NB"
            | "NL"
            | "NS"
            | "ON"
            | "PE"
            | "QC"
            | "SK"
    )
}

struct OstcEligibility {
    residency: Residency,
    local_or_foreign_flag: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("vt.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("vt.ostc.is_local_or_foreign_non_canadian");
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "VT"
        );
        let territory_or_foreign_code = !other_upper.is_empty()
            && !no_tax_jurisdiction
            && !is_qualifying_in117_jurisdiction(&other_upper);
        Self {
            residency,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

/// Splits a 6-decimal `[0, 1]` ratio into `(integer_pct, four_digit_fraction)` for `IN-111 Line 15`.
fn split_in111_l15_parts(rate: Rate) -> (String, String) {
    let clamped = rate.clamp_unit();
    let num = clamped.numerator();
    let den = clamped.denominator();
    let scaled = ((num * 1_000_000 + den / 2) / den).clamp(0, 1_000_000);
    let integer_part = scaled / 10_000;
    let frac_part = scaled % 10_000;
    (integer_part.to_string(), format!("{frac_part:04}"))
}

/// Vermont TY2026 [`StateModule`] (`Form IN-111`, `Schedule IN-112`, `Schedule IN-113`,
/// `Schedule IN-117`, and `Schedule IN-153`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Vermont2026;

impl StateModule for Vermont2026 {
    fn state_code(&self) -> &str {
        "vt"
    }

    fn display_name(&self) -> &str {
        "Vermont"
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
                "vt.in113",
                "Schedule IN-113 — Vermont Income Adjustment Calculations",
            ),
            StateFormMeta::new(
                "vt.in117",
                "Schedule IN-117 — Credit for Income Tax Paid to Other State or Canadian Province",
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending final 2026 Form IN-111 / Schedule IN-112 release.
        Some(false)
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
            "TY2026 paper Form IN-111 PDF export is disabled pending final 2026 Vermont Department of Taxes forms.".into(),
            "Attach a complete copy of federal Form 1040 (and schedules) plus state copies of Forms W-2 and 1099 showing VT tax withheld.".into(),
            "Sign and date Form IN-111 page 2 in blue or black ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Vermont Department of Taxes\" and include 2026 Form IN-116.".into(),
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
            // Line 1: Federal Adjusted Gross Income (prefer l11b, fallback l11a)
            money_node(
                g,
                "vt.in111.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b (fallback us.f1040.l11a) rounded to whole dollars",
                CITE_IN111,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| first_present_money(ctx, "us.f1040.l11b", "us.f1040.l11a").round_dollars(),
            )?;

            // Schedule IN-112 Part I Additions
            money_node(
                g,
                "vt.in112.l3",
                "Non-Vermont state and local obligations interest",
                "vt.non_vt_muni_interest (or vt.in112.non_vt_muni)",
                CITE_IN112,
                &["vt.non_vt_muni_interest", "vt.in112.non_vt_muni"],
                |ctx| {
                    first_present_money(ctx, "vt.in112.non_vt_muni", "vt.non_vt_muni_interest")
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
                "If min(Sch D l15, l16) > 0 and l7a >= 0: min($5,000, max(0, min(l15, l16) - (l18 + l19)))",
                CITE_IN153,
                &[
                    "us.schd.l15",
                    "us.schd.l16",
                    "us.schd.l18",
                    "us.schd.l19",
                    "us.f1040.l7a",
                ],
                |ctx| {
                    let net_ltcg = ctx
                        .get_money("us.schd.l15")
                        .min(ctx.get_money("us.schd.l16"));
                    if net_ltcg <= Money::ZERO || ctx.get_money("us.f1040.l7a") < Money::ZERO {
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
                "vt.in153.l18",
                "Schedule IN-153 Part II 40% percentage exclusion (capped at $350,000)",
                "$0 in Tier 1 (Part II triggers Unsupported)",
                CITE_IN153,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "vt.in153.l21",
                "Allowable capital gains exclusion (Schedule IN-153 Part III)",
                "min(max(vt.in153.l9, vt.in153.l18), 40% * us.f1040.l15)",
                CITE_IN153,
                &["vt.in153.l9", "vt.in153.l18", "us.f1040.l15"],
                |ctx| {
                    let fti = ctx.get_money("us.f1040.l15");
                    if fti <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let cap = fti.mul_rate_dollars(
                        Params::load().modifications.capital_gains_fti_cap_rate,
                    );
                    let best = ctx
                        .get_money("vt.in153.l9")
                        .max(ctx.get_money("vt.in153.l18"));
                    best.min(cap)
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
                "2-decimal phaseout factor * us.f1040.l6b (or mutually exclusive CSRS/non-SS govt pension up to $10,000; qss in $55k-$65k tier)",
                CITE_IN112,
                &[
                    "us.filing_status",
                    "vt.in111.l1",
                    "us.f1040.l6b",
                    "vt.govt_pension_non_ss_amount",
                    "vt.qualifying_pension_income",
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
                    let factor = phaseout_factor_2dec(agi, full, zero);
                    if factor == Rate::ZERO {
                        return Money::ZERO;
                    }
                    let ss_exempt = ctx
                        .get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate_dollars(factor);
                    let pension = first_present_money(
                        ctx,
                        "vt.qualifying_pension_income",
                        "vt.govt_pension_non_ss_amount",
                    );
                    let govt_exempt = pension
                        .non_negative()
                        .min(mods.govt_pension_non_ss_max)
                        .mul_rate_dollars(factor);
                    ss_exempt.max(govt_exempt)
                },
            )?;

            money_node(
                g,
                "vt.in112.l13",
                "Military retirement income exemption (Act 71, 32 V.S.A. § 5830e(d))",
                "Full exclusion <= $125,000 AGI, 2-decimal rounded phaseout to $0 at $175,000 AGI",
                CITE_IN112,
                &[
                    "vt.in111.l1",
                    "vt.military_retirement",
                    "vt.military_retirement_income",
                ],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let mil = first_present_money(
                        ctx,
                        "vt.military_retirement_income",
                        "vt.military_retirement",
                    )
                    .non_negative();
                    if mil.is_zero() {
                        return Money::ZERO;
                    }
                    let agi = ctx.get_money("vt.in111.l1");
                    let factor = phaseout_factor_2dec(
                        agi,
                        mods.military_retirement_full_agi,
                        mods.military_retirement_zero_agi,
                    );
                    mil.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "vt.in112.l14",
                "Railroad Retirement benefits",
                "vt.railroad_retirement (or vt.railroad_retirement_income)",
                CITE_IN112,
                &["vt.railroad_retirement", "vt.railroad_retirement_income"],
                |ctx| {
                    first_present_money(
                        ctx,
                        "vt.railroad_retirement_income",
                        "vt.railroad_retirement",
                    )
                    .non_negative()
                    .round_dollars()
                },
            )?;

            // Schedule IN-112 Part I Lines 17(a)-(c): Student Loan Interest Deduction (TY2026, resident/PY only)
            money_node(
                g,
                "vt.in112.l17a",
                "Total student loan interest paid (Schedule IN-112 Line 17a)",
                "vt.student_loan_interest_paid (or federal 1098-E / Sch 1 paid); $0 for nonresidents",
                CITE_IN112,
                &[
                    "vt.residency",
                    "vt.student_loan_interest_excess",
                    "vt.student_loan_interest_paid",
                    "us.1098-e.*.box1",
                    "us.sch1.student_loan_interest_paid",
                    "us.sch1.l21",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    if !ctx.get("vt.student_loan_interest_excess").is_absent() {
                        (ctx.get_money("vt.student_loan_interest_excess").non_negative()
                            + ctx.get_money("us.sch1.l21").non_negative())
                        .round_dollars()
                    } else if !ctx.get("vt.student_loan_interest_paid").is_absent() {
                        ctx.get_money("vt.student_loan_interest_paid")
                            .non_negative()
                            .round_dollars()
                    } else {
                        (ctx.sum_money("us.1098-e.*.box1")
                            + ctx.get_money("us.sch1.student_loan_interest_paid"))
                        .non_negative()
                        .round_dollars()
                    }
                },
            )?;

            money_node(
                g,
                "vt.in112.l17b",
                "Student loan interest deducted federally (Schedule IN-112 Line 17b)",
                "us.sch1.l21 ($0 for nonresidents)",
                CITE_IN112,
                &["vt.residency", "us.sch1.l21"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    ctx.get_money("us.sch1.l21").non_negative().round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in112.l17c",
                "Vermont student loan interest deduction (Schedule IN-112 Line 17c)",
                "max(0, l17a - l17b) if resident/part-year and AGI <= $200,000 (MFJ) or <= $120,000 (all other filers), else $0",
                CITE_IN112,
                &[
                    "vt.residency",
                    "us.filing_status",
                    "vt.in111.l1",
                    "vt.student_loan_interest_excess",
                    "vt.student_loan_interest_paid",
                    "us.1098-e.*.box1",
                    "us.sch1.student_loan_interest_paid",
                    "us.sch1.l21",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    let mods = &Params::load().modifications;
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("vt.in111.l1");
                    let limit = if status == FilingStatus::Mfj {
                        mods.student_loan_agi_limit_joint
                    } else {
                        mods.student_loan_agi_limit_other
                    };
                    if agi > limit {
                        return Money::ZERO;
                    }
                    compute_student_loan_interest_excess(ctx)
                },
            )?;

            money_node(
                g,
                "vt.in112.l19",
                "Total subtractions",
                "l7 + l8 + l10 + l12 + l13 + l14 + l17c",
                CITE_IN112,
                &[
                    "vt.in112.l7",
                    "vt.in112.l8",
                    "vt.in112.l10",
                    "vt.in112.l12",
                    "vt.in112.l13",
                    "vt.in112.l14",
                    "vt.in112.l17c",
                ],
                |ctx| {
                    ctx.get_money("vt.in112.l7")
                        + ctx.get_money("vt.in112.l8")
                        + ctx.get_money("vt.in112.l10")
                        + ctx.get_money("vt.in112.l12")
                        + ctx.get_money("vt.in112.l13")
                        + ctx.get_money("vt.in112.l14")
                        + ctx.get_money("vt.in112.l17c")
                },
            )?;

            money_node(
                g,
                "vt.in112.l20",
                "Net modifications to Federal AGI (Schedule IN-112 Line 20)",
                "vt.in112.l6 - vt.in112.l19",
                CITE_IN112,
                &["vt.in112.l6", "vt.in112.l19"],
                |ctx| ctx.get_money("vt.in112.l6") - ctx.get_money("vt.in112.l19"),
            )?;

            money_node(
                g,
                "vt.in111.l2",
                "Net modifications to Federal AGI",
                "vt.in112.l20",
                CITE_IN111,
                &["vt.in112.l20"],
                |ctx| ctx.get_money("vt.in112.l20"),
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

            // Standard deduction and personal exemptions
            let sd_cite = p.standard_deduction.source.clone();
            money_node(
                g,
                "vt.in111.l4",
                "Vermont standard deduction",
                "Base ($7,850/$15,700/$11,800) + $1,300 per federal age 65+ (dob < 1962-01-02) or blind box",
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
                "1 (if taxpayer not dependent) + 1 (if MFJ and spouse not dependent) + dependents",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.dependents.total",
                    "us.dependents.count",
                ],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let p_tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let p_sp = i64::from(
                        status == FilingStatus::Mfj
                            && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    p_tp + p_sp + dependents_count(ctx)
                },
            )?;

            money_node(
                g,
                "vt.in111.l5e",
                "Vermont personal exemption deduction",
                "vt.in111.l5d * $5,400",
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
                "2026 VT Tax Tables (< $75k) / Rate Schedules X/Y-1/Y-2/Z (>= $75k), floored at 3% * max(0, Fed AGI - US obligations) if Fed AGI > $150,000",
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
                "vt.in111.l9",
                "Net adjustment to Vermont tax (Schedule IN-119 Part I)",
                "$0 in Tier 1",
                CITE_IN111,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "vt.in111.l10",
                "Vermont income tax with adjustment",
                "vt.in111.l8 + vt.in111.l9",
                CITE_IN111,
                &["vt.in111.l8", "vt.in111.l9"],
                |ctx| ctx.get_money("vt.in111.l8") + ctx.get_money("vt.in111.l9"),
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

            money_node(
                g,
                "vt.in111.l13",
                "Charitable contribution credit",
                "min($1,000, 5% * min($20,000, vt.in111.l11))",
                CITE_IN111,
                &["vt.in111.l11"],
                |ctx| {
                    let cp = &Params::load().credits;
                    let gifts = ctx
                        .get_money("vt.in111.l11")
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

            // Schedule IN-113: Vermont Income Adjustment Calculations (Lines 14-35)
            money_node(
                g,
                "vt.in113.l14a",
                "Total income (Schedule IN-113 Line 14A)",
                "round_dollars(us.f1040.l9) (fallback vt.in111.l1 + us.f1040.l10)",
                CITE_IN113,
                &["us.f1040.l9", "vt.in111.l1", "us.f1040.l10"],
                |ctx| {
                    if !ctx.get("us.f1040.l9").is_absent() {
                        ctx.get_money("us.f1040.l9").round_dollars()
                    } else {
                        (ctx.get_money("vt.in111.l1") + ctx.get_money("us.f1040.l10"))
                            .round_dollars()
                    }
                },
            )?;

            let mut in113_14b_deps = vec![
                "vt.residency",
                "vt.in113.l14a",
                "vt.in113.vt_wages",
                "vt.in113.vt_other_total_income",
                "vt.in113.vt_other_income",
                "us.f1040.l1z",
            ];
            in113_14b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "vt.in113.l14b",
                "Vermont portion of total income (Schedule IN-113 Line 14B)",
                "FY: vt.in113.l14a; PY/NR: round_dollars(effective_vt_wages + vt_other_total_income)",
                CITE_IN113,
                &in113_14b_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return ctx.get_money("vt.in113.l14a");
                    }
                    let wages = effective_vt_wages(ctx, res);
                    let other_total = first_present_money(
                        ctx,
                        "vt.in113.vt_other_total_income",
                        "vt.in113.vt_other_income",
                    );
                    (wages + other_total).round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in113.l27",
                "Adjusted gross income (Schedule IN-113 Line 27)",
                "vt.in111.l1",
                CITE_IN113,
                &["vt.in111.l1"],
                |ctx| ctx.get_money("vt.in111.l1"),
            )?;

            let mut in113_28_deps = vec![
                "vt.residency",
                "vt.in113.l27",
                "vt.in113.vt_wages",
                "vt.in113.vt_other_income",
                "us.f1040.l1z",
            ];
            in113_28_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "vt.in113.l28",
                "Vermont portion of adjusted gross income (Schedule IN-113 Line 28)",
                "FY: vt.in113.l27; PY/NR: round_dollars(effective_vt_wages + vt.in113.vt_other_income)",
                CITE_IN113,
                &in113_28_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return ctx.get_money("vt.in113.l27");
                    }
                    let wages = effective_vt_wages(ctx, res);
                    let other = ctx.get_money("vt.in113.vt_other_income");
                    (wages + other).round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in113.l29",
                "Non-Vermont income (Schedule IN-113 Line 29)",
                "FY: $0; PY/NR: vt.in113.l27 - vt.in113.l28",
                CITE_IN113,
                &["vt.residency", "vt.in113.l27", "vt.in113.l28"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        Money::ZERO
                    } else {
                        ctx.get_money("vt.in113.l27") - ctx.get_money("vt.in113.l28")
                    }
                },
            )?;

            money_node(
                g,
                "vt.in113.l30",
                "Adjusted gross income carried to Part II (Schedule IN-113 Line 30)",
                "vt.in113.l27",
                CITE_IN113,
                &["vt.in113.l27"],
                |ctx| ctx.get_money("vt.in113.l27"),
            )?;

            money_node(
                g,
                "vt.in113.l31",
                "Non-Vermont income carried to Part II (Schedule IN-113 Line 31)",
                "vt.in113.l29",
                CITE_IN113,
                &["vt.in113.l29"],
                |ctx| ctx.get_money("vt.in113.l29"),
            )?;

            money_node(
                g,
                "vt.in113.l32",
                "Vermont-exempt military pay (Schedule IN-113 Line 32)",
                "round_dollars(max(0, vt.in113.exempt_military_pay))",
                CITE_IN113,
                &["vt.in113.exempt_military_pay"],
                |ctx| {
                    ctx.get_money("vt.in113.exempt_military_pay")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in113.l33",
                "Total non-Vermont and exempt military income (Schedule IN-113 Line 33)",
                "vt.in113.l31 + vt.in113.l32",
                CITE_IN113,
                &["vt.in113.l31", "vt.in113.l32"],
                |ctx| ctx.get_money("vt.in113.l31") + ctx.get_money("vt.in113.l32"),
            )?;

            money_node(
                g,
                "vt.in113.l34",
                "Vermont income subject to tax (Schedule IN-113 Line 34)",
                "vt.in113.l27 - vt.in113.l33",
                CITE_IN113,
                &["vt.in113.l27", "vt.in113.l33"],
                |ctx| ctx.get_money("vt.in113.l27") - ctx.get_money("vt.in113.l33"),
            )?;

            node(
                g,
                "vt.in113.l35",
                "Vermont income adjustment percentage (Schedule IN-113 Line 35)",
                "1.000000 for FY with exempt_military_pay == 0; else 0.000000 if l34 <= 0, 1.000000 if l30 <= 0 or l34 >= l30, else clamp_unit(round_6(l34 / l30))",
                CITE_IN113,
                &["vt.residency", "vt.in113.l30", "vt.in113.l32", "vt.in113.l34"],
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    let l32 = ctx.get_money("vt.in113.l32");
                    if res == Residency::FullYear && l32.is_zero() {
                        return Value::Rate(Rate::ONE);
                    }
                    let l34 = ctx.get_money("vt.in113.l34");
                    let l30 = ctx.get_money("vt.in113.l30");
                    if l34 <= Money::ZERO {
                        return Value::Rate(Rate::ZERO);
                    }
                    if l30 <= Money::ZERO || l34 >= l30 {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(compute_apportionment_ratio(
                        l34,
                        l30,
                        ApportionmentRatioConfig {
                            decimal_places: 6,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            node(
                g,
                "vt.in111.l15",
                "Income adjustment percentage (Form IN-111 Line 15)",
                "vt.in113.l35",
                CITE_IN111,
                &["vt.in113.l35"],
                |ctx| Value::Rate(ctx.get_rate("vt.in113.l35").unwrap_or(Rate::ZERO)),
            )?;

            money_node(
                g,
                "vt.in111.l16",
                "Adjusted Vermont income tax (Form IN-111 Line 16)",
                "round_dollars(vt.in111.l14 * vt.in111.l15)",
                CITE_IN111,
                &["vt.in111.l14", "vt.in111.l15"],
                |ctx| {
                    let ratio = ctx.get_rate("vt.in111.l15").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("vt.in111.l14"), ratio, true)
                },
            )?;

            // Schedule IN-117: Credit for Income Tax Paid to Other State or Canadian Province
            money_node(
                g,
                "vt.in117.l2",
                "AGI earned in and taxed by other state or Canadian province (Schedule IN-117 Line 2)",
                "Eligible FY/PY: min(max(0, vt.ostc.qualifying_income), max(0, vt.in111.l1)) ($0 if NR or ineligible)",
                CITE_IN117,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.ostc.other_state",
                    "vt.ostc.is_local_or_foreign_non_canadian",
                    "vt.ostc.qualifying_income",
                    "vt.in111.l1",
                ],
                |ctx| {
                    if !ctx.get_bool("vt.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("vt.in111.l1").non_negative())
                },
            )?;

            money_node(
                g,
                "vt.in117.l4",
                "Non-VT municipal interest taxed in both jurisdictions (Schedule IN-117 Line 4)",
                "min(max(0, vt.ostc.other_state_muni_additions), vt.in112.l3) ($0 if ineligible)",
                CITE_IN117,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.ostc.other_state",
                    "vt.ostc.is_local_or_foreign_non_canadian",
                    "vt.ostc.other_state_muni_additions",
                    "vt.in112.l3",
                ],
                |ctx| {
                    if !ctx.get_bool("vt.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.ostc.other_state_muni_additions")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("vt.in112.l3"))
                },
            )?;

            money_node(
                g,
                "vt.in117.l7",
                "U.S. government interest subtracted in other state/province (Schedule IN-117 Line 7)",
                "min(max(0, vt.ostc.other_state_us_int_sub), vt.in112.l7) ($0 if ineligible)",
                CITE_IN117,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.ostc.other_state",
                    "vt.ostc.is_local_or_foreign_non_canadian",
                    "vt.ostc.other_state_us_int_sub",
                    "vt.in112.l7",
                ],
                |ctx| {
                    if !ctx.get_bool("vt.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.ostc.other_state_us_int_sub")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("vt.in112.l7"))
                },
            )?;

            money_node(
                g,
                "vt.in117.l9",
                "Modified AGI taxed in both jurisdictions (Schedule IN-117 Line 9)",
                "max(0, (vt.in117.l2 + vt.in117.l4) - vt.in117.l7)",
                CITE_IN117,
                &["vt.in117.l2", "vt.in117.l4", "vt.in117.l7"],
                |ctx| {
                    ((ctx.get_money("vt.in117.l2") + ctx.get_money("vt.in117.l4"))
                        - ctx.get_money("vt.in117.l7"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in117.l17",
                "Vermont modified AGI denominator (Schedule IN-117 Line 17)",
                "max(0, max(0, vt.in111.l1) + vt.in112.l3 - vt.in112.l7)",
                CITE_IN117,
                &["vt.in111.l1", "vt.in112.l3", "vt.in112.l7"],
                |ctx| {
                    (ctx.get_money("vt.in111.l1").non_negative() + ctx.get_money("vt.in112.l3")
                        - ctx.get_money("vt.in112.l7"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in117.l18",
                "Vermont income tax base (Schedule IN-117 Line 18)",
                "vt.in111.l14",
                CITE_IN117,
                &["vt.in111.l14"],
                |ctx| ctx.get_money("vt.in111.l14"),
            )?;

            money_node(
                g,
                "vt.in117.l19",
                "Computed Vermont tax credit limit (Schedule IN-117 Line 19)",
                "round_dollars(l18 * clamp_unit(l9 / l17)) ($0 if l9 <= 0 or l17 <= 0)",
                CITE_IN117,
                &["vt.in117.l9", "vt.in117.l17", "vt.in117.l18"],
                |ctx| {
                    let l9 = ctx.get_money("vt.in117.l9");
                    let l17 = ctx.get_money("vt.in117.l17");
                    if l9 <= Money::ZERO || l17 <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let ratio = l9.ratio(l17).unwrap_or(Rate::ZERO).clamp_unit();
                    ctx.get_money("vt.in117.l18").mul_rate_dollars(ratio)
                },
            )?;

            money_node(
                g,
                "vt.in117.l20",
                "Net income tax paid to other state or Canadian province (Schedule IN-117 Line 20)",
                "max(0, vt.ostc.tax_paid) ($0 if not claimed or ineligible)",
                CITE_IN117,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.ostc.other_state",
                    "vt.ostc.is_local_or_foreign_non_canadian",
                    "vt.ostc.tax_paid",
                ],
                |ctx| {
                    if !ctx.get_bool("vt.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in117.l21",
                "Allowable credit for income tax paid to other state/province (2025 IN-117 Line 21)",
                "min(vt.in117.l19, vt.in117.l20) for FY/PY residents ($0 with Error if NR, local/non-Canadian foreign/territory, or no-tax/VT jurisdiction)",
                CITE_IN117,
                &[
                    "vt.residency",
                    "vt.other_state_credit_claimed",
                    "vt.ostc.other_state",
                    "vt.ostc.is_local_or_foreign_non_canadian",
                    "vt.in117.l19",
                    "vt.in117.l20",
                ],
                |ctx| {
                    if !ctx.get_bool("vt.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency == Residency::Nonresident {
                        ctx.emit_error(
                            "Vermont Schedule IN-117 credit for income taxes paid to another state or Canadian province is not available to nonresidents",
                            vec![
                                "vt.other_state_credit_claimed".into(),
                                "vt.residency".into(),
                            ],
                            Some(CITE_IN117.into()),
                        );
                        return Money::ZERO;
                    }
                    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["vt.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("vt.ostc.is_local_or_foreign_non_canadian".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("vt.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Vermont Schedule IN-117 applies only to income taxes paid to another U.S. state, D.C., or a Canadian province; local/city taxes, U.S. territories, and non-Canadian foreign taxes do not qualify",
                            ids,
                            Some(CITE_IN117.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Vermont Schedule IN-117 does not allow a credit for {} because it does not impose a qualifying individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "vt.ostc.other_state".into(),
                                "vt.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_IN117.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.in117.l19")
                        .min(ctx.get_money("vt.in117.l20"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in117.l26",
                "Allowable other-state/province credit (TY2026 Schedule IN-117 Line 26)",
                "vt.in117.l21",
                CITE_IN117,
                &["vt.in117.l21"],
                |ctx| ctx.get_money("vt.in117.l21"),
            )?;

            money_node(
                g,
                "vt.in111.l17",
                "Other state credit (Schedule IN-117 Line 26)",
                "vt.in117.l26",
                CITE_IN117,
                &["vt.in117.l26"],
                |ctx| ctx.get_money("vt.in117.l26"),
            )?;

            money_node(
                g,
                "vt.in111.l18",
                "Vermont tax credits (Schedule IN-119 Part II)",
                "$0 in Tier 1",
                CITE_IN111,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "vt.in111.l19",
                "Total Vermont credits (Lines 17 + 18)",
                "vt.in111.l17 + vt.in111.l18",
                CITE_IN111,
                &["vt.in111.l17", "vt.in111.l18"],
                |ctx| ctx.get_money("vt.in111.l17") + ctx.get_money("vt.in111.l18"),
            )?;

            money_node(
                g,
                "vt.in111.l20",
                "Vermont income tax after credits",
                "max(0, vt.in111.l16 - vt.in111.l19)",
                CITE_IN111,
                &["vt.in111.l16", "vt.in111.l19"],
                |ctx| {
                    (ctx.get_money("vt.in111.l16") - ctx.get_money("vt.in111.l19")).non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in111.l21",
                "Child Care Contributions for self-employed individuals",
                "$0 in Tier 1",
                CITE_IN111,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "vt.in111.l22",
                "Vermont use tax due",
                "vt.use_tax_due (or vt.use_tax)",
                CITE_IN111,
                &["vt.use_tax_due", "vt.use_tax"],
                |ctx| {
                    first_present_money(ctx, "vt.use_tax", "vt.use_tax_due")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "vt.in111.l23",
                "Vermont tax and use tax",
                "vt.in111.l20 + vt.in111.l21 + vt.in111.l22",
                CITE_IN111,
                &["vt.in111.l20", "vt.in111.l21", "vt.in111.l22"],
                |ctx| {
                    ctx.get_money("vt.in111.l20")
                        + ctx.get_money("vt.in111.l21")
                        + ctx.get_money("vt.in111.l22")
                },
            )?;

            money_node(
                g,
                "vt.in111.l24e",
                "Total voluntary contributions",
                "$0 in Tier 1",
                CITE_IN111,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "vt.in111.l25",
                "Total Vermont taxes",
                "vt.in111.l23 + vt.in111.l24e",
                CITE_IN111,
                &["vt.in111.l23", "vt.in111.l24e"],
                |ctx| ctx.get_money("vt.in111.l23") + ctx.get_money("vt.in111.l24e"),
            )?;

            // Schedule IN-112 Part II Refundable Credits (resident/PY only; $0 for nonresidents)
            money_node(
                g,
                "vt.in112.ii.l2",
                "Vermont child and dependent care credit",
                "72% * us.f2441.l11 ($0 for nonresidents)",
                CITE_IN112,
                &["vt.residency", "us.f2441.l11"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    ctx.get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate_dollars(Params::load().credits.child_care_rate)
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l4",
                "Vermont child tax credit (32 V.S.A. § 5830f)",
                "$1,000 per child born 2020-2026 (age <= 6 on 2026-12-31), phased down $20 per $1,000 (or fraction) over $125,000 AGI ($0 > $174,000 or nonresident)",
                CITE_IN112,
                &["vt.residency", "vt.in111.l1", "us.person.*.**"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let agi = ctx.get_money("vt.in111.l1");
                    if agi > cp.ctc_phaseout_zero_above {
                        return Money::ZERO;
                    }
                    let count =
                        count_vt_ctc_children(ctx, cp.ctc_born_min_year, cp.ctc_born_max_year);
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
                "38% of federal EIC with qualifying children, or 100% with 0 qualifying children ($0 for nonresidents)",
                CITE_IN112,
                &[
                    "vt.residency",
                    "us.eic.opt_out",
                    "us.f1040.l27a",
                    "us.eic.qualifying_children",
                    "us.f1040.qualifying_children_count",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        || ctx.get_bool("us.eic.opt_out")
                    {
                        return Money::ZERO;
                    }
                    let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
                    if fed_eic.is_zero() {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let qc = if !ctx.get("us.eic.qualifying_children").is_absent() {
                        ctx.get_integer("us.eic.qualifying_children")
                    } else {
                        ctx.get_integer("us.f1040.qualifying_children_count")
                    };
                    let rate = if qc > 0 {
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
                "$250 if vt.veteran_credit_eligible and AGI <= $25,000, phasing out to $0 at $30,000 ($0 for nonresidents)",
                CITE_IN112,
                &["vt.residency", "vt.veteran_credit_eligible", "vt.in111.l1"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        || !ctx.get_bool("vt.veteran_credit_eligible")
                    {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let agi = ctx.get_money("vt.in111.l1");
                    let factor = phaseout_factor_2dec(agi, cp.veteran_agi_full, cp.veteran_agi_zero);
                    cp.veteran_credit_max.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l13",
                "Total full-year Vermont refundable tax credits",
                "l2 + l4 + l7 + l12 ($0 for nonresidents)",
                CITE_IN112,
                &[
                    "vt.residency",
                    "vt.in112.ii.l2",
                    "vt.in112.ii.l4",
                    "vt.in112.ii.l7",
                    "vt.in112.ii.l12",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        return Money::ZERO;
                    }
                    ctx.get_money("vt.in112.ii.l2")
                        + ctx.get_money("vt.in112.ii.l4")
                        + ctx.get_money("vt.in112.ii.l7")
                        + ctx.get_money("vt.in112.ii.l12")
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l14",
                "Vermont portion of total income (Schedule IN-112 Part II Line 14)",
                "vt.in113.l14b",
                CITE_IN112,
                &["vt.in113.l14b"],
                |ctx| ctx.get_money("vt.in113.l14b"),
            )?;

            money_node(
                g,
                "vt.in112.ii.l15",
                "Total income (Schedule IN-112 Part II Line 15)",
                "vt.in113.l14a",
                CITE_IN112,
                &["vt.in113.l14a"],
                |ctx| ctx.get_money("vt.in113.l14a"),
            )?;

            node(
                g,
                "vt.in112.ii.l16",
                "Part-year resident refundable credits percentage (Schedule IN-112 Part II Line 16)",
                "FY: 1.0000; NR: 0.0000; PY: 0.0000 if l14b <= 0, 1.0000 if l14a <= 0 or l14b >= l14a, else clamp_unit(round_4(l14b / l14a))",
                CITE_IN112,
                &["vt.residency", "vt.in113.l14a", "vt.in113.l14b"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => Value::Rate(Rate::ONE),
                    Residency::Nonresident => Value::Rate(Rate::ZERO),
                    Residency::PartYear => {
                        let l14b = ctx.get_money("vt.in113.l14b");
                        let l14a = ctx.get_money("vt.in113.l14a");
                        if l14b <= Money::ZERO {
                            Value::Rate(Rate::ZERO)
                        } else if l14a <= Money::ZERO || l14b >= l14a {
                            Value::Rate(Rate::ONE)
                        } else {
                            Value::Rate(compute_apportionment_ratio(
                                l14b,
                                l14a,
                                ApportionmentRatioConfig {
                                    decimal_places: 4,
                                    cap_at_one: true,
                                },
                            ))
                        }
                    }
                },
            )?;

            money_node(
                g,
                "vt.in112.ii.l17",
                "Allowable Vermont refundable tax credits (Schedule IN-112 Part II Line 17)",
                "FY: vt.in112.ii.l13; PY: round_dollars(vt.in112.ii.l13 * vt.in112.ii.l16); NR: $0",
                CITE_IN112,
                &["vt.residency", "vt.in112.ii.l13", "vt.in112.ii.l16"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("vt.in112.ii.l13"),
                    Residency::PartYear => {
                        let ratio = ctx.get_rate("vt.in112.ii.l16").unwrap_or(Rate::ZERO);
                        prorate_by_ratio(ctx.get_money("vt.in112.ii.l13"), ratio, true)
                    }
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            // Payments & Refund / Owed
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "vt.in111.l26a",
                "2026 Vermont income tax withheld",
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
                "2026 estimated and extension payments",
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
                "vt.in112.ii.l17",
                CITE_IN111,
                &["vt.in112.ii.l17"],
                |ctx| ctx.get_money("vt.in112.ii.l17"),
            )?;

            for (id, label) in [
                (
                    "vt.in111.l26d",
                    "2026 Vermont real estate withholding (Form RW-171)",
                ),
                (
                    "vt.in111.l26e",
                    "2026 nonresident estimated tax payments (Schedule K-1VT)",
                ),
                ("vt.in111.l28a", "Refund credited to 2027 estimated tax"),
                ("vt.in111.l28b", "Refund credited to 2027 property tax bill"),
                (
                    "vt.in111.l31",
                    "Interest and penalty on underpayment of estimated tax",
                ),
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

            money_node(
                g,
                "vt.in111.l26f",
                "Total payments and credits",
                "l26a + l26b + l26c + l26d + l26e",
                CITE_IN111,
                &[
                    "vt.in111.l26a",
                    "vt.in111.l26b",
                    "vt.in111.l26c",
                    "vt.in111.l26d",
                    "vt.in111.l26e",
                ],
                |ctx| {
                    ctx.get_money("vt.in111.l26a")
                        + ctx.get_money("vt.in111.l26b")
                        + ctx.get_money("vt.in111.l26c")
                        + ctx.get_money("vt.in111.l26d")
                        + ctx.get_money("vt.in111.l26e")
                },
            )?;

            money_node(
                g,
                "vt.in111.l27",
                "Overpayment",
                "max(0, vt.in111.l26f - vt.in111.l25)",
                CITE_IN111,
                &["vt.in111.l26f", "vt.in111.l25"],
                |ctx| {
                    (ctx.get_money("vt.in111.l26f") - ctx.get_money("vt.in111.l25")).non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in111.l29",
                "Refund",
                "max(0, vt.in111.l27 - vt.in111.l28a - vt.in111.l28b)",
                CITE_IN111,
                &["vt.in111.l27", "vt.in111.l28a", "vt.in111.l28b"],
                |ctx| {
                    (ctx.get_money("vt.in111.l27")
                        - ctx.get_money("vt.in111.l28a")
                        - ctx.get_money("vt.in111.l28b"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in111.l30",
                "Amount due",
                "max(0, vt.in111.l25 - vt.in111.l26f)",
                CITE_IN111,
                &["vt.in111.l25", "vt.in111.l26f"],
                |ctx| {
                    (ctx.get_money("vt.in111.l25") - ctx.get_money("vt.in111.l26f")).non_negative()
                },
            )?;

            money_node(
                g,
                "vt.in111.l32",
                "Total balance due",
                "vt.in111.l30 + vt.in111.l31",
                CITE_IN111,
                &["vt.in111.l30", "vt.in111.l31"],
                |ctx| ctx.get_money("vt.in111.l30") + ctx.get_money("vt.in111.l31"),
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
                (
                    "vt.in111.l0.filing.single",
                    "Filing status: Single",
                    FilingStatus::Single,
                ),
                (
                    "vt.in111.l0.filing.mfj",
                    "Filing status: Married/Civil Union Filing Jointly",
                    FilingStatus::Mfj,
                ),
                (
                    "vt.in111.l0.filing.mfs",
                    "Filing status: Married/Civil Union Filing Separately",
                    FilingStatus::Mfs,
                ),
                (
                    "vt.in111.l0.filing.hoh",
                    "Filing status: Head of Household",
                    FilingStatus::Hoh,
                ),
                (
                    "vt.in111.l0.filing.qss",
                    "Filing status: Qualifying Surviving Spouse",
                    FilingStatus::Qss,
                ),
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
                "us.dependents.total (fallback us.dependents.count)",
                CITE_IN111,
                &["us.dependents.total", "us.dependents.count"],
                dependents_count,
            )?;

            node(
                g,
                "vt.in111.l15.integer",
                "Income adjustment percentage integer part",
                "Integer percent portion of vt.in111.l15 (0-100)",
                CITE_IN111,
                &["vt.in111.l15"],
                |ctx| {
                    let rate = ctx.get_rate("vt.in111.l15").unwrap_or(Rate::ZERO);
                    Value::Text(split_in111_l15_parts(rate).0)
                },
            )?;
            node(
                g,
                "vt.in111.l15.fraction",
                "Income adjustment percentage fractional part",
                "Four-digit fractional percent portion of vt.in111.l15 (0000-9999)",
                CITE_IN111,
                &["vt.in111.l15"],
                |ctx| {
                    let rate = ctx.get_rate("vt.in111.l15").unwrap_or(Rate::ZERO);
                    Value::Text(split_in111_l15_parts(rate).1)
                },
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
                "Vermont Tier 2 scope validation",
                "Validates residency values and guards mixed-residency joint returns, multi-state OSTC, Act 164 OBBBA § 168(k)/(n) & § 174A decoupling, Act 164 § 1202(a) QSBS add-back, IN-153 Part II, IN-119, SE Child Care Contribution, unsplit muni interest, and vt.unsupported.*",
                CITE_SCOPE,
                &[
                    "vt.residency",
                    "vt.nr.joint_mixed_residency",
                    "vt.ostc.multi_state",
                    "vt.act164_business_depreciation_or_re",
                    "vt.act164_qsbs_addback",
                    "vt.capital_gains.percentage_exclusion_claimed",
                    "vt.non_vt_muni_interest",
                    "vt.in112.non_vt_muni",
                    "vt.in119_adjustments_claimed",
                    "vt.child_care_contribution_se",
                    "us.f1040.l2a",
                    "vt.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("vt.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Unrecognized Vermont residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["vt.residency".to_string()],
                            Some(CITE_IN113.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.nr.joint_mixed_residency") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont married filing jointly returns with differing spousal residency (TB-55 separate/recomputed filing) are outside Tier 2 scope",
                            vec!["vt.nr.joint_mixed_residency".to_string()],
                            Some(CITE_IN111.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.ostc.multi_state") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont Schedule IN-117 credits for multiple other states or Canadian provinces on a single return are outside Tier 2 scope",
                            vec!["vt.ostc.multi_state".to_string()],
                            Some(CITE_IN117.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.act164_business_depreciation_or_re") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Act 164 (H.933) Vermont decoupling from federal OBBBA IRC §§ 168(k)/(n) accelerated depreciation and large-business § 174A domestic R&E expensing is outside Tier 2 scope",
                            vec!["vt.act164_business_depreciation_or_re".to_string()],
                            Some(CITE_ACT164.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.act164_qsbs_addback") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Act 164 Sec. 55a TY2026 add-back of federal IRC § 1202(a) Qualified Small Business Stock (QSBS) exclusion is outside Tier 2 scope",
                            vec!["vt.act164_qsbs_addback".to_string()],
                            Some(CITE_ACT164.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.capital_gains.percentage_exclusion_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont Schedule IN-153 Part II 40% percentage capital gains exclusion ($350,000 cap) is outside Tier 2 scope",
                            vec!["vt.capital_gain_percentage_exclusion".to_string()],
                            Some(CITE_IN153.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("vt.non_vt_muni_interest").is_absent()
                        && ctx.get("vt.in112.non_vt_muni").is_absent()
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
                            "Vermont Schedule IN-119 adjustments (Line 9) and nonrefundable credits (Line 18) are outside Tier 2 scope",
                            vec!["vt.in119_adjustments".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    if ctx.get_bool("vt.child_care_contribution_se") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Vermont 0.11% self-employed Child Care Contribution (Form IN-111 Line 21) is outside Tier 2 scope",
                            vec!["vt.child_care_contribution".to_string()],
                            Some(CITE_SCOPE.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("vt.unsupported.*") {
                        if value_is_active(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Vermont Tier 2 scope"),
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
        register_tier1_resident_interview(registry, "vt", "Vermont", CITE_IN111, false);
        register_tier2_ostc_interview(registry, "vt", "Vermont", CITE_IN117);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("vt.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("vt.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "vt.in113.vt_wages",
                QuestionKind::Money,
                "vt",
                "Vermont-sourced wages (Schedule IN-113 Line 1B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Vermont-sourced W-2 wages; defaults to VT W-2 wages (or federal Line 1z for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(CITE_IN113),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.in113.vt_other_income",
                QuestionKind::Money,
                "vt",
                "Vermont-sourced non-wage income net of VT adjustments (Schedule IN-113 Lines 2B-25B)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed override for Vermont-sourced non-wage federal income net of Vermont-sourced federal adjustments (resident-period + NR VT-source for part-year residents).")
            .with_condition(is_pynr)
            .with_citation(CITE_IN113),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.in113.vt_other_total_income",
                QuestionKind::Money,
                "vt",
                "Vermont-sourced non-wage gross income before federal adjustments (Schedule IN-113 Line 14B)",
            )
            .with_topic("state_nonresident")
            .with_help("Optional override for Vermont-sourced non-wage gross income before federal adjustments (defaults to vt.in113.vt_other_income).")
            .with_condition(is_pynr)
            .with_citation(CITE_IN113),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.in113.exempt_military_pay",
                QuestionKind::Money,
                "vt",
                "Vermont-exempt military pay included in Federal AGI (Schedule IN-113 Line 32)",
            )
            .with_topic("state_nonresident")
            .with_help("Active-duty pay earned outside Vermont, up to $2,000 National Guard/Reserve pay if AGI < $50,000, or armed services student loan repayment.")
            .with_citation(CITE_IN113),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "vt",
                "Married spouses with differing Vermont residency electing separate/recomputed filing (TB-55)",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing jointly with differing Vermont residency periods/statuses and electing TB-55 separate/recomputed filing; triggers an out-of-scope diagnostic.")
            .with_condition(is_pynr_mfj)
            .with_citation(CITE_IN111),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.ostc.other_state_muni_additions",
                QuestionKind::Money,
                "vt",
                "Non-Vermont municipal interest taxed by both Vermont and the other state/province (Schedule IN-117 Line 4)",
            )
            .with_topic("state_credits")
            .with_help("Portion of non-Vermont state/local obligation interest also taxed by the other jurisdiction (capped at Schedule IN-112 Line 3).")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_IN117),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.ostc.other_state_us_int_sub",
                QuestionKind::Money,
                "vt",
                "U.S. government interest subtracted by the other state/province (Schedule IN-117 Line 7)",
            )
            .with_topic("state_credits")
            .with_help("Portion of U.S. government obligations interest subtracted in the other jurisdiction (capped at Schedule IN-112 Line 7).")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_IN117),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.ostc.is_local_or_foreign_non_canadian",
                QuestionKind::Bool,
                "vt",
                "Tax was paid to a city/county local government or a foreign country outside Canada",
            )
            .with_topic("state_credits")
            .with_help("Schedule IN-117 allows taxes paid to another U.S. state, D.C., or a Canadian province (net of federal Form 1116 credit), but bars local/city taxes and non-Canadian foreign taxes.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_IN117),
        );

        registry.register_question(
            QuestionDef::new(
                "vt.ostc.multi_state",
                QuestionKind::Bool,
                "vt",
                "Claiming Schedule IN-117 credits for more than one state or Canadian province",
            )
            .with_topic("state_credits")
            .with_help("Multiple Schedule IN-117 jurisdictions on one return trigger an out-of-scope diagnostic.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_IN117),
        );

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
                "Leave unchecked to use the automatic Schedule IN-153 Part I $5,000 flat capital gains exclusion; Part II 40% exclusion ($350,000 cap) triggers an out-of-scope diagnostic.",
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
                "Full exclusion <= $125,000 Federal AGI, 2-decimal rounded phaseout to $0 at $175,000 AGI (Schedule IN-112 Line 13).",
                CITE_IN112,
            ),
            (
                "vt.railroad_retirement",
                QuestionKind::Money,
                "Railroad Retirement benefits included in Federal AGI",
                "100% exempt on Schedule IN-112 Line 14.",
                CITE_IN112,
            ),
            (
                "vt.student_loan_interest_paid",
                QuestionKind::Money,
                "Total qualified student loan interest paid (Schedule IN-112 Line 17a)",
                "Total student loan interest paid; excess over federal Schedule 1 Line 21 is deductible if AGI <= $120,000 (Single/other) or <= $200,000 (Joint).",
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
                "vt.act164_business_depreciation_or_re",
                QuestionKind::Bool,
                "Claiming federal OBBBA § 168(k)/(n) depreciation or large-business § 174A R&E expensing",
                "Act 164 (H.933) decouples from OBBBA § 168(k)/(n) and large-business § 174A R&E; triggers an out-of-scope diagnostic.",
                CITE_ACT164,
            ),
            (
                "vt.act164_qsbs_addback",
                QuestionKind::Bool,
                "Claiming federal IRC § 1202(a) QSBS exclusion (Act 164 Sec. 55a add-back)",
                "TY2026 Vermont add-back of federal Qualified Small Business Stock exclusion triggers an out-of-scope diagnostic.",
                CITE_ACT164,
            ),
            (
                "vt.in119_adjustments_claimed",
                QuestionKind::Bool,
                "Schedule IN-119 federal tax adjustments or credits claimed",
                "Triggers out-of-scope diagnostic for Schedule IN-119.",
                CITE_SCOPE,
            ),
            (
                "vt.child_care_contribution_se",
                QuestionKind::Bool,
                "Subject to Vermont self-employed Child Care Contribution (Line 21)",
                "Triggers out-of-scope diagnostic for the 0.11% self-employed Child Care Contribution.",
                CITE_SCOPE,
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

/// Builds the Vermont TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Vermont2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("vt", module().as_ref());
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
            let actual = match graph.get_value(line_id) {
                Value::Money(m) => {
                    if m.cents() % 100 == 0 {
                        (m.cents() / 100).to_string()
                    } else {
                        m.to_string()
                    }
                }
                Value::Integer(i) => i.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Text(s) | Value::Enum(s) => s.clone(),
                other => format!("{other:?}"),
            };
            assert_eq!(
                &actual, expected_str,
                "line {line_id} mismatch in {}",
                scenario.meta.id
            );
        }
    }

    fn new_vt_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).expect("vt register_rules");
        g.recompute_all();
        g
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.regime.irc_conformity_date, "2025-12-31");
        assert_eq!(p.regime.filing_due_date, "2027-04-15");
        assert_eq!(p.tax_brackets.table_cutoff, Money::from_dollars(75_000));
        assert_eq!(p.tax_brackets.single[1].over, Money::from_dollars(50_750));
        assert_eq!(p.tax_brackets.single[2].over, Money::from_dollars(122_850));
        assert_eq!(p.tax_brackets.single[3].over, Money::from_dollars(256_300));
        assert_eq!(p.tax_brackets.mfj[1].over, Money::from_dollars(84_700));
        assert_eq!(p.tax_brackets.mfj[2].over, Money::from_dollars(204_750));
        assert_eq!(p.tax_brackets.mfj[3].over, Money::from_dollars(312_050));
        assert_eq!(p.tax_brackets.mfs[1].over, Money::from_dollars(42_350));
        assert_eq!(p.tax_brackets.mfs[2].over, Money::from_dollars(102_375));
        assert_eq!(p.tax_brackets.mfs[3].over, Money::from_dollars(156_025));
        assert_eq!(p.tax_brackets.hoh[1].over, Money::from_dollars(68_000));
        assert_eq!(p.tax_brackets.hoh[2].over, Money::from_dollars(175_500));
        assert_eq!(p.tax_brackets.hoh[3].over, Money::from_dollars(284_150));
        assert_eq!(p.standard_deduction.single, Money::from_dollars(7_850));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(15_700));
        assert_eq!(p.standard_deduction.mfs, Money::from_dollars(7_850));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(11_800));
        assert_eq!(p.standard_deduction.qss, Money::from_dollars(15_700));
        assert_eq!(
            p.standard_deduction.additional_65_or_blind,
            Money::from_dollars(1_300)
        );
        assert_eq!(p.standard_deduction.aged_born_before, "1962-01-02");
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(5_400));
        assert_eq!(p.minimum_tax.agi_threshold, Money::from_dollars(150_000));
        assert_eq!(p.minimum_tax.rate, Rate::percent("3").unwrap());
        assert_eq!(
            p.modifications.capital_gains_percentage_cap,
            Money::from_dollars(350_000)
        );
        assert_eq!(
            p.modifications.student_loan_agi_limit_other,
            Money::from_dollars(120_000)
        );
        assert_eq!(
            p.modifications.student_loan_agi_limit_joint,
            Money::from_dollars(200_000)
        );
        assert_eq!(p.credits.ctc_per_child, Money::from_dollars(1_000));
        assert_eq!(p.credits.ctc_born_min_year, 2020);
        assert_eq!(p.credits.ctc_born_max_year, 2026);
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
    fn zero_income_readiness_and_conformance() {
        let g = new_vt_graph();
        let diags: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity != Severity::Info)
            .collect();
        assert!(diags.is_empty(), "unexpected diagnostics at $0: {diags:?}");
        assert_eq!(g.get_value("vt.in111.l8").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("vt.in111.l25").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("vt.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("vt.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );

        let m = module();
        assert_eq!(m.state_code(), "vt");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.primary_form(), Some("vt.in111"));
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
    }

    #[test]
    fn tax_table_and_all_four_rate_schedules() {
        let p = Params::load();
        // $100-bucket Tax Table (< $75,000)
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(99)),
            Money::ZERO
        );
        // [33,400, 33,500) midpoint 33,450 * 3.35% = 1,120.575 -> $1,121 (Spec Ex 4 midpoint)
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfj, Money::from_dollars(33_400)),
            Money::from_dollars(1_121)
        );
        // [66,700, 66,800) midpoint 66,750: $1,700 + 16,000 * 6.60% = $2,756 (Spec Ex 1)
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(66_750)),
            Money::from_dollars(2_756)
        );
        // [74,900, 75,000) midpoint 74,950: $1,700 + 24,200 * 6.60% = $3,297.20 -> $3,297
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(74_950)),
            Money::from_dollars(3_297)
        );
        // Schedule X (>= $75,000): $75,000 -> $1,700 + 24,250 * 6.60% = $3,300.50 -> $3,301
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(75_000)),
            Money::from_dollars(3_301)
        );
        // Schedule X top bracket (> $256,300): $16,601 + 43,700 * 8.75% = $20,424.75 -> $20,425
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Single, Money::from_dollars(300_000)),
            Money::from_dollars(20_425)
        );
        // Schedule Y-1 (MFJ & QSS): $98,100 -> $2,837 + 13,400 * 6.60% = $3,721 (Spec Ex 2)
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfj, Money::from_dollars(98_100)),
            Money::from_dollars(3_721)
        );
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Qss, Money::from_dollars(350_000)),
            Money::from_dollars(22_237) // 18,916 + 37,950 * 8.75% = 22,236.625 -> 22,237
        );
        // Schedule Y-2 (MFS): $160,025 -> $9,458 + 4,000 * 8.75% = $9,808
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Mfs, Money::from_dollars(160_025)),
            Money::from_dollars(9_808)
        );
        // Schedule Z (HoH): $200,000 -> $9,373 + 24,500 * 7.60% = $11,235
        assert_eq!(
            compute_vt_base_tax(p, FilingStatus::Hoh, Money::from_dollars(200_000)),
            Money::from_dollars(11_235)
        );
    }

    #[test]
    fn worked_examples_from_spec() {
        // Worked Example 1: Single W-2 $80,000 (VT wh $3,000)
        let mut g1 = new_vt_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(80_000)));
        g1.set_value("us.w2.0.box15", Value::Text("VT".into()));
        g1.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(3_000)));
        assert_eq!(
            g1.get_value("vt.in111.l1").as_money(),
            Some(Money::from_dollars(80_000))
        );
        assert_eq!(
            g1.get_value("vt.in111.l4").as_money(),
            Some(Money::from_dollars(7_850))
        );
        assert_eq!(
            g1.get_value("vt.in111.l5e").as_money(),
            Some(Money::from_dollars(5_400))
        );
        assert_eq!(
            g1.get_value("vt.in111.l7").as_money(),
            Some(Money::from_dollars(66_750))
        );
        assert_eq!(
            g1.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(2_756))
        );
        assert_eq!(
            g1.get_value("vt.in111.l29").as_money(),
            Some(Money::from_dollars(244))
        );

        // Worked Example 2: MFJ + 1 child age 4 ($130,000 AGI, VT wh $4,000)
        let mut g2 = new_vt_graph();
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(130_000)));
        g2.set_value("us.dependents.total", Value::Integer(1));
        g2.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g2.set_value("us.person.0.dob", Value::Date(Date::new(2022, 5, 1)));
        g2.set_value("us.w2.0.box15", Value::Text("VT".into()));
        g2.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_000)));
        assert_eq!(
            g2.get_value("vt.in111.l4").as_money(),
            Some(Money::from_dollars(15_700))
        );
        assert_eq!(
            g2.get_value("vt.in111.l5e").as_money(),
            Some(Money::from_dollars(16_200))
        );
        assert_eq!(
            g2.get_value("vt.in111.l7").as_money(),
            Some(Money::from_dollars(98_100))
        );
        assert_eq!(
            g2.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(3_721))
        );
        assert_eq!(
            g2.get_value("vt.in112.ii.l4").as_money(),
            Some(Money::from_dollars(900))
        );
        assert_eq!(
            g2.get_value("vt.in111.l26f").as_money(),
            Some(Money::from_dollars(4_900))
        );
        assert_eq!(
            g2.get_value("vt.in111.l29").as_money(),
            Some(Money::from_dollars(1_179))
        );

        // Worked Example 3: High-income Single $200,000 (> $150k Minimum Tax Check)
        let mut g3 = new_vt_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(200_000)));
        assert_eq!(
            g3.get_value("vt.in111.l7").as_money(),
            Some(Money::from_dollars(186_750))
        );
        assert_eq!(
            g3.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(11_315))
        );
        assert_eq!(
            g3.get_value("vt.in111.l32").as_money(),
            Some(Money::from_dollars(11_315))
        );

        // Worked Example 4: Senior MFJ both 67 (dob 1959-04-01) + $75k Fed AGI incl. $25k SS
        let mut g4 = new_vt_graph();
        g4.set_value("us.filing_status", Value::Enum("mfj".into()));
        g4.set_value("us.taxpayer.dob", Value::Date(Date::new(1959, 4, 1)));
        g4.set_value("us.spouse.dob", Value::Date(Date::new(1959, 4, 1)));
        g4.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(75_000)));
        g4.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(25_000)));
        assert_eq!(
            g4.get_value("vt.in112.l12").as_money(),
            Some(Money::from_dollars(12_500))
        );
        assert_eq!(
            g4.get_value("vt.in111.l3").as_money(),
            Some(Money::from_dollars(62_500))
        );
        assert_eq!(
            g4.get_value("vt.in111.l4").as_money(),
            Some(Money::from_dollars(18_300))
        );
        assert_eq!(
            g4.get_value("vt.in111.l5e").as_money(),
            Some(Money::from_dollars(10_800))
        );
        assert_eq!(
            g4.get_value("vt.in111.l7").as_money(),
            Some(Money::from_dollars(33_400))
        );
        assert_eq!(
            g4.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(1_121))
        );
    }

    #[test]
    fn act164_qsbs_and_business_decoupling_and_scope_gates() {
        // Act 164 Sec. 55a QSBS add-back guard
        let mut g = new_vt_graph();
        g.set_value("vt.act164_qsbs_addback", Value::Bool(true));
        let u1: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(u1.len(), 1);
        assert_eq!(u1[0].ids, vec!["vt.act164_qsbs_addback".to_string()]);

        // Act 164 OBBBA § 168(k)/(n) & large-business § 174A decoupling guard
        let mut g2 = new_vt_graph();
        g2.set_value("vt.act164_business_depreciation_or_re", Value::Bool(true));
        let u2: Vec<_> = g2
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(u2.len(), 1);
        assert_eq!(
            u2[0].ids,
            vec!["vt.act164_business_depreciation_or_re".to_string()]
        );

        // Unsplit muni interest, IN-119, SE CCC, IN-153 Part II, and generic vt.unsupported.*
        let mut g3 = new_vt_graph();
        g3.set_value("us.f1040.l2a", Value::Money(Money::from_dollars(500)));
        g3.set_value("vt.in119_adjustments_claimed", Value::Bool(true));
        g3.set_value("vt.child_care_contribution_se", Value::Bool(true));
        g3.set_value(
            "vt.capital_gains.percentage_exclusion_claimed",
            Value::Bool(true),
        );
        g3.set_value("vt.unsupported.renter_credit", Value::Bool(true));
        let u3: Vec<_> = g3
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(u3.len(), 5, "expected 5 unsupported diagnostics: {u3:?}");
    }

    #[test]
    fn student_loan_interest_agi_cutoffs_and_retirement_distinctions() {
        let mut g = new_vt_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "vt.student_loan_interest_excess",
            Value::Money(Money::from_dollars(3_200)),
        );
        // Exactly $120,000 Single -> allowed
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(120_000)));
        assert_eq!(
            g.get_value("vt.in112.l17c").as_money(),
            Some(Money::from_dollars(3_200))
        );
        // $120,001 Single -> $0
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(120_001)));
        assert_eq!(g.get_value("vt.in112.l17c").as_money(), Some(Money::ZERO));

        // HoH uses $120,000 limit; QSS uses $120,000 limit; MFJ uses $200,000 limit
        g.set_value("us.filing_status", Value::Enum("qss".into()));
        assert_eq!(g.get_value("vt.in112.l17c").as_money(), Some(Money::ZERO));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(200_000)));
        assert_eq!(
            g.get_value("vt.in112.l17c").as_money(),
            Some(Money::from_dollars(3_200))
        );
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(200_001)));
        assert_eq!(g.get_value("vt.in112.l17c").as_money(), Some(Money::ZERO));

        // § 5830e: QSS is in $55k-$65k SS tier; military retirement uses 2-dec rounded phaseout and is combinable
        let mut gr = new_vt_graph();
        gr.set_value("us.filing_status", Value::Enum("qss".into()));
        gr.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(60_000)));
        gr.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(10_000)));
        gr.set_value(
            "vt.military_retirement",
            Value::Money(Money::from_dollars(20_000)),
        );
        gr.set_value(
            "vt.railroad_retirement",
            Value::Money(Money::from_dollars(5_000)),
        );
        // QSS at $60k: (65k - 60k) / 10k = 0.50 -> $5,000 SS; mil <= $125k -> $20,000; RRB -> $5,000
        assert_eq!(
            gr.get_value("vt.in112.l12").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            gr.get_value("vt.in112.l13").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            gr.get_value("vt.in112.l14").as_money(),
            Some(Money::from_dollars(5_000))
        );
        // IN-111 Line 2 flows from IN-112 Line 20
        assert_eq!(
            gr.get_value("vt.in112.l20").as_money(),
            Some(Money::from_dollars(-30_000))
        );
        assert_eq!(
            gr.get_value("vt.in111.l2").as_money(),
            Some(Money::from_dollars(-30_000))
        );

        // Military retirement 2-decimal rounding: AGI = $150,950 -> (175,000 - 150,950)/50,000 = 0.481 -> 0.48
        gr.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(150_950)));
        assert_eq!(
            gr.get_value("vt.in112.l13").as_money(),
            Some(Money::from_dollars(9_600)) // 20,000 * 0.48
        );
    }

    #[test]
    fn minimum_tax_us_bond_exclusion_and_dependent_exemptions() {
        // 3% Minimum Tax excludes U.S. Treasury interest:
        // Fed AGI = $180,000 with $120,000 US Treasury interest -> min_base = $60,000 -> min_tax = $1,800
        let mut g = new_vt_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(180_000)));
        g.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(120_000)),
        );
        // l3 = $60,000; l4 = $7,850; l5e = $5,400 -> l7 = $46,750 -> Tax Table [46,700, 46,800) = $1,568
        // Since min_tax = 3% * ($180k - $120k) = $1,800 > $1,568, l8 = $1,800!
        assert_eq!(
            g.get_value("vt.in111.l8").as_money(),
            Some(Money::from_dollars(1_800))
        );

        // Independent taxpayer vs spouse dependent claim status (Lines 5a-5e)
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.can_be_claimed_as_dependent",
            Value::Bool(false),
        );
        g.set_value("us.spouse.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.dependents.total", Value::Integer(1));
        assert_eq!(g.get_value("vt.in111.l5a").as_str(), Some("1"));
        assert_eq!(g.get_value("vt.in111.l5b").as_str(), Some("0"));
        assert_eq!(g.get_value("vt.in111.l5c").as_integer(), Some(1));
        assert_eq!(g.get_value("vt.in111.l5d").as_integer(), Some(2));
        assert_eq!(
            g.get_value("vt.in111.l5e").as_money(),
            Some(Money::from_dollars(10_800))
        );
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Vermont2026;
        let mut g = new_vt_graph();
        assert_eq!(m.form_required("in111", &g), Some(false));
        assert_eq!(m.form_required("vt.in111", &g), Some(false));
        assert_eq!(m.form_required("other", &g), Some(false));

        // Refund / zero due -> PO Box 1881
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(40_000)));
        g.set_value("us.w2.0.box15", Value::Text("VT".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(5_000)));
        let cover_ref = m.export_cover(&g).expect("export cover");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 1881"))
        );

        // Balance due -> PO Box 1779
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        let cover_due = m.export_cover(&g).expect("export cover");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 1779"))
        );
    }

    #[test]
    fn fixture_vt_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_mfj_dependents_ctc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-mfj-dependents-ctc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_investor_treasury_cg_student_loan() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-investor-treasury-cg-student-loan.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_high_earner_minimum_tax() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-high-earner-minimum-tax.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_vt_act164_qsbs_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/vt/vt-act164-qsbs-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["vt.act164_qsbs_addback".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"vt.in111".to_string()));
        assert!(form_ids.contains(&"vt.in112".to_string()));
        assert!(form_ids.contains(&"vt.in113".to_string()));
        assert!(form_ids.contains(&"vt.in117".to_string()));
        assert!(form_ids.contains(&"vt.in153".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "vt.residency",
            "vt.in113.vt_wages",
            "vt.in113.vt_other_income",
            "vt.in113.vt_other_total_income",
            "vt.in113.exempt_military_pay",
            "vt.nr.joint_mixed_residency",
            "vt.other_state_credit_claimed",
            "vt.ostc.other_state",
            "vt.ostc.qualifying_income",
            "vt.ostc.tax_paid",
            "vt.ostc.other_state_muni_additions",
            "vt.ostc.other_state_us_int_sub",
            "vt.ostc.is_local_or_foreign_non_canadian",
            "vt.ostc.multi_state",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = new_vt_graph();
        g.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g.set_value("vt.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("vt"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"vt.in113.vt_wages"));
        assert!(!fy_facts.contains(&"vt.in113.vt_other_income"));
        assert!(!fy_facts.contains(&"vt.in113.vt_other_total_income"));
        assert!(!fy_facts.contains(&"vt.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"vt.ostc.is_local_or_foreign_non_canadian"));
        assert!(!fy_facts.contains(&"vt.ostc.multi_state"));

        g.set_value("vt.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("vt"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"vt.in113.vt_wages"));
        assert!(nr_facts.contains(&"vt.in113.vt_other_income"));
        assert!(nr_facts.contains(&"vt.in113.vt_other_total_income"));
        assert!(nr_facts.contains(&"vt.in113.exempt_military_pay"));
        assert!(nr_facts.contains(&"vt.nr.joint_mixed_residency"));
        for q in nr_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("vt.in113.") || q.fact == "vt.nr.joint_mixed_residency")
        {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g.set_value("vt.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("vt"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"vt.ostc.other_state_muni_additions"));
        assert!(ostc_facts.contains(&"vt.ostc.other_state_us_int_sub"));
        assert!(ostc_facts.contains(&"vt.ostc.is_local_or_foreign_non_canadian"));
        assert!(ostc_facts.contains(&"vt.ostc.multi_state"));
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("vt.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_with_exact_rates_and_edge_cases() {
        let d = Money::from_dollars;

        // Worked Example 1: VT Nonresident (zero VT source)
        let mut g1 = new_vt_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("vt.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("NH".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("vt.in111.l7").as_money(), Some(d(86_750)));
        assert_eq!(g1.get_value("vt.in111.l8").as_money(), Some(d(4_076)));
        assert_eq!(g1.get_value("vt.in113.l34").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("vt.in113.l35").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("vt.in111.l15").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("vt.in111.l15.integer").as_str(), Some("0"));
        assert_eq!(g1.get_value("vt.in111.l15.fraction").as_str(), Some("0000"));
        assert_eq!(g1.get_value("vt.in111.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("vt.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Worked Example 2: VT Nonresident (> $150k Min Tax Check + IN-113)
        let mut g2 = new_vt_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("vt.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11b", Value::Money(d(200_000)));
        g2.set_value("us.w2.0.box15", Value::Text("VT".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(80_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(3_000)));
        g2.set_value("us.w2.1.box15", Value::Text("NH".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(120_000)));
        assert_eq!(g2.get_value("vt.in111.l7").as_money(), Some(d(186_750)));
        assert_eq!(g2.get_value("vt.in111.l8").as_money(), Some(d(11_315)));
        assert_eq!(
            g2.get_value("vt.in111.l15").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(g2.get_value("vt.in111.l15.integer").as_str(), Some("40"));
        assert_eq!(g2.get_value("vt.in111.l15.fraction").as_str(), Some("0000"));
        assert_eq!(g2.get_value("vt.in111.l16").as_money(), Some(d(4_526)));
        assert_eq!(
            g2.get_value("vt.summary.total_tax").as_money(),
            Some(d(4_526))
        );
        assert_eq!(g2.get_value("vt.in111.l30").as_money(), Some(d(1_526)));

        // Worked Example 3: VT Part-Year (IN-113 + IN-112 Prorated CTC/EITC)
        let mut g3 = new_vt_graph();
        g3.set_value("us.filing_status", Value::Enum("hoh".into()));
        g3.set_value("vt.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g3.set_value("vt.in113.vt_wages", Value::Money(d(20_000)));
        g3.set_value("us.dependents.total", Value::Integer(1));
        g3.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g3.set_value("us.person.0.dob", Value::Date(Date::new(2022, 5, 1)));
        g3.set_value("us.f1040.l27a", Value::Money(d(4_000)));
        g3.set_value("us.eic.qualifying_children", Value::Integer(1));
        assert_eq!(g3.get_value("vt.in111.l7").as_money(), Some(d(17_400)));
        assert_eq!(g3.get_value("vt.in111.l8").as_money(), Some(d(585)));
        assert_eq!(
            g3.get_value("vt.in111.l15").as_rate(),
            Some(Rate::decimal("0.500000").unwrap())
        );
        assert_eq!(g3.get_value("vt.in111.l16").as_money(), Some(d(293)));
        assert_eq!(g3.get_value("vt.in112.ii.l13").as_money(), Some(d(2_520)));
        assert_eq!(
            g3.get_value("vt.in112.ii.l16").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        assert_eq!(g3.get_value("vt.in111.l26c").as_money(), Some(d(1_260)));
        assert_eq!(g3.get_value("vt.in111.l29").as_money(), Some(d(967)));

        // Worked Example 4: VT Full-Year Resident Schedule IN-117 OSTC (NY + Treasury Int)
        let mut g4 = new_vt_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11b", Value::Money(d(100_500)));
        g4.set_value("us.1099-int.0.box3", Value::Money(d(500)));
        g4.set_value("vt.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("vt.ostc.other_state", Value::Text("NY".into()));
        g4.set_value("vt.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("vt.ostc.tax_paid", Value::Money(d(2_500)));
        assert_eq!(g4.get_value("vt.in111.l3").as_money(), Some(d(100_000)));
        assert_eq!(g4.get_value("vt.in111.l7").as_money(), Some(d(86_750)));
        assert_eq!(g4.get_value("vt.in111.l8").as_money(), Some(d(4_076)));
        assert_eq!(g4.get_value("vt.in117.l9").as_money(), Some(d(40_000)));
        assert_eq!(g4.get_value("vt.in117.l17").as_money(), Some(d(100_000)));
        assert_eq!(g4.get_value("vt.in117.l19").as_money(), Some(d(1_630)));
        assert_eq!(g4.get_value("vt.in111.l17").as_money(), Some(d(1_630)));
        assert_eq!(g4.get_value("vt.in111.l20").as_money(), Some(d(2_446)));
        assert_eq!(
            g4.get_value("vt.summary.total_tax").as_money(),
            Some(d(2_446))
        );

        // Edge cases:
        // 1. FY $0 income -> IN-111 Line 15 = 1.000000 (100.0000%), IN-112 II L16 = 1.0000
        let g_zero = new_vt_graph();
        assert_eq!(g_zero.get_value("vt.in111.l15").as_rate(), Some(Rate::ONE));
        assert_eq!(
            g_zero.get_value("vt.in111.l15.integer").as_str(),
            Some("100")
        );
        assert_eq!(
            g_zero.get_value("vt.in111.l15.fraction").as_str(),
            Some("0000")
        );
        assert_eq!(
            g_zero.get_value("vt.in112.ii.l16").as_rate(),
            Some(Rate::ONE)
        );

        // 2. FY with exempt_military_pay > 0 uses IN-113 Line 35; 6-dec rounding & cap at 1.000000
        let mut g_edge = new_vt_graph();
        g_edge.set_value("us.filing_status", Value::Enum("single".into()));
        g_edge.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g_edge.set_value("us.f1040.l11b", Value::Money(d(90_000)));
        g_edge.set_value("vt.in113.exempt_military_pay", Value::Money(d(30_000)));
        // (90,000 - 30,000) / 90,000 = 0.666667 (66.6667%)
        assert_eq!(
            g_edge.get_value("vt.in111.l15").as_rate(),
            Some(Rate::new(666_667, 1_000_000))
        );
        assert_eq!(
            g_edge.get_value("vt.in111.l15.integer").as_str(),
            Some("66")
        );
        assert_eq!(
            g_edge.get_value("vt.in111.l15.fraction").as_str(),
            Some("6667")
        );

        // 3. PY fallback to l1z when no W-2 state codes, vt_other_total_income split for L14B vs L28,
        //    and IN-113 cap at 1.000000 when VT income > everywhere AGI (non-VT loss)
        let mut g_py = new_vt_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("vt.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l1z", Value::Money(d(40_000)));
        g_py.set_value("us.f1040.l9", Value::Money(d(60_000)));
        g_py.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        g_py.set_value("vt.in113.vt_other_income", Value::Money(d(-10_000)));
        g_py.set_value("vt.in113.vt_other_total_income", Value::Money(d(5_000)));
        // L14B = 40,000 + 5,000 = 45,000 / 60,000 = 0.7500 (4-dec)
        // L28  = 40,000 - 10,000 = 30,000 / 50,000 = 0.600000 (6-dec)
        assert_eq!(g_py.get_value("vt.in113.l14b").as_money(), Some(d(45_000)));
        assert_eq!(
            g_py.get_value("vt.in112.ii.l16").as_rate(),
            Some(Rate::new(7_500, 10_000))
        );
        assert_eq!(g_py.get_value("vt.in113.l28").as_money(), Some(d(30_000)));
        assert_eq!(
            g_py.get_value("vt.in111.l15").as_rate(),
            Some(Rate::new(600_000, 1_000_000))
        );

        // Non-VT loss makes l30 <= 0 while l34 > 0 -> capped at 1.000000
        g_py.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(g_py.get_value("vt.in111.l15").as_rate(), Some(Rate::ONE));

        // 4. Nonresident zeros out Student Loan Interest (L17c) & IN-112 Part II (Child Care / Veteran / CTC / EITC)
        let mut g_nr = new_vt_graph();
        g_nr.set_value("us.filing_status", Value::Enum("single".into()));
        g_nr.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g_nr.set_value("us.f1040.l11b", Value::Money(d(25_000)));
        g_nr.set_value("vt.student_loan_interest_paid", Value::Money(d(2_500)));
        g_nr.set_value("us.f2441.l11", Value::Money(d(1_000)));
        g_nr.set_value("vt.veteran_credit_eligible", Value::Bool(true));
        assert_eq!(g_nr.get_value("vt.in112.l17c").as_money(), Some(d(2_500)));
        assert_eq!(g_nr.get_value("vt.in112.ii.l13").as_money(), Some(d(970)));
        g_nr.set_value("vt.residency", Value::Enum("nonresident".into()));
        assert_eq!(
            g_nr.get_value("vt.in112.l17c").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nr.get_value("vt.in112.ii.l2").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nr.get_value("vt.in112.ii.l12").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nr.get_value("vt.in112.ii.l13").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nr.get_value("vt.in112.ii.l16").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(
            g_nr.get_value("vt.in111.l26c").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn ostc_guards_canadian_province_and_tier2_scope_gates() {
        let d = Money::from_dollars;
        let mut g = new_vt_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("vt.other_state_credit_claimed", Value::Bool(true));
        g.set_value("vt.ostc.other_state", Value::Text("NY".into()));
        g.set_value("vt.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("vt.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming Schedule IN-117 -> Error + $0
        g.set_value("vt.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("vt.in117.l26").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "vt.other_state_credit_claimed")
        }));

        // Local or non-Canadian foreign tax -> Error + $0
        g.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        g.set_value(
            "vt.ostc.is_local_or_foreign_non_canadian",
            Value::Bool(true),
        );
        assert_eq!(g.get_value("vt.in117.l26").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "vt.ostc.is_local_or_foreign_non_canadian")
        }));

        // U.S. territory / non-Canadian code (PR, UK), VT, and no-tax states (NH, TX, WA) -> Error + $0
        g.set_value(
            "vt.ostc.is_local_or_foreign_non_canadian",
            Value::Bool(false),
        );
        for bad_state in ["PR", "UK", "NH", "TX", "WA", "VT"] {
            g.set_value("vt.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("vt.in117.l26").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "vt.ostc.other_state")
            }));
        }

        // Canadian province ("ON", "QC") and D.C. ("DC") are allowed
        for ok_code in ["DC", "ON", "QC"] {
            g.set_value("vt.ostc.other_state", Value::Text(ok_code.into()));
            assert_eq!(g.get_value("vt.in117.l26").as_money(), Some(d(1_630)));
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
                "unexpected diagnostics for {ok_code}: {:?}",
                g.get_diagnostics()
            );
        }

        // IN-117 Lines 4 & 7 muni addition & U.S. interest subtraction adjustments
        g.set_value("vt.non_vt_muni_interest", Value::Money(d(2_000)));
        g.set_value("us.1099-int.0.box3", Value::Money(d(1_000)));
        g.set_value("vt.ostc.other_state_muni_additions", Value::Money(d(2_000)));
        g.set_value("vt.ostc.other_state_us_int_sub", Value::Money(d(500)));
        // L9 = 40,000 + 2,000 - 500 = 41,500; L17 = 100,000 + 2,000 - 1,000 = 101,000
        assert_eq!(g.get_value("vt.in117.l9").as_money(), Some(d(41_500)));
        assert_eq!(g.get_value("vt.in117.l17").as_money(), Some(d(101_000)));

        // Tier 2 Unsupported gates: unrecognized residency, mixed-residency joint, multi-state OSTC
        let mut g_scope = new_vt_graph();
        g_scope.set_value("vt.residency", Value::Enum("invalid".into()));
        g_scope.set_value("vt.nr.joint_mixed_residency", Value::Bool(true));
        g_scope.set_value("vt.ostc.multi_state", Value::Bool(true));
        let u: Vec<_> = g_scope
            .get_diagnostics()
            .into_iter()
            .filter(|diag| diag.severity == Severity::Unsupported)
            .collect();
        assert_eq!(u.len(), 3, "expected 3 unsupported diagnostics: {u:?}");
    }

    #[test]
    fn tier2_pynr_ostc_invariants_and_incremental_parity() {
        // Mirrors assert_tier2_pynr_and_ostc_invariants_for_year(2026, "vt")
        let d = Money::from_dollars;

        // 1. Zero-source nonresident
        let mut nr_zero = new_vt_graph();
        nr_zero.set_value("us.filing_status", Value::Enum("single".into()));
        nr_zero.set_value("vt.residency", Value::Enum("nonresident".into()));
        nr_zero.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        nr_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        nr_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            nr_zero.get_value("vt.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !nr_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 2, 3, 4. Live incremental parity across residency & OSTC toggles
        let mut live = new_vt_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("VT".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let resident_tax = live.get_value("vt.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        let assert_cold_parity = |g: &Graph, label: &str| {
            let mut cold = g.clone();
            cold.recompute_all();
            for id in [
                "vt.in113.l35",
                "vt.in111.l15",
                "vt.in111.l15.integer",
                "vt.in111.l15.fraction",
                "vt.in111.l16",
                "vt.in111.l17",
                "vt.in112.ii.l16",
                "vt.in111.l26c",
                "vt.summary.total_tax",
                "vt.summary.refund_or_owed",
            ] {
                assert_eq!(
                    g.get_value(id),
                    cold.get_value(id),
                    "incremental vs cold parity mismatch on {id} ({label})"
                );
            }
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
                "unexpected blocking diagnostics ({label}): {:?}",
                g.get_diagnostics()
            );
        };

        live.set_value("vt.residency", Value::Enum("nonresident".into()));
        assert_cold_parity(&live, "full-source nonresident 100k");
        let nr_full_tax = live.get_value("vt.summary.total_tax").as_money().unwrap();
        assert!(nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax);

        live.set_value("vt.residency", Value::Enum("part_year_resident".into()));
        assert_cold_parity(&live, "part-year transition");

        live.set_value("vt.residency", Value::Enum("full_year_resident".into()));
        live.set_value("vt.other_state_credit_claimed", Value::Bool(true));
        live.set_value("vt.ostc.other_state", Value::Text("NY".into()));
        live.set_value("vt.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("vt.ostc.tax_paid", Value::Money(d(3_000)));
        assert_cold_parity(&live, "resident ostc NY");
        let net_with_ostc = live.get_value("vt.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        live.set_value("vt.other_state_credit_claimed", Value::Bool(false));
        assert_cold_parity(&live, "ostc cleared");
        assert_eq!(
            live.get_value("vt.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn vt_tier2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/vt/vt-nonresident-zero-source.toml"),
            include_str!("../../../fixtures/states/2026/vt/vt-nonresident-min-tax-in113.toml"),
            include_str!("../../../fixtures/states/2026/vt/vt-part-year-in113-in112-in117.toml"),
            include_str!("../../../fixtures/states/2026/vt/vt-resident-ostc-ny.toml"),
            include_str!("../../../fixtures/states/2026/vt/vt-resident-ostc-quebec.toml"),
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
