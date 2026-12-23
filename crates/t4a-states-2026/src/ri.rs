//! Rhode Island tax year 2026 module (`ri` — Form RI-1040, Form RI-1040NR,
//! Schedules M, E, I, II, III, EIC, W).
//!
//! Implements TY2026 Rhode Island Tier 1 full-year resident core and Tier 2
//! Nonresident / Part-Year Resident + Other-State Tax Credit expansion per
//! `research/specs/2026/ri/resident.md`, `research/specs/2026/ri/phase2.md`,
//! and `research/sources/ri-2026.toml`:
//! - Federal AGI starting point (`Form RI-1040` / `RI-1040NR` Line 1 = `us.f1040.l11b`,
//!   fallback `us.f1040.l11a`)
//! - Schedule M modifications: U.S. government obligations interest (`l1a`), Railroad Retirement
//!   (`l1d`), Social Security modification (`l1s`, born `<= 1960-01-01` and Federal AGI
//!   `< $110,500` / `< $138,100` MFJ/QSS, prorated by eligible spouse's SSA-1099 share when only
//!   one MFJ spouse reached FRA), `$50,000` per-person non-IRA pension/401(k)/403(b)/annuity
//!   modification (`l1t`, born `<= 1960-01-01` and Federal AGI `< $110,500` / `< $138,100`,
//!   reduced by military pension modification), military service pension (`l1v`), non-RI muni bond
//!   interest (`l2a`), and permanent `IRC § 174A` R&E decoupling guard (`l2k` / `l2_hr1_174a`)
//! - RI standard deduction (`$11,200`/`$22,400`/`$16,800`, no federal itemized deductions allowed)
//!   and `$5,250` exemptions (`Schedule E`, `0` when claimable as dependent), both with 20% step-down
//!   phaseout from `$261,000` to `$290,800` Modified Federal AGI (`$7,450` step)
//! - Uniform `3.75%`/`4.75%`/`5.99%` brackets (`$82,050` / `$186,450`; `$3,076.88` / `$8,035.88`
//!   cumulative tax) via `$50`-bucket Tax Table (`< $100,000`) and Tax Rate Schedule (`>= $100,000`)
//! - Schedule I Child & Dependent Care Credit (`25%` of `us.f2441.l11` capped at tax, subtracted
//!   before RI-1040NR allocation), Schedule EIC (`16%` refundable RI EIC, prorated by `alloc_pct` on
//!   Form RI-1040NR), Schedule W withholding, and Individual Mandate guard (`IND-HEALTH`, exempt for
//!   full-year nonresidents)
//! - Form RI-1040NR (`Schedule II` Nonresident & `Schedule III` Part-Year Resident) 4-decimal
//!   allocation ratio (`0.0000`–`1.0000`), RI-1040 Schedule II FY OSTC (`l9b`), and RI-1040NR
//!   Schedule III Part 2 PY OSTC (`sch3.l27`), barring nonresidents and local/foreign/no-tax jurisdictions
//! - Explicit `Unsupported` scope gates (`ri.scope`, including `ri.nr.joint_mixed_residency`)
//! - Excludes TY2027-effective H.B. 7127 Sub. A provisions (`eff. 2027-01-01`: 1% surtax, SS FRA
//!   repeal, `$330` RI Child Tax Credit, and `IRC §§ 163(j), 1202` decoupling).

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

/// The Rhode Island TY2026 parameter definition, verbatim TOML.
pub const PARAMS_TOML: &str = r#"# Rhode Island parameters for tax year 2026 (returns filed in 2027).
#
# Every group carries `source`: citations into documents registered in
# research/sources/ri-2026.toml and research/sources/ri-2025.toml.
# Amounts are dollar strings (parsed into Money); rates are percent strings ("5.99" = 5.99%).
# Filing-status keys: single | mfj | mfs | hoh | qss.

[regime]
source = "ri-dot.adv-2026-24.2026; ri-dot.ri1040es.2026; ri-dot.ri1040.2025 p.1; ri-dot.i1040.2025 pp.I-1..I-4"
regime = "progressive_brackets"
starting_point = "federal_agi"
primary_form = "Form RI-1040"
filing_due_date = "2027-04-15"

[tax_brackets]
source = "ri-dot.adv-2026-24.2026 p.2; ri-dot.ri1040es.2026 p.1; ri-dot.withholding-booklet.2026 p.8; ri-dot.tax-tables.2025 pp.T-1..T-7"
note = "Indexed TY2026 Rhode Island brackets (3.75% / 4.75% / 5.99%) apply uniformly to all filing status types."
single = [
    { over = "0", rate = "3.75" },
    { over = "82050", rate = "4.75" },
    { over = "186450", rate = "5.99" },
]
mfj = [
    { over = "0", rate = "3.75" },
    { over = "82050", rate = "4.75" },
    { over = "186450", rate = "5.99" },
]
mfs = [
    { over = "0", rate = "3.75" },
    { over = "82050", rate = "4.75" },
    { over = "186450", rate = "5.99" },
]
hoh = [
    { over = "0", rate = "3.75" },
    { over = "82050", rate = "4.75" },
    { over = "186450", rate = "5.99" },
]
qss = [
    { over = "0", rate = "3.75" },
    { over = "82050", rate = "4.75" },
    { over = "186450", rate = "5.99" },
]

[standard_deduction]
source = "ri-dot.adv-2026-24.2026 p.1; ri-dot.ri1040es.2026 p.2 Deduction Worksheet; ri-dot.ri1040.2025 p.1"
note = "Indexed TY2026 standard deduction (federal itemized deductions are not allowed). Phased out in 20% increments per $7,450 (or fraction thereof) of Modified Federal AGI above $261,000, reaching $0 above $290,800."
single = "11200"
mfj = "22400"
mfs = "11200"
hoh = "16800"
qss = "22400"
phaseout_start = "261000"
phaseout_step = "7450"
phaseout_max_excess = "29800"

[exemptions]
source = "ri-dot.adv-2026-24.2026 p.1; ri-dot.ri1040es.2026 p.2 Exemption Worksheet; ri-dot.withholding-booklet.2026 p.22; ri-dot.i1040.2025 pp.I-5, I-7"
note = "Indexed TY2026 exemption of $5,250 per person (0 if taxpayer can be claimed as dependent). Same 20% step-down phaseout above $261,000 Modified Federal AGI as the standard deduction."
per_exemption = "5250"
phaseout_start = "261000"
phaseout_step = "7450"
phaseout_max_excess = "29800"

[modifications]
source = "ri-dot.adv-2026-24.2026 pp.3-4; ri-dot.pub-2026-01.2026 pp.3-27; ri-dot.legislative-summary.2026 pp.2-3; ri-dot.sch-m.2025 pp.1-2; ri-dot.ss-ws.2025"
note = "TY2026 Schedule M line 1t allows up to $50,000 per eligible spouse (born <= 1960-01-01, Federal AGI < $110,500 single/mfs/hoh or < $138,100 mfj/qss; Form 1040 line 5b pensions/401(k)/403(b)/annuities only, excluding IRAs, reduced by military pension modification). Social Security modification (line 1s) requires Federal AGI < $110,500 / $138,100 and FRA (dob <= 1960-01-01)."
us_govt_interest_exempt = true
railroad_retirement_exempt = true
military_pension_exempt = true
full_retirement_age_born_on_or_before = "1960-01-01"
ss_and_pension_agi_limit = { single = "110500", mfs = "110500", hoh = "110500", mfj = "138100", qss = "138100" }
pension_annuity_max_per_person = "50000"
tuition_529_limit_single = "500"
tuition_529_limit_mfj = "1000"

[credits]
source = "ri-dot.ri1040es.2026 p.1; ri-dot.ri1040.2025 p.3 Schedules I & EIC; ri-dot.i1040.2025 pp.I-6..I-7"
child_care_rate = "25"
ri_eic_rate = "16"

[payment_thresholds]
source = "ri-dot.i1040.2025 p.I-3"
min_payment = "5"
min_refund = "5"
"#;

const CITE_RI1040: &str = "ri-dot.ri1040es.2026 pp.1-2; ri-dot.ri1040.2025 pp.1-5 baseline; ri-dot.i1040.2025 pp.I-1..I-12 baseline";
const CITE_TAX: &str = "ri-dot.adv-2026-24.2026 p.2; ri-dot.ri1040es.2026 p.1; ri-dot.withholding-booklet.2026 p.8; ri-dot.tax-tables.2025 pp.T-1..T-7 baseline";
const CITE_SCHM: &str = "ri-dot.adv-2026-24.2026 pp.3-4; ri-dot.pub-2026-01.2026 pp.3-27; ri-dot.legislative-summary.2026 pp.2-3; ri-dot.sch-m.2025 pp.1-2 baseline; ri-dot.ss-ws.2025; R.I.G.L. § 44-30-12";
const CITE_HEALTH: &str = "ri-dot.ri1040.2025 p.1 Line 12b baseline; ri-dot.ind-health.2025 baseline; ri-dot.ind-health-instr.2025 pp.IND-1..IND-8 baseline";
const CITE_CR: &str = "ri-dot.ri1040es.2026 p.1; ri-dot.ri1040.2025 p.3 Schedules I & EIC baseline; R.I.G.L. § 44-30-2.6(c)(2)(M)-(N)";
const CITE_SCOPE: &str = "ri-dot.legislative-summary.2026 pp.2-3; ri-dot.i1040nr.2025 baseline; ri-dot.ind-health.2025 baseline; ri-dot.ri1040.2025 pp.1-5 baseline";
const CITE_RI1040NR: &str = "ri-dot.ri1040nr.2025 pp.1-5 baseline; ri-dot.i1040nr.2025 pp.I-1..I-12 baseline; ri-dot.ri1040nr-sch2.2025; ri-dot.ri1040nr-sch3.2025";
const CITE_OSTC: &str = "ri-dot.ri1040.2025 p.3 Schedule II baseline; ri-dot.i1040.2025 p.I-6 baseline; ri-dot.ri1040nr-sch3.2025 p.2 baseline; ri-dot.i1040nr.2025 p.I-9 baseline; R.I. Gen. Laws § 44-30-18";

const RATIO_DECIMAL_PLACES: u32 = 4;

const TREASURY_INT_DEPS: &[&str] = &[
    "us.1099-int.*.box3",
    "us.1099-int.*.box12",
    "us.1099-int.*.is_interest_net_of_premium",
    "us.1099-int.*.is_amortization_elected",
    "us.1099-int.*.previously_reported_interest",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ri.residency").map(str::trim) {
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

fn effective_ri_wages(ctx: &EvalContext, res: Residency) -> Money {
    if !ctx.get("ri.ri1040nr.ri_wages").is_absent() {
        return ctx
            .get_money("ri.ri1040nr.ri_wages")
            .non_negative()
            .round_dollars();
    }
    match res {
        Residency::FullYear => Money::ZERO,
        Residency::Nonresident => sum_state_w2_wages(ctx, "RI").non_negative().round_dollars(),
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "RI").non_negative().round_dollars()
            } else {
                ctx.get_money("us.f1040.l1z").non_negative().round_dollars()
            }
        }
    }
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
            .get_str("ri.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("ri.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "FOR" | "XX" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "RI"
        );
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

