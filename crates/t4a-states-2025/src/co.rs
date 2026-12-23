//! Colorado TY2025 individual income tax module (`co` — Form DR 0104 & DR 0104AD).
//!
//! Implements Tier 1 full-year resident core for Colorado DR 0104 (`StateTaxRegime::Flat`,
//! 4.4% statutory rate + 2025 Colorado Income Tax Table up to $50,000 + TABOR refund)
//! per `research/specs/2025/co/resident.md` and `params/co.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim Colorado TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/co.toml");

const C_DR0104: &str = "CO DR 0104 (2025) pp.3-6; CO 104 Book (2025) pp.5-15";
const C_TAX: &str = "CO 104 Book (2025) pp.10, 34-35, DR 0104 Line 13 and 2025 Income Tax Table";
const C_ADDBACKS: &str = "CO 104 Book (2025) pp.8-10, DR 0104 Lines 2-9";
const C_SUBTRACTIONS: &str = "CO DR 0104AD (2025) p.1; CO 104 Book (2025) pp.18-24";
const C_CREDITS: &str = "CO DR 0104CR (2025); CO 104 Book (2025) pp.11-13, 25-33";
const C_TABOR: &str = "CO DR 0104 (2025) p.6, Line 38; CO 104 Book (2025) pp.13-14";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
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
pub struct TaxRateParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub flat_rate: Rate,
    pub tax_table_limit: Money,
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
pub struct AddbacksParams {
    pub source: String,
    pub note: String,
    pub qbid_agi_threshold: ByStatus<Money>,
    pub deduction_addback_agi_threshold: Money,
    pub deduction_addback_floor: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementSubtractionsParams {
    pub source: String,
    pub note: String,
    pub age_55_cutoff_born_before: String,
    pub age_65_cutoff_born_before: String,
    pub ss_age_55_64_agi_limit_single: Money,
    pub ss_age_55_64_agi_limit_mfj: Money,
    pub ss_cap_under_65: Money,
    pub pension_cap_55_64: Money,
    pub pension_cap_65_plus: Money,
    pub military_retirement_under_55_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherSubtractionsParams {
    pub source: String,
    pub note: String,
    pub charitable_floor: Money,
    pub collegeinvest_able_limit_single: Money,
    pub collegeinvest_able_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaborTier {
    pub magi_up_to: Option<Money>,
    pub single: Money,
    pub joint: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaborRefundParams {
    pub source: String,
    pub note: String,
    pub born_before: String,
    pub tiers: Vec<TaborTier>,
}

/// Verified TY2025 Colorado tax parameters from `params/co.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub addbacks: AddbacksParams,
    pub retirement_subtractions: RetirementSubtractionsParams,
    pub other_subtractions: OtherSubtractionsParams,
    pub tabor_refund: TaborRefundParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/co.toml"))
    }
}

/// Colorado TY2025 [`StateModule`] (Form DR 0104 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Colorado2025;

impl StateModule for Colorado2025 {
    fn state_code(&self) -> &str {
        "co"
    }

    fn display_name(&self) -> &str {
        "Colorado"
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
        Some("co.dr0104")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "co.dr0104",
                "Form DR 0104 — Colorado Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "co.dr0104ad",
                "Schedule DR 0104AD — Subtractions from Income",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("co.summary.total_tax".into()),
            refund_or_owed_line: Some("co.summary.refund_or_owed".into()),
            agi_line: Some("co.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "dr0104" | "co.dr0104" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        // codor.dr0104.2025 p. 8; codor.book104.2025 pp. 1, 44: Form DR 0104 mailing addresses.
        let due = graph
            .get_value("co.dr0104.l47")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Colorado Department of Revenue".into(),
                "Denver, CO 80261-0006".into(),
            ]
        } else {
            vec![
                "Colorado Department of Revenue".into(),
                "Denver, CO 80261-0005".into(),
            ]
        };
        Some(StateCover {
            mailing_address,
            attachments: vec![
                "Submit all eight required pages of Form DR 0104.".into(),
                "Enclose copies of Form(s) W-2 and 1099 showing Colorado income tax withheld, and Form DR 0104AD if claiming subtractions.".into(),
                "Sign and date Form DR 0104 page 8 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_co_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "co", "Colorado", C_DR0104, false);

        for (fact, kind, label, help, cite) in [
            (
                "co.prior_year_carryforward",
                QuestionKind::Money,
                "Prior-year Colorado estimated tax carryforward",
                "2024 overpayment carried forward to 2025 Colorado estimated tax (DR 0104 Line 25).",
                C_DR0104,
            ),
            (
                "co.extension_payment",
                QuestionKind::Money,
                "Colorado extension payment (DR 0158)",
                "Extension payment remitted with Colorado Form DR 0158 (DR 0104 Line 27).",
                C_DR0104,
            ),
            (
                "co.dr0104.tabor_opt_out",
                QuestionKind::Bool,
                "Opt out of TABOR State Sales Tax Refund",
                "Check if ineligible (e.g., incarcerated >= 180 days or filing after extension deadline without valid extension).",
                C_TABOR,
            ),
            (
                "co.dr0104.l2.input",
                QuestionKind::Money,
                "State income tax addback override (when federal SALT cap applies)",
                "Portion of Schedule A state income tax deducted after the federal SALT cap (DR 0104 Line 2).",
                C_ADDBACKS,
            ),
            (
                "co.dr0104ad.l12.charitable_contributions",
                QuestionKind::Money,
                "Qualifying charitable contributions (for non-itemizer CO subtraction)",
                "Total qualifying charitable contributions for non-itemizers (DR 0104AD Line 12 subtracts the amount over $500).",
                C_SUBTRACTIONS,
            ),
            (
                "co.dr0104.l36.nontaxable_muni_bond_interest",
                QuestionKind::Money,
                "Nontaxable interest from non-Colorado state/local bonds (for TABOR MAGI)",
                "Non-Colorado municipal bond interest included in federal exempt interest for TABOR Modified AGI (DR 0104 Line 36).",
                C_TABOR,
            ),
            (
                "co.dr0104.l41.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment carried forward to 2026 Colorado estimated tax",
                "Amount of overpayment applied to 2026 Colorado estimated tax (DR 0104 Line 41).",
                C_DR0104,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "co", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Colorado TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Colorado2025)
}

fn parse_status(ctx: &EvalContext) -> FilingStatus {
    match ctx.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgeBand {
    Under55,
    Age55To64,
    Age65Plus,
}

fn person_age_band(ctx: &EvalContext, dob_id: &str, p: &RetirementSubtractionsParams) -> AgeBand {
    let cutoff65: Date = p
        .age_65_cutoff_born_before
        .parse()
        .expect("valid age 65 cutoff");
    let cutoff55: Date = p
        .age_55_cutoff_born_before
        .parse()
        .expect("valid age 55 cutoff");
    match ctx.get_date(dob_id) {
        Some(dob) if dob < cutoff65 => AgeBand::Age65Plus,
        Some(dob) if dob < cutoff55 => AgeBand::Age55To64,
        _ => AgeBand::Under55,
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

fn doc_owner<'a>(ctx: &'a EvalContext<'_>, base: &str) -> &'a str {
    ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer")
}

fn spouse_taxable_ss_share(ctx: &EvalContext) -> (Money, Money) {
    let total = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    if total.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }
    if parse_status(ctx) != FilingStatus::Mfj {
        return (total, Money::ZERO);
    }
    let mut tp_gross = Money::ZERO;
    let mut sp_gross = Money::ZERO;
    for base in doc_bases(ctx, "ssa-1099") {
        let amt = ctx.get_money(&format!("{base}.box5")).non_negative();
        if doc_owner(ctx, &base) == "spouse" {
            sp_gross += amt;
        } else {
            tp_gross += amt;
        }
    }
    if sp_gross.is_zero() {
        return (total, Money::ZERO);
    }
    if tp_gross.is_zero() {
        return (Money::ZERO, total);
    }
    let combined = tp_gross + sp_gross;
    if let Some(ratio) = tp_gross.ratio(combined) {
        let tp = total.mul_rate_dollars(ratio).min(total);
        let sp = (total - tp).non_negative();
        (tp, sp)
    } else {
        (total, Money::ZERO)
    }
}

fn ss_subtraction_for_person(
    ctx: &EvalContext,
    person: &str,
    taxable_ss: Money,
    band: AgeBand,
    survivor_flag: &str,
    p: &RetirementSubtractionsParams,
) -> Money {
    if taxable_ss.is_zero() {
        return Money::ZERO;
    }
    let st = parse_status(ctx);
    let agi = ctx.get_money("us.f1040.l11a");
    let agi_limit = if st == FilingStatus::Mfj {
        p.ss_age_55_64_agi_limit_mfj
    } else {
        p.ss_age_55_64_agi_limit_single
    };
    let _ = person;
    match band {
        AgeBand::Age65Plus => taxable_ss,
        AgeBand::Age55To64 => {
            if agi <= agi_limit {
                taxable_ss
            } else {
                taxable_ss.min(p.ss_cap_under_65)
            }
        }
        AgeBand::Under55 => {
            if ctx.get_bool(survivor_flag) {
                taxable_ss.min(p.ss_cap_under_65)
            } else {
                Money::ZERO
            }
        }
    }
}

fn person_taxable_pension(ctx: &EvalContext, person: &str) -> Money {
    let mut total = ctx
        .get_money(&format!("us.ira.{person}.taxable"))
        .non_negative();
    for base in doc_bases(ctx, "1099-r") {
        if doc_owner(ctx, &base) != person {
            continue;
        }
        if ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
        if matches!(code, "1" | "2" | "7") {
            total += ctx.get_money(&format!("{base}.box2a")).non_negative();
        }
    }
    total.round_dollars()
}

fn pension_subtraction_for_person(
    pension: Money,
    ss_sub: Money,
    band: AgeBand,
    death_beneficiary: bool,
    p: &RetirementSubtractionsParams,
) -> Money {
    if pension.is_zero() {
        return Money::ZERO;
    }
    let cap = match band {
        AgeBand::Age65Plus => p.pension_cap_65_plus,
        AgeBand::Age55To64 => p.pension_cap_55_64,
        AgeBand::Under55 => {
            if death_beneficiary {
                p.pension_cap_55_64
            } else {
                Money::ZERO
            }
        }
    };
    let remaining = (cap - ss_sub).non_negative();
    pension.min(remaining)
}

fn eval_co_tax(taxable: Money, rate: Rate, table_limit: Money) -> Money {
    let rounded = taxable.round_dollars();
    if rounded <= Money::ZERO {
        return Money::ZERO;
    }
    if rounded <= table_limit {
        let d = rounded.whole_dollars().unwrap_or(0);
        let midpoint_cents = if d <= 10 {
            500
        } else if d <= 30 {
            2_000
        } else if d <= 50 {
            4_000
        } else if d <= 75 {
            6_250
        } else if d <= 100 {
            8_750
        } else {
            let low = ((d - 1) / 100) * 100;
            (low + 50) * 100
        };
        Money::from_cents(midpoint_cents).mul_rate_dollars(rate)
    } else {
        eval_flat_tax(rounded, rate).round_dollars()
    }
}

fn is_non_zero_boundary_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        _ => true,
    }
}

fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).to_owned()).collect(),
        f,
    ))
}

fn money_line(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |ctx| {
        Value::Money(f(ctx).round_dollars())
    })
}

