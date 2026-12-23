//! Delaware tax year 2025 module (`de` — Form PIT-RES & Schedule II / Form PIT-RSS).
//!
//! Implements Tier 1 full-year resident Delaware individual income tax
//! (`StateTaxRegime::Progressive`: `0%` / `2.2%` / `3.9%` / `4.8%` / `5.2%` / `5.55%` / `6.6%`):
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a`) with Section A addition
//!   (non-Delaware municipal bond interest) and Section B subtractions (U.S. obligations interest,
//!   per-spouse Pension / Eligible Retirement Exclusion up to `$12,500` age 60+/military or `$2,000`
//!   under 60, taxable Social Security `us.f1040.l6b`, DE 529 up to `$1,000`/`$2,000` with
//!   `<$100k`/`<$200k` AGI cap, ABLE up to `$5,000`/`$10,000`, and low-income 60+ exclusion
//!   `$2,000`/`$4,000`)
//! - Delaware Standard Deduction (`$3,250` / `$6,500` MFJ) plus `$2,500` Additional Standard
//!   Deduction per age 65+ or blind condition (`Lines 20–21`)
//! - Delaware Tax Table (`< $60,000` in `$50` midpoint buckets) and Tax Rate Schedule (`>= $60,000`:
//!   `$2,943.50 + 6.60%` over `$60,000`)
//! - `$110` Personal Credits (`Line 27a`) and `$110` Additional Age 60+ Credits (`Line 27b`), Child
//!   Care Credit (`50%` of `us.f2441.l11` capped at `$3,000`), and `DE Schedule II` (`PIT-RSS`)
//!   EITC (`4.5%` refundable vs `20%` nonrefundable)
//! - Explicit `Unsupported` boundaries for part-year/nonresident (`Form PIT-NON`), Status 4
//!   Married Filing Combined Separate, `Form PIT-RSA` itemized deductions, `DE Schedule I`
//!   other-state credit, `de.local_tax_applicable` (City of Wilmington `1.25%` EIT), and
//!   `de.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Delaware TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/de.toml");

const TAX_YEAR: i32 = 2025;
const C_PITRES: &str = "DE Form PIT-RES (2025) pp.1-3 (dedor.pitres.2025); DE PIT-RES Instructions (2025) pp.5-10 (dedor.ipitres.2025)";
const C_TAX: &str = "DE 2025 Personal Income Tax Table pp.1-3 (dedor.taxtable.2025); DE PIT-RES Instructions p.8 Line 24";
const C_CREDITS: &str = "DE PIT-RES Instructions pp.8-10, 14 (dedor.ipitres.2025); DE Form PIT-RSS (dedor.pitrss.2025); 30 Del. C. §§ 1110, 1114, 1117";
const C_SCOPE: &str = "DE Form PIT-RES (2025); DE PIT-RES Instructions (2025) pp.2, 5-10; Form PIT-RSA (dedor.pitrsa.2025); Wilmington Code § 44-101";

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
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBracketsParams {
    pub source: String,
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
    pub table_ceiling: Money,
    pub table_step: Money,
    pub over_60k_base: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub over_60k_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub additional_age_65_or_blind: Money,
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
pub struct PersonalCreditsParams {
    pub source: String,
    pub per_exemption_credit: Money,
    pub additional_age_60_credit: Money,
    pub age_threshold: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    pub pension_exclusion_under_60: Money,
    pub pension_exclusion_under_60_military: Money,
    pub pension_exclusion_60_plus: Money,
    pub pension_exclusion_age_min: i32,
    pub person_60_plus_low_income_exclusion_single: Money,
    pub person_60_plus_low_income_exclusion_mfj: Money,
    pub person_60_plus_earned_income_cap_single: Money,
    pub person_60_plus_earned_income_cap_mfj: Money,
    pub person_60_plus_agi_cap_single: Money,
    pub person_60_plus_agi_cap_mfj: Money,
    pub de_529_cap_single: Money,
    pub de_529_cap_mfj: Money,
    pub de_529_agi_limit_single: Money,
    pub de_529_agi_limit_mfj: Money,
    pub able_cap_single: Money,
    pub able_cap_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_nonrefundable_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_refundable_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_credit_rate: Rate,
    pub child_care_credit_max: Money,
    pub volunteer_firefighter_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single_under_60: Money,
    pub single_60_to_64: Money,
    pub single_65_or_blind: Money,
    pub single_65_and_blind: Money,
    pub mfj_under_60: Money,
    pub dependent_under_65: Money,
}

/// Verified TY2025 Delaware tax parameters from `params/de.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub personal_credits: PersonalCreditsParams,
    pub modifications: ModificationsParams,
    pub credits: CreditsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/de.toml"))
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
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && s != "false",
        _ => true,
    }
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

