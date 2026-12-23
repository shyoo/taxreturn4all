//! Michigan tax year 2025 module (Form MI-1040, Schedule 1, Schedule W, and Form 4884).
//!
//! Implements TY2025 Michigan individual income tax (`MCL 206.30`, `206.51`):
//! flat `4.25%` rate, `$5,800` personal exemption (`$1,500` dependent filer,
//! `$3,400` special disability, `$500` disabled veteran, `$5,800` stillbirth),
//! HOH/QSS -> Single filing status mapping, Schedule 1 subtractions (U.S.
//! government obligations, 100% Social Security, active-duty military pay,
//! senior investment deduction, Form 4884 Sections A–D including the TY2025
//! `75%` Lowering MI Costs Act phase-in, and Worksheet 2 Tier 2/3 Michigan
//! standard deduction), `30%` Michigan EITC, Schedule W withholding, and
//! explicit Tier 1 `Unsupported` scope guards (nonresident/part-year, City
//! Income Tax via `mi.local_tax_applicable`, other-state credit, SE tax
//! addback, and `mi.unsupported.*`).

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

/// The Michigan TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/mi.toml");

const TAX_YEAR: i32 = 2025;
const CITE_MI1040: &str =
    "mi-treasury.mi1040.2025; mi-treasury.mi1040-book.2025; mi-leg.mcl206-30.2025";
const CITE_RATE: &str = "mi-treasury.mi1040.2025 p.1, Line 17; mi-treasury.mi1040-book.2025 p.10; mi-leg.mcl206-51.2025";
const CITE_EXEMPTIONS: &str = "mi-treasury.mi1040.2025 p.1, Lines 9a-9e; mi-treasury.mi1040-book.2025 p.10; mi-leg.mcl206-30.2025";
const CITE_SCH1: &str = "mi-treasury.schedule1.2025; mi-treasury.schedule1-instr.2025 pp.13-17";
const CITE_F4884: &str =
    "mi-treasury.f4884.2025; mi-treasury.f4884-instr.2025 pp.18-25; mi-leg.mcl206-30.2025";
const CITE_EITC: &str = "mi-treasury.mi1040.2025 p.2, Line 28; mi-treasury.mi1040-book.2025 p.11";
const CITE_PAYMENTS: &str = "mi-treasury.mi1040.2025 pp.2-3, Lines 31-39; mi-treasury.schedulew.2025; mi-treasury.mi1040-book.2025 p.12";
const CITE_SCOPE: &str = "mi-treasury.mi1040.2025; mi-treasury.mi1040-book.2025 pp.2, 5";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub primary_form: String,
    pub filing_due_date: String,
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
    pub special_disability: Money,
    pub disabled_veteran: Money,
    pub stillbirth: Money,
    pub dependent_filer: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phase_in_rate_2025: Rate,
    pub section_a_max_single: Money,
    pub section_a_max_mfj: Money,
    pub section_b_base_single: Money,
    pub section_b_base_mfj: Money,
    pub section_c_ssa_exempt_per_person: Money,
    pub section_d_max_single: Money,
    pub section_d_max_mfj: Money,
    pub tier2_tier3_std_ded_single: Money,
    pub tier2_tier3_std_ded_mfj: Money,
    pub ssa_exempt_addon_one: Money,
    pub ssa_exempt_addon_both: Money,
    pub senior_investment_max_single: Money,
    pub senior_investment_max_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_gov_obligations_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub eitc_rate: Rate,
}

/// Verified TY2025 Michigan tax parameters from `params/mi.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub exemptions: ExemptionsParams,
    pub retirement: RetirementParams,
    pub subtractions: SubtractionsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/mi.toml"))
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn is_mfj(ctx: &EvalContext) -> bool {
    ctx.get_str("us.filing_status") == Some("mfj")
}

