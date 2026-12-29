//! Oklahoma tax year 2026 module (`ok` — Form 511, Form 511-NR, Form 511-TX,
//! Schedules 511-A/B/D/F, Forms 538-S & 511-EIC).
//!
//! Implements TY2026 Oklahoma full-year resident, part-year resident, and nonresident individual
//! income tax per `research/specs/2026/ok/resident.md`, `research/specs/2026/ok/phase2.md`, and
//! `crates/t4a-states-2026/params/ok.toml`:
//! - Federal AGI starting point (`Form 511` Line 1 = `us.f1040.l11b`, fallback `us.f1040.l11a`)
//! - Schedule 511-A subtractions: U.S. government obligations interest (`l1`), 100% Social Security
//!   benefits (`l2`), CSRS in lieu of SS (`l3`), military retirement (`l4`), up-to-`$10,000`
//!   per-person OK/CSRS (`l5`) and other retirement exclusions (`l6`), RRB (`l7`), and taxable
//!   state income tax refund (`l13`)
//! - Schedule 511-B Line 1 addition for non-Oklahoma state/municipal bond interest
//! - Oklahoma standard deduction (`$6,350`/`$12,700`/`$9,350`) or Schedule 511-D itemized
//!   deductions (`$17,000` cap on non-medical/non-charitable items after removing SALT)
//! - Oklahoma exemptions (`$1,000` each for regular, dependent, blind, and special age 65+ under
//!   Federal AGI cap with `dob <= 1962-01-01`)
//! - **HB 2764 TY2026 4-bracket schedule (`68 O.S. § 2355(D)`):** `0%` / `2.5%` / `3.5%` / `4.5%`
//!   evaluated via `$50`-band midpoint (`< $100,000`) and exact `$100,000+` base
//!   (`$4,285.25` Single/MFS; `$4,070.50` MFJ/HOH/QSS) `+ 4.5%`
//! - Form 511-NR (`ok.f511nr.*`) part-year / nonresident computation using all-source taxable
//!   income and 4-decimal (`0.0000`–`1.0000`) `OK AGI / All-Source AGI` proration
//! - Form 511-TX (`ok.f511tx.*`) personal-service other-state tax credit for full-year and
//!   part-year residents (nonresidents and non-personal-service income barred with `Error`)
//! - Schedule 511-F / Schedule 511-NR-E Child Care / Child Tax Credit (`max(20% fed child care,
//!   5% fed CTC+ACTC)` if Federal AGI `<= $100,000`; `$0` for non-military nonresidents)
//! - Form 538-S Sales Tax Relief Credit (`$40`/exemption under `$20k`/`$50k` income cap; full-year
//!   residents only)
//! - Form 511-EIC (`5%` refundable EIC under 2020 federal rules; `$0` for nonresidents) & OK
//!   withholding (`l21`, `l22`)
//! - Explicit `Unsupported` scope gates (`ok.scope`).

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
    eval_brackets, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Oklahoma TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ok.toml");

const TAX_YEAR: i32 = 2026;
const RATIO_DECIMAL_PLACES: u32 = 4;
const CITE_F511: &str = "ok-otc.whtables.2026; ok-otc.f511.2026; ok-otc.f511-pkt.2026";
const CITE_F511NR: &str = "ok-otc.f511nr.2026; ok-otc.f511nr-pkt.2026; ok-leg.hb2764.2025";
const CITE_F511TX: &str = "ok-otc.f511tx.2026; ok-otc.f511nr-pkt.2026";
const CITE_SCH511A: &str = "ok-otc.f511-pkt.2026 (Schedule 511-A)";
const CITE_SCH511B: &str = "ok-otc.f511-pkt.2026 (Schedule 511-B)";
const CITE_TAX: &str = "ok-leg.hb2764.2025 (68 O.S. § 2355(D)); ok-otc.whtables.2026 (Packet OW-2); ok-otc.f511-pkt.2026 pp.25-35";
const CITE_SCH511F: &str =
    "ok-otc.f511-pkt.2026 pp.10, 23 (Schedule 511-F); ok-otc.f511nr-pkt.2026 (Schedule 511-NR-E)";
const CITE_F538S: &str = "ok-otc.f511-pkt.2026; ok-otc.f538-s.2026";
const CITE_F511EIC: &str =
    "ok-otc.f511-pkt.2026; ok-otc.f511-eic.2026; ok-otc.f511nr-pkt.2026 (Schedule 511-NR-F)";

const TREASURY_INT_DEPS: &[&str] = &[
    "us.1099-int.*.box3",
    "us.1099-int.*.box12",
    "us.1099-int.*.is_interest_net_of_premium",
    "us.1099-int.*.is_amortization_elected",
    "us.1099-int.*.previously_reported_interest",
];

const RETIREMENT_DEPS: &[&str] = &[
    "us.filing_status",
    "us.1099-r.*.**",
    "us.ira.taxpayer.taxable",
    "us.ira.spouse.taxable",
    "ok.govt_csrs_retirement.taxpayer",
    "ok.govt_csrs_retirement.spouse",
    "ok.csrs_in_lieu_of_ss",
    "ok.military_retirement",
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

    fn is_single_or_mfs(self) -> bool {
        matches!(self, Self::Single | Self::Mfs)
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
pub struct TaxTableParams {
    pub source: String,
    pub note: String,
    pub table_ceiling: Money,
    pub over_ceiling_base_single_mfs: Money,
    pub over_ceiling_base_mfj_hoh_qss: Money,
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
    pub non_medical_non_charitable_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub per_exemption: Money,
    pub age_65_born_on_or_before: String,
    pub special_65_agi_limit: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub us_govt_interest_exempt: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub railroad_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub csrs_in_lieu_of_ss_exempt_rate: Rate,
    pub retirement_exclusion_max_per_person: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_tax_credit_rate: Rate,
    pub child_care_ctc_agi_limit: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub ok_eic_rate: Rate,
    pub ok_eic_federal_rule_year: u32,
    pub sales_tax_relief_per_exemption: Money,
    pub sales_tax_relief_base_income_limit: Money,
    pub sales_tax_relief_elevated_income_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirementsParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub dependent: Money,
}

/// Verified TY2026 Oklahoma tax parameters from `params/ok.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub exemptions: ExemptionsParams,
    pub subtractions: SubtractionsParams,
    pub credits: CreditsParams,
    pub filing_requirements: FilingRequirementsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ok.toml"))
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

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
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

fn is_active_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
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

fn is_born_on_or_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob <= cutoff)
}

#[derive(Debug, Clone, Copy)]
struct OkExemptionsBreakdown {
    reg_tp: i64,
    spec_65_tp: i64,
    blind_tp: i64,
    reg_sp: i64,
    spec_65_sp: i64,
    blind_sp: i64,
    deps: i64,
}

impl OkExemptionsBreakdown {
    fn total(self) -> i64 {
        self.reg_tp
            + self.spec_65_tp
            + self.blind_tp
            + self.reg_sp
            + self.spec_65_sp
            + self.blind_sp
            + self.deps
    }
}

fn compute_ok_exemptions_breakdown(ctx: &EvalContext) -> OkExemptionsBreakdown {
    let ex = &Params::load().exemptions;
    let status = FilingStatus::from_ctx(ctx);
    let is_mfj = status == FilingStatus::Mfj;

    let reg_tp = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
    let reg_sp = i64::from(is_mfj && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
    let deps = if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    };
    let blind_tp = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
    let blind_sp = i64::from(is_mfj && ctx.get_bool("us.spouse.is_blind"));

    let fed_agi_val = ctx.get_money("ok.f511.l1");
    let under_65_cap = fed_agi_val <= *ex.special_65_agi_limit.get(status);
    let spec_65_tp = i64::from(
        under_65_cap && is_born_on_or_before(ctx, "us.taxpayer.dob", &ex.age_65_born_on_or_before),
    );
    let spec_65_sp = i64::from(
        is_mfj
            && under_65_cap
            && is_born_on_or_before(ctx, "us.spouse.dob", &ex.age_65_born_on_or_before),
    );

    OkExemptionsBreakdown {
        reg_tp,
        spec_65_tp,
        blind_tp,
        reg_sp,
        spec_65_sp,
        blind_sp,
        deps,
    }
}

fn person_1099r_taxable_income(ctx: &EvalContext, person: &str) -> Money {
    let mut total = Money::ZERO;
    let mut has_ira_without_box2a = false;
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
        if matches!(code, "G" | "H") || ctx.get_bool(&format!("{base}.is_roth")) {
            continue;
        }
        let box2a = ctx.get(&format!("{base}.box2a"));
        if !box2a.is_absent() {
            total += box2a.as_money().unwrap_or(Money::ZERO).non_negative();
        } else if ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
            has_ira_without_box2a = true;
        }
    }
    if has_ira_without_box2a {
        total += ctx
            .get_money(&format!("us.ira.{person}.taxable"))
            .non_negative();
    }
    total
}

