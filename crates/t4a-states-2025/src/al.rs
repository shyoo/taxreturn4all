//! Alabama tax year 2025 module (`al` — Form 40 & Schedule RS / Schedule DS).
//!
//! Implements Tier 1 full-year resident Alabama individual income tax
//! (`StateTaxRegime::Progressive`: `2%` / `4%` / `5%`), computing Form 40 Line 10
//! (Alabama AGI) from the ground up:
//! - Ground-up gross income (W-2 Alabama wages, taxable interest/dividends excluding U.S.
//!   obligations and AL municipal interest, Schedule C/D/E/F, alimony received, Schedule RS
//!   retirement with 100% SS/DB/military exemption and `$6,000` per-spouse age-65+ DC
//!   exclusion), less Part II adjustments (IRA, Keogh/SEP, early withdrawal penalty, alimony
//!   paid, SE health insurance, HSA, AL College Counts 529 up to `$5,000`/`$10,000` MFJ)
//! - Sliding-scale Optional Standard Deduction (`$3,000`–`$2,500` Single, `$8,500`–`$5,000` MFJ,
//!   `$4,250`–`$2,500` MFS, `$5,200`–`$2,500` HOF)
//! - Federal Income Tax Deduction (`us.f1040.l22 + us.f8960.l17 - refundable credits`)
//! - Personal exemption (`$1,500` Single/MFS, `$3,000` MFJ/HOF) and sliding dependent exemption
//!   (`$1,000` / `$500` / `$300` per dependent by AL AGI)
//! - Form 40 Tax Table (`< $100,000`) and Over-`$100,000` Worksheet (`$4,958`/`$4,918 + 5%`)
//! - Explicit `Unsupported` boundaries for non-full-year residency (`Form 40NR`), itemized
//!   deductions (`Schedule A`), `Schedule CR` other-state credit, `al.local_tax_applicable`,
//!   MFS filing joint federal return, and `al.unsupported.*`.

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

/// The Alabama TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/al.toml");

const TAX_YEAR: i32 = 2025;
const C_F40: &str = "AL Form 40 (2025) pp.1-2 (aldor.f40.2025); AL Form 40 Booklet (2025) pp.5-16 (aldor.f40bk.2025)";
const C_TAX: &str = "AL Form 40 Booklet (2025) pp.25-30 (aldor.f40bk.2025); AL Form 40 Tax Table (aldor.f40taxtable.2025); Code of Ala. § 40-18-5";
const C_STD_DED: &str = "AL Form 40 Booklet (2025) pp.8-9 (aldor.f40bk.2025); AL Standard Deduction Chart 40 (aldor.stdded40.2025)";
const C_FED_DED: &str = "AL Form 40 Line 12; AL Federal Income Tax Deduction Worksheet (aldor.fedinctaxded.2025); AL Form 40 Booklet p.31";
const C_SCH_RS: &str =
    "AL Schedule RS (2025) pp.1-2 (aldor.schrs.2025); Code of Ala. § 40-18-19(a)(13)";
const C_EXEMPTIONS: &str =
    "AL Form 40 (2025) Lines 1-4, 13-14, Part III (aldor.f40.2025); AL Form 40 Booklet pp.6, 8, 10";
const C_SCOPE: &str =
    "AL Form 40 (2025); AL Form 40 Booklet (2025) pp.5-19; AL Schedule A/CR (aldor.schcr.2025)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlStatus {
    Single, // includes federal QSS per aldor.f40bk.2025 p.6
    Mfj,
    Mfs,
    Hof,
}

