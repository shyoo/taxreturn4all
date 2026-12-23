//! Oklahoma tax year 2025 module (`ok` — Form 511, Schedules 511-A/B/D/F, Forms 538-S & 511-EIC).
//!
//! Implements TY2025 Oklahoma full-year resident individual income tax per
//! `research/specs/2025/ok/resident.md` and `crates/t4a-states-2025/params/ok.toml`:
//! - Federal AGI starting point (`Form 511` Line 1 = `us.f1040.l11a`)
//! - Schedule 511-A subtractions: U.S. government obligations interest (`l1`), 100% Social Security
//!   benefits (`l2`), CSRS in lieu of SS (`l3`), military retirement (`l4`), up-to-`$10,000`
//!   per-person OK/CSRS (`l5`) and other retirement exclusions (`l6`), RRB (`l7`), and taxable
//!   state income tax refund (`l13`)
//! - Schedule 511-B Line 1 addition for non-Oklahoma state/municipal bond interest
//! - Oklahoma standard deduction (`$6,350`/`$12,700`/`$9,350`) or Schedule 511-D itemized
//!   deductions (`$17,000` cap on non-medical/non-charitable items after removing SALT)
//! - Oklahoma exemptions (`$1,000` each for regular, dependent, blind, and special age 65+ under
//!   Federal AGI cap)
//! - TY2025 6-bracket schedule (`0.25%`–`4.75%`) via 2025 OK Income Tax Table (`< $100,000`) and
//!   `$100,000+` Tax Computation Worksheets (HB 2764 restructure begins TY2026)
//! - Schedule 511-F Child Care / Child Tax Credit (`max(20% fed child care, 5% fed CTC+ACTC)` if
//!   Federal AGI `<= $100,000`, prorated by `OK AGI / Fed AGI`)
//! - Form 538-S Sales Tax Relief Credit (`$40`/exemption under `$20k`/`$50k` income cap)
//! - Form 511-EIC (`5%` refundable EIC under 2020 federal rules) & OK withholding (`l21`, `l22`)
//! - Explicit `Unsupported` scope gates (`ok.scope`)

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

/// The Oklahoma TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ok.toml");

const CITE_F511: &str = "ok-otc.f511-pkt.2025 pp.3, 8-15, 42-44 (Form 511)";
const CITE_SCH511A: &str = "ok-otc.f511-pkt.2025 pp.16-19, 45 (Schedule 511-A)";
const CITE_SCH511B: &str = "ok-otc.f511-pkt.2025 p.20 (Schedule 511-B)";
const CITE_TAX: &str = "ok-otc.f511-pkt.2025 pp.27-38 (2025 OK Tax Table & Worksheets); ok-leg.hb2764.2025 pp.10-12 (68 O.S. § 2355(C))";
const CITE_SCH511F: &str = "ok-otc.f511-pkt.2025 pp.11, 47 (Schedule 511-F)";
const CITE_F538S: &str = "ok-otc.f511-pkt.2025 pp.15, 50-52; ok-otc.f538-s.2025 pp.1-3";
const CITE_F511EIC: &str = "ok-otc.f511-pkt.2025 p.15; ok-otc.f511-eic.2025 pp.1-2";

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

/// Verified TY2025 Oklahoma tax parameters from `params/ok.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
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
    let deps = ctx.get_integer("us.dependents.count").max(0);
    let blind_tp = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
    let blind_sp = i64::from(is_mfj && ctx.get_bool("us.spouse.is_blind"));

    let fed_agi = ctx.get_money("ok.f511.l1");
    let under_65_cap = fed_agi <= *ex.special_65_agi_limit.get(status);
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

/// Computes Form 511 Line 14a using the 2025 Oklahoma Income Tax Table (`< $100,000`)
/// and `$100,000+` Tax Computation Worksheets (`68 O.S. § 2355(C)`).
fn compute_ok_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let table_limit = Money::from_dollars(100_000);

    if ti < table_limit {
        let dollars = ti.whole_dollars().unwrap_or(0);
        let bucket_lo = (dollars / 50) * 50;
        let midpoint = Money::from_dollars(bucket_lo + 25);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        // 2025 Oklahoma Tax Computation Worksheets (Packet p. 38):
        // Single/MFS: $4,562 + 4.75% of excess over $100,000
        // MFJ/HOH/QSS: $4,373 + 4.75% of excess over $100,000
        let base_100k = if status.is_single_or_mfs() {
            Money::from_dollars(4_562)
        } else {
            Money::from_dollars(4_373)
        };
        let top_rate = brackets.last().expect("non-empty OK brackets").rate;
        (base_100k + (ti - table_limit).mul_rate(top_rate)).round_dollars()
    }
}