fn compute_retirement_exclusions(ctx: &EvalContext, params: &Params) -> (Money, Money) {
    let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
    let max_per_person = params.subtractions.retirement_exclusion_max_per_person;

    let tp_l5_raw = ctx
        .get_money("ok.govt_csrs_retirement.taxpayer")
        .non_negative();
    let sp_l5_raw = if is_mfj {
        ctx.get_money("ok.govt_csrs_retirement.spouse")
            .non_negative()
    } else {
        Money::ZERO
    };

    let tp_l5 = tp_l5_raw.min(max_per_person);
    let sp_l5 = sp_l5_raw.min(max_per_person);

    let full_exempt_100 = ctx.get_money("ok.csrs_in_lieu_of_ss").non_negative()
        + ctx.get_money("ok.military_retirement").non_negative();

    let tp_pool = person_1099r_taxable_income(ctx, "taxpayer");
    let sp_pool = if is_mfj {
        person_1099r_taxable_income(ctx, "spouse")
    } else {
        Money::ZERO
    };

    let tp_other = (tp_pool - tp_l5_raw - full_exempt_100).non_negative();
    let sp_excess_offset = (full_exempt_100 - (tp_pool - tp_l5_raw).non_negative()).non_negative();
    let sp_other = (sp_pool - sp_l5_raw - sp_excess_offset).non_negative();

    let tp_l6 = tp_other.min((max_per_person - tp_l5).non_negative());
    let sp_l6 = sp_other.min((max_per_person - sp_l5).non_negative());

    (
        (tp_l5 + sp_l5).round_dollars(),
        (tp_l6 + sp_l6).round_dollars(),
    )
}

/// Computes Form 511 Line 14a using the HB 2764 TY2026 4-bracket schedule (`68 O.S. § 2355(D)`):
/// `$50`-band midpoint `< $95,000` and `$95,000+` worksheet (`$4,060`/`$3,845 + 4.5%` per 2026 511-Pkt p.35).
fn compute_ok_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let table_limit = params.tax_table.table_ceiling;

    if ti < table_limit {
        let dollars = ti.whole_dollars().unwrap_or(0);
        let bucket_lo = (dollars / 50) * 50;
        let midpoint = Money::from_dollars(bucket_lo + 25);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        let base_ceiling = if status.is_single_or_mfs() {
            params.tax_table.over_ceiling_base_single_mfs
        } else {
            params.tax_table.over_ceiling_base_mfj_hoh_qss
        };
        let top_rate = brackets.last().expect("non-empty OK brackets").rate;
        (base_ceiling + (ti - table_limit).mul_rate(top_rate)).round_dollars()
    }
}

