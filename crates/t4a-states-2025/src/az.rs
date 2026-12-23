//! Arizona TY2025 personal income tax module (`az` — Form 140).
//!
//! Implements Tier 1 full-year resident core for Arizona Form 140 (`StateTaxRegime::Flat`,
//! 2.5% statutory rate) per `research/specs/2025/az/resident.md` and `params/az.toml`.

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

/// Verbatim Arizona TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/az.toml");

const C_FORM140: &str = "AZ Form 140 (2025) pp.1-3; AZ Form 140 Instructions (2025) pp.5-29";
const C_TAX_RATE: &str =
    "AZ Form 140 (2025) p.2, Line 46; AZ Form 140 Instructions (2025) p.21; A.R.S. § 43-1011";
const C_SUBTRACTIONS: &str =
    "AZ Form 140 Instructions (2025) pp.13-16, Lines 23-34; A.R.S. § 43-1022";
const C_EXEMPTIONS: &str =
    "AZ Form 140 (2025) p.2, Lines 38-41; AZ Form 140 Instructions (2025) pp.6, 20-21";
const C_DEDUCTION: &str =
    "AZ Form 140 Instructions (2025) p.21, Lines 43-44; AZ Form 140 (2025) p.3; A.R.S. § 43-1041";
const C_CREDITS: &str = "AZ Form 140 Instructions (2025) pp.21-26, Lines 49-58";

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
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub charitable_increase_rate: Rate,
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
    pub age_65_born_before: String,
    pub age_65: Money,
    pub blind: Money,
    pub other: Money,
    pub parent_grandparent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub post_2011_ltcg_rate: Rate,
    pub public_pension_max_per_taxpayer: Money,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
    pub able_limit_single: Money,
    pub able_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentTaxCreditParams {
    pub source: String,
    pub note: String,
    pub under_17: Money,
    pub age_17_and_over: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_step: Money,
    pub phaseout_max_excess: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_reduction_rate_per_step: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomeByDependents {
    pub max_dependents: i64,
    pub income: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyIncomeTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_person: Money,
    pub max_credit: ByStatus<Money>,
    pub single_mfs_max_income: Money,
    pub mfj_max_income_by_dependents: Vec<IncomeByDependents>,
    pub hoh_max_income_by_dependents: Vec<IncomeByDependents>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncreasedExciseTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_person: Money,
    pub max_credit: Money,
    pub agi_limit: ByStatus<Money>,
}

/// Verified TY2025 Arizona tax parameters from `params/az.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub subtractions: SubtractionsParams,
    pub dependent_tax_credit: DependentTaxCreditParams,
    pub family_income_tax_credit: FamilyIncomeTaxCreditParams,
    pub increased_excise_tax_credit: IncreasedExciseTaxCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/az.toml"))
    }
}

/// Arizona TY2025 [`StateModule`] (Form 140 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Arizona2025;

impl StateModule for Arizona2025 {
    fn state_code(&self) -> &str {
        "az"
    }