fn proration_factor(ok_agi: Money, fed_agi: Money) -> Rate {
    if fed_agi <= Money::ZERO || ok_agi >= fed_agi {
        return Rate::ONE;
    }
    if ok_agi <= Money::ZERO {
        return Rate::ZERO;
    }
    ok_agi.ratio(fed_agi).unwrap_or(Rate::ZERO).clamp_unit()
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
        "taxpayer born on or before 1961-01-01",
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
        "MFJ && spouse born on or before 1961-01-01",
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
        ("l16", "Credit for taxes paid to another state"),
        ("l17", "Other nonrefundable credits (Form 511-CR)"),
        ("l23", "2025 payment with extension"),
        ("l32", "Prior amended-return tax/payments adjustment"),
        ("l35", "Overpayment applied to 2026 estimated tax"),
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

/// Oklahoma TY2025 [`StateModule`] (`Form 511` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Oklahoma2025;

impl StateModule for Oklahoma2025 {
    fn state_code(&self) -> &str {
        "ok"
    }

    fn display_name(&self) -> &str {
        "Oklahoma"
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
        Some("ok.f511")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ok.f511",
                "Form 511 — Oklahoma Resident Individual Income Tax Return",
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

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f511" | "ok.f511" => Some(true),
            _ => None,
        }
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
            "Sign and date Form 511 page 3 (both spouses must sign if filing a joint return)."
                .to_string(),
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
        attachments.push("Do not staple forms together; use a paper clip if needed.".to_string());
        attachments.push("Source: ok-otc.f511-pkt.2025 pp.26, 42-44.".to_string());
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
                "us.f1040.l11a rounded to whole dollars",
                CITE_F511,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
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

            money_node(
                g,
                "ok.f511.l7",
                "Oklahoma adjusted gross income",
                "ok.f511.l5 + ok.f511.l6",
                CITE_F511,
                &["ok.f511.l5", "ok.f511.l6"],
                |ctx| ctx.get_money("ok.f511.l5") + ctx.get_money("ok.f511.l6"),
            )?;

            money_node(
                g,
                "ok.f511.l8",
                "Oklahoma adjustments",
                "$0 in Tier 1",
                CITE_F511,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ok.f511.l9",
                "Oklahoma income after adjustments",
                "ok.f511.l7 - ok.f511.l8",
                CITE_F511,
                &["ok.f511.l7", "ok.f511.l8"],
                |ctx| ctx.get_money("ok.f511.l7") - ctx.get_money("ok.f511.l8"),
            )?;

            // Schedule 511-D & Form 511 Line 10
            let sch511d_cite = p.itemized_deductions.source.clone();
            money_node(
                g,
                "ok.sch511d.l11",
                "Oklahoma itemized deductions",
                "Fed Sch A l17 minus state/local income/sales taxes, capping non-medical/non-charitable at $17,000",
                sch511d_cite,
                &[
                    "us.f1040.itemizes",
                    "us.scha.l17",
                    "us.scha.l4",
                    "us.scha.l5a",
                    "us.scha.l5e",
                    "us.scha.l14",
                ],
                |ctx| {
                    if !ctx.get_bool("us.f1040.itemizes") {
                        return Money::ZERO;
                    }
                    let cap = Params::load()
                        .itemized_deductions
                        .non_medical_non_charitable_cap;
                    let scha_17 = ctx.get_money("us.scha.l17").non_negative();
                    let medical = ctx.get_money("us.scha.l4").non_negative();
                    let charity = ctx.get_money("us.scha.l14").non_negative();
                    let salt_income_sales = ctx
                        .get_money("us.scha.l5a")
                        .non_negative()
                        .min(ctx.get_money("us.scha.l5e").non_negative());
                    let base = (scha_17 - salt_income_sales).non_negative();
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

            // Line 14a: Oklahoma Income Tax
            money_node(
                g,
                "ok.f511.l14a",
                "Oklahoma income tax (Table / Worksheet)",
                "2025 OK Tax Table (< $100,000) or $100,000+ Tax Computation Worksheet",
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

            // Line 15: Schedule 511-F Child Care / Child Tax Credit
            money_node(
                g,
                "ok.f511.l15",
                "Oklahoma child care / child tax credit",
                "If Fed AGI <= $100,000: max(20% fed child care credit, 5% fed CTC+ACTC) * min(1, OK AGI / Fed AGI)",
                CITE_SCH511F,
                &[
                    "ok.f511.l1",
                    "ok.f511.l7",
                    "us.f2441.l11",
                    "us.f1040.l19",
                    "us.f1040.l28",
                ],
                |ctx| {
                    let cp = &Params::load().credits;
                    let fed_agi = ctx.get_money("ok.f511.l1");
                    if fed_agi > cp.child_care_ctc_agi_limit {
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
                    let ok_agi = ctx.get_money("ok.f511.l7");
                    let factor = proration_factor(ok_agi, fed_agi);
                    base.mul_rate_dollars(factor)
                },
            )?;

            money_node(
                g,
                "ok.f511.l18",
                "Income tax after nonrefundable credits",
                "max(0, ok.f511.l14 - ok.f511.l15)",
                CITE_F511,
                &["ok.f511.l14", "ok.f511.l15"],
                |ctx| {
                    (ctx.get_money("ok.f511.l14") - ctx.get_money("ok.f511.l15")).non_negative()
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
                "2025 Oklahoma estimated tax payments",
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
                "$40 per qualified exemption when claimed and household gross income within $20,000/$50,000 limit",
                CITE_F538S,
                &[
                    "ok.sales_tax_relief.claimed",
                    "ok.household_gross_income",
                    "ok.f511.l1",
                    "ok.sales_tax_relief.physical_disability",
                    "us.dependents.count",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                ],
                |ctx| {
                    if !ctx.get_bool("ok.sales_tax_relief.claimed") {
                        return Money::ZERO;
                    }
                    let cp = &Params::load().credits;
                    let status = FilingStatus::from_ctx(ctx);
                    let is_mfj = status == FilingStatus::Mfj;
                    let deps = ctx.get_integer("us.dependents.count").max(0);
                    let tp_65_end_2025 = ctx
                        .get_date("us.taxpayer.dob")
                        .is_some_and(|d| d.age_on(2025, 12, 31) >= 65);
                    let sp_65_end_2025 = is_mfj
                        && ctx
                            .get_date("us.spouse.dob")
                            .is_some_and(|d| d.age_on(2025, 12, 31) >= 65);
                    let elevated = deps > 0
                        || tp_65_end_2025
                        || sp_65_end_2025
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
                "5% * ok.eic.2020_fed_eic * min(1, OK AGI / Fed AGI)",
                CITE_F511EIC,
                &[
                    "us.eic.opt_out",
                    "ok.eic.2020_fed_eic",
                    "ok.f511.l1",
                    "ok.f511.l7",
                ],
                |ctx| {
                    if ctx.get_bool("us.eic.opt_out") {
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
                "Oklahoma Tier 1 scope validation",
                "Enforces full-year resident Form 511 scope and guards nonresidents, out-of-state income, other-state credits, unsplit muni interest, 2020 EIC rules, and ok.unsupported.*",
                CITE_F511,
                &[
                    "ok.residency",
                    "ok.out_of_state_income",
                    "ok.other_state_credit_claimed",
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
                        && res != "full_year_resident"
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Oklahoma returns (Form 511-NR) are outside Tier 1 scope",
                            vec!["ok.nonresident".to_string()],
                            Some("ok-otc.f511nr-pkt.2025; ok-otc.f511-pkt.2025 p.3".to_string()),
                        );
                    }

                    if ctx.get_money("ok.out_of_state_income") > Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Oklahoma out-of-state income exclusion (Form 511 Line 4 / Schedule 511-E) is outside Tier 1 scope",
                            vec!["ok.out_of_state_income".to_string()],
                            Some(CITE_F511.to_string()),
                        );
                    }

                    if ctx.get_bool("ok.other_state_credit_claimed") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Oklahoma credit for taxes paid to another state (Form 511-TX / Line 16) is outside Tier 1 scope",
                            vec!["ok.other_state_credit".to_string()],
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

                    for (key, _) in ctx.query("ok.unsupported.*") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Oklahoma Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_F511.to_string()),
                        );
                    }

                    Value::Bool(in_scope)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ok", "Oklahoma", CITE_F511, false);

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

/// Builds the Oklahoma TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Oklahoma2025)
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
        m.register_rules(&mut graph).expect("ok register_rules");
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
        assert_eq!(p.standard_deduction.single, Money::from_dollars(6_350));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(12_700));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(9_350));
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(1_000));
        assert_eq!(
            p.subtractions.retirement_exclusion_max_per_person,
            Money::from_dollars(10_000)
        );
        assert_eq!(p.credits.child_care_rate, Rate::percent("20").unwrap());
        assert_eq!(p.credits.child_tax_credit_rate, Rate::percent("5").unwrap());
        assert_eq!(p.credits.ok_eic_rate, Rate::percent("5").unwrap());
        assert_eq!(p.credits.ok_eic_federal_rule_year, 2020);
        assert_eq!(
            p.credits.sales_tax_relief_per_exemption,
            Money::from_dollars(40)
        );

        let bad = PARAMS_TOML.replace("per_exemption", "exemption_amount");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_100k_worksheet_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(57_650)),
            Money::from_dollars(2_551)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(99_950)),
            Money::from_dollars(4_560)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(4_562)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(68_300)),
            Money::from_dollars(2_868)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(99_950)),
            Money::from_dollars(4_372)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(100_000)),
            Money::from_dollars(4_373)
        );
        assert_eq!(
            compute_ok_tax(p, FilingStatus::Mfj, Money::from_dollars(245_300)),
            Money::from_dollars(11_275)
        );
    }

    #[test]
    fn fixture_ok_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ok_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ok_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ok_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ok_high_earner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-high-earner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ok_nonresident_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ok/ok-nonresident-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["ok.nonresident".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn schedule_511d_sales_tax_relief_511eic_and_scope() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Schedule 511-D itemized deductions ($17,000 cap on non-medical/non-charitable)
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l4", Value::Money(Money::from_dollars(2_000)));
        g.set_value("us.scha.l5a", Value::Money(Money::from_dollars(6_000)));
        g.set_value("us.scha.l5e", Value::Money(Money::from_dollars(10_000)));
        g.set_value("us.scha.l14", Value::Money(Money::from_dollars(3_000)));
        // Mortgage interest = $20,000, real estate tax = $4,000 -> total Sch A l17 = 2k + 10k + 20k + 3k = $35,000
        g.set_value("us.scha.l17", Value::Money(Money::from_dollars(35_000)));
        // Base after removing $6,000 income/sales tax = $29,000; other = 29,000 - 2,000 - 3,000 = $24,000 -> capped $17,000
        // Result = $2,000 + $3,000 + $17,000 = $22,000
        assert_eq!(
            g.get_value("ok.f511.l10").as_money(),
            Some(Money::from_dollars(22_000))
        );

        // Form 538-S Sales Tax Relief Credit & Form 511-EIC
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(18_000)));
        g.set_value("ok.sales_tax_relief.claimed", Value::Bool(true));
        g.set_value("us.dependents.count", Value::Integer(1));
        assert_eq!(
            g.get_value("ok.f511.l25").as_money(),
            Some(Money::from_dollars(80))
        );
        g.set_value(
            "ok.eic.2020_fed_eic",
            Value::Money(Money::from_dollars(3_000)),
        );
        assert_eq!(
            g.get_value("ok.f511.l28").as_money(),
            Some(Money::from_dollars(150))
        );

        // Special age 65+ exemption (born <= 1961-01-01, FAGI <= $15,000 single)
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(15_000)));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 1, 1)));
        assert_eq!(
            g.get_value("ok.f511.exemptions_count").as_integer(),
            Some(3)
        );
    }
}
