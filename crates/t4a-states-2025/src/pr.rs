//! Puerto Rico TY2025 individual income tax module (`pr` — Form 482.0, Schedule FF, Schedule IE & Schedule P).
//!
//! Implements Tier 1 full-year resident core for Puerto Rico Form 482.0
//! (`StateTaxRegime::Territory`: 0% / 7% / 14% / 25% / 33% brackets, Schedule P gradual adjustment,
//! 92%/95% normal tax factor) per `research/specs/2025/pr/resident.md` and `params/pr.toml`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS,
    deserialize_percent_rate, eval_brackets, register_tier1_resident_interview,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
};

/// Verbatim Puerto Rico TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/pr.toml");

const C_F482: &str = "pr-hacienda.f482_en.2025 pp.1-3; pr-hacienda.i482_en.2025 pp.13-21";
const C_EXEMPTIONS: &str =
    "pr-hacienda.f482_en.2025 Part 2 Lines 7-9; pr-hacienda.i482_en.2025 p.18; PR IRC § 1033.18";
const C_SCH_IE: &str =
    "pr-hacienda.f482_en.2025 pp.39-40 (Schedule IE); PR IRC §§ 1031.01(b)(4), 1031.02(a)(3)";
const C_SCH_FF: &str = "pr-hacienda.f482_en.2025 p.34 (Schedule FF); pr-hacienda.i482_en.2025 p.60";
const C_TAX: &str = "pr-hacienda.i482_en.2025 p.19 (Part 3 Line 14); pr-hacienda.i482_es.2025 p.20; PR IRC § 1021.01(a)";
const C_SCH_P: &str = "pr-hacienda.f482_en.2025 p.52 (Schedule P); pr-hacienda.i482_en.2025 pp.20, 84; PR IRC § 1021.01(b)";
const C_FACTOR: &str =
    "pr-hacienda.f482_en.2025 Part 3 Line 17; pr-hacienda.i482_en.2025 p.20; PR IRC § 1021.01(c)";
const C_PAYMENTS: &str =
    "pr-hacienda.f482_en.2025 Part 3 Lines 27-31; pr-hacienda.i482_en.2025 p.21";
