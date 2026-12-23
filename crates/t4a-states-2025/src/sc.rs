//! South Carolina tax year 2025 module (`sc` — Form SC1040 & Schedule TC-60).
//!
//! Implements Tier 1 full-year resident South Carolina individual income tax
//! (`StateTaxRegime::Progressive`: `0%` / `3%` / `6.0%` top rate via `SC1040TT` and Rate Schedule
//! subtraction constant `$642`), starting from Federal Taxable Income (`SC1040 Line 1`) with
//! Dec. 31, 2024 IRC nonconformity addbacks per `SC Information Letter #26-4 (Revised)`
//! (OBBBA basic standard deduction increment, QBI `§ 199A`, Federal Schedule 1-A deductions, and
//! non-SC municipal bond interest), subtractions (`44%` net capital gain deduction, U.S.
//! obligation interest, 100% Social Security, `$3,000`/`$10,000` retirement & `$15,000` age 65+
//! deductions with military retirement offset, negative FTI, `$4,930` dependent and under-age-6
//! exemptions), nonrefundable credits (`7%` Child & Dependent Care, `0.7%` Two Wage Earner
//! Credit, `125%` `TC-60` SC EITC), consumer use tax, withholding, and `sc.scope` boundaries.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The South Carolina TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/sc.toml");

const C_SC1040: &str = "SC1040 (2025) pp.1-3; SC1040 Instructions (2025) pp.2-19";
const C_TAX: &str = "SC1040TT (2025, rev. 6/17/25) pp.1-4; S.C. Code § 12-6-510(B)";
const C_CONFORMITY: &str =
    "SC Information Letter #26-4 (Revised, 2026-01-30) pp.1-2; S.C. Code § 12-6-40(A)(1)(a)";
const C_SUBTRACTIONS: &str =
    "SC1040 Instructions (2025) pp.6-14; S.C. Code §§ 12-6-1140, 12-6-1150, 12-6-1160, 12-6-1170";
const C_CREDITS: &str = "SC1040 Instructions (2025) pp.15-16; SC Sch. TC-60 (2025); S.C. Code §§ 12-6-3330, 12-6-3380, 12-6-3632";
const C_PAYMENTS: &str = "SC1040 (2025) p.3, Lines 16-34; SC1040 Instructions (2025) pp.17-20";
const C_SCOPE: &str =
    "SC1040 (2025); SC1040 Instructions (2025); Schedule NR (2025); Form SC1040TC (2025)";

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
pub struct ByStatusMoney {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl ByStatusMoney {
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
pub struct ConformityParams {
    pub source: String,
    pub note: String,
    pub irc_conformity_date: String,
    pub pre_obbba_basic_std_deduction: ByStatusMoney,
    pub obbba_std_deduction_increment: ByStatusMoney,
    pub pre_obbba_salt_cap: ByStatusMoney,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsAndDeductionsParams {
    pub source: String,
    pub note: String,
    pub dependent_exemption: Money,
    pub under_age_6_deduction: Money,
    pub under_age_6_born_on_or_after: String,
    pub age_65_born_before: String,
    pub retirement_deduction_under_65: Money,
    pub retirement_deduction_65_plus: Money,
    pub age_65_deduction: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub net_capital_gain_deduction_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub child_care_rate: Rate,
    pub child_care_max_one: Money,
    pub child_care_max_two_plus: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub two_wage_earner_rate: Rate,
    pub two_wage_earner_earned_cap: Money,
    pub two_wage_earner_max_credit: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_rate: Rate,
}

/// Verified TY2025 South Carolina tax parameters from `params/sc.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub conformity: ConformityParams,
    pub exemptions_and_deductions: ExemptionsAndDeductionsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/sc.toml"))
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

fn is_born_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid parameter cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob < cutoff)
}

fn count_under_6_dependents(ctx: &EvalContext, born_on_or_after_str: &str) -> i64 {
    let total = ctx.get_integer("us.dependents.count").max(0);
    if total == 0 {
        return 0;
    }
    let cutoff: Date = born_on_or_after_str
        .parse()
        .expect("valid under-age-6 cutoff date");
    let mut under_6 = 0i64;
    let mut matched = 0i64;

    for i in 0..4usize {
        let is_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.lived"));
        if is_dep && let Some(dob) = ctx.get_date(&format!("us.person.{i}.dob")) {
            if dob >= cutoff {
                under_6 += 1;
            }
            matched += 1;
        }
    }

    if matched < total {
        for (id, val) in ctx.query("us.person.*.dob") {
            if matched >= total {
                break;
            }
            let idx_opt = id
                .strip_prefix("us.person.")
                .and_then(|rest| rest.strip_suffix(".dob"))
                .and_then(|s| s.parse::<usize>().ok());
            if let Some(idx) = idx_opt {
                if idx < 4
                    && (ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.ctc"))
                        || ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.odc"))
                        || ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.lived")))
                {
                    continue;
                }
                if let Some(dob) = val.as_date() {
                    if dob >= cutoff {
                        under_6 += 1;
                    }
                    matched += 1;
                }
            }
        }
    }

    under_6
}

fn qualified_retirement_for_person(ctx: &EvalContext, person: &str) -> Money {
    let override_id = format!("sc.retirement.{person}_qualified");
    if !ctx.get(&override_id).is_absent() {
        return ctx.get_money(&override_id).non_negative().round_dollars();
    }

    let mut sum = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        // Exclude premature distributions (code 1) and disability (code 3) per SC1040Instr pp.8-9.
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        let upper = code.to_ascii_uppercase();
        if upper.contains('1') || upper.contains('3') {
            continue;
        }
        let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
            ctx.get_money(&format!("{base}.box2a"))
        } else {
            ctx.get_money(&format!("{base}.box1"))
        };
        sum += amt.non_negative();
    }
    sum.round_dollars()
}