impl AlStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hof,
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
    fn for_status(&self, status: AlStatus) -> &[Bracket] {
        match status {
            AlStatus::Single => &self.single,
            AlStatus::Mfj => &self.mfj,
            AlStatus::Mfs => &self.mfs,
            AlStatus::Hof => &self.hoh,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTableParams {
    pub source: String,
    pub table_ceiling: Money,
    pub over_100k_base_single_mfs_hof: Money,
    pub over_100k_base_mfj: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub over_100k_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdDedTier {
    pub up_to: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Vec<StdDedTier>,
    pub single_floor: Money,
    pub mfj: Vec<StdDedTier>,
    pub mfj_floor: Money,
    pub mfs: Vec<StdDedTier>,
    pub mfs_floor: Money,
    pub hoh: Vec<StdDedTier>,
    pub hoh_floor: Money,
}

impl StandardDeductionParams {
    fn lookup(&self, status: AlStatus, agi: Money) -> Money {
        let (tiers, floor) = match status {
            AlStatus::Single => (&self.single, self.single_floor),
            AlStatus::Mfj => (&self.mfj, self.mfj_floor),
            AlStatus::Mfs => (&self.mfs, self.mfs_floor),
            AlStatus::Hof => (&self.hoh, self.hoh_floor),
        };
        for tier in tiers {
            if agi <= tier.up_to {
                return tier.amount;
            }
        }
        floor
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal_single: Money,
    pub personal_mfj: Money,
    pub personal_mfs: Money,
    pub personal_hoh: Money,
    pub dependent_agi_tier_1_max: Money,
    pub dependent_tier_1_amount: Money,
    pub dependent_agi_tier_2_max: Money,
    pub dependent_tier_2_amount: Money,
    pub dependent_tier_3_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub defined_benefit_pension_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub military_retirement_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub al_municipal_interest_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub unemployment_exempt_rate: Rate,
    pub retirement_dc_exclusion_age_min: i32,
    pub retirement_dc_exclusion_per_taxpayer: Money,
    pub college_counts_529_max_single: Money,
    pub college_counts_529_max_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single: Money,
    pub hoh: Money,
    pub mfj: Money,
    pub mfs: Money,
}

/// Verified TY2025 Alabama tax parameters from `params/al.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub modifications: ModificationsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/al.toml"))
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

/// Sums Alabama-taxable W-2 wages: `box16` where `box15 == "AL"` (if populated),
/// fallback `box1` for untagged/out-of-state W-2s of full-year AL residents.
fn sum_al_w2_wages(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "w2") {
        let state = ctx.get_str(&format!("{base}.box15")).unwrap_or("").trim();
        let wages =
            if state.eq_ignore_ascii_case("AL") && !ctx.get(&format!("{base}.box16")).is_absent() {
                ctx.get_money(&format!("{base}.box16"))
            } else {
                ctx.get_money(&format!("{base}.box1"))
            };
        total += wages.non_negative();
    }
    total.round_dollars()
}

/// Computes taxable 1099-R defined-contribution retirement income for `person`
/// after subtracting 100% exempt Defined Benefit / public / military retirement.
fn taxable_dc_retirement_for_person(ctx: &EvalContext, person: &str) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        if code.eq_ignore_ascii_case("G") || code.eq_ignore_ascii_case("H") {
            continue;
        }
        let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
            ctx.get_money(&format!("{base}.box2a"))
        } else {
            ctx.get_money(&format!("{base}.box1"))
        };
        total += amt.non_negative();
    }
    let db_exempt = ctx
        .get_money(&format!("al.schrs.{person}.db_exempt_amount"))
        .non_negative();
    (total - db_exempt).non_negative().round_dollars()
}

/// Evaluates Form 40 Line 17 Tax Table (`< $100,000`) and Over-`$100,000` Worksheet.
fn compute_al_tax(taxable: Money, status: AlStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.for_status(status);
    let ceiling = p.tax_table.table_ceiling;

    if taxable < ceiling {
        let dollars = taxable.round_dollars().whole_dollars().unwrap_or(0);
        if dollars < 50 {
            return Money::ZERO;
        }
        if dollars < 100 {
            return Money::from_dollars(1);
        }
        let floor_hundred = (dollars / 100) * 100;
        let midpoint = Money::from_dollars(floor_hundred + 50);
        eval_brackets(midpoint, brackets).round_dollars()
    } else {
        let base = if status == AlStatus::Mfj {
            p.tax_table.over_100k_base_mfj
        } else {
            p.tax_table.over_100k_base_single_mfs_hof
        };
        let excess = (taxable - ceiling).non_negative();
        base + excess.mul_rate_dollars(p.tax_table.over_100k_rate)
    }
}

/// Alabama TY2025 [`StateModule`] (`Form 40`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Alabama2025;

impl StateModule for Alabama2025 {
    fn state_code(&self) -> &str {
        "al"
    }

