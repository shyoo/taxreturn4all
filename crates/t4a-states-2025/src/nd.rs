//! North Dakota TY2025 individual income tax module (`nd` — Form ND-1).
//!
//! Implements Tier 1 full-year North Dakota resident core (`StateTaxRegime::Progressive`)
//! per `research/specs/2025/nd/resident.md` and `params/nd.toml`:
//! - Perpetual conformity to Federal Taxable Income (`nd.nd1.l1b` = `us.f1040.l15`,
//!   or negative `us.f1040.l11a - us.f1040.l12e - us.f1040.l13a - us.f1040.l13b`)
//! - Statutory Form ND-1 subtractions: U.S. obligations interest (`l5`), 40% net long-term
//!   capital gain exclusion (`l6`), U.S. Railroad Retirement Board benefits (`l8`),
//!   40% qualified dividend exclusion (`l13`), 100% military retirement pay exclusion (`l14`),
//!   and 100% Social Security benefit exclusion (`l15`)
//! - TY2025 consolidated 3-bracket schedule (`0% / 1.95% / 2.50%` under 2023 HB 1158)
//!   with `$50`-band midpoint Tax Table lookup for taxable income `< $100,000` and
//!   Tax Rate Schedules for `>= $100,000`
//! - Marriage Penalty Credit (`l22`, up to `$312`) using Tax Rate Schedules
//! - `$5.00` de minimis overpayment / refund / tax due threshold on Lines 29, 32, 33
//!   (while keeping `nd.summary.refund_or_owed = l28 - l25` linear)
//! - North Dakota W-2 / 1099 / W-2G withholding (`Box 15 == "ND"`), estimated payments,
//!   and explicit `Unsupported` scope gates (`nd.scope`).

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

/// Verbatim North Dakota TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nd.toml");

const CITE_ND1: &str =
    "nd-stc.nd1.2025 pp.1-2; nd-stc.nd1-booklet.2025 pp.11-16; N.D.C.C. § 57-38-30.3";
const CITE_SUBS: &str =
    "nd-stc.nd1.2025 p.1 Lines 5-17; nd-stc.nd1-booklet.2025 pp.12-13; N.D.C.C. § 57-38-30.3(2)";
const CITE_TAX: &str =
    "nd-stc.tax-tables.2025 pp.1-8; nd-stc.nd1-booklet.2025 pp.14, 20-27; N.D.C.C. § 57-38-30.3(1)";
const CITE_MPC: &str = "nd-stc.nd1.2025 p.2 Line 22; nd-stc.nd1-booklet.2025 pp.14-15 Marriage Penalty Credit Worksheet";
const CITE_PAYMENTS: &str = "nd-stc.nd1.2025 p.2 Lines 26-37; nd-stc.nd1-booklet.2025 pp.15-16";
const CITE_SCOPE: &str = "nd-stc.nd1-booklet.2025 pp.4-6, 11-15; nd-stc.nd1nr.2025; nd-stc.nd1sa.2025; nd-stc.nd1tc.2025";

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
    pub source: String,
    #[serde(default)]
    pub note: String,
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
pub struct ExclusionsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub net_ltcg_exclusion_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rrb_benefits_rate: Rate,
    pub college_save_limit_single: Money,
    pub college_save_limit_mfj: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub qualified_dividend_exclusion_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exclusion_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exclusion_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarriagePenaltyCreditParams {
    pub source: String,
    pub note: String,
    pub joint_taxable_income_over: Money,
    pub lower_qualified_income_over: Money,
    pub max_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentThresholdsParams {
    pub source: String,
    pub note: String,
    pub min_overpayment: Money,
    pub min_refund: Money,
    pub min_tax_due: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrimaryResidenceCreditParams {
    pub source: String,
    pub note: String,
    pub max_property_tax_credit: Money,
    pub administered_on_nd1: bool,
}

/// Verified TY2025 North Dakota tax parameters from `params/nd.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: ByStatus<Vec<Bracket>>,
    pub exclusions: ExclusionsParams,
    pub marriage_penalty_credit: MarriagePenaltyCreditParams,
    pub payment_thresholds: PaymentThresholdsParams,
    pub primary_residence_credit: PrimaryResidenceCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/nd.toml"))
    }
}

fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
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
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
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

fn eval_nd_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    let taxable = taxable.non_negative().round_dollars();
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.get(status);
    let table_threshold = Money::from_dollars(100_000);
    if taxable < table_threshold {
        let dollars = taxable.cents() / 100;
        let band_lo = (dollars / 50) * 50;
        let midpoint = Money::from_dollars(band_lo + 25);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        eval_brackets(taxable, brackets).round_dollars()
    }
}