fn boundary_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    input: &str,
    cite: &str,
    msg: &str,
) -> Result<(), GraphError> {
    let key = input.to_owned();
    let cite_owned = cite.to_owned();
    let msg_owned = msg.to_owned();
    money_line(
        g,
        id,
        label,
        "Unsupported boundary ($0 in Tier 1)",
        cite,
        &[input],
        move |ctx| {
            if !ctx.get_money(&key).is_zero() {
                ctx.emit_unsupported(
                    msg_owned.clone(),
                    vec![key.clone()],
                    Some(cite_owned.clone()),
                );
            }
            Money::ZERO
        },
    )
}

fn register_co_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 1 boundaries
    node(
        g,
        "co.scope",
        "Colorado Tier 1 scope check",
        "Verifies full-year residency and checks explicit unsupported boundaries",
        C_DR0104,
        &[
            "co.residency",
            "co.other_state_credit_claimed",
            "co.unsupported.*",
        ],
        |ctx| {
            let mut supported = true;
            if let Some(res) = ctx.get_str("co.residency")
                && res != "full_year_resident"
            {
                supported = false;
                ctx.emit_unsupported(
                    "Colorado part-year resident and nonresident returns (DR 0104PN) are outside Tier 1 scope",
                    vec!["co.residency".into()],
                    Some(C_DR0104.into()),
                );
            }
            if ctx.get_bool("co.other_state_credit_claimed") {
                supported = false;
                ctx.emit_unsupported(
                    "Colorado DR 0104CR credit for tax paid to another state is outside Tier 1 scope",
                    vec!["co.other_state_credit_claimed".into()],
                    Some(C_CREDITS.into()),
                );
            }
            for (key, val) in ctx.query("co.unsupported.*") {
                if is_non_zero_boundary_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Colorado Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_DR0104.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // DR 0104 Additions & Taxable Income
    money_line(
        g,
        "co.dr0104.l1",
        "Federal Taxable Income",
        "us.f1040.l15 (signed)",
        C_DR0104,
        &["us.f1040.l15"],
        |ctx| ctx.get_money("us.f1040.l15"),
    )?;

    money_line(
        g,
        "co.dr0104.l2",
        "State Income Tax Addback",
        "Schedule A state income tax deducted when uncapped, or co.dr0104.l2.input",
        C_ADDBACKS,
        &[
            "us.f1040.itemizes",
            "us.filing_status",
            "us.scha.sales_tax_election",
            "us.scha.l5a",
            "us.scha.l5d",
            "us.scha.ws.salt.l9",
            "us.w2.*.box19",
            "co.dr0104.l2.input",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let divisor = if parse_status(ctx) == FilingStatus::Mfs {
                2
            } else {
                1
            };
            let salt_cap = ctx
                .get_money("us.scha.ws.salt.l9")
                .mul_rate(Rate::new(1, divisor));
            if ctx.get_money("us.scha.l5d") <= salt_cap {
                if ctx.get_bool("us.scha.sales_tax_election") {
                    Money::ZERO
                } else {
                    (ctx.get_money("us.scha.l5a") - ctx.sum_money("us.w2.*.box19")).non_negative()
                }
            } else if !ctx.get("co.dr0104.l2.input").is_absent() {
                ctx.get_money("co.dr0104.l2.input").non_negative()
            } else {
                ctx.emit_unsupported(
                    "Colorado Line 2 state income tax addback under the federal SALT cap requires explicit co.dr0104.l2.input",
                    vec!["co.dr0104.l2".into()],
                    Some(C_ADDBACKS.into()),
                );
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "co.dr0104.l3",
        "Qualified Business Income Deduction Addback",
        "us.f1040.l13a when Federal AGI exceeds $500k ($1M MFJ) and not a farmer",
        C_ADDBACKS,
        &[
            "us.filing_status",
            "us.f1040.l11a",
            "us.f1040.l13a",
            "co.dr0104.l3.is_farmer",
            "co.dr0104.l3.salt_parity",
        ],
        move |ctx| {
            let qbid = ctx.get_money("us.f1040.l13a").non_negative();
            if qbid.is_zero() {
                return Money::ZERO;
            }
            let threshold = *p.addbacks.qbid_agi_threshold.get(parse_status(ctx));
            let agi = ctx.get_money("us.f1040.l11a");
            if (agi > threshold && !ctx.get_bool("co.dr0104.l3.is_farmer"))
                || ctx.get_bool("co.dr0104.l3.salt_parity")
            {
                qbid
            } else {
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "co.dr0104.l4",
        "Standard or Itemized Federal Deduction Addback",
        "If Federal AGI > $300,000: max(0, us.f1040.l12e - floor - l2)",
        C_ADDBACKS,
        &[
            "us.filing_status",
            "us.f1040.l11a",
            "us.f1040.l12e",
            "co.dr0104.l2",
        ],
        move |ctx| {
            if ctx.get_money("us.f1040.l11a") <= p.addbacks.deduction_addback_agi_threshold {
                return Money::ZERO;
            }
            let floor = *p.addbacks.deduction_addback_floor.get(parse_status(ctx));
            (ctx.get_money("us.f1040.l12e") - floor - ctx.get_money("co.dr0104.l2")).non_negative()
        },
    )?;

    boundary_money(
        g,
        "co.dr0104.l5",
        "Business meals deducted (IRC § 274(k))",
        "co.dr0104.l5.business_meals",
        C_ADDBACKS,
        "Colorado DR 0104 Line 5 business meals addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l6",
        "Nonqualified CollegeInvest distributions",
        "co.dr0104.l6.collegeinvest_nonqualified",
        C_ADDBACKS,
        "Colorado DR 0104 Line 6 CollegeInvest recapture addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l7",
        "Nonqualified Colorado ABLE distributions",
        "co.dr0104.l7.able_nonqualified",
        C_ADDBACKS,
        "Colorado DR 0104 Line 7 Colorado ABLE recapture addback is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104.l9",
        "Other additions",
        "co.dr0104.l9.other_additions",
        C_ADDBACKS,
        "Colorado DR 0104 Line 9 other additions are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l10",
        "Subtotal before subtractions",
        "l1 + l2 + l3 + l4 + l5 + l6 + l7 + l9",
        C_DR0104,
        &[
            "co.dr0104.l1",
            "co.dr0104.l2",
            "co.dr0104.l3",
            "co.dr0104.l4",
            "co.dr0104.l5",
            "co.dr0104.l6",
            "co.dr0104.l7",
            "co.dr0104.l9",
        ],
        |ctx| {
            ctx.get_money("co.dr0104.l1")
                + ctx.get_money("co.dr0104.l2")
                + ctx.get_money("co.dr0104.l3")
                + ctx.get_money("co.dr0104.l4")
                + ctx.get_money("co.dr0104.l5")
                + ctx.get_money("co.dr0104.l6")
                + ctx.get_money("co.dr0104.l7")
                + ctx.get_money("co.dr0104.l9")
        },
    )?;

    // DR 0104AD Subtractions
    money_line(
        g,
        "co.dr0104ad.l1",
        "State income tax refunds (Fed Sch 1 Line 1)",
        "us.sch1.l1",
        C_SUBTRACTIONS,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104ad.l2",
        "U.S. Government Interest",
        "sum(us.1099-int.*.box3)",
        C_SUBTRACTIONS,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    let ret = &p.retirement_subtractions;
    let ss_deps = [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l11a",
        "us.f1040.l6b",
        "us.ssa-1099.*.**",
        "co.dr0104ad.l3.survivor_benefits",
        "co.dr0104ad.l5.survivor_benefits",
    ];
    money_line(
        g,
        "co.dr0104ad.l3",
        "Primary Taxpayer Social Security Benefits Subtraction",
        "100% age 65+; age 55-64 100% if AGI <= $75k/$95k else capped at $20k",
        C_SUBTRACTIONS,
        &ss_deps,
        move |ctx| {
            let (tp_ss, _) = spouse_taxable_ss_share(ctx);
            let band = person_age_band(ctx, "us.taxpayer.dob", ret);
            ss_subtraction_for_person(
                ctx,
                "taxpayer",
                tp_ss,
                band,
                "co.dr0104ad.l3.survivor_benefits",
                ret,
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l4",
        "Primary Taxpayer Pension/Annuity/IRA Subtraction",
        "min(taxpayer_pension, max(0, cap - co.dr0104ad.l3))",
        C_SUBTRACTIONS,
        &[
            "us.taxpayer.dob",
            "us.1099-r.*.**",
            "us.ira.taxpayer.taxable",
            "co.dr0104ad.l3",
            "co.dr0104ad.l4.death_beneficiary",
        ],
        move |ctx| {
            let band = person_age_band(ctx, "us.taxpayer.dob", ret);
            let pension = person_taxable_pension(ctx, "taxpayer");
            pension_subtraction_for_person(
                pension,
                ctx.get_money("co.dr0104ad.l3"),
                band,
                ctx.get_bool("co.dr0104ad.l4.death_beneficiary"),
                ret,
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l5",
        "Spouse Social Security Benefits Subtraction (MFJ)",
        "Same age/AGI rule for spouse on MFJ",
        C_SUBTRACTIONS,
        &ss_deps,
        move |ctx| {
            if parse_status(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let (_, sp_ss) = spouse_taxable_ss_share(ctx);
            let band = person_age_band(ctx, "us.spouse.dob", ret);
            ss_subtraction_for_person(
                ctx,
                "spouse",
                sp_ss,
                band,
                "co.dr0104ad.l5.survivor_benefits",
                ret,
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104ad.l6",
        "Spouse Pension/Annuity/IRA Subtraction (MFJ)",
        "min(spouse_pension, max(0, cap - co.dr0104ad.l5)) if MFJ",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "us.ira.spouse.taxable",
            "co.dr0104ad.l5",
            "co.dr0104ad.l6.death_beneficiary",
        ],
        move |ctx| {
            if parse_status(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let band = person_age_band(ctx, "us.spouse.dob", ret);
            let pension = person_taxable_pension(ctx, "spouse");
            pension_subtraction_for_person(
                pension,
                ctx.get_money("co.dr0104ad.l5"),
                band,
                ctx.get_bool("co.dr0104ad.l6.death_beneficiary"),
                ret,
            )
        },
    )?;

    boundary_money(
        g,
        "co.dr0104ad.l7",
        "Military Retirement Benefits (under age 55)",
        "co.dr0104ad.l7.military_retirement",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 7 military retirement under age 55 is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104ad.l10",
        "CollegeInvest / Colorado ABLE contribution subtraction",
        "co.dr0104ad.l10.collegeinvest_able",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 10 CollegeInvest/ABLE subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "co.dr0104ad.l11",
        "Railroad Retirement Benefits",
        "co.dr0104ad.l11.railroad_retirement",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD Line 11 Railroad Retirement subtraction is outside Tier 1 scope",
    )?;

    let char_floor = p.other_subtractions.charitable_floor;
    money_line(
        g,
        "co.dr0104ad.l12",
        "Qualifying Charitable Contribution Subtraction",
        "If !us.f1040.itemizes: max(0, charitable_contributions - $500)",
        C_SUBTRACTIONS,
        &[
            "us.f1040.itemizes",
            "co.dr0104ad.l12.charitable_contributions",
        ],
        move |ctx| {
            if ctx.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            (ctx.get_money("co.dr0104ad.l12.charitable_contributions")
                .non_negative()
                - char_floor)
                .non_negative()
        },
    )?;

    boundary_money(
        g,
        "co.dr0104ad.l21",
        "Other DR 0104AD Subtractions",
        "co.dr0104ad.l21.other_subtractions",
        C_SUBTRACTIONS,
        "Colorado DR 0104AD other subtractions (Lines 8-9, 13-21) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104ad.l22",
        "Total subtractions from income",
        "sum(co.dr0104ad.l1..=l21)",
        C_SUBTRACTIONS,
        &[
            "co.dr0104ad.l1",
            "co.dr0104ad.l2",
            "co.dr0104ad.l3",
            "co.dr0104ad.l4",
            "co.dr0104ad.l5",
            "co.dr0104ad.l6",
            "co.dr0104ad.l7",
            "co.dr0104ad.l10",
            "co.dr0104ad.l11",
            "co.dr0104ad.l12",
            "co.dr0104ad.l21",
        ],
        |ctx| {
            ctx.get_money("co.dr0104ad.l1")
                + ctx.get_money("co.dr0104ad.l2")
                + ctx.get_money("co.dr0104ad.l3")
                + ctx.get_money("co.dr0104ad.l4")
                + ctx.get_money("co.dr0104ad.l5")
                + ctx.get_money("co.dr0104ad.l6")
                + ctx.get_money("co.dr0104ad.l7")
                + ctx.get_money("co.dr0104ad.l10")
                + ctx.get_money("co.dr0104ad.l11")
                + ctx.get_money("co.dr0104ad.l12")
                + ctx.get_money("co.dr0104ad.l21")
        },
    )?;

    money_line(
        g,
        "co.dr0104.l11",
        "Subtractions from DR 0104AD Line 22",
        "co.dr0104ad.l22",
        C_DR0104,
        &["co.dr0104ad.l22"],
        |ctx| ctx.get_money("co.dr0104ad.l22"),
    )?;

    money_line(
        g,
        "co.dr0104.l12",
        "Colorado Taxable Income",
        "co.dr0104.l10 - co.dr0104.l11",
        C_DR0104,
        &["co.dr0104.l10", "co.dr0104.l11"],
        |ctx| ctx.get_money("co.dr0104.l10") - ctx.get_money("co.dr0104.l11"),
    )?;

    // Tax, Credits, Prepayments, TABOR, Refund/Owed
    let flat_rate = p.tax_rate.flat_rate;
    let table_limit = p.tax_rate.tax_table_limit;
    money_line(
        g,
        "co.dr0104.l13",
        "Colorado Tax",
        "2025 CO Tax Table (<= $50,000) or 4.4% flat rate (> $50,000)",
        C_TAX,
        &["co.dr0104.l12"],
        move |ctx| eval_co_tax(ctx.get_money("co.dr0104.l12"), flat_rate, table_limit),
    )?;

    money_line(
        g,
        "co.dr0104.l14",
        "Colorado Alternative Minimum Tax (DR 0104AMT)",
        "$0 in Tier 1 (Unsupported if federal AMT applies)",
        C_DR0104,
        &["us.sch2.l2", "co.dr0104.l14.amt_input"],
        |ctx| {
            if !ctx.get_money("us.sch2.l2").is_zero()
                || !ctx.get_money("co.dr0104.l14.amt_input").is_zero()
            {
                ctx.emit_unsupported(
                    "Colorado Alternative Minimum Tax (DR 0104AMT, Line 14) is outside Tier 1 scope",
                    vec!["co.dr0104.l14".into()],
                    Some(C_DR0104.into()),
                );
            }
            Money::ZERO
        },
    )?;

    boundary_money(
        g,
        "co.dr0104.l15",
        "Recapture of prior year credits",
        "co.dr0104.l15.recapture",
        C_DR0104,
        "Colorado DR 0104 Line 15 credit recapture is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l16",
        "Subtotal tax",
        "co.dr0104.l13 + co.dr0104.l14 + co.dr0104.l15",
        C_DR0104,
        &["co.dr0104.l13", "co.dr0104.l14", "co.dr0104.l15"],
        |ctx| {
            ctx.get_money("co.dr0104.l13")
                + ctx.get_money("co.dr0104.l14")
                + ctx.get_money("co.dr0104.l15")
        },
    )?;

    boundary_money(
        g,
        "co.dr0104.l17",
        "Nonrefundable credits (DR 0104CR)",
        "co.dr0104.l17.nonrefundable_credits",
        C_CREDITS,
        "Colorado DR 0104CR nonrefundable credits (Lines 17-20) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l21",
        "Net Income Tax",
        "max(0, co.dr0104.l16 - co.dr0104.l17)",
        C_DR0104,
        &["co.dr0104.l16", "co.dr0104.l17"],
        |ctx| (ctx.get_money("co.dr0104.l16") - ctx.get_money("co.dr0104.l17")).non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l22",
        "Repayment of credit (DR 0619)",
        "co.dr0104.l22.repayment",
        C_DR0104,
        "Colorado DR 0619 credit repayment (Line 22) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l23",
        "Net Tax and Required Repayment",
        "co.dr0104.l21 + co.dr0104.l22",
        C_DR0104,
        &["co.dr0104.l21", "co.dr0104.l22"],
        |ctx| ctx.get_money("co.dr0104.l21") + ctx.get_money("co.dr0104.l22"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "co.dr0104.l24",
        "Colorado Income Tax Withheld",
        "sum_state_w2_withholding(CO) + sum_state_1099_withholding(CO)",
        C_DR0104,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "CO") + sum_state_1099_withholding(ctx, "CO"),
    )?;

    money_line(
        g,
        "co.dr0104.l25",
        "Prior-year Estimated Tax Carryforward",
        "co.prior_year_carryforward",
        C_DR0104,
        &["co.prior_year_carryforward"],
        |ctx| ctx.get_money("co.prior_year_carryforward").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l26",
        "Quarterly Estimated Payments",
        "co.estimated_payments",
        C_DR0104,
        &["co.estimated_payments"],
        |ctx| ctx.get_money("co.estimated_payments").non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l27",
        "Extension Payment (DR 0158)",
        "co.extension_payment",
        C_DR0104,
        &["co.extension_payment"],
        |ctx| ctx.get_money("co.extension_payment").non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l28",
        "Other prepayments and refundable credits (DR 0104CR)",
        "co.dr0104.l28.refundable_credits",
        C_CREDITS,
        "Colorado refundable credits (DR 0104CR Lines 1-26, DR 0347, DR 0617, DR 1305G) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l33",
        "Subtotal payments and credits",
        "l24 + l25 + l26 + l27 + l28",
        C_DR0104,
        &[
            "co.dr0104.l24",
            "co.dr0104.l25",
            "co.dr0104.l26",
            "co.dr0104.l27",
            "co.dr0104.l28",
        ],
        |ctx| {
            ctx.get_money("co.dr0104.l24")
                + ctx.get_money("co.dr0104.l25")
                + ctx.get_money("co.dr0104.l26")
                + ctx.get_money("co.dr0104.l27")
                + ctx.get_money("co.dr0104.l28")
        },
    )?;

    money_line(
        g,
        "co.dr0104.l34",
        "Federal Adjusted Gross Income",
        "us.f1040.l11a",
        C_TABOR,
        &["us.f1040.l11a"],
        |ctx| ctx.get_money("us.f1040.l11a"),
    )?;

    money_line(
        g,
        "co.dr0104.l35",
        "Nontaxable Social Security Income",
        "max(0, us.f1040.l6a - us.f1040.l6b)",
        C_TABOR,
        &["us.f1040.l6a", "us.f1040.l6b"],
        |ctx| (ctx.get_money("us.f1040.l6a") - ctx.get_money("us.f1040.l6b")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l36",
        "Nontaxable interest from state and local bonds",
        "co.dr0104.l36.nontaxable_muni_bond_interest",
        C_TABOR,
        &["co.dr0104.l36.nontaxable_muni_bond_interest"],
        |ctx| {
            ctx.get_money("co.dr0104.l36.nontaxable_muni_bond_interest")
                .non_negative()
        },
    )?;

    money_line(
        g,
        "co.dr0104.l37",
        "Modified AGI for TABOR amount",
        "co.dr0104.l34 + co.dr0104.l35 + co.dr0104.l36",
        C_TABOR,
        &["co.dr0104.l34", "co.dr0104.l35", "co.dr0104.l36"],
        |ctx| {
            (ctx.get_money("co.dr0104.l34")
                + ctx.get_money("co.dr0104.l35")
                + ctx.get_money("co.dr0104.l36"))
            .non_negative()
        },
    )?;

    let tabor = &p.tabor_refund;
    let tabor_cutoff: Date = tabor.born_before.parse().expect("valid TABOR date");
    let mut tabor_deps: Vec<&str> = vec![
        "co.residency",
        "co.dr0104.tabor_opt_out",
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "co.dr0104.l13",
        "co.dr0104.l37",
    ];
    tabor_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    money_line(
        g,
        "co.dr0104.l38",
        "TABOR State Sales Tax Refund",
        "Tiered lookup by Modified AGI (l37) and Single vs Joint filers",
        C_TABOR,
        &tabor_deps,
        move |ctx| {
            if let Some(res) = ctx.get_str("co.residency")
                && res != "full_year_resident"
            {
                return Money::ZERO;
            }
            if ctx.get_bool("co.dr0104.tabor_opt_out") {
                return Money::ZERO;
            }
            let st = parse_status(ctx);
            let tp_18_plus = ctx
                .get_date("us.taxpayer.dob")
                .is_some_and(|d| d < tabor_cutoff);
            let sp_18_plus = st == FilingStatus::Mfj
                && ctx
                    .get_date("us.spouse.dob")
                    .is_some_and(|d| d < tabor_cutoff);
            let has_tax_or_wh = ctx.get_money("co.dr0104.l13") > Money::ZERO
                || sum_state_w2_withholding(ctx, "CO") > Money::ZERO;
            if !(tp_18_plus || sp_18_plus || has_tax_or_wh) {
                return Money::ZERO;
            }
            let magi = ctx.get_money("co.dr0104.l37");
            let is_joint = matches!(st, FilingStatus::Mfj | FilingStatus::Qss);
            tabor
                .tiers
                .iter()
                .find(|tier| tier.magi_up_to.is_none_or(|limit| magi <= limit))
                .map_or(
                    Money::ZERO,
                    |tier| if is_joint { tier.joint } else { tier.single },
                )
        },
    )?;

    money_line(
        g,
        "co.dr0104.l39",
        "Sum of lines 33 and 38",
        "co.dr0104.l33 + co.dr0104.l38",
        C_DR0104,
        &["co.dr0104.l33", "co.dr0104.l38"],
        |ctx| ctx.get_money("co.dr0104.l33") + ctx.get_money("co.dr0104.l38"),
    )?;

    money_line(
        g,
        "co.dr0104.l40",
        "Overpayment",
        "max(0, co.dr0104.l39 - co.dr0104.l23)",
        C_DR0104,
        &["co.dr0104.l39", "co.dr0104.l23"],
        |ctx| (ctx.get_money("co.dr0104.l39") - ctx.get_money("co.dr0104.l23")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l41",
        "Estimated Tax Carryforward to 2026",
        "min(l40, co.dr0104.l41.apply_to_estimated_tax)",
        C_DR0104,
        &["co.dr0104.l40", "co.dr0104.l41.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("co.dr0104.l40").min(
                ctx.get_money("co.dr0104.l41.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    money_line(
        g,
        "co.dr0104.l42",
        "Refund",
        "co.dr0104.l40 - co.dr0104.l41",
        C_DR0104,
        &["co.dr0104.l40", "co.dr0104.l41"],
        |ctx| (ctx.get_money("co.dr0104.l40") - ctx.get_money("co.dr0104.l41")).non_negative(),
    )?;

    money_line(
        g,
        "co.dr0104.l43",
        "Net Tax Due",
        "max(0, co.dr0104.l23 - co.dr0104.l39)",
        C_DR0104,
        &["co.dr0104.l23", "co.dr0104.l39"],
        |ctx| (ctx.get_money("co.dr0104.l23") - ctx.get_money("co.dr0104.l39")).non_negative(),
    )?;

    boundary_money(
        g,
        "co.dr0104.l44",
        "Delinquent penalty and interest",
        "co.dr0104.l44.penalties",
        C_DR0104,
        "Colorado DR 0104 Lines 44-46 penalties and interest are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "co.dr0104.l47",
        "Amount You Owe",
        "If l43 > 0: l43 + l44; else max(0, l44 - l42)",
        C_DR0104,
        &["co.dr0104.l43", "co.dr0104.l44", "co.dr0104.l42"],
        |ctx| {
            let l43 = ctx.get_money("co.dr0104.l43");
            let l44 = ctx.get_money("co.dr0104.l44");
            if l43 > Money::ZERO {
                l43 + l44
            } else {
                (l44 - ctx.get_money("co.dr0104.l42")).non_negative()
            }
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "co.summary.agi",
        "Colorado Federal AGI Reference",
        "co.dr0104.l34",
        C_DR0104,
        &["co.dr0104.l34"],
        |ctx| ctx.get_money("co.dr0104.l34"),
    )?;
    money_line(
        g,
        "co.summary.total_tax",
        "Colorado Total Tax",
        "co.dr0104.l23",
        C_DR0104,
        &["co.dr0104.l23"],
        |ctx| ctx.get_money("co.dr0104.l23"),
    )?;
    money_line(
        g,
        "co.summary.refund_or_owed",
        "Colorado Refund or Amount Owed",
        "co.dr0104.l39 - co.dr0104.l23",
        C_DR0104,
        &["co.dr0104.l39", "co.dr0104.l23"],
        |ctx| ctx.get_money("co.dr0104.l39") - ctx.get_money("co.dr0104.l23"),
    )?;

    // Derived PDF residency checkboxes for DR 0104 Page 1.
    g.register_derived(DerivedNodeDef::new(
        "co.dr0104.l0.residency.full_year",
        "Full-Year Resident checkbox",
        "DR 0104 Page 1 Full-Year Resident checkbox",
        vec![Citation::new(C_DR0104)],
        vec!["co.residency".into()],
        |ctx| {
            Value::Bool(matches!(
                ctx.get_str("co.residency"),
                None | Some("" | "full_year_resident")
            ))
        },
    ))?;
    g.register_derived(DerivedNodeDef::new(
        "co.dr0104.l0.residency.part_year_or_nonresident",
        "Part-Year or Nonresident checkbox",
        "DR 0104 Page 1 Part-Year or Nonresident checkbox",
        vec![Citation::new(C_DR0104)],
        vec!["co.residency".into()],
        |ctx| {
            Value::Bool(matches!(
                ctx.get_str("co.residency"),
                Some("part_year" | "part_year_resident" | "nonresident")
            ))
        },
    ))?;

    Ok(())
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
        m.register_rules(&mut graph).expect("co register_rules");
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
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("4.4").unwrap());
        assert_eq!(p.tax_rate.tax_table_limit, Money::from_dollars(50_000));
        assert_eq!(p.tabor_refund.tiers.len(), 6);
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn co_tax_table_and_over_50k_worked_examples() {
        let p = Params::load();
        assert_eq!(
            eval_co_tax(
                Money::from_dollars(20_050),
                p.tax_rate.flat_rate,
                p.tax_rate.tax_table_limit
            ),
            Money::from_dollars(882)
        );
        assert_eq!(
            eval_co_tax(
                Money::from_dollars(60_000),
                p.tax_rate.flat_rate,
                p.tax_rate.tax_table_limit
            ),
            Money::from_dollars(2_640)
        );
        assert_eq!(
            eval_co_tax(
                Money::from_dollars(29_300),
                p.tax_rate.flat_rate,
                p.tax_rate.tax_table_limit
            ),
            Money::from_dollars(1_287)
        );
        assert_eq!(
            eval_co_tax(
                Money::from_dollars(48_500),
                p.tax_rate.flat_rate,
                p.tax_rate.tax_table_limit
            ),
            Money::from_dollars(2_132)
        );
    }

    #[test]
    fn all_co_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2025/co/co-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/co/co-mfj-dependents.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/co/co-investor-treasury.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/co/co-senior-retirement.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/co/co-high-earner-addbacks.toml"),
                vec![],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2025/co/co-high-earner-other-state-unsupported.toml"
                ),
                vec!["co.other_state_credit_claimed"],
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
}