    fn display_name(&self) -> &str {
        "Alabama"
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
        Some("al.f40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("al.f40", "Form 40 — Alabama Individual Income Tax Return"),
            StateFormMeta::new("al.schrs", "Schedule RS — Retirement Income Exclusion"),
            StateFormMeta::new("al.schds", "Schedule DS — Dependents Schedule"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("al.summary.total_tax".into()),
            refund_or_owed_line: Some("al.summary.refund_or_owed".into()),
            agi_line: Some("al.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        match form {
            "f40" | "al.f40" => Some(true),
            "schrs" | "al.schrs" => Some(
                graph
                    .get_value("al.schrs.part2.l10")
                    .as_money()
                    .unwrap_or(Money::ZERO)
                    > Money::ZERO
                    || graph
                        .get_value("al.schrs.part3.l10")
                        .as_money()
                        .unwrap_or(Money::ZERO)
                        > Money::ZERO,
            ),
            "schds" | "al.schds" => {
                Some(graph.get_value("al.f40.part3.l1").as_integer().unwrap_or(0) > 0)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("al.f40.l30")
            .as_money()
            .unwrap_or(Money::ZERO);
        let refund = graph
            .get_value("al.f40.l35")
            .as_money()
            .unwrap_or(Money::ZERO);
        // aldor.f40bk.2025 p.12 ("Where To File")
        let mailing_address = if due > Money::ZERO {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 2401".into(),
                "Montgomery, AL 36140-0001".into(),
            ]
        } else if refund > Money::ZERO {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 154".into(),
                "Montgomery, AL 36135-0001".into(),
            ]
        } else {
            vec![
                "Alabama Department of Revenue".into(),
                "P.O. Box 327469".into(),
                "Montgomery, AL 36132-7469".into(),
            ]
        };
        let mut attachments = vec![
            "Attach Schedule W-2 and copies of all W-2, 1099-R, and 1099 statements showing Alabama tax withheld.".into(),
            "Attach a copy of federal Form 1040 (pages 1-2) and any required Alabama schedules (RS, DS).".into(),
            "Sign and date Form 40 page 2 (both spouses must sign if filing a joint return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Alabama Department of Revenue\" with your SSN and \"2025 Form 40\" on it.".into(),
            );
            attachments.push(
                "Enclose Form 40V payment voucher loose in the envelope with your payment; do not staple payment.".into(),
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
            register_income_and_schrs(g, p)?;
            register_adjustments_deductions_tax(g, p)?;
            register_payments_and_summary(g)?;
            register_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "al", "Alabama", C_F40, true);

        for (fact, kind, label, help, cite, cond) in [
            (
                "al.mfs_joint_federal_return",
                QuestionKind::Bool,
                "Filing separate Alabama return while filing a joint federal return",
                "Married Filing Separate Alabama filers who filed a joint federal return must prorate Federal Income Tax Deduction by FAGI ratio (outside Tier 1 scope).",
                C_FED_DED,
                Some("mfs"),
            ),
            (
                "al.itemizes_deductions",
                QuestionKind::Bool,
                "Itemize deductions on Alabama Schedule A",
                "Alabama allows itemizing independently of federal Schedule A (outside Tier 1 scope).",
                C_F40,
                None,
            ),
            (
                "al.schb.non_al_muni_interest",
                QuestionKind::Money,
                "Non-Alabama state and municipal bond interest",
                "Interest from municipal obligations of states other than Alabama is taxable on Alabama Form 40 Line 6.",
                C_F40,
                None,
            ),
            (
                "al.schrs.taxpayer.db_exempt_amount",
                QuestionKind::Money,
                "Taxpayer 100% exempt pension included on Form 1099-R",
                "Taxable portion of Defined Benefit (IRC § 414(j)), Alabama TRS/ERS, federal CSRS/FERS, or military retirement included on 1099-R Box 2a (100% exempt on Schedule RS Part I).",
                C_SCH_RS,
                None,
            ),
            (
                "al.schrs.spouse.db_exempt_amount",
                QuestionKind::Money,
                "Spouse 100% exempt pension included on Form 1099-R",
                "Spouse taxable portion of Defined Benefit / public / military retirement included on 1099-R Box 2a (100% exempt on Schedule RS Part I).",
                C_SCH_RS,
                Some("mfj"),
            ),
            (
                "al.part2.l8.college_counts_529",
                QuestionKind::Money,
                "Alabama CollegeCounts 529 / PACT contributions",
                "Contributions up to $5,000 ($10,000 MFJ) are deductible on Form 40 Part II Line 8.",
                C_F40,
                None,
            ),
            (
                "al.f40.l33.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 Alabama estimated tax",
                "Portion of overpayment credited to 2026 Alabama estimated tax (Form 40 Line 33).",
                C_F40,
                None,
            ),
        ] {
            let mut q = QuestionDef::new(fact, kind, "al", label)
                .with_help(help)
                .with_citation(cite);
            if let Some(status_req) = cond {
                q = q.with_condition(move |g| {
                    g.get_value("us.filing_status").as_str() == Some(status_req)
                });
            }
            registry.register_question(q);
        }
    }
}

fn register_income_and_schrs(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "al.f40.l5a",
        "Alabama income tax withheld",
        "round_dollars(sum_state_w2_withholding(\"AL\") + sum_state_1099_withholding(\"AL\"))",
        C_F40,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "AL") + sum_state_1099_withholding(ctx, "AL"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l5b",
        "Wages, salaries, tips, etc.",
        "round_dollars(sum_al_w2_wages)",
        C_F40,
        &["us.w2.*.**"],
        sum_al_w2_wages,
    )?;

    money_node(
        g,
        "al.f40.l6",
        "Interest and dividend income",
        "round_dollars(sum(1099-int.box1) + sum(1099-div.box1a) + al.schb.non_al_muni_interest)",
        C_F40,
        &[
            "us.1099-int.*.box1",
            "us.1099-div.*.box1a",
            "al.schb.non_al_muni_interest",
        ],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box1")
                + ctx.sum_money("us.1099-div.*.box1a")
                + ctx.get_money("al.schb.non_al_muni_interest"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.part1.l1",
        "Alimony received",
        "round_dollars(us.sch1.l2a)",
        C_F40,
        &["us.sch1.l2a"],
        |ctx| ctx.get_money("us.sch1.l2a").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l2",
        "Business income or (loss)",
        "round_dollars(us.schc.l31)",
        C_F40,
        &["us.schc.l31"],
        |ctx| ctx.get_money("us.schc.l31").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l3",
        "Gain or (loss) from sale of stocks, bonds, etc.",
        "round_dollars(us.schd.l16) (full gain/loss without federal $3,000 cap)",
        C_F40,
        &["us.schd.l16"],
        |ctx| ctx.get_money("us.schd.l16").round_dollars(),
    )?;

    let dc_min_age = p.modifications.retirement_dc_exclusion_age_min;
    let dc_max = p.modifications.retirement_dc_exclusion_per_taxpayer;
    money_node(
        g,
        "al.schrs.part2.l10",
        "Schedule RS Part II Line 10 taxpayer age 65+ DC retirement exclusion",
        "If taxpayer age >= 65 on Dec 31, 2025: min(taxable_dc, $6,000); else $0",
        C_SCH_RS,
        &[
            "us.taxpayer.dob",
            "us.1099-r.*.**",
            "al.schrs.taxpayer.db_exempt_amount",
        ],
        move |ctx| {
            let eligible = ctx
                .get_date("us.taxpayer.dob")
                .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= dc_min_age);
            if !eligible {
                return Money::ZERO;
            }
            taxable_dc_retirement_for_person(ctx, "taxpayer").min(dc_max)
        },
    )?;

    money_node(
        g,
        "al.schrs.part3.l10",
        "Schedule RS Part III Line 10 spouse age 65+ DC retirement exclusion",
        "If MFJ and spouse age >= 65 on Dec 31, 2025: min(taxable_dc, $6,000); else $0",
        C_SCH_RS,
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.1099-r.*.**",
            "al.schrs.spouse.db_exempt_amount",
        ],
        move |ctx| {
            if AlStatus::from_ctx(ctx) != AlStatus::Mfj {
                return Money::ZERO;
            }
            let eligible = ctx
                .get_date("us.spouse.dob")
                .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= dc_min_age);
            if !eligible {
                return Money::ZERO;
            }
            taxable_dc_retirement_for_person(ctx, "spouse").min(dc_max)
        },
    )?;

    money_node(
        g,
        "al.schrs.part4.l3",
        "Schedule RS Part IV Line 3 taxable retirement income",
        "max(0, tp_dc - part2.l10) + max(0, sp_dc - part3.l10)",
        C_SCH_RS,
        &[
            "us.filing_status",
            "us.1099-r.*.**",
            "al.schrs.taxpayer.db_exempt_amount",
            "al.schrs.spouse.db_exempt_amount",
            "al.schrs.part2.l10",
            "al.schrs.part3.l10",
        ],
        |ctx| {
            let tp_net = (taxable_dc_retirement_for_person(ctx, "taxpayer")
                - ctx.get_money("al.schrs.part2.l10"))
            .non_negative();
            let sp_net = if AlStatus::from_ctx(ctx) == AlStatus::Mfj {
                (taxable_dc_retirement_for_person(ctx, "spouse")
                    - ctx.get_money("al.schrs.part3.l10"))
                .non_negative()
            } else {
                Money::ZERO
            };
            (tp_net + sp_net).round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.part1.l4",
        "Taxable retirement income (Schedule RS Part IV Line 3)",
        "al.schrs.part4.l3",
        C_SCH_RS,
        &["al.schrs.part4.l3"],
        |ctx| ctx.get_money("al.schrs.part4.l3"),
    )?;

    money_node(
        g,
        "al.f40.part1.l5",
        "Rents, royalties, partnerships, estates, trusts",
        "round_dollars(us.sch1.l5)",
        C_F40,
        &["us.sch1.l5"],
        |ctx| ctx.get_money("us.sch1.l5").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l6",
        "Farm income or (loss)",
        "round_dollars(us.schf.l34)",
        C_F40,
        &["us.schf.l34"],
        |ctx| ctx.get_money("us.schf.l34").round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l7",
        "Other taxable income (excluding Social Security and unemployment)",
        "round_dollars(us.sch1.l4 + us.sch1.l8z)",
        C_F40,
        &["us.sch1.l4", "us.sch1.l8z"],
        |ctx| (ctx.get_money("us.sch1.l4") + ctx.get_money("us.sch1.l8z")).round_dollars(),
    )?;

    money_node(
        g,
        "al.f40.part1.l8",
        "Total other income",
        "sum(part1.l1..=l7)",
        C_F40,
        &[
            "al.f40.part1.l1",
            "al.f40.part1.l2",
            "al.f40.part1.l3",
            "al.f40.part1.l4",
            "al.f40.part1.l5",
            "al.f40.part1.l6",
            "al.f40.part1.l7",
        ],
        |ctx| {
            [
                "al.f40.part1.l1",
                "al.f40.part1.l2",
                "al.f40.part1.l3",
                "al.f40.part1.l4",
                "al.f40.part1.l5",
                "al.f40.part1.l6",
                "al.f40.part1.l7",
            ]
            .into_iter()
            .map(|id| ctx.get_money(id))
            .sum::<Money>()
        },
    )?;

    money_node(
        g,
        "al.f40.l7",
        "Other income (Page 2, Part I, Line 8)",
        "al.f40.part1.l8",
        C_F40,
        &["al.f40.part1.l8"],
        |ctx| ctx.get_money("al.f40.part1.l8"),
    )?;

    money_node(
        g,
        "al.f40.l8",
        "Total income",
        "l5b + l6 + l7",
        C_F40,
        &["al.f40.l5b", "al.f40.l6", "al.f40.l7"],
        |ctx| ctx.get_money("al.f40.l5b") + ctx.get_money("al.f40.l6") + ctx.get_money("al.f40.l7"),
    )
}