fn is_age_at_least(ctx: &EvalContext, dob_id: &str, min_age: i32) -> bool {
    ctx.get_date(dob_id)
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn person_capital_gains(ctx: &EvalContext, person: &str) -> Money {
    let total_fed_cg = ctx.get_money("us.f1040.l7a");
    if total_fed_cg <= Money::ZERO {
        return Money::ZERO;
    }
    let bases = doc_bases(ctx, "1099-b");
    if bases.is_empty() {
        let cap_div = doc_bases(ctx, "1099-div")
            .into_iter()
            .filter(|b| ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person)
            .map(|b| ctx.get_money(&format!("{b}.box2a")).non_negative())
            .sum::<Money>();
        return cap_div.min(total_fed_cg);
    }
    let mut person_net = Money::ZERO;
    for b in bases {
        let owner = ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
        if owner == person {
            let proceeds = ctx.get_money(&format!("{b}.box1d"));
            let basis = ctx.get_money(&format!("{b}.box1e"));
            person_net += proceeds - basis;
        }
    }
    person_net.non_negative().min(total_fed_cg)
}

fn person_pension_exclusion(ctx: &EvalContext, person: &str, p: &Params) -> Money {
    let mods = &p.modifications;
    let dob_id = if person == "spouse" {
        "us.spouse.dob"
    } else {
        "us.taxpayer.dob"
    };
    let mil_id = if person == "spouse" {
        "de.spouse.military_pension"
    } else {
        "de.taxpayer.military_pension"
    };
    let age_60_plus = is_age_at_least(ctx, dob_id, mods.pension_exclusion_age_min);
    let is_military = ctx.get_bool(mil_id);

    let cap = if age_60_plus {
        mods.pension_exclusion_60_plus
    } else if is_military {
        mods.pension_exclusion_under_60_military
    } else {
        mods.pension_exclusion_under_60
    };

    let mut eligible = Money::ZERO;
    for b in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{b}.box7")).unwrap_or("").trim();
        let upper = code.to_ascii_uppercase();
        if upper.contains('1') || upper == "G" || upper == "H" {
            continue;
        }
        let is_ira = ctx.get_bool(&format!("{b}.box7.ira_sep_simple"));
        if !age_60_plus && is_ira {
            // Under age 60 exclusion applies only to employer pensions, not IRAs
            continue;
        }
        let amt = if !ctx.get(&format!("{b}.box2a")).is_absent() {
            ctx.get_money(&format!("{b}.box2a"))
        } else {
            ctx.get_money(&format!("{b}.box1"))
        };
        eligible += amt.non_negative();
    }

    if age_60_plus {
        for b in doc_bases(ctx, "1099-int") {
            if ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person {
                eligible += ctx.get_money(&format!("{b}.box1")).non_negative();
            }
        }
        for b in doc_bases(ctx, "1099-div") {
            if ctx.get_str(&format!("{b}.owner")).unwrap_or("taxpayer") == person {
                eligible += ctx.get_money(&format!("{b}.box1a")).non_negative();
            }
        }
        eligible += person_capital_gains(ctx, person);
        if person == "taxpayer" {
            eligible += ctx.get_money("us.sch1.l5").non_negative();
        }
    }

    eligible.round_dollars().min(cap)
}

/// Evaluates Form PIT-RES Line 24 (`< $60,000` `$50` midpoint Tax Table vs `>= $60,000` schedule).
fn compute_de_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let ceiling = p.tax_table.table_ceiling;
    if taxable < ceiling {
        let step_cents = p.tax_table.table_step.cents();
        let floor_cents = (taxable.cents() / step_cents) * step_cents;
        let midpoint = Money::from_cents(floor_cents + step_cents / 2);
        eval_brackets(midpoint, p.tax_brackets.for_status(status)).round_dollars()
    } else {
        let excess = (taxable - ceiling).non_negative();
        (p.tax_table.over_60k_base + excess.mul_rate(p.tax_table.over_60k_rate))
            .non_negative()
            .round_dollars()
    }
}

