//! Indiana tax year 2026 module (`in` — Form IT-40, Form IT-40PNR, and Schedules 1–6 / A, D, G).
//!
//! Implements Tier 1 full-year resident and Tier 2 part-year/nonresident (`Form IT-40PNR`)
//! Indiana individual income tax (`2.95%` flat rate on `in.it40.l7`, `in-dor.dn01.2026`,
//! `in-dor.es40.2026`, `in-dor.ib128.2026`) per `research/specs/2026/in/resident.md`,
//! `research/specs/2026/in/phase2.md`, and `crates/t4a-states-2026/params/in.toml`:
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a`)
//! - Schedule 1 add-backs (`in.sch1.l3` OOS muni interest)
//! - Schedule 2 deductions (`in.sch2.l1` renter's `<= $3,000` / `$1,500` MFS;
//!   `in.sch2.l2` homeowner property tax `<= $2,500` / `$1,250` MFS; state tax refund;
//!   U.S. govt interest; taxable Social Security; Railroad Retirement)
//! - Schedule 3 exemptions (`$1,000`/`$2,000` personal, `$1,000` dependent, `$1,500`/`$3,000`
//!   additional child, `$1,000` age 65+ `dob <= 1961-12-31` / blind, `$500` low-income 65+,
//!   `$3,000` adopted child)
//! - Form IT-40PNR Schedule A (`Box 21D` 3-decimal `ROUND_HALF_UP` proration capped at `1.000`),
//!   `KY/MI/OH/PA/WI` nonresident wage reciprocity, and Schedule D Line 9 prorated exemptions
//! - Schedule 6 Line 5 / IT-40PNR Schedule G Line 5 Other-State Tax Credit (`2.95%` Group A flat
//!   cap, Group B reciprocal wage block, Group C `AZ/OR/DC` resident block + nonresident reverse
//!   credit, `WA` capital-gains-only rule, and local-tax guard)
//! - Mandatory `Unsupported` boundary guards for Schedule CT-40 / CT-40PNR County Income Tax
//!   (`in.county_tax`), TY2026-only `IC 6-3-2-31..33` Schedule 1-A deductions
//!   (`in.sch1a_deductions_2026`), unrecognized `in.residency`, and `in.unsupported.*`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_rate_ostc, eval_flat_tax, is_in_reverse_credit_state, is_wage_reciprocal,
    prorate_by_ratio, register_tier1_resident_interview, register_tier2_ostc_interview,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
};

/// The Indiana TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/in.toml");

const IT40_CITE: &str =
    "in-dor.dn01.2026; in-dor.es40.2026; in-dor.it40.2025 & it40-booklet.2025 pp.5-8, 38 baseline";
const IT40PNR_CITE: &str = "in-dor.dn01.2026; in-dor.es40.2026; in-dor.it40pnr.2025; in-dor.it40pnr-scha.2025; in-dor.it40pnr-booklet.2025 pp.7-15, 21-34; in-dor.it40rnr.2025";
const SCH1_CITE: &str = "in-dor.it40-sch1.2025 baseline; in-dor.it40-booklet.2025 baseline";
const SCH2_CITE: &str =
    "in-dor.ib128.2026; in-dor.it40-sch2.2025 baseline; in-dor.it40-booklet.2025 pp.16-18 baseline";
const SCH3_CITE: &str = "in-dor.ib117.2025 pp.2-6; in-dor.it40-sch3.2025; in-dor.it40-sch-dep.2025; in-dor.it40-booklet.2025 pp.24-26 baseline";
const SCH5_CITE: &str = "in-dor.es40.2026; in-dor.it40.2025 Schedule 5 baseline; in-dor.it40-booklet.2025 pp.8, 29 baseline";
const SCH6_CITE: &str = "in-dor.dn01.2026; in-dor.it40-sch6.2025 Line 5; in-dor.it40-booklet.2025 pp.36-38; in-dor.it40pnr-booklet.2025 pp.44-45";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub starting_point: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub over: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal: Money,
    pub personal_mfj: Money,
    pub dependent: Money,
    pub dependent_gross_income_limit: Money,
    pub additional_dependent_child: Money,
    pub additional_dependent_child_first_time_total: Money,
    pub additional_adopted_child: Money,
    pub age_65_or_blind: Money,
    pub low_income_65_plus: Money,
    pub low_income_65_plus_agi_limit: Money,
    pub low_income_65_plus_agi_limit_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeductionsParams {
    pub source: String,
    pub renters_cap: Money,
    pub renters_cap_mfs: Money,
    pub property_tax_cap: Money,
    pub property_tax_cap_mfs: Money,
    pub private_school_per_child: Money,
    pub social_security_exempt: bool,
    pub rrb_exempt: bool,
    pub us_govt_interest_exempt: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountyTaxParams {
    pub source: String,
    pub tier1_supported: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub min_county_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub max_county_rate: Rate,
}

/// Verified TY2026 Indiana tax parameters from `params/in.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub exemptions: ExemptionsParams,
    pub deductions: DeductionsParams,
    pub county_tax: CountyTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/in.toml"))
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

fn filing_status<'a>(ctx: &'a EvalContext<'_>) -> &'a str {
    ctx.get_str("us.filing_status").unwrap_or("single")
}

fn is_age_65_by_year_end(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2026, 12, 31) >= 65)
}

fn cannot_claim_dependents(ctx: &EvalContext) -> bool {
    ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (filing_status(ctx) == "mfj" && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
}

fn person_residency_half_year(ctx: &EvalContext, prefix: &str) -> bool {
    if let Some(val) = ctx
        .get(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
        .as_bool()
    {
        return val;
    }
    if ctx.get_bool(&format!(
        "{prefix}residency_birth_death_exception_confirmed"
    )) {
        return true;
    }
    ctx.get_integer(&format!("{prefix}months_lived_with_taxpayer")) > 6
}

fn count_indiana_dependents(ctx: &EvalContext, gross_income_limit: Money) -> i64 {
    if cannot_claim_dependents(ctx) {
        return 0;
    }
    let is_mfj = filing_status(ctx) == "mfj";
    let mut count = 0i64;
    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |f: &str| ctx.get_str(&format!("{prefix}{f}"));
        let b = |f: &str| ctx.get_bool(&format!("{prefix}{f}"));
        let n = |f: &str| ctx.get_integer(&format!("{prefix}{f}"));
        let m = |f: &str| ctx.get_money(&format!("{prefix}{f}"));

        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
        );
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
        let age = dob.age_on(2026, 12, 31);
        let residency = person_residency_half_year(ctx, prefix);

        let child_rel = matches!(
            s("relationship"),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "stepson"
                    | "stepdaughter"
                    | "foster_child"
                    | "brother"
                    | "sister"
                    | "half_sibling"
                    | "step_sibling"
                    | "grandchild"
                    | "niece"
                    | "nephew"
            )
        );
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (is_mfj && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age_test = b("is_permanently_totally_disabled")
            || (younger && (age < 19 || (age < 24 && b("is_full_time_student"))));
        let qc = child_rel
            && age_test
            && residency
            && !b("provided_over_half_own_support")
            && citizen
            && joint;

        let related = matches!(
            s("relationship"),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "stepson"
                    | "stepdaughter"
                    | "foster_child"
                    | "brother"
                    | "sister"
                    | "half_sibling"
                    | "step_sibling"
                    | "grandchild"
                    | "niece"
                    | "nephew"
                    | "parent"
                    | "grandparent"
                    | "aunt"
                    | "uncle"
                    | "in_law"
            )
        );
        let qr = !qc
            && !b("is_qc_of_other_taxpayer")
            && (related
                || (n("months_lived_with_taxpayer") == 12 && b("household_relationship_is_legal")))
            && m("gross_income") < gross_income_limit
            && b("taxpayer_provided_over_half_support")
            && citizen
            && joint;

        if qc || qr {
            count += 1;
        }
    }
    count
}