fn doc_bases(ctx: &EvalContext, pattern: &str) -> BTreeSet<String> {
    ctx.query(pattern)
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "us.1099-int.*.box3") {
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

fn key_dob(ctx: &EvalContext) -> Option<Date> {
    let tp = ctx.get_date("us.taxpayer.dob");
    if is_mfj(ctx) {
        let sp = ctx.get_date("us.spouse.dob");
        match (tp, sp) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    } else {
        tp
    }
}

fn total_taxable_retirement_benefits(ctx: &EvalContext) -> Money {
    let r1099_bases = doc_bases(ctx, "us.1099-r.*.**");
    let mfj = is_mfj(ctx);

    let tp_ira_absent = ctx.get("us.ira.taxpayer.taxable").is_absent();
    let sp_ira_absent = ctx.get("us.ira.spouse.taxable").is_absent();

    let ira_taxable = if !tp_ira_absent || !sp_ira_absent {
        let tp = ctx.get_money("us.ira.taxpayer.taxable").non_negative();
        let sp = if mfj {
            ctx.get_money("us.ira.spouse.taxable").non_negative()
        } else {
            Money::ZERO
        };
        tp + sp
    } else {
        let mut sum = Money::ZERO;
        for base in &r1099_bases {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if (owner == "taxpayer" || (mfj && owner == "spouse"))
                && ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
            {
                let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
                if matches!(code, "1" | "2" | "7" | "S") {
                    sum += ctx.get_money(&format!("{base}.box2a")).non_negative();
                }
            }
        }
        sum
    };

    let mut pension_taxable = Money::ZERO;
    for base in &r1099_bases {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if (owner == "taxpayer" || (mfj && owner == "spouse"))
            && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
        {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                pension_taxable += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    let standalone_fallback = if tp_ira_absent && sp_ira_absent && r1099_bases.is_empty() {
        ctx.get_money("us.f1040.l4b").non_negative() + ctx.get_money("us.f1040.l5b").non_negative()
    } else {
        Money::ZERO
    };

    let public = ctx
        .get_money("mi.retirement.public_benefits")
        .non_negative();
    (ira_taxable + pension_taxable + standalone_fallback).max(public)
}

fn ssa_exempt_count(ctx: &EvalContext) -> usize {
    let filer = usize::from(ctx.get_bool("mi.retirement.ssa_exempt_filer"));
    let spouse = if is_mfj(ctx) {
        usize::from(ctx.get_bool("mi.retirement.ssa_exempt_spouse"))
    } else {
        0
    };
    filer + spouse
}

fn ssa_exempt_addon(ctx: &EvalContext, p: &RetirementParams) -> Money {
    match ssa_exempt_count(ctx) {
        0 => Money::ZERO,
        1 => p.ssa_exempt_addon_one,
        _ => p.ssa_exempt_addon_both,
    }
}

fn retired_by_2013_ssa_exempt(ctx: &EvalContext) -> bool {
    (ctx.get_bool("mi.retirement.retired_by_2013_filer")
        && ctx.get_bool("mi.retirement.ssa_exempt_filer"))
        || (is_mfj(ctx)
            && ctx.get_bool("mi.retirement.retired_by_2013_spouse")
            && ctx.get_bool("mi.retirement.ssa_exempt_spouse"))
}

fn is_tier2_std_ded_eligible(dob: Option<Date>, ctx: &EvalContext) -> bool {
    let Some(d) = dob else {
        return false;
    };
    if d.age_on(TAX_YEAR, 12, 31) < 67 {
        return false;
    }
    let d1946 = Date::new(1946, 1, 1);
    let d1952_end = Date::new(1952, 12, 31);
    let d1953 = Date::new(1953, 1, 1);
    let d1959_jan1 = Date::new(1959, 1, 1);

    (d >= d1946 && d <= d1952_end)
        || (d >= d1953 && d <= d1959_jan1 && retired_by_2013_ssa_exempt(ctx))
}

fn is_tier3_std_ded_eligible(dob: Option<Date>, ctx: &EvalContext) -> bool {
    let Some(d) = dob else {
        return false;
    };
    if d.age_on(TAX_YEAR, 12, 31) < 67 {
        return false;
    }
    let d1953 = Date::new(1953, 1, 1);
    let d1959_jan1 = Date::new(1959, 1, 1);
    d >= d1953 && d <= d1959_jan1 && !is_tier2_std_ded_eligible(Some(d), ctx)
}

fn tier2_potential(ctx: &EvalContext, p: &RetirementParams) -> Money {
    let dob = key_dob(ctx);
    if !is_tier2_std_ded_eligible(dob, ctx) {
        return Money::ZERO;
    }
    let base = if is_mfj(ctx) {
        p.tier2_tier3_std_ded_mfj
    } else {
        p.tier2_tier3_std_ded_single
    };
    let cap = base + ssa_exempt_addon(ctx, p);
    let available = (ctx.get_money("mi.mi1040.l12")
        - ctx.get_money("mi.sch1.l10")
        - ctx.get_money("mi.sch1.l14"))
    .non_negative();
    available.min(cap).round_dollars()
}

fn tier3_potential(ctx: &EvalContext, p: &RetirementParams) -> Money {
    let dob = key_dob(ctx);
    if !is_tier3_std_ded_eligible(dob, ctx) {
        return Money::ZERO;
    }
    let base = if is_mfj(ctx) {
        p.tier2_tier3_std_ded_mfj
    } else {
        p.tier2_tier3_std_ded_single
    };
    let cap = base + ssa_exempt_addon(ctx, p);
    let available = (ctx.get_money("mi.mi1040.l12")
        - ctx.get_money("mi.sch1.l10")
        - ctx.get_money("mi.sch1.l14"))
    .non_negative();
    available.min(cap).round_dollars()
}

fn best_f4884_amount(ctx: &EvalContext) -> Money {
    ctx.get_money("mi.f4884.l16")
        .max(ctx.get_money("mi.f4884.l17"))
        .max(ctx.get_money("mi.f4884.l18"))
        .max(ctx.get_money("mi.f4884.l19"))
}

fn money_node(
    graph: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: Vec<String>,
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    graph.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps,
        move |ctx| Value::Money(compute(ctx)),
    ))
}

const RETIREMENT_INPUT_DEPS: &[&str] = &[
    "us.filing_status",
    "us.taxpayer.dob",
    "us.spouse.dob",
    "us.ira.taxpayer.taxable",
    "us.ira.spouse.taxable",
    "us.f1040.l4b",
    "us.f1040.l5b",
    "us.1099-r.*.**",
    "mi.retirement.public_benefits",
    "mi.retirement.ssa_exempt_filer",
    "mi.retirement.ssa_exempt_spouse",
    "mi.retirement.retired_by_2013_filer",
    "mi.retirement.retired_by_2013_spouse",
    "mi.retirement.police_fire_corrections",
];

fn retirement_deps() -> Vec<String> {
    RETIREMENT_INPUT_DEPS
        .iter()
        .map(|&s| s.to_string())
        .collect()
}

/// Michigan TY2025 [`StateModule`] implementing Form MI-1040, Schedule 1, Schedule W, and Form 4884.
#[derive(Debug, Default, Clone, Copy)]
pub struct Michigan2025;

impl StateModule for Michigan2025 {
    fn state_code(&self) -> &str {
        "mi"
    }

    fn display_name(&self) -> &str {
        "Michigan"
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
        Some("mi.mi1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "mi.mi1040",
                "Form MI-1040 — Michigan Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "mi.sch1",
                "Schedule 1 (MI-1040) — Additions and Subtractions",
            ),
            StateFormMeta::new("mi.f4884", "Form 4884 — Michigan Pension Schedule"),
            StateFormMeta::new(
                "mi.schedulew",
                "Schedule W — Michigan Withholding Tax Schedule",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("mi.summary.total_tax".to_string()),
            refund_or_owed_line: Some("mi.summary.refund_or_owed".to_string()),
            agi_line: Some("mi.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let nonzero =
            |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO) > Money::ZERO;
        match form {
            "mi1040" | "mi.mi1040" => Some(true),
            "sch1" | "mi.sch1" => {
                Some(nonzero("mi.sch1.l9") || nonzero("mi.sch1.l31") || nonzero("mi.sch1.l27"))
            }
            "f4884" | "mi.f4884" => Some(nonzero("mi.sch1.l27")),
            "schedulew" | "mi.schedulew" => {
                Some(nonzero("mi.mi1040.l31") || nonzero("mi.active_duty_military_pay"))
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mi.mi1040.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // mi-treasury.mi1040.2025 p.3; mi-treasury.mi1040-book.2025 p.5 ("Where to Mail Your Return")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Michigan Department of Treasury".into(),
                "Lansing, MI 48929".into(),
            ]
        } else {
            vec![
                "Michigan Department of Treasury".into(),
                "Lansing, MI 48956".into(),
            ]
        };
        // mi-treasury.mi1040-book.2025 pp.4-5, 12; mi-treasury.schedulew.2025 p.2
        let mut attachments = vec![
            "Include all 3 pages of Form MI-1040 and any required Michigan schedules (Schedule 1, Schedule W, Form 4884) in sequence order.".into(),
            "Do not submit W-2 or 1099 forms with your return; report Michigan withholding on Schedule W and retain copies for six years.".into(),
            "Include copies of required federal schedules (Table 3, MI-1040 Booklet p.67); sign and date MI-1040 page 3 (both spouses if joint).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check payable to \"State of Michigan\" with the last 4 digits of your SSN and \"2025 income tax\" on the front of the check.".into(),
            );
            attachments.push(
                "Enclose your payment loose with your return (one check per return; do not staple check to the return).".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();

        graph.register_batch(|g| {
            // Line 7: Michigan filing status (HOH & QSS file as Single)
            g.register_derived(DerivedNodeDef::new(
                "mi.mi1040.l7",
                "2025 Michigan Filing Status",
                "single if federal is single, hoh, or qss; mfj if mfj; mfs if mfs",
                vec![Citation::new(CITE_MI1040)],
                vec!["us.filing_status".into()],
                |ctx| {
                    let status = match ctx.get_str("us.filing_status").unwrap_or("single") {
                        "mfj" => "mfj",
                        "mfs" => "mfs",
                        _ => "single",
                    };
                    Value::Enum(status.to_string())
                },
            ))?;

            // Lines 9a-9f: Exemptions
            let ex = params.exemptions.clone();
            money_node(
                g,
                "mi.mi1040.l9a",
                "Personal exemptions",
                "If claimed as dependent: $0; else (1 + (mfj ? 1 : 0) + us.dependents.count) * $5,800",
                CITE_EXEMPTIONS,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.can_be_claimed_as_dependent".into(),
                    "us.dependents.count".into(),
                ],
                move |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        return Money::ZERO;
                    }
                    let filers = if is_mfj(ctx) { 2i64 } else { 1i64 };
                    let deps = ctx.get_integer("us.dependents.count").max(0);
                    let count = filers + deps;
                    Money::from_cents(ex.personal.cents() * count).round_dollars()
                },
            )?;

            let special_amt = params.exemptions.special_disability;
            money_node(
                g,
                "mi.mi1040.l9b",
                "Special exemptions (deaf, blind, certain disabilities)",
                "mi.special_exemption_count * $3,400",
                CITE_EXEMPTIONS,
                vec!["mi.special_exemption_count".into()],
                move |ctx| {
                    let count = ctx.get_integer("mi.special_exemption_count").max(0);
                    Money::from_cents(special_amt.cents() * count).round_dollars()
                },
            )?;

            let vet_amt = params.exemptions.disabled_veteran;
            money_node(
                g,
                "mi.mi1040.l9c",
                "Qualified disabled veterans",
                "mi.disabled_veteran_count * $500",
                CITE_EXEMPTIONS,
                vec!["mi.disabled_veteran_count".into()],
                move |ctx| {
                    let count = ctx.get_integer("mi.disabled_veteran_count").max(0);
                    Money::from_cents(vet_amt.cents() * count).round_dollars()
                },
            )?;

            let stillbirth_amt = params.exemptions.stillbirth;
            money_node(
                g,
                "mi.mi1040.l9d",
                "Certificates of Stillbirth",
                "mi.stillbirth_cert_count * $5,800",
                CITE_EXEMPTIONS,
                vec!["mi.stillbirth_cert_count".into()],
                move |ctx| {
                    let count = ctx.get_integer("mi.stillbirth_cert_count").max(0);
                    Money::from_cents(stillbirth_amt.cents() * count).round_dollars()
                },
            )?;

            let dep_filer_amt = params.exemptions.dependent_filer;
            money_node(
                g,
                "mi.mi1040.l9e",
                "Claimed as dependent exemption",
                "$1,500 if us.taxpayer.can_be_claimed_as_dependent, else $0",
                CITE_EXEMPTIONS,
                vec!["us.taxpayer.can_be_claimed_as_dependent".into()],
                move |ctx| {
                    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        dep_filer_amt
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l9f",
                "Total exemption allowance",
                "l9a + l9b + l9c + l9d + l9e",
                CITE_EXEMPTIONS,
                vec![
                    "mi.mi1040.l9a".into(),
                    "mi.mi1040.l9b".into(),
                    "mi.mi1040.l9c".into(),
                    "mi.mi1040.l9d".into(),
                    "mi.mi1040.l9e".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l9a")
                        + ctx.get_money("mi.mi1040.l9b")
                        + ctx.get_money("mi.mi1040.l9c")
                        + ctx.get_money("mi.mi1040.l9d")
                        + ctx.get_money("mi.mi1040.l9e"))
                    .round_dollars()
                },
            )?;

            // Line 10-12: Federal AGI & Schedule 1 Additions
            money_node(
                g,
                "mi.mi1040.l10",
                "Adjusted Gross Income from U.S. Form 1040",
                "us.f1040.l11b (fallback us.f1040.l11a), rounded to whole dollars",
                CITE_MI1040,
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "mi.sch1.l9",
                "Schedule 1 Total Additions",
                "$0 in Tier 1 (Schedule 1 additions trigger Unsupported)",
                CITE_SCH1,
                vec![],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "mi.mi1040.l11",
                "Additions from Schedule 1, line 9",
                "mi.sch1.l9",
                CITE_MI1040,
                vec!["mi.sch1.l9".into()],
                |ctx| ctx.get_money("mi.sch1.l9").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l12",
                "Total income before subtractions",
                "mi.mi1040.l10 + mi.mi1040.l11",
                CITE_MI1040,
                vec!["mi.mi1040.l10".into(), "mi.mi1040.l11".into()],
                |ctx| (ctx.get_money("mi.mi1040.l10") + ctx.get_money("mi.mi1040.l11")).round_dollars(),
            )?;

            // Schedule 1 Subtractions & Form 4884
            let us_gov_rate = params.subtractions.us_gov_obligations_exempt_rate;
            money_node(
                g,
                "mi.sch1.l10",
                "Income from U.S. government obligations",
                "100% of us.1099-int.*.box3 included in AGI",
                CITE_SCH1,
                vec![
                    "us.1099-int.*.box3".into(),
                    "us.1099-int.*.box12".into(),
                    "us.1099-int.*.is_interest_net_of_premium".into(),
                    "us.1099-int.*.is_amortization_elected".into(),
                    "us.1099-int.*.previously_reported_interest".into(),
                ],
                move |ctx| {
                    sum_us_treasury_interest(ctx)
                        .mul_rate(us_gov_rate)
                        .round_dollars()
                },
            )?;

            let ss_rate = params.subtractions.social_security_exempt_rate;
            money_node(
                g,
                "mi.sch1.l14",
                "Taxable Social Security benefits or active-duty military pay",
                "100% of us.f1040.l6b + mi.active_duty_military_pay",
                CITE_SCH1,
                vec!["us.f1040.l6b".into(), "mi.active_duty_military_pay".into()],
                move |ctx| {
                    (ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate(ss_rate)
                        + ctx.get_money("mi.active_duty_military_pay").non_negative())
                    .round_dollars()
                },
            )?;

            // Form 4884 Sections A-D
            let ret_a = params.retirement.clone();
            money_node(
                g,
                "mi.f4884.l16",
                "Form 4884 Section A Retirement Subtraction",
                "Public retirement benefits + private retirement up to remaining $65,897 / $131,794 cap (born < 1946 or police/fire/corrections)",
                CITE_F4884,
                retirement_deps(),
                move |ctx| {
                    let dob = key_dob(ctx);
                    let eligible = dob.is_some_and(|d| d < Date::new(1946, 1, 1))
                        || ctx.get_bool("mi.retirement.police_fire_corrections");
                    if !eligible {
                        return Money::ZERO;
                    }
                    let total = total_taxable_retirement_benefits(ctx);
                    let public = ctx
                        .get_money("mi.retirement.public_benefits")
                        .non_negative()
                        .min(total);
                    let private = (total - public).non_negative();
                    let cap = if is_mfj(ctx) {
                        ret_a.section_a_max_mfj
                    } else {
                        ret_a.section_a_max_single
                    };
                    let remaining_cap = (cap - public).non_negative();
                    (public + private.min(remaining_cap)).round_dollars()
                },
            )?;

            let ret_b = params.retirement.clone();
            money_node(
                g,
                "mi.f4884.l17",
                "Form 4884 Section B Retirement Subtraction",
                "Worksheet 3.1 ($20,000 / $40,000 + $15,000 / $30,000 SSA-exempt add-ons) for 1946-1952 or pre-2013 SSA-exempt retirees",
                CITE_F4884,
                retirement_deps(),
                move |ctx| {
                    let Some(dob) = key_dob(ctx) else {
                        return Money::ZERO;
                    };
                    let in_1946_1952 =
                        dob >= Date::new(1946, 1, 1) && dob <= Date::new(1952, 12, 31);
                    let pre_2013 =
                        dob >= Date::new(1953, 1, 1) && retired_by_2013_ssa_exempt(ctx);
                    if !in_1946_1952 && !pre_2013 {
                        return Money::ZERO;
                    }
                    let total = total_taxable_retirement_benefits(ctx);
                    let base = if is_mfj(ctx) {
                        ret_b.section_b_base_mfj
                    } else {
                        ret_b.section_b_base_single
                    };
                    let cap = base + ssa_exempt_addon(ctx, &ret_b);
                    total.min(cap).round_dollars()
                },
            )?;

            let ret_c = params.retirement.clone();
            money_node(
                g,
                "mi.f4884.l18",
                "Form 4884 Section C Retirement Subtraction",
                "Worksheet 3.2 (up to $15,000 / $30,000 for SSA-exempt age 62+, born 1959-01-02..1964-01-01)",
                CITE_F4884,
                retirement_deps(),
                move |ctx| {
                    let Some(dob) = key_dob(ctx) else {
                        return Money::ZERO;
                    };
                    if dob < Date::new(1959, 1, 2) || dob > Date::new(1964, 1, 1) {
                        return Money::ZERO;
                    }
                    let count = ssa_exempt_count(ctx);
                    if count == 0 {
                        return Money::ZERO;
                    }
                    let cap = Money::from_cents(
                        ret_c.section_c_ssa_exempt_per_person.cents() * (count as i64),
                    );
                    total_taxable_retirement_benefits(ctx)
                        .min(cap)
                        .round_dollars()
                },
            )?;

            let ret_d = params.retirement.clone();
            money_node(
                g,
                "mi.f4884.l19",
                "Form 4884 Section D Retirement Subtraction (2025 75% Phase-In)",
                "Worksheet 3.3: min(qualifying retirement benefits, $49,423 single/MFS or $98,846 MFJ) for 1946-1966 birth cohort",
                CITE_F4884,
                retirement_deps(),
                move |ctx| {
                    let Some(dob) = key_dob(ctx) else {
                        return Money::ZERO;
                    };
                    if dob < Date::new(1946, 1, 1) || dob > Date::new(1966, 12, 31) {
                        return Money::ZERO;
                    }
                    let cap = if is_mfj(ctx) {
                        ret_d.section_d_max_mfj
                    } else {
                        ret_d.section_d_max_single
                    };
                    total_taxable_retirement_benefits(ctx)
                        .min(cap)
                        .round_dollars()
                },
            )?;

            let mut election_deps = retirement_deps();
            election_deps.extend([
                "mi.f4884.l16".into(),
                "mi.f4884.l17".into(),
                "mi.f4884.l18".into(),
                "mi.f4884.l19".into(),
                "mi.mi1040.l12".into(),
                "mi.sch1.l10".into(),
                "mi.sch1.l14".into(),
            ]);

            let ret_t2 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l25",
                "Tier 2 Michigan Standard Deduction",
                "Worksheet 2 Line 7 if key person age >= 67 and Tier 2 eligible and strictly exceeds Form 4884",
                CITE_SCH1,
                election_deps.clone(),
                move |ctx| {
                    let t2 = tier2_potential(ctx, &ret_t2);
                    if t2 > best_f4884_amount(ctx) {
                        t2
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let ret_t3 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l26",
                "Tier 3 Michigan Standard Deduction",
                "Worksheet 2 Line 11 if key person age >= 67 and Tier 3 eligible and strictly exceeds Form 4884",
                CITE_SCH1,
                election_deps.clone(),
                move |ctx| {
                    let t2 = tier2_potential(ctx, &ret_t3);
                    let best4884 = best_f4884_amount(ctx);
                    if t2 > best4884 {
                        return Money::ZERO;
                    }
                    let t3 = tier3_potential(ctx, &ret_t3);
                    if t3 > best4884 {
                        t3
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let ret_l27 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l27",
                "Retirement / Pension Benefits Subtraction",
                "Most beneficial Form 4884 line (l16, l17, l18, or l19), mutually exclusive with Lines 25/26",
                CITE_SCH1,
                election_deps,
                move |ctx| {
                    let best4884 = best_f4884_amount(ctx);
                    let t2 = tier2_potential(ctx, &ret_l27);
                    let t3 = tier3_potential(ctx, &ret_l27);
                    if t2 > best4884 || t3 > best4884 {
                        Money::ZERO
                    } else {
                        best4884
                    }
                },
            )?;

            let ret_l28 = params.retirement.clone();
            money_node(
                g,
                "mi.sch1.l28",
                "Dividend / Interest / Capital Gains Deduction (born prior to 1946)",
                "min(interest + dividends + cap gains in AGI, max(0, ($14,688 or $29,376) - l27))",
                CITE_SCH1,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.dob".into(),
                    "us.spouse.dob".into(),
                    "us.f1040.l2b".into(),
                    "us.f1040.l3b".into(),
                    "us.f1040.l7a".into(),
                    "mi.sch1.l27".into(),
                ],
                move |ctx| {
                    let Some(dob) = key_dob(ctx) else {
                        return Money::ZERO;
                    };
                    if dob >= Date::new(1946, 1, 1) {
                        return Money::ZERO;
                    }
                    let cap = if is_mfj(ctx) {
                        ret_l28.senior_investment_max_mfj
                    } else {
                        ret_l28.senior_investment_max_single
                    };
                    let remaining_cap = (cap - ctx.get_money("mi.sch1.l27")).non_negative();
                    let inv_income = (ctx.get_money("us.f1040.l2b").non_negative()
                        + ctx.get_money("us.f1040.l3b").non_negative()
                        + ctx.get_money("us.f1040.l7a").non_negative())
                    .non_negative();
                    inv_income.min(remaining_cap).round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.sch1.l31",
                "Schedule 1 Total Subtractions",
                "l10 + l14 + l25 + l26 + l27 + l28",
                CITE_SCH1,
                vec![
                    "mi.sch1.l10".into(),
                    "mi.sch1.l14".into(),
                    "mi.sch1.l25".into(),
                    "mi.sch1.l26".into(),
                    "mi.sch1.l27".into(),
                    "mi.sch1.l28".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.sch1.l10")
                        + ctx.get_money("mi.sch1.l14")
                        + ctx.get_money("mi.sch1.l25")
                        + ctx.get_money("mi.sch1.l26")
                        + ctx.get_money("mi.sch1.l27")
                        + ctx.get_money("mi.sch1.l28"))
                    .round_dollars()
                },
            )?;

            // MI-1040 Lines 13-25
            money_node(
                g,
                "mi.mi1040.l13",
                "Subtractions from Schedule 1, line 31",
                "mi.sch1.l31",
                CITE_MI1040,
                vec!["mi.sch1.l31".into()],
                |ctx| ctx.get_money("mi.sch1.l31").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l14",
                "Income subject to tax",
                "max(0, mi.mi1040.l12 - mi.mi1040.l13)",
                CITE_MI1040,
                vec!["mi.mi1040.l12".into(), "mi.mi1040.l13".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l12") - ctx.get_money("mi.mi1040.l13"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l15",
                "Exemption allowance",
                "mi.mi1040.l9f",
                CITE_MI1040,
                vec!["mi.mi1040.l9f".into()],
                |ctx| ctx.get_money("mi.mi1040.l9f").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l16",
                "Taxable income",
                "max(0, mi.mi1040.l14 - mi.mi1040.l15)",
                CITE_MI1040,
                vec!["mi.mi1040.l14".into(), "mi.mi1040.l15".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l14") - ctx.get_money("mi.mi1040.l15"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let flat_rate = params.flat_tax.rate;
            money_node(
                g,
                "mi.mi1040.l17",
                "Michigan Income Tax",
                "eval_flat_tax(mi.mi1040.l16, 4.25%).round_dollars()",
                CITE_RATE,
                vec!["mi.mi1040.l16".into()],
                move |ctx| eval_flat_tax(ctx.get_money("mi.mi1040.l16"), flat_rate).round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l21",
                "Income Tax after nonrefundable credits",
                "mi.mi1040.l17 ($0 nonrefundable credits in Tier 1)",
                CITE_MI1040,
                vec!["mi.mi1040.l17".into()],
                |ctx| ctx.get_money("mi.mi1040.l17").round_dollars(),
            )?;

            money_node(
                g,
                "mi.mi1040.l25",
                "Total Tax Liability",
                "mi.mi1040.l21",
                CITE_MI1040,
                vec!["mi.mi1040.l21".into()],
                |ctx| ctx.get_money("mi.mi1040.l21").round_dollars(),
            )?;

            // Refundable Credits & Payments (Lines 28a-39)
            money_node(
                g,
                "mi.mi1040.l28a",
                "Federal Earned Income Tax Credit",
                "us.f1040.l27a",
                CITE_EITC,
                vec!["us.f1040.l27a".into()],
                |ctx| ctx.get_money("us.f1040.l27a").non_negative().round_dollars(),
            )?;

            let eitc_rate = params.credits.eitc_rate;
            money_node(
                g,
                "mi.mi1040.l28b",
                "Michigan Earned Income Tax Credit",
                "30% of Federal EIC (mi.mi1040.l28a), rounded to whole dollars",
                CITE_EITC,
                vec!["mi.mi1040.l28a".into()],
                move |ctx| {
                    ctx.get_money("mi.mi1040.l28a")
                        .mul_rate(eitc_rate)
                        .round_dollars()
                },
            )?;

            let mut l31_deps = Vec::new();
            l31_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l31_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "mi.mi1040.l31",
                "Michigan tax withheld (Schedule W)",
                "Sum of W-2 Box 17 + 1099/W-2G withholding where state = \"MI\", rounded to whole dollars",
                CITE_PAYMENTS,
                l31_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "MI") + sum_state_1099_withholding(ctx, "MI"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l32",
                "Estimated tax, extension, & 2024 credit forward",
                "mi.estimated_payments",
                CITE_PAYMENTS,
                vec!["mi.estimated_payments".into()],
                |ctx| {
                    ctx.get_money("mi.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l34",
                "Total refundable credits and payments",
                "l28b + l31 + l32",
                CITE_PAYMENTS,
                vec![
                    "mi.mi1040.l28b".into(),
                    "mi.mi1040.l31".into(),
                    "mi.mi1040.l32".into(),
                ],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l28b")
                        + ctx.get_money("mi.mi1040.l31")
                        + ctx.get_money("mi.mi1040.l32"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l36",
                "You Owe",
                "max(0, mi.mi1040.l25 - mi.mi1040.l34)",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l25".into(), "mi.mi1040.l34".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l25") - ctx.get_money("mi.mi1040.l34"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l37",
                "Overpayment",
                "max(0, mi.mi1040.l34 - mi.mi1040.l25)",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l34".into(), "mi.mi1040.l25".into()],
                |ctx| {
                    (ctx.get_money("mi.mi1040.l34") - ctx.get_money("mi.mi1040.l25"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "mi.mi1040.l39",
                "Refund",
                "mi.mi1040.l37",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l37".into()],
                |ctx| ctx.get_money("mi.mi1040.l37").round_dollars(),
            )?;

            // Summary nodes
            money_node(
                g,
                "mi.summary.agi",
                "Michigan AGI summary",
                "mi.mi1040.l10",
                CITE_MI1040,
                vec!["mi.mi1040.l10".into()],
                |ctx| ctx.get_money("mi.mi1040.l10"),
            )?;

            money_node(
                g,
                "mi.summary.total_tax",
                "Michigan Total Tax summary",
                "mi.mi1040.l25",
                CITE_MI1040,
                vec!["mi.mi1040.l25".into()],
                |ctx| ctx.get_money("mi.mi1040.l25"),
            )?;

            money_node(
                g,
                "mi.summary.refund_or_owed",
                "Michigan Refund (+) or Amount Owed (-)",
                "mi.mi1040.l34 - mi.mi1040.l25",
                CITE_PAYMENTS,
                vec!["mi.mi1040.l34".into(), "mi.mi1040.l25".into()],
                |ctx| ctx.get_money("mi.mi1040.l34") - ctx.get_money("mi.mi1040.l25"),
            )?;

            // Scope guard
            g.register_derived(DerivedNodeDef::new(
                "mi.scope",
                "Michigan Tier 1 scope boundary check",
                "Emits Unsupported for non-full-year residency, City Income Tax (mi.local_tax_applicable), other-state credit, SE tax addback (us.sch1.l15), use tax, or mi.unsupported.*",
                vec![Citation::new(CITE_SCOPE)],
                vec![
                    "mi.residency".into(),
                    "mi.local_tax_applicable".into(),
                    "mi.other_state_credit_claimed".into(),
                    "us.sch1.l15".into(),
                    "mi.use_tax".into(),
                    "mi.estimated_payments".into(),
                    "mi.active_duty_military_pay".into(),
                    "mi.retirement.public_benefits".into(),
                    "mi.special_exemption_count".into(),
                    "mi.disabled_veteran_count".into(),
                    "mi.stillbirth_cert_count".into(),
                    "mi.unsupported.*".into(),
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("mi.residency")
                        && !res.is_empty()
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            format!("Michigan residency {res:?} requires Schedule NR and is outside Tier 1 full-year resident scope"),
                            vec!["mi.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("mi.local_tax_applicable") {
                        ctx.emit_unsupported(
                            "Michigan City Income Tax (e.g., City of Detroit Forms 5118/5119/5120) is outside Tier 1 scope",
                            vec!["mi.local_tax_applicable".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("mi.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Michigan credit for income tax imposed outside Michigan (MI-1040 Line 18) is outside Tier 1 scope",
                            vec!["mi.other_state_credit_claimed".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("us.sch1.l15") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Michigan Schedule 1 Line 2 addback of federal self-employment tax deduction is outside Tier 1 scope",
                            vec!["us.sch1.l15".into()],
                            Some("mi-treasury.schedule1-instr.2025 p.13, Line 2".into()),
                        );
                    }

                    if !ctx.get_money("mi.use_tax").is_zero() {
                        ctx.emit_unsupported(
                            "Michigan Use Tax (MI-1040 Line 24 / Worksheet 1) is outside Tier 1 scope",
                            vec!["mi.use_tax".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    for money_id in [
                        "mi.use_tax",
                        "mi.estimated_payments",
                        "mi.active_duty_military_pay",
                        "mi.retirement.public_benefits",
                    ] {
                        if ctx.get_money(money_id).is_negative() {
                            ctx.emit_error(
                                format!("{money_id} cannot be negative"),
                                vec![money_id.into()],
                                Some(CITE_MI1040.into()),
                            );
                        }
                    }

                    for count_id in [
                        "mi.special_exemption_count",
                        "mi.disabled_veteran_count",
                        "mi.stillbirth_cert_count",
                    ] {
                        if ctx.get_integer(count_id) < 0 {
                            ctx.emit_error(
                                format!("{count_id} cannot be negative"),
                                vec![count_id.into()],
                                Some(CITE_EXEMPTIONS.into()),
                            );
                        }
                    }

                    for (key, val) in ctx.query("mi.unsupported.*") {
                        if !matches!(val, Value::Absent | Value::Bool(false)) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Michigan Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.into()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            ))?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let params = Params::load();
        register_tier1_resident_interview(registry, "mi", "Michigan", &params.regime.source, true);

        registry.register_question(
            QuestionDef::new(
                "mi.special_exemption_count",
                QuestionKind::Count,
                "mi",
                "Special disability exemptions (deaf, blind, paraplegic, quadriplegic, hemiplegic, totally/permanently disabled)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.disabled_veteran_count",
                QuestionKind::Count,
                "mi",
                "Qualified disabled veteran exemptions (Line 9c)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.stillbirth_cert_count",
                QuestionKind::Count,
                "mi",
                "Certificates of Stillbirth exemptions (Line 9d)",
            )
            .with_citation(&params.exemptions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.active_duty_military_pay",
                QuestionKind::Money,
                "mi",
                "Active-duty U.S. Armed Forces military pay included in AGI (Schedule 1 Line 14)",
            )
            .with_citation(&params.subtractions.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.public_benefits",
                QuestionKind::Money,
                "mi",
                "Qualifying federal civil service / Michigan state & local public retirement benefits (Form 4884)",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.ssa_exempt_filer",
                QuestionKind::Bool,
                "mi",
                "Taxpayer received retirement benefits from SSA-exempt governmental employment",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.ssa_exempt_spouse",
                QuestionKind::Bool,
                "mi",
                "Spouse received retirement benefits from SSA-exempt governmental employment",
            )
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.retired_by_2013_filer",
                QuestionKind::Bool,
                "mi",
                "Taxpayer retired as of Jan. 1, 2013 with SSA-exempt benefits",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.retired_by_2013_spouse",
                QuestionKind::Bool,
                "mi",
                "Spouse retired as of Jan. 1, 2013 with SSA-exempt benefits",
            )
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.retirement.police_fire_corrections",
                QuestionKind::Bool,
                "mi",
                "Qualified fire, police, or county corrections retiree (Form 4884 Line 6a)",
            )
            .with_citation(&params.retirement.source),
        );

        registry.register_question(
            QuestionDef::new(
                "mi.use_tax",
                QuestionKind::Money,
                "mi",
                "Michigan Use Tax owed (MI-1040 Line 24)",
            )
            .with_citation(CITE_SCOPE),
        );
    }
}

/// Builds the Michigan TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Michigan2025)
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
        m.register_rules(&mut graph).expect("mi register_rules");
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
            let val = graph.get_value(line_id);
            let exp_trimmed = expected_str.trim();
            let matched = val.to_scenario_string().as_deref() == Some(exp_trimmed)
                || val.to_display_string().as_deref() == Some(exp_trimmed)
                || matches!(
                    (val.as_money(), exp_trimmed.parse::<Money>()),
                    (Some(a), Ok(e)) if a == e
                )
                || matches!(
                    (val.as_integer(), exp_trimmed.parse::<i64>()),
                    (Some(a), Ok(e)) if a == e
                );
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.regime.regime, "flat_tax");
        assert_eq!(p.regime.primary_form, "MI-1040");
        assert_eq!(p.flat_tax.rate, Rate::percent("4.25").unwrap());
        assert_eq!(p.exemptions.personal, Money::from_dollars(5_800));
        assert_eq!(p.exemptions.special_disability, Money::from_dollars(3_400));
        assert_eq!(p.exemptions.disabled_veteran, Money::from_dollars(500));
        assert_eq!(p.exemptions.stillbirth, Money::from_dollars(5_800));
        assert_eq!(p.exemptions.dependent_filer, Money::from_dollars(1_500));
        assert_eq!(
            p.retirement.section_d_max_single,
            Money::from_dollars(49_423)
        );
        assert_eq!(p.retirement.section_d_max_mfj, Money::from_dollars(98_846));
        assert_eq!(p.credits.eitc_rate, Rate::percent("30").unwrap());

        let bad = PARAMS_TOML.replace("eitc_rate", "eitc_ratee");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "mi");
        assert_eq!(m.display_name(), "Michigan");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Flat);
        assert_eq!(m.primary_form(), Some("mi.mi1040"));
        assert!(m.forms().iter().any(|f| f.id == "mi.mi1040"));
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("mi.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("mi.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("mi.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("mi.residency"));
        assert!(interview.asks("mi.estimated_payments"));
        assert!(interview.asks("mi.other_state_credit_claimed"));
        assert!(interview.asks("mi.local_tax_applicable"));
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mi/mi-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mi/mi-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mi/mi-senior-ss-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mi/mi-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_city_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mi/mi-high-earner-city-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["mi.local_tax_applicable".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn hoh_maps_to_single_dependent_filer_and_eitc_and_senior_tiers() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // HOH filer who can be claimed as dependent -> MI filing status single, l9a=$0, l9e=$1,500
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(1_000)));
        assert_eq!(g.get_value("mi.mi1040.l7").as_str(), Some("single"));
        assert_eq!(g.get_value("mi.mi1040.l9a").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("mi.mi1040.l9e").as_money(),
            Some(Money::from_dollars(1_500))
        );
        assert_eq!(
            g.get_value("mi.mi1040.l28b").as_money(),
            Some(Money::from_dollars(300))
        );

        // Pre-1946 retiree with $40k public + $40k private pension + $20k interest -> Section A & Sch1 Line 28
        g.set_value(
            "us.taxpayer.can_be_claimed_as_dependent",
            Value::Bool(false),
        );
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1944, 5, 1)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_000)));
        g.set_value("us.f1040.l5b", Value::Money(Money::from_dollars(80_000)));
        g.set_value("us.f1040.l2b", Value::Money(Money::from_dollars(20_000)));
        g.set_value(
            "mi.retirement.public_benefits",
            Value::Money(Money::from_dollars(40_000)),
        );
        // Remaining Section A cap = 65,897 - 40,000 = 25,897 -> total = 40,000 + 25,897 = 65,897
        assert_eq!(
            g.get_value("mi.f4884.l16").as_money(),
            Some(Money::from_dollars(65_897))
        );
        assert_eq!(
            g.get_value("mi.sch1.l27").as_money(),
            Some(Money::from_dollars(65_897))
        );
        // Senior investment cap (14,688 - 65,897) floored at 0
        assert_eq!(g.get_value("mi.sch1.l28").as_money(), Some(Money::ZERO));

        // If pension was $10,000 (all private) -> l27 = $10,000, l28 = min($20,000, $14,688 - $10,000) = $4,688
        g.set_value("mi.retirement.public_benefits", Value::Money(Money::ZERO));
        g.set_value("us.f1040.l5b", Value::Money(Money::from_dollars(10_000)));
        assert_eq!(
            g.get_value("mi.sch1.l27").as_money(),
            Some(Money::from_dollars(10_000))
        );
        assert_eq!(
            g.get_value("mi.sch1.l28").as_money(),
            Some(Money::from_dollars(4_688))
        );
    }

    #[test]
    fn se_tax_addback_triggers_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.sch1.l15", Value::Money(Money::from_dollars(1_200)));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(unsupported[0].ids, vec!["us.sch1.l15".to_string()]);
    }

    #[test]
    fn worksheet2_tier2_tier3_and_section_c_ssa_exempt() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Single age 68 (born 1957-04-01, Tier 3) with $30k wages/interest and $0 pension:
        // Tier 3 MI standard deduction = $20,000, Form 4884 = $0 -> Sch 1 Line 26 = $20,000
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1957, 4, 1)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(30_000)));
        assert_eq!(g.get_value("mi.sch1.l25").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("mi.sch1.l26").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(g.get_value("mi.sch1.l27").as_money(), Some(Money::ZERO));

        // Born 1950-04-01 (age 75, Tier 2) with $30k non-pension income -> Sch 1 Line 25 = $20,000
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1950, 4, 1)));
        assert_eq!(
            g.get_value("mi.sch1.l25").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(g.get_value("mi.sch1.l26").as_money(), Some(Money::ZERO));

        // Born 1962-06-01 (age 63, Section C/D) with SSA-exempt $15k pension -> Section D $15k
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 6, 1)));
        g.set_value("mi.retirement.ssa_exempt_filer", Value::Bool(true));
        g.set_value("us.f1040.l5b", Value::Money(Money::from_dollars(15_000)));
        assert_eq!(
            g.get_value("mi.f4884.l18").as_money(),
            Some(Money::from_dollars(15_000))
        );
        assert_eq!(
            g.get_value("mi.f4884.l19").as_money(),
            Some(Money::from_dollars(15_000))
        );
        assert_eq!(
            g.get_value("mi.sch1.l27").as_money(),
            Some(Money::from_dollars(15_000))
        );
    }

    #[test]
    fn form_required_and_export_cover_refund_zero_and_balance_due() {
        let m = Michigan2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert_eq!(m.form_required("mi1040", &g), Some(true));
        assert_eq!(m.form_required("mi.mi1040", &g), Some(true));
        assert_eq!(m.form_required("sch1", &g), Some(false));
        assert_eq!(m.form_required("mi.sch1", &g), Some(false));
        assert_eq!(m.form_required("f4884", &g), Some(false));
        assert_eq!(m.form_required("mi.f4884", &g), Some(false));
        assert_eq!(m.form_required("schedulew", &g), Some(false));
        assert_eq!(m.form_required("mi.schedulew", &g), Some(false));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("mi.sch1.l31", Value::Money(Money::from_dollars(500)));
        assert_eq!(m.form_required("sch1", &g), Some(true));
        assert_eq!(m.form_required("f4884", &g), Some(false));

        g.set_value("mi.sch1.l27", Value::Money(Money::from_dollars(1_000)));
        assert_eq!(m.form_required("f4884", &g), Some(true));

        g.set_value("mi.mi1040.l31", Value::Money(Money::from_dollars(250)));
        assert_eq!(m.form_required("schedulew", &g), Some(true));

        // Refund return -> Lansing, MI 48956
        g.set_value("mi.mi1040.l36", Value::Money(Money::ZERO));
        g.set_value("mi.mi1040.l39", Value::Money(Money::from_dollars(120)));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert_eq!(
            cover_ref.mailing_address,
            vec![
                "Michigan Department of Treasury".to_string(),
                "Lansing, MI 48956".to_string()
            ]
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));
        assert!(
            !cover_ref
                .attachments
                .iter()
                .any(|s| s.contains("State of Michigan"))
        );

        // Zero-due return -> Lansing, MI 48956
        g.set_value("mi.mi1040.l39", Value::Money(Money::ZERO));
        let cover_zero = m.export_cover(&g).expect("export cover zero");
        assert_eq!(
            cover_zero.mailing_address,
            vec![
                "Michigan Department of Treasury".to_string(),
                "Lansing, MI 48956".to_string()
            ]
        );

        // Balance-due return -> Lansing, MI 48929 + payment instructions
        g.set_value("mi.mi1040.l36", Value::Money(Money::from_dollars(340)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert_eq!(
            cover_due.mailing_address,
            vec![
                "Michigan Department of Treasury".to_string(),
                "Lansing, MI 48929".to_string()
            ]
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("State of Michigan"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