/// Delaware TY2025 [`StateModule`] (`Form PIT-RES`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Delaware2025;

impl StateModule for Delaware2025 {
    fn state_code(&self) -> &str {
        "de"
    }

    fn display_name(&self) -> &str {
        "Delaware"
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
        Some("de.pitres")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "de.pitres",
                "Form PIT-RES — Delaware Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "de.pitrss",
                "Schedule II / Form PIT-RSS — Delaware Earned Income Tax Credit",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("de.summary.total_tax".into()),
            refund_or_owed_line: Some("de.summary.refund_or_owed".into()),
            agi_line: Some("de.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        match form {
            "pitres" | "de.pitres" => Some(true),
            "pitrss" | "de.pitrss" => Some(
                graph
                    .get_value("de.pitres.l34")
                    .as_money()
                    .unwrap_or(Money::ZERO)
                    > Money::ZERO,
            ),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("de.pitres.l46")
            .as_money()
            .unwrap_or(Money::ZERO);
        let refund = graph
            .get_value("de.pitres.l47")
            .as_money()
            .unwrap_or(Money::ZERO);
        // dedor.ipitres.2025 p.3 ("Mailing Your Return")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 508".into(),
                "Wilmington, DE 19899-0508".into(),
            ]
        } else if refund > Money::ZERO {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 8710".into(),
                "Wilmington, DE 19899-8710".into(),
            ]
        } else {
            vec![
                "Delaware Division of Revenue".into(),
                "P.O. Box 8711".into(),
                "Wilmington, DE 19899-8711".into(),
            ]
        };
        let mut attachments = vec![
            "Enclose copies of all W-2 and 1099 statements showing Delaware tax withheld.".into(),
            "Attach a copy of federal Form 1040 (and Form PIT-RSS if claiming EITC).".into(),
            "Sign and date Form PIT-RES page 3 (both spouses must sign if filing a joint return)."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Delaware Division of Revenue\" and write your SSN on it.".into(),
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
            register_agi(g, p)?;
            register_deductions_tax_credits(g, p)?;
            register_payments_and_summary(g, p)?;
            register_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "de", "Delaware", C_PITRES, true);

        for (fact, kind, label, help, cite, married_only, mfj_only) in [
            (
                "de.combined_separate_elected",
                QuestionKind::Bool,
                "Elect Status 4 (Married Filing Combined Separate on PIT-RES)",
                "Dual-column Status 4 computation is outside Tier 1 scope (use Status 2 MFJ or Status 3 MFS).",
                C_PITRES,
                true,
                false,
            ),
            (
                "de.pitres.l2.non_de_muni_interest",
                QuestionKind::Money,
                "Interest on state and local obligations other than Delaware",
                "Taxable addition on Delaware Form PIT-RES Line 2.",
                C_PITRES,
                false,
                false,
            ),
            (
                "de.taxpayer.military_pension",
                QuestionKind::Bool,
                "Taxpayer receives qualifying U.S. military pension (under age 60)",
                "Qualifies under-60 U.S. military pension for the $12,500 Line 6 exclusion instead of $2,000.",
                C_PITRES,
                false,
                false,
            ),
            (
                "de.spouse.military_pension",
                QuestionKind::Bool,
                "Spouse receives qualifying U.S. military pension (under age 60)",
                "Qualifies under-60 spouse U.S. military pension for the $12,500 Line 6 exclusion instead of $2,000.",
                C_PITRES,
                false,
                true,
            ),
            (
                "de.pitres.l8b.de_529",
                QuestionKind::Money,
                "Delaware 529 Education Savings Plan contributions",
                "Deductible up to $1,000 ($2,000 MFJ) if Federal AGI is under $100,000 ($200,000 MFJ).",
                C_PITRES,
                false,
                false,
            ),
            (
                "de.pitres.l8b.able",
                QuestionKind::Money,
                "Delaware ABLE account contributions",
                "Deductible up to $5,000 ($10,000 MFJ) on Form PIT-RES Line 8b.",
                C_PITRES,
                false,
                false,
            ),
            (
                "de.itemizes_deductions",
                QuestionKind::Bool,
                "Itemize deductions on Delaware Form PIT-RSA",
                "Form PIT-RSA itemized deductions are outside Tier 1 scope.",
                C_SCOPE,
                false,
                false,
            ),
            (
                "de.pitres.l44.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 Delaware estimated tax",
                "Portion of overpayment credited to 2026 Delaware estimated tax (PIT-RES Line 44).",
                C_PITRES,
                false,
                false,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "de", label)
                .with_help(help)
                .with_citation(cite);
            if mfj_only {
                q = q.with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"));
            } else if married_only {
                q = q.with_condition(|g| {
                    matches!(
                        g.get_value("us.filing_status").as_str(),
                        Some("mfj" | "mfs")
                    )
                });
            }
            registry.register_question(q);
        }
    }
}