fn compute_additional_child_exemption(
    ctx: &EvalContext,
    base_amt: Money,
    first_time_total: Money,
) -> Money {
    if cannot_claim_dependents(ctx) {
        return Money::ZERO;
    }
    let is_mfj = filing_status(ctx) == "mfj";
    let mut total = Money::ZERO;
    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |f: &str| ctx.get_str(&format!("{prefix}{f}"));
        let b = |f: &str| ctx.get_bool(&format!("{prefix}{f}"));
        let n = |f: &str| ctx.get_integer(&format!("{prefix}{f}"));

        let eligible_rel = matches!(
            s("relationship"),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "stepson"
                    | "stepdaughter"
                    | "foster_child"
                    | "guardianship"
            )
        );
        if !eligible_rel {
            continue;
        }
        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
        );
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
        let age = dob.age_on(2026, 12, 31);
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (is_mfj && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age_ok = younger && (age < 19 || (age < 24 && b("is_full_time_student")));
        let residency_ok = if s("relationship") == Some("foster_child") {
            n("months_lived_with_taxpayer") == 12
        } else {
            person_residency_half_year(ctx, prefix)
        };
        if !citizen || !joint || !age_ok || !residency_ok || b("provided_over_half_own_support") {
            continue;
        }

        let is_first_time = prefix
            .strip_prefix("us.person.")
            .and_then(|rest| rest.trim_end_matches('.').parse::<usize>().ok())
            .is_some_and(|idx| ctx.get_bool(&format!("in.dependents.{idx}.first_time_child")));

        total += if is_first_time {
            first_time_total
        } else {
            base_amt
        };
    }
    total
}