const C_SCOPE: &str = "pr-hacienda.f482_en.2025; pr-hacienda.i482_en.2025 pp.11-12, 14, 18-21, 60-61, 82-83; pr-hacienda.sch_ct_en.2025";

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

    fn pr_code(self) -> &'static str {
        match self {
            Self::Mfj => "1",
            Self::Single | Self::Hoh | Self::Qss => "2",
            Self::Mfs => "3",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatusBrackets {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl ByStatusBrackets {
    fn get(&self, status: FilingStatus) -> &[Bracket] {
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
pub struct GradualAdjustmentParams {
    pub source: String,
    pub note: String,
    pub threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub excess_rate: Rate,
    pub base_limit: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub exemption_recapture_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormalTaxReductionParams {
    pub source: String,
    pub note: String,
    pub gross_income_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub factor_up_to_threshold: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub factor_above_threshold: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub personal_single: Money,
    pub personal_mfj: Money,
    pub personal_mfs: Money,
    pub personal_hoh: Money,
    pub personal_qss: Money,
    pub dependent_full: Money,
    pub dependent_half: Money,
    pub veteran_per_person: Money,
}

impl ExemptionsParams {
    fn personal(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.personal_single,
            FilingStatus::Mfj => self.personal_mfj,
            FilingStatus::Mfs => self.personal_mfs,
            FilingStatus::Hoh => self.personal_hoh,
            FilingStatus::Qss => self.personal_qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptIncomeParams {
    pub source: String,
    pub note: String,
    pub pr_bank_interest_exclusion_single: Money,
    pub pr_bank_interest_exclusion_mfj: Money,
    pub pr_bank_interest_exclusion_mfs: Money,
}

impl ExemptIncomeParams {
    fn pr_bank_cap(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj => self.pr_bank_interest_exclusion_mfj,
            FilingStatus::Mfs => self.pr_bank_interest_exclusion_mfs,
            FilingStatus::Single | FilingStatus::Hoh | FilingStatus::Qss => {
                self.pr_bank_interest_exclusion_single
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlternateBasicTaxParams {
    pub source: String,
    pub note: String,
    pub threshold: Money,
}

/// Verified TY2025 Puerto Rico tax parameters from `params/pr.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: ByStatusBrackets,
    pub gradual_adjustment: GradualAdjustmentParams,
    pub normal_tax_reduction: NormalTaxReductionParams,
    pub exemptions: ExemptionsParams,
    pub exempt_income: ExemptIncomeParams,
    pub alternate_basic_tax: AlternateBasicTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/pr.toml"))
    }
}

/// Puerto Rico TY2025 [`StateModule`] (Form 482.0, Schedule FF, Schedule IE & Schedule P full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct PuertoRico2025;

impl StateModule for PuertoRico2025 {
    fn state_code(&self) -> &str {
        "pr"
    }

    fn display_name(&self) -> &str {
        "Puerto Rico"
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
        StateTaxRegime::Territory
    }

    fn primary_form(&self) -> Option<&str> {
        Some("pr.f482")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "pr.f482",
                "Form 482.0 — Puerto Rico Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "pr.sch_ff",
                "Schedule FF Individual — Interests, Dividends, and Miscellaneous Income",
            ),
            StateFormMeta::new(
                "pr.sch_ie",
                "Schedule IE Individual — Excluded and Exempt Income",
            ),
            StateFormMeta::new("pr.sch_p", "Schedule P Individual — Gradual Adjustment"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("pr.summary.total_tax".to_string()),
            refund_or_owed_line: Some("pr.summary.refund_or_owed".to_string()),
            agi_line: Some("pr.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f482" | "pr.f482" => Some(true),
            "sch_ff" | "pr.sch_ff" => {
                Some(m("pr.sch_ff.p1.l5") > Money::ZERO || m("pr.pr_bank_interest") > Money::ZERO)
            }
            "sch_ie" | "pr.sch_ie" => {
                Some(m("pr.sch_ie.p1.l4") > Money::ZERO || m("pr.sch_ie.p2.l2a") > Money::ZERO)
            }
            "sch_p" | "pr.sch_p" => Some(m("pr.sch_p.l7") > Money::ZERO),
            _ => None,
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_pr_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "pr", "Puerto Rico", C_F482, false);

        for (fact, kind, label, help, cite) in [
            (
                "pr.irc933_dual_return",
                QuestionKind::Bool,
                "Filing Form 1040-SS / IRC § 933 dual-filing or U.S./PR sourcing",
                "Bona fide Puerto Rico resident with federal Form 1040-SS or IRC § 933 dual-return income sourcing.",
                C_SCOPE,
            ),
            (
                "pr.alternate_basic_tax_applicable",
                QuestionKind::Bool,
                "Subject to Schedule O Alternate Basic Tax",
                "Explicitly indicates Schedule O Alternate Basic Tax (Part 3 Line 20) applies.",
                C_SCOPE,
            ),
            (
                "pr.optional_tax_elected",
                QuestionKind::Bool,
                "Electing Schedule X Optional Tax (6%–20%)",
                "Election under PR IRC § 1021.06 for optional tax on gross income from services (Questionnaire Q7).",
                C_SCOPE,
            ),
            (
                "pr.schedule_co_elected",
                QuestionKind::Bool,
                "Electing optional joint computation (Schedule CO Individual)",
                "Married couple electing optional computation of tax under Schedule CO Individual (Heading H1).",
                C_SCOPE,
            ),
            (
                "pr.act60_decree",
                QuestionKind::Bool,
                "Holding an Act 60-2019 / Act 22 / Act 14-2017 exemption decree",
                "Tax exemption decree reported on Questionnaire Q3/Q6 or Schedule F1.",
                C_SCOPE,
            ),
            (
                "pr.schedule_a_claimed",
                QuestionKind::Bool,
                "Claiming Schedule A Individual itemized deductions",
                "Itemized deductions such as mortgage interest, medical expenses, charitable contributions, or IRA.",
                C_SCOPE,
            ),
            (
                "pr.schedule_ct_claimed",
                QuestionKind::Bool,
                "Claiming Schedule CT Earned Income Credit (Crédito por Trabajo)",
                "Puerto Rico Earned Income Credit claimed on Schedule CT Individual (Part 3 Line 27C).",
                C_SCOPE,
            ),
            (
                "pr.preferential_rates_claimed",
                QuestionKind::Bool,
                "Electing Schedule A2 preferential tax rates",
                "Special tax rates on qualifying interest, dividends, or long-term capital gains (Part 3 Line 14 Oval 2).",
                C_SCOPE,
            ),
            (
                "pr.taxpayer.is_veteran",
                QuestionKind::Bool,
                "Taxpayer is a veteran of the U.S. Armed Forces",
                "Eligible for $1,500 additional personal exemption on Form 482.0 Part 2 Line 9.",
                C_EXEMPTIONS,
            ),
            (
                "pr.spouse.is_veteran",
                QuestionKind::Bool,
                "Spouse is a veteran of the U.S. Armed Forces",
                "Eligible for $1,500 additional personal exemption on Form 482.0 Part 2 Line 9 (MFJ).",
                C_EXEMPTIONS,
            ),
            (
                "pr.dependents.count",
                QuestionKind::Count,
                "Number of Puerto Rico qualifying dependents",
                "Optional override for Form 482.0 Part 2 Line 8 ($2,500 each, or $1,250 MFS); defaults to federal dependents.",
                C_EXEMPTIONS,
            ),
            (
                "pr.pr_bank_interest",
                QuestionKind::Money,
                "Interest from Puerto Rico financial institutions",
                "Deposit interest from PR financial institutions eligible for $100 ($200 MFJ) exemption on Schedule FF Part I Line 3.",
                C_SCH_FF,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "pr", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Puerto Rico TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(PuertoRico2025)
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

fn dependent_count(ctx: &EvalContext) -> i64 {
    if !ctx.get("pr.dependents.count").is_absent() {
        ctx.get_integer("pr.dependents.count").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn register_pr_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    node(
        g,
        "pr.f482.filing_status",
        "Puerto Rico Form 482.0 personal status (Heading H)",
        "1 Married (mfj), 2 Individual taxpayer (single/hoh/qss), 3 Married filing separately (mfs)",
        C_F482,
        &["us.filing_status"],
        |ctx| Value::Enum(FilingStatus::from_ctx(ctx).pr_code().to_string()),
    )?;

    money_node(
        g,
        "pr.f482.l1",
        "Wages, commissions, allowances, and tips",
        "sum_state_w2_wages(\"PR\")",
        C_F482,
        STATE_W2_WAGES_DEPS,
        |ctx| sum_state_w2_wages(ctx, "PR").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "pr.sch_ie.p1.l4",
        "Excluded federal Social Security benefits",
        "100% of SSA-1099 Box 5 / federal Social Security benefits",
        C_SCH_IE,
        &["us.ssa-1099.*.box5", "us.f1040.l6a", "us.f1040.l6b"],
        |ctx| {
            let ssa = ctx.sum_money("us.ssa-1099.*.box5").non_negative();
            let raw = if ssa > Money::ZERO {
                ssa
            } else {
                ctx.get_money("us.f1040.l6a")
                    .max(ctx.get_money("us.f1040.l6b"))
                    .non_negative()
            };
            raw.round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.sch_ie.p2.l2a",
        "Exempt U.S., state, and territory obligation interest",
        "sum(us.1099-int.*.box3) + sum(us.1099-int.*.box8) + sum(us.1099-oid.*.box8)",
        C_SCH_IE,
        &[
            "us.1099-int.*.box3",
            "us.1099-int.*.box8",
            "us.1099-oid.*.box8",
        ],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3").non_negative()
                + ctx.sum_money("us.1099-int.*.box8").non_negative()
                + ctx.sum_money("us.1099-oid.*.box8").non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.sch_ff.p1.l5",
        "Taxable interests (Schedule FF Part I Line 5)",
        "max(0, pr.pr_bank_interest - pr_bank_cap) + sum(us.1099-int.*.box1)",
        C_SCH_FF,
        &[
            "us.filing_status",
            "pr.pr_bank_interest",
            "us.1099-int.*.box1",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let pr_bank = ctx.get_money("pr.pr_bank_interest").non_negative();
            let cap = p.exempt_income.pr_bank_cap(status);
            let taxable_pr_bank = (pr_bank - cap).non_negative();
            let non_pr_int = ctx.sum_money("us.1099-int.*.box1").non_negative();
            (taxable_pr_bank + non_pr_int).round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.f482.l2c",
        "Interests (Part 1 Line 2C)",
        "pr.sch_ff.p1.l5",
        C_F482,
        &["pr.sch_ff.p1.l5"],
        |ctx| ctx.get_money("pr.sch_ff.p1.l5"),
    )?;

    money_node(
        g,
        "pr.f482.l3",
        "Total Income",
        "pr.f482.l1 + pr.f482.l2c",
        C_F482,
        &["pr.f482.l1", "pr.f482.l2c"],
        |ctx| ctx.get_money("pr.f482.l1") + ctx.get_money("pr.f482.l2c"),
    )?;

    money_node(
        g,
        "pr.f482.l5",
        "Adjusted Gross Income",
        "pr.f482.l3",
        C_F482,
        &["pr.f482.l3"],
        |ctx| ctx.get_money("pr.f482.l3"),
    )?;

    money_node(
        g,
        "pr.f482.l6",
        "Total Deductions (Schedule A)",
        "$0 in Tier 1 (pr.schedule_a_claimed emits Unsupported pr.schedule_a)",
        C_EXEMPTIONS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "pr.f482.l7",
        "Personal Exemption",
        "$7,000 Married (mfj); $3,500 Individual Taxpayer or MFS",
        C_EXEMPTIONS,
        &["us.filing_status"],
        move |ctx| p.exemptions.personal(FilingStatus::from_ctx(ctx)),
    )?;

    money_node(
        g,
        "pr.f482.l8",
        "Exemption for Dependents",
        "dependents * $2,500 ($1,250 MFS)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "pr.dependents.count",
            "us.dependents.count",
        ],
        move |ctx| {
            let count = dependent_count(ctx);
            let per_dep = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfs {
                p.exemptions.dependent_half
            } else {
                p.exemptions.dependent_full
            };
            mul_money_i64(per_dep, count)
        },
    )?;

    money_node(
        g,
        "pr.f482.l9",
        "Additional Personal Exemption for Veterans",
        "(taxpayer_veteran + (mfj && spouse_veteran)) * $1,500",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "pr.taxpayer.is_veteran",
            "pr.spouse.is_veteran",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let tp_vet = i64::from(ctx.get_bool("pr.taxpayer.is_veteran"));
            let sp_vet =
                i64::from(status == FilingStatus::Mfj && ctx.get_bool("pr.spouse.is_veteran"));
            mul_money_i64(p.exemptions.veteran_per_person, tp_vet + sp_vet)
        },
    )?;

    money_node(
        g,
        "pr.f482.l10",
        "Total Deductions and Exemptions",
        "pr.f482.l6 + pr.f482.l7 + pr.f482.l8 + pr.f482.l9",
        C_F482,
        &["pr.f482.l6", "pr.f482.l7", "pr.f482.l8", "pr.f482.l9"],
        |ctx| {
            ctx.get_money("pr.f482.l6")
                + ctx.get_money("pr.f482.l7")
                + ctx.get_money("pr.f482.l8")
                + ctx.get_money("pr.f482.l9")
        },
    )?;

    money_node(
        g,
        "pr.f482.l13",
        "Net Taxable Income",
        "max(0, pr.f482.l5 - pr.f482.l10)",
        C_F482,
        &["pr.f482.l5", "pr.f482.l10"],
        |ctx| (ctx.get_money("pr.f482.l5") - ctx.get_money("pr.f482.l10")).non_negative(),
    )?;

    money_node(
        g,
        "pr.f482.l14",
        "Tax (Oval 1 — Tax Table)",
        "eval_brackets(pr.f482.l13, [0@0%, 9000@7%, 25000@14%, 41500@25%, 61500@33%]).round_dollars()",
        C_TAX,
        &["us.filing_status", "pr.f482.l13"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let nti = ctx.get_money("pr.f482.l13");
            eval_brackets(nti, p.tax_brackets.get(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.sch_p.l7",
        "Gradual Adjustment (Schedule P)",
        "If NTI <= $500,000: $0; else min(5% * (NTI - $500,000), $8,895 + 33% * (l7 + l8 + l9))",
        C_SCH_P,
        &["pr.f482.l13", "pr.f482.l7", "pr.f482.l8", "pr.f482.l9"],
        move |ctx| {
            let ga = &p.gradual_adjustment;
            let nti = ctx.get_money("pr.f482.l13");
            if nti <= ga.threshold {
                return Money::ZERO;
            }
            let excess_tax = (nti - ga.threshold).mul_rate(ga.excess_rate);
            let exemptions = ctx.get_money("pr.f482.l7")
                + ctx.get_money("pr.f482.l8")
                + ctx.get_money("pr.f482.l9");
            let cap = ga.base_limit + exemptions.mul_rate(ga.exemption_recapture_rate);
            excess_tax.min(cap).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.f482.l15",
        "Gradual Adjustment Amount",
        "pr.sch_p.l7",
        C_SCH_P,
        &["pr.sch_p.l7"],
        |ctx| ctx.get_money("pr.sch_p.l7"),
    )?;

    money_node(
        g,
        "pr.f482.l16",
        "Total Normal Tax",
        "pr.f482.l14 + pr.f482.l15",
        C_F482,
        &["pr.f482.l14", "pr.f482.l15"],
        |ctx| ctx.get_money("pr.f482.l14") + ctx.get_money("pr.f482.l15"),
    )?;

    money_node(
        g,
        "pr.f482.gross_income_for_factor",
        "Gross income for 92% / 95% normal tax factor test",
        "pr.f482.l3 + pr.sch_ie.p2.l2a",
        C_FACTOR,
        &["pr.f482.l3", "pr.sch_ie.p2.l2a"],
        |ctx| ctx.get_money("pr.f482.l3") + ctx.get_money("pr.sch_ie.p2.l2a"),
    )?;

    money_node(
        g,
        "pr.f482.l17",
        "Regular Tax before the Credit",
        "92% of pr.f482.l16 if gross_income_for_factor <= $100,000; else 95%",
        C_FACTOR,
        &["pr.f482.l16", "pr.f482.gross_income_for_factor"],
        move |ctx| {
            let normal_tax = ctx.get_money("pr.f482.l16");
            let gross = ctx.get_money("pr.f482.gross_income_for_factor");
            let factor = if gross <= p.normal_tax_reduction.gross_income_threshold {
                p.normal_tax_reduction.factor_up_to_threshold
            } else {
                p.normal_tax_reduction.factor_above_threshold
            };
            normal_tax.mul_rate_dollars(factor).non_negative()
        },
    )?;

    money_node(
        g,
        "pr.f482.l19",
        "Net Regular Tax",
        "pr.f482.l17",
        C_F482,
        &["pr.f482.l17"],
        |ctx| ctx.get_money("pr.f482.l17"),
    )?;

    money_node(
        g,
        "pr.f482.l22",
        "Total Tax Determined",
        "pr.f482.l19",
        C_F482,
        &["pr.f482.l19"],
        |ctx| ctx.get_money("pr.f482.l19"),
    )?;

    money_node(
        g,
        "pr.f482.l26",
        "Tax Liability",
        "pr.f482.l22",
        C_F482,
        &["pr.f482.l22"],
        |ctx| ctx.get_money("pr.f482.l22"),
    )?;

    money_node(
        g,
        "pr.f482.l27a",
        "Tax withheld on wages",
        "sum_state_w2_withholding(\"PR\")",
        C_PAYMENTS,
        STATE_W2_WITHHOLDING_DEPS,
        |ctx| {
            sum_state_w2_withholding(ctx, "PR")
                .non_negative()
                .round_dollars()
        },
    )?;

    let mut other_wh_deps: Vec<&str> = vec!["pr.estimated_payments"];
    other_wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);

    money_node(
        g,
        "pr.f482.l27b",
        "Other payments and withholdings",
        "pr.estimated_payments + sum_state_1099_withholding(\"PR\")",
        C_PAYMENTS,
        &other_wh_deps,
        |ctx| {
            (ctx.get_money("pr.estimated_payments").non_negative()
                + sum_state_1099_withholding(ctx, "PR").non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.f482.l27f",
        "Total Tax Withheld, Paid and Reimbursable Credits",
        "pr.f482.l27a + pr.f482.l27b",
        C_PAYMENTS,
        &["pr.f482.l27a", "pr.f482.l27b"],
        |ctx| ctx.get_money("pr.f482.l27a") + ctx.get_money("pr.f482.l27b"),
    )?;

    money_node(
        g,
        "pr.f482.l28",
        "Amount of Tax Due",
        "max(0, pr.f482.l26 - pr.f482.l27f)",
        C_PAYMENTS,
        &["pr.f482.l26", "pr.f482.l27f"],
        |ctx| (ctx.get_money("pr.f482.l26") - ctx.get_money("pr.f482.l27f")).non_negative(),
    )?;

    money_node(
        g,
        "pr.f482.l29",
        "Excess of Tax Withheld, Paid and Credits",
        "max(0, pr.f482.l27f - pr.f482.l26)",
        C_PAYMENTS,
        &["pr.f482.l27f", "pr.f482.l26"],
        |ctx| (ctx.get_money("pr.f482.l27f") - ctx.get_money("pr.f482.l26")).non_negative(),
    )?;

    money_node(
        g,
        "pr.f482.l31",
        "Overpayment or Tax Due",
        "pr.f482.l29 if overpaid, else pr.f482.l28",
        C_PAYMENTS,
        &["pr.f482.l28", "pr.f482.l29"],
        |ctx| {
            let over = ctx.get_money("pr.f482.l29");
            if over > Money::ZERO {
                over
            } else {
                ctx.get_money("pr.f482.l28")
            }
        },
    )?;

    money_node(
        g,
        "pr.summary.agi",
        "Puerto Rico Adjusted Gross Income (summary)",
        "pr.f482.l5",
        C_F482,
        &["pr.f482.l5"],
        |ctx| ctx.get_money("pr.f482.l5"),
    )?;

    money_node(
        g,
        "pr.summary.total_tax",
        "Puerto Rico Tax Liability (summary)",
        "pr.f482.l26",
        C_F482,
        &["pr.f482.l26"],
        |ctx| ctx.get_money("pr.f482.l26"),
    )?;

    money_node(
        g,
        "pr.summary.refund_or_owed",
        "Puerto Rico overpayment (+) or tax due (-)",
        "pr.f482.l27f - pr.f482.l26",
        C_PAYMENTS,
        &["pr.f482.l27f", "pr.f482.l26"],
        |ctx| ctx.get_money("pr.f482.l27f") - ctx.get_money("pr.f482.l26"),
    )?;

    let abt_threshold = p.alternate_basic_tax.threshold;
    node(
        g,
        "pr.scope",
        "Puerto Rico Tier 1 scope boundary check",
        "Emits Unsupported for nonresident/part-year, IRC § 933 dual return, Schedule O ABT (> $25,000 non-wage net ABT income), Schedule X, Schedule CO, Act 60, Schedule A, Schedule CT, Schedule A2, Schedule C, or pr.unsupported.*",
        C_SCOPE,
        &[
            "pr.residency",
            "pr.irc933_dual_return",
            "pr.alternate_basic_tax_applicable",
            "pr.optional_tax_elected",
            "pr.schedule_co_elected",
            "pr.act60_decree",
            "pr.schedule_a_claimed",
            "pr.schedule_ct_claimed",
            "pr.preferential_rates_claimed",
            "pr.other_state_credit_claimed",
            "pr.f482.l2c",
            "pr.f482.l13",
            "pr.pr_bank_interest",
            "us.1099-int.*.box1",
            "us.1099-div.*.box1a",
            "us.1099-oid.*.box1",
            "us.1099-r.*.box1",
            "us.schc.l31",
            "us.f1040.l7a",
            "pr.unsupported.*",
        ],
        move |ctx| {
            let res = ctx.get_str("pr.residency");
            if let Some(other) = res
                && !other.is_empty()
                && other != "full_year_resident"
            {
                ctx.emit_unsupported(
                    format!(
                        "Puerto Rico residency {other:?} is outside Tier 1 full-year resident scope"
                    ),
                    vec!["pr.nonresident_or_part_year".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.irc933_dual_return") {
                ctx.emit_unsupported(
                    "Bona fide PR resident with federal Form 1040-SS / IRC § 933 dual-return sourcing is outside Tier 1 scope",
                    vec!["pr.irc933_dual_return".into()],
                    Some("pr-hacienda.i482_en.2025 pp.11-12; IRC § 933".into()),
                );
            }

            let has_non_wage_income = ctx.get_money("pr.f482.l2c") > Money::ZERO
                || ctx.get_money("pr.pr_bank_interest") > Money::ZERO
                || ctx.sum_money("us.1099-int.*.box1") > Money::ZERO
                || ctx.sum_money("us.1099-div.*.box1a") > Money::ZERO
                || ctx.sum_money("us.1099-oid.*.box1") > Money::ZERO
                || ctx.sum_money("us.1099-r.*.box1") > Money::ZERO
                || ctx.get_money("us.schc.l31") != Money::ZERO
                || ctx.get_money("us.f1040.l7a") != Money::ZERO;
            let net_abt_income = ctx.get_money("pr.f482.l13");

            if ctx.get_bool("pr.alternate_basic_tax_applicable")
                || (has_non_wage_income && net_abt_income > abt_threshold)
            {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule O Alternate Basic Tax (net ABT income > $25,000 for non-wage filers) is outside Tier 1 scope",
                    vec!["pr.alternate_basic_tax".into()],
                    Some("pr-hacienda.f482_en.2025 p.51 (Schedule O); pr-hacienda.i482_en.2025 pp.20, 82-83".into()),
                );
            }

            if ctx.get_bool("pr.optional_tax_elected") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule X Optional Tax (PR IRC § 1021.06) is outside Tier 1 scope",
                    vec!["pr.optional_tax".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_co_elected") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule CO Optional Joint Computation is outside Tier 1 scope",
                    vec!["pr.schedule_co".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.act60_decree") {
                ctx.emit_unsupported(
                    "Puerto Rico Act 60-2019 / Act 14-2017 / Schedule F1 exemption decree is outside Tier 1 scope",
                    vec!["pr.act60".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_a_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule A Individual itemized deductions are outside Tier 1 scope",
                    vec!["pr.schedule_a".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_ct_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule CT Earned Income Credit (Crédito por Trabajo) is outside Tier 1 scope",
                    vec!["pr.schedule_ct".into()],
                    Some("pr-hacienda.sch_ct_en.2025".into()),
                );
            }

            if ctx.get_bool("pr.preferential_rates_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule A2 preferential tax rates are outside Tier 1 scope",
                    vec!["pr.schedule_a2".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule C credit for taxes paid to U.S./states/foreign countries is outside Tier 1 scope",
                    vec!["pr.schedule_c".into()],
                    Some(C_SCOPE.into()),
                );
            }

            for (key, _) in ctx.query("pr.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported Puerto Rico Tier 1 scope"),
                    vec![key.to_string()],
                    Some(C_SCOPE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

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
        m.register_rules(&mut graph).expect("pr register_rules");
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
        assert_eq!(p.regime.regime, "territory");
        assert!(p.regime.filing_required);
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(7_000));
        assert_eq!(p.exemptions.personal_single, Money::from_dollars(3_500));
        assert_eq!(p.exemptions.dependent_full, Money::from_dollars(2_500));
        assert_eq!(p.exemptions.dependent_half, Money::from_dollars(1_250));
        assert_eq!(p.exemptions.veteran_per_person, Money::from_dollars(1_500));
        assert_eq!(
            p.normal_tax_reduction.factor_up_to_threshold,
            Rate::percent("92").unwrap()
        );
        assert_eq!(
            p.normal_tax_reduction.factor_above_threshold,
            Rate::percent("95").unwrap()
        );
        assert_eq!(p.alternate_basic_tax.threshold, Money::from_dollars(25_000));
        let bad = PARAMS_TOML.replace("veteran_per_person", "bad_field");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn pr_bank_interest_exclusion_and_gradual_adjustment_unit() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "pr.pr_bank_interest",
            Value::Money(Money::from_dollars(350)),
        );
        assert_eq!(
            g.get_value("pr.sch_ff.p1.l5").as_money(),
            Some(Money::from_dollars(150))
        );

        g.set_value("us.filing_status", Value::Enum("single".into()));
        assert_eq!(
            g.get_value("pr.sch_ff.p1.l5").as_money(),
            Some(Money::from_dollars(250))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_veteran() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-mfj-dependents-veteran.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_exempt() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-senior-ss-exempt.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_gradual_adj() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-high-earner-gradual-adj.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_irc933_dual_return_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-irc933-dual-return-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["pr.irc933_dual_return".to_string()]
        );
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_abt_schedule_o_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/pr/pr-abt-schedule-o-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["pr.alternate_basic_tax".to_string()]
        );
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn territory_metadata_and_scope_boundaries() {
        let m = module();
        assert_eq!(m.state_code(), "pr");
        assert_eq!(m.tax_regime(), StateTaxRegime::Territory);
        assert_eq!(m.primary_form(), Some("pr.f482"));
        assert_eq!(m.forms().len(), 4);

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("pr.residency", Value::Enum("nonresident".into()));
        g.set_value("pr.optional_tax_elected", Value::Bool(true));
        g.set_value("pr.schedule_co_elected", Value::Bool(true));
        g.set_value("pr.act60_decree", Value::Bool(true));
        g.set_value("pr.schedule_a_claimed", Value::Bool(true));
        g.set_value("pr.schedule_ct_claimed", Value::Bool(true));
        g.set_value("pr.preferential_rates_claimed", Value::Bool(true));
        g.set_value("pr.other_state_credit_claimed", Value::Bool(true));

        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected in [
            "pr.nonresident_or_part_year",
            "pr.optional_tax",
            "pr.schedule_co",
            "pr.act60",
            "pr.schedule_a",
            "pr.schedule_ct",
            "pr.schedule_a2",
            "pr.schedule_c",
        ] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} in {ids:?}"
            );
        }
    }
}