fn register_agi(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    money_node(
        g,
        "de.pitres.l1",
        "Federal Adjusted Gross Income",
        "round_dollars(us.f1040.l11b)",
        C_PITRES,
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
        "de.pitres.l2",
        "Interest on state and local obligations other than Delaware",
        "round_dollars(de.pitres.l2.non_de_muni_interest)",
        C_PITRES,
        &["de.pitres.l2.non_de_muni_interest"],
        |ctx| {
            ctx.get_money("de.pitres.l2.non_de_muni_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l3",
        "Fiduciary adjustment, oil depletion",
        "$0 in Tier 1",
        C_PITRES,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "de.pitres.l4",
        "Total federal AGI plus Delaware additions",
        "l1 + l2 + l3",
        C_PITRES,
        &["de.pitres.l1", "de.pitres.l2", "de.pitres.l3"],
        |ctx| {
            ctx.get_money("de.pitres.l1")
                + ctx.get_money("de.pitres.l2")
                + ctx.get_money("de.pitres.l3")
        },
    )?;

    money_node(
        g,
        "de.pitres.l5",
        "Interest received on U.S. obligations",
        "round_dollars(sum(us.1099-int.*.box3))",
        C_PITRES,
        &["us.1099-int.*.box3"],
        |ctx| {
            ctx.sum_money("us.1099-int.*.box3")
                .non_negative()
                .round_dollars()
        },
    )?;

    let p_pen = p.clone();
    money_node(
        g,
        "de.pitres.l6",
        "Pension / eligible retirement income exclusion",
        "Per-spouse cap ($12,500 age 60+/military; $2,000 under 60) on qualifying pension + age-60+ investment income",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "de.taxpayer.military_pension",
            "de.spouse.military_pension",
            "us.1099-r.*.**",
            "us.1099-int.*.**",
            "us.1099-div.*.**",
            "us.1099-b.*.**",
            "us.f1040.l7a",
            "us.sch1.l5",
        ],
        move |ctx| {
            let mut total = person_pension_exclusion(ctx, "taxpayer", &p_pen);
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                total += person_pension_exclusion(ctx, "spouse", &p_pen);
            }
            total.round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l7",
        "Delaware tax refund, fiduciary, WOTC, DE NOL",
        "$0 in Tier 1",
        C_PITRES,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "de.pitres.l8a",
        "Taxable Social Security / Railroad Retirement benefits",
        "round_dollars(us.f1040.l6b)",
        C_PITRES,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    let mods_8b = p.modifications.clone();
    money_node(
        g,
        "de.pitres.l8b",
        "DE 529 and ABLE account contributions",
        "min(de_529, $1k/$2k if FAGI < $100k/$200k) + min(able, $5k/$10k)",
        C_PITRES,
        &[
            "us.filing_status",
            "de.pitres.l1",
            "de.pitres.l8b.de_529",
            "de.pitres.l8b.able",
        ],
        move |ctx| {
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let fagi = ctx.get_money("de.pitres.l1");
            let (cap_529, limit_529, cap_able) = if is_mfj {
                (
                    mods_8b.de_529_cap_mfj,
                    mods_8b.de_529_agi_limit_mfj,
                    mods_8b.able_cap_mfj,
                )
            } else {
                (
                    mods_8b.de_529_cap_single,
                    mods_8b.de_529_agi_limit_single,
                    mods_8b.able_cap_single,
                )
            };
            let ded_529 = if fagi < limit_529 {
                ctx.get_money("de.pitres.l8b.de_529")
                    .non_negative()
                    .min(cap_529)
            } else {
                Money::ZERO
            };
            let ded_able = ctx
                .get_money("de.pitres.l8b.able")
                .non_negative()
                .min(cap_able);
            (ded_529 + ded_able).round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l9",
        "Total subtractions",
        "l5 + l6 + l7 + l8a + l8b",
        C_PITRES,
        &[
            "de.pitres.l5",
            "de.pitres.l6",
            "de.pitres.l7",
            "de.pitres.l8a",
            "de.pitres.l8b",
        ],
        |ctx| {
            ctx.get_money("de.pitres.l5")
                + ctx.get_money("de.pitres.l6")
                + ctx.get_money("de.pitres.l7")
                + ctx.get_money("de.pitres.l8a")
                + ctx.get_money("de.pitres.l8b")
        },
    )?;

    money_node(
        g,
        "de.pitres.l10",
        "Balance (Line 4 minus Line 9)",
        "l4 - l9",
        C_PITRES,
        &["de.pitres.l4", "de.pitres.l9"],
        |ctx| ctx.get_money("de.pitres.l4") - ctx.get_money("de.pitres.l9"),
    )?;

    let mods_11 = p.modifications.clone();
    money_node(
        g,
        "de.pitres.l11",
        "Exclusion for persons 60 and over or disabled",
        "If age >= 60 (both if MFJ), earned < $2,500/$5,000, and l10 <= $10,000/$20,000: $2,000/$4,000",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.f1040.l1z",
            "us.schc.l31",
            "us.schf.l34",
            "de.pitres.l10",
        ],
        move |ctx| {
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let tp_60 = is_age_at_least(ctx, "us.taxpayer.dob", mods_11.pension_exclusion_age_min);
            let age_ok = if is_mfj {
                tp_60 && is_age_at_least(ctx, "us.spouse.dob", mods_11.pension_exclusion_age_min)
            } else {
                tp_60
            };
            if !age_ok {
                return Money::ZERO;
            }
            let earned = ctx.get_money("us.f1040.l1z").non_negative()
                + ctx.get_money("us.schc.l31").non_negative()
                + ctx.get_money("us.schf.l34").non_negative();
            let (earned_cap, agi_cap, excl) = if is_mfj {
                (
                    mods_11.person_60_plus_earned_income_cap_mfj,
                    mods_11.person_60_plus_agi_cap_mfj,
                    mods_11.person_60_plus_low_income_exclusion_mfj,
                )
            } else {
                (
                    mods_11.person_60_plus_earned_income_cap_single,
                    mods_11.person_60_plus_agi_cap_single,
                    mods_11.person_60_plus_low_income_exclusion_single,
                )
            };
            if earned < earned_cap && ctx.get_money("de.pitres.l10") <= agi_cap {
                excl
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "de.pitres.l12",
        "Delaware Adjusted Gross Income",
        "l10 - l11",
        C_PITRES,
        &["de.pitres.l10", "de.pitres.l11"],
        |ctx| ctx.get_money("de.pitres.l10") - ctx.get_money("de.pitres.l11"),
    )
}

fn register_deductions_tax_credits(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let sd = p.standard_deduction.clone();
    money_node(
        g,
        "de.pitres.l20",
        "Standard deduction",
        "$3,250 (Single/MFS/HOH/QSS) or $6,500 (MFJ); $0 if itemizing",
        C_PITRES,
        &["us.filing_status", "de.itemizes_deductions"],
        move |ctx| {
            if ctx.get_bool("de.itemizes_deductions") {
                return Money::ZERO;
            }
            sd.for_status(FilingStatus::from_ctx(ctx))
        },
    )?;

    let add_sd = p.standard_deduction.additional_age_65_or_blind;
    money_node(
        g,
        "de.pitres.l21",
        "Additional standard deductions (age 65+ and blind)",
        "Checked boxes * $2,500 ($0 if itemizing)",
        C_PITRES,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "de.itemizes_deductions",
        ],
        move |ctx| {
            if ctx.get_bool("de.itemizes_deductions") {
                return Money::ZERO;
            }
            let mut boxes = 0i64;
            if is_age_at_least(ctx, "us.taxpayer.dob", 65) {
                boxes += 1;
            }
            if ctx.get_bool("us.taxpayer.is_blind") {
                boxes += 1;
            }
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                if is_age_at_least(ctx, "us.spouse.dob", 65) {
                    boxes += 1;
                }
                if ctx.get_bool("us.spouse.is_blind") {
                    boxes += 1;
                }
            }
            mul_money_i64(add_sd, boxes)
        },
    )?;

    money_node(
        g,
        "de.pitres.l22",
        "Total deductions",
        "l20 + l21",
        C_PITRES,
        &["de.pitres.l20", "de.pitres.l21"],
        |ctx| ctx.get_money("de.pitres.l20") + ctx.get_money("de.pitres.l21"),
    )?;

    money_node(
        g,
        "de.pitres.l23",
        "Taxable income",
        "max(0, l12 - l22)",
        C_PITRES,
        &["de.pitres.l12", "de.pitres.l22"],
        |ctx| {
            (ctx.get_money("de.pitres.l12") - ctx.get_money("de.pitres.l22"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let p_tax = p.clone();
    money_node(
        g,
        "de.pitres.l24",
        "Tax liability from Tax Table / Tax Rate Schedule",
        "Tax Table (< $60,000 in $50 buckets) or $2,943.50 + 6.60% over $60,000",
        C_TAX,
        &["us.filing_status", "de.pitres.l23"],
        move |ctx| {
            compute_de_tax(
                ctx.get_money("de.pitres.l23"),
                FilingStatus::from_ctx(ctx),
                &p_tax,
            )
        },
    )?;

    money_node(
        g,
        "de.pitres.l25",
        "Tax on lump-sum distribution (PIT-STC)",
        "$0 in Tier 1",
        C_PITRES,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "de.pitres.l26",
        "Total tax",
        "l24 + l25",
        C_PITRES,
        &["de.pitres.l24", "de.pitres.l25"],
        |ctx| ctx.get_money("de.pitres.l24") + ctx.get_money("de.pitres.l25"),
    )?;

    let per_ex = p.personal_credits.per_exemption_credit;
    money_node(
        g,
        "de.pitres.l27a",
        "Personal credits",
        "$0 if claimed as dependent; else (1 + spouse_if_mfj + dependents) * $110",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.count",
        ],
        move |ctx| {
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                return Money::ZERO;
            }
            let mut exemptions = 1i64 + ctx.get_integer("us.dependents.count").max(0);
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                exemptions += 1;
            }
            mul_money_i64(per_ex, exemptions)
        },
    )?;

    let age_60_cr = p.personal_credits.additional_age_60_credit;
    let age_60_min = p.personal_credits.age_threshold;
    money_node(
        g,
        "de.pitres.l27b",
        "Additional personal credits (age 60 or over)",
        "(1 per spouse age >= 60 on Dec 31, 2025) * $110",
        C_CREDITS,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        move |ctx| {
            let mut count = i64::from(is_age_at_least(ctx, "us.taxpayer.dob", age_60_min));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                && is_age_at_least(ctx, "us.spouse.dob", age_60_min)
            {
                count += 1;
            }
            mul_money_i64(age_60_cr, count)
        },
    )?;

    let cc_rate = p.credits.child_care_credit_rate;
    let cc_max = p.credits.child_care_credit_max;
    money_node(
        g,
        "de.pitres.l31",
        "Child Care Credit",
        "min($3,000, round_dollars(us.f2441.l11 * 50%))",
        C_CREDITS,
        &["us.f2441.l11"],
        move |ctx| {
            ctx.get_money("us.f2441.l11")
                .non_negative()
                .mul_rate_dollars(cc_rate)
                .min(cc_max)
        },
    )?;

    money_node(
        g,
        "de.pitres.l32",
        "Total non-refundable credits",
        "min(l26, l27a + l27b + l31)",
        C_PITRES,
        &[
            "de.pitres.l26",
            "de.pitres.l27a",
            "de.pitres.l27b",
            "de.pitres.l31",
        ],
        |ctx| {
            let sum = ctx.get_money("de.pitres.l27a")
                + ctx.get_money("de.pitres.l27b")
                + ctx.get_money("de.pitres.l31");
            ctx.get_money("de.pitres.l26").min(sum)
        },
    )?;

    money_node(
        g,
        "de.pitres.l33",
        "Balance after non-refundable credits",
        "max(0, l26 - l32)",
        C_PITRES,
        &["de.pitres.l26", "de.pitres.l32"],
        |ctx| {
            (ctx.get_money("de.pitres.l26") - ctx.get_money("de.pitres.l32"))
                .non_negative()
                .round_dollars()
        },
    )
}

fn register_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let ref_rate = p.credits.eitc_refundable_rate;
    let nonref_rate = p.credits.eitc_nonrefundable_rate;
    money_node(
        g,
        "de.pitres.l34",
        "Delaware Earned Income Tax Credit (Schedule II / PIT-RSS)",
        "4.5% refundable if >= l33; else min(l33, 20% nonrefundable)",
        C_CREDITS,
        &["us.f1040.l27a", "de.pitres.l33"],
        move |ctx| {
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let bal = ctx.get_money("de.pitres.l33");
            let refundable = fed_eic.mul_rate_dollars(ref_rate);
            let nonrefundable = fed_eic.mul_rate_dollars(nonref_rate);
            if refundable >= bal {
                refundable
            } else {
                bal.min(nonrefundable)
            }
        },
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "de.pitres.l35",
        "Delaware tax withheld",
        "round_dollars(sum_state_w2_withholding(\"DE\") + sum_state_1099_withholding(\"DE\"))",
        C_PITRES,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "DE") + sum_state_1099_withholding(ctx, "DE"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l36",
        "Estimated tax paid and extension payments",
        "round_dollars(de.estimated_payments)",
        C_PITRES,
        &["de.estimated_payments"],
        |ctx| {
            ctx.get_money("de.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l40",
        "Total payments and refundable withholding",
        "l35 + l36",
        C_PITRES,
        &["de.pitres.l35", "de.pitres.l36"],
        |ctx| ctx.get_money("de.pitres.l35") + ctx.get_money("de.pitres.l36"),
    )?;

    money_node(
        g,
        "de.pitres.l41",
        "Balance due",
        "max(0, l33 - (l34 + l40))",
        C_PITRES,
        &["de.pitres.l33", "de.pitres.l34", "de.pitres.l40"],
        |ctx| {
            let credits_and_pay = ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40");
            (ctx.get_money("de.pitres.l33") - credits_and_pay)
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l42",
        "Overpayment",
        "max(0, (l34 + l40) - l33)",
        C_PITRES,
        &["de.pitres.l34", "de.pitres.l40", "de.pitres.l33"],
        |ctx| {
            let credits_and_pay = ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40");
            (credits_and_pay - ctx.get_money("de.pitres.l33"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.pitres.l44",
        "Applied to 2026 estimated tax",
        "min(l42, round_dollars(de.pitres.l44.apply_to_estimated_tax))",
        C_PITRES,
        &["de.pitres.l42", "de.pitres.l44.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("de.pitres.l44.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("de.pitres.l42"))
        },
    )?;

    money_node(
        g,
        "de.pitres.l46",
        "Net balance due",
        "de.pitres.l41",
        C_PITRES,
        &["de.pitres.l41"],
        |ctx| ctx.get_money("de.pitres.l41"),
    )?;

    money_node(
        g,
        "de.pitres.l47",
        "Net refund",
        "max(0, l42 - l44)",
        C_PITRES,
        &["de.pitres.l42", "de.pitres.l44"],
        |ctx| {
            (ctx.get_money("de.pitres.l42") - ctx.get_money("de.pitres.l44"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "de.summary.agi",
        "Delaware AGI summary",
        "de.pitres.l12",
        C_PITRES,
        &["de.pitres.l12"],
        |ctx| ctx.get_money("de.pitres.l12"),
    )?;

    let ref_rate_sum = p.credits.eitc_refundable_rate;
    money_node(
        g,
        "de.summary.total_tax",
        "Delaware Total Tax summary",
        "l33 if EITC is refundable (or $0); else max(0, l33 - nonrefundable l34)",
        C_PITRES,
        &["de.pitres.l33", "de.pitres.l34", "us.f1040.l27a"],
        move |ctx| {
            let bal = ctx.get_money("de.pitres.l33");
            let l34 = ctx.get_money("de.pitres.l34");
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            let ref_eitc = fed_eic.mul_rate_dollars(ref_rate_sum);
            if l34.is_zero() || ref_eitc >= bal {
                bal
            } else {
                (bal - l34).non_negative()
            }
        },
    )?;

    money_node(
        g,
        "de.summary.refund_or_owed",
        "Delaware Refund (+) or Amount Owed (-)",
        "(de.pitres.l34 + de.pitres.l40) - de.pitres.l33",
        C_PITRES,
        &["de.pitres.l34", "de.pitres.l40", "de.pitres.l33"],
        |ctx| {
            (ctx.get_money("de.pitres.l34") + ctx.get_money("de.pitres.l40"))
                - ctx.get_money("de.pitres.l33")
        },
    )
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "de.scope",
        "Delaware Tier 1 scope boundary check",
        "Guards non-full-year residency, Status 4 Combined Separate, PIT-RSA itemized, Schedule I other-state credit, Wilmington local tax, and de.unsupported.*",
        C_SCOPE,
        &[
            "de.residency",
            "de.combined_separate_elected",
            "de.itemizes_deductions",
            "de.other_state_credit_claimed",
            "de.local_tax_applicable",
            "de.unsupported.*",
            "de.estimated_payments",
            "de.pitres.l2.non_de_muni_interest",
            "de.pitres.l8b.de_529",
            "de.pitres.l8b.able",
            "de.pitres.l44.apply_to_estimated_tax",
        ],
        |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("de.residency")
                && !res.is_empty()
                && res != "full_year_resident"
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("Delaware residency {res:?} requires Form PIT-NON and is outside Tier 1 full-year resident scope"),
                    vec!["de.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("de.combined_separate_elected") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware Status 4 (Married Filing Combined Separate on PIT-RES) is outside Tier 1 scope",
                    vec!["de.combined_separate_elected".into()],
                    Some(C_PITRES.into()),
                );
            }

            if ctx.get_bool("de.itemizes_deductions") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware Form PIT-RSA itemized deductions (PIT-RES Line 20b) are outside Tier 1 scope",
                    vec!["de.itemizes_deductions".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("de.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Delaware Schedule I credit for income tax paid to another state (PIT-RES Line 28) is outside Tier 1 scope",
                    vec!["de.other_state_credit_claimed".into()],
                    Some("DE PIT-RES Instructions (2025) p.9 Line 28".into()),
                );
            }

            if ctx.get_bool("de.local_tax_applicable") {
                in_scope = false;
                ctx.emit_unsupported(
                    "City of Wilmington 1.25% Earned Income Tax is filed separately from PIT-RES and is outside Tier 1 scope",
                    vec!["de.local_tax_applicable".into()],
                    Some("DE PIT-RES Instructions (2025) p.10 Line 35; Wilmington Code § 44-101".into()),
                );
            }

            for money_id in [
                "de.estimated_payments",
                "de.pitres.l2.non_de_muni_interest",
                "de.pitres.l8b.de_529",
                "de.pitres.l8b.able",
                "de.pitres.l44.apply_to_estimated_tax",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_PITRES.into()),
                    );
                }
            }

            for (key, val) in ctx.query("de.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Delaware Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Delaware TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Delaware2025)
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
        m.register_rules(&mut graph).expect("de register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 7);
        assert_eq!(p.standard_deduction.single, Money::from_dollars(3_250));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(6_500));
        assert_eq!(
            p.personal_credits.per_exemption_credit,
            Money::from_dollars(110)
        );
        assert_eq!(p.tax_table.over_60k_base, Money::from_cents(294_350));

        let bad = PARAMS_TOML.replace("per_exemption_credit", "bad_credit");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_schedule_example_67751() {
        let p = Params::load();
        assert_eq!(
            compute_de_tax(Money::from_dollars(67_751), FilingStatus::Single, p),
            Money::from_dollars(3_455)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-single-w2.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-mfj-dependents.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-senior-retirement.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-investor-treasury.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_low_income_eitc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-low-income-eitc.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_local_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/de/de-high-earner-local-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["de.local_tax_applicable".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Delaware2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("pitres", &g), Some(true));
        assert_eq!(m.form_required("de.pitres", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("de.pitres.l46", Value::Money(Money::ZERO));
        g.set_value("de.pitres.l47", Value::Money(Money::from_dollars(150)));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 8710")),
            "expected refund PO Box 8710: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("de.pitres.l47", Value::Money(Money::ZERO));
        let cover_zero = m.export_cover(&g).expect("export cover zero");
        assert!(
            cover_zero
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 8711")),
            "expected zero-due PO Box 8711: {:?}",
            cover_zero.mailing_address
        );

        g.set_value("de.pitres.l46", Value::Money(Money::from_dollars(200)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 508")),
            "expected balance-due PO Box 508: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Delaware Division of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