fn emit_ostc_errors_if_blocked(ctx: &EvalContext, elig: &OstcEligibility) {
    if elig.residency == Residency::Nonresident {
        ctx.emit_error(
            "Rhode Island Form RI-1040NR credit for income taxes paid to another state (Schedule III Part 2) is available only to part-year residents for income taxed during their Rhode Island residency period, not full-year nonresidents",
            vec![
                "ri.other_state_credit_claimed".into(),
                "ri.residency".into(),
            ],
            Some(CITE_OSTC.into()),
        );
        return;
    }
    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
        let mut ids = vec!["ri.other_state_credit_claimed".into()];
        if elig.local_or_foreign_flag {
            ids.push("ri.ostc.is_local_or_foreign".into());
        }
        if elig.territory_or_foreign_code {
            ids.push("ri.ostc.other_state".into());
        }
        ctx.emit_error(
            "Rhode Island credit for income taxes paid to another state applies only to U.S. states and D.C. (R.I. Gen. Laws § 44-30-18); local, city, foreign, and territory taxes are ineligible",
            ids,
            Some(CITE_OSTC.into()),
        );
    }
    if elig.no_tax_jurisdiction {
        ctx.emit_error(
            format!(
                "Rhode Island does not allow a credit for {} because it does not qualify as another U.S. state imposing an individual income tax",
                elig.other_state
            ),
            vec![
                "ri.ostc.other_state".into(),
                "ri.other_state_credit_claimed".into(),
            ],
            Some(CITE_OSTC.into()),
        );
    }
}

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
pub struct PaymentThresholdsParams {
    pub source: String,
    pub min_payment: Money,
    pub min_refund: Money,
}

/// Verified TY2026 Rhode Island tax parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub modifications: ModificationsParams,
    pub credits: CreditsParams,
    pub payment_thresholds: PaymentThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid TY2026 RI params"))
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