fn qualified_earned_income(ctx: &EvalContext, person: &str) -> Money {
    let override_id = format!("sc.two_wage.{person}_earned");
    if !ctx.get(&override_id).is_absent() {
        return ctx.get_money(&override_id).non_negative().round_dollars();
    }

    let mut wages = Money::ZERO;
    for (id, val) in ctx.query("us.w2.*.box1") {
        let Some(prefix) = id.strip_suffix(".box1") else {
            continue;
        };
        let owner = ctx
            .get_str(&format!("{prefix}.owner"))
            .unwrap_or("taxpayer");
        if owner == person {
            wages += val.as_money().unwrap_or(Money::ZERO).non_negative();
        }
    }

    let mut net_se = Money::ZERO;
    for idx in 0..5usize {
        let owner = ctx
            .get_str(&format!("us.schc.{idx}.owner"))
            .unwrap_or("taxpayer");
        if owner == person {
            net_se += ctx.get_money(&format!("us.schc.{idx}.l31"));
        }
    }
    let se_ded = ctx
        .get_money(&format!("us.schse.{person}.l13"))
        .non_negative();

    (wages + net_se - se_ded).non_negative().round_dollars()
}

/// Evaluates `SC1040TT` (`$50` intervals `< $7,000`, `$100` intervals `$7,000-$99,999`)
/// and the Rate Schedule (`$100,000+`).
fn compute_sc_tax(taxable: Money, brackets: &[Bracket]) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let seven_k = Money::from_dollars(7_000);
    let hundred_k = Money::from_dollars(100_000);
    if taxable < seven_k {
        let bin_cents = 5_000i64; // $50
        let floor_cents = (taxable.cents() / bin_cents) * bin_cents;
        let midpoint = Money::from_cents(floor_cents + 2_500);
        eval_brackets(midpoint, brackets).round_dollars()
    } else if taxable < hundred_k {
        let bin_cents = 10_000i64; // $100
        let floor_cents = (taxable.cents() / bin_cents) * bin_cents;
        let midpoint = Money::from_cents(floor_cents + 5_000);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(taxable, brackets).round_dollars()
    }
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

/// South Carolina TY2025 [`StateModule`] (`Form SC1040`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SouthCarolina2025;

impl StateModule for SouthCarolina2025 {
    fn state_code(&self) -> &str {
        "sc"
    }

