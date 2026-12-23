//! Indiana tax year 2025 module (`Form IT-40` and Schedules 1, 2, 3, 5).
//!
//! Implements Tier 1 full-year resident Indiana individual income tax (`3.00%` flat rate on
//! `in.it40.l7`, `IC 6-3-2-1(b)`) with Schedule 1 add-backs, Schedule 2 subtractions, Schedule 3 /
//! IN-DEP exemptions, Schedule 5 payments/withholding, and mandatory `Unsupported` boundary guards
//! for Schedule CT-40 County Income Tax (`in.county_tax`), part-year/nonresident returns
//! (`in.nonresident`), and Schedule 6 other-state tax credits (`in.other_state_credit`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Indiana TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/in.toml");

const IT40_CITE: &str = "in-dor.it40.2025; in-dor.it40-booklet.2025 pp.5-8, 38";
const SCH1_CITE: &str = "in-dor.it40-sch1.2025; in-dor.it40-booklet.2025";
const SCH2_CITE: &str = "in-dor.it40-sch2.2025; in-dor.it40-booklet.2025 pp.16-18";
const SCH3_CITE: &str = "in-dor.it40-sch3.2025; in-dor.it40-sch-dep.2025; in-dor.it40-booklet.2025 pp.24-26; in-dor.ib117.2025 pp.2-6";
const SCH5_CITE: &str = "in-dor.it40.2025 Schedule 5; in-dor.it40-booklet.2025 pp.8, 29";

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

/// Verified TY2025 Indiana tax parameters from `params/in.toml`.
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
        .is_some_and(|dob| dob.age_on(2025, 12, 31) >= 65)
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
        let age = dob.age_on(2025, 12, 31);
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
        let age = dob.age_on(2025, 12, 31);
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

/// Indiana TY2025 [`StateModule`] (`Form IT-40`).
#[derive(Debug, Clone, Default)]
pub struct Indiana2025;

impl StateModule for Indiana2025 {
    fn state_code(&self) -> &str {
        "in"
    }

    fn display_name(&self) -> &str {
        "Indiana"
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
            StateFormMeta::new("in.sch1", "Schedule 1 — Add-Backs"),
            StateFormMeta::new("in.sch2", "Schedule 2 — Deductions"),
            StateFormMeta::new("in.sch3", "Schedule 3 — Exemptions"),
            StateFormMeta::new("in.sch5", "Schedule 5 — Credits"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("in.summary.total_tax".to_string()),
            refund_or_owed_line: Some("in.summary.refund_or_owed".to_string()),
            agi_line: Some("in.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "it40" | "in.it40" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("in.it40.l23")
            .as_money()
            .unwrap_or(Money::ZERO);
        // in-dor.it40-booklet.2025 p.12 ("Where to Mail Your Tax Return") & in-dor.it40.2025 p.2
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
        // in-dor.it40-booklet.2025 p.6 & in-dor.it40.2025 p.2
        let mut attachments = vec![
            "Place completed Indiana schedules in sequential order behind Form IT-40 (including Schedule 7).".into(),
            "Enclose all Forms W-2, 1099, and 1099-G showing Indiana state or county tax withheld.".into(),
            "Sign and date Form IT-40 page 2 in ink before mailing.".into(),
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
                "$1,000 * count of age 65+ and blind boxes",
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

            money_node(
                g,
                "in.it40.l7",
                "Indiana Adjusted Gross Income",
                "in.it40.l5 - in.it40.l6",
                IT40_CITE,
                &["in.it40.l5", "in.it40.l6"],
                |ctx| ctx.get_money("in.it40.l5") - ctx.get_money("in.it40.l6"),
            )?;

            // Line 8: State AGI Tax (3.00%)
            money_node(
                g,
                "in.it40.l8",
                "State adjusted gross income tax",
                "max(0, in.it40.l7) * 3.00%",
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
                "2025 estimated and extension payments",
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

            money_node(
                g,
                "in.it40.l13",
                "Schedule 6 offset credits",
                "$0 in Tier 1",
                IT40_CITE,
                &[],
                |_ctx| Money::ZERO,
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
                "in.it40.l11",
                IT40_CITE,
                &["in.it40.l11"],
                |ctx| ctx.get_money("in.it40.l11"),
            )?;

            money_node(
                g,
                "in.summary.refund_or_owed",
                "Indiana refund or amount owed",
                "in.it40.l14 - in.it40.l15",
                IT40_CITE,
                &["in.it40.l14", "in.it40.l15"],
                |ctx| ctx.get_money("in.it40.l14") - ctx.get_money("in.it40.l15"),
            )?;

            // Scope gate
            let county_cite_scope = county_cite;
            node(
                g,
                "in.scope",
                "Indiana Tier 1 scope validation",
                "Validates full-year resident status, county tax boundary, other-state credits, and unsupported flags",
                IT40_CITE,
                &[
                    "in.residency",
                    "in.local_tax_applicable",
                    "in.county_code",
                    "in.other_state_credit_claimed",
                    "in.unsupported.*",
                    "us.w2.*.box15",
                    "us.w2.*.box19",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("in.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Indiana returns (Form IT-40PNR / IT-40RNR) are outside Tier 1 scope",
                            vec!["in.nonresident".to_string()],
                            Some(IT40_CITE.to_string()),
                        );
                    }

                    let county_code_present = ctx
                        .get_str("in.county_code")
                        .is_some_and(|s| !s.trim().is_empty());
                    if ctx.get_bool("in.local_tax_applicable")
                        || county_code_present
                        || sum_indiana_county_withholding(ctx) > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Indiana Schedule CT-40 County Income Tax (92 counties) is outside Tier 1 scope",
                            vec!["in.county_tax".to_string()],
                            Some(county_cite_scope.clone()),
                        );
                    }

                    if ctx.get_bool("in.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Indiana Schedule 6 credit for taxes paid to another state is outside Tier 1 scope",
                            vec!["in.other_state_credit".to_string()],
                            Some("in-dor.it40-booklet.2025 pp.37-38".to_string()),
                        );
                    }

                    for (key, _) in ctx.query("in.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Indiana Tier 1 scope"),
                            vec![key.to_string()],
                            Some(IT40_CITE.to_string()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "in", "Indiana", IT40_CITE, true);
        for (fact, kind, label, cite) in [
            (
                "in.rent_paid",
                QuestionKind::Money,
                "Indiana principal-residence rent paid in 2025",
                SCH2_CITE,
            ),
            (
                "in.property_tax_paid",
                QuestionKind::Money,
                "Indiana principal-residence property tax paid in 2025",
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
                "in-dor.ct40.2025",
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

/// Builds the Indiana TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Indiana2025)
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
        m.register_rules(&mut graph).expect("in register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id.starts_with(&format!("{e}.")))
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
        assert_eq!(p.flat_tax.rate, Rate::percent("3").unwrap());
        assert_eq!(p.exemptions.personal, Money::from_dollars(1_000));
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(2_000));
        assert_eq!(p.deductions.renters_cap, Money::from_dollars(3_000));
        assert!(!p.county_tax.tier1_supported);

        let bad = PARAMS_TOML.replace("renters_cap", "renter_cap");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/in/in-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/in/in-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_social_security() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/in/in-senior-social-security.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_interest() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/in/in-investor-treasury-interest.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_county_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/in/in-high-earner-county-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["in.county_tax".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