fn register_adjustments_deductions_tax(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let cap_529_single = p.modifications.college_counts_529_max_single;
    let cap_529_mfj = p.modifications.college_counts_529_max_mfj;
    money_node(
        g,
        "al.f40.part2.l16",
        "Total adjustments to income",
        "IRA + Keogh/SEP + early withdrawal penalty + alimony paid + SE health + HSA + AL CollegeCounts 529",
        C_F40,
        &[
            "us.filing_status",
            "us.sch1.l20",
            "us.sch1.l16",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l17",
            "us.sch1.l13",
            "al.part2.l8.college_counts_529",
        ],
        move |ctx| {
            let cap_529 = if AlStatus::from_ctx(ctx) == AlStatus::Mfj {
                cap_529_mfj
            } else {
                cap_529_single
            };
            let ded_529 = ctx
                .get_money("al.part2.l8.college_counts_529")
                .non_negative()
                .min(cap_529);
            (ctx.get_money("us.sch1.l20")
                + ctx.get_money("us.sch1.l16")
                + ctx.get_money("us.sch1.l18")
                + ctx.get_money("us.sch1.l19a")
                + ctx.get_money("us.sch1.l17")
                + ctx.get_money("us.sch1.l13")
                + ded_529)
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l9",
        "Total adjustments to income (Page 2, Part II, Line 16)",
        "al.f40.part2.l16",
        C_F40,
        &["al.f40.part2.l16"],
        |ctx| ctx.get_money("al.f40.part2.l16"),
    )?;

    money_node(
        g,
        "al.f40.l10",
        "Adjusted gross income (Alabama AGI)",
        "l8 - l9",
        C_F40,
        &["al.f40.l8", "al.f40.l9"],
        |ctx| ctx.get_money("al.f40.l8") - ctx.get_money("al.f40.l9"),
    )?;

    let std_ded = p.standard_deduction.clone();
    money_node(
        g,
        "al.f40.l11",
        "Optional Standard Deduction",
        "Sliding-scale lookup by Alabama AGI (Form 40 Line 10); $0 if itemizing",
        C_STD_DED,
        &["us.filing_status", "al.f40.l10", "al.itemizes_deductions"],
        move |ctx| {
            if ctx.get_bool("al.itemizes_deductions") {
                return Money::ZERO;
            }
            let status = AlStatus::from_ctx(ctx);
            let agi = ctx.get_money("al.f40.l10");
            std_ded.lookup(status, agi)
        },
    )?;

    money_node(
        g,
        "al.f40.ws.fed_tax_ded.l6",
        "Federal Income Tax Deduction Worksheet Line 6",
        "max(0, (us.f1040.l22 + us.f8960.l17) - (us.f1040.l27a + us.f1040.l28 + us.f1040.l29 + us.f1040.l30 + us.sch3.l13a))",
        C_FED_DED,
        &[
            "us.f1040.l22",
            "us.f8960.l17",
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f1040.l30",
            "us.sch3.l13a",
        ],
        |ctx| {
            let gross_tax =
                ctx.get_money("us.f1040.l22") + ctx.get_money("us.f8960.l17").non_negative();
            let refundable = ctx.get_money("us.f1040.l27a")
                + ctx.get_money("us.f1040.l28")
                + ctx.get_money("us.f1040.l29")
                + ctx.get_money("us.f1040.l30")
                + ctx.get_money("us.sch3.l13a");
            (gross_tax - refundable).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l12",
        "Federal income tax deduction",
        "al.f40.ws.fed_tax_ded.l6",
        C_FED_DED,
        &["al.f40.ws.fed_tax_ded.l6"],
        |ctx| ctx.get_money("al.f40.ws.fed_tax_ded.l6"),
    )?;

    let ex = p.exemptions.clone();
    money_node(
        g,
        "al.f40.l13",
        "Personal exemption",
        "$1,500 (Single/QSS/MFS) or $3,000 (MFJ/HOF)",
        C_EXEMPTIONS,
        &["us.filing_status"],
        move |ctx| match AlStatus::from_ctx(ctx) {
            AlStatus::Single => ex.personal_single,
            AlStatus::Mfj => ex.personal_mfj,
            AlStatus::Mfs => ex.personal_mfs,
            AlStatus::Hof => ex.personal_hoh,
        },
    )?;

    node(
        g,
        "al.f40.part3.l1",
        "Number of dependents (Schedule DS)",
        "us.dependents.count",
        C_EXEMPTIONS,
        &["us.dependents.count"],
        |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
    )?;

    let dep_ex = p.exemptions.clone();
    money_node(
        g,
        "al.f40.part3.l2",
        "Dependent exemption allowed",
        "part3.l1 * ($1,000 if l10 <= $50k; $500 if <= $100k; $300 if > $100k)",
        C_EXEMPTIONS,
        &["al.f40.part3.l1", "al.f40.l10"],
        move |ctx| {
            let count = ctx.get_integer("al.f40.part3.l1").max(0);
            if count == 0 {
                return Money::ZERO;
            }
            let agi = ctx.get_money("al.f40.l10");
            let per_dep = if agi <= dep_ex.dependent_agi_tier_1_max {
                dep_ex.dependent_tier_1_amount
            } else if agi <= dep_ex.dependent_agi_tier_2_max {
                dep_ex.dependent_tier_2_amount
            } else {
                dep_ex.dependent_tier_3_amount
            };
            mul_money_i64(per_dep, count)
        },
    )?;

    money_node(
        g,
        "al.f40.l14",
        "Dependent exemption (Page 2, Part III, Line 2)",
        "al.f40.part3.l2",
        C_EXEMPTIONS,
        &["al.f40.part3.l2"],
        |ctx| ctx.get_money("al.f40.part3.l2"),
    )?;

    money_node(
        g,
        "al.f40.l15",
        "Total deductions",
        "l11 + l12 + l13 + l14",
        C_F40,
        &["al.f40.l11", "al.f40.l12", "al.f40.l13", "al.f40.l14"],
        |ctx| {
            ctx.get_money("al.f40.l11")
                + ctx.get_money("al.f40.l12")
                + ctx.get_money("al.f40.l13")
                + ctx.get_money("al.f40.l14")
        },
    )?;

    money_node(
        g,
        "al.f40.l16",
        "Taxable income",
        "max(0, l10 - l15)",
        C_F40,
        &["al.f40.l10", "al.f40.l15"],
        |ctx| {
            (ctx.get_money("al.f40.l10") - ctx.get_money("al.f40.l15"))
                .non_negative()
                .round_dollars()
        },
    )?;

    let params_tax = p.clone();
    money_node(
        g,
        "al.f40.l17",
        "Income tax due",
        "Tax Table (< $100,000) or Over-$100,000 Worksheet ($4,958/$4,918 + 5%)",
        C_TAX,
        &["us.filing_status", "al.f40.l16"],
        move |ctx| {
            let status = AlStatus::from_ctx(ctx);
            let taxable = ctx.get_money("al.f40.l16");
            compute_al_tax(taxable, status, &params_tax)
        },
    )
}

fn register_payments_and_summary(g: &mut Graph) -> Result<(), GraphError> {
    money_node(
        g,
        "al.f40.l18",
        "Net tax due Alabama",
        "al.f40.l17 (Schedule CR/OC credits are $0 in Tier 1)",
        C_F40,
        &["al.f40.l17"],
        |ctx| ctx.get_money("al.f40.l17"),
    )?;

    money_node(
        g,
        "al.f40.l21",
        "Total tax liability",
        "al.f40.l18 (additional taxes and campaign fund are $0 in Tier 1)",
        C_F40,
        &["al.f40.l18"],
        |ctx| ctx.get_money("al.f40.l18"),
    )?;

    money_node(
        g,
        "al.f40.l22",
        "Alabama income tax withheld",
        "al.f40.l5a",
        C_F40,
        &["al.f40.l5a"],
        |ctx| ctx.get_money("al.f40.l5a"),
    )?;

    money_node(
        g,
        "al.f40.l23",
        "2025 estimated tax payments and extension payments",
        "round_dollars(al.estimated_payments)",
        C_F40,
        &["al.estimated_payments"],
        |ctx| {
            ctx.get_money("al.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l27",
        "Total payments",
        "l22 + l23",
        C_F40,
        &["al.f40.l22", "al.f40.l23"],
        |ctx| ctx.get_money("al.f40.l22") + ctx.get_money("al.f40.l23"),
    )?;

    money_node(
        g,
        "al.f40.l29",
        "Adjusted total payments",
        "al.f40.l27",
        C_F40,
        &["al.f40.l27"],
        |ctx| ctx.get_money("al.f40.l27"),
    )?;

    money_node(
        g,
        "al.f40.l30",
        "Amount you owe",
        "max(0, l21 - l29)",
        C_F40,
        &["al.f40.l21", "al.f40.l29"],
        |ctx| {
            (ctx.get_money("al.f40.l21") - ctx.get_money("al.f40.l29"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l32",
        "Amount overpaid",
        "max(0, l29 - l21)",
        C_F40,
        &["al.f40.l29", "al.f40.l21"],
        |ctx| {
            (ctx.get_money("al.f40.l29") - ctx.get_money("al.f40.l21"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.f40.l33",
        "Overpayment applied to 2026 estimated tax",
        "min(l32, round_dollars(al.f40.l33.apply_to_estimated_tax))",
        C_F40,
        &["al.f40.l32", "al.f40.l33.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("al.f40.l33.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("al.f40.l32"))
        },
    )?;

    money_node(
        g,
        "al.f40.l35",
        "Refunded to you",
        "max(0, l32 - l33)",
        C_F40,
        &["al.f40.l32", "al.f40.l33"],
        |ctx| {
            (ctx.get_money("al.f40.l32") - ctx.get_money("al.f40.l33"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "al.summary.agi",
        "Alabama AGI summary",
        "al.f40.l10",
        C_F40,
        &["al.f40.l10"],
        |ctx| ctx.get_money("al.f40.l10"),
    )?;

    money_node(
        g,
        "al.summary.total_tax",
        "Alabama Total Tax summary",
        "al.f40.l21",
        C_F40,
        &["al.f40.l21"],
        |ctx| ctx.get_money("al.f40.l21"),
    )?;

    money_node(
        g,
        "al.summary.refund_or_owed",
        "Alabama Refund (+) or Amount Owed (-)",
        "al.f40.l29 - al.f40.l21",
        C_F40,
        &["al.f40.l29", "al.f40.l21"],
        |ctx| ctx.get_money("al.f40.l29") - ctx.get_money("al.f40.l21"),
    )
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "al.scope",
        "Alabama Tier 1 scope boundary check",
        "Guards non-full-year residency, Schedule A, Schedule CR, local occupational tax, MFS joint federal return, and al.unsupported.*",
        C_SCOPE,
        &[
            "al.residency",
            "al.itemizes_deductions",
            "al.other_state_credit_claimed",
            "al.local_tax_applicable",
            "us.filing_status",
            "al.mfs_joint_federal_return",
            "al.unsupported.*",
            "al.estimated_payments",
            "al.schb.non_al_muni_interest",
            "al.schrs.taxpayer.db_exempt_amount",
            "al.schrs.spouse.db_exempt_amount",
            "al.part2.l8.college_counts_529",
            "al.f40.l33.apply_to_estimated_tax",
        ],
        |ctx| {
            let mut in_scope = true;

            if let Some(res) = ctx.get_str("al.residency")
                && !res.is_empty()
                && res != "full_year_resident"
            {
                in_scope = false;
                ctx.emit_unsupported(
                    format!("Alabama residency {res:?} requires Form 40 Part-Year or Form 40NR and is outside Tier 1 full-year resident scope"),
                    vec!["al.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("al.itemizes_deductions") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama Schedule A itemized deductions (Form 40 Line 11) are outside Tier 1 scope",
                    vec!["al.itemizes_deductions".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("al.other_state_credit_claimed") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama Schedule CR credit for taxes paid to another state (Form 40 Line 18) is outside Tier 1 scope",
                    vec!["al.other_state_credit_claimed".into()],
                    Some("AL Form 40 (2025) Line 18; AL Schedule CR; AL Form 40 Booklet p.10".into()),
                );
            }

            if ctx.get_bool("al.local_tax_applicable") {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama municipal or county occupational taxes are outside Tier 1 Form 40 scope",
                    vec!["al.local_tax_applicable".into()],
                    Some("AL Form 40 Booklet (2025) pp.8, 19".into()),
                );
            }

            if AlStatus::from_ctx(ctx) == AlStatus::Mfs
                && ctx.get_bool("al.mfs_joint_federal_return")
            {
                in_scope = false;
                ctx.emit_unsupported(
                    "Alabama MFS return with a joint federal return requires FAGI ratio allocation on Line 12 and is outside Tier 1 scope",
                    vec!["al.mfs_joint_federal_return".into()],
                    Some(C_FED_DED.into()),
                );
            }

            for money_id in [
                "al.estimated_payments",
                "al.schb.non_al_muni_interest",
                "al.schrs.taxpayer.db_exempt_amount",
                "al.schrs.spouse.db_exempt_amount",
                "al.part2.l8.college_counts_529",
                "al.f40.l33.apply_to_estimated_tax",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_F40.into()),
                    );
                }
            }

            for (key, val) in ctx.query("al.unsupported.*") {
                if is_active_unsupported(val) {
                    in_scope = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Alabama Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Builds the Alabama TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Alabama2025)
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
        m.register_rules(&mut graph).expect("al register_rules");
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
            if let Some(actual_i) = val.as_integer() {
                let exp_i: i64 = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad int {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    actual_i, exp_i,
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            } else {
                let expected_money: Money = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    val.as_money(),
                    Some(expected_money),
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            }
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 3);
        assert_eq!(
            p.standard_deduction.single_floor,
            Money::from_dollars(2_500)
        );
        assert_eq!(p.standard_deduction.mfj_floor, Money::from_dollars(5_000));
        assert_eq!(p.exemptions.personal_single, Money::from_dollars(1_500));
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(3_000));

        let bad = PARAMS_TOML.replace("single_floor", "unknown_floor");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/al/al-single-w2.toml"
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
            "../../../fixtures/states/2025/al/al-mfj-dependents.toml"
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
            "../../../fixtures/states/2025/al/al-senior-retirement.toml"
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
            "../../../fixtures/states/2025/al/al-investor-treasury.toml"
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
    fn fixture_high_earner_over100k() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/al/al-high-earner-over100k.toml"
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
    fn fixture_high_earner_other_state_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/al/al-high-earner-other-state-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["al.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = Alabama2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(m.form_required("f40", &g), Some(true));
        assert_eq!(m.form_required("al.f40", &g), Some(true));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("al.f40.l30", Value::Money(Money::ZERO));
        g.set_value("al.f40.l35", Value::Money(Money::from_dollars(100)));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 154")),
            "expected refund PO Box 154: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("al.f40.l35", Value::Money(Money::ZERO));
        let cover_zero = m.export_cover(&g).expect("export cover zero");
        assert!(
            cover_zero
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 327469")),
            "expected zero-due PO Box 327469: {:?}",
            cover_zero.mailing_address
        );

        g.set_value("al.f40.l30", Value::Money(Money::from_dollars(250)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("P.O. Box 2401")),
            "expected balance-due PO Box 2401: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("Alabama Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