    fn display_name(&self) -> &str {
        "Arizona"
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
        Some("az.f140")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![StateFormMeta::new(
            "az.f140",
            "Form 140 — Arizona Resident Personal Income Tax Return",
        )]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("az.summary.total_tax".into()),
            refund_or_owed_line: Some("az.summary.refund_or_owed".into()),
            agi_line: Some("az.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f140" | "az140" | "az.f140" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("az.f140.l80")
            .as_money()
            .unwrap_or(Money::ZERO);
        // azdor.i140.2025 pp.30, 33 ("Where Should I Mail My Return?") & azdor.f140.2025 p.2
        let mailing_address = if due > Money::ZERO {
            vec![
                "Arizona Department of Revenue".into(),
                "PO Box 52016".into(),
                "Phoenix, AZ 85072-2016".into(),
            ]
        } else {
            vec![
                "Arizona Department of Revenue".into(),
                "PO Box 52138".into(),
                "Phoenix, AZ 85072-2138".into(),
            ]
        };
        let mut attachments = vec![
            "Assemble return in Arizona Form 140 order (pages 1-2, plus pages 3-6 if completed); do not staple any items.".into(),
            "Attach Forms W-2, W-2G, and 1099 after the last page only if they show Arizona income tax withheld.".into(),
            "Sign and date Form 140 page 2 in black ink (both spouses must sign if filing a joint return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Arizona Department of Revenue\" with your SSN and tax year written on the front of your payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_az_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "az", "Arizona", C_FORM140, false);

        for (fact, kind, label, help, cite) in [
            (
                "az.extension_payment",
                QuestionKind::Money,
                "Arizona extension payment (Form 204)",
                "Amount paid with Arizona Form 204 extension request (Line 55).",
                C_FORM140,
            ),
            (
                "az.f140.l15.non_az_muni_interest",
                QuestionKind::Money,
                "Non-Arizona municipal bond interest",
                "Tax-exempt interest from bonds issued by states or municipalities outside Arizona (Line 15).",
                C_FORM140,
            ),
            (
                "az.f140.l23.post2011_net_ltcg",
                QuestionKind::Money,
                "Net long-term capital gain from assets acquired after 2011-12-31",
                "Eligible net long-term capital gain from post-2011 assets for the 25% Arizona subtraction (Line 23).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29a.taxpayer_public_pension",
                QuestionKind::Money,
                "Taxpayer federal/Arizona public pension included in federal AGI",
                "Qualifying U.S. government or Arizona state/local pension benefits (up to $2,500 exclusion, Line 29a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29a.spouse_public_pension",
                QuestionKind::Money,
                "Spouse federal/Arizona public pension included in federal AGI",
                "Spouse qualifying U.S. government or Arizona state/local pension benefits on MFJ return (up to $2,500, Line 29a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29b.military_retirement",
                QuestionKind::Money,
                "Uniformed services retired or retainer pay",
                "100% Arizona subtraction for uniformed services retired/retainer pay in federal AGI (Line 29b).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l34a.529_contributions",
                QuestionKind::Money,
                "Contributions to 529 college savings plans",
                "Eligible 529 contributions for a single beneficiary ($2,000 cap Single/HOH; $4,000 MFJ, Line 34a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l34b.able_contributions",
                QuestionKind::Money,
                "Contributions to 529A (ABLE) accounts",
                "Eligible ABLE contributions for a single beneficiary ($2,000 cap Single/HOH; $4,000 MFJ, Line 34b).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.charitable_cash",
                QuestionKind::Money,
                "Charitable contributions by cash or check",
                "Cash/check charitable gifts eligible for the 34% standard deduction increase (Form 140 p.3 Line 1C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_noncash",
                QuestionKind::Money,
                "Charitable contributions other than cash or check",
                "Non-cash charitable gifts (Form 140 p.3 Line 2C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_carryover",
                QuestionKind::Money,
                "Prior-year charitable contribution carryover",
                "Unused charitable contribution carryover from prior years (Form 140 p.3 Line 3C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_credit_claimed",
                QuestionKind::Money,
                "Charitable contributions claimed for Arizona tax credits",
                "Portion of charitable gifts claimed as an Arizona credit (excluded from Line 44 bump, Line 5C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 Arizona estimated tax",
                "Amount of overpayment to carry forward to 2026 estimated tax (Line 62).",
                C_FORM140,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "az", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Arizona TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Arizona2025)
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

fn born_before_cutoff(ctx: &EvalContext, person_dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid parameter cutoff date");
    ctx.get_date(person_dob_id).is_some_and(|dob| dob < cutoff)
}

fn az_dependent_age_counts(ctx: &EvalContext) -> (i64, i64) {
    let total = ctx.get_integer("us.dependents.count").max(0);
    if total == 0 {
        return (0, 0);
    }
    let mut under_17 = 0i64;
    let mut age_17_plus = 0i64;
    let mut matched = 0i64;
    for i in 0..4usize {
        let is_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"));
        if is_dep && let Some(dob) = ctx.get_date(&format!("us.person.{i}.dob")) {
            if dob.age_on(2025, 12, 31) < 17 {
                under_17 += 1;
            } else {
                age_17_plus += 1;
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
                        || ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.odc")))
                {
                    continue;
                }
                if let Some(dob) = val.as_date() {
                    if dob.age_on(2025, 12, 31) < 17 {
                        under_17 += 1;
                    } else {
                        age_17_plus += 1;
                    }
                    matched += 1;
                }
            }
        }
    }
    (under_17, age_17_plus)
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
            let amount = ctx.get_money(&key);
            if !amount.is_zero() {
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

fn register_az_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 1 boundaries
    node(
        g,
        "az.scope",
        "Arizona Tier 1 scope check",
        "Verifies full-year residency and checks explicit unsupported boundaries",
        C_FORM140,
        &[
            "az.residency",
            "az.other_state_credit_claimed",
            "az.unsupported.*",
            "az.f140.l13.sbi_elected",
            "az.f140.mfs_community_property",
        ],
        |ctx| {
            let mut supported = true;
            if let Some(res) = ctx.get_str("az.residency")
                && res != "full_year_resident"
            {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona part-year resident (Form 140PY) and nonresident (Form 140NR) returns are outside Tier 1 scope",
                    vec!["az.residency".into()],
                    Some(C_FORM140.into()),
                );
            }
            if ctx.get_bool("az.other_state_credit_claimed") {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona Form 309 credit for taxes paid to another state is outside Tier 1 scope",
                    vec!["az.other_state_credit_claimed".into()],
                    Some(C_CREDITS.into()),
                );
            }
            if ctx.get_bool("az.f140.l13.sbi_elected") {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona Small Business Income election (Form 140-SBI) is outside Tier 1 scope",
                    vec!["az.f140.l13.sbi_elected".into()],
                    Some(C_FORM140.into()),
                );
            }
            if ctx.get_bool("az.f140.mfs_community_property") {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona MFS community property allocation is outside Tier 1 scope",
                    vec!["az.f140.mfs_community_property".into()],
                    Some(C_FORM140.into()),
                );
            }
            for (key, val) in ctx.query("az.unsupported.*") {
                if is_non_zero_boundary_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Arizona Tier 1 scope"),
                        vec![key.to_string()],
                        Some(C_FORM140.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // Header checkboxes & counts
    for (id, label, target) in [
        (
            "az.f140.box4",
            "Married filing joint return",
            FilingStatus::Mfj,
        ),
        (
            "az.f140.box6",
            "Married filing separate return",
            FilingStatus::Mfs,
        ),
        ("az.f140.box7", "Single", FilingStatus::Single),
    ] {
        node(
            g,
            id,
            label,
            "Selected filing status on Form 140",
            C_FORM140,
            &["us.filing_status"],
            move |ctx| Value::Bool(parse_status(ctx) == target),
        )?;
    }
    node(
        g,
        "az.f140.box5",
        "Head of household",
        "us.filing_status in [hoh, qss]",
        C_FORM140,
        &["us.filing_status"],
        |ctx| {
            Value::Bool(matches!(
                parse_status(ctx),
                FilingStatus::Hoh | FilingStatus::Qss
            ))
        },
    )?;

    let age65_cutoff = p.exemptions.age_65_born_before.clone();
    node(
        g,
        "az.f140.box8",
        "Age 65 or over count",
        "Count of taxpayer (and spouse if MFJ) born before 1961-01-02 and not claimed as dependent",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        move |ctx| {
            let mut count = 0i64;
            if born_before_cutoff(ctx, "us.taxpayer.dob", &age65_cutoff)
                && !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                count += 1;
            }
            if parse_status(ctx) == FilingStatus::Mfj
                && born_before_cutoff(ctx, "us.spouse.dob", &age65_cutoff)
                && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
            {
                count += 1;
            }
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "az.f140.box9",
        "Blind count",
        "Count of blind taxpayer (and eligible spouse)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        |ctx| {
            let st = parse_status(ctx);
            let mut count = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
            let spouse_eligible = st == FilingStatus::Mfj
                || (st == FilingStatus::Mfs
                    && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
            if spouse_eligible && ctx.get_bool("us.spouse.is_blind") {
                count += 1;
            }
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "az.f140.box10a",
        "Dependents under age 17",
        "Count of qualifying dependents under age 17 at year-end",
        C_EXEMPTIONS,
        &[
            "us.dependents.count",
            "us.person.*.dob",
            "us.f1040.l0.dependent.**",
        ],
        |ctx| Value::Integer(az_dependent_age_counts(ctx).0),
    )?;

    node(
        g,
        "az.f140.box10b",
        "Dependents age 17 and over",
        "Count of qualifying dependents age 17 and over at year-end",
        C_EXEMPTIONS,
        &[
            "us.dependents.count",
            "us.person.*.dob",
            "us.f1040.l0.dependent.**",
        ],
        |ctx| Value::Integer(az_dependent_age_counts(ctx).1),
    )?;

    node(
        g,
        "az.f140.box11a",
        "Qualifying parents and grandparents",
        "0 in Tier 1; non-zero emits Unsupported",
        C_EXEMPTIONS,
        &["az.f140.box11a.qualifying_parents_count"],
        |ctx| {
            let count = ctx.get_integer("az.f140.box11a.qualifying_parents_count");
            if count != 0 {
                ctx.emit_unsupported(
                    "Arizona Form 140 Box 11a / Line 41 qualifying parent/grandparent exemption is outside Tier 1 scope",
                    vec!["az.f140.box11a.qualifying_parents_count".into()],
                    Some(C_EXEMPTIONS.into()),
                );
            }
            Value::Integer(0)
        },
    )?;

    // Income, additions, subtractions
    money_line(
        g,
        "az.f140.l12",
        "Federal adjusted gross income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_FORM140,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            }
        },
    )?;

    money_line(
        g,
        "az.f140.l13",
        "Small Business Income (Form 140-SBI)",
        "$0 in Tier 1",
        C_FORM140,
        &[],
        |_| Money::ZERO,
    )?;

    money_line(
        g,
        "az.f140.l14",
        "Modified federal adjusted gross income",
        "az.f140.l12 - az.f140.l13",
        C_FORM140,
        &["az.f140.l12", "az.f140.l13"],
        |ctx| ctx.get_money("az.f140.l12") - ctx.get_money("az.f140.l13"),
    )?;

    money_line(
        g,
        "az.f140.l15",
        "Non-Arizona municipal interest",
        "az.f140.l15.non_az_muni_interest",
        C_FORM140,
        &["az.f140.l15.non_az_muni_interest"],
        |ctx| {
            ctx.get_money("az.f140.l15.non_az_muni_interest")
                .non_negative()
        },
    )?;

    boundary_money(
        g,
        "az.f140.l16",
        "Partnership income adjustment (addition)",
        "az.f140.l16.partnership_addition",
        C_FORM140,
        "Arizona Form 140 Line 16 partnership income addition is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l17",
        "Total federal depreciation",
        "az.f140.l17.fed_depreciation",
        C_FORM140,
        "Arizona Form 140 Line 17 federal depreciation addition is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l18",
        "Other additions to income",
        "az.f140.l18.other_additions",
        C_FORM140,
        "Arizona Form 140 Line 18 other additions to income are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l19",
        "Subtotal after additions",
        "l14 + l15 + l16 + l17 + l18",
        C_FORM140,
        &[
            "az.f140.l14",
            "az.f140.l15",
            "az.f140.l16",
            "az.f140.l17",
            "az.f140.l18",
        ],
        |ctx| {
            ctx.get_money("az.f140.l14")
                + ctx.get_money("az.f140.l15")
                + ctx.get_money("az.f140.l16")
                + ctx.get_money("az.f140.l17")
                + ctx.get_money("az.f140.l18")
        },
    )?;

    money_line(
        g,
        "az.f140.l20",
        "Total net capital gain or (loss)",
        "us.f1040.l7a",
        C_SUBTRACTIONS,
        &["us.f1040.l7a"],
        |ctx| ctx.get_money("us.f1040.l7a"),
    )?;
    money_line(
        g,
        "az.f140.l21",
        "Total net short-term capital gain or (loss)",
        "us.schd.l7",
        C_SUBTRACTIONS,
        &["us.schd.l7"],
        |ctx| ctx.get_money("us.schd.l7"),
    )?;
    money_line(
        g,
        "az.f140.l22",
        "Total net long-term capital gain or (loss)",
        "us.schd.l15 (or 1099-DIV box 2a)",
        C_SUBTRACTIONS,
        &["us.schd.l15", "us.1099-div.*.box2a"],
        |ctx| {
            if !ctx.get("us.schd.l15").is_absent() {
                ctx.get_money("us.schd.l15")
            } else {
                ctx.sum_money("us.1099-div.*.box2a")
            }
        },
    )?;
    money_line(
        g,
        "az.f140.l23",
        "Net LTCG from assets acquired after 2011-12-31",
        "max(0, az.f140.l23.post2011_net_ltcg)",
        C_SUBTRACTIONS,
        &["az.f140.l23.post2011_net_ltcg"],
        |ctx| {
            ctx.get_money("az.f140.l23.post2011_net_ltcg")
                .non_negative()
        },
    )?;

    let ltcg_rate = p.subtractions.post_2011_ltcg_rate;
    money_line(
        g,
        "az.f140.l24",
        "25% post-2011 net long-term capital gain subtraction",
        "round_dollars(az.f140.l23 * 25%)",
        C_SUBTRACTIONS,
        &["az.f140.l23"],
        move |ctx| ctx.get_money("az.f140.l23").mul_rate_dollars(ltcg_rate),
    )?;

    boundary_money(
        g,
        "az.f140.l25",
        "Qualified small business net capital gain",
        "az.f140.l25.qsb_capital_gain",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 25 qualified small business capital gain subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l26",
        "Recalculated Arizona depreciation",
        "az.f140.l26.az_depreciation",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 26 Arizona depreciation subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l27",
        "Partnership income adjustment (subtraction)",
        "az.f140.l27.partnership_subtraction",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 27 partnership income subtraction is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l28",
        "Interest on U.S. obligations",
        "sum(us.1099-int.*.box3)",
        C_SUBTRACTIONS,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    let pension_cap = p.subtractions.public_pension_max_per_taxpayer;
    money_line(
        g,
        "az.f140.l29a",
        "Exclusion for federal/Arizona/local government pensions",
        "min(taxpayer_public_pension, $2,500) + min(spouse_public_pension, $2,500) if MFJ",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l29a.taxpayer_public_pension",
            "az.f140.l29a.spouse_public_pension",
        ],
        move |ctx| {
            let tp = ctx
                .get_money("az.f140.l29a.taxpayer_public_pension")
                .non_negative()
                .round_dollars()
                .min(pension_cap);
            let sp = if parse_status(ctx) == FilingStatus::Mfj {
                ctx.get_money("az.f140.l29a.spouse_public_pension")
                    .non_negative()
                    .round_dollars()
                    .min(pension_cap)
            } else {
                Money::ZERO
            };
            tp + sp
        },
    )?;

    money_line(
        g,
        "az.f140.l29b",
        "Uniformed services retired or retainer pay",
        "az.f140.l29b.military_retirement",
        C_SUBTRACTIONS,
        &["az.f140.l29b.military_retirement"],
        |ctx| {
            ctx.get_money("az.f140.l29b.military_retirement")
                .non_negative()
        },
    )?;

    money_line(
        g,
        "az.f140.l30",
        "Taxable Social Security and Railroad Retirement benefits",
        "us.f1040.l6b",
        C_SUBTRACTIONS,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l31",
        "Certain wages of American Indians",
        "az.f140.l31.indian_wages",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 31 American Indian wage subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l32",
        "Active service pay (Reserves/National Guard/Armed Forces)",
        "az.f140.l32.active_service_pay",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 32 active service military pay subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l33",
        "Net operating loss adjustment",
        "az.f140.l33.nol_adjustment",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 33 net operating loss subtraction is outside Tier 1 scope",
    )?;

    let c529_single = p.subtractions.college_529_limit_single;
    let c529_mfj = p.subtractions.college_529_limit_mfj;
    money_line(
        g,
        "az.f140.l34a",
        "Contributions to 529 College Savings Plans",
        "min(contribution, per_beneficiary_cap) summed across beneficiaries",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l34a.529_contributions",
            "az.f140.l34a.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = match parse_status(ctx) {
                FilingStatus::Mfj => c529_mfj,
                _ => c529_single,
            };
            let per_ben: Money = ctx
                .query("az.f140.l34a.beneficiary.*.amount")
                .into_iter()
                .map(|(_, v)| {
                    v.as_money()
                        .unwrap_or(Money::ZERO)
                        .non_negative()
                        .round_dollars()
                        .min(cap)
                })
                .sum();
            let scalar = ctx
                .get_money("az.f140.l34a.529_contributions")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    let able_single = p.subtractions.able_limit_single;
    let able_mfj = p.subtractions.able_limit_mfj;
    money_line(
        g,
        "az.f140.l34b",
        "Contributions to 529A (ABLE accounts)",
        "min(contribution, per_beneficiary_cap) summed across beneficiaries",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l34b.able_contributions",
            "az.f140.l34b.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = match parse_status(ctx) {
                FilingStatus::Mfj => able_mfj,
                _ => able_single,
            };
            let per_ben: Money = ctx
                .query("az.f140.l34b.beneficiary.*.amount")
                .into_iter()
                .map(|(_, v)| {
                    v.as_money()
                        .unwrap_or(Money::ZERO)
                        .non_negative()
                        .round_dollars()
                        .min(cap)
                })
                .sum();
            let scalar = ctx
                .get_money("az.f140.l34b.able_contributions")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    money_line(
        g,
        "az.f140.l34c",
        "Total 529 and 529A contributions subtraction",
        "az.f140.l34a + az.f140.l34b",
        C_SUBTRACTIONS,
        &["az.f140.l34a", "az.f140.l34b"],
        |ctx| ctx.get_money("az.f140.l34a") + ctx.get_money("az.f140.l34b"),
    )?;

    money_line(
        g,
        "az.f140.l35",
        "Subtotal after subtractions",
        "l19 - (l24 + l25 + l26 + l27 + l28 + l29a + l29b + l30 + l31 + l32 + l33 + l34c)",
        C_FORM140,
        &[
            "az.f140.l19",
            "az.f140.l24",
            "az.f140.l25",
            "az.f140.l26",
            "az.f140.l27",
            "az.f140.l28",
            "az.f140.l29a",
            "az.f140.l29b",
            "az.f140.l30",
            "az.f140.l31",
            "az.f140.l32",
            "az.f140.l33",
            "az.f140.l34c",
        ],
        |ctx| {
            let subs = ctx.get_money("az.f140.l24")
                + ctx.get_money("az.f140.l25")
                + ctx.get_money("az.f140.l26")
                + ctx.get_money("az.f140.l27")
                + ctx.get_money("az.f140.l28")
                + ctx.get_money("az.f140.l29a")
                + ctx.get_money("az.f140.l29b")
                + ctx.get_money("az.f140.l30")
                + ctx.get_money("az.f140.l31")
                + ctx.get_money("az.f140.l32")
                + ctx.get_money("az.f140.l33")
                + ctx.get_money("az.f140.l34c");
            ctx.get_money("az.f140.l19") - subs
        },
    )?;

    boundary_money(
        g,
        "az.f140.l36",
        "Other subtractions from income",
        "az.f140.l36.other_subtractions",
        C_FORM140,
        "Arizona Form 140 Line 36 other subtractions from income are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l37",
        "Subtotal before exemptions",
        "az.f140.l35 - az.f140.l36",
        C_FORM140,
        &["az.f140.l35", "az.f140.l36"],
        |ctx| ctx.get_money("az.f140.l35") - ctx.get_money("az.f140.l36"),
    )?;

    let age65_amt = p.exemptions.age_65;
    money_line(
        g,
        "az.f140.l38",
        "Age 65 or over exemption",
        "box8 * $2,100",
        C_EXEMPTIONS,
        &["az.f140.box8"],
        move |ctx| age65_amt.mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box8")), 1)),
    )?;

    let blind_amt = p.exemptions.blind;
    money_line(
        g,
        "az.f140.l39",
        "Blind exemption",
        "box9 * $1,500",
        C_EXEMPTIONS,
        &["az.f140.box9"],
        move |ctx| blind_amt.mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box9")), 1)),
    )?;

    money_line(
        g,
        "az.f140.l40",
        "Other exemptions",
        "$0 in Tier 1 (Unsupported if box 40E > 0)",
        C_EXEMPTIONS,
        &["az.f140.l40.other_exemptions_count"],
        |ctx| {
            if ctx.get_integer("az.f140.l40.other_exemptions_count") != 0 {
                ctx.emit_unsupported(
                    "Arizona Form 140 Line 40 Other Exemptions are outside Tier 1 scope",
                    vec!["az.f140.l40.other_exemptions_count".into()],
                    Some(C_EXEMPTIONS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "az.f140.l41",
        "Qualifying parents and grandparents exemption",
        "box11a * $10,000 ($0 in Tier 1)",
        C_EXEMPTIONS,
        &["az.f140.box11a"],
        |_| Money::ZERO,
    )?;

    money_line(
        g,
        "az.f140.l42",
        "Arizona adjusted gross income",
        "max(0, l37 - (l38 + l39 + l40 + l41))",
        C_FORM140,
        &[
            "az.f140.l37",
            "az.f140.l38",
            "az.f140.l39",
            "az.f140.l40",
            "az.f140.l41",
        ],
        |ctx| {
            let ex = ctx.get_money("az.f140.l38")
                + ctx.get_money("az.f140.l39")
                + ctx.get_money("az.f140.l40")
                + ctx.get_money("az.f140.l41");
            (ctx.get_money("az.f140.l37") - ex).non_negative()
        },
    )?;

    // Deductions & tax
    node(
        g,
        "az.f140.itemizes",
        "Arizona itemized deduction elected",
        "True when AZ itemized deduction exceeds standard deduction or is explicitly elected",
        C_DEDUCTION,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.f1040.itemizes",
            "us.scha.l17",
            "az.f140.itemize_election",
        ],
        move |ctx| {
            let st = parse_status(ctx);
            let std_ded = if st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate")
            {
                Money::ZERO
            } else {
                p.standard_deduction.for_status(st)
            };
            let itemizes = ctx.get_bool("az.f140.itemize_election")
                || (ctx.get_bool("us.f1040.itemizes") && ctx.get_money("us.scha.l17") > std_ded);
            Value::Bool(itemizes)
        },
    )?;

    money_line(
        g,
        "az.f140.l43",
        "Standard or itemized deduction",
        "Standard deduction ($0 if MFS spouse itemizes) or AZ itemized deductions",
        C_DEDUCTION,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "az.f140.itemizes",
            "us.scha.l17",
            "us.scha.l1",
            "us.scha.l5a",
            "az.f140.charitable_credit_claimed",
        ],
        move |ctx| {
            let st = parse_status(ctx);
            if ctx.get_bool("az.f140.itemizes") {
                if !ctx.get_money("us.scha.l1").is_zero()
                    || !ctx.get_money("us.scha.l5a").is_zero()
                    || !ctx.get_money("az.f140.charitable_credit_claimed").is_zero()
                {
                    ctx.emit_unsupported(
                        "Arizona Form 140 Schedule A medical/SALT/charitable credit adjustments are outside Tier 1 scope",
                        vec!["az.f140.scha".into()],
                        Some(C_DEDUCTION.into()),
                    );
                }
                ctx.get_money("us.scha.l17")
            } else if st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate") {
                Money::ZERO
            } else {
                p.standard_deduction.for_status(st)
            }
        },
    )?;

    let charity_rate = p.standard_deduction.charitable_increase_rate;
    money_line(
        g,
        "az.f140.l44",
        "Increased standard deduction for charitable gifts",
        "34% of eligible charitable contributions when taking standard deduction",
        C_DEDUCTION,
        &[
            "az.f140.itemizes",
            "az.f140.l43",
            "az.f140.charitable_cash",
            "az.f140.charitable_noncash",
            "az.f140.charitable_carryover",
            "az.f140.charitable_credit_claimed",
        ],
        move |ctx| {
            if ctx.get_bool("az.f140.itemizes") || ctx.get_money("az.f140.l43").is_zero() {
                return Money::ZERO;
            }
            let total_gifts = ctx.get_money("az.f140.charitable_cash").non_negative()
                + ctx.get_money("az.f140.charitable_noncash").non_negative()
                + ctx.get_money("az.f140.charitable_carryover").non_negative();
            let eligible = (total_gifts
                - ctx
                    .get_money("az.f140.charitable_credit_claimed")
                    .non_negative())
            .non_negative();
            eligible.mul_rate_dollars(charity_rate)
        },
    )?;

    money_line(
        g,
        "az.f140.l45",
        "Arizona taxable income",
        "max(0, l42 - l43 - l44)",
        C_FORM140,
        &["az.f140.l42", "az.f140.l43", "az.f140.l44"],
        |ctx| {
            (ctx.get_money("az.f140.l42")
                - ctx.get_money("az.f140.l43")
                - ctx.get_money("az.f140.l44"))
            .non_negative()
        },
    )?;

    let flat_rate = p.tax_rate.flat_rate;
    money_line(
        g,
        "az.f140.l46",
        "Tax (2.5% flat rate)",
        "round_dollars(az.f140.l45 * 2.5%)",
        C_TAX_RATE,
        &["az.f140.l45"],
        move |ctx| eval_flat_tax(ctx.get_money("az.f140.l45"), flat_rate),
    )?;

    boundary_money(
        g,
        "az.f140.l47",
        "Tax from recapture of credits (Form 301)",
        "az.f140.l47.credit_recapture",
        C_CREDITS,
        "Arizona Form 301 credit recapture (Line 47) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l48",
        "Subtotal of tax",
        "az.f140.l46 + az.f140.l47",
        C_FORM140,
        &["az.f140.l46", "az.f140.l47"],
        |ctx| ctx.get_money("az.f140.l46") + ctx.get_money("az.f140.l47"),
    )?;

    // Credits
    money_line(
        g,
        "az.f140.l49",
        "Dependent Tax Credit",
        "(box10a * $100 + box10b * $25) * Table V phaseout factor",
        C_CREDITS,
        &[
            "us.filing_status",
            "az.f140.l12",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            let dtc = &p.dependent_tax_credit;
            let base = dtc
                .under_17
                .mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box10a")), 1))
                + dtc
                    .age_17_and_over
                    .mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box10b")), 1));
            if base.is_zero() {
                return Money::ZERO;
            }
            let st = parse_status(ctx);
            let threshold = *dtc.phaseout_threshold.get(st);
            let excess = (ctx.get_money("az.f140.l12") - threshold).non_negative();
            if excess.is_zero() {
                return base;
            }
            if excess > dtc.phaseout_max_excess {
                return Money::ZERO;
            }
            let step_cents = dtc.phaseout_step.cents();
            let steps = (excess.cents() + step_cents - 1) / step_cents;
            let red = dtc.phaseout_reduction_rate_per_step;
            let factor = Rate::new(
                (red.denominator() - red.numerator() * i128::from(steps)).max(0),
                red.denominator(),
            );
            base.mul_rate_dollars(factor)
        },
    )?;

    money_line(
        g,
        "az.f140.l50",
        "Family income tax credit",
        "min($40 * household_size, cap) if income <= threshold",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "az.f140.l42",
            "az.f140.l38",
            "az.f140.l39",
            "az.f140.l40",
            "az.f140.l41",
            "az.f140.l13",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                return Money::ZERO;
            }
            let fitc = &p.family_income_tax_credit;
            let st = parse_status(ctx);
            let dep_count = ctx.get_integer("az.f140.box10a") + ctx.get_integer("az.f140.box10b");
            let max_income = match st {
                FilingStatus::Single | FilingStatus::Mfs => fitc.single_mfs_max_income,
                FilingStatus::Mfj => fitc
                    .mfj_max_income_by_dependents
                    .iter()
                    .find(|row| dep_count <= row.max_dependents)
                    .map_or(Money::ZERO, |row| row.income),
                FilingStatus::Hoh | FilingStatus::Qss => fitc
                    .hoh_max_income_by_dependents
                    .iter()
                    .find(|row| dep_count <= row.max_dependents)
                    .map_or(Money::ZERO, |row| row.income),
            };
            let income = ctx.get_money("az.f140.l42")
                + ctx.get_money("az.f140.l38")
                + ctx.get_money("az.f140.l39")
                + ctx.get_money("az.f140.l40")
                + ctx.get_money("az.f140.l41")
                + ctx.get_money("az.f140.l13");
            if income > max_income {
                return Money::ZERO;
            }
            let people = 1 + i64::from(st == FilingStatus::Mfj) + dep_count;
            let raw = fitc.per_person.mul_rate(Rate::new(i128::from(people), 1));
            raw.min(*fitc.max_credit.get(st))
        },
    )?;

    boundary_money(
        g,
        "az.f140.l51",
        "Nonrefundable credits (Form 301)",
        "az.f140.l51.form301_credits",
        C_CREDITS,
        "Arizona Form 301 nonrefundable credits (Line 51) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l52",
        "Balance of tax",
        "max(0, l48 - (l49 + l50 + l51))",
        C_FORM140,
        &["az.f140.l48", "az.f140.l49", "az.f140.l50", "az.f140.l51"],
        |ctx| {
            let credits = ctx.get_money("az.f140.l49")
                + ctx.get_money("az.f140.l50")
                + ctx.get_money("az.f140.l51");
            (ctx.get_money("az.f140.l48") - credits).non_negative()
        },
    )?;

    // Payments & refundable credits
    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "az.f140.l53",
        "2025 Arizona income tax withheld",
        "sum_state_w2_withholding(AZ) + sum_state_1099_withholding(AZ)",
        C_FORM140,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "AZ") + sum_state_1099_withholding(ctx, "AZ"),
    )?;

    money_line(
        g,
        "az.f140.l54a",
        "2025 Arizona estimated tax payments",
        "az.estimated_payments",
        C_FORM140,
        &["az.estimated_payments"],
        |ctx| ctx.get_money("az.estimated_payments").non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l54b",
        "Claim of Right",
        "az.f140.l54b.claim_of_right",
        C_FORM140,
        "Arizona Form 140 Box 54b Claim of Right is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l54c",
        "Total estimated payments and Claim of Right",
        "az.f140.l54a + az.f140.l54b",
        C_FORM140,
        &["az.f140.l54a", "az.f140.l54b"],
        |ctx| ctx.get_money("az.f140.l54a") + ctx.get_money("az.f140.l54b"),
    )?;

    money_line(
        g,
        "az.f140.l55",
        "2025 Arizona extension payment (Form 204)",
        "az.extension_payment",
        C_FORM140,
        &["az.extension_payment"],
        |ctx| ctx.get_money("az.extension_payment").non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l56",
        "Increased Excise Tax Credit",
        "min($100, $25 * eligible_persons) if Federal AGI <= limit",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.taxpayer.ssn_valid_for_employment",
            "us.taxpayer.can_be_claimed_as_dependent",
            "az.f140.l56.incarcerated_60_days",
            "az.f140.l12",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            let eic = &p.increased_excise_tax_credit;
            if !ctx.get_bool("us.taxpayer.ssn_valid_for_employment")
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || ctx.get_bool("az.f140.l56.incarcerated_60_days")
            {
                return Money::ZERO;
            }
            let st = parse_status(ctx);
            if ctx.get_money("az.f140.l12") > *eic.agi_limit.get(st) {
                return Money::ZERO;
            }
            let dep_count = ctx.get_integer("az.f140.box10a") + ctx.get_integer("az.f140.box10b");
            let people = 1 + i64::from(st == FilingStatus::Mfj) + dep_count;
            eic.per_person
                .mul_rate(Rate::new(i128::from(people), 1))
                .min(eic.max_credit)
        },
    )?;

    boundary_money(
        g,
        "az.f140.l57",
        "Property Tax Credit (Form 140PTC)",
        "az.f140.l57.property_tax_credit",
        C_CREDITS,
        "Arizona Property Tax Credit (Form 140PTC, Line 57) is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l58",
        "Other refundable credits (308-I/334/349)",
        "az.f140.l58.other_refundable_credits",
        C_CREDITS,
        "Arizona Form 140 Line 58 other refundable credits are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l59",
        "Total payments and refundable credits",
        "l53 + l54c + l55 + l56 + l57 + l58",
        C_FORM140,
        &[
            "az.f140.l53",
            "az.f140.l54c",
            "az.f140.l55",
            "az.f140.l56",
            "az.f140.l57",
            "az.f140.l58",
        ],
        |ctx| {
            ctx.get_money("az.f140.l53")
                + ctx.get_money("az.f140.l54c")
                + ctx.get_money("az.f140.l55")
                + ctx.get_money("az.f140.l56")
                + ctx.get_money("az.f140.l57")
                + ctx.get_money("az.f140.l58")
        },
    )?;

    money_line(
        g,
        "az.f140.l60",
        "Tax due",
        "max(0, l52 - l59)",
        C_FORM140,
        &["az.f140.l52", "az.f140.l59"],
        |ctx| (ctx.get_money("az.f140.l52") - ctx.get_money("az.f140.l59")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l61",
        "Overpayment",
        "max(0, l59 - l52)",
        C_FORM140,
        &["az.f140.l59", "az.f140.l52"],
        |ctx| (ctx.get_money("az.f140.l59") - ctx.get_money("az.f140.l52")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l62",
        "Applied to 2026 estimated tax",
        "min(l61, az.f140.apply_to_estimated_tax)",
        C_FORM140,
        &["az.f140.l61", "az.f140.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("az.f140.l61").min(
                ctx.get_money("az.f140.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    money_line(
        g,
        "az.f140.l63",
        "Balance of overpayment",
        "az.f140.l61 - az.f140.l62",
        C_FORM140,
        &["az.f140.l61", "az.f140.l62"],
        |ctx| (ctx.get_money("az.f140.l61") - ctx.get_money("az.f140.l62")).non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l76",
        "Estimated payment penalty (Form 221)",
        "az.f140.l76.form221_penalty",
        C_FORM140,
        "Arizona Form 221 estimated payment penalty (Line 76) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l78",
        "Total voluntary gifts and penalty",
        "az.f140.l76",
        C_FORM140,
        &["az.f140.l76"],
        |ctx| ctx.get_money("az.f140.l76"),
    )?;

    money_line(
        g,
        "az.f140.l79",
        "Refund",
        "max(0, az.f140.l63 - az.f140.l78)",
        C_FORM140,
        &["az.f140.l63", "az.f140.l78"],
        |ctx| (ctx.get_money("az.f140.l63") - ctx.get_money("az.f140.l78")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l80",
        "Amount owed",
        "If l60 > 0: l60 + l78; else max(0, l78 - l63)",
        C_FORM140,
        &["az.f140.l60", "az.f140.l63", "az.f140.l78"],
        |ctx| {
            let l60 = ctx.get_money("az.f140.l60");
            let l78 = ctx.get_money("az.f140.l78");
            if l60 > Money::ZERO {
                l60 + l78
            } else {
                (l78 - ctx.get_money("az.f140.l63")).non_negative()
            }
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "az.summary.agi",
        "Arizona Adjusted Gross Income",
        "az.f140.l42",
        C_FORM140,
        &["az.f140.l42"],
        |ctx| ctx.get_money("az.f140.l42"),
    )?;
    money_line(
        g,
        "az.summary.total_tax",
        "Arizona Total Tax",
        "az.f140.l52",
        C_FORM140,
        &["az.f140.l52"],
        |ctx| ctx.get_money("az.f140.l52"),
    )?;
    money_line(
        g,
        "az.summary.refund_or_owed",
        "Arizona Refund or Amount Owed",
        "az.f140.l59 - az.f140.l52",
        C_FORM140,
        &["az.f140.l59", "az.f140.l52"],
        |ctx| ctx.get_money("az.f140.l59") - ctx.get_money("az.f140.l52"),
    )?;

    // Printed Form 140 line aliases matching t4a-pdf field-id conventions
    for (line_id, label, src) in [
        (
            "az.f140.l0.filing.mfj",
            "Filing status checkbox: Married filing joint return",
            "az.f140.box4",
        ),
        (
            "az.f140.l0.filing.hoh",
            "Filing status checkbox: Head of household",
            "az.f140.box5",
        ),
        (
            "az.f140.l0.filing.mfs",
            "Filing status checkbox: Married filing separate return",
            "az.f140.box6",
        ),
        (
            "az.f140.l0.filing.single",
            "Filing status checkbox: Single",
            "az.f140.box7",
        ),
    ] {
        node(g, line_id, label, src, C_FORM140, &[src], move |ctx| {
            Value::Bool(ctx.get_bool(src))
        })?;
    }

    for (line_id, label, src) in [
        (
            "az.f140.l0.age65_count",
            "Box 8 Age 65 or over count",
            "az.f140.box8",
        ),
        (
            "az.f140.l0.blind_count",
            "Box 9 Blind count",
            "az.f140.box9",
        ),
        (
            "az.f140.l10a",
            "Box 10a Dependents under age 17",
            "az.f140.box10a",
        ),
        (
            "az.f140.l10b",
            "Box 10b Dependents age 17 and over",
            "az.f140.box10b",
        ),
        (
            "az.f140.l11a",
            "Box 11a Qualifying parents and grandparents",
            "az.f140.box11a",
        ),
        (
            "az.f140.l40.count",
            "Box 40E Other exemptions count",
            "az.f140.l40.other_exemptions_count",
        ),
    ] {
        node(g, line_id, label, src, C_EXEMPTIONS, &[src], move |ctx| {
            Value::Integer(ctx.get_integer(src))
        })?;
    }

    node(
        g,
        "az.f140.l43.itemized",
        "Line 43I Itemized deduction checkbox",
        "az.f140.itemizes",
        C_DEDUCTION,
        &["az.f140.itemizes"],
        |ctx| Value::Bool(ctx.get_bool("az.f140.itemizes")),
    )?;
    node(
        g,
        "az.f140.l43.standard",
        "Line 43S Standard deduction checkbox",
        "!az.f140.itemizes",
        C_DEDUCTION,
        &["az.f140.itemizes"],
        |ctx| Value::Bool(!ctx.get_bool("az.f140.itemizes")),
    )?;
    node(
        g,
        "az.f140.l44.charitable_box",
        "Line 44C Standard deduction charitable increase checkbox",
        "az.f140.l44 > 0",
        C_DEDUCTION,
        &["az.f140.l44"],
        |ctx| Value::Bool(ctx.get_money("az.f140.l44") > Money::ZERO),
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
        m.register_rules(&mut graph).expect("az register_rules");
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
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("2.5").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(15_750));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(31_500));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(23_625));
        assert_eq!(
            p.standard_deduction.charitable_increase_rate,
            Rate::percent("34").unwrap()
        );
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn jorge_and_kate_529_and_table_v_worked_examples() {
        let mut g = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut interview).unwrap();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        // Jorge & Kate 529 example: MFJ, 2 beneficiaries, $5,000 each -> $8,000
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "az.f140.l34a.beneficiary.0.amount",
            Value::Money(Money::from_dollars(5_000)),
        );
        g.set_value(
            "az.f140.l34a.beneficiary.1.amount",
            Value::Money(Money::from_dollars(5_000)),
        );
        assert_eq!(
            g.get_value("az.f140.l34a").as_money(),
            Some(Money::from_dollars(8_000))
        );

        // Table V example: MFJ, 1 child under 17 ($100), Federal AGI $401,500 -> factor 0.90 -> $90
        g.set_value(
            "us.taxpayer.dob",
            Value::Date("1980-01-01".parse().unwrap()),
        );
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(401_500)));
        g.set_value("us.person.0.relationship", Value::Text("son".into()));
        g.set_value(
            "us.person.0.dob",
            Value::Date("2016-05-01".parse().unwrap()),
        );
        g.set_value("us.person.0.citizenship", Value::Text("us_citizen".into()));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        assert_eq!(
            g.get_value("az.f140.l49").as_money(),
            Some(Money::from_dollars(90))
        );
    }

    #[test]
    fn all_az_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2025/az/az-single-w2.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/az/az-mfj-dependents.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/az/az-investor-treasury.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/az/az-senior-retirement.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2025/az/az-high-earner-phaseout.toml"),
                vec![],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2025/az/az-high-earner-other-state-unsupported.toml"
                ),
                vec!["az.other_state_credit_claimed"],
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