fn is_claimed_dependent(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_bool(&format!("us.{person}.can_be_claimed_as_dependent"))
        || ctx.get_bool(&format!("us.{person}.can_be_claimed_dependent"))
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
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

/// Computes Form RI-1040 Line 8 using the TY2026 `$50`-bucket Tax Table (`< $100,000`)
/// and uniform 3-bracket Tax Rate Schedule (`>= $100,000`: `$3,076.88` / `$8,035.88`).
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
        eval_brackets(ti, brackets).round_dollars()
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
        ("l18", "Overpayment applied to 2027 estimated tax"),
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
        CITE_CR,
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
        CITE_CR,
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
        "!is_claimed_dependent(taxpayer)",
        CITE_RI1040,
        &[
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.can_be_claimed_dependent",
        ],
        |ctx| Value::Bool(!is_claimed_dependent(ctx, "taxpayer")),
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
            "us.taxpayer.can_be_claimed_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_dependent",
        ],
        |ctx| {
            Value::Bool(
                !is_claimed_dependent(ctx, "taxpayer")
                    && FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && !is_claimed_dependent(ctx, "spouse"),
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
            "us.taxpayer.can_be_claimed_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_dependent",
        ],
        |ctx| {
            if is_claimed_dependent(ctx, "taxpayer") {
                return Value::Text("0".to_string());
            }
            let spouse = i64::from(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && !is_claimed_dependent(ctx, "spouse"),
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

/// Rhode Island TY2026 [`StateModule`] (`Form RI-1040` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct RhodeIsland2026;

impl StateModule for RhodeIsland2026 {
    fn state_code(&self) -> &str {
        "ri"
    }

    fn display_name(&self) -> &str {
        "Rhode Island"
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
        Some("ri.ri1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ri.ri1040",
                "Form RI-1040 — Rhode Island Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ri.ri1040nr",
                "Form RI-1040NR — Rhode Island Nonresident / Part-Year Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ri.ri1040nr_sch2",
                "Form RI-1040NR Schedule II — Allocation and Modification for Nonresidents",
            ),
            StateFormMeta::new(
                "ri.ri1040nr_sch3",
                "Form RI-1040NR Schedule III — Allocation and Modification for Part-Year Residents & Part 2 OSTC",
            ),
            StateFormMeta::new("ri.schm", "Schedule M — Modifications to Federal AGI"),
            StateFormMeta::new("ri.sche", "Schedule E — Exemption Schedule"),
            StateFormMeta::new(
                "ri.schi",
                "Schedule I — Allowable Federal Credit for Child and Dependent Care Expenses",
            ),
            StateFormMeta::new(
                "ri.sch2",
                "Form RI-1040 Schedule II — Credit for Income Taxes Paid to Another State",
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending final 2026 Form RI-1040 / RI-1040NR release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let is_py_or_nr = matches!(
            graph.get_value("ri.residency").as_str().map(str::trim),
            Some("part_year_resident" | "nonresident")
        );
        let form_name = if is_py_or_nr {
            "Form RI-1040NR"
        } else {
            "Form RI-1040"
        };
        let balance_due = if is_py_or_nr {
            m("ri.ri1040nr.l18c") > Money::ZERO || m("ri.ri1040nr.l18a") > Money::ZERO
        } else {
            m("ri.ri1040.l15c") > Money::ZERO || m("ri.ri1040.l15a") > Money::ZERO
        };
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
            format!(
                "TY2026 paper {form_name} PDF export is disabled pending final 2026 Rhode Island Division of Taxation forms."
            ),
            format!(
                "Paper clip (do not staple) W-2 and 1099 forms showing Rhode Island withholding to page 1 of {form_name}."
            ),
            format!("Include Schedule W and Schedule E with {form_name}."),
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
        attachments.push(
            "Source: ri-dot.ri1040es.2026; ri-dot.i1040.2025 pp.I-1 to I-3 baseline; ri-dot.ri1040.2025 p.1 baseline; ri-dot.ri1040nr.2025 baseline."
                .to_string(),
        );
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
                "us.f1040.l11b (fallback us.f1040.l11a) rounded to whole dollars",
                CITE_RI1040,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| fed_agi(ctx).round_dollars(),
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
                "us.f1040.l6b when born <= 1960-01-01 and Federal AGI strictly < $110,500 ($138,100 MFJ/QSS), prorated if only one MFJ spouse qualifies",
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
                "Pension / 401(k) / annuity income modification",
                "Up to $50,000 per spouse (less military pension mod) born <= 1960-01-01 on non-IRA Form 1040 Line 5b pensions/annuities when Federal AGI < $110,500 ($138,100 MFJ/QSS)",
                CITE_SCHM,
                &[
                    "us.filing_status",
                    "ri.ri1040.l1",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.1099-r.*.**",
                    "ri.military_pension",
                    "ri.military_pension.spouse",
                ],
                |ctx| {
                    let mods = &Params::load().modifications;
                    let status = FilingStatus::from_ctx(ctx);
                    let fed_agi = ctx.get_money("ri.ri1040.l1");
                    let limit = *mods.ss_and_pension_agi_limit.get(status);
                    if fed_agi >= limit {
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
                        if ctx.get_bool(&format!("{base}.ira_sep_simple"))
                            || ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
                            || ctx.get_bool(&format!("{base}.is_roth"))
                        {
                            continue;
                        }
                        let code = ctx
                            .get_str(&format!("{base}.box7"))
                            .unwrap_or("")
                            .trim()
                            .to_ascii_uppercase();
                        if matches!(code.as_str(), "G" | "H")
                            || code.contains('J')
                            || code.contains('Q')
                            || code.contains('T')
                            || code.contains('B')
                        {
                            continue;
                        }
                        let amt = if let Some(b2a) = ctx.get(&format!("{base}.box2a")).as_money() {
                            b2a.non_negative()
                        } else {
                            ctx.get_money(&format!("{base}.box1")).non_negative()
                        };
                        if ctx.get_str(&format!("{base}.owner")) == Some("spouse") {
                            sp_pension += amt;
                        } else {
                            tp_pension += amt;
                        }
                    }

                    let tp_mil = ctx.get_money("ri.military_pension").non_negative();
                    let sp_mil = if status == FilingStatus::Mfj {
                        ctx.get_money("ri.military_pension.spouse").non_negative()
                    } else {
                        Money::ZERO
                    };
                    let tp_adj = (tp_pension - tp_mil).non_negative();
                    let mil_rem = (tp_mil - tp_pension).non_negative();
                    let sp_adj = (sp_pension - sp_mil - mil_rem).non_negative();

                    let cap = mods.pension_annuity_max_per_person;
                    let tp_cap = (cap - tp_mil).non_negative();
                    let sp_cap = (cap - sp_mil).non_negative();
                    let tp_excl = if tp_elig {
                        tp_adj.min(tp_cap)
                    } else {
                        Money::ZERO
                    };
                    let sp_excl = if sp_elig {
                        sp_adj.min(sp_cap)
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
                "ri.military_pension + ri.military_pension.spouse (if MFJ)",
                CITE_SCHM,
                &[
                    "us.filing_status",
                    "ri.military_pension",
                    "ri.military_pension.spouse",
                ],
                |ctx| {
                    let tp = ctx.get_money("ri.military_pension").non_negative();
                    let sp = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                        ctx.get_money("ri.military_pension.spouse").non_negative()
                    } else {
                        Money::ZERO
                    };
                    (tp + sp).round_dollars()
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
                "ri.schm.l2a_non_ri_muni (fallback ri.non_ri_muni_interest)",
                CITE_SCHM,
                &["ri.schm.l2a_non_ri_muni", "ri.non_ri_muni_interest"],
                |ctx| {
                    let v = if !ctx.get("ri.schm.l2a_non_ri_muni").is_absent() {
                        ctx.get_money("ri.schm.l2a_non_ri_muni")
                    } else {
                        ctx.get_money("ri.non_ri_muni_interest")
                    };
                    v.non_negative().round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.schm.l2k",
                "OBBBA IRC § 174A domestic R&E decoupling addback (Schedule HR1 Line 1b)",
                "$0 in Tier 1; non-zero ri.schm.l2_hr1_174a flagged Unsupported in ri.scope",
                CITE_SCHM,
                &["ri.schm.l2_hr1_174a"],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.schm.l2m",
                "Total modifications increasing Federal AGI",
                "ri.schm.l2a + ri.schm.l2k",
                CITE_SCHM,
                &["ri.schm.l2a", "ri.schm.l2k"],
                |ctx| ctx.get_money("ri.schm.l2a") + ctx.get_money("ri.schm.l2k"),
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

            // Phaseout factor for standard deduction and exemptions ($261,000 - $290,800)
            let sd_cite = p.standard_deduction.source.clone();
            node(
                g,
                "ri.ri1040.phaseout_factor",
                "Standard deduction and exemption phaseout factor",
                "1.00 <= $261,000; 20% step-down per $7,450 excess; 0.00 > $290,800",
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
                "Base ($11,200/$22,400/$16,800) * ri.ri1040.phaseout_factor",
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
                "0 if taxpayer claimable as dependent; else 1 + (1 if MFJ and spouse not dependent) + dependents",
                ex_cite.clone(),
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.taxpayer.can_be_claimed_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_dependent",
                    "us.dependents.total",
                    "us.dependents.count",
                ],
                |ctx| {
                    if is_claimed_dependent(ctx, "taxpayer") {
                        return 0;
                    }
                    let status = FilingStatus::from_ctx(ctx);
                    let spouse =
                        i64::from(status == FilingStatus::Mfj && !is_claimed_dependent(ctx, "spouse"));
                    1 + spouse + dependent_count(ctx)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l6",
                "Rhode Island exemption amount",
                "(ri.sche.l5 * $5,250) * ri.ri1040.phaseout_factor",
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
                "2026 RI Tax Table (< $100,000) or uniform Tax Rate Schedule (>= $100,000)",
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

            // Full-Year Resident Other-State Tax Credit (RI-1040 Schedule II -> Line 9b)
            money_node(
                g,
                "ri.sch2.l23",
                "Schedule II Line 23 RI tax after federal credit",
                "max(0, ri.ri1040.l8 - ri.ri1040.l9a)",
                CITE_OSTC,
                &["ri.ri1040.l8", "ri.ri1040.l9a"],
                |ctx| {
                    (ctx.get_money("ri.ri1040.l8") - ctx.get_money("ri.ri1040.l9a")).non_negative()
                },
            )?;

            money_node(
                g,
                "ri.sch2.l24",
                "Schedule II Line 24 income derived from other state",
                "FY eligible min(max(0, ri.ostc.qualifying_income), max(0, ri.ri1040.l3)); $0 otherwise",
                CITE_OSTC,
                &[
                    "ri.residency",
                    "ri.other_state_credit_claimed",
                    "ri.ostc.other_state",
                    "ri.ostc.is_local_or_foreign",
                    "ri.ostc.qualifying_income",
                    "ri.ri1040.l3",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::FullYear
                        || !ctx.get_bool("ri.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("ri.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("ri.ri1040.l3").non_negative())
                },
            )?;

            node(
                g,
                "ri.sch2.l26",
                "Schedule II Line 26 other-state income ratio (4 decimals)",
                "clamp_unit(round_4(ri.sch2.l24 / max(0, ri.ri1040.l3)))",
                CITE_OSTC,
                &["ri.sch2.l24", "ri.ri1040.l3"],
                |ctx| {
                    let ratio = compute_apportionment_ratio(
                        ctx.get_money("ri.sch2.l24"),
                        ctx.get_money("ri.ri1040.l3").non_negative(),
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    );
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "ri.sch2.l27",
                "Schedule II Line 27 tentative credit for taxes paid to other state",
                "round_dollars(ri.sch2.l23 * ri.sch2.l26)",
                CITE_OSTC,
                &["ri.sch2.l23", "ri.sch2.l26"],
                |ctx| {
                    let ratio = ctx.get_rate("ri.sch2.l26").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ri.sch2.l23"), ratio, true)
                },
            )?;

            money_node(
                g,
                "ri.sch2.l29",
                "Schedule II Line 29 maximum credit for taxes paid to other state",
                "FY eligible min(ri.sch2.l23, ri.sch2.l27, max(0, ri.ostc.tax_paid)); $0 otherwise",
                CITE_OSTC,
                &[
                    "ri.residency",
                    "ri.other_state_credit_claimed",
                    "ri.ostc.other_state",
                    "ri.ostc.is_local_or_foreign",
                    "ri.ostc.tax_paid",
                    "ri.sch2.l23",
                    "ri.sch2.l27",
                ],
                |ctx| {
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency != Residency::FullYear
                        || !ctx.get_bool("ri.other_state_credit_claimed")
                    {
                        return Money::ZERO;
                    }
                    if elig.is_blocked() {
                        emit_ostc_errors_if_blocked(ctx, &elig);
                        return Money::ZERO;
                    }
                    let tax_paid = ctx
                        .get_money("ri.ostc.tax_paid")
                        .non_negative()
                        .round_dollars();
                    ctx.get_money("ri.sch2.l23")
                        .min(ctx.get_money("ri.sch2.l27"))
                        .min(tax_paid)
                },
            )?;

            money_node(
                g,
                "ri.ri1040.l9b",
                "Credit for income taxes paid to other states",
                "ri.sch2.l29",
                CITE_OSTC,
                &["ri.sch2.l29"],
                |ctx| ctx.get_money("ri.sch2.l29"),
            )?;

            money_node(
                g,
                "ri.ri1040.l9d",
                "Total Rhode Island credits",
                "ri.ri1040.l9a + ri.ri1040.l9b + ri.ri1040.l9c",
                CITE_RI1040,
                &["ri.ri1040.l9a", "ri.ri1040.l9b", "ri.ri1040.l9c"],
                |ctx| {
                    ctx.get_money("ri.ri1040.l9a")
                        + ctx.get_money("ri.ri1040.l9b")
                        + ctx.get_money("ri.ri1040.l9c")
                },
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
                "ri.use_tax (fallback ri.use_tax_due)",
                CITE_RI1040,
                &["ri.use_tax", "ri.use_tax_due"],
                |ctx| {
                    let v = if !ctx.get("ri.use_tax").is_absent() {
                        ctx.get_money("ri.use_tax")
                    } else {
                        ctx.get_money("ri.use_tax_due")
                    };
                    v.non_negative().round_dollars()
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
                "2026 Rhode Island estimated and extension payments",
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

            // Form RI-1040NR (Nonresident via Schedule II & Part-Year Resident via Schedule III)
            for (nr_line, res_line, label) in [
                ("l1", "ri.ri1040.l1", "Form RI-1040NR Line 1 Federal AGI"),
                (
                    "l2",
                    "ri.ri1040.l2",
                    "Form RI-1040NR Line 2 net modifications to Federal AGI",
                ),
                (
                    "l3",
                    "ri.ri1040.l3",
                    "Form RI-1040NR Line 3 Modified Federal AGI",
                ),
                (
                    "l4",
                    "ri.ri1040.l4",
                    "Form RI-1040NR Line 4 Rhode Island standard deduction",
                ),
                (
                    "l5",
                    "ri.ri1040.l5",
                    "Form RI-1040NR Line 5 Modified AGI minus standard deduction",
                ),
                (
                    "l6",
                    "ri.ri1040.l6",
                    "Form RI-1040NR Line 6 Rhode Island exemption amount",
                ),
                (
                    "l7",
                    "ri.ri1040.l7",
                    "Form RI-1040NR Line 7 Rhode Island taxable income",
                ),
                (
                    "l8",
                    "ri.ri1040.l8",
                    "Form RI-1040NR Line 8 Rhode Island income tax",
                ),
            ] {
                let src = res_line.to_string();
                money_node(
                    g,
                    format!("ri.ri1040nr.{nr_line}"),
                    label,
                    res_line,
                    CITE_RI1040NR,
                    &[res_line],
                    move |ctx| ctx.get_money(&src),
                )?;
            }

            money_node(
                g,
                "ri.ri1040nr.l9",
                "Form RI-1040NR Line 9 RI percentage of allowable federal credit (Schedule I Line 25)",
                "min(ri.ri1040nr.l8, round_dollars(us.f2441.l11 * 25%))",
                CITE_RI1040NR,
                &["ri.ri1040nr.l8", "us.f2441.l11"],
                |ctx| {
                    let credit = ctx
                        .get_money("us.f2441.l11")
                        .non_negative()
                        .mul_rate_dollars(Params::load().credits.child_care_rate);
                    credit.min(ctx.get_money("ri.ri1040nr.l8"))
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l10",
                "Form RI-1040NR Line 10 RI tax after federal credit, before allocation",
                "max(0, ri.ri1040nr.l8 - ri.ri1040nr.l9)",
                CITE_RI1040NR,
                &["ri.ri1040nr.l8", "ri.ri1040nr.l9"],
                |ctx| {
                    (ctx.get_money("ri.ri1040nr.l8") - ctx.get_money("ri.ri1040nr.l9"))
                        .non_negative()
                },
            )?;

            let mut ri_source_deps = vec![
                "ri.residency",
                "ri.ri1040nr.ri_wages",
                "ri.ri1040nr.ri_other_income",
                "ri.ri1040nr.ri_modifications",
                "us.f1040.l1z",
            ];
            ri_source_deps.extend_from_slice(STATE_W2_WAGES_DEPS);

            money_node(
                g,
                "ri.ri1040nr.sch2.l12a",
                "Form RI-1040NR Schedule II Line 12 Col A Modified RI source income (Nonresident)",
                "NR: round_dollars(effective_ri_wages + ri_other_income + ri_modifications); $0 otherwise",
                CITE_RI1040NR,
                &ri_source_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if res != Residency::Nonresident {
                        return Money::ZERO;
                    }
                    let wages = effective_ri_wages(ctx, res);
                    let other = ctx.get_money("ri.ri1040nr.ri_other_income");
                    let mods = ctx.get_money("ri.ri1040nr.ri_modifications");
                    (wages + other + mods).round_dollars()
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l13",
                "Form RI-1040NR Schedule III Part 1 Line 13 Total RI income (Part-Year Resident)",
                "PY: round_dollars(effective_ri_wages + ri_other_income + ri_modifications); $0 otherwise",
                CITE_RI1040NR,
                &ri_source_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if res != Residency::PartYear {
                        return Money::ZERO;
                    }
                    let wages = effective_ri_wages(ctx, res);
                    let other = ctx.get_money("ri.ri1040nr.ri_other_income");
                    let mods = ctx.get_money("ri.ri1040nr.ri_modifications");
                    (wages + other + mods).round_dollars()
                },
            )?;

            node(
                g,
                "ri.ri1040nr.alloc_pct",
                "Form RI-1040NR RI allocation percentage (Schedule II Line 13 / Schedule III Line 14)",
                "FY: 1.0000; PY/NR: 0.0000 if ri_inc <= 0, 1.0000 if ri_inc >= ri.ri1040.l3, else round_4(ri_inc / ri.ri1040.l3)",
                CITE_RI1040NR,
                &[
                    "ri.residency",
                    "ri.ri1040nr.sch2.l12a",
                    "ri.ri1040nr.sch3.l13",
                    "ri.ri1040.l3",
                ],
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let ri_inc = match res {
                        Residency::Nonresident => ctx.get_money("ri.ri1040nr.sch2.l12a"),
                        Residency::PartYear => ctx.get_money("ri.ri1040nr.sch3.l13"),
                        Residency::FullYear => Money::ZERO,
                    };
                    let fed_mod = ctx.get_money("ri.ri1040.l3");
                    let ratio = if ri_inc <= Money::ZERO {
                        Rate::ZERO
                    } else if ri_inc >= fed_mod {
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio(
                            ri_inc,
                            fed_mod,
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        )
                    };
                    Value::Rate(ratio)
                },
            )?;

            node(
                g,
                "ri.ri1040nr.sch2.l13",
                "Form RI-1040NR Schedule II Line 13 nonresident allocation percentage",
                "NR: ri.ri1040nr.alloc_pct; 0.0000 otherwise",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040nr.alloc_pct"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        Value::Rate(ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO))
                    } else {
                        Value::Rate(Rate::ZERO)
                    }
                },
            )?;

            node(
                g,
                "ri.ri1040nr.sch3.l14",
                "Form RI-1040NR Schedule III Line 14 part-year allocation percentage",
                "PY: ri.ri1040nr.alloc_pct; 0.0000 otherwise",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040nr.alloc_pct"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::PartYear {
                        Value::Rate(ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO))
                    } else {
                        Value::Rate(Rate::ZERO)
                    }
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch2.l15",
                "Form RI-1040NR Schedule II Line 15 Nonresident RI Income Tax",
                "NR: round_dollars(ri.ri1040nr.l10 * ri.ri1040nr.alloc_pct); $0 otherwise",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040nr.l10", "ri.ri1040nr.alloc_pct"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::Nonresident {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ri.ri1040nr.l10"), ratio, true)
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l16",
                "Form RI-1040NR Schedule III Line 16 Part-Year RI Tax before OSTC",
                "PY: round_dollars(ri.ri1040nr.l10 * ri.ri1040nr.alloc_pct); $0 otherwise",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040nr.l10", "ri.ri1040nr.alloc_pct"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ri.ri1040nr.l10"), ratio, true)
                },
            )?;

            // Schedule III Part 2: Part-Year Resident OSTC
            money_node(
                g,
                "ri.ri1040nr.sch3.l18",
                "Schedule III Part 2 Line 18 income taxed by other state while RI resident",
                "PY eligible min(max(0, ri.ostc.qualifying_income), max(0, ri.ri1040nr.sch3.l13)); $0 otherwise",
                CITE_OSTC,
                &[
                    "ri.residency",
                    "ri.other_state_credit_claimed",
                    "ri.ostc.other_state",
                    "ri.ostc.is_local_or_foreign",
                    "ri.ostc.qualifying_income",
                    "ri.ri1040nr.sch3.l13",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear
                        || !ctx.get_bool("ri.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("ri.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(ctx.get_money("ri.ri1040nr.sch3.l13").non_negative())
                },
            )?;

            node(
                g,
                "ri.ri1040nr.sch3.l20",
                "Schedule III Part 2 Line 20 RI-portion share (4 decimals)",
                "clamp_unit(round_4(ri.ri1040nr.sch3.l18 / max(0, ri.ri1040nr.sch3.l13)))",
                CITE_OSTC,
                &["ri.ri1040nr.sch3.l18", "ri.ri1040nr.sch3.l13"],
                |ctx| {
                    let ratio = compute_apportionment_ratio(
                        ctx.get_money("ri.ri1040nr.sch3.l18"),
                        ctx.get_money("ri.ri1040nr.sch3.l13").non_negative(),
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    );
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l21",
                "Schedule III Part 2 Line 21 RI tax attributable to other-state income",
                "round_dollars(ri.ri1040nr.sch3.l16 * ri.ri1040nr.sch3.l20)",
                CITE_OSTC,
                &["ri.ri1040nr.sch3.l16", "ri.ri1040nr.sch3.l20"],
                |ctx| {
                    let ratio = ctx
                        .get_rate("ri.ri1040nr.sch3.l20")
                        .unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ri.ri1040nr.sch3.l16"), ratio, true)
                },
            )?;

            node(
                g,
                "ri.ri1040nr.sch3.l25",
                "Schedule III Part 2 Line 25 other-state return share (4 decimals)",
                "0.0000 if l18 <= 0; 1.0000 if effective_other_state_agi <= 0 or l18 >= effective_other_state_agi; else round_4(l18 / effective_other_state_agi)",
                CITE_OSTC,
                &["ri.ri1040nr.sch3.l18", "ri.ostc.other_state_agi"],
                |ctx| {
                    let l18 = ctx.get_money("ri.ri1040nr.sch3.l18");
                    if l18 <= Money::ZERO {
                        return Value::Rate(Rate::ZERO);
                    }
                    let effective_other_agi = if !ctx.get("ri.ostc.other_state_agi").is_absent() {
                        ctx.get_money("ri.ostc.other_state_agi").round_dollars()
                    } else {
                        l18
                    };
                    let ratio = if effective_other_agi <= Money::ZERO || l18 >= effective_other_agi
                    {
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio(
                            l18,
                            effective_other_agi,
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        )
                    };
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l26",
                "Schedule III Part 2 Line 26 pro-rated other-state tax paid",
                "round_dollars(max(0, ri.ostc.tax_paid) * ri.ri1040nr.sch3.l25)",
                CITE_OSTC,
                &["ri.ostc.tax_paid", "ri.ri1040nr.sch3.l25"],
                |ctx| {
                    let tax_paid = ctx
                        .get_money("ri.ostc.tax_paid")
                        .non_negative()
                        .round_dollars();
                    let ratio = ctx
                        .get_rate("ri.ri1040nr.sch3.l25")
                        .unwrap_or(Rate::ZERO);
                    prorate_by_ratio(tax_paid, ratio, true)
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l27",
                "Schedule III Part 2 Line 27 maximum OSTC",
                "PY eligible min(sch3.l16, sch3.l21, sch3.l26); $0 with Error if ineligible",
                CITE_OSTC,
                &[
                    "ri.residency",
                    "ri.other_state_credit_claimed",
                    "ri.ostc.other_state",
                    "ri.ostc.is_local_or_foreign",
                    "ri.ri1040nr.sch3.l16",
                    "ri.ri1040nr.sch3.l21",
                    "ri.ri1040nr.sch3.l26",
                ],
                |ctx| {
                    let elig = OstcEligibility::from_ctx(ctx);
                    if !elig.residency.is_py_or_nr()
                        || !ctx.get_bool("ri.other_state_credit_claimed")
                    {
                        return Money::ZERO;
                    }
                    if elig.is_blocked() {
                        emit_ostc_errors_if_blocked(ctx, &elig);
                        return Money::ZERO;
                    }
                    ctx.get_money("ri.ri1040nr.sch3.l16")
                        .min(ctx.get_money("ri.ri1040nr.sch3.l21"))
                        .min(ctx.get_money("ri.ri1040nr.sch3.l26"))
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.sch3.l28",
                "Schedule III Part 2 Line 28 Part-Year RI income tax after OSTC",
                "max(0, ri.ri1040nr.sch3.l16 - ri.ri1040nr.sch3.l27)",
                CITE_OSTC,
                &["ri.ri1040nr.sch3.l16", "ri.ri1040nr.sch3.l27"],
                |ctx| {
                    (ctx.get_money("ri.ri1040nr.sch3.l16")
                        - ctx.get_money("ri.ri1040nr.sch3.l27"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l11",
                "Form RI-1040NR Line 11 Rhode Island allocated income tax",
                "NR: ri.ri1040nr.sch2.l15; PY: ri.ri1040nr.sch3.l28; FY: $0",
                CITE_RI1040NR,
                &[
                    "ri.residency",
                    "ri.ri1040nr.sch2.l15",
                    "ri.ri1040nr.sch3.l28",
                ],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::Nonresident => ctx.get_money("ri.ri1040nr.sch2.l15"),
                    Residency::PartYear => ctx.get_money("ri.ri1040nr.sch3.l28"),
                    Residency::FullYear => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l12",
                "Form RI-1040NR Line 12 other RI credits (Schedule CR)",
                "$0 (Tier 2 scope)",
                CITE_RI1040NR,
                &[],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.ri1040nr.l13a",
                "Form RI-1040NR Line 13a RI tax after RI credits",
                "max(0, ri.ri1040nr.l11 - ri.ri1040nr.l12)",
                CITE_RI1040NR,
                &["ri.ri1040nr.l11", "ri.ri1040nr.l12"],
                |ctx| {
                    (ctx.get_money("ri.ri1040nr.l11") - ctx.get_money("ri.ri1040nr.l12"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l13b",
                "Form RI-1040NR Line 13b other Rhode Island tax / recapture",
                "$0 (Tier 2 scope)",
                CITE_RI1040NR,
                &[],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.ri1040nr.l14",
                "Form RI-1040NR Line 14 contributions / checkoffs",
                "$0 (Tier 2 scope)",
                CITE_RI1040NR,
                &[],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.ri1040nr.l15a",
                "Form RI-1040NR Line 15a Rhode Island use/sales tax due",
                "PY/NR: ri.ri1040.l12a; FY: $0",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040.l12a"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ri.ri1040.l12a")
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l15b",
                "Form RI-1040NR Line 15b Individual Mandate Penalty (Form IND-HEALTH)",
                "$0 (nonresidents exempt; part-year with full_year == false gated Unsupported in ri.scope)",
                CITE_HEALTH,
                &["ri.residency", "ri.health_coverage.full_year"],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "ri.ri1040nr.l16a",
                "Form RI-1040NR Line 16a total Rhode Island tax",
                "l13a + l13b + l14 + l15a + l15b",
                CITE_RI1040NR,
                &[
                    "ri.ri1040nr.l13a",
                    "ri.ri1040nr.l13b",
                    "ri.ri1040nr.l14",
                    "ri.ri1040nr.l15a",
                    "ri.ri1040nr.l15b",
                ],
                |ctx| {
                    ctx.get_money("ri.ri1040nr.l13a")
                        + ctx.get_money("ri.ri1040nr.l13b")
                        + ctx.get_money("ri.ri1040nr.l14")
                        + ctx.get_money("ri.ri1040nr.l15a")
                        + ctx.get_money("ri.ri1040nr.l15b")
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l16b",
                "Form RI-1040NR Line 16b total Rhode Island tax and contributions",
                "ri.ri1040nr.l16a",
                CITE_RI1040NR,
                &["ri.ri1040nr.l16a"],
                |ctx| ctx.get_money("ri.ri1040nr.l16a"),
            )?;

            // Form RI-1040NR Schedule EIC & Payments
            money_node(
                g,
                "ri.ri1040nr.scheic.l37",
                "Form RI-1040NR Schedule EIC Line 37 unallocated RI EIC (16%)",
                "16% * us.f1040.l27a (unless opted out)",
                CITE_RI1040NR,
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

            node(
                g,
                "ri.ri1040nr.scheic.l38",
                "Form RI-1040NR Schedule EIC Line 38 RI allocation percentage",
                "ri.ri1040nr.alloc_pct",
                CITE_RI1040NR,
                &["ri.ri1040nr.alloc_pct"],
                |ctx| Value::Rate(ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO)),
            )?;

            money_node(
                g,
                "ri.ri1040nr.scheic.l39",
                "Form RI-1040NR Schedule EIC Line 39 prorated RI EIC",
                "PY/NR: round_dollars(ri.ri1040nr.scheic.l37 * ri.ri1040nr.alloc_pct); FY: $0",
                CITE_RI1040NR,
                &[
                    "ri.residency",
                    "ri.ri1040nr.scheic.l37",
                    "ri.ri1040nr.alloc_pct",
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("ri.ri1040nr.alloc_pct").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("ri.ri1040nr.scheic.l37"), ratio, true)
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l17a",
                "Form RI-1040NR Line 17a RI income tax withheld",
                "PY/NR: ri.ri1040.l14a; FY: $0",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040.l14a"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ri.ri1040.l14a")
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l17b",
                "Form RI-1040NR Line 17b 2026 RI estimated and extension payments",
                "PY/NR: ri.ri1040.l14b; FY: $0",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040.l14b"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ri.ri1040.l14b")
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l17d",
                "Form RI-1040NR Line 17d prorated Rhode Island earned income credit",
                "ri.ri1040nr.scheic.l39",
                CITE_RI1040NR,
                &["ri.ri1040nr.scheic.l39"],
                |ctx| ctx.get_money("ri.ri1040nr.scheic.l39"),
            )?;

            money_node(
                g,
                "ri.ri1040nr.l17f",
                "Form RI-1040NR Line 17f total payments and credits",
                "ri.ri1040nr.l17a + ri.ri1040nr.l17b + ri.ri1040nr.l17d",
                CITE_RI1040NR,
                &["ri.ri1040nr.l17a", "ri.ri1040nr.l17b", "ri.ri1040nr.l17d"],
                |ctx| {
                    ctx.get_money("ri.ri1040nr.l17a")
                        + ctx.get_money("ri.ri1040nr.l17b")
                        + ctx.get_money("ri.ri1040nr.l17d")
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l17h",
                "Form RI-1040NR Line 17h net payments and credits",
                "ri.ri1040nr.l17f",
                CITE_RI1040NR,
                &["ri.ri1040nr.l17f"],
                |ctx| ctx.get_money("ri.ri1040nr.l17f"),
            )?;

            money_node(
                g,
                "ri.ri1040nr.l18a",
                "Form RI-1040NR Line 18a amount due",
                "max(0, ri.ri1040nr.l16b - ri.ri1040nr.l17h)",
                CITE_RI1040NR,
                &["ri.ri1040nr.l16b", "ri.ri1040nr.l17h"],
                |ctx| {
                    (ctx.get_money("ri.ri1040nr.l16b") - ctx.get_money("ri.ri1040nr.l17h"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l18c",
                "Form RI-1040NR Line 18c total amount due",
                "ri.ri1040nr.l18a",
                CITE_RI1040NR,
                &["ri.ri1040nr.l18a"],
                |ctx| ctx.get_money("ri.ri1040nr.l18a"),
            )?;

            money_node(
                g,
                "ri.ri1040nr.l19",
                "Form RI-1040NR Line 19 overpayment",
                "max(0, ri.ri1040nr.l17h - ri.ri1040nr.l16b)",
                CITE_RI1040NR,
                &["ri.ri1040nr.l17h", "ri.ri1040nr.l16b"],
                |ctx| {
                    (ctx.get_money("ri.ri1040nr.l17h") - ctx.get_money("ri.ri1040nr.l16b"))
                        .non_negative()
                },
            )?;

            money_node(
                g,
                "ri.ri1040nr.l20",
                "Form RI-1040NR Line 20 refund",
                "ri.ri1040nr.l19",
                CITE_RI1040NR,
                &["ri.ri1040nr.l19"],
                |ctx| ctx.get_money("ri.ri1040nr.l19"),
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
                "PY/NR: ri.ri1040nr.l16b; FY: ri.ri1040.l13b",
                CITE_RI1040NR,
                &["ri.residency", "ri.ri1040nr.l16b", "ri.ri1040.l13b"],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ri.ri1040nr.l16b")
                    } else {
                        ctx.get_money("ri.ri1040.l13b")
                    }
                },
            )?;

            money_node(
                g,
                "ri.summary.refund_or_owed",
                "Rhode Island refund (+) or amount due (-)",
                "PY/NR: ri.ri1040nr.l17h - ri.ri1040nr.l16b; FY: ri.ri1040.l14i - ri.ri1040.l13b",
                CITE_RI1040NR,
                &[
                    "ri.residency",
                    "ri.ri1040nr.l17h",
                    "ri.ri1040nr.l16b",
                    "ri.ri1040.l14i",
                    "ri.ri1040.l13b",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ri.ri1040nr.l17h") - ctx.get_money("ri.ri1040nr.l16b")
                    } else {
                        ctx.get_money("ri.ri1040.l14i") - ctx.get_money("ri.ri1040.l13b")
                    }
                },
            )?;

            register_ri_printed_fields(g)?;

            // Scope gate
            node(
                g,
                "ri.scope",
                "Rhode Island Tier 2 scope validation",
                "Validates residency values, mixed-residency joint returns, IND-HEALTH penalty (residents/part-year), IRC § 174A R&E decoupling, unsplit muni interest, and ri.unsupported.*",
                CITE_SCOPE,
                &[
                    "ri.residency",
                    "ri.nr.joint_mixed_residency",
                    "ri.health_coverage.full_year",
                    "ri.non_ri_muni_interest",
                    "ri.schm.l2a_non_ri_muni",
                    "ri.schm.l2_hr1_174a",
                    "us.f1040.l2a",
                    "ri.unsupported.*",
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ri.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Unrecognized Rhode Island residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["ri.residency".to_string()],
                            Some(CITE_RI1040NR.to_string()),
                        );
                    }

                    if ctx.get_bool("ri.nr.joint_mixed_residency") {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Rhode Island Form RI-1040NR joint return with one resident spouse and one nonresident spouse not electing full-year resident filing is outside Tier 2 scope",
                            vec!["ri.nr.joint_mixed_residency".to_string()],
                            Some(CITE_RI1040NR.to_string()),
                        );
                    }

                    if Residency::from_ctx(ctx) != Residency::Nonresident
                        && matches!(ctx.get("ri.health_coverage.full_year"), Value::Bool(false))
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Rhode Island Individual Mandate Shared Responsibility Penalty (Form IND-HEALTH) is outside Tier 2 scope for full-year and part-year residents",
                            vec!["ri.health_mandate_penalty".to_string()],
                            Some(CITE_HEALTH.to_string()),
                        );
                    }

                    if ctx.get_money("ri.schm.l2_hr1_174a") != Money::ZERO {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Rhode Island permanent decoupling from OBBBA IRC § 174A domestic R&E expensing (Schedule HR1 Line 1b / Schedule M Line 2k) is outside Tier 2 scope",
                            vec!["ri.schm.l2_hr1_174a".to_string()],
                            Some("ri-dot.legislative-summary.2026 pp.2-3; ri-dot.sch-m.2025 Line 2k baseline".to_string()),
                        );
                    }

                    if ctx.get_money("us.f1040.l2a") > Money::ZERO
                        && ctx.get("ri.non_ri_muni_interest").is_absent()
                        && ctx.get("ri.schm.l2a_non_ri_muni").is_absent()
                    {
                        in_scope = false;
                        ctx.emit_unsupported(
                            "Federal tax-exempt interest (Form 1040 line 2a) requires explicit ri.non_ri_muni_interest or ri.schm.l2a_non_ri_muni for Schedule M Line 2a",
                            vec!["ri.non_ri_muni_interest".to_string()],
                            Some(CITE_SCHM.to_string()),
                        );
                    }

                    for (key, val) in ctx.query("ri.unsupported.*") {
                        if is_active_unsupported(val) {
                            in_scope = false;
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Rhode Island Tier 2 scope"),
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
        register_tier1_resident_interview(registry, "ri", "Rhode Island", CITE_RI1040, false);
        register_tier2_ostc_interview(registry, "ri", "Rhode Island", CITE_OSTC);

        fn is_py_or_nr(g: &Graph) -> bool {
            matches!(
                g.get_value("ri.residency").as_str().map(str::trim),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_py_or_nr_mfj(g: &Graph) -> bool {
            is_py_or_nr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ri.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_py_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ri.residency").as_str().map(str::trim) == Some("part_year_resident")
                && is_ostc_claimed(g)
        }

        registry.register_question(
            QuestionDef::new(
                "ri.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "ri",
                "Filing jointly with one RI resident spouse and one nonresident spouse",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing Married Filing Jointly federally with one Rhode Island resident spouse and one nonresident spouse not electing joint full-year resident filing.")
            .with_condition(is_py_or_nr_mfj)
            .with_citation(CITE_RI1040NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ri.ri1040nr.ri_wages",
                QuestionKind::Money,
                "ri",
                "Rhode Island-sourced wages (Form RI-1040NR Schedule II Line 1 / Schedule III Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Rhode Island wages; defaults to RI W-2 Box 16 wages (or federal Line 1z for part-year residents when no W-2 state codes are present).")
            .with_condition(is_py_or_nr)
            .with_citation(CITE_RI1040NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ri.ri1040nr.ri_other_income",
                QuestionKind::Money,
                "ri",
                "Rhode Island-sourced non-wage income net of RI adjustments (Schedule II / III Lines 2-10)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed Rhode Island-sourced interest, dividends, capital gains, business/rental income, or resident-period non-wage income net of RI-allocated federal adjustments.")
            .with_condition(is_py_or_nr)
            .with_citation(CITE_RI1040NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ri.ri1040nr.ri_modifications",
                QuestionKind::Money,
                "ri",
                "Net Schedule M modifications attributable to Rhode Island income (Schedule II / III Line 11)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed net Schedule M modifications attributable to Rhode Island source or resident-period income.")
            .with_condition(is_py_or_nr)
            .with_citation(CITE_RI1040NR),
        );

        registry.register_question(
            QuestionDef::new(
                "ri.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ri",
                "Tax was paid to a foreign country, province, U.S. territory, or local city/county",
            )
            .with_topic("state_credits")
            .with_help("R.I. Gen. Laws § 44-30-18 allows credit only for income taxes paid to another U.S. state or D.C.; foreign, territory, and local taxes are ineligible.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        registry.register_question(
            QuestionDef::new(
                "ri.ostc.other_state_agi",
                QuestionKind::Money,
                "ri",
                "Total AGI from the other state's income tax return (Part-Year Schedule III Line 24)",
            )
            .with_topic("state_credits")
            .with_help("Part-year residents only: total adjusted gross income reported on the other state's return (defaults to qualifying income if omitted).")
            .with_condition(is_py_ostc_claimed)
            .with_citation(CITE_OSTC),
        );

        for (fact, kind, label, help, cite) in [
            (
                "ri.health_coverage.full_year",
                QuestionKind::Bool,
                "Full-year Minimum Essential Health Coverage (Form IND-HEALTH)",
                "Whether all members of your tax household had qualifying health coverage for all 12 months of 2026 (defaults to full-year coverage if blank).",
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
                "ri.military_pension.spouse",
                QuestionKind::Money,
                "Spouse military service pension included in Federal AGI",
                "100% exempt on Schedule M Line 1v on a joint return.",
                CITE_SCHM,
            ),
            (
                "ri.railroad_retirement",
                QuestionKind::Money,
                "Railroad Retirement benefits included in Federal AGI",
                "100% exempt on Schedule M Line 1d.",
                CITE_SCHM,
            ),
            (
                "ri.schm.l2_hr1_174a",
                QuestionKind::Money,
                "OBBBA IRC § 174A domestic R&E decoupling adjustment (Schedule HR1)",
                "Schedule HR1 Line 1b / Schedule M Line 2k adjustment for IRC § 174A domestic research and experimental expenditures effective 2026-01-01.",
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

/// Builds the Rhode Island TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(RhodeIsland2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn new_fed_ri_graph() -> (Graph, InterviewRegistry) {
        crate::cached_fed_state_graph("ri", module().as_ref())
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = new_fed_ri_graph();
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
        assert_eq!(p.regime.filing_due_date, "2027-04-15");
        assert_eq!(p.tax_brackets.single[1].over, Money::from_dollars(82_050));
        assert_eq!(p.tax_brackets.single[2].over, Money::from_dollars(186_450));
        assert_eq!(p.standard_deduction.single, Money::from_dollars(11_200));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(22_400));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(16_800));
        assert_eq!(p.standard_deduction.qss, Money::from_dollars(22_400));
        assert_eq!(
            p.standard_deduction.phaseout_start,
            Money::from_dollars(261_000)
        );
        assert_eq!(
            p.standard_deduction.phaseout_step,
            Money::from_dollars(7_450)
        );
        assert_eq!(
            p.standard_deduction.phaseout_max_excess,
            Money::from_dollars(29_800)
        );
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(5_250));
        assert_eq!(
            p.modifications.full_retirement_age_born_on_or_before,
            "1960-01-01"
        );
        assert_eq!(
            p.modifications.ss_and_pension_agi_limit.single,
            Money::from_dollars(110_500)
        );
        assert_eq!(
            p.modifications.ss_and_pension_agi_limit.mfj,
            Money::from_dollars(138_100)
        );
        assert_eq!(
            p.modifications.ss_and_pension_agi_limit.qss,
            Money::from_dollars(138_100)
        );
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
    fn tax_table_and_rate_schedule_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(49)),
            Money::ZERO
        );
        // Tax Table (< $100,000): midpoint $23,575 * 3.75% = $884.0625 -> $884
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(23_550)),
            Money::from_dollars(884)
        );
        // Tax Table at $82,050: midpoint $82,075 -> $3,076.88 + $25 * 4.75% = $3,078.07 -> $3,078
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(82_050)),
            Money::from_dollars(3_078)
        );
        // Tax Table at $99,950: midpoint $99,975 -> $3,076.88 + $17,925 * 4.75% = $3,928.32 -> $3,928
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(99_950)),
            Money::from_dollars(3_928)
        );
        // Rate Schedule (>= $100,000): $3,076.88 + $17,950 * 4.75% = $3,929.51 -> $3,930
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(100_000)),
            Money::from_dollars(3_930)
        );
        // Spec Worked Example 1: TI = $103,550 -> $4,098
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(103_550)),
            Money::from_dollars(4_098)
        );
        // Spec Worked Example 2: TI = $121,600 -> $4,956
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Mfj, Money::from_dollars(121_600)),
            Money::from_dollars(4_956)
        );
        // Bracket boundary $186,450 -> $8,035.88 -> $8,036
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Single, Money::from_dollars(186_450)),
            Money::from_dollars(8_036)
        );
        // Spec Worked Example 3: TI = $255,260 -> $8,035.88 + 68,810 * 5.99% = $12,157.60 -> $12,158
        assert_eq!(
            compute_ri_tax(p, FilingStatus::Mfj, Money::from_dollars(255_260)),
            Money::from_dollars(12_158)
        );
    }

    #[test]
    fn worked_examples_from_2026_spec() {
        let m = module();

        // Example 1: Single W-2 $120,000, $4,000 RI wh -> TI $103,550, tax $4,098, due $98
        let mut g1 = Graph::new();
        m.register_rules(&mut g1).unwrap();
        g1.recompute_all();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(120_000)));
        g1.set_value("us.w2.0.box15", Value::Text("RI".into()));
        g1.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_000)));
        assert_eq!(
            g1.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(11_200))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l5").as_money(),
            Some(Money::from_dollars(108_800))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(5_250))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l7").as_money(),
            Some(Money::from_dollars(103_550))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l8").as_money(),
            Some(Money::from_dollars(4_098))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l15a").as_money(),
            Some(Money::from_dollars(98))
        );
        assert_eq!(
            g1.get_value("ri.ri1040.l15c").as_money(),
            Some(Money::from_dollars(98))
        );

        // Example 2: MFJ + 2 Dependents + $1,000 Fed 2441 credit -> l9a $250, l10a $4,706, l17 $1,294
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(165_000)));
        g2.set_value("us.dependents.total", Value::Integer(2));
        g2.set_value("us.f2441.l11", Value::Money(Money::from_dollars(1_000)));
        g2.set_value("us.w2.0.box15", Value::Text("RI".into()));
        g2.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(6_000)));
        assert_eq!(
            g2.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(22_400))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(21_000))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l7").as_money(),
            Some(Money::from_dollars(121_600))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l8").as_money(),
            Some(Money::from_dollars(4_956))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l9a").as_money(),
            Some(Money::from_dollars(250))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l10a").as_money(),
            Some(Money::from_dollars(4_706))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l16").as_money(),
            Some(Money::from_dollars(1_294))
        );
        assert_eq!(
            g2.get_value("ri.ri1040.l17").as_money(),
            Some(Money::from_dollars(1_294))
        );

        // Example 3: High-Income Phaseout ($275,000 MFJ)
        let mut g3 = Graph::new();
        m.register_rules(&mut g3).unwrap();
        g3.recompute_all();
        g3.set_value("us.filing_status", Value::Enum("mfj".into()));
        g3.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(275_000)));
        g3.set_value("us.w2.0.box15", Value::Text("RI".into()));
        g3.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(12_000)));
        assert_eq!(
            g3.get_value("ri.ri1040.phaseout_factor").as_rate(),
            Some(Rate::new(3, 5))
        );
        assert_eq!(
            g3.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(13_440))
        );
        assert_eq!(
            g3.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(6_300))
        );
        assert_eq!(
            g3.get_value("ri.ri1040.l7").as_money(),
            Some(Money::from_dollars(255_260))
        );
        assert_eq!(
            g3.get_value("ri.ri1040.l8").as_money(),
            Some(Money::from_dollars(12_158))
        );
        assert_eq!(
            g3.get_value("ri.ri1040.l15c").as_money(),
            Some(Money::from_dollars(158))
        );

        // Example 4: Senior Single ($105,000 AGI < $110,500)
        let mut g4 = Graph::new();
        m.register_rules(&mut g4).unwrap();
        g4.recompute_all();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("us.taxpayer.dob", Value::Date(Date::new(1959, 6, 15)));
        g4.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(105_000)));
        g4.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(20_000)));
        g4.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g4.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(45_000)),
        );
        g4.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        assert_eq!(
            g4.get_value("ri.schm.l1s").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            g4.get_value("ri.schm.l1t").as_money(),
            Some(Money::from_dollars(45_000))
        );
        assert_eq!(
            g4.get_value("ri.ri1040.l3").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert_eq!(
            g4.get_value("ri.ri1040.l7").as_money(),
            Some(Money::from_dollars(23_550))
        );
        assert_eq!(
            g4.get_value("ri.ri1040.l8").as_money(),
            Some(Money::from_dollars(884))
        );
    }

    #[test]
    fn phaseout_thresholds_and_dependent_exemption_exclusion() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        // Exactly $261,000 -> 1.00 ($11,200 std ded, $5,250 exemption)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(261_000)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(11_200))
        );
        assert_eq!(
            g.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(5_250))
        );

        // $261,001 -> step 1 (0.80): $8,960 std ded, $4,200 exemption
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(261_001)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(8_960))
        );
        assert_eq!(
            g.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(4_200))
        );

        // $268,450 -> still step 1 (0.80)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(268_450)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(8_960))
        );

        // $268,451 -> step 2 (0.60)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(268_451)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(6_720))
        );

        // $290,800 -> step 4 (0.20): $2,240 std ded, $1,050 exemption
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(290_800)));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(2_240))
        );
        assert_eq!(
            g.get_value("ri.ri1040.l6").as_money(),
            Some(Money::from_dollars(1_050))
        );

        // $290,801 -> 0.00 ($0 std ded, $0 exemption)
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(290_801)));
        assert_eq!(g.get_value("ri.ri1040.l4").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ri.ri1040.l6").as_money(), Some(Money::ZERO));

        // Claimable dependent gets $0 exemption even below phaseout
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(20_000)));
        g.set_value("us.taxpayer.can_be_claimed_dependent", Value::Bool(true));
        assert_eq!(g.get_value("ri.sche.l5").as_integer(), Some(0));
        assert_eq!(g.get_value("ri.ri1040.l6").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ri.ri1040.l4").as_money(),
            Some(Money::from_dollars(11_200))
        );
    }

    #[test]
    fn ss_and_pension_fra_agi_cliff_and_mfj_single_fra_proration() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // MFJ where taxpayer reached FRA (1960-01-01 boundary!) and spouse did NOT (1960-01-02)
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 1, 1)));
        g.set_value("us.spouse.dob", Value::Date(Date::new(1960, 1, 2)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(138_099)));
        g.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(25_500)));
        g.set_value("us.ssa-1099.0.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.ssa-1099.0.box5",
            Value::Money(Money::from_dollars(20_000)),
        );
        g.set_value("us.ssa-1099.1.owner", Value::Text("spouse".into()));
        g.set_value(
            "us.ssa-1099.1.box5",
            Value::Money(Money::from_dollars(10_000)),
        );

        // Eligible SS share = 20,000 / 30,000 = 2/3 -> round_dollars(25,500 * 2/3) = $17,000
        assert_eq!(
            g.get_value("ri.schm.l1s").as_money(),
            Some(Money::from_dollars(17_000))
        );

        // Pension: taxpayer has $40k civilian + $20k military ($60k total 5b); spouse (non-FRA) has $30k;
        // plus IRA $15k (must be excluded).
        g.set_value(
            "ri.military_pension",
            Value::Money(Money::from_dollars(20_000)),
        );
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(60_000)),
        );
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value("us.1099-r.1.owner", Value::Text("spouse".into()));
        g.set_value(
            "us.1099-r.1.box2a",
            Value::Money(Money::from_dollars(30_000)),
        );
        g.set_value("us.1099-r.1.box7", Value::Text("7".into()));
        g.set_value("us.1099-r.2.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.1099-r.2.box2a",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value("us.1099-r.2.ira_sep_simple", Value::Bool(true));

        // Military pension l1v = $20,000; non-military tp_adj = $40,000, cap = $50,000 - $20,000 = $30,000 -> l1t = $30,000
        assert_eq!(
            g.get_value("ri.schm.l1v").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            g.get_value("ri.schm.l1t").as_money(),
            Some(Money::from_dollars(30_000))
        );

        // At AGI == $138,100 (cliff!), both SS and pension mods drop discontinuously to $0 while military stays $20,000
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(138_100)));
        assert_eq!(g.get_value("ri.schm.l1s").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ri.schm.l1t").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ri.schm.l1v").as_money(),
            Some(Money::from_dollars(20_000))
        );
    }

    #[test]
    fn scope_gates_guard_174a_health_mandate_mixed_residency_and_muni() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("ri.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ri.health_coverage.full_year", Value::Bool(false));
        g.set_value("ri.nr.joint_mixed_residency", Value::Bool(true));
        g.set_value(
            "ri.schm.l2_hr1_174a",
            Value::Money(Money::from_dollars(12_500)),
        );
        g.set_value("us.f1040.l2a", Value::Money(Money::from_dollars(500)));
        g.set_value("ri.unsupported.ri1040h", Value::Bool(true));
        g.set_value("ri.unsupported.ri1040mu", Value::Bool(true));

        let unsup_ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected in [
            "ri.nr.joint_mixed_residency",
            "ri.health_mandate_penalty",
            "ri.schm.l2_hr1_174a",
            "ri.non_ri_muni_interest",
            "ri.unsupported.ri1040h",
            "ri.unsupported.ri1040mu",
        ] {
            assert!(
                unsup_ids.iter().any(|id| id == expected),
                "missing unsupported diagnostic {expected} in {unsup_ids:?}"
            );
        }
        assert_eq!(g.get_value("ri.schm.l2k").as_money(), Some(Money::ZERO));

        // Nonresidents are exempt from IND-HEALTH
        let mut g_nr = Graph::new();
        m.register_rules(&mut g_nr).unwrap();
        g_nr.recompute_all();
        g_nr.set_value("ri.residency", Value::Enum("nonresident".into()));
        g_nr.set_value("ri.health_coverage.full_year", Value::Bool(false));
        assert!(
            !g_nr
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
        assert_eq!(
            g_nr.get_value("ri.ri1040nr.l15b").as_money(),
            Some(Money::ZERO)
        );

        // Unrecognized residency emits Unsupported
        g_nr.set_value("ri.residency", Value::Enum("invalid_residency".into()));
        assert!(g_nr.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ri.residency")
        }));
    }

    #[test]
    fn conformance_checks_against_t4a_fed_2026() {
        let m = module();
        let meta = m.metadata();
        assert_eq!(meta.code, "ri");
        assert_eq!(meta.tax_year, 2026);
        assert_eq!(meta.regime, StateTaxRegime::Progressive);
        assert_eq!(meta.primary_form, "ri.ri1040");
        assert_eq!(m.form_required("ri.ri1040", &Graph::new()), Some(false));

        let (mut g, _) = new_fed_ri_graph();
        g.rebuild_topo_order().expect("no cycles");
        for (id, def) in g.derived_defs() {
            if id.starts_with("ri.") {
                assert!(!def.label.trim().is_empty(), "empty label on {id}");
                assert!(!def.citations.is_empty(), "missing citations on {id}");
                assert!(
                    def.citations.iter().all(|c| !c.text.trim().is_empty()),
                    "empty citation on {id}"
                );
            }
        }

        let cfg = m.summary_config();
        let total_tax_line = cfg.total_tax_line.as_deref().unwrap();
        let refund_line = cfg.refund_or_owed_line.as_deref().unwrap();
        let agi_line = cfg.agi_line.as_deref().unwrap();

        // Zero-income baseline Single & MFJ
        for status in ["single", "mfj"] {
            let (mut gz, _) = new_fed_ri_graph();
            gz.set_value("us.filing_status", Value::Enum(status.into()));
            gz.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
            gz.set_value("us.eic.opt_out", Value::Bool(true));
            if status == "mfj" {
                gz.set_value("us.spouse.dob", Value::Date(Date::new(1986, 7, 20)));
            }
            gz.set_value("ri.residency", Value::Enum("full_year_resident".into()));
            let bad: Vec<_> = gz
                .get_diagnostics()
                .into_iter()
                .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
                .collect();
            assert!(bad.is_empty(), "({status}) zero income diags: {bad:?}");
            assert_eq!(gz.get_value(agi_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(total_tax_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(refund_line).as_money(), Some(Money::ZERO));
        }

        // Incremental vs cold recompute_all parity + withholding linearity & "ZZ" isolation
        let (mut g_inc, _) = new_fed_ri_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("us.taxpayer.dob", Value::Date(Date::new(1991, 6, 15)));
        g_inc.set_value("us.eic.opt_out", Value::Bool(true));
        g_inc.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        g_inc.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(120_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("RI".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(120_000)));
        g_inc.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_000)));
        let mut g_full = g_inc.clone();
        g_full.recompute_all();
        assert_eq!(g_inc.get_value(agi_line), g_full.get_value(agi_line));
        assert_eq!(
            g_inc.get_value(total_tax_line),
            g_full.get_value(total_tax_line)
        );
        assert_eq!(g_inc.get_value(refund_line), g_full.get_value(refund_line));

        let tax_before = g_inc.get_value(total_tax_line).as_money().unwrap();
        let refund_before = g_inc.get_value(refund_line).as_money().unwrap();
        g_inc.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.1.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.1.box15", Value::Text("RI".into()));
        g_inc.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(500)));
        assert_eq!(g_inc.get_value(total_tax_line).as_money(), Some(tax_before));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(500))
        );
        g_inc.set_value("us.w2.2.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.2.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.2.box15", Value::Text("ZZ".into()));
        g_inc.set_value("us.w2.2.box17", Value::Money(Money::from_dollars(999)));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(500))
        );

        // 20-point income monotonicity ($0..$1,200,000 — confirming no 2027 1% surtax above $1M)
        let pts = [
            0, 5_000, 10_000, 15_000, 20_000, 35_000, 50_000, 75_000, 100_000, 125_000, 150_000,
            200_000, 260_000, 275_000, 295_000, 400_000, 600_000, 800_000, 1_050_000, 1_200_000,
        ];
        for status in ["single", "mfj"] {
            let mut prev = Money::ZERO;
            for wages in pts {
                let (mut gm, _) = new_fed_ri_graph();
                gm.set_value("us.filing_status", Value::Enum(status.into()));
                gm.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
                gm.set_value("us.eic.opt_out", Value::Bool(true));
                if status == "mfj" {
                    gm.set_value("us.spouse.dob", Value::Date(Date::new(1986, 7, 20)));
                }
                gm.set_value("ri.residency", Value::Enum("full_year_resident".into()));
                if wages > 0 {
                    gm.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
                    gm.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(wages)));
                    gm.set_value("us.w2.0.box15", Value::Text("RI".into()));
                    gm.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(wages)));
                }
                let tax = gm.get_value(total_tax_line).as_money().unwrap();
                assert!(
                    tax >= prev,
                    "({status}) non-monotonic at {wages}: {tax} < {prev}"
                );
                prev = tax;
            }
        }

        let _ = Diagnostic::info("", vec![], None);
    }

    #[test]
    fn fixture_ri_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_mfj_dependents_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-mfj-dependents-eitc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_mfj_single_fra_ss_proration() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-mfj-single-fra-ss-proration.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_investor_treasury_muni() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-investor-treasury-muni.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_high_earner_phaseout() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-high-earner-phaseout.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ri_174a_and_mandate_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ri/ri-174a-and-mandate-boundary.toml"
        ));
        let unsup_ids: Vec<String> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids.clone())
            .collect();
        assert_eq!(
            unsup_ids,
            vec![
                "ri.health_mandate_penalty".to_string(),
                "ri.schm.l2_hr1_174a".to_string(),
            ],
            "unexpected unsupported diags: {diags:?}"
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for expected in [
            "ri.ri1040",
            "ri.ri1040nr",
            "ri.ri1040nr_sch2",
            "ri.ri1040nr_sch3",
            "ri.schm",
            "ri.sche",
            "ri.schi",
            "ri.sch2",
            "ri.scheic",
            "ri.schw",
        ] {
            assert!(
                form_ids.contains(&expected.to_string()),
                "missing form {expected}"
            );
            assert_eq!(m.form_required(expected, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ri.residency",
            "ri.nr.joint_mixed_residency",
            "ri.ri1040nr.ri_wages",
            "ri.ri1040nr.ri_other_income",
            "ri.ri1040nr.ri_modifications",
            "ri.other_state_credit_claimed",
            "ri.ostc.other_state",
            "ri.ostc.qualifying_income",
            "ri.ostc.tax_paid",
            "ri.ostc.is_local_or_foreign",
            "ri.ostc.other_state_agi",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ri.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ri"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ri.ri1040nr.ri_wages"));
        assert!(!fy_facts.contains(&"ri.ri1040nr.ri_other_income"));
        assert!(!fy_facts.contains(&"ri.ri1040nr.ri_modifications"));
        assert!(!fy_facts.contains(&"ri.nr.joint_mixed_residency"));
        assert!(!fy_facts.contains(&"ri.ostc.is_local_or_foreign"));
        assert!(!fy_facts.contains(&"ri.ostc.other_state_agi"));

        g.set_value("ri.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_page = reg.get_page(Some("ri"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ri.ri1040nr.ri_wages"));
        assert!(nr_facts.contains(&"ri.ri1040nr.ri_other_income"));
        assert!(nr_facts.contains(&"ri.ri1040nr.ri_modifications"));
        assert!(nr_facts.contains(&"ri.nr.joint_mixed_residency"));
        assert!(!nr_facts.contains(&"ri.ostc.other_state_agi"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "ri.ri1040nr.ri_wages"
                    | "ri.ri1040nr.ri_other_income"
                    | "ri.ri1040nr.ri_modifications"
                    | "ri.nr.joint_mixed_residency"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("ri.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ri.other_state_credit_claimed", Value::Bool(true));
        let py_ostc_page = reg.get_page(Some("ri"), &g).unwrap();
        let py_ostc_facts: Vec<&str> = py_ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(py_ostc_facts.contains(&"ri.ostc.is_local_or_foreign"));
        assert!(py_ostc_facts.contains(&"ri.ostc.other_state_agi"));
        for q in py_ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ri.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_and_exact_4dec_rates() {
        let m = module();

        // Worked Example 1: RI Nonresident (zero RI source)
        let mut g1 = Graph::new();
        m.register_rules(&mut g1).unwrap();
        g1.recompute_all();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ri.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("MA".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("ri.ri1040.l7").as_money(), Some(d(83_550)));
        assert_eq!(g1.get_value("ri.ri1040.l8").as_money(), Some(d(3_149)));
        assert_eq!(
            g1.get_value("ri.ri1040nr.sch2.l12a").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g1.get_value("ri.ri1040nr.alloc_pct").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(
            g1.get_value("ri.ri1040nr.sch2.l13").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(
            g1.get_value("ri.ri1040nr.l11").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g1.get_value("ri.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Worked Example 2: RI Nonresident ($40k RI + $60k MA + Sch I $800 -> $200 subtracted before 0.4000 pct)
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ri.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g2.set_value("us.f2441.l11", Value::Money(d(800)));
        g2.set_value("us.w2.0.box15", Value::Text("RI".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(1_500)));
        g2.set_value("us.w2.1.box15", Value::Text("MA".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        assert_eq!(g2.get_value("ri.ri1040.l8").as_money(), Some(d(3_149)));
        assert_eq!(g2.get_value("ri.ri1040nr.l9").as_money(), Some(d(200)));
        assert_eq!(g2.get_value("ri.ri1040nr.l10").as_money(), Some(d(2_949)));
        assert_eq!(
            g2.get_value("ri.ri1040nr.alloc_pct").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g2.get_value("ri.ri1040nr.sch2.l13").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g2.get_value("ri.ri1040nr.sch2.l15").as_money(),
            Some(d(1_180))
        );
        assert_eq!(g2.get_value("ri.ri1040nr.l11").as_money(), Some(d(1_180)));
        assert_eq!(
            g2.get_value("ri.summary.total_tax").as_money(),
            Some(d(1_180))
        );
        assert_eq!(
            g2.get_value("ri.summary.refund_or_owed").as_money(),
            Some(d(320))
        );

        // Worked Example 3: RI Part-Year ($60k RI period, $20k taxed by MA)
        let mut g3 = Graph::new();
        m.register_rules(&mut g3).unwrap();
        g3.recompute_all();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ri.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g3.set_value("ri.ri1040nr.ri_wages", Value::Money(d(60_000)));
        g3.set_value("ri.other_state_credit_claimed", Value::Bool(true));
        g3.set_value("ri.ostc.other_state", Value::Text("MA".into()));
        g3.set_value("ri.ostc.qualifying_income", Value::Money(d(20_000)));
        g3.set_value("ri.ostc.tax_paid", Value::Money(d(1_000)));
        assert_eq!(
            g3.get_value("ri.ri1040nr.alloc_pct").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l14").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l16").as_money(),
            Some(d(1_889))
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l20").as_rate(),
            Some(Rate::decimal("0.3333").unwrap())
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l21").as_money(),
            Some(d(630))
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l25").as_rate(),
            Some(Rate::ONE)
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l27").as_money(),
            Some(d(630))
        );
        assert_eq!(g3.get_value("ri.ri1040nr.l11").as_money(), Some(d(1_259)));
        assert_eq!(
            g3.get_value("ri.summary.total_tax").as_money(),
            Some(d(1_259))
        );

        // Sch III Line 25 with explicit ri.ostc.other_state_agi = $40,000 -> 0.5000 -> $500 limit
        g3.set_value("ri.ostc.other_state_agi", Value::Money(d(40_000)));
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l25").as_rate(),
            Some(Rate::decimal("0.5000").unwrap())
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l26").as_money(),
            Some(d(500))
        );
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l27").as_money(),
            Some(d(500))
        );
        assert_eq!(g3.get_value("ri.ri1040nr.l11").as_money(), Some(d(1_389)));

        // Sch III Line 25 <= 0 denominator guard -> 1.0000
        g3.set_value("ri.ostc.other_state_agi", Value::Money(Money::ZERO));
        assert_eq!(
            g3.get_value("ri.ri1040nr.sch3.l25").as_rate(),
            Some(Rate::ONE)
        );

        // Worked Example 4: RI Full-Year Resident Schedule II OSTC (MA)
        let mut g4 = Graph::new();
        m.register_rules(&mut g4).unwrap();
        g4.recompute_all();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l11b", Value::Money(d(120_000)));
        g4.set_value("us.f2441.l11", Value::Money(d(1_000)));
        g4.set_value("ri.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ri.ostc.other_state", Value::Text("MA".into()));
        g4.set_value("ri.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ri.ostc.tax_paid", Value::Money(d(2_000)));
        assert_eq!(g4.get_value("ri.ri1040.l7").as_money(), Some(d(103_550)));
        assert_eq!(g4.get_value("ri.ri1040.l8").as_money(), Some(d(4_098)));
        assert_eq!(g4.get_value("ri.ri1040.l9a").as_money(), Some(d(250)));
        assert_eq!(g4.get_value("ri.sch2.l23").as_money(), Some(d(3_848)));
        assert_eq!(
            g4.get_value("ri.sch2.l26").as_rate(),
            Some(Rate::decimal("0.3333").unwrap())
        );
        assert_eq!(g4.get_value("ri.sch2.l27").as_money(), Some(d(1_283)));
        assert_eq!(g4.get_value("ri.ri1040.l9b").as_money(), Some(d(1_283)));
        assert_eq!(g4.get_value("ri.ri1040.l10a").as_money(), Some(d(2_565)));
        assert_eq!(
            g4.get_value("ri.summary.total_tax").as_money(),
            Some(d(2_565))
        );

        // Edge case: fed_mod <= 0 < ri_inc -> alloc_pct = 1.0000; prorated 16% EIC
        let mut g5 = Graph::new();
        m.register_rules(&mut g5).unwrap();
        g5.recompute_all();
        g5.set_value("ri.residency", Value::Enum("nonresident".into()));
        g5.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        g5.set_value("ri.ri1040nr.ri_wages", Value::Money(d(10_000)));
        assert_eq!(
            g5.get_value("ri.ri1040nr.alloc_pct").as_rate(),
            Some(Rate::ONE)
        );
        g5.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g5.set_value("us.f1040.l27a", Value::Money(d(5_000)));
        assert_eq!(
            g5.get_value("ri.ri1040nr.alloc_pct").as_rate(),
            Some(Rate::decimal("0.2500").unwrap())
        );
        assert_eq!(
            g5.get_value("ri.ri1040nr.scheic.l38").as_rate(),
            Some(Rate::decimal("0.2500").unwrap())
        );
        assert_eq!(
            g5.get_value("ri.ri1040nr.scheic.l37").as_money(),
            Some(d(800))
        );
        assert_eq!(
            g5.get_value("ri.ri1040nr.scheic.l39").as_money(),
            Some(d(200))
        );
        assert_eq!(g5.get_value("ri.ri1040nr.l17d").as_money(), Some(d(200)));
    }

    #[test]
    fn ostc_guards_and_error_diagnostics() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(120_000)));
        g.set_value("ri.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ri.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ri.ostc.tax_paid", Value::Money(d(2_000)));

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("ri.residency", Value::Enum("nonresident".into()));
        g.set_value("ri.ostc.other_state", Value::Text("MA".into()));
        assert_eq!(
            g.get_value("ri.ri1040nr.sch3.l27").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g.get_value("ri.sch2.l29").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "ri.residency")
        }));

        // Switch back to FY; local/foreign flag emits Error + $0
        g.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ri.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ri.ri1040.l9b").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ri.ostc.is_local_or_foreign")
        }));

        // Foreign, territory, RI-self, and all no-tax states emit Error + $0
        g.set_value("ri.ostc.is_local_or_foreign", Value::Bool(false));
        for bad in [
            "FOREIGN", "PR", "GU", "RI", "AK", "FL", "NV", "NH", "SD", "TN", "TX", "WA", "WY",
        ] {
            g.set_value("ri.ostc.other_state", Value::Text(bad.into()));
            assert_eq!(
                g.get_value("ri.ri1040.l9b").as_money(),
                Some(Money::ZERO),
                "expected $0 OSTC for {bad}"
            );
            assert!(
                g.get_diagnostics().iter().any(|diag| {
                    diag.severity == Severity::Error
                        && diag.ids.iter().any(|id| id == "ri.ostc.other_state")
                }),
                "missing Error diagnostic for {bad}"
            );
        }

        // Clearing other_state_credit_claimed removes Error diagnostics
        g.set_value("ri.other_state_credit_claimed", Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn tier2_pynr_ostc_invariants_and_incremental_parity() {
        fn assert_cold_parity(live: &Graph, label: &str) {
            let (mut cold, _) = crate::cached_fed_state_graph("ri", module().as_ref());
            for (k, v) in live.values() {
                if !cold.derived_defs().contains_key(k) {
                    cold.set_input_deferred(k.clone(), v.clone());
                }
            }
            cold.recompute_all();
            let further = cold.recompute_all();
            assert!(
                further.is_empty(),
                "{label}: cold recompute not idempotent: {further:?}"
            );
            assert_eq!(
                live.values(),
                cold.values(),
                "{label}: incremental graph diverged from cold recompute_all"
            );
        }

        // 1. Zero-source nonresident ($100k TX W-2) -> $0 RI tax, zero blockers
        let (mut nr_zero, _) = new_fed_ri_graph();
        nr_zero.set_value("us.filing_status", Value::Enum("single".into()));
        nr_zero.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
        nr_zero.set_value("us.eic.opt_out", Value::Bool(true));
        nr_zero.set_value("ri.residency", Value::Enum("nonresident".into()));
        nr_zero.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        nr_zero.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        nr_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        nr_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert!(
            !nr_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
        assert_eq!(
            nr_zero.get_value("ri.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // 2-4. Incremental toggles: FY -> NR -> PY -> FY + OSTC NY -> OSTC cleared
        let (mut live, _) = new_fed_ri_graph();
        live.recompute_all();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
        live.set_value("us.eic.opt_out", Value::Bool(true));
        live.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("RI".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));
        assert_cold_parity(&live, "full_year baseline 100k");
        let resident_tax = live.get_value("ri.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        live.set_value("ri.residency", Value::Enum("nonresident".into()));
        assert_cold_parity(&live, "full-source nonresident 100k");
        let nr_full_tax = live.get_value("ri.summary.total_tax").as_money().unwrap();
        assert!(nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax);

        live.set_value("ri.residency", Value::Enum("part_year_resident".into()));
        assert_cold_parity(&live, "part-year transition");

        live.set_value("ri.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ri.other_state_credit_claimed", Value::Bool(true));
        live.set_value("ri.ostc.other_state", Value::Text("NY".into()));
        live.set_value("ri.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("ri.ostc.tax_paid", Value::Money(d(3_000)));
        assert_cold_parity(&live, "resident ostc NY");
        let net_with_ostc = live.get_value("ri.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        live.set_value("ri.other_state_credit_claimed", Value::Bool(false));
        assert_cold_parity(&live, "ostc cleared");
        assert_eq!(
            live.get_value("ri.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn phase2_fixtures_pass() {
        for src in [
            include_str!("../../../fixtures/states/2026/ri/ri-resident-ostc-ma.toml"),
            include_str!("../../../fixtures/states/2026/ri/ri-part-year-ostc-ma.toml"),
            include_str!(
                "../../../fixtures/states/2026/ri/ri-nonresident-sch2-childcare-health.toml"
            ),
            include_str!("../../../fixtures/states/2026/ri/ri-nonresident-prorated-eic.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                diags.is_empty(),
                "unexpected diagnostics in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);

            if scenario.meta.id == "ri-nonresident-prorated-eic" {
                let half = Rate::decimal("0.5000").unwrap();
                assert_eq!(
                    graph.get_value("ri.ri1040nr.alloc_pct").as_rate(),
                    Some(half)
                );
                assert_eq!(
                    graph.get_value("ri.ri1040nr.sch3.l14").as_rate(),
                    Some(half)
                );
                assert_eq!(
                    graph.get_value("ri.ri1040nr.scheic.l38").as_rate(),
                    Some(half)
                );
                let full_eic = graph
                    .get_value("ri.ri1040nr.scheic.l37")
                    .as_money()
                    .unwrap();
                let prorated = graph
                    .get_value("ri.ri1040nr.scheic.l39")
                    .as_money()
                    .unwrap();
                assert!(full_eic > Money::ZERO);
                assert_eq!(prorated, prorate_by_ratio(full_eic, half, true));
                assert_eq!(
                    graph.get_value("ri.ri1040nr.l17d").as_money(),
                    Some(prorated)
                );
            }
        }
    }
}