fn spouse_qualified_income(ctx: &EvalContext, person: &str) -> Money {
    let mut wages = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        if ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer") == person {
            wages += ctx.get_money(&format!("{base}.box1"));
        }
    }

    let net_se = ctx.get_money(&format!("us.schse.{person}.l3"))
        - ctx.get_money(&format!("us.schse.{person}.l13"));

    let ira_taxable = ctx.get_money(&format!("us.ira.{person}.taxable"));

    let mut pension_taxable = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        if ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer") == person
            && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
        {
            pension_taxable += ctx.get_money(&format!("{base}.box2a"));
        }
    }

    (wages + net_se + ira_taxable + pension_taxable).non_negative()
}

fn is_nonzero_value(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Money(m) => !m.is_zero(),
        Value::Rate(r) => *r != Rate::ZERO,
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty(),
        Value::Date(_) | Value::Absent => false,
    }
}

/// North Dakota TY2025 [`StateModule`] (Form ND-1 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct NorthDakota2025;

impl StateModule for NorthDakota2025 {
    fn state_code(&self) -> &str {
        "nd"
    }

    fn display_name(&self) -> &str {
        "North Dakota"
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
        Some("nd.nd1")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![StateFormMeta::new(
            "nd.nd1",
            "Form ND-1 — North Dakota Individual Income Tax Return",
        )]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("nd.summary.total_tax".into()),
            refund_or_owed_line: Some("nd.summary.refund_or_owed".into()),
            agi_line: Some("nd.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "nd1" | "nd.nd1" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("nd.nd1.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // nd-stc.nd1-booklet.2025 pp.9, 30 ("Where to file", Form ND-1 p.2 footer)
        let mailing_address = vec![
            "Office of State Tax Commissioner".into(),
            "PO Box 5621".into(),
            "Bismarck, ND 58506-5621".into(),
        ];
        let mut attachments = vec![
            "Attach copies of all W-2, 1099, and W-2G forms showing North Dakota tax withheld.".into(),
            "Attach a complete copy of federal Form 1040 (and Form 1099-R if excluding military retirement).".into(),
            "Sign and date Form ND-1 page 2 (both spouses must sign if filing a joint return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"ND Office of State Tax Commissioner\" with your SSN on it.".into(),
            );
            attachments.push(
                "Enclose Form ND-1V payment voucher loose in the envelope; do not staple payment."
                    .into(),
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
            register_nd1_income_and_subtractions(g, params)?;
            register_nd1_tax_credits_and_payments(g, params)?;
            register_nd_scope(g)?;
            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "nd", "North Dakota", CITE_ND1, false);

        for (fact, kind, label, help, cite) in [
            (
                "nd.reciprocity_mn_mt",
                QuestionKind::Bool,
                "Filing solely for Minnesota/Montana reciprocity withholding refund (Item F)",
                "Check if you are a full-year resident of Minnesota or Montana filing Form ND-1 solely to claim a refund of North Dakota tax withheld under reciprocity.",
                CITE_SCOPE,
            ),
            (
                "nd.military_retirement_pay",
                QuestionKind::Money,
                "Taxable U.S. military retirement pay (ND-1 Line 14)",
                "Taxable U.S. armed forces, reserve, National Guard, or dual-status technician retirement pay (or surviving spouse benefit) included in Form 1040 Line 5b.",
                CITE_SUBS,
            ),
            (
                "nd.rrb_benefits",
                QuestionKind::Money,
                "Taxable U.S. Railroad Retirement Board benefits (ND-1 Line 8)",
                "Taxable U.S. Railroad Retirement Board benefits included in Federal Taxable Income.",
                CITE_SUBS,
            ),
            (
                "nd.rrb_tier1_taxable",
                QuestionKind::Money,
                "Taxable Railroad Retirement Tier 1 benefits included in Form 1040 Line 6b",
                "Portion of Form 1040 Line 6b attributable to Railroad Retirement Tier 1 benefits (claimed on Line 8 rather than Line 15).",
                CITE_SUBS,
            ),
            (
                "nd.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Apply overpayment to 2026 North Dakota estimated tax (ND-1 Line 30)",
                "Amount of your 2025 overpayment on Line 29 to apply to 2026 estimated tax.",
                CITE_PAYMENTS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "nd", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

fn register_nd1_income_and_subtractions(
    g: &mut Graph,
    p: &'static Params,
) -> Result<(), GraphError> {
    money_node(
        g,
        "nd.nd1.l1a",
        "Federal adjusted gross income",
        "us.f1040.l11a",
        CITE_ND1,
        &["us.f1040.l11a"],
        |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
    )?;

    money_node(
        g,
        "nd.nd1.l1b",
        "Federal taxable income",
        "us.f1040.l15 if > 0, else us.f1040.l11a - l12e - l13a - l13b (negative allowed)",
        CITE_ND1,
        &[
            "us.f1040.l15",
            "us.f1040.l11a",
            "us.f1040.l12e",
            "us.f1040.l13a",
            "us.f1040.l13b",
        ],
        |ctx| {
            let l15 = ctx.get_money("us.f1040.l15");
            let fti = if l15 > Money::ZERO {
                l15
            } else {
                ctx.get_money("us.f1040.l11a")
                    - ctx.get_money("us.f1040.l12e")
                    - ctx.get_money("us.f1040.l13a")
                    - ctx.get_money("us.f1040.l13b")
            };
            fti.round_dollars()
        },
    )?;

    for (line, label) in [
        (
            "l2",
            "Planned gift / endowment tax credit add-back (Tier 1 $0)",
        ),
        (
            "l3",
            "Total other additions from Schedule ND-1SA (Tier 1 $0)",
        ),
    ] {
        money_node(
            g,
            &format!("nd.nd1.{line}"),
            label,
            "$0 in Tier 1",
            CITE_ND1,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "nd.nd1.l4a",
        "Total additions",
        "nd.nd1.l2 + nd.nd1.l3",
        CITE_ND1,
        &["nd.nd1.l2", "nd.nd1.l3"],
        |ctx| ctx.get_money("nd.nd1.l2") + ctx.get_money("nd.nd1.l3"),
    )?;

    money_node(
        g,
        "nd.nd1.l4b",
        "Subtotal",
        "nd.nd1.l1b + nd.nd1.l4a",
        CITE_ND1,
        &["nd.nd1.l1b", "nd.nd1.l4a"],
        |ctx| ctx.get_money("nd.nd1.l1b") + ctx.get_money("nd.nd1.l4a"),
    )?;

    let us_obl_rate = p.exclusions.us_obligations_interest_rate;
    money_node(
        g,
        "nd.nd1.l5",
        "Interest from U.S. obligations",
        "(sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)) * 100%",
        CITE_SUBS,
        &["us.1099-int.*.box3", "us.1099-oid.*.box8"],
        move |ctx| {
            (ctx.sum_money("us.1099-int.*.box3") + ctx.sum_money("us.1099-oid.*.box8"))
                .non_negative()
                .mul_rate(us_obl_rate)
                .round_dollars()
        },
    )?;

    let ltcg_rate = p.exclusions.net_ltcg_exclusion_rate;
    money_node(
        g,
        "nd.nd1.l6",
        "Net long-term capital gain exclusion (40%)",
        "round_dollars(max(0, min(us.schd.l15, us.schd.l16)) * 40%)",
        CITE_SUBS,
        &["us.schd.l15", "us.schd.l16", "us.f1040.l7a"],
        move |ctx| {
            let schd_16 = ctx.get_money("us.schd.l16");
            let net_ltcg = if !schd_16.is_zero() || !ctx.get("us.schd.l16").is_absent() {
                ctx.get_money("us.schd.l15")
                    .non_negative()
                    .min(schd_16.non_negative())
            } else {
                ctx.get_money("us.f1040.l7a").non_negative()
            };
            net_ltcg.mul_rate(ltcg_rate).round_dollars()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l7",
        "Exempt income of eligible Native American (Tier 1 $0)",
        "$0 in Tier 1",
        CITE_SUBS,
        &[],
        |_| Money::ZERO,
    )?;

    let rrb_rate = p.exclusions.rrb_benefits_rate;
    money_node(
        g,
        "nd.nd1.l8",
        "U.S. Railroad Retirement Board benefits",
        "nd.rrb_benefits * 100%",
        CITE_SUBS,
        &["nd.rrb_benefits"],
        move |ctx| {
            ctx.get_money("nd.rrb_benefits")
                .non_negative()
                .mul_rate(rrb_rate)
                .round_dollars()
        },
    )?;

    for (line, label) in [
        (
            "l9",
            "Licensed peace officer retirement exclusion (Tier 1 $0)",
        ),
        ("l10", "Nonresident SCRA military pay (Tier 1 $0)"),
        (
            "l11",
            "Military pay exclusion for active/reserve/Guard (Tier 1 $0)",
        ),
        ("l12", "ND College SAVE account deduction (Tier 1 $0)"),
    ] {
        money_node(
            g,
            &format!("nd.nd1.{line}"),
            label,
            "$0 in Tier 1",
            CITE_SUBS,
            &[],
            |_| Money::ZERO,
        )?;
    }

    let qdiv_rate = p.exclusions.qualified_dividend_exclusion_rate;
    money_node(
        g,
        "nd.nd1.l13",
        "Qualified dividend exclusion (40%)",
        "round_dollars(us.f1040.l3a * 40%)",
        CITE_SUBS,
        &["us.f1040.l3a"],
        move |ctx| {
            ctx.get_money("us.f1040.l3a")
                .non_negative()
                .mul_rate(qdiv_rate)
                .round_dollars()
        },
    )?;

    let mil_rate = p.exclusions.military_retirement_exclusion_rate;
    money_node(
        g,
        "nd.nd1.l14",
        "Military retirement benefit exclusion (100%)",
        "min(us.f1040.l5b, nd.military_retirement_pay) * 100%",
        CITE_SUBS,
        &["us.f1040.l5b", "nd.military_retirement_pay"],
        move |ctx| {
            ctx.get_money("us.f1040.l5b")
                .non_negative()
                .min(ctx.get_money("nd.military_retirement_pay").non_negative())
                .mul_rate(mil_rate)
                .round_dollars()
        },
    )?;

    let ss_rate = p.exclusions.social_security_exclusion_rate;
    money_node(
        g,
        "nd.nd1.l15",
        "Social security benefit exclusion (100%)",
        "max(0, us.f1040.l6b - nd.rrb_tier1_taxable) * 100%",
        CITE_SUBS,
        &["us.f1040.l6b", "nd.rrb_tier1_taxable"],
        move |ctx| {
            (ctx.get_money("us.f1040.l6b").non_negative()
                - ctx.get_money("nd.rrb_tier1_taxable").non_negative())
            .non_negative()
            .mul_rate(ss_rate)
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l16",
        "Total other subtractions from Schedule ND-1SA (Tier 1 $0)",
        "$0 in Tier 1",
        CITE_SUBS,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "nd.nd1.l17",
        "Total subtractions",
        "sum(nd.nd1.l5..l16)",
        CITE_SUBS,
        &[
            "nd.nd1.l5",
            "nd.nd1.l6",
            "nd.nd1.l7",
            "nd.nd1.l8",
            "nd.nd1.l9",
            "nd.nd1.l10",
            "nd.nd1.l11",
            "nd.nd1.l12",
            "nd.nd1.l13",
            "nd.nd1.l14",
            "nd.nd1.l15",
            "nd.nd1.l16",
        ],
        |ctx| {
            [
                "l5", "l6", "l7", "l8", "l9", "l10", "l11", "l12", "l13", "l14", "l15", "l16",
            ]
            .iter()
            .map(|l| ctx.get_money(&format!("nd.nd1.{l}")))
            .sum()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l18",
        "North Dakota taxable income",
        "max(0, nd.nd1.l4b - nd.nd1.l17)",
        CITE_ND1,
        &["nd.nd1.l4b", "nd.nd1.l17"],
        |ctx| {
            (ctx.get_money("nd.nd1.l4b") - ctx.get_money("nd.nd1.l17"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l19",
        "North Dakota taxable income carryover",
        "nd.nd1.l18",
        CITE_ND1,
        &["nd.nd1.l18"],
        |ctx| ctx.get_money("nd.nd1.l18"),
    )?;

    Ok(())
}

fn register_nd1_tax_credits_and_payments(
    g: &mut Graph,
    p: &'static Params,
) -> Result<(), GraphError> {
    money_node(
        g,
        "nd.nd1.l20",
        "North Dakota tax",
        "$50-band midpoint Tax Table when l19 < $100,000; Tax Rate Schedules when l19 >= $100,000",
        CITE_TAX,
        &["nd.nd1.l19", "us.filing_status"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let taxable = ctx.get_money("nd.nd1.l19");
            eval_nd_tax(taxable, status, p)
        },
    )?;

    money_node(
        g,
        "nd.nd1.l21",
        "Credit for income tax paid to another state (Tier 1 $0)",
        "$0 in Tier 1",
        CITE_ND1,
        &[],
        |_| Money::ZERO,
    )?;

    let mpc = &p.marriage_penalty_credit;
    let brackets = &p.tax_brackets;
    money_node(
        g,
        "nd.nd1.l22",
        "Marriage penalty credit for joint filers",
        "Up to $312 when MFJ, l18 > $81,036, and min(q_tp, q_sp) > $47,550 using Tax Rate Schedules",
        CITE_MPC,
        &[
            "us.filing_status",
            "nd.nd1.l18",
            "nd.nd1.l8",
            "nd.nd1.l15",
            "us.w2.*.**",
            "us.schse.taxpayer.l3",
            "us.schse.taxpayer.l13",
            "us.schse.spouse.l3",
            "us.schse.spouse.l13",
            "us.ira.taxpayer.taxable",
            "us.ira.spouse.taxable",
            "us.1099-r.*.**",
            "us.f1040.l6b",
            "us.ssa-1099.*.**",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let l18 = ctx.get_money("nd.nd1.l18");
            if l18 <= mpc.joint_taxable_income_over {
                return Money::ZERO;
            }
            let mut q_tp = spouse_qualified_income(ctx, "taxpayer");
            let mut q_sp = spouse_qualified_income(ctx, "spouse");

            // Include only taxable SS/RRB not already excluded by ND Lines 8 & 15.
            let net_taxable_ss_rrb = (ctx.get_money("us.f1040.l6b").non_negative()
                - ctx.get_money("nd.nd1.l15")
                - ctx.get_money("nd.nd1.l8"))
            .non_negative();
            if net_taxable_ss_rrb > Money::ZERO {
                let mut ssa_tp = Money::ZERO;
                let mut ssa_sp = Money::ZERO;
                for base in doc_bases(ctx, "ssa-1099") {
                    let box5 = ctx.get_money(&format!("{base}.box5")).non_negative();
                    if ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer") == "spouse" {
                        ssa_sp += box5;
                    } else {
                        ssa_tp += box5;
                    }
                }
                let ssa_total = ssa_tp + ssa_sp;
                if ssa_total > Money::ZERO {
                    let sp_share =
                        net_taxable_ss_rrb.mul_rate(ssa_sp.ratio(ssa_total).unwrap_or(Rate::ZERO));
                    q_sp += sp_share;
                    q_tp += (net_taxable_ss_rrb - sp_share).non_negative();
                } else {
                    q_tp += net_taxable_ss_rrb;
                }
            }

            if q_tp <= Money::ZERO || q_sp <= Money::ZERO {
                return Money::ZERO;
            }
            let lower = q_tp.min(q_sp).round_dollars();
            if lower <= mpc.lower_qualified_income_over {
                return Money::ZERO;
            }
            let sp_excess = lower - mpc.lower_qualified_income_over;
            let rem = (l18 - sp_excess).non_negative();

            let mfj_sched_tax = eval_brackets(l18, &brackets.mfj).round_dollars();
            let s1_tax = eval_brackets(sp_excess, &brackets.single).round_dollars();
            let s2_tax = eval_brackets(rem, &brackets.single).round_dollars();
            (mfj_sched_tax - (s1_tax + s2_tax))
                .non_negative()
                .min(mpc.max_credit)
        },
    )?;

    money_node(
        g,
        "nd.nd1.l23",
        "Total other credits from Schedule ND-1TC (Tier 1 $0)",
        "$0 in Tier 1",
        CITE_ND1,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "nd.nd1.l24",
        "Total credits",
        "nd.nd1.l21 + nd.nd1.l22 + nd.nd1.l23",
        CITE_ND1,
        &["nd.nd1.l21", "nd.nd1.l22", "nd.nd1.l23"],
        |ctx| {
            ctx.get_money("nd.nd1.l21") + ctx.get_money("nd.nd1.l22") + ctx.get_money("nd.nd1.l23")
        },
    )?;

    money_node(
        g,
        "nd.nd1.l25",
        "Net tax liability",
        "max(0, nd.nd1.l20 - nd.nd1.l24)",
        CITE_ND1,
        &["nd.nd1.l20", "nd.nd1.l24"],
        |ctx| (ctx.get_money("nd.nd1.l20") - ctx.get_money("nd.nd1.l24")).non_negative(),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "nd.nd1.l26",
        "North Dakota income tax withheld",
        "sum(W-2 box 17 + 1099/W-2G state withholding matching ND)",
        CITE_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "ND") + sum_state_1099_withholding(ctx, "ND"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l27",
        "Estimated tax paid (ND-1ES/EXT and 2024 overpayment applied)",
        "nd.estimated_payments",
        CITE_PAYMENTS,
        &["nd.estimated_payments"],
        |ctx| {
            ctx.get_money("nd.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "nd.nd1.l28",
        "Total payments",
        "nd.nd1.l26 + nd.nd1.l27",
        CITE_PAYMENTS,
        &["nd.nd1.l26", "nd.nd1.l27"],
        |ctx| ctx.get_money("nd.nd1.l26") + ctx.get_money("nd.nd1.l27"),
    )?;

    let thresh = &p.payment_thresholds;
    money_node(
        g,
        "nd.nd1.l29",
        "Overpayment",
        "nd.nd1.l28 - nd.nd1.l25 (entered as $0 if < $5)",
        CITE_PAYMENTS,
        &["nd.nd1.l28", "nd.nd1.l25"],
        move |ctx| {
            let over = (ctx.get_money("nd.nd1.l28") - ctx.get_money("nd.nd1.l25")).non_negative();
            if over < thresh.min_overpayment {
                Money::ZERO
            } else {
                over
            }
        },
    )?;

    money_node(
        g,
        "nd.nd1.l30",
        "Overpayment applied to 2026 estimated tax",
        "min(nd.nd1.l29, max(0, nd.refund.apply_to_estimated_tax))",
        CITE_PAYMENTS,
        &["nd.nd1.l29", "nd.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("nd.refund.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("nd.nd1.l29"))
        },
    )?;

    for (line, label) in [
        (
            "l31",
            "Voluntary contributions from overpayment (Tier 1 $0)",
        ),
        ("l34", "Penalty (Tier 1 $0)"),
        (
            "l35",
            "Voluntary contributions added to tax due (Tier 1 $0)",
        ),
        ("l37", "Interest (Tier 1 $0)"),
    ] {
        money_node(
            g,
            &format!("nd.nd1.{line}"),
            label,
            "$0 in Tier 1",
            CITE_PAYMENTS,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money_node(
        g,
        "nd.nd1.l32",
        "Refund",
        "max(0, l29 - l30 - l31) (entered as $0 if < $5)",
        CITE_PAYMENTS,
        &["nd.nd1.l29", "nd.nd1.l30", "nd.nd1.l31"],
        move |ctx| {
            let r = (ctx.get_money("nd.nd1.l29")
                - ctx.get_money("nd.nd1.l30")
                - ctx.get_money("nd.nd1.l31"))
            .non_negative();
            if r < thresh.min_refund {
                Money::ZERO
            } else {
                r
            }
        },
    )?;

    money_node(
        g,
        "nd.nd1.l33",
        "Tax due",
        "nd.nd1.l25 - nd.nd1.l28 (entered as $0 if < $5)",
        CITE_PAYMENTS,
        &["nd.nd1.l25", "nd.nd1.l28"],
        move |ctx| {
            let due = (ctx.get_money("nd.nd1.l25") - ctx.get_money("nd.nd1.l28")).non_negative();
            if due < thresh.min_tax_due {
                Money::ZERO
            } else {
                due
            }
        },
    )?;

    money_node(
        g,
        "nd.nd1.l36",
        "Balance due",
        "nd.nd1.l33 + nd.nd1.l34 + nd.nd1.l35 + nd.nd1.l37",
        CITE_PAYMENTS,
        &["nd.nd1.l33", "nd.nd1.l34", "nd.nd1.l35", "nd.nd1.l37"],
        |ctx| {
            ctx.get_money("nd.nd1.l33")
                + ctx.get_money("nd.nd1.l34")
                + ctx.get_money("nd.nd1.l35")
                + ctx.get_money("nd.nd1.l37")
        },
    )?;

    money_node(
        g,
        "nd.summary.agi",
        "North Dakota Federal AGI reference",
        "nd.nd1.l1a",
        CITE_ND1,
        &["nd.nd1.l1a"],
        |ctx| ctx.get_money("nd.nd1.l1a"),
    )?;

    money_node(
        g,
        "nd.summary.taxable_income",
        "North Dakota taxable income",
        "nd.nd1.l18",
        CITE_ND1,
        &["nd.nd1.l18"],
        |ctx| ctx.get_money("nd.nd1.l18"),
    )?;

    money_node(
        g,
        "nd.summary.total_tax",
        "North Dakota net tax liability",
        "nd.nd1.l25",
        CITE_ND1,
        &["nd.nd1.l25"],
        |ctx| ctx.get_money("nd.nd1.l25"),
    )?;

    money_node(
        g,
        "nd.summary.refund_or_owed",
        "North Dakota net refund or tax due",
        "nd.nd1.l28 - nd.nd1.l25",
        CITE_PAYMENTS,
        &["nd.nd1.l28", "nd.nd1.l25"],
        |ctx| ctx.get_money("nd.nd1.l28") - ctx.get_money("nd.nd1.l25"),
    )?;

    Ok(())
}

fn register_nd_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "nd.scope",
        "North Dakota Tier 1 scope validation",
        "Enforces full-year resident Form ND-1 scope and rejects ND-1NR, MN/MT reciprocity, ND-1CR, ND-1SA, ND-1TC, ND-1FA, ND-1CS, Form 4972, and nd.unsupported.* flags",
        CITE_SCOPE,
        &[
            "nd.residency",
            "nd.reciprocity_mn_mt",
            "nd.other_state_credit_claimed",
            "us.f4972.l30",
            "nd.nd1sa_additions_claimed",
            "nd.nd1sa_subtractions_claimed",
            "nd.nd1tc_claimed",
            "nd.nd1pg_qec_claimed",
            "nd.native_american_exempt_income",
            "nd.peace_officer_retirement_claimed",
            "nd.active_military_pay_claimed",
            "nd.college_save_deduction_claimed",
            "nd.farm_income_averaging_claimed",
            "nd.research_credit_sale_claimed",
            "nd.unsupported.*",
        ],
        |ctx| {
            if let Some(res) = ctx.get_str("nd.residency")
                && res != "full_year_resident"
            {
                ctx.emit_unsupported(
                    "Part-year resident and nonresident North Dakota returns (Schedule ND-1NR) are outside Tier 1 scope",
                    vec!["nd.residency".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("nd.reciprocity_mn_mt") {
                ctx.emit_unsupported(
                    "Minnesota/Montana reciprocity withholding refund returns (Form ND-1 Item F) are outside Tier 1 scope",
                    vec!["nd.reciprocity_mn_mt".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_bool("nd.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "North Dakota credit for income tax paid to another state (Schedule ND-1CR / Line 21) is outside Tier 1 scope",
                    vec!["nd.other_state_credit_claimed".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            if ctx.get_money("us.f4972.l30") > Money::ZERO {
                ctx.emit_unsupported(
                    "Lump-sum distribution averaging (Form 4972 / Schedule ND-1SA) is outside Tier 1 scope",
                    vec!["nd.nd1.l3".into()],
                    Some(CITE_SCOPE.into()),
                );
            }

            for (fact, msg) in [
                (
                    "nd.nd1sa_additions_claimed",
                    "North Dakota Schedule ND-1SA additions (Form ND-1 Line 3) are outside Tier 1 scope",
                ),
                (
                    "nd.nd1sa_subtractions_claimed",
                    "North Dakota Schedule ND-1SA subtractions (Form ND-1 Line 16) are outside Tier 1 scope",
                ),
                (
                    "nd.nd1tc_claimed",
                    "North Dakota Schedule ND-1TC tax credits (Form ND-1 Line 23) are outside Tier 1 scope",
                ),
                (
                    "nd.nd1pg_qec_claimed",
                    "North Dakota planned gift / qualified endowment credit add-back (Line 2) is outside Tier 1 scope",
                ),
                (
                    "nd.peace_officer_retirement_claimed",
                    "North Dakota licensed peace officer retirement exclusion (Line 9) is outside Tier 1 scope",
                ),
                (
                    "nd.active_military_pay_claimed",
                    "North Dakota active/reserve/Guard military pay exclusion (Line 11) is outside Tier 1 scope",
                ),
                (
                    "nd.college_save_deduction_claimed",
                    "North Dakota College SAVE deduction (Line 12) is outside Tier 1 scope",
                ),
                (
                    "nd.farm_income_averaging_claimed",
                    "North Dakota farm income averaging (Schedule ND-1FA) is outside Tier 1 scope",
                ),
                (
                    "nd.research_credit_sale_claimed",
                    "North Dakota sale of research credit (Schedule ND-1CS) is outside Tier 1 scope",
                ),
            ] {
                if ctx.get_bool(fact) {
                    ctx.emit_unsupported(msg, vec![fact.into()], Some(CITE_SCOPE.into()));
                }
            }

            if ctx.get_money("nd.native_american_exempt_income") > Money::ZERO {
                ctx.emit_unsupported(
                    "North Dakota Native American on-reservation exempt income (Line 7) is outside Tier 1 scope",
                    vec!["nd.native_american_exempt_income".into()],
                    Some(CITE_SUBS.into()),
                );
            }

            for (key, val) in ctx.query("nd.unsupported.*") {
                if is_nonzero_value(val) {
                    ctx.emit_unsupported(
                        format!("{key} is outside supported North Dakota Tier 1 scope"),
                        vec![key.to_string()],
                        Some(CITE_SCOPE.into()),
                    );
                }
            }

            Value::Bool(true)
        },
    )
}

/// Builds the North Dakota TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NorthDakota2025)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_toml_parses_strictly() {
        let p = Params::parse(PARAMS_TOML).expect("params/nd.toml must parse cleanly");
        assert_eq!(p.tax_brackets.single.len(), 3);
        assert_eq!(p.tax_brackets.mfj.len(), 3);
        assert_eq!(
            p.marriage_penalty_credit.max_credit,
            Money::from_dollars(312)
        );
        assert_eq!(p.payment_thresholds.min_overpayment, Money::from_dollars(5));
        assert!(!p.primary_residence_credit.administered_on_nd1);
    }

    #[test]
    fn tax_table_and_rate_schedules_match_worked_values() {
        let p = Params::load();
        assert_eq!(
            eval_nd_tax(Money::from_dollars(59_275), FilingStatus::Single, p),
            Money::from_dollars(211)
        );
        assert_eq!(
            eval_nd_tax(Money::from_dollars(70_575), FilingStatus::Single, p),
            Money::from_dollars(431)
        );
        assert_eq!(
            eval_nd_tax(Money::from_dollars(90_275), FilingStatus::Single, p),
            Money::from_dollars(815)
        );
        assert_eq!(
            eval_nd_tax(Money::from_dollars(138_500), FilingStatus::Mfj, p),
            Money::from_dollars(1_122)
        );
        assert_eq!(
            eval_nd_tax(Money::from_dollars(264_250), FilingStatus::Single, p),
            Money::from_dollars(4_314)
        );
    }

    #[test]
    fn negative_fti_and_de_minimis_threshold_work() {
        let mut graph = Graph::new();
        NorthDakota2025.register_rules(&mut graph).unwrap();
        graph.set_value("us.filing_status", Value::Enum("single".into()));
        graph.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(10_000)));
        graph.set_value("us.f1040.l12e", Value::Money(Money::from_dollars(15_750)));
        graph.set_value("us.f1040.l15", Value::Money(Money::ZERO));
        graph.set_value(
            "nd.estimated_payments",
            Value::Money(Money::from_dollars(4)),
        );
        graph.recompute_all();

        assert_eq!(
            graph.get_value("nd.nd1.l1b").as_money(),
            Some(Money::from_dollars(-5_750))
        );
        assert_eq!(graph.get_value("nd.nd1.l18").as_money(), Some(Money::ZERO));
        assert_eq!(graph.get_value("nd.nd1.l29").as_money(), Some(Money::ZERO));
        assert_eq!(
            graph.get_value("nd.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(4))
        );
    }

    #[test]
    fn marriage_penalty_credit_computes_when_both_spouses_qualify() {
        let mut graph = Graph::new();
        NorthDakota2025.register_rules(&mut graph).unwrap();
        graph.set_value("us.filing_status", Value::Enum("mfj".into()));
        graph.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(220_000)));
        graph.set_value("us.f1040.l12e", Value::Money(Money::from_dollars(31_500)));
        graph.set_value("us.f1040.l15", Value::Money(Money::from_dollars(188_500)));
        graph.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        graph.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(115_000)));
        graph.set_value("us.w2.1.owner", Value::Text("spouse".into()));
        graph.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(105_000)));
        graph.recompute_all();

        // l18 = 188,500; mfj_sched_tax = round((188,500 - 80,975)*1.95%) = 2,097
        // sp_excess = 105,000 - 47,550 = 57,450 -> single_tax(57,450) = 175
        // rem = 188,500 - 57,450 = 131,050 -> single_tax(131,050) = 1,610
        // diff = 2,097 - (175 + 1,610) = 312 -> capped at $312
        assert_eq!(
            graph.get_value("nd.nd1.l22").as_money(),
            Some(Money::from_dollars(312))
        );
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = NorthDakota2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("nd1", &g), Some(true));
        assert_eq!(m.form_required("nd.nd1", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("nd.nd1.l36", Value::Money(Money::ZERO));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 5621")),
            "expected ND PO Box 5621: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("nd.nd1.l36", Value::Money(Money::from_dollars(180)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 5621")),
            "expected ND PO Box 5621: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("ND Office of State Tax Commissioner"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