fn proration_factor(ok_agi: Money, fed_agi_val: Money) -> Rate {
    if fed_agi_val <= Money::ZERO || ok_agi >= fed_agi_val {
        return Rate::ONE;
    }
    if ok_agi <= Money::ZERO {
        return Rate::ZERO;
    }
    ok_agi.ratio(fed_agi_val).unwrap_or(Rate::ZERO).clamp_unit()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ok.residency").map(str::trim) {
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

struct OstcEligibility {
    residency: Residency,
    non_personal_service: bool,
    local_or_foreign_flag: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ok.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let non_personal_service = ctx.get_bool("ok.ostc.non_personal_service");
        let local_or_foreign_flag = ctx.get_bool("ok.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "OK"
        );
        Self {
            residency,
            non_personal_service,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency == Residency::Nonresident
            || self.non_personal_service
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

fn register_ok_printed_fields(g: &mut Graph) -> Result<(), GraphError> {
    for (suffix, status) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            format!("ok.f511.l0.filing.{suffix}"),
            format!("Form 511 filing status checkbox ({suffix})"),
            format!("us.filing_status == {suffix}"),
            CITE_F511,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    let ex_deps = &[
        "us.filing_status",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.spouse.can_be_claimed_as_dependent",
        "us.dependents.total",
        "us.dependents.count",
        "us.taxpayer.is_blind",
        "us.spouse.is_blind",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "ok.f511.l1",
    ];
    for (suffix, extract) in [
        (
            "tp_reg",
            (|b: OkExemptionsBreakdown| b.reg_tp.to_string())
                as fn(OkExemptionsBreakdown) -> String,
        ),
        ("tp_spec", |b| b.spec_65_tp.to_string()),
        ("tp_blind", |b| b.blind_tp.to_string()),
        ("tp_total", |b| {
            (b.reg_tp + b.spec_65_tp + b.blind_tp).to_string()
        }),
        ("deps", |b| b.deps.to_string()),
        ("total", |b| b.total().to_string()),
    ] {
        node(
            g,
            format!("ok.f511.l0.exempt.{suffix}"),
            format!("Form 511 exemption box ({suffix})"),
            "Oklahoma exemption count component",
            CITE_F511,
            ex_deps,
            move |ctx| Value::Text(extract(compute_ok_exemptions_breakdown(ctx))),
        )?;
    }
    for (suffix, extract) in [
        (
            "sp_reg",
            (|b: OkExemptionsBreakdown| b.reg_sp.to_string())
                as fn(OkExemptionsBreakdown) -> String,
        ),
        ("sp_spec", |b| b.spec_65_sp.to_string()),
        ("sp_blind", |b| b.blind_sp.to_string()),
        ("sp_total", |b| {
            (b.reg_sp + b.spec_65_sp + b.blind_sp).to_string()
        }),
    ] {
        node(
            g,
            format!("ok.f511.l0.exempt.{suffix}"),
            format!("Form 511 spouse exemption box ({suffix})"),
            "Spouse exemption count when MFJ",
            CITE_F511,
            ex_deps,
            move |ctx| {
                if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                    Value::Text(extract(compute_ok_exemptions_breakdown(ctx)))
                } else {
                    Value::Text(String::new())
                }
            },
        )?;
    }

    node(
        g,
        "ok.f511.l0.age65.tp",
        "Form 511 taxpayer age 65+ checkbox",
        "taxpayer born on or before 1962-01-01",
        CITE_F511,
        &["us.taxpayer.dob"],
        |ctx| {
            let cutoff = &Params::load().exemptions.age_65_born_on_or_before;
            Value::Bool(is_born_on_or_before(ctx, "us.taxpayer.dob", cutoff))
        },
    )?;
    node(
        g,
        "ok.f511.l0.age65.sp",
        "Form 511 spouse age 65+ checkbox",
        "MFJ && spouse born on or before 1962-01-01",
        CITE_F511,
        &["us.filing_status", "us.spouse.dob"],
        |ctx| {
            let cutoff = &Params::load().exemptions.age_65_born_on_or_before;
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && is_born_on_or_before(ctx, "us.spouse.dob", cutoff),
            )
        },
    )?;

    node(
        g,
        "ok.f511.l11.count",
        "Form 511 Line 11 total exemptions count",
        "ok.f511.exemptions_count",
        CITE_F511,
        &["ok.f511.exemptions_count"],
        |ctx| {
            Value::Text(
                ctx.get_integer("ok.f511.exemptions_count")
                    .max(0)
                    .to_string(),
            )
        },
    )?;

    money_node(
        g,
        "ok.f511.l31",
        "Payments and credits (Lines 21-30)",
        "ok.f511.l33 (no Line 32 prior-return adjustments in Tier 1)",
        CITE_F511,
        &["ok.f511.l33"],
        |ctx| ctx.get_money("ok.f511.l33"),
    )?;

    for (line, label) in [
        ("l14b", "IRC Section 965(h) installment tax"),
        ("l17", "Other nonrefundable credits (Form 511-CR)"),
        ("l23", "2026 payment with extension"),
        ("l32", "Prior amended-return tax/payments adjustment"),
        ("l35", "Overpayment applied to 2027 estimated tax"),
        ("l36", "Donations from refund (Schedule 511-H)"),
        ("l37", "Total deductions from refund (l35 + l36)"),
        ("l40", "Underpayment of estimated tax interest"),
        ("l41a", "Delinquent payment penalty"),
        ("l41b", "Delinquent payment interest"),
    ] {
        money_node(
            g,
            format!("ok.f511.{line}"),
            label,
            "$0 (Tier 1 resident scope)",
            CITE_F511,
            &[],
            |_| Money::ZERO,
        )?;
    }

    for (printed_id, src_id, label, cite) in [
        (
            "ok.f511.sch511a.l1",
            "ok.sch511a.l1",
            "Schedule 511-A Line 1 U.S. government interest",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l2",
            "ok.sch511a.l2",
            "Schedule 511-A Line 2 Social Security subtraction",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l3",
            "ok.sch511a.l3",
            "Schedule 511-A Line 3 CSRS in lieu of SS",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l4",
            "ok.sch511a.l4",
            "Schedule 511-A Line 4 Military retirement",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l5",
            "ok.sch511a.l5",
            "Schedule 511-A Line 5 Government/CSRS retirement",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l6",
            "ok.sch511a.l6",
            "Schedule 511-A Line 6 Other retirement income",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l7",
            "ok.sch511a.l7",
            "Schedule 511-A Line 7 Railroad Retirement",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l13",
            "ok.sch511a.l13",
            "Schedule 511-A Line 13 Income tax refund",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511a.l18",
            "ok.sch511a.l18",
            "Schedule 511-A Line 18 Total subtractions",
            CITE_SCH511A,
        ),
        (
            "ok.f511.sch511b.l1",
            "ok.sch511b.l1",
            "Schedule 511-B Line 1 Non-Oklahoma muni interest",
            CITE_SCH511B,
        ),
        (
            "ok.f511.sch511b.l10",
            "ok.sch511b.l10",
            "Schedule 511-B Line 10 Total additions",
            CITE_SCH511B,
        ),
        (
            "ok.f511.sch511d.l11",
            "ok.sch511d.l11",
            "Schedule 511-D Line 11 Total OK itemized deductions",
            CITE_F511,
        ),
        (
            "ok.f511.sch511f.l7",
            "ok.f511.l15",
            "Schedule 511-F Line 7 OK child care/child tax credit",
            CITE_SCH511F,
        ),
        (
            "ok.f511.sch511g.l4",
            "ok.f511.l28",
            "Schedule 511-G Line 4 OK earned income credit",
            CITE_F511EIC,
        ),
    ] {
        money_node(g, printed_id, label, src_id, cite, &[src_id], move |ctx| {
            ctx.get_money(src_id)
        })?;
    }

    Ok(())
}

/// Oklahoma TY2026 [`StateModule`] (`Form 511`, `Form 511-NR`, and `Form 511-TX`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Oklahoma2026;

impl StateModule for Oklahoma2026 {
    fn state_code(&self) -> &str {
        "ok"
    }

    fn display_name(&self) -> &str {
        "Oklahoma"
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
        Some("ok.f511")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ok.f511",
                "Form 511 — Oklahoma Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ok.f511nr",
                "Form 511-NR — Oklahoma Nonresident / Part-Year Income Tax Return",
            ),
            StateFormMeta::new(
                "ok.f511tx",
                "Form 511-TX — Credit for Tax Paid to Another State",
            ),
            StateFormMeta::new("ok.sch511a", "Schedule 511-A — Oklahoma Subtractions"),
            StateFormMeta::new("ok.sch511b", "Schedule 511-B — Oklahoma Additions"),
            StateFormMeta::new(
                "ok.sch511d",
                "Schedule 511-D — Oklahoma Itemized Deductions",
            ),
            StateFormMeta::new(
                "ok.sch511f",
                "Schedule 511-F — Child Care / Child Tax Credit",
            ),
            StateFormMeta::new("ok.f538s", "Form 538-S — Sales Tax Relief Credit"),
            StateFormMeta::new("ok.f511eic", "Form 511-EIC — Oklahoma Earned Income Credit"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ok.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ok.summary.refund_or_owed".to_string()),
            agi_line: Some("ok.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // TY2026 paper PDF export is disabled pending 2026 AcroForm field-map verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let balance_due = m("ok.f511.l42") > Money::ZERO || m("ok.f511.l39") > Money::ZERO;
        let mailing_address = vec![
            "Oklahoma Tax Commission".to_string(),
            "PO Box 26800".to_string(),
            "Oklahoma City, OK 73126-0800".to_string(),
        ];
        let mut attachments = vec![
            "TY2026 paper Form 511 PDF export is disabled pending 2026 AcroForm field-map verification.".to_string(),
            "Enclose all W-2s, 1099s, and other Oklahoma withholding statements.".to_string(),
        ];
        if m("ok.f511.l7") != m("ok.f511.l1") {
            attachments.push(
                "Include a copy of your federal Form 1040/1040-SR when Oklahoma AGI (Line 7) differs from Federal AGI (Line 1)."
                    .to_string(),
            );
        }
        if m("ok.f511.l25") > Money::ZERO {
            attachments.push(
                "Include Form 538-S if claiming the Sales Tax Relief Credit (Form 511 Line 25)."
                    .to_string(),
            );
        }
        if m("ok.f511.l28") > Money::ZERO {
            attachments.push(
                "Include Form 511-EIC if claiming the Oklahoma Earned Income Credit (Form 511 Line 28)."
                    .to_string(),
            );
        }
        if balance_due {
            attachments.push(
                "Make check or money order payable to \"Oklahoma Tax Commission\" and write your SSN on it."
                    .to_string(),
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
                "ok.f511.l1",
                "Federal adjusted gross income",
                "us.f1040.l11b (fallback us.f1040.l11a) rounded to whole dollars",
                CITE_F511,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            // Schedule 511-A Subtractions
            money_node(
                g,
                "ok.sch511a.l1",
                "Interest on U.S. government obligations",
                "sum(us.1099-int.*.box3) net of amortizable bond premium if elected",
                CITE_SCH511A,
                TREASURY_INT_DEPS,
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "ok.sch511a.l2",
                "Social Security benefits taxed federally",
                "100% of us.f1040.l6b",
                CITE_SCH511A,
                &["us.f1040.l6b"],
                |ctx| {
                    ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate_dollars(Params::load().subtractions.social_security_exempt_rate)
                },
            )?;

            money_node(
                g,
                "ok.sch511a.l3",
                "Federal CSRS retirement in lieu of Social Security",
                "100% of ok.csrs_in_lieu_of_ss",
                CITE_SCH511A,
                &["ok.csrs_in_lieu_of_ss"],
                |ctx| {
                    ctx.get_money("ok.csrs_in_lieu_of_ss")
                        .non_negative()
                        .mul_rate_dollars(Params::load().subtractions.csrs_in_lieu_of_ss_exempt_rate)
                },
            )?;

            money_node(
                g,
                "ok.sch511a.l4",
                "Military retirement",
                "100% of ok.military_retirement",
                CITE_SCH511A,
                &["ok.military_retirement"],
                |ctx| {
                    ctx.get_money("ok.military_retirement")
                        .non_negative()
                        .mul_rate_dollars(
                            Params::load().subtractions.military_retirement_exempt_rate,
                        )
                },
            )?;

            money_node(
                g,
                "ok.sch511a.l5",
                "Oklahoma government or Federal CSRS retirement",
                "Per person: min($10,000, ok.govt_csrs_retirement)",
                CITE_SCH511A,
                RETIREMENT_DEPS,
                |ctx| compute_retirement_exclusions(ctx, Params::load()).0,
            )?;

            money_node(
                g,
                "ok.sch511a.l6",
                "Other retirement income exclusion",
                "Per person: min($10,000 - l5, qualifying 1099-R taxable retirement income)",
                CITE_SCH511A,
                RETIREMENT_DEPS,
                |ctx| compute_retirement_exclusions(ctx, Params::load()).1,
            )?;

            money_node(
                g,
                "ok.sch511a.l7",
                "U.S. Railroad Retirement Board benefits",
                "100% of ok.rrb_benefits not already in us.f1040.l6b",
                CITE_SCH511A,
                &["ok.rrb_benefits"],
                |ctx| {
                    ctx.get_money("ok.rrb_benefits")
                        .non_negative()
                        .mul_rate_dollars(
                            Params::load().subtractions.railroad_retirement_exempt_rate,
                        )
                },
            )?;

            money_node(
                g,
                "ok.sch511a.l13",
                "Taxable state or local income tax refund",
                "us.sch1.l1",
                CITE_SCH511A,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ok.sch511a.l18",
                "Total Oklahoma subtractions",
                "l1 + l2 + l3 + l4 + l5 + l6 + l7 + l13",
                CITE_SCH511A,
                &[
                    "ok.sch511a.l1",
                    "ok.sch511a.l2",
                    "ok.sch511a.l3",
                    "ok.sch511a.l4",
                    "ok.sch511a.l5",
                    "ok.sch511a.l6",
                    "ok.sch511a.l7",
                    "ok.sch511a.l13",
                ],
                |ctx| {
                    ctx.get_money("ok.sch511a.l1")
                        + ctx.get_money("ok.sch511a.l2")
                        + ctx.get_money("ok.sch511a.l3")
                        + ctx.get_money("ok.sch511a.l4")
                        + ctx.get_money("ok.sch511a.l5")
                        + ctx.get_money("ok.sch511a.l6")
                        + ctx.get_money("ok.sch511a.l7")
                        + ctx.get_money("ok.sch511a.l13")
                },
            )?;

            money_node(
                g,
                "ok.f511.l2",
                "Oklahoma subtractions",
                "ok.sch511a.l18",
                CITE_F511,
                &["ok.sch511a.l18"],
                |ctx| ctx.get_money("ok.sch511a.l18"),
            )?;

            money_node(
                g,
                "ok.f511.l3",
                "Line 1 minus line 2",
                "ok.f511.l1 - ok.f511.l2",
                CITE_F511,
                &["ok.f511.l1", "ok.f511.l2"],
                |ctx| ctx.get_money("ok.f511.l1") - ctx.get_money("ok.f511.l2"),
            )?;

            money_node(
                g,
                "ok.f511.l4",
                "Out-of-state income",
                "$0 in Tier 1 (out-of-state income triggers Unsupported in ok.scope)",
                CITE_F511,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ok.f511.l5",
                "Line 3 minus line 4",
                "ok.f511.l3 - ok.f511.l4",
                CITE_F511,
                &["ok.f511.l3", "ok.f511.l4"],
                |ctx| ctx.get_money("ok.f511.l3") - ctx.get_money("ok.f511.l4"),
            )?;

            // Schedule 511-B Additions
            money_node(
                g,
                "ok.sch511b.l1",
                "Non-Oklahoma state and municipal bond interest",
                "ok.non_ok_muni_interest",
                CITE_SCH511B,
                &["ok.non_ok_muni_interest"],
                |ctx| {
                    ctx.get_money("ok.non_ok_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.sch511b.l10",
                "Total Oklahoma additions",
                "ok.sch511b.l1",
                CITE_SCH511B,
                &["ok.sch511b.l1"],
                |ctx| ctx.get_money("ok.sch511b.l1"),
            )?;

            money_node(
                g,
                "ok.f511.l6",
                "Oklahoma additions",
                "ok.sch511b.l10",
                CITE_F511,
                &["ok.sch511b.l10"],
                |ctx| ctx.get_money("ok.sch511b.l10"),
            )?;

            // Form 511-NR Lines 6-7 & Form 511 Lines 7-9
            let mut nr_l6_deps = vec![
                "ok.residency",
                "ok.f511nr.ok_wages",
                "ok.f511nr.ok_other_income",
                "us.f1040.l1z",
            ];
            nr_l6_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "ok.f511nr.l6",
                "Oklahoma adjusted gross income (Form 511-NR Line 6)",
                "For PY/NR: max(0, round_dollars(ok_wages + ok_other_income)) ($0 for FY)",
                CITE_F511NR,
                &nr_l6_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ok_wages = if !ctx.get("ok.f511nr.ok_wages").is_absent() {
                        ctx.get_money("ok.f511nr.ok_wages").non_negative()
                    } else {
                        match res {
                            Residency::FullYear => Money::ZERO,
                            Residency::Nonresident => sum_state_w2_wages(ctx, "OK").non_negative(),
                            Residency::PartYear => {
                                if has_any_w2_state_code(ctx) {
                                    sum_state_w2_wages(ctx, "OK").non_negative()
                                } else {
                                    ctx.get_money("us.f1040.l1z").non_negative()
                                }
                            }
                        }
                    };
                    let ok_other = ctx.get_money("ok.f511nr.ok_other_income");
                    (ok_wages + ok_other).non_negative().round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511nr.l7",
                "Adjusted gross income: all sources (Form 511-NR Line 7)",
                "max(0, ok.f511.l1 + ok.f511.l6 - ok.f511.l2)",
                CITE_F511NR,
                &["ok.f511.l1", "ok.f511.l6", "ok.f511.l2"],
                |ctx| {
                    (ctx.get_money("ok.f511.l1") + ctx.get_money("ok.f511.l6")
                        - ctx.get_money("ok.f511.l2"))
                    .non_negative()
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511.l7",
                "Oklahoma adjusted gross income",
                "FY: ok.f511.l5 + ok.f511.l6; PY/NR: ok.f511nr.l6",
                CITE_F511,
                &["ok.residency", "ok.f511.l5", "ok.f511.l6", "ok.f511nr.l6"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ok.f511nr.l6")
                    } else {
                        ctx.get_money("ok.f511.l5") + ctx.get_money("ok.f511.l6")
                    }
                },
            )?;

            money_node(
                g,
                "ok.f511.l8",
                "Oklahoma adjustments",
                "$0 in Tier 1/2",
                CITE_F511,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ok.f511.l9",
                "Income after adjustments (all-source for Form 511-NR)",
                "FY: ok.f511.l7 - ok.f511.l8; PY/NR: ok.f511nr.l7 - ok.f511.l8",
                CITE_F511,
                &["ok.residency", "ok.f511.l7", "ok.f511nr.l7", "ok.f511.l8"],
                |ctx| {
                    let agi = if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ok.f511nr.l7")
                    } else {
                        ctx.get_money("ok.f511.l7")
                    };
                    agi - ctx.get_money("ok.f511.l8")
                },
            )?;

            // Schedule 511-D & Form 511 Line 10
            let sch511d_cite = p.itemized_deductions.source.clone();
            money_node(
                g,
                "ok.sch511d.l11",
                "Oklahoma itemized deductions",
                "Fed Sch A total (l18 fallback l17) minus state/local income/sales taxes, capping non-medical/non-charitable at $17,000",
                sch511d_cite,
                &[
                    "us.f1040.itemizes",
                    "us.scha.l18",
                    "us.scha.l17",
                    "us.scha.l4",
                    "us.scha.l5a",
                    "us.scha.l5e",
                    "us.scha.l15",
                    "us.scha.l14",
                ],
                |ctx| {
                    if !ctx.get_bool("us.f1040.itemizes") {
                        return Money::ZERO;
                    }
                    let cap = Params::load()
                        .itemized_deductions
                        .non_medical_non_charitable_cap;
                    let scha_total = if !ctx.get("us.scha.l18").is_absent() {
                        ctx.get_money("us.scha.l18")
                    } else {
                        ctx.get_money("us.scha.l17")
                    }
                    .non_negative();
                    let medical = ctx.get_money("us.scha.l4").non_negative();
                    let charity = if !ctx.get("us.scha.l15").is_absent() {
                        ctx.get_money("us.scha.l15")
                    } else {
                        ctx.get_money("us.scha.l14")
                    }
                    .non_negative();
                    let salt_income_sales = ctx
                        .get_money("us.scha.l5a")
                        .non_negative()
                        .min(ctx.get_money("us.scha.l5e").non_negative());
                    let base = (scha_total - salt_income_sales).non_negative();
                    let other = (base - medical - charity).non_negative().min(cap);
                    (medical + charity + other).round_dollars()
                },
            )?;

            let sd_cite = p.standard_deduction.source.clone();
            money_node(
                g,
                "ok.f511.l10",
                "Oklahoma standard or itemized deduction",
                "ok.sch511d.l11 if itemizing federally; else $6,350/$12,700/$9,350",
                sd_cite,
                &["us.filing_status", "us.f1040.itemizes", "ok.sch511d.l11"],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        ctx.get_money("ok.sch511d.l11")
                    } else {
                        let status = FilingStatus::from_ctx(ctx);
                        Params::load().standard_deduction.for_status(status)
                    }
                },
            )?;

            // Exemptions
            let ex_cite = p.exemptions.source.clone();
            int_node(
                g,
                "ok.f511.exemptions_count",
                "Total Oklahoma exemptions",
                "Regular self/spouse (if not dependent) + dependents + blind + special 65+ under Federal AGI cap",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "ok.f511.l1",
                ],
                |ctx| compute_ok_exemptions_breakdown(ctx).total(),
            )?;

            money_node(
                g,
                "ok.f511.l11",
                "Exemptions",
                "ok.f511.exemptions_count * $1,000",
                ex_cite,
                &["ok.f511.exemptions_count"],
                |ctx| {
                    let count = ctx.get_integer("ok.f511.exemptions_count").max(0);
                    Money::from_cents(Params::load().exemptions.per_exemption.cents() * count)
                },
            )?;

            money_node(
                g,
                "ok.f511.l12",
                "Total deductions and exemptions",
                "ok.f511.l10 + ok.f511.l11",
                CITE_F511,
                &["ok.f511.l10", "ok.f511.l11"],
                |ctx| ctx.get_money("ok.f511.l10") + ctx.get_money("ok.f511.l11"),
            )?;

            money_node(
                g,
                "ok.f511.l13",
                "Oklahoma taxable income",
                "max(0, ok.f511.l9 - ok.f511.l12)",
                CITE_F511,
                &["ok.f511.l9", "ok.f511.l12"],
                |ctx| {
                    (ctx.get_money("ok.f511.l9") - ctx.get_money("ok.f511.l12"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Line 14a: Oklahoma Income Tax (HB 2764 TY2026 4-bracket schedule)
            money_node(
                g,
                "ok.f511.l14a",
                "Oklahoma income tax (Table / Worksheet)",
                "HB 2764 4-bracket schedule (0%/2.5%/3.5%/4.5%): $50-band midpoint (< $95k) or $4,060/$3,845 + 4.5% (>= $95k)",
                CITE_TAX,
                &["us.filing_status", "ok.f511.l13"],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("ok.f511.l13");
                    compute_ok_tax(Params::load(), status, ti)
                },
            )?;

            money_node(
                g,
                "ok.f511.l14",
                "Oklahoma income tax",
                "ok.f511.l14a",
                CITE_F511,
                &["ok.f511.l14a"],
                |ctx| ctx.get_money("ok.f511.l14a"),
            )?;

            // Line 15: Schedule 511-F / Schedule 511-NR-E Child Care / Child Tax Credit
            money_node(
                g,
                "ok.f511.l15",
                "Oklahoma child care / child tax credit",
                "If Fed AGI <= $100,000: max(20% fed child care, 5% fed CTC+ACTC) * proration ($0 for non-military NR; PY/mil NR prorate by 511-NR L7 / Fed AGI)",
                CITE_SCH511F,
                &[
                    "ok.residency",
                    "ok.f511nr.nonresident_military",
                    "ok.f511.l1",
                    "ok.f511.l7",
                    "ok.f511nr.l7",
                    "us.f2441.l11",
                    "us.f1040.l19",
                    "us.f1040.l28",
                ],
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if res == Residency::Nonresident
                        && !ctx.get_bool("ok.f511nr.nonresident_military")
                    {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let fed_agi_val = ctx.get_money("ok.f511.l1");
                    if fed_agi_val > cp.child_care_ctc_agi_limit {
                        return Money::ZERO;
                    }
                    let care = ctx
                        .get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate(cp.child_care_rate);
                    let ctc = (ctx.get_money("us.f1040.l19") + ctx.get_money("us.f1040.l28"))
                        .non_negative()
                        .mul_rate(cp.child_tax_credit_rate);
                    let base = care.max(ctc);
                    if base.is_zero() {
                        return Money::ZERO;
                    }
                    let numerator = if res == Residency::FullYear {
                        ctx.get_money("ok.f511.l7")
                    } else {
                        ctx.get_money("ok.f511nr.l7")
                    };
                    let factor = proration_factor(numerator, fed_agi_val);
                    base.mul_rate_dollars(factor)
                },
            )?;

            // Form 511-NR Lines 16-18 (Tax Base, Oklahoma Tax Percentage, Prorated Tax)
            money_node(
                g,
                "ok.f511nr.l16",
                "Oklahoma tax base before proration (Form 511-NR Line 16)",
                "max(0, ok.f511.l14 - ok.f511.l15)",
                CITE_F511NR,
                &["ok.f511.l14", "ok.f511.l15"],
                |ctx| (ctx.get_money("ok.f511.l14") - ctx.get_money("ok.f511.l15")).non_negative(),
            )?;

            node(
                g,
                "ok.f511nr.l17",
                "Oklahoma tax percentage (Form 511-NR Line 17)",
                "For PY/NR: 0.0000 if l6 <= 0, 1.0000 if l6 >= l7, else clamp_unit(round_4(l6 / l7)); 1.0000 for FY",
                CITE_F511NR,
                &["ok.residency", "ok.f511nr.l6", "ok.f511nr.l7"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let l6 = ctx.get_money("ok.f511nr.l6");
                    let l7 = ctx.get_money("ok.f511nr.l7");
                    if l6 <= Money::ZERO {
                        return Value::Rate(Rate::ZERO);
                    }
                    if l6 >= l7 {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(compute_apportionment_ratio(
                        l6,
                        l7,
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "ok.f511nr.l18",
                "Prorated Oklahoma income tax (Form 511-NR Line 18)",
                "round_dollars(ok.f511nr.l16 * ok.f511nr.l17) for PY/NR ($0 for FY)",
                CITE_F511NR,
                &["ok.residency", "ok.f511nr.l16", "ok.f511nr.l17"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let pct = ctx.get_rate("ok.f511nr.l17").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ok.f511nr.l16"), pct, true)
                },
            )?;

            // Form 511-TX Credit for Tax Paid to Another State
            money_node(
                g,
                "ok.f511tx.l2",
                "Oklahoma adjusted gross income (Form 511-TX Line 2)",
                "max(0, ok.f511.l7)",
                CITE_F511TX,
                &["ok.f511.l7"],
                |ctx| ctx.get_money("ok.f511.l7").non_negative(),
            )?;

            money_node(
                g,
                "ok.f511tx.l1",
                "Out-of-state personal service income (Form 511-TX Line 1)",
                "Eligible FY/PY: min(max(0, ok.ostc.qualifying_income), ok.f511tx.l2) ($0 if NR or ineligible)",
                CITE_F511TX,
                &[
                    "ok.residency",
                    "ok.other_state_credit_claimed",
                    "ok.ostc.other_state",
                    "ok.ostc.non_personal_service",
                    "ok.ostc.is_local_or_foreign",
                    "ok.ostc.qualifying_income",
                    "ok.f511tx.l2",
                ],
                |ctx| {
                    if !ctx.get_bool("ok.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("ok.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("ok.f511tx.l2"))
                },
            )?;

            node(
                g,
                "ok.f511tx.l3",
                "Percentage limitation (Form 511-TX Line 3)",
                "clamp_unit(round_4(ok.f511tx.l1 / ok.f511tx.l2))",
                CITE_F511TX,
                &["ok.f511tx.l1", "ok.f511tx.l2"],
                |ctx| {
                    Value::Rate(compute_apportionment_ratio(
                        ctx.get_money("ok.f511tx.l1"),
                        ctx.get_money("ok.f511tx.l2"),
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "ok.f511tx.l4",
                "Oklahoma income tax (Form 511-TX Line 4)",
                "FY: ok.f511.l14; PY: ok.f511nr.l18; NR: $0",
                CITE_F511TX,
                &["ok.residency", "ok.f511.l14", "ok.f511nr.l18"],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => ctx.get_money("ok.f511.l14"),
                    Residency::PartYear => ctx.get_money("ok.f511nr.l18"),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "ok.f511tx.l5",
                "Limitation amount (Form 511-TX Line 5)",
                "round_dollars(ok.f511tx.l4 * ok.f511tx.l3)",
                CITE_F511TX,
                &["ok.f511tx.l4", "ok.f511tx.l3"],
                |ctx| {
                    let ratio = ctx.get_rate("ok.f511tx.l3").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ok.f511tx.l4"), ratio, true)
                },
            )?;

            money_node(
                g,
                "ok.f511tx.l6",
                "Other state net income tax paid (Form 511-TX Line 6)",
                "max(0, ok.ostc.tax_paid) ($0 if not claimed or ineligible)",
                CITE_F511TX,
                &[
                    "ok.residency",
                    "ok.other_state_credit_claimed",
                    "ok.ostc.other_state",
                    "ok.ostc.non_personal_service",
                    "ok.ostc.is_local_or_foreign",
                    "ok.ostc.tax_paid",
                ],
                |ctx| {
                    if !ctx.get_bool("ok.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("ok.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511tx.l7",
                "Other state tax credit (Form 511-TX Line 7)",
                "min(ok.f511tx.l5, ok.f511tx.l6) ($0 with Error if nonresident, non-personal-service, local/foreign, or no-tax state)",
                CITE_F511TX,
                &[
                    "ok.residency",
                    "ok.other_state_credit_claimed",
                    "ok.ostc.other_state",
                    "ok.ostc.non_personal_service",
                    "ok.ostc.is_local_or_foreign",
                    "ok.f511tx.l4",
                    "ok.f511tx.l5",
                    "ok.f511tx.l6",
                ],
                |ctx| {
                    if !ctx.get_bool("ok.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency == Residency::Nonresident {
                        ctx.emit_error(
                            "Oklahoma Form 511-TX credit for tax paid to another state is not available to nonresidents",
                            vec![
                                "ok.other_state_credit_claimed".into(),
                                "ok.residency".into(),
                            ],
                            Some(CITE_F511TX.into()),
                        );
                        return Money::ZERO;
                    }
                    if elig.non_personal_service {
                        ctx.emit_error(
                            "Oklahoma Form 511-TX covers personal service income only; non-personal-service income (rental, interest, capital gain) does not qualify",
                            vec![
                                "ok.ostc.non_personal_service".into(),
                                "ok.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_F511TX.into()),
                        );
                    }
                    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["ok.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("ok.ostc.is_local_or_foreign".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("ok.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Oklahoma Form 511-TX applies only to income taxes paid to another U.S. state or D.C., not local, foreign, or U.S. territory taxes",
                            ids,
                            Some(CITE_F511TX.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Oklahoma Form 511-TX does not allow a credit for {} because it does not impose a qualifying individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "ok.ostc.other_state".into(),
                                "ok.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_F511TX.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ok.f511tx.l5")
                        .min(ctx.get_money("ok.f511tx.l6"))
                        .min(ctx.get_money("ok.f511tx.l4"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ok.f511.l16",
                "Credit for taxes paid to another state",
                "ok.f511tx.l7 (Form 511 Line 16 / Form 511-NR Line 19)",
                CITE_F511TX,
                &["ok.f511tx.l7"],
                |ctx| ctx.get_money("ok.f511tx.l7"),
            )?;

            money_node(
                g,
                "ok.f511.l18",
                "Income tax after nonrefundable credits",
                "FY: max(0, l14 - l15 - l16); PY/NR: max(0, ok.f511nr.l18 - l16)",
                CITE_F511,
                &[
                    "ok.residency",
                    "ok.f511.l14",
                    "ok.f511.l15",
                    "ok.f511nr.l18",
                    "ok.f511.l16",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        (ctx.get_money("ok.f511nr.l18") - ctx.get_money("ok.f511.l16"))
                            .non_negative()
                    } else {
                        (ctx.get_money("ok.f511.l14")
                            - ctx.get_money("ok.f511.l15")
                            - ctx.get_money("ok.f511.l16"))
                        .non_negative()
                    }
                },
            )?;

            money_node(
                g,
                "ok.f511.l19",
                "Oklahoma use tax due",
                "ok.use_tax_due",
                CITE_F511,
                &["ok.use_tax_due"],
                |ctx| {
                    ctx.get_money("ok.use_tax_due")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511.l20",
                "Balance (tax plus use tax)",
                "ok.f511.l18 + ok.f511.l19",
                CITE_F511,
                &["ok.f511.l18", "ok.f511.l19"],
                |ctx| ctx.get_money("ok.f511.l18") + ctx.get_money("ok.f511.l19"),
            )?;

            // Withholding, estimated payments, refundable credits
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ok.f511.l21",
                "Oklahoma income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G Oklahoma state withholding",
                CITE_F511,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "OK") + sum_state_1099_withholding(ctx, "OK"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511.l22",
                "2026 Oklahoma estimated tax payments",
                "ok.estimated_payments",
                CITE_F511,
                &["ok.estimated_payments"],
                |ctx| {
                    ctx.get_money("ok.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ok.f511.l25",
                "Sales Tax Relief Credit (Form 538-S)",
                "$40 per qualified exemption when full-year resident, claimed, and household gross income within $20,000/$50,000 limit ($0 for PY/NR)",
                CITE_F538S,
                &[
                    "ok.residency",
                    "ok.sales_tax_relief.claimed",
                    "ok.household_gross_income",
                    "ok.f511.l1",
                    "ok.sales_tax_relief.physical_disability",
                    "us.dependents.total",
                    "us.dependents.count",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::FullYear
                        || !ctx.get_bool("ok.sales_tax_relief.claimed")
                    {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let status = FilingStatus::from_ctx(ctx);
                    let is_mfj = status == FilingStatus::Mfj;
                    let deps = if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    };
                    let tp_65_end_2026 = ctx
                        .get_date("us.taxpayer.dob")
                        .is_some_and(|d| d.age_on(TAX_YEAR, 12, 31) >= 65);
                    let sp_65_end_2026 = is_mfj
                        && ctx
                            .get_date("us.spouse.dob")
                            .is_some_and(|d| d.age_on(TAX_YEAR, 12, 31) >= 65);
                    let elevated = deps > 0
                        || tp_65_end_2026
                        || sp_65_end_2026
                        || ctx.get_bool("ok.sales_tax_relief.physical_disability");
                    let limit = if elevated {
                        cp.sales_tax_relief_elevated_income_limit
                    } else {
                        cp.sales_tax_relief_base_income_limit
                    };
                    let household_income = if !ctx.get("ok.household_gross_income").is_absent() {
                        ctx.get_money("ok.household_gross_income").non_negative()
                    } else {
                        ctx.get_money("ok.f511.l1").non_negative()
                    };
                    if household_income > limit {
                        return Money::ZERO;
                    }
                    let reg_tp =
                        i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let reg_sp = i64::from(
                        is_mfj && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent"),
                    );
                    let qualified_exemptions = reg_tp + reg_sp + deps;
                    Money::from_cents(
                        cp.sales_tax_relief_per_exemption.cents() * qualified_exemptions,
                    )
                },
            )?;

            money_node(
                g,
                "ok.f511.l28",
                "Oklahoma earned income credit (Form 511-EIC)",
                "5% * ok.eic.2020_fed_eic * min(1, OK AGI / Fed AGI) ($0 for nonresidents)",
                CITE_F511EIC,
                &[
                    "ok.residency",
                    "us.eic.opt_out",
                    "ok.eic.2020_fed_eic",
                    "ok.f511.l1",
                    "ok.f511.l7",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident
                        || ctx.get_bool("us.eic.opt_out")
                    {
                        return Money::ZERO;
                    }
                    let fed_2020 = ctx.get_money("ok.eic.2020_fed_eic").non_negative();
                    if fed_2020.is_zero() {
                        return Money::ZERO;
                    }
                    let base = fed_2020.mul_rate(Params::load().credits.ok_eic_rate);
                    let factor =
                        proration_factor(ctx.get_money("ok.f511.l7"), ctx.get_money("ok.f511.l1"));
                    base.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "ok.f511.l33",
                "Total payments and credits",
                "l21 + l22 + l25 + l28",
                CITE_F511,
                &["ok.f511.l21", "ok.f511.l22", "ok.f511.l25", "ok.f511.l28"],
                |ctx| {
                    ctx.get_money("ok.f511.l21")
                        + ctx.get_money("ok.f511.l22")
                        + ctx.get_money("ok.f511.l25")
                        + ctx.get_money("ok.f511.l28")
                },
            )?;

            money_node(
                g,
                "ok.f511.l34",
                "Overpayment",
                "max(0, ok.f511.l33 - ok.f511.l20)",
                CITE_F511,
                &["ok.f511.l33", "ok.f511.l20"],
                |ctx| (ctx.get_money("ok.f511.l33") - ctx.get_money("ok.f511.l20")).non_negative(),
            )?;

            money_node(
                g,
                "ok.f511.l38",
                "Refund",
                "ok.f511.l34",
                CITE_F511,
                &["ok.f511.l34"],
                |ctx| ctx.get_money("ok.f511.l34"),
            )?;

            money_node(
                g,
                "ok.f511.l39",
                "Amount you owe",
                "max(0, ok.f511.l20 - ok.f511.l33)",
                CITE_F511,
                &["ok.f511.l20", "ok.f511.l33"],
                |ctx| (ctx.get_money("ok.f511.l20") - ctx.get_money("ok.f511.l33")).non_negative(),
            )?;

            money_node(
                g,
                "ok.f511.l42",
                "Total balance due",
                "ok.f511.l39",
                CITE_F511,
                &["ok.f511.l39"],
                |ctx| ctx.get_money("ok.f511.l39"),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "ok.summary.agi",
                "Oklahoma adjusted gross income",
                "ok.f511.l7",
                CITE_F511,
                &["ok.f511.l7"],
                |ctx| ctx.get_money("ok.f511.l7"),
            )?;

            money_node(
                g,
                "ok.summary.taxable_income",
                "Oklahoma taxable income",
                "ok.f511.l13",
                CITE_F511,
                &["ok.f511.l13"],
                |ctx| ctx.get_money("ok.f511.l13"),
            )?;

            money_node(
                g,
                "ok.summary.total_tax",
                "Oklahoma total tax",
                "ok.f511.l20",
                CITE_F511,
                &["ok.f511.l20"],
                |ctx| ctx.get_money("ok.f511.l20"),
            )?;

            money_node(
                g,
                "ok.summary.refund_or_owed",
                "Oklahoma refund (+) or tax due (-)",
                "ok.f511.l33 - ok.f511.l20",
                CITE_F511,
                &["ok.f511.l33", "ok.f511.l20"],
                |ctx| ctx.get_money("ok.f511.l33") - ctx.get_money("ok.f511.l20"),
            )?;

            register_ok_printed_fields(g)?;

            // Scope gate
            node(
                g,
                "ok.scope",
                "Oklahoma Tier 2 scope validation",
                "Validates residency values and guards out-of-state property/business exclusion (Line 4), unsplit muni interest, 2020 EIC rules, and ok.unsupported.*",
                CITE_F511,
                &[
                    "ok.residency",
                    "ok.out_of_state_income",
                    "ok.non_ok_muni_interest",
                    "ok.eic.2020_fed_eic",
                    "ok.unsupported.*",
                    "us.f1040.l2a",
                    "us.f1040.l27a",
                    "us.eic.opt_out",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ok.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Unrecognized Oklahoma residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["ok.residency".to_string()],
                            Some(CITE_F511NR.to_string()),
                        );
                    }

                    if ctx.get_money("ok.out_of_state_income") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Oklahoma out-of-state income exclusion (Form 511 Line 4 / Schedule 511-E) is outside Tier 2 scope",
                            vec!["ok.out_of_state_income".to_string()],
                            Some(CITE_F511.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("ok.non_ok_muni_interest").is_absent()
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) requires explicit ok.non_ok_muni_interest for Schedule 511-B Line 1",
                            vec!["ok.non_ok_muni_interest".to_string()],
                            Some(CITE_SCH511B.to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l27a") > Money::ZERO
                        && !ctx.get_bool("us.eic.opt_out")
                        && ctx.get("ok.eic.2020_fed_eic").is_absent()
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Oklahoma EIC (Form 511-EIC) requires 2020 federal EIC rules (ok.eic.2020_fed_eic) when federal EIC is claimed",
                            vec!["ok.eic_2020_computation".to_string()],
                            Some(CITE_F511EIC.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("ok.unsupported.*") {
                        if is_active_unsupported(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Oklahoma Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_F511.to_string()),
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
        register_tier1_resident_interview(registry, "ok", "Oklahoma", CITE_F511, false);
        register_tier2_ostc_interview(registry, "ok", "Oklahoma", CITE_F511TX);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ok.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_nr(g: &Graph) -> bool {
            g.get_value("ok.residency").as_str() == Some("nonresident")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ok.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ok.f511nr.ok_wages",
                QuestionKind::Money,
                "ok",
                "Oklahoma-sourced wages (Schedule 511-NR-1 Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Oklahoma-sourced W-2 wages; defaults to OK W-2 wages (or total wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(CITE_F511NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ok.f511nr.ok_other_income",
                QuestionKind::Money,
                "ok",
                "Oklahoma-sourced non-wage income net of OK adjustments and modifications (Form 511-NR Lines 1-5)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed override for OK-sourced non-wage income net of OK-sourced federal adjustments and Schedule 511-NR-A/B modifications.")
            .with_condition(is_pynr)
            .with_citation(CITE_F511NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ok.f511nr.nonresident_military",
                QuestionKind::Bool,
                "ok",
                "Nonresident active-duty military taxpayer qualifying for Schedule 511-NR-E Child Care / Child Tax Credit",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing as a nonresident military servicemember/spouse eligible for Schedule 511-NR-E (non-military nonresidents do not qualify).")
            .with_condition(is_nr)
            .with_citation(CITE_SCH511F),
        );

        registry.register_question(
            QuestionDef::new(
                "ok.ostc.non_personal_service",
                QuestionKind::Bool,
                "ok",
                "Other-state tax was paid on non-personal-service income (e.g., rental, interest, capital gain)",
            )
            .with_topic("state_credits")
            .with_help("Oklahoma Form 511-TX applies only to personal service income (wages, salaries, commissions, gambling winnings); non-personal-service income does not qualify.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_F511TX),
        );

        registry.register_question(
            QuestionDef::new(
                "ok.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ok",
                "Tax was paid to a foreign country or local government",
            )
            .with_topic("state_credits")
            .with_help("Oklahoma Form 511-TX applies only to income taxes paid to another U.S. state or Washington, D.C.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_F511TX),
        );

        for (fact, kind, label, help, cite) in [
            (
                "ok.non_ok_muni_interest",
                QuestionKind::Money,
                "Non-Oklahoma state and municipal bond interest",
                "Tax-exempt interest from bonds issued outside Oklahoma (Schedule 511-B Line 1).",
                CITE_SCH511B,
            ),
            (
                "ok.use_tax_due",
                QuestionKind::Money,
                "Oklahoma use tax due",
                "Use tax on out-of-state purchases where Oklahoma sales tax was not collected (Form 511 Line 19).",
                CITE_F511,
            ),
            (
                "ok.sales_tax_relief.claimed",
                QuestionKind::Bool,
                "Claim Form 538-S Sales Tax Relief Credit",
                "Elect to claim the $40/exemption Sales Tax Relief Credit if household gross income is within the $20,000 ($50,000 elevated) limit.",
                CITE_F538S,
            ),
            (
                "ok.household_gross_income",
                QuestionKind::Money,
                "Gross household income (Form 538-S)",
                "Combined taxable and nontaxable household income for the Form 538-S Sales Tax Relief Credit income test.",
                CITE_F538S,
            ),
            (
                "ok.sales_tax_relief.physical_disability",
                QuestionKind::Bool,
                "Qualifying physical disability for Form 538-S $50,000 income limit",
                "Check if taxpayer or spouse has a qualifying physical disability for the $50,000 Form 538-S income threshold.",
                CITE_F538S,
            ),
            (
                "ok.eic.2020_fed_eic",
                QuestionKind::Money,
                "Federal EIC computed under TY2020 rules (Form 511-EIC)",
                "Oklahoma EIC equals 5% of federal EIC computed under 2020 federal EIC rules.",
                CITE_F511EIC,
            ),
            (
                "ok.out_of_state_income",
                QuestionKind::Money,
                "Out-of-state property or business income (Form 511 Line 4)",
                "Out-of-state income exclusion (Schedule 511-E); non-zero amounts are outside Tier 1 scope.",
                CITE_F511,
            ),
            (
                "ok.csrs_in_lieu_of_ss",
                QuestionKind::Money,
                "Federal CSRS retirement benefits paid in lieu of Social Security",
                "100% exempt on Schedule 511-A Line 3.",
                CITE_SCH511A,
            ),
            (
                "ok.military_retirement",
                QuestionKind::Money,
                "U.S. Armed Forces military retirement benefits",
                "100% exempt on Schedule 511-A Line 4.",
                CITE_SCH511A,
            ),
            (
                "ok.govt_csrs_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer Oklahoma government or Federal CSRS retirement",
                "Up to $10,000 exclusion on Schedule 511-A Line 5 (shares $10,000 per-person cap with Line 6).",
                CITE_SCH511A,
            ),
            (
                "ok.govt_csrs_retirement.spouse",
                QuestionKind::Money,
                "Spouse Oklahoma government or Federal CSRS retirement",
                "Up to $10,000 exclusion on Schedule 511-A Line 5 (shares $10,000 per-person cap with Line 6).",
                CITE_SCH511A,
            ),
            (
                "ok.rrb_benefits",
                QuestionKind::Money,
                "Railroad Retirement Board benefits not already in Form 1040 Line 6b",
                "100% exempt on Schedule 511-A Line 7.",
                CITE_SCH511A,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ok", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Oklahoma TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Oklahoma2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    #[test]
    fn params_load_and_verify_hb2764_brackets() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 4);
        assert_eq!(p.tax_brackets.single[0].rate, Rate::ZERO);
        assert_eq!(p.tax_brackets.single[1].over, Money::from_dollars(3_750));
        assert_eq!(p.tax_brackets.single[2].over, Money::from_dollars(4_900));
        assert_eq!(p.tax_brackets.single[3].over, Money::from_dollars(7_200));
        assert_eq!(p.tax_brackets.single[3].rate, Rate::percent("4.5").unwrap());
        assert_eq!(p.tax_brackets.mfj[1].over, Money::from_dollars(7_500));
        assert_eq!(p.tax_table.table_ceiling, Money::from_dollars(95_000));
        assert_eq!(
            p.tax_table.over_ceiling_base_single_mfs,
            Money::from_dollars(4_060)
        );
        assert_eq!(
            p.tax_table.over_ceiling_base_mfj_hoh_qss,
            Money::from_dollars(3_845)
        );
        assert_eq!(p.exemptions.age_65_born_on_or_before, "1962-01-01");

        let bad = PARAMS_TOML.replace("per_exemption", "exemption_amount");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_and_tax_table_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("ok.f511", &Graph::new()), Some(false));

        let p = Params::load();
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(3_749)),
            Money::ZERO
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(3_750)),
            Money::from_dollars(1)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(47_650)),
            Money::from_dollars(1_931)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(14_775)),
            Money::from_dollars(235)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(91_025)),
            Money::from_dollars(3_881)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(91_025)),
            Money::from_dollars(3_667)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(94_999)),
            Money::from_dollars(4_059)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(95_000)),
            Money::from_dollars(4_060)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(4_285)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(3_300)),
            Money::ZERO
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(94_999)),
            Money::from_dollars(3_844)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(95_000)),
            Money::from_dollars(3_845)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(100_000)),
            Money::from_dollars(4_070)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(135_300)),
            Money::from_dollars(5_659)
        );
    }

    #[test]
    fn schedule_511a_d_f_538s_cliffs_and_dob_cutoff() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("ok.residency", Value::Enum("full_year_resident".into()));

        // Schedule 511-A retirement $10,000 cap & Schedule 511-D $17,000 cap
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(18_000)),
        );
        assert_eq!(
            g.get_value("ok.sch511a.l6").as_money(),
            Some(Money::from_dollars(10_000))
        );

        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l4", Value::Money(Money::from_dollars(2_000)));
        g.set_value("us.scha.l5a", Value::Money(Money::from_dollars(6_000)));
        g.set_value("us.scha.l5e", Value::Money(Money::from_dollars(10_000)));
        g.set_value("us.scha.l14", Value::Money(Money::from_dollars(3_000)));
        g.set_value("us.scha.l17", Value::Money(Money::from_dollars(35_000)));
        assert_eq!(
            g.get_value("ok.f511.l10").as_money(),
            Some(Money::from_dollars(22_000))
        );

        // Schedule 511-F $100,000 FAGI cliff (prorated 90k/100k = $99 while $10k retirement exclusion active, $110 when cleared)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_000)));
        g.set_value("us.f1040.l19", Value::Money(Money::from_dollars(2_200)));
        assert_eq!(
            g.get_value("ok.f511.l15").as_money(),
            Some(Money::from_dollars(99))
        );
        g.set_value("us.1099-r.0.box2a", Value::Money(Money::ZERO));
        assert_eq!(
            g.get_value("ok.f511.l15").as_money(),
            Some(Money::from_dollars(110))
        );
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_001)));
        assert_eq!(g.get_value("ok.f511.l15").as_money(), Some(Money::ZERO));

        // Form 538-S $20,000 / $50,000 household gross income cliff
        g.set_value("ok.sales_tax_relief.claimed", Value::Bool(true));
        g.set_value(
            "ok.household_gross_income",
            Value::Money(Money::from_dollars(20_000)),
        );
        assert_eq!(
            g.get_value("ok.f511.l25").as_money(),
            Some(Money::from_dollars(40))
        );
        g.set_value(
            "ok.household_gross_income",
            Value::Money(Money::from_dollars(20_001)),
        );
        assert_eq!(g.get_value("ok.f511.l25").as_money(), Some(Money::ZERO));

        // Special age 65+ exemption (dob <= 1962-01-01, FAGI <= $15,000 single)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(15_000)));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));
        assert_eq!(
            g.get_value("ok.f511.exemptions_count").as_integer(),
            Some(2)
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 2)));
        assert_eq!(
            g.get_value("ok.f511.exemptions_count").as_integer(),
            Some(1)
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(15_001)));
        assert_eq!(
            g.get_value("ok.f511.exemptions_count").as_integer(),
            Some(1)
        );

        // Unrecognized residency emits Unsupported; NR/PY Form 538-S = $0; NR EIC = $0; NR non-military L15 = $0
        g.set_value("ok.residency", Value::Enum("invalid_residency".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ok.residency")
        }));

        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(20_000)));
        g.set_value(
            "ok.household_gross_income",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value("ok.sales_tax_relief.claimed", Value::Bool(true));
        g.set_value(
            "ok.eic.2020_fed_eic",
            Value::Money(Money::from_dollars(1_000)),
        );
        g.set_value("us.f1040.l19", Value::Money(Money::from_dollars(2_000)));

        g.set_value("ok.residency", Value::Enum("part_year_resident".into()));
        g.set_value(
            "ok.f511nr.ok_wages",
            Value::Money(Money::from_dollars(10_000)),
        );
        assert_eq!(g.get_value("ok.f511.l25").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ok.f511.l28").as_money(),
            Some(Money::from_dollars(25))
        );
        // PY Line 15 prorated by ok.f511nr.l7 ($20k) / ok.f511.l1 ($20k) = 1.0 -> $100
        assert_eq!(
            g.get_value("ok.f511.l15").as_money(),
            Some(Money::from_dollars(100))
        );

        g.set_value("ok.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ok.f511.l25").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ok.f511.l28").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ok.f511.l15").as_money(), Some(Money::ZERO));
        g.set_value("ok.f511nr.nonresident_military", Value::Bool(true));
        assert_eq!(
            g.get_value("ok.f511.l15").as_money(),
            Some(Money::from_dollars(100))
        );

        let _ = Diagnostic::info("", vec![], None);
        let _ = Scenario::from_toml_str("");
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ok_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ok", module().as_ref());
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

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"ok.f511".to_string()));
        assert!(form_ids.contains(&"ok.f511nr".to_string()));
        assert!(form_ids.contains(&"ok.f511tx".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ok.residency",
            "ok.f511nr.ok_wages",
            "ok.f511nr.ok_other_income",
            "ok.f511nr.nonresident_military",
            "ok.other_state_credit_claimed",
            "ok.ostc.other_state",
            "ok.ostc.qualifying_income",
            "ok.ostc.tax_paid",
            "ok.ostc.non_personal_service",
            "ok.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_ok_graph();
        g.set_value("ok.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ok.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ok"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ok.f511nr.ok_wages"));
        assert!(!fy_facts.contains(&"ok.f511nr.ok_other_income"));
        assert!(!fy_facts.contains(&"ok.f511nr.nonresident_military"));
        assert!(!fy_facts.contains(&"ok.ostc.non_personal_service"));
        assert!(!fy_facts.contains(&"ok.ostc.is_local_or_foreign"));

        g.set_value("ok.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("ok"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ok.f511nr.ok_wages"));
        assert!(nr_facts.contains(&"ok.f511nr.ok_other_income"));
        assert!(nr_facts.contains(&"ok.f511nr.nonresident_military"));
        for q in nr_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ok.f511nr."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("ok.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ok.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("ok"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"ok.ostc.non_personal_service"));
        assert!(ostc_facts.contains(&"ok.ostc.is_local_or_foreign"));
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ok.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_with_exact_rates_and_edge_cases() {
        // Worked Example 1: Nonresident zero OK source
        let mut g = setup_ok_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ok.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g.get_value("ok.f511nr.l7").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("ok.f511nr.l6").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ok.f511nr.l17").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ok.f511nr.l18").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ok.f511.l18").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ok.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: Nonresident $40k OK ($1,600 WH) + $60k TX
        let mut g2 = setup_ok_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ok.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("OK".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(1_600)));
        g2.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(60_000)));

        assert_eq!(g2.get_value("ok.f511.l13").as_money(), Some(d(92_650)));
        assert_eq!(g2.get_value("ok.f511.l14").as_money(), Some(d(3_956)));
        assert_eq!(
            g2.get_value("ok.f511nr.l17").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g2.get_value("ok.f511nr.l18").as_money(), Some(d(1_582)));
        assert_eq!(g2.get_value("ok.f511.l18").as_money(), Some(d(1_582)));
        assert_eq!(
            g2.get_value("ok.summary.total_tax").as_money(),
            Some(d(1_582))
        );
        assert_eq!(
            g2.get_value("ok.summary.refund_or_owed").as_money(),
            Some(d(18))
        );
        assert!(
            !g2.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 3: Part-Year Resident $40k OK incl. $15k taxed by CO
        let mut g3 = setup_ok_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ok.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g3.set_value("us.w2.0.box15", Value::Text("OK".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(25_000)));
        g3.set_value("us.w2.1.box15", Value::Text("CO".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(15_000)));
        g3.set_value("us.w2.2.box15", Value::Text("AZ".into()));
        g3.set_value("us.w2.2.box16", Value::Money(d(60_000)));
        g3.set_value("ok.f511nr.ok_wages", Value::Money(d(40_000)));
        g3.set_value("ok.other_state_credit_claimed", Value::Bool(true));
        g3.set_value("ok.ostc.other_state", Value::Text("CO".into()));
        g3.set_value("ok.ostc.qualifying_income", Value::Money(d(15_000)));
        g3.set_value("ok.ostc.tax_paid", Value::Money(d(700)));

        assert_eq!(g3.get_value("ok.f511nr.l6").as_money(), Some(d(40_000)));
        assert_eq!(
            g3.get_value("ok.f511nr.l17").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g3.get_value("ok.f511nr.l18").as_money(), Some(d(1_582)));
        assert_eq!(
            g3.get_value("ok.f511tx.l3").as_rate(),
            Some(Rate::decimal("0.3750").unwrap())
        );
        assert_eq!(g3.get_value("ok.f511tx.l5").as_money(), Some(d(593)));
        assert_eq!(g3.get_value("ok.f511.l16").as_money(), Some(d(593)));
        assert_eq!(g3.get_value("ok.f511.l18").as_money(), Some(d(989)));
        assert_eq!(
            g3.get_value("ok.summary.total_tax").as_money(),
            Some(d(989))
        );
        assert!(
            !g3.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 4: Full-Year Resident Form 511-TX (NY $40k, $3k paid)
        let mut g4 = setup_ok_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ok.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g4.set_value("us.w2.0.box15", Value::Text("OK".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g4.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g4.set_value("ok.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ok.ostc.other_state", Value::Text("NY".into()));
        g4.set_value("ok.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ok.ostc.tax_paid", Value::Money(d(3_000)));

        assert_eq!(g4.get_value("ok.f511.l7").as_money(), Some(d(100_000)));
        assert_eq!(g4.get_value("ok.f511.l13").as_money(), Some(d(92_650)));
        assert_eq!(g4.get_value("ok.f511.l14").as_money(), Some(d(3_956)));
        assert_eq!(
            g4.get_value("ok.f511tx.l3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g4.get_value("ok.f511tx.l5").as_money(), Some(d(1_582)));
        assert_eq!(g4.get_value("ok.f511.l16").as_money(), Some(d(1_582)));
        assert_eq!(g4.get_value("ok.f511.l18").as_money(), Some(d(2_374)));
        assert_eq!(
            g4.get_value("ok.summary.total_tax").as_money(),
            Some(d(2_374))
        );
        assert!(
            !g4.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Edge cases: PY fallback to us.f1040.l1z when no W-2 state codes, negative ok_other_income,
        // and l7 <= 0 < l6 => 1.0000
        let mut g_edge = setup_ok_graph();
        g_edge.set_value("us.filing_status", Value::Enum("single".into()));
        g_edge.set_value("ok.residency", Value::Enum("part_year_resident".into()));
        g_edge.set_value("us.f1040.l1z", Value::Money(d(50_000)));
        g_edge.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        assert_eq!(g_edge.get_value("ok.f511nr.l6").as_money(), Some(d(50_000)));
        assert_eq!(g_edge.get_value("ok.f511nr.l7").as_money(), Some(d(30_000)));
        assert_eq!(g_edge.get_value("ok.f511nr.l17").as_rate(), Some(Rate::ONE));

        // Negative ok_other_income exceeding ok_wages floors l6 at $0 -> l17 = 0.0000
        g_edge.set_value("ok.f511nr.ok_other_income", Value::Money(d(-60_000)));
        assert_eq!(
            g_edge.get_value("ok.f511nr.l6").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_edge.get_value("ok.f511nr.l17").as_rate(),
            Some(Rate::ZERO)
        );

        // All-source AGI = $0 (e.g. FAGI $0) while OK AGI > $0 => l17 = 1.0000
        g_edge.set_value("ok.f511nr.ok_other_income", Value::Money(Money::ZERO));
        g_edge.set_value("us.f1040.l11b", Value::Money(d(-10_000)));
        assert_eq!(
            g_edge.get_value("ok.f511nr.l7").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g_edge.get_value("ok.f511nr.l6").as_money(), Some(d(50_000)));
        assert_eq!(g_edge.get_value("ok.f511nr.l17").as_rate(), Some(Rate::ONE));

        // 4-decimal ROUND_HALF_UP check: 20,000 / 30,000 -> 0.6667
        g_edge.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g_edge.set_value("ok.f511nr.ok_wages", Value::Money(d(20_000)));
        assert_eq!(
            g_edge.get_value("ok.f511nr.l17").as_rate(),
            Some(Rate::new(6_667, 10_000))
        );

        // Form 511 Line 4 out-of-state property/business exclusion remains Unsupported in ok.scope
        g_edge.set_value("ok.out_of_state_income", Value::Money(d(5_000)));
        assert!(g_edge.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "ok.out_of_state_income")
        }));
    }

    #[test]
    fn ostc_nonresident_non_personal_service_local_foreign_and_no_tax_guards() {
        let mut g = setup_ok_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ok.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("ok.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ok.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ok.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ok.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming Form 511-TX emits Error + $0
        g.set_value("ok.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ok.other_state_credit_claimed")
        }));

        // Non-personal-service income emits Error + $0
        g.set_value("ok.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ok.ostc.non_personal_service", Value::Bool(true));
        assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ok.ostc.non_personal_service")
        }));

        // Local or foreign tax emits Error + $0
        g.set_value("ok.ostc.non_personal_service", Value::Bool(false));
        g.set_value("ok.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ok.ostc.is_local_or_foreign")
        }));

        // Territory (PR) emits Error + $0
        g.set_value("ok.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("ok.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ok.ostc.other_state")
        }));

        // No-income-tax state (TX) and home state (OK) emit Error + $0
        for bad_state in ["TX", "OK"] {
            g.set_value("ok.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "ok.ostc.other_state")
            }));
        }

        // DC is allowed
        g.set_value("ok.ostc.other_state", Value::Text("DC".into()));
        assert_eq!(g.get_value("ok.f511tx.l7").as_money(), Some(d(1_582)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn ok_2026_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/ok/ok-single-w2.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-mfj-senior.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-mfj-over-100k.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-itemized-sch511d-538s.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-special65-dob-boundary.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-nonresident-zero-source.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-nonresident-mixed-w2.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-part-year-ostc-co.toml"),
            include_str!("../../../fixtures/states/2026/ok/ok-resident-ostc-ny.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
                "unexpected diagnostics in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    #[test]
    fn incremental_toggle_parity_for_residency_and_ostc() {
        let mut g_inc = setup_ok_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("OK".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g_inc.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g_inc.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g_inc.set_value("ok.ostc.other_state", Value::Text("NY".into()));
        g_inc.set_value("ok.ostc.qualifying_income", Value::Money(d(40_000)));
        g_inc.set_value("ok.ostc.tax_paid", Value::Money(d(3_000)));

        for (res, claim_ostc) in [
            ("full_year_resident", false),
            ("full_year_resident", true),
            ("part_year_resident", true),
            ("part_year_resident", false),
            ("nonresident", false),
            ("full_year_resident", false),
        ] {
            g_inc.set_value("ok.residency", Value::Enum(res.into()));
            g_inc.set_value("ok.other_state_credit_claimed", Value::Bool(claim_ostc));
            let mut g_full = g_inc.clone();
            g_full.recompute_all();
            assert_eq!(
                g_inc.get_value("ok.f511.l18"),
                g_full.get_value("ok.f511.l18")
            );
            assert_eq!(
                g_inc.get_value("ok.summary.total_tax"),
                g_full.get_value("ok.summary.total_tax")
            );
            assert!(
                !g_inc
                    .get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }
    }
}