fn sum_indiana_county_withholding(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for (id, value) in ctx.query("us.w2.*.box19") {
        let Some(prefix) = id.strip_suffix(".box19") else {
            continue;
        };
        if ctx
            .get_str(&format!("{prefix}.box15"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("IN"))
        {
            total += value.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

fn is_active_unsupported_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InResidency {
    FullYearResident,
    PartYearResident,
    Nonresident,
}

impl InResidency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("in.residency") {
            Some("part_year_resident") => Self::PartYearResident,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYearResident,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYearResident | Self::Nonresident)
    }
}

fn in_source_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = sum_state_w2_wages(ctx, "IN");
    for (id, value) in ctx.query("us.w2.*.box1") {
        let Some(prefix) = id.strip_suffix(".box1") else {
            continue;
        };
        let is_in = ctx
            .get_str(&format!("{prefix}.box15"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("IN"));
        if is_in && ctx.get(&format!("{prefix}.box16")).is_absent() {
            total += value.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn in_pynr_deductions_resolved(ctx: &EvalContext, residency: InResidency) -> Money {
    if !ctx.get("in.it40pnr.in_deductions").is_absent() {
        return ctx
            .get_money("in.it40pnr.in_deductions")
            .non_negative()
            .round_dollars();
    }
    let col_b_income_ded = (ctx.get_money("in.sch2.l3")
        + ctx.get_money("in.sch2.l4")
        + ctx.get_money("in.sch2.l5")
        + ctx.get_money("in.sch2.l6"))
    .min(ctx.get_money("in.it40pnr.in_other_income").non_negative());
    let in_res_ded = if residency == InResidency::PartYearResident {
        ctx.get_money("in.sch2.l1") + ctx.get_money("in.sch2.l2")
    } else {
        Money::ZERO
    };
    (in_res_ded + col_b_income_ded).round_dollars()
}

const OSTC_GATE_DEPS: &[&str] = &[
    "in.other_state_credit_claimed",
    "in.residency",
    "in.nr.domicile_state",
    "in.ostc.other_state",
    "in.ostc.non_wage_income",
    "in.ostc.is_local_tax",
];

fn ostc_block_reason(ctx: &EvalContext) -> Option<(&'static str, Vec<String>)> {
    if !ctx.get_bool("in.other_state_credit_claimed") {
        return None;
    }

    if ctx.get_bool("in.ostc.is_local_tax") {
        return Some((
            "Indiana Schedule 6 / Schedule G credit for local or county taxes paid outside Indiana applies only against Indiana County Tax (in.county_tax), not state AGI tax.",
            vec!["in.sch6.l5".into(), "in.ostc.is_local_tax".into()],
        ));
    }

    let residency = InResidency::from_ctx(ctx);
    let other_state = ctx.get_str("in.ostc.other_state").unwrap_or("").trim();
    let other_upper = other_state.to_ascii_uppercase();
    let non_wage = ctx.get_bool("in.ostc.non_wage_income");

    if residency == InResidency::Nonresident {
        let domicile = ctx.get_str("in.nr.domicile_state").unwrap_or("").trim();
        if !is_in_reverse_credit_state(domicile) {
            return Some((
                "Indiana Schedule 6 / Schedule G Line 5 credit is available only to full-year or part-year residents and nonresidents domiciled in Group C reverse-credit states (AZ, DC, OR).",
                vec!["in.sch6.l5".into(), "in.residency".into()],
            ));
        }
        if !other_state.is_empty() && !other_state.eq_ignore_ascii_case(domicile) {
            return Some((
                "Nonresident Group C reverse credit on IT-40PNR Schedule G Line 5 applies only to taxes paid to the taxpayer's Group C domicile state (AZ, DC, or OR).",
                vec!["in.sch6.l5".into(), "in.ostc.other_state".into()],
            ));
        }
    } else {
        if !other_state.is_empty() && is_wage_reciprocal("in", other_state) && !non_wage {
            return Some((
                "Indiana has an interstate wage reciprocity agreement with KY, MI, OH, PA, and WI (Group B); Schedule 6 Line 5 is disallowed for wage income unless in.ostc.non_wage_income is true.",
                vec!["in.sch6.l5".into(), "in.ostc.other_state".into()],
            ));
        }
        if is_in_reverse_credit_state(other_state) && !(other_upper == "DC" && non_wage) {
            return Some((
                "Group C reverse-credit jurisdictions (AZ, OR, and DC Form D-40) must be claimed on the nonresident return rather than Indiana Schedule 6 Line 5 (DC Form D-30 UBFT requires in.ostc.non_wage_income = true).",
                vec!["in.sch6.l5".into(), "in.ostc.other_state".into()],
            ));
        }
    }

    if other_upper == "WA" && !non_wage {
        return Some((
            "Washington imposes no general personal income tax; Indiana Schedule 6 Line 5 applies only to Washington capital gains tax (in.ostc.non_wage_income = true).",
            vec!["in.sch6.l5".into(), "in.ostc.other_state".into()],
        ));
    }

    if matches!(
        other_upper.as_str(),
        "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WY"
    ) {
        return Some((
            "Group D jurisdictions (AK, FL, NV, NH, SD, TN, TX, WY) impose no qualifying state income tax for Indiana Schedule 6 Line 5.",
            vec!["in.sch6.l5".into(), "in.ostc.other_state".into()],
        ));
    }

    None
}

/// Indiana TY2026 [`StateModule`] (`Form IT-40` & `Form IT-40PNR`).
#[derive(Debug, Clone, Default)]
pub struct Indiana2026;

impl StateModule for Indiana2026 {
    fn state_code(&self) -> &str {
        "in"
    }

    fn display_name(&self) -> &str {
        "Indiana"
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
        StateTaxRegime::Flat
    }

    fn primary_form(&self) -> Option<&str> {
        Some("in.it40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "in.it40",
                "Form IT-40 — Indiana Full-Year Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "in.it40pnr",
                "Form IT-40PNR — Indiana Part-Year or Full-Year Nonresident Individual Income Tax Return (Schedules A, D & G)",
            ),
            StateFormMeta::new("in.sch1", "Schedule 1 — Add-Backs"),
            StateFormMeta::new("in.sch2", "Schedule 2 — Deductions"),
            StateFormMeta::new("in.sch3", "Schedule 3 — Exemptions"),
            StateFormMeta::new("in.sch5", "Schedule 5 — Credits"),
            StateFormMeta::new(
                "in.sch6",
                "Schedule 6 / Schedule G — Offset Credits (Credit for Taxes Paid to Other States)",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("in.summary.total_tax".to_string()),
            refund_or_owed_line: Some("in.summary.refund_or_owed".to_string()),
            agi_line: Some("in.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 IT-40 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("in.it40.l23")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Indiana Department of Revenue".into(),
                "P.O. Box 7224".into(),
                "Indianapolis, IN 46207-7224".into(),
            ]
        } else {
            vec![
                "Indiana Department of Revenue".into(),
                "P.O. Box 40".into(),
                "Indianapolis, IN 46206-0040".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form IT-40 PDF export is disabled pending 2026 IN DOR forms release."
                .into(),
            "Enclose all Forms W-2, 1099, and 1099-G showing Indiana state or county tax withheld."
                .into(),
            "Mailing addresses carried from in-dor.it40-booklet.2025 p.12 pending 2026 IT-40."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, make payable to Indiana Department of Revenue and enclose with your return.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        let rate = p.flat_tax.rate;
        let rate_cite = p.flat_tax.source.clone();
        let ex = p.exemptions.clone();
        let ded = p.deductions.clone();
        let county_cite = p.county_tax.source.clone();

        graph.register_batch(|g| {
            // Married Filing Separately checkbox on Form IT-40 header
            node(
                g,
                "in.it40.l0.mfs",
                "Married Filing Separately checkbox",
                "us.filing_status == \"mfs\"",
                IT40_CITE,
                &["us.filing_status"],
                |ctx| Value::Bool(filing_status(ctx) == "mfs"),
            )?;

            // Line 1: Federal Adjusted Gross Income
            money_node(
                g,
                "in.it40.l1",
                "Federal Adjusted Gross Income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                IT40_CITE,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| {
                    let agi = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    agi.round_dollars()
                },
            )?;

            // Schedule 1: Add-Backs
            money_node(
                g,
                "in.sch1.l3",
                "OOS municipal obligation interest add-back",
                "in.oos_muni_interest (default $0)",
                SCH1_CITE,
                &["in.oos_muni_interest"],
                |ctx| {
                    ctx.get_money("in.oos_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.sch1.l7",
                "Total Indiana Add-Backs",
                "in.sch1.l3",
                SCH1_CITE,
                &["in.sch1.l3"],
                |ctx| ctx.get_money("in.sch1.l3"),
            )?;

            money_node(
                g,
                "in.it40.l2",
                "Indiana Add-Backs",
                "in.sch1.l7",
                IT40_CITE,
                &["in.sch1.l7"],
                |ctx| ctx.get_money("in.sch1.l7"),
            )?;

            money_node(
                g,
                "in.it40.l3",
                "Total income after add-backs",
                "in.it40.l1 + in.it40.l2",
                IT40_CITE,
                &["in.it40.l1", "in.it40.l2"],
                |ctx| ctx.get_money("in.it40.l1") + ctx.get_money("in.it40.l2"),
            )?;

            // Schedule 2: Deductions
            let renters_cap = ded.renters_cap;
            let renters_cap_mfs = ded.renters_cap_mfs;
            money_node(
                g,
                "in.sch2.l1",
                "Renter's deduction",
                "min(in.rent_paid, $3,000; $1,500 if mfs)",
                SCH2_CITE,
                &["in.rent_paid", "us.filing_status"],
                move |ctx| {
                    let cap = if filing_status(ctx) == "mfs" {
                        renters_cap_mfs
                    } else {
                        renters_cap
                    };
                    ctx.get_money("in.rent_paid")
                        .non_negative()
                        .min(cap)
                        .round_dollars()
                },
            )?;

            let prop_cap = ded.property_tax_cap;
            let prop_cap_mfs = ded.property_tax_cap_mfs;
            money_node(
                g,
                "in.sch2.l2",
                "Homeowner's residential property tax deduction",
                "min(in.property_tax_paid, $2,500; $1,250 if mfs)",
                SCH2_CITE,
                &["in.property_tax_paid", "us.filing_status"],
                move |ctx| {
                    let cap = if filing_status(ctx) == "mfs" {
                        prop_cap_mfs
                    } else {
                        prop_cap
                    };
                    ctx.get_money("in.property_tax_paid")
                        .non_negative()
                        .min(cap)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.sch2.l3",
                "State tax refund reported on federal return",
                "us.sch1.l1",
                SCH2_CITE,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "in.sch2.l4",
                "Interest on U.S. government obligations",
                "sum(us.1099-int.*.box3) net of us.schb.l3",
                SCH2_CITE,
                &["us.1099-int.*.box3", "us.schb.l3"],
                |ctx| {
                    (ctx.sum_money("us.1099-int.*.box3") - ctx.get_money("us.schb.l3"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.sch2.l5",
                "Taxable Social Security benefits",
                "us.f1040.l6b",
                SCH2_CITE,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "in.sch2.l6",
                "Taxable railroad retirement benefits",
                "in.rrb_benefits",
                SCH2_CITE,
                &["in.rrb_benefits"],
                |ctx| {
                    ctx.get_money("in.rrb_benefits")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.sch2.l12",
                "Total Deductions",
                "in.sch2.l1 + l2 + l3 + l4 + l5 + l6",
                SCH2_CITE,
                &[
                    "in.sch2.l1",
                    "in.sch2.l2",
                    "in.sch2.l3",
                    "in.sch2.l4",
                    "in.sch2.l5",
                    "in.sch2.l6",
                ],
                |ctx| {
                    ctx.get_money("in.sch2.l1")
                        + ctx.get_money("in.sch2.l2")
                        + ctx.get_money("in.sch2.l3")
                        + ctx.get_money("in.sch2.l4")
                        + ctx.get_money("in.sch2.l5")
                        + ctx.get_money("in.sch2.l6")
                },
            )?;

            money_node(
                g,
                "in.it40.l4",
                "Indiana Deductions",
                "in.sch2.l12",
                IT40_CITE,
                &["in.sch2.l12"],
                |ctx| ctx.get_money("in.sch2.l12"),
            )?;

            money_node(
                g,
                "in.it40.l5",
                "Income after deductions",
                "in.it40.l3 - in.it40.l4",
                IT40_CITE,
                &["in.it40.l3", "in.it40.l4"],
                |ctx| ctx.get_money("in.it40.l3") - ctx.get_money("in.it40.l4"),
            )?;

            // Schedule 3: Exemptions
            let personal = ex.personal;
            let personal_mfj = ex.personal_mfj;
            money_node(
                g,
                "in.sch3.l1",
                "Personal exemption",
                "$2,000 if mfj, else $1,000",
                SCH3_CITE,
                &["us.filing_status"],
                move |ctx| {
                    if filing_status(ctx) == "mfj" {
                        personal_mfj
                    } else {
                        personal
                    }
                },
            )?;

            let dep_amt = ex.dependent;
            let dep_income_limit = ex.dependent_gross_income_limit;
            money_node(
                g,
                "in.sch3.l2",
                "Dependent exemptions",
                "$1,000 * qualifying dependents",
                SCH3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.person.*.**",
                ],
                move |ctx| {
                    let count = count_indiana_dependents(ctx, dep_income_limit);
                    Money::from_cents(count * dep_amt.cents())
                },
            )?;

            let add_child = ex.additional_dependent_child;
            let first_time_total = ex.additional_dependent_child_first_time_total;
            money_node(
                g,
                "in.sch3.l3",
                "Additional dependent child exemption",
                "$1,500 per qualifying child ($3,000 if first-time)",
                SCH3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.person.*.**",
                    "in.dependents.*.**",
                ],
                move |ctx| compute_additional_child_exemption(ctx, add_child, first_time_total),
            )?;

            let age_blind_amt = ex.age_65_or_blind;
            money_node(
                g,
                "in.sch3.l4",
                "Age 65 or older and/or blind",
                "$1,000 * count of age 65+ (dob <= 1961-12-31) and blind boxes",
                SCH3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                ],
                move |ctx| {
                    let is_mfj = filing_status(ctx) == "mfj";
                    let count = i64::from(is_age_65_by_year_end(ctx, "taxpayer"))
                        + i64::from(ctx.get_bool("us.taxpayer.is_blind"))
                        + if is_mfj {
                            i64::from(is_age_65_by_year_end(ctx, "spouse"))
                                + i64::from(ctx.get_bool("us.spouse.is_blind"))
                        } else {
                            0
                        };
                    Money::from_cents(count * age_blind_amt.cents())
                },
            )?;

            let low_65_amt = ex.low_income_65_plus;
            let agi_limit = ex.low_income_65_plus_agi_limit;
            let agi_limit_mfs = ex.low_income_65_plus_agi_limit_mfs;
            money_node(
                g,
                "in.sch3.l5",
                "Additional exemption for age 65+ (low income)",
                "$500 per 65+ spouse if IT-40 line 1 < $40,000 ($20,000 mfs)",
                SCH3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "in.it40.l1",
                ],
                move |ctx| {
                    let status = filing_status(ctx);
                    let limit = if status == "mfs" {
                        agi_limit_mfs
                    } else {
                        agi_limit
                    };
                    if ctx.get_money("in.it40.l1") >= limit {
                        return Money::ZERO;
                    }
                    let count = i64::from(is_age_65_by_year_end(ctx, "taxpayer"))
                        + if status == "mfj" {
                            i64::from(is_age_65_by_year_end(ctx, "spouse"))
                        } else {
                            0
                        };
                    Money::from_cents(count * low_65_amt.cents())
                },
            )?;

            let adopted_amt = ex.additional_adopted_child;
            money_node(
                g,
                "in.sch3.l6",
                "Adopted child exemption",
                "$3,000 * in.adopted_children_count",
                SCH3_CITE,
                &["in.adopted_children_count"],
                move |ctx| {
                    let count = ctx.get_integer("in.adopted_children_count").max(0);
                    Money::from_cents(count * adopted_amt.cents())
                },
            )?;

            money_node(
                g,
                "in.sch3.l7",
                "Total Exemptions",
                "in.sch3.l1 + l2 + l3 + l4 + l5 + l6",
                SCH3_CITE,
                &[
                    "in.sch3.l1",
                    "in.sch3.l2",
                    "in.sch3.l3",
                    "in.sch3.l4",
                    "in.sch3.l5",
                    "in.sch3.l6",
                ],
                |ctx| {
                    ctx.get_money("in.sch3.l1")
                        + ctx.get_money("in.sch3.l2")
                        + ctx.get_money("in.sch3.l3")
                        + ctx.get_money("in.sch3.l4")
                        + ctx.get_money("in.sch3.l5")
                        + ctx.get_money("in.sch3.l6")
                },
            )?;

            money_node(
                g,
                "in.it40.l6",
                "Indiana Exemptions",
                "in.sch3.l7",
                IT40_CITE,
                &["in.sch3.l7"],
                |ctx| ctx.get_money("in.sch3.l7"),
            )?;

            // Form IT-40PNR Schedule A & Schedule D (Part-Year / Nonresident)
            money_node(
                g,
                "in.it40pnr.scha.l21_a",
                "Federal total income (IT-40PNR Sch A Line 21A)",
                "us.f1040.l9 (fallback in.it40.l1 + us.f1040.l10) when part-year or nonresident",
                IT40PNR_CITE,
                &["in.residency", "us.f1040.l9", "in.it40.l1", "us.f1040.l10"],
                |ctx| {
                    if !InResidency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let total_inc = if !ctx.get("us.f1040.l9").is_absent() {
                        ctx.get_money("us.f1040.l9")
                    } else {
                        ctx.get_money("in.it40.l1") + ctx.get_money("us.f1040.l10").non_negative()
                    };
                    total_inc.round_dollars()
                },
            )?;

            let mut l21b_deps = vec![
                "in.residency",
                "in.nr.domicile_state",
                "in.it40pnr.in_wages",
                "in.it40pnr.in_other_income",
                "us.f1040.l1z",
                "us.w2.*.box1",
            ];
            l21b_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "in.it40pnr.scha.l21_b",
                "Indiana total income (IT-40PNR Sch A Line 21B)",
                "in.it40pnr.in_wages + in.it40pnr.in_other_income (NR defaults $0 if KY/MI/OH/PA/WI reciprocity, else IN W-2s; PY falls back to us.f1040.l1z if no W-2 state codes)",
                IT40PNR_CITE,
                &l21b_deps,
                |ctx| {
                    let residency = InResidency::from_ctx(ctx);
                    if !residency.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let wages = if !ctx.get("in.it40pnr.in_wages").is_absent() {
                        ctx.get_money("in.it40pnr.in_wages").non_negative()
                    } else if residency == InResidency::Nonresident {
                        if ctx
                            .get_str("in.nr.domicile_state")
                            .is_some_and(|st| is_wage_reciprocal("in", st))
                        {
                            Money::ZERO
                        } else {
                            in_source_w2_wages(ctx).non_negative()
                        }
                    } else if has_any_w2_state_code(ctx) {
                        in_source_w2_wages(ctx).non_negative()
                    } else {
                        ctx.get_money("us.f1040.l1z").non_negative()
                    };
                    let other_income = ctx.get_money("in.it40pnr.in_other_income");
                    (wages + other_income).round_dollars()
                },
            )?;

            node(
                g,
                "in.it40pnr.scha.l21d",
                "Proration percentage (IT-40PNR Sch A Box 21D)",
                "0.000 if 21B <= 0; 1.000 if 21A <= 0 && 21B > 0; else clamp_unit(round_3(21B / 21A))",
                IT40PNR_CITE,
                &[
                    "in.residency",
                    "in.it40pnr.scha.l21_a",
                    "in.it40pnr.scha.l21_b",
                ],
                |ctx| {
                    if !InResidency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l21b = ctx.get_money("in.it40pnr.scha.l21_b");
                    let l21a = ctx.get_money("in.it40pnr.scha.l21_a");
                    let ratio = if l21b <= Money::ZERO {
                        Rate::ZERO
                    } else if l21a <= Money::ZERO {
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio(
                            l21b,
                            l21a,
                            ApportionmentRatioConfig {
                                decimal_places: 3,
                                cap_at_one: true,
                            },
                        )
                    };
                    Value::Rate(ratio)
                },
            )?;

            money_node(
                g,
                "in.it40pnr.scha.l36_b",
                "Indiana Income (IT-40PNR Sch A Line 36B)",
                "in.it40pnr.scha.l21_b - in.it40pnr.in_fed_adjustments",
                IT40PNR_CITE,
                &[
                    "in.residency",
                    "in.it40pnr.scha.l21_b",
                    "in.it40pnr.in_fed_adjustments",
                ],
                |ctx| {
                    if !InResidency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    (ctx.get_money("in.it40pnr.scha.l21_b")
                        - ctx.get_money("in.it40pnr.in_fed_adjustments").non_negative())
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.it40pnr.l1",
                "Indiana Income (IT-40PNR Line 1)",
                "in.it40pnr.scha.l36_b",
                IT40PNR_CITE,
                &["in.it40pnr.scha.l36_b"],
                |ctx| ctx.get_money("in.it40pnr.scha.l36_b"),
            )?;

            money_node(
                g,
                "in.it40pnr.schd.l9",
                "Prorated Indiana Exemptions (IT-40PNR Sch D Line 9)",
                "round_dollars(in.sch3.l7 * in.it40pnr.scha.l21d)",
                IT40PNR_CITE,
                &["in.residency", "in.sch3.l7", "in.it40pnr.scha.l21d"],
                |ctx| {
                    if !InResidency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let ratio = ctx.get_rate("in.it40pnr.scha.l21d").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("in.sch3.l7"), ratio, true)
                },
            )?;

            money_node(
                g,
                "in.it40pnr.l6",
                "Prorated Indiana Exemptions (IT-40PNR Line 6)",
                "in.it40pnr.schd.l9",
                IT40PNR_CITE,
                &["in.it40pnr.schd.l9"],
                |ctx| ctx.get_money("in.it40pnr.schd.l9"),
            )?;

            money_node(
                g,
                "in.it40.l7",
                "Indiana Adjusted Gross Income",
                "Full-year: max(0, in.it40.l5 - in.it40.l6); PY/NR: max(0, in.it40pnr.l1 + in.it40.l2 - in_deductions_resolved - in.it40pnr.l6)",
                IT40PNR_CITE,
                &[
                    "in.residency",
                    "in.it40.l5",
                    "in.it40.l6",
                    "in.it40pnr.l1",
                    "in.it40.l2",
                    "in.it40pnr.in_deductions",
                    "in.it40pnr.in_other_income",
                    "in.sch2.l1",
                    "in.sch2.l2",
                    "in.sch2.l3",
                    "in.sch2.l4",
                    "in.sch2.l5",
                    "in.sch2.l6",
                    "in.it40pnr.l6",
                ],
                |ctx| {
                    let residency = InResidency::from_ctx(ctx);
                    if residency.is_py_or_nr() {
                        let deds = in_pynr_deductions_resolved(ctx, residency);
                        (ctx.get_money("in.it40pnr.l1") + ctx.get_money("in.it40.l2")
                            - deds
                            - ctx.get_money("in.it40pnr.l6"))
                        .non_negative()
                        .round_dollars()
                    } else {
                        (ctx.get_money("in.it40.l5") - ctx.get_money("in.it40.l6"))
                            .non_negative()
                            .round_dollars()
                    }
                },
            )?;

            // Line 8: State AGI Tax (2.95%)
            money_node(
                g,
                "in.it40.l8",
                "State adjusted gross income tax",
                "round_dollars(max(0, in.it40.l7) * 2.95%)",
                rate_cite.clone(),
                &["in.it40.l7"],
                move |ctx| eval_flat_tax(ctx.get_money("in.it40.l7"), rate).round_dollars(),
            )?;

            money_node(
                g,
                "in.it40.l9",
                "County tax (Schedule CT-40)",
                "$0 when Tier 1 in scope (county tax Unsupported)",
                county_cite.clone(),
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "in.it40.l10",
                "Other Indiana taxes (Schedule 4)",
                "$0 in Tier 1",
                IT40_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "in.it40.l11",
                "Indiana Taxes",
                "in.it40.l8 + in.it40.l9 + in.it40.l10",
                IT40_CITE,
                &["in.it40.l8", "in.it40.l9", "in.it40.l10"],
                |ctx| {
                    ctx.get_money("in.it40.l8")
                        + ctx.get_money("in.it40.l9")
                        + ctx.get_money("in.it40.l10")
                },
            )?;

            // Schedule 5: Credits / Payments
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "in.sch5.l1",
                "Indiana state tax withheld",
                "sum of W-2 box 17 and 1099/W-2G IN state withholding",
                SCH5_CITE,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "IN") + sum_state_1099_withholding(ctx, "IN"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.sch5.l4",
                "2026 estimated and extension payments",
                "in.estimated_payments",
                SCH5_CITE,
                &["in.estimated_payments"],
                |ctx| {
                    ctx.get_money("in.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "in.it40.l12",
                "Schedule 5 credits",
                "in.sch5.l1 + in.sch5.l4",
                IT40_CITE,
                &["in.sch5.l1", "in.sch5.l4"],
                |ctx| ctx.get_money("in.sch5.l1") + ctx.get_money("in.sch5.l4"),
            )?;

            // Schedule 6 Line 5 / IT-40PNR Schedule G Line 5: Credit for Taxes Paid to Other States
            let mut limit_a_deps = vec!["in.ostc.tax_paid"];
            limit_a_deps.extend_from_slice(OSTC_GATE_DEPS);
            money_node(
                g,
                "in.sch6.l5.limit_a",
                "Other state tax paid (Group A Line A)",
                "max(0, in.ostc.tax_paid) ($0 if unclaimed or ineligible)",
                SCH6_CITE,
                &limit_a_deps,
                |ctx| {
                    if !ctx.get_bool("in.other_state_credit_claimed")
                        || ostc_block_reason(ctx).is_some()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("in.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let mut limit_b_deps = vec!["in.ostc.qualifying_income", "in.it40.l7"];
            limit_b_deps.extend_from_slice(OSTC_GATE_DEPS);
            money_node(
                g,
                "in.sch6.l5.limit_b",
                "Indiana tax on double-taxed income (Group A Line B)",
                "round_dollars(min(in.ostc.qualifying_income, max(0, in.it40.l7)) * 2.95%)",
                SCH6_CITE,
                &limit_b_deps,
                move |ctx| {
                    if !ctx.get_bool("in.other_state_credit_claimed")
                        || ostc_block_reason(ctx).is_some()
                    {
                        return Money::ZERO;
                    }
                    let qual = ctx
                        .get_money("in.ostc.qualifying_income")
                        .non_negative()
                        .min(ctx.get_money("in.it40.l7").non_negative())
                        .round_dollars();
                    qual.mul_rate_dollars(rate).non_negative()
                },
            )?;

            money_node(
                g,
                "in.sch6.l5.limit_c",
                "Indiana State AGI Tax (Group A Line C)",
                "in.it40.l8",
                SCH6_CITE,
                &["in.it40.l8"],
                |ctx| ctx.get_money("in.it40.l8").non_negative(),
            )?;

            let mut sch6_deps = vec![
                "in.ostc.qualifying_income",
                "in.it40.l7",
                "in.sch6.l5.limit_a",
                "in.sch6.l5.limit_b",
                "in.sch6.l5.limit_c",
            ];
            sch6_deps.extend_from_slice(OSTC_GATE_DEPS);
            money_node(
                g,
                "in.sch6.l5",
                "Credit for taxes paid to other states (Schedule 6 / Schedule G Line 5)",
                "min(limit_a, limit_b, limit_c) for FY/PY residents and Group C (AZ/OR/DC) nonresidents; $0 with Error when blocked",
                SCH6_CITE,
                &sch6_deps,
                move |ctx| {
                    if !ctx.get_bool("in.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    if let Some((msg, ids)) = ostc_block_reason(ctx) {
                        ctx.emit_error(msg, ids, Some(SCH6_CITE.to_string()));
                        return Money::ZERO;
                    }
                    let qual = ctx
                        .get_money("in.ostc.qualifying_income")
                        .non_negative()
                        .min(ctx.get_money("in.it40.l7").non_negative())
                        .round_dollars();
                    let ostc = eval_flat_rate_ostc(
                        qual,
                        rate,
                        ctx.get_money("in.sch6.l5.limit_c"),
                        ctx.get_money("in.sch6.l5.limit_a"),
                        true,
                    );
                    ostc.credit
                },
            )?;

            money_node(
                g,
                "in.it40.l13",
                "Schedule 6 offset credits",
                "in.sch6.l5",
                SCH6_CITE,
                &["in.sch6.l5"],
                |ctx| ctx.get_money("in.sch6.l5"),
            )?;

            money_node(
                g,
                "in.it40.l14",
                "Indiana Credits",
                "in.it40.l12 + in.it40.l13",
                IT40_CITE,
                &["in.it40.l12", "in.it40.l13"],
                |ctx| ctx.get_money("in.it40.l12") + ctx.get_money("in.it40.l13"),
            )?;

            money_node(
                g,
                "in.it40.l15",
                "Total tax due before credits",
                "in.it40.l11",
                IT40_CITE,
                &["in.it40.l11"],
                |ctx| ctx.get_money("in.it40.l11"),
            )?;

            money_node(
                g,
                "in.it40.l16",
                "Overpayment",
                "max(0, in.it40.l14 - in.it40.l15)",
                IT40_CITE,
                &["in.it40.l14", "in.it40.l15"],
                |ctx| (ctx.get_money("in.it40.l14") - ctx.get_money("in.it40.l15")).non_negative(),
            )?;

            money_node(
                g,
                "in.it40.l21",
                "Your Refund",
                "in.it40.l16",
                IT40_CITE,
                &["in.it40.l16"],
                |ctx| ctx.get_money("in.it40.l16"),
            )?;

            money_node(
                g,
                "in.it40.l18",
                "Overpayment after Schedule IN-DONATE",
                "in.it40.l16",
                IT40_CITE,
                &["in.it40.l16"],
                |ctx| ctx.get_money("in.it40.l16"),
            )?;

            money_node(
                g,
                "in.it40.l23",
                "Amount Due",
                "max(0, in.it40.l15 - in.it40.l14)",
                IT40_CITE,
                &["in.it40.l14", "in.it40.l15"],
                |ctx| (ctx.get_money("in.it40.l15") - ctx.get_money("in.it40.l14")).non_negative(),
            )?;

            money_node(
                g,
                "in.it40.l26",
                "Amount You Owe",
                "in.it40.l23",
                IT40_CITE,
                &["in.it40.l23"],
                |ctx| ctx.get_money("in.it40.l23"),
            )?;

            // Summary contract
            money_node(
                g,
                "in.summary.agi",
                "Indiana Federal AGI summary",
                "in.it40.l1",
                IT40_CITE,
                &["in.it40.l1"],
                |ctx| ctx.get_money("in.it40.l1"),
            )?;

            money_node(
                g,
                "in.summary.taxable_income",
                "Indiana taxable AGI",
                "max(0, in.it40.l7)",
                IT40_CITE,
                &["in.it40.l7"],
                |ctx| ctx.get_money("in.it40.l7").non_negative(),
            )?;

            money_node(
                g,
                "in.summary.total_tax",
                "Indiana total tax",
                "max(0, in.it40.l11 - in.it40.l13)",
                IT40PNR_CITE,
                &["in.it40.l11", "in.it40.l13"],
                |ctx| (ctx.get_money("in.it40.l11") - ctx.get_money("in.it40.l13")).non_negative(),
            )?;

            money_node(
                g,
                "in.summary.refund_or_owed",
                "Indiana refund or amount owed",
                "in.it40.l14 - in.it40.l11",
                IT40_CITE,
                &["in.it40.l14", "in.it40.l11"],
                |ctx| ctx.get_money("in.it40.l14") - ctx.get_money("in.it40.l11"),
            )?;

            // Scope gate
            let county_cite_scope = county_cite;
            node(
                g,
                "in.scope",
                "Indiana Tier 2 scope validation",
                "Validates residency status, county tax boundary, TY2026-only IC 6-3-2-31..33 Schedule 1-A deductions, and unsupported flags",
                IT40PNR_CITE,
                &[
                    "in.residency",
                    "in.local_tax_applicable",
                    "in.county_tax_applicable",
                    "in.county_code",
                    "in.unsupported.*",
                    "us.sch1a.l13",
                    "us.sch1a.l21",
                    "us.sch1a.l30",
                    "us.w2.*.box15",
                    "us.w2.*.box19",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("in.residency")
                        && !res.is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Indiana residency status {res:?} is unrecognized"),
                            vec!["in.residency".to_string()],
                            Some(IT40PNR_CITE.to_string()),
                        );
                    }

                    let county_code_present = ctx
                        .get_str("in.county_code")
                        .is_some_and(|s| !s.trim().is_empty());
                    if ctx.get_bool("in.local_tax_applicable")
                        || ctx.get_bool("in.county_tax_applicable")
                        || county_code_present
                        || sum_indiana_county_withholding(ctx) > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Indiana Schedule CT-40 / CT-40PNR County Income Tax (92 counties) is outside Tier 2 scope",
                            vec!["in.county_tax".to_string()],
                            Some(county_cite_scope.clone()),
                        );
                    }

                    if ctx.get_money("us.sch1a.l13") > Money::ZERO
                        || ctx.get_money("us.sch1a.l21") > Money::ZERO
                        || ctx.get_money("us.sch1a.l30") > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Indiana TY2026-only Schedule 2 deductions (IC 6-3-2-31 tips, IC 6-3-2-32 overtime, IC 6-3-2-33 passenger vehicle loan interest; IB #128) are outside Tier 1/2 scope pending 2026 Schedule 2 line placement",
                            vec!["in.sch1a_deductions_2026".to_string()],
                            Some("in-dor.ib128.2026".to_string()),
                        );
                    }

                    for (key, val) in ctx.query("in.unsupported.*") {
                        if is_active_unsupported_value(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Indiana Tier 2 scope"),
                                vec![key.to_string()],
                                Some(IT40PNR_CITE.to_string()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "in", "Indiana", IT40_CITE, true);
        register_tier2_ostc_interview(registry, "in", "Indiana", SCH6_CITE);

        let is_nonresident =
            |g: &Graph| g.get_value("in.residency").as_str() == Some("nonresident");
        let is_pynr = |g: &Graph| {
            matches!(
                g.get_value("in.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        };
        let is_ostc_claimed =
            |g: &Graph| g.get_value("in.other_state_credit_claimed").as_bool() == Some(true);

        registry.register_question(
            QuestionDef::new(
                "in.nr.domicile_state",
                QuestionKind::Text,
                "in",
                "Nonresident domicile state (two-letter USPS code)",
            )
            .with_help("Residents of KY, MI, OH, PA, and WI are exempt from Indiana state tax on W-2 wages under interstate wage reciprocity agreements; AZ, DC, and OR nonresidents may claim Group C reverse credit on IT-40PNR Schedule G Line 5.")
            .with_condition(is_nonresident)
            .with_citation(IT40PNR_CITE),
        );

        for (fact, kind, label, cite) in [
            (
                "in.it40pnr.in_wages",
                QuestionKind::Money,
                "Indiana-source or Indiana-period W-2 wages override (IT-40PNR Sch A Line 1 Col B)",
                IT40PNR_CITE,
            ),
            (
                "in.it40pnr.in_other_income",
                QuestionKind::Money,
                "Indiana-allocated non-wage income before adjustments (IT-40PNR Sch A Lines 3–20 Col B)",
                IT40PNR_CITE,
            ),
            (
                "in.it40pnr.in_fed_adjustments",
                QuestionKind::Money,
                "Indiana-allocated federal adjustments (IT-40PNR Sch A Line 35 Col B)",
                IT40PNR_CITE,
            ),
            (
                "in.it40pnr.in_deductions",
                QuestionKind::Money,
                "Indiana Schedule C deductions override (IT-40PNR Line 4)",
                IT40PNR_CITE,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "in", label)
                    .with_condition(is_pynr)
                    .with_citation(cite),
            );
        }

        registry.register_question(
            QuestionDef::new(
                "in.ostc.non_wage_income",
                QuestionKind::Bool,
                "in",
                "Other-state income is eligible non-wage / DC D-30 UBFT / WA capital-gain income",
            )
            .with_help("Required to claim Indiana Schedule 6 Line 5 for non-wage income in KY/MI/OH/PA/WI, DC Form D-30 UBFT, or Washington capital gains tax.")
            .with_condition(is_ostc_claimed)
            .with_citation(SCH6_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "in.ostc.is_local_tax",
                QuestionKind::Bool,
                "in",
                "Tax was paid to a city or county outside Indiana (not state income tax)",
            )
            .with_help("Local taxes paid outside Indiana apply only against Indiana county tax (Schedule 6 Line 1), not state AGI tax.")
            .with_condition(is_ostc_claimed)
            .with_citation(SCH6_CITE),
        );

        for (fact, kind, label, cite) in [
            (
                "in.rent_paid",
                QuestionKind::Money,
                "Indiana principal-residence rent paid in 2026",
                SCH2_CITE,
            ),
            (
                "in.property_tax_paid",
                QuestionKind::Money,
                "Indiana principal-residence property tax paid in 2026",
                SCH2_CITE,
            ),
            (
                "in.oos_muni_interest",
                QuestionKind::Money,
                "Out-of-state municipal obligation interest add-back",
                SCH1_CITE,
            ),
            (
                "in.rrb_benefits",
                QuestionKind::Money,
                "Taxable U.S. Railroad Retirement Board benefits included in federal income",
                SCH2_CITE,
            ),
            (
                "in.county_code",
                QuestionKind::Text,
                "Indiana county of residence/work code (if applicable)",
                "in-dor.dn01.2026",
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "in", label).with_citation(cite));
        }
        registry.register_question(
            QuestionDef::new(
                "in.adopted_children_count",
                QuestionKind::Count,
                "in",
                "Number of qualifying adopted children claimed on Schedule 3 line 6",
            )
            .with_citation(SCH3_CITE),
        );
    }
}

/// Builds the Indiana TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Indiana2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("in", module().as_ref());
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
    fn params_load_and_verify_ty2026_rate() {
        let p = Params::load();
        assert_eq!(p.flat_tax.rate, Rate::percent("2.95").unwrap());
        assert_eq!(p.exemptions.personal, Money::from_dollars(1_000));
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(2_000));
        assert_eq!(
            p.exemptions.additional_adopted_child,
            Money::from_dollars(3_000)
        );
        assert_eq!(p.deductions.renters_cap, Money::from_dollars(3_000));
        assert_eq!(
            p.deductions.property_tax_cap_mfs,
            Money::from_dollars(1_250)
        );
        assert!(!p.county_tax.tier1_supported);

        let bad = PARAMS_TOML.replace("renters_cap", "renter_cap");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_caps_adopted_child_and_ib128_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("in.it40", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("in.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(50_000)));
        g.set_value(
            "in.property_tax_paid",
            Value::Money(Money::from_dollars(3_000)),
        );
        g.set_value("in.adopted_children_count", Value::Integer(1));
        assert_eq!(
            g.get_value("in.sch2.l2").as_money(),
            Some(Money::from_dollars(1_250))
        );
        assert_eq!(
            g.get_value("in.sch3.l6").as_money(),
            Some(Money::from_dollars(3_000))
        );

        // Federal senior deduction (us.sch1a.l37) is NOT adopted by Indiana -> NO Unsupported
        g.set_value("us.sch1a.l37", Value::Money(Money::from_dollars(6_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Tips / overtime / car loan interest triggers in.sch1a_deductions_2026
        g.set_value("us.sch1a.l30", Value::Money(Money::from_dollars(1_200)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "in.sch1a_deductions_2026")
        }));

        // Age 65+ cutoff (dob <= 1961-12-31)
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 12, 31)));
        assert_eq!(
            g.get_value("in.sch3.l4").as_money(),
            Some(Money::from_dollars(1_000))
        );
    }

    #[test]
    fn in_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/in/in-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-mfj-dependents.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-senior-social-security.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-county-tax-boundary.toml"),
                vec!["in.county_tax".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-sch1a-deductions-boundary.toml"),
                vec!["in.sch1a_deductions_2026".to_string()],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-nonresident-reciprocity-oh.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/in/in-resident-ostc-ny.toml"),
                vec![],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            assert_eq!(
                unsup, expected_unsup,
                "unsupported mismatch in {}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_in_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    fn assert_no_blocking_diagnostics(g: &Graph) {
        let bad: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            .collect();
        assert!(bad.is_empty(), "unexpected Error/Unsupported: {bad:#?}");
    }

    #[test]
    fn tier2_metadata_and_interview_questions_registered() {
        let m = module();
        let forms = m.forms();
        assert!(forms.iter().any(|f| f.id == "in.it40pnr"));
        assert!(forms.iter().any(|f| f.id == "in.sch6"));
        for form in &forms {
            assert_eq!(m.form_required(&form.id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "in.residency",
            "in.nr.domicile_state",
            "in.it40pnr.in_wages",
            "in.it40pnr.in_other_income",
            "in.it40pnr.in_fed_adjustments",
            "in.it40pnr.in_deductions",
            "in.ostc.other_state",
            "in.ostc.qualifying_income",
            "in.ostc.tax_paid",
            "in.ostc.non_wage_income",
            "in.ostc.is_local_tax",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        // Verify conditional interview visibility across residency and OSTC states.
        let mut g = setup_in_graph();
        g.set_value("in.residency", Value::Enum("full_year_resident".into()));
        let page_fy = reg.get_page(Some("in"), &g).unwrap();
        assert!(
            !page_fy
                .questions
                .iter()
                .any(|q| q.fact == "in.nr.domicile_state")
        );
        assert!(
            !page_fy
                .questions
                .iter()
                .any(|q| q.fact == "in.it40pnr.in_wages")
        );

        g.set_value("in.residency", Value::Enum("nonresident".into()));
        g.set_value("in.other_state_credit_claimed", Value::Bool(true));
        let page_nr = reg.get_page(Some("in"), &g).unwrap();
        assert!(
            page_nr
                .questions
                .iter()
                .any(|q| q.fact == "in.nr.domicile_state")
        );
        assert!(
            page_nr
                .questions
                .iter()
                .any(|q| q.fact == "in.it40pnr.in_wages")
        );
        assert!(
            page_nr
                .questions
                .iter()
                .any(|q| q.fact == "in.ostc.is_local_tax")
        );
    }

    #[test]
    fn worked_example_1_nonresident_zero_in_source() {
        let mut g = setup_in_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("in.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l9", Value::Money(d(100_000)));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        g.recompute_all();

        assert_no_blocking_diagnostics(&g);
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21_b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(g.get_value("in.it40.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("in.it40.l8").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("in.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn worked_example_2_nonresident_mixed_tx_and_in_w2s() {
        let mut g = setup_in_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("in.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l9", Value::Money(d(100_000)));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("IN".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box17", Value::Money(d(1_000)));
        g.recompute_all();

        assert_no_blocking_diagnostics(&g);
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21_a").as_money(),
            Some(d(100_000))
        );
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21_b").as_money(),
            Some(d(40_000))
        );
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::decimal("0.400").unwrap())
        );
        assert_eq!(g.get_value("in.it40pnr.schd.l9").as_money(), Some(d(400)));
        assert_eq!(g.get_value("in.it40.l7").as_money(), Some(d(39_600)));
        assert_eq!(g.get_value("in.it40.l8").as_money(), Some(d(1_168)));
        assert_eq!(
            g.get_value("in.summary.total_tax").as_money(),
            Some(d(1_168))
        );
        assert_eq!(
            g.get_value("in.summary.refund_or_owed").as_money(),
            Some(d(-168))
        );
    }

    #[test]
    fn worked_example_3_nonresident_reciprocity_all_five_states() {
        for domicile in ["KY", "MI", "OH", "PA", "WI"] {
            let mut g = setup_in_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("in.residency", Value::Enum("nonresident".into()));
            g.set_value("in.nr.domicile_state", Value::Text(domicile.into()));
            g.set_value("us.f1040.l9", Value::Money(d(80_000)));
            g.set_value("us.f1040.l11b", Value::Money(d(80_000)));
            g.set_value("us.w2.0.box1", Value::Money(d(50_000)));
            g.set_value("us.w2.0.box15", Value::Text("IN".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
            g.set_value("us.w2.0.box17", Value::Money(d(1_400)));
            g.set_value("us.w2.1.box1", Value::Money(d(30_000)));
            g.set_value("us.w2.1.box15", Value::Text(domicile.into()));
            g.set_value("us.w2.1.box16", Value::Money(d(30_000)));
            g.recompute_all();

            assert_no_blocking_diagnostics(&g);
            assert_eq!(
                g.get_value("in.it40pnr.scha.l21_b").as_money(),
                Some(Money::ZERO),
                "domicile {domicile}"
            );
            assert_eq!(
                g.get_value("in.it40pnr.scha.l21d").as_rate(),
                Some(Rate::ZERO),
                "domicile {domicile}"
            );
            assert_eq!(g.get_value("in.it40.l8").as_money(), Some(Money::ZERO));
            assert_eq!(
                g.get_value("in.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );
            assert_eq!(
                g.get_value("in.summary.refund_or_owed").as_money(),
                Some(d(1_400))
            );
        }
    }

    #[test]
    fn worked_example_4_resident_schedule6_line5_ny() {
        let mut g = setup_in_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("in.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box15", Value::Text("IN".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g.set_value("in.other_state_credit_claimed", Value::Bool(true));
        g.set_value("in.ostc.other_state", Value::Text("NY".into()));
        g.set_value("in.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("in.ostc.tax_paid", Value::Money(d(2_500)));
        g.recompute_all();

        assert_no_blocking_diagnostics(&g);
        assert_eq!(g.get_value("in.it40.l7").as_money(), Some(d(99_000)));
        assert_eq!(g.get_value("in.it40.l8").as_money(), Some(d(2_921)));
        assert_eq!(g.get_value("in.sch6.l5.limit_b").as_money(), Some(d(1_180)));
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(d(1_180)));
        assert_eq!(g.get_value("in.it40.l13").as_money(), Some(d(1_180)));
        assert_eq!(
            g.get_value("in.summary.total_tax").as_money(),
            Some(d(1_741))
        );
    }

    #[test]
    fn box21d_precision_and_part_year_edge_cases() {
        let mut g = setup_in_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("in.residency", Value::Enum("part_year_resident".into()));

        // 0.3875 -> 0.388 (ROUND_HALF_UP)
        g.set_value("us.f1040.l9", Value::Money(d(10_000)));
        g.set_value("us.f1040.l11b", Value::Money(d(10_000)));
        g.set_value("in.it40pnr.in_wages", Value::Money(d(3_875)));
        g.recompute_all();
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::decimal("0.388").unwrap())
        );

        // 21A <= 0 and 21B > 0 -> 1.000
        g.set_value("us.f1040.l9", Value::Money(d(-5_000)));
        g.recompute_all();
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::ONE)
        );

        // 21B > 21A -> capped at 1.000
        g.set_value("us.f1040.l9", Value::Money(d(2_000)));
        g.recompute_all();
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::ONE)
        );

        // 21B <= 0 -> 0.000
        g.set_value("in.it40pnr.in_wages", Value::Money(Money::ZERO));
        g.set_value("in.it40pnr.in_other_income", Value::Money(d(-1_000)));
        g.recompute_all();
        assert_eq!(
            g.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::ZERO)
        );

        // PY fallback to us.f1040.l1z when no W-2 state codes, plus adjustments and deductions
        let mut g_py = setup_in_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("in.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l1z", Value::Money(d(50_000)));
        g_py.set_value("us.f1040.l9", Value::Money(d(100_000)));
        g_py.set_value("us.f1040.l11b", Value::Money(d(98_000)));
        g_py.set_value("in.it40pnr.in_fed_adjustments", Value::Money(d(2_000)));
        g_py.set_value("in.rent_paid", Value::Money(d(3_000)));
        g_py.recompute_all();
        assert_no_blocking_diagnostics(&g_py);
        assert_eq!(
            g_py.get_value("in.it40pnr.scha.l21_b").as_money(),
            Some(d(50_000))
        );
        assert_eq!(g_py.get_value("in.it40pnr.l1").as_money(), Some(d(48_000)));
        assert_eq!(
            g_py.get_value("in.it40pnr.scha.l21d").as_rate(),
            Some(Rate::decimal("0.500").unwrap())
        );
        assert_eq!(g_py.get_value("in.it40pnr.l6").as_money(), Some(d(500)));
        assert_eq!(g_py.get_value("in.it40.l7").as_money(), Some(d(44_500)));
    }

    #[test]
    fn ostc_group_b_group_c_wa_group_d_and_local_tax_rules() {
        // 1. Group B (OH) wages blocked on resident return, non-wage allowed
        let mut g = setup_in_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("in.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("in.other_state_credit_claimed", Value::Bool(true));
        g.set_value("in.ostc.other_state", Value::Text("OH".into()));
        g.set_value("in.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("in.ostc.tax_paid", Value::Money(d(2_000)));
        g.recompute_all();
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "in.ostc.other_state")
        }));

        g.set_value("in.ostc.non_wage_income", Value::Bool(true));
        g.recompute_all();
        assert_no_blocking_diagnostics(&g);
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(d(1_180)));

        // 2. Group C (AZ, OR, DC Form D-40) blocked on resident return; DC D-30 UBFT allowed
        g.set_value("in.ostc.non_wage_income", Value::Bool(false));
        for st in ["AZ", "OR", "DC"] {
            g.set_value("in.ostc.other_state", Value::Text(st.into()));
            g.recompute_all();
            assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
            assert!(
                g.get_diagnostics()
                    .iter()
                    .any(|diag| diag.severity == Severity::Error),
                "expected Group C error for resident claiming {st}"
            );
        }
        g.set_value("in.ostc.other_state", Value::Text("DC".into()));
        g.set_value("in.ostc.non_wage_income", Value::Bool(true));
        g.recompute_all();
        assert_no_blocking_diagnostics(&g);
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(d(1_180)));

        // 3. Group C nonresident (AZ, OR, DC) allowed on IT-40PNR Schedule G Line 5; TX/NY NR blocked
        g.set_value("in.ostc.non_wage_income", Value::Bool(false));
        g.set_value("in.residency", Value::Enum("nonresident".into()));
        g.set_value("in.it40pnr.in_wages", Value::Money(d(50_000)));
        g.set_value("us.f1040.l9", Value::Money(d(100_000)));
        for st in ["AZ", "OR", "DC"] {
            g.set_value("in.nr.domicile_state", Value::Text(st.into()));
            g.set_value("in.ostc.other_state", Value::Text(st.into()));
            g.recompute_all();
            assert_no_blocking_diagnostics(&g);
            assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(d(1_180)));
        }
        g.set_value("in.nr.domicile_state", Value::Text("NY".into()));
        g.set_value("in.ostc.other_state", Value::Text("NY".into()));
        g.recompute_all();
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "in.residency")
        }));

        // 4. WA non-capital-gain blocked vs capital gain allowed; Group D (TX) blocked; local tax blocked
        g.set_value("in.residency", Value::Enum("full_year_resident".into()));
        g.set_value("in.ostc.other_state", Value::Text("WA".into()));
        g.recompute_all();
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );
        g.set_value("in.ostc.non_wage_income", Value::Bool(true));
        g.recompute_all();
        assert_no_blocking_diagnostics(&g);
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(d(1_180)));

        g.set_value("in.ostc.other_state", Value::Text("TX".into()));
        g.recompute_all();
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        g.set_value("in.ostc.other_state", Value::Text("NY".into()));
        g.set_value("in.ostc.is_local_tax", Value::Bool(true));
        g.recompute_all();
        assert_eq!(g.get_value("in.sch6.l5").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "in.ostc.is_local_tax")
        }));

        // 5. Unrecognized residency triggers Unsupported("in.residency")
        g.set_value("in.other_state_credit_claimed", Value::Bool(false));
        g.set_value("in.residency", Value::Enum("diplomat".into()));
        g.recompute_all();
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "in.residency")
        }));
    }
}