    fn display_name(&self) -> &str {
        "South Carolina"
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
        Some("sc.sc1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "sc.sc1040",
                "Form SC1040 — South Carolina Individual Income Tax Return",
            ),
            StateFormMeta::new("sc.tc60", "Schedule TC-60 — Earned Income Tax Credit"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("sc.summary.total_tax".into()),
            refund_or_owed_line: Some("sc.summary.refund_or_owed".into()),
            agi_line: Some("sc.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        match form {
            "sc1040" | "sc.sc1040" => Some(true),
            "tc60" | "sc.tc60" => Some(
                graph
                    .get_value("sc.sc1040.l13")
                    .as_money()
                    .unwrap_or(Money::ZERO)
                    > Money::ZERO,
            ),
            _ => None,
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        graph.register_batch(|g| {
            register_header_and_additions(g, p)?;
            register_subtractions(g, p)?;
            register_tax_credits_payments(g, p)?;
            register_scope(g, p)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "sc", "South Carolina", C_SC1040, false);

        for (fact, kind, label, help, cite, mfj_only) in [
            (
                "sc.extension_payment",
                QuestionKind::Money,
                "South Carolina extension payment (SC4868)",
                "Amount paid with South Carolina extension request (SC1040 Line 18).",
                C_PAYMENTS,
                false,
            ),
            (
                "sc.muni_interest_non_sc",
                QuestionKind::Money,
                "Non-South Carolina municipal bond interest",
                "Interest from obligations of states or political subdivisions other than South Carolina (SC1040 Line d).",
                C_SC1040,
                false,
            ),
            (
                "sc.use_tax",
                QuestionKind::Money,
                "South Carolina consumer use tax",
                "Use tax due on out-of-state purchases where SC sales/use tax was not collected (SC1040 Line 26).",
                C_PAYMENTS,
                false,
            ),
            (
                "sc.retirement.taxpayer_qualified",
                QuestionKind::Money,
                "Taxpayer SC qualified retirement income",
                "Optional override for taxpayer qualified retirement income (IRC §§ 401/403/408/457 or public plans, non-premature, non-disability; SC1040 Line p-1).",
                C_SUBTRACTIONS,
                false,
            ),
            (
                "sc.retirement.spouse_qualified",
                QuestionKind::Money,
                "Spouse SC qualified retirement income",
                "Optional override for spouse qualified retirement income (SC1040 Line p-2).",
                C_SUBTRACTIONS,
                true,
            ),
            (
                "sc.military_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer military retirement deduction",
                "Taxable military retirement income included in federal taxable income (SC1040 Line p-4; reduces Line p-1 cap dollar-for-dollar).",
                C_SUBTRACTIONS,
                false,
            ),
            (
                "sc.military_retirement.spouse",
                QuestionKind::Money,
                "Spouse military retirement deduction",
                "Spouse taxable military retirement income included in federal taxable income (SC1040 Line p-5; reduces Line p-2 cap dollar-for-dollar).",
                C_SUBTRACTIONS,
                true,
            ),
            (
                "sc.two_wage.taxpayer_earned",
                QuestionKind::Money,
                "Taxpayer SC qualified earned income (Two Wage Earner Credit)",
                "Optional override for taxpayer SC qualified earned income used on SC1040 Line 12.",
                C_CREDITS,
                true,
            ),
            (
                "sc.two_wage.spouse_earned",
                QuestionKind::Money,
                "Spouse SC qualified earned income (Two Wage Earner Credit)",
                "Optional override for spouse SC qualified earned income used on SC1040 Line 12.",
                C_CREDITS,
                true,
            ),
            (
                "sc.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 South Carolina estimated tax",
                "Amount of overpayment credited to 2026 South Carolina estimated tax (SC1040 Line 27).",
                C_PAYMENTS,
                false,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "sc", label)
                .with_help(help)
                .with_citation(cite);
            if mfj_only {
                q = q.with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"));
            }
            registry.register_question(q);
        }
    }
}

fn register_header_and_additions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let under_6_cutoff = p
        .exemptions_and_deductions
        .under_age_6_born_on_or_after
        .clone();
    node(
        g,
        "sc.sc1040.header.under_6",
        "Dependents under age 6 on Dec 31, 2025",
        "Count of claimed federal dependents born on or after 2020-01-01",
        C_SC1040,
        &[
            "us.dependents.count",
            "us.person.*.dob",
            "us.f1040.l0.dependent.**",
        ],
        move |ctx| Value::Integer(count_under_6_dependents(ctx, &under_6_cutoff)),
    )?;

    let age_65_cutoff = p.exemptions_and_deductions.age_65_born_before.clone();
    node(
        g,
        "sc.sc1040.header.age_65_plus",
        "Taxpayers age 65 or older on Dec 31, 2025",
        "Count of taxpayer (and spouse if MFJ) born before 1961-01-02",
        C_SC1040,
        &["us.filing_status", "us.taxpayer.dob", "us.spouse.dob"],
        move |ctx| {
            let mut count = i64::from(is_born_before(ctx, "us.taxpayer.dob", &age_65_cutoff));
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                count += i64::from(is_born_before(ctx, "us.spouse.dob", &age_65_cutoff));
            }
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "sc.sc1040.header.dependents",
        "Number of dependents claimed on federal return",
        "us.dependents.count",
        C_SC1040,
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;

    money_node(
        g,
        "sc.sc1040.l1",
        "Federal taxable income",
        "max(0, us.f1040.l15)",
        C_SC1040,
        &["us.f1040.l15"],
        |ctx| ctx.get_money("us.f1040.l15").non_negative().round_dollars(),
    )?;

    let pre_salt_cap = p.conformity.pre_obbba_salt_cap.clone();
    money_node(
        g,
        "sc.sc1040.la",
        "State tax addback (if itemizing federally)",
        "If itemizing: min(max(0, scha.l17 - fed_std_ded), scha.l5a, max(0, pre_obbba_salt_cap - (scha.l5b + scha.l5c)))",
        C_SC1040,
        &[
            "us.f1040.itemizes",
            "us.filing_status",
            "us.scha.l17",
            "us.std_deduction.total",
            "us.scha.l5a",
            "us.scha.l5b",
            "us.scha.l5c",
        ],
        move |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let excess_over_std = (ctx.get_money("us.scha.l17")
                - ctx.get_money("us.std_deduction.total"))
            .non_negative();
            let state_income_tax = ctx.get_money("us.scha.l5a").non_negative();
            let prop_taxes =
                (ctx.get_money("us.scha.l5b") + ctx.get_money("us.scha.l5c")).non_negative();
            let salt_cap = pre_salt_cap.for_status(status);
            let cap_room = (salt_cap - prop_taxes).non_negative();
            excess_over_std
                .min(state_income_tax)
                .min(cap_room)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.lb",
        "Out-of-state losses",
        "$0 in Tier 1",
        C_SC1040,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "sc.sc1040.lc",
        "Expenses related to National Guard/Reserve income",
        "$0 in Tier 1",
        C_SC1040,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "sc.sc1040.ld",
        "Non-South Carolina municipal bond interest",
        "round_dollars(sc.muni_interest_non_sc)",
        C_SC1040,
        &["sc.muni_interest_non_sc"],
        |ctx| {
            ctx.get_money("sc.muni_interest_non_sc")
                .non_negative()
                .round_dollars()
        },
    )?;

    let pre_basic = p.conformity.pre_obbba_basic_std_deduction.clone();
    let inc_basic = p.conformity.obbba_std_deduction_increment.clone();
    money_node(
        g,
        "sc.sc1040.le",
        "Other additions to income (IL #26-4 nonconformity)",
        "us.f1040.l13a (QBI) + us.f1040.l13b (Sch 1-A) + OBBBA basic standard deduction increment",
        C_CONFORMITY,
        &[
            "us.f1040.l13a",
            "us.f1040.l13b",
            "us.f1040.itemizes",
            "us.filing_status",
            "us.std_ded.basic_amount",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.f1040.ws.std_ded_dep.l4a",
        ],
        move |ctx| {
            let qbi = ctx.get_money("us.f1040.l13a").non_negative();
            let sch1a = ctx.get_money("us.f1040.l13b").non_negative();
            let std_inc = if ctx.get_bool("us.f1040.itemizes") {
                Money::ZERO
            } else {
                let status = FilingStatus::from_ctx(ctx);
                let pre = pre_basic.for_status(status);
                let max_inc = inc_basic.for_status(status);
                let is_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                    || (status == FilingStatus::Mfj
                        && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
                let fed_basic = if is_dep {
                    ctx.get_money("us.f1040.ws.std_ded_dep.l4a")
                } else {
                    ctx.get_money("us.std_ded.basic_amount")
                };
                (fed_basic - pre).non_negative().min(max_inc)
            };
            (qbi + sch1a + std_inc).round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l2",
        "Total additions",
        "la + lb + lc + ld + le",
        C_SC1040,
        &[
            "sc.sc1040.la",
            "sc.sc1040.lb",
            "sc.sc1040.lc",
            "sc.sc1040.ld",
            "sc.sc1040.le",
        ],
        |ctx| {
            ctx.get_money("sc.sc1040.la")
                + ctx.get_money("sc.sc1040.lb")
                + ctx.get_money("sc.sc1040.lc")
                + ctx.get_money("sc.sc1040.ld")
                + ctx.get_money("sc.sc1040.le")
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l3",
        "Federal taxable income plus additions",
        "l1 + l2",
        C_SC1040,
        &["sc.sc1040.l1", "sc.sc1040.l2"],
        |ctx| ctx.get_money("sc.sc1040.l1") + ctx.get_money("sc.sc1040.l2"),
    )
}

fn register_subtractions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let ed = &p.exemptions_and_deductions;

    money_node(
        g,
        "sc.sc1040.lf",
        "State income tax refund",
        "round_dollars(us.sch1.l1)",
        C_SUBTRACTIONS,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    let cg_rate = ed.net_capital_gain_deduction_rate;
    money_node(
        g,
        "sc.sc1040.li",
        "44% of net capital gain",
        "round_dollars(max(0, net_ltcg - max(0, -net_stcg)) * 44%)",
        C_SUBTRACTIONS,
        &["us.schd.l15", "us.schd.l7", "us.1099-div.*.box2a"],
        move |ctx| {
            let ltcg = if !ctx.get("us.schd.l15").is_absent() {
                ctx.get_money("us.schd.l15")
            } else {
                ctx.sum_money("us.1099-div.*.box2a")
            };
            let st_loss = (-ctx.get_money("us.schd.l7")).non_negative();
            let net_cap = (ltcg - st_loss).non_negative();
            net_cap.mul_rate_dollars(cg_rate)
        },
    )?;

    money_node(
        g,
        "sc.sc1040.lm",
        "Interest from U.S. government obligations",
        "round_dollars(sum(us.1099-int.*.box3))",
        C_SUBTRACTIONS,
        &["us.1099-int.*.box3"],
        |ctx| {
            ctx.sum_money("us.1099-int.*.box3")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.lo",
        "Social Security / Railroad Retirement benefits taxed federally",
        "round_dollars(us.f1040.l6b)",
        C_SUBTRACTIONS,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "sc.sc1040.lp4",
        "Military retirement deduction (taxpayer)",
        "round_dollars(sc.military_retirement.taxpayer)",
        C_SUBTRACTIONS,
        &["sc.military_retirement.taxpayer"],
        |ctx| {
            ctx.get_money("sc.military_retirement.taxpayer")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.lp5",
        "Military retirement deduction (spouse)",
        "round_dollars(sc.military_retirement.spouse) if MFJ else $0",
        C_SUBTRACTIONS,
        &["us.filing_status", "sc.military_retirement.spouse"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            ctx.get_money("sc.military_retirement.spouse")
                .non_negative()
                .round_dollars()
        },
    )?;

    let ret_u65 = ed.retirement_deduction_under_65;
    let ret_65 = ed.retirement_deduction_65_plus;
    let age_65_cutoff_tp = ed.age_65_born_before.clone();
    money_node(
        g,
        "sc.sc1040.lp1",
        "Retirement deduction (taxpayer)",
        "min(max(0, age_cap_tp - lp4), tp_qualified_retirement)",
        C_SUBTRACTIONS,
        &[
            "us.taxpayer.dob",
            "sc.sc1040.lp4",
            "sc.retirement.taxpayer_qualified",
            "us.1099-r.*.**",
        ],
        move |ctx| {
            let cap = if is_born_before(ctx, "us.taxpayer.dob", &age_65_cutoff_tp) {
                ret_65
            } else {
                ret_u65
            };
            let room = (cap - ctx.get_money("sc.sc1040.lp4")).non_negative();
            let qual = qualified_retirement_for_person(ctx, "taxpayer");
            room.min(qual).round_dollars()
        },
    )?;

    let age_65_cutoff_sp = ed.age_65_born_before.clone();
    money_node(
        g,
        "sc.sc1040.lp2",
        "Retirement deduction (spouse)",
        "If MFJ: min(max(0, age_cap_sp - lp5), sp_qualified_retirement); else $0",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "sc.sc1040.lp5",
            "sc.retirement.spouse_qualified",
            "us.1099-r.*.**",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let cap = if is_born_before(ctx, "us.spouse.dob", &age_65_cutoff_sp) {
                ret_65
            } else {
                ret_u65
            };
            let room = (cap - ctx.get_money("sc.sc1040.lp5")).non_negative();
            let qual = qualified_retirement_for_person(ctx, "spouse");
            room.min(qual).round_dollars()
        },
    )?;

    let age_65_ded = ed.age_65_deduction;
    let cutoff_q1 = ed.age_65_born_before.clone();
    money_node(
        g,
        "sc.sc1040.lq1",
        "Age 65 and older deduction (taxpayer)",
        "If taxpayer age 65+: max(0, $15,000 - lp1 - lp4); else $0",
        C_SUBTRACTIONS,
        &["us.taxpayer.dob", "sc.sc1040.lp1", "sc.sc1040.lp4"],
        move |ctx| {
            if !is_born_before(ctx, "us.taxpayer.dob", &cutoff_q1) {
                return Money::ZERO;
            }
            (age_65_ded - ctx.get_money("sc.sc1040.lp1") - ctx.get_money("sc.sc1040.lp4"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let cutoff_q2 = ed.age_65_born_before.clone();
    money_node(
        g,
        "sc.sc1040.lq2",
        "Age 65 and older deduction (spouse)",
        "If MFJ and spouse age 65+: max(0, $15,000 - lp2 - lp5); else $0",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "sc.sc1040.lp2",
            "sc.sc1040.lp5",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj
                || !is_born_before(ctx, "us.spouse.dob", &cutoff_q2)
            {
                return Money::ZERO;
            }
            (age_65_ded - ctx.get_money("sc.sc1040.lp2") - ctx.get_money("sc.sc1040.lp5"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.lr",
        "Negative amount of federal taxable income",
        "max(0, us.f1040.l14 - us.f1040.l11b)",
        C_SUBTRACTIONS,
        &["us.f1040.l14", "us.f1040.l11b"],
        |ctx| {
            (ctx.get_money("us.f1040.l14") - ctx.get_money("us.f1040.l11b"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let under_6_amt = ed.under_age_6_deduction;
    money_node(
        g,
        "sc.sc1040.lt",
        "Dependents under age 6 deduction",
        "header.under_6 * $4,930",
        C_SUBTRACTIONS,
        &["sc.sc1040.header.under_6"],
        move |ctx| {
            mul_money_i64(under_6_amt, ctx.get_integer("sc.sc1040.header.under_6")).round_dollars()
        },
    )?;

    let dep_amt = ed.dependent_exemption;
    money_node(
        g,
        "sc.sc1040.lw",
        "South Carolina Dependent Exemption",
        "header.dependents * $4,930",
        C_SUBTRACTIONS,
        &["sc.sc1040.header.dependents"],
        move |ctx| {
            mul_money_i64(dep_amt, ctx.get_integer("sc.sc1040.header.dependents")).round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l4",
        "Total subtractions",
        "lf + li + lm + lo + lp1 + lp2 + lp4 + lp5 + lq1 + lq2 + lr + lt + lw",
        C_SC1040,
        &[
            "sc.sc1040.lf",
            "sc.sc1040.li",
            "sc.sc1040.lm",
            "sc.sc1040.lo",
            "sc.sc1040.lp1",
            "sc.sc1040.lp2",
            "sc.sc1040.lp4",
            "sc.sc1040.lp5",
            "sc.sc1040.lq1",
            "sc.sc1040.lq2",
            "sc.sc1040.lr",
            "sc.sc1040.lt",
            "sc.sc1040.lw",
        ],
        |ctx| {
            [
                "sc.sc1040.lf",
                "sc.sc1040.li",
                "sc.sc1040.lm",
                "sc.sc1040.lo",
                "sc.sc1040.lp1",
                "sc.sc1040.lp2",
                "sc.sc1040.lp4",
                "sc.sc1040.lp5",
                "sc.sc1040.lq1",
                "sc.sc1040.lq2",
                "sc.sc1040.lr",
                "sc.sc1040.lt",
                "sc.sc1040.lw",
            ]
            .into_iter()
            .map(|id| ctx.get_money(id))
            .sum::<Money>()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l5",
        "South Carolina Income Subject to Tax",
        "max(0, l3 - l4)",
        C_SC1040,
        &["sc.sc1040.l3", "sc.sc1040.l4"],
        |ctx| {
            (ctx.get_money("sc.sc1040.l3") - ctx.get_money("sc.sc1040.l4"))
                .non_negative()
                .round_dollars()
        },
    )
}

fn register_tax_credits_payments(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let brackets = p.tax_brackets.clone();
    money_node(
        g,
        "sc.sc1040.l6",
        "Tax on South Carolina Income Subject to Tax",
        "SC1040TT (< $100,000) / Rate Schedule ($100,000+): 0% / 3% / 6.0%",
        C_TAX,
        &["us.filing_status", "sc.sc1040.l5"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("sc.sc1040.l5");
            compute_sc_tax(taxable, brackets.for_status(status))
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l10",
        "Total South Carolina Tax",
        "sc.sc1040.l6 (Lines 7-9 are $0 in Tier 1)",
        C_SC1040,
        &["sc.sc1040.l6"],
        |ctx| ctx.get_money("sc.sc1040.l6"),
    )?;

    let cc_rate = p.credits.child_care_rate;
    let cc_one = p.credits.child_care_max_one;
    let cc_two = p.credits.child_care_max_two_plus;
    money_node(
        g,
        "sc.sc1040.l11",
        "Child and Dependent Care Credit",
        "If not MFS: min(round_dollars(us.f2441.l6 * 7%), $210 or $420); else $0",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.f2441.l6",
            "us.f2441.qualifying_persons_count",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                return Money::ZERO;
            }
            let qp = ctx.get_integer("us.f2441.qualifying_persons_count");
            if qp <= 0 {
                return Money::ZERO;
            }
            let cap = if qp == 1 { cc_one } else { cc_two };
            ctx.get_money("us.f2441.l6")
                .non_negative()
                .mul_rate_dollars(cc_rate)
                .min(cap)
        },
    )?;

    let tw_rate = p.credits.two_wage_earner_rate;
    let tw_earned_cap = p.credits.two_wage_earner_earned_cap;
    let tw_max = p.credits.two_wage_earner_max_credit;
    money_node(
        g,
        "sc.sc1040.l12",
        "Two Wage Earner Credit",
        "If MFJ and both spouses have positive earned income: min($350, round_dollars(min($50,000, min(tp, sp)) * 0.7%))",
        C_CREDITS,
        &[
            "us.filing_status",
            "sc.two_wage.taxpayer_earned",
            "sc.two_wage.spouse_earned",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
            "us.schc.0.owner",
            "us.schc.1.owner",
            "us.schc.2.owner",
            "us.schc.3.owner",
            "us.schc.4.owner",
            "us.schse.taxpayer.l13",
            "us.schse.spouse.l13",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let tp = qualified_earned_income(ctx, "taxpayer");
            let sp = qualified_earned_income(ctx, "spouse");
            if tp <= Money::ZERO || sp <= Money::ZERO {
                return Money::ZERO;
            }
            tp.min(sp)
                .min(tw_earned_cap)
                .mul_rate_dollars(tw_rate)
                .min(tw_max)
        },
    )?;

    let eitc_rate = p.credits.eitc_rate;
    money_node(
        g,
        "sc.sc1040.l13",
        "Other nonrefundable credits (TC-60 SC EITC)",
        "125% of federal EIC (us.f1040.l27a) for full-year residents",
        C_CREDITS,
        &["sc.residency", "us.f1040.l27a"],
        move |ctx| {
            let res = ctx.get_str("sc.residency").unwrap_or("full_year_resident");
            if !res.is_empty() && res != "full_year_resident" {
                return Money::ZERO;
            }
            ctx.get_money("us.f1040.l27a")
                .non_negative()
                .mul_rate_dollars(eitc_rate)
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l14",
        "Total nonrefundable credits",
        "l11 + l12 + l13",
        C_SC1040,
        &["sc.sc1040.l11", "sc.sc1040.l12", "sc.sc1040.l13"],
        |ctx| {
            ctx.get_money("sc.sc1040.l11")
                + ctx.get_money("sc.sc1040.l12")
                + ctx.get_money("sc.sc1040.l13")
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l15",
        "Tax after nonrefundable credits",
        "max(0, l10 - l14)",
        C_SC1040,
        &["sc.sc1040.l10", "sc.sc1040.l14"],
        |ctx| {
            (ctx.get_money("sc.sc1040.l10") - ctx.get_money("sc.sc1040.l14"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l16",
        "South Carolina income tax withheld from wages",
        "round_dollars(sum_state_w2_withholding(\"SC\"))",
        C_PAYMENTS,
        STATE_W2_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_w2_withholding(ctx, "SC")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l17",
        "2025 Estimated Tax payments",
        "round_dollars(sc.estimated_payments)",
        C_PAYMENTS,
        &["sc.estimated_payments"],
        |ctx| {
            ctx.get_money("sc.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l18",
        "Amount paid with extension",
        "round_dollars(sc.extension_payment)",
        C_PAYMENTS,
        &["sc.extension_payment"],
        |ctx| {
            ctx.get_money("sc.extension_payment")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l20",
        "Other South Carolina withholding (1099 / W-2G)",
        "round_dollars(sum_state_1099_withholding(\"SC\"))",
        C_PAYMENTS,
        STATE_1099_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_1099_withholding(ctx, "SC")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l23",
        "Total payments",
        "l16 + l17 + l18 + l20",
        C_PAYMENTS,
        &[
            "sc.sc1040.l16",
            "sc.sc1040.l17",
            "sc.sc1040.l18",
            "sc.sc1040.l20",
        ],
        |ctx| {
            ctx.get_money("sc.sc1040.l16")
                + ctx.get_money("sc.sc1040.l17")
                + ctx.get_money("sc.sc1040.l18")
                + ctx.get_money("sc.sc1040.l20")
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l24",
        "Overpayment",
        "max(0, l23 - l15)",
        C_PAYMENTS,
        &["sc.sc1040.l23", "sc.sc1040.l15"],
        |ctx| {
            (ctx.get_money("sc.sc1040.l23") - ctx.get_money("sc.sc1040.l15"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l25",
        "Amount due",
        "max(0, l15 - l23)",
        C_PAYMENTS,
        &["sc.sc1040.l15", "sc.sc1040.l23"],
        |ctx| {
            (ctx.get_money("sc.sc1040.l15") - ctx.get_money("sc.sc1040.l23"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l26",
        "South Carolina Use Tax",
        "round_dollars(sc.use_tax)",
        C_PAYMENTS,
        &["sc.use_tax"],
        |ctx| ctx.get_money("sc.use_tax").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "sc.sc1040.l27",
        "Overpayment applied to 2026 estimated tax",
        "min(l24, round_dollars(sc.apply_to_estimated_tax))",
        C_PAYMENTS,
        &["sc.sc1040.l24", "sc.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("sc.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("sc.sc1040.l24"))
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l29",
        "Total Use Tax and Estimated Tax Credit",
        "l26 + l27",
        C_PAYMENTS,
        &["sc.sc1040.l26", "sc.sc1040.l27"],
        |ctx| ctx.get_money("sc.sc1040.l26") + ctx.get_money("sc.sc1040.l27"),
    )?;

    money_node(
        g,
        "sc.sc1040.l30",
        "Refund",
        "max(0, l24 - l29)",
        C_PAYMENTS,
        &["sc.sc1040.l24", "sc.sc1040.l29"],
        |ctx| {
            (ctx.get_money("sc.sc1040.l24") - ctx.get_money("sc.sc1040.l29"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l31",
        "Tax due",
        "l25 + l29 if l25 > 0 else max(0, l29 - l24)",
        C_PAYMENTS,
        &["sc.sc1040.l25", "sc.sc1040.l24", "sc.sc1040.l29"],
        |ctx| {
            let l25 = ctx.get_money("sc.sc1040.l25");
            let l29 = ctx.get_money("sc.sc1040.l29");
            if l25 > Money::ZERO {
                l25 + l29
            } else {
                (l29 - ctx.get_money("sc.sc1040.l24")).non_negative()
            }
        },
    )?;

    money_node(
        g,
        "sc.sc1040.l34",
        "Balance due",
        "sc.sc1040.l31",
        C_PAYMENTS,
        &["sc.sc1040.l31"],
        |ctx| ctx.get_money("sc.sc1040.l31"),
    )?;

    money_node(
        g,
        "sc.summary.agi",
        "South Carolina AGI summary",
        "us.f1040.l11b (or us.f1040.l11a)",
        C_SC1040,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            }
        },
    )?;

    money_node(
        g,
        "sc.summary.total_tax",
        "South Carolina Total Tax summary",
        "sc.sc1040.l15 + sc.sc1040.l26",
        C_PAYMENTS,
        &["sc.sc1040.l15", "sc.sc1040.l26"],
        |ctx| ctx.get_money("sc.sc1040.l15") + ctx.get_money("sc.sc1040.l26"),
    )?;

    money_node(
        g,
        "sc.summary.refund_or_owed",
        "South Carolina Refund (+) or Amount Owed (-)",
        "sc.sc1040.l23 - (sc.sc1040.l15 + sc.sc1040.l26)",
        C_PAYMENTS,
        &["sc.sc1040.l23", "sc.sc1040.l15", "sc.sc1040.l26"],
        |ctx| {
            ctx.get_money("sc.sc1040.l23")
                - (ctx.get_money("sc.sc1040.l15") + ctx.get_money("sc.sc1040.l26"))
        },
    )
}

fn register_scope(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let pre_salt_cap = p.conformity.pre_obbba_salt_cap.clone();
    node(
        g,
        "sc.scope",
        "South Carolina Tier 1 scope boundary check",
        "Guards non-full-year residency, other-state credit (SC1040TC), IL #26-4 SALT excess, and sc.unsupported.*",
        C_SCOPE,
        &[
            "sc.residency",
            "sc.other_state_credit_claimed",
            "sc.unsupported.*",
            "us.f1040.itemizes",
            "us.filing_status",
            "us.scha.l5d",
            "sc.estimated_payments",
            "sc.extension_payment",
            "sc.muni_interest_non_sc",
            "sc.use_tax",
            "sc.apply_to_estimated_tax",
            "sc.military_retirement.taxpayer",
            "sc.military_retirement.spouse",
            "sc.retirement.taxpayer_qualified",
            "sc.retirement.spouse_qualified",
        ],
        move |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("sc.residency")
                && !res.is_empty()
                && res != "full_year_resident"
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("South Carolina residency {res:?} requires Schedule NR and is outside Tier 1 full-year resident scope"),
                    vec!["sc.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("sc.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "South Carolina credit for income taxes paid to another state (Form SC1040TC) is outside Tier 1 scope",
                    vec!["sc.other_state_credit_claimed".into()],
                    Some("SC1040 Instructions (2025) p.16, Line 13; Form SC1040TC (2025)".into()),
                );
            }

            if ctx.get_bool("us.f1040.itemizes") {
                let status = FilingStatus::from_ctx(ctx);
                let cap = pre_salt_cap.for_status(status);
                if ctx.get_money("us.scha.l5d") > cap {
                    in_scope = false;
                    ctx.emit_unsupported(
                        "South Carolina itemized SALT exceeding pre-OBBBA $10,000 ($5,000 MFS) cap under IL #26-4 is outside Tier 1 scope",
                        vec!["sc.obbba_itemized_salt".into()],
                        Some(C_CONFORMITY.into()),
                    );
                }
            }

            for money_id in [
                "sc.estimated_payments",
                "sc.extension_payment",
                "sc.muni_interest_non_sc",
                "sc.use_tax",
                "sc.apply_to_estimated_tax",
                "sc.military_retirement.taxpayer",
                "sc.military_retirement.spouse",
                "sc.retirement.taxpayer_qualified",
                "sc.retirement.spouse_qualified",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_SC1040.into()),
                    );
                }
            }

            for (key, val) in ctx.query("sc.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported South Carolina Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the South Carolina TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(SouthCarolina2025)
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
        m.register_rules(&mut graph).expect("sc register_rules");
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
        assert_eq!(p.tax_brackets.single.len(), 3);
        assert_eq!(
            p.exemptions_and_deductions.dependent_exemption,
            Money::from_dollars(4_930)
        );
        assert_eq!(p.credits.eitc_rate, Rate::percent("125").unwrap());

        let bad = PARAMS_TOML.replace("dependent_exemption", "dep_exemption");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/sc/sc-single-w2.toml"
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
            "../../../fixtures/states/2025/sc/sc-mfj-dependents.toml"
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
            "../../../fixtures/states/2025/sc/sc-senior-retirement.toml"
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
            "../../../fixtures/states/2025/sc/sc-investor-treasury.toml"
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
    fn fixture_high_earner_rate_schedule() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/sc/sc-high-earner-rate-schedule.toml"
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
    fn fixture_other_state_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/sc/sc-other-state-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["sc.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn eitc_child_care_military_offset_and_itemized_salt_boundary() {
        let m = module();

        // 1. TC-60 EITC (125% of federal EIC) and Child & Dependent Care Credit (7%, max $210)
        let mut g = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut interview).unwrap();
        m.register_rules(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 5, 1)));
        g.set_value("us.taxpayer.ssn_valid_for_eic", Value::Bool(true));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(false));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(15_000)));
        g.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.person.0.relationship", Value::Text("daughter".into()));
        g.set_value("us.person.0.dob", Value::Date(Date::new(2022, 3, 1)));
        g.set_value("us.person.0.citizenship", Value::Text("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.ssn_valid_for_eic", Value::Bool(true));
        g.set_value("us.person.0.eic_home_in_us_confirmed", Value::Bool(true));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
        g.set_value(
            "us.dcare.expenses_paid_2025",
            Value::Money(Money::from_dollars(3_500)),
        );
        g.set_value("sc.residency", Value::Enum("full_year_resident".into()));
        g.recompute_all();

        // 7% of $3,000 capped allowable expenses = $210
        assert_eq!(
            g.get_value("sc.sc1040.l11").as_money(),
            Some(Money::from_dollars(210))
        );
        let fed_eic = g.get_value("us.f1040.l27a").as_money().unwrap();
        assert!(fed_eic > Money::ZERO);
        assert_eq!(
            g.get_value("sc.sc1040.l13").as_money(),
            Some(fed_eic.mul_rate_dollars(Rate::percent("125").unwrap()))
        );

        // 2. Military retirement offsets Line p-1 and Line q-1 dollar-for-dollar
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.set_value("us.taxpayer.dob", Value::Date(Date::new(1955, 1, 1)));
        g2.set_value(
            "sc.military_retirement.taxpayer",
            Value::Money(Money::from_dollars(6_000)),
        );
        g2.set_value(
            "sc.retirement.taxpayer_qualified",
            Value::Money(Money::from_dollars(8_000)),
        );
        g2.recompute_all();
        assert_eq!(
            g2.get_value("sc.sc1040.lp4").as_money(),
            Some(Money::from_dollars(6_000))
        );
        assert_eq!(
            g2.get_value("sc.sc1040.lp1").as_money(),
            Some(Money::from_dollars(4_000))
        );
        assert_eq!(
            g2.get_value("sc.sc1040.lq1").as_money(),
            Some(Money::from_dollars(5_000))
        );

        // 3. Itemized SALT exceeding pre-OBBBA $10,000 cap triggers IL #26-4 Unsupported
        let mut g3 = Graph::new();
        let mut i3 = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g3, &mut i3).unwrap();
        m.register_rules(&mut g3).unwrap();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("us.scha.itemize_election", Value::Bool(true));
        g3.set_value(
            "us.scha.taxes.income",
            Value::Money(Money::from_dollars(12_000)),
        );
        g3.set_value("sc.residency", Value::Enum("full_year_resident".into()));
        g3.recompute_all();
        assert!(g3.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.contains(&"sc.obbba_itemized_salt".to_string())
        }));
    }
}
