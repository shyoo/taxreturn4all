//! Georgia TY2026 individual income tax module (`ga` — Form 500, Schedule 1 & Schedule 3).
//!
//! Implements Tier 1 & Tier 2 rules for Georgia Form 500 (`StateTaxRegime::Flat`,
//! 4.99% HB 463 flat rate, $15,000 / $30,000 standard deduction, $5,000 dependent exemption,
//! Georgia itemized deductions, Line 19 Eligible Itemizer Credit, Schedule 3 PY/NR apportionment,
//! and Line 18 Other State(s) Tax Credit) per `research/specs/2026/ga/resident.md`,
//! `research/specs/2026/ga/phase2.md`, and `params/ga.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, SaltDisallowanceMode, compute_apportionment_ratio,
    deserialize_percent_rate, direct_allocation_with_prorated_deductions,
    disallowed_salt_income_tax, eval_flat_tax, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim Georgia TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/ga.toml");

const C_F500: &str =
    "HB 463 (ga-leg.hb463.2026); 2026 GA Form 500 & IT-511 (gador.f500.2026, gador.it511.2026)";
const C_TAX_RATE: &str = "O.C.G.A. § 48-7-20(a.1)(1) (ga-leg.hb463.2026 § 2-1); ga-dor.emp-guide.2026 p.3; ga-dor.tax-updates.2026; gador.it511.2026 p.9";
const C_SCH1: &str = "O.C.G.A. § 48-7-27(a) (ga-leg.hb463.2026 §§ 2-3, 2-4); 2026 GA IT-511 Booklet (gador.it511.2026)";
const C_SCH3: &str =
    "O.C.G.A. § 48-7-30; 2026 GA IT-511 Booklet (gador.it511.2026); ga-leg.hb463.2026";
const C_CREDITS: &str = "2026 GA IT-511 Booklet pp.9, 18, 69-70 (gador.it511.2026); O.C.G.A. § 48-7-29.27 (Form IND-CR 215)";
const C_OVERTIME_TIPS: &str =
    "O.C.G.A. § 48-7-27(a)(16)-(17) (ga-leg.hb463.2026 § 2-4); ga-dor.tax-updates.2026";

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
    pub dependent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementExclusionParams {
    pub source: String,
    pub note: String,
    pub age_62_born_before: String,
    pub age_65_born_before: String,
    pub max_earned_income: Money,
    pub cap_age_62_64_or_disabled: Money,
    pub cap_age_65_plus: Money,
    pub military_under_62_base_cap: Money,
    pub military_under_62_additional_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub note: String,
    pub path2college_529_limit_single: Money,
    pub path2college_529_limit_mfj: Money,
    pub overtime_exclusion_cap: Money,
    pub cash_tips_exclusion_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    pub note: String,
    pub low_income_credit_agi_limit: Money,
    pub eligible_itemizer_credit_max_per_taxpayer: Money,
    pub child_tax_credit_per_child_under_6: Money,
    pub child_tax_credit_born_on_or_after: String,
}

/// Verified TY2026 Georgia tax parameters from `params/ga.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub retirement_exclusion: RetirementExclusionParams,
    pub subtractions: SubtractionsParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ga.toml"))
    }
}

/// Georgia TY2026 [`StateModule`] (Form 500, Schedule 1, and Schedule 3 PY/NR).
#[derive(Debug, Clone, Copy, Default)]
pub struct Georgia2026;

impl StateModule for Georgia2026 {
    fn state_code(&self) -> &str {
        "ga"
    }

    fn display_name(&self) -> &str {
        "Georgia"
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
        Some("ga.f500")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("ga.f500", "Form 500 — Georgia Individual Income Tax Return"),
            StateFormMeta::new(
                "ga.f500.sch1",
                "Form 500 Schedule 1 — Adjustments to Income",
            ),
            StateFormMeta::new(
                "ga.f500.sch3",
                "Form 500 Schedule 3 — Part-Year and Nonresident Computation of Georgia Taxable Income",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ga.summary.total_tax".into()),
            refund_or_owed_line: Some("ga.summary.refund_or_owed".into()),
            agi_line: Some("ga.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // TY2026 paper PDF export is disabled pending 2026 AcroForm field-map verification.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ga.f500.l45")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses verified against gador.it511.2026 p.7 Form 500 ("Where to Mail").
        let mailing_address = if due > Money::ZERO {
            vec![
                "Georgia Department of Revenue Processing Center".into(),
                "PO Box 740399".into(),
                "Atlanta, GA 30374-0399".into(),
            ]
        } else {
            vec![
                "Georgia Department of Revenue Processing Center".into(),
                "PO Box 740392".into(),
                "Atlanta, GA 30374-0392".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 500 PDF export is disabled pending 2026 AcroForm field-map verification."
                .into(),
            "Attach copies of all W-2 and 1099 statements showing Georgia income tax withheld."
                .into(),
            "Mailing addresses verified against 2026 IT-511 Booklet p.7 (gador.it511.2026)."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Georgia Department of Revenue\" and enclose Form 525-TV.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_ga_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ga", "Georgia", C_F500, false);
        register_tier2_ostc_interview(registry, "ga", "Georgia", C_CREDITS);

        for (fact, kind, label, help, cite) in [
            (
                "ga.f500.l7b.unborn_dependents",
                QuestionKind::Count,
                "Number of unborn dependents",
                "Unborn children with a detectable human heartbeat as of Dec 31, 2026 (Form 500 Line 7b, $5,000 exemption each).",
                C_F500,
            ),
            (
                "ga.sch1.l1.non_ga_muni_interest",
                QuestionKind::Money,
                "Non-Georgia municipal or state bond interest",
                "Tax-exempt interest from obligations of states or municipalities other than Georgia (Schedule 1 Line 1).",
                C_SCH1,
            ),
            (
                "ga.sch1.l9.path2college_529",
                QuestionKind::Money,
                "Path2College 529 Plan contributions",
                "Deductible contributions to Georgia Path2College 529 Plan ($4,000 cap Single/HOH/MFS; $8,000 MFJ per beneficiary, Schedule 1 Line 9).",
                C_SCH1,
            ),
            (
                "ga.f500.l12b.other_state_tax",
                QuestionKind::Money,
                "Non-Georgia state/local income taxes on federal Schedule A",
                "State and local income taxes other than Georgia included on federal Schedule A Line 5a (Form 500 Line 12b).",
                C_CREDITS,
            ),
            (
                "ga.f500.l12b.non_ga_inv_interest",
                QuestionKind::Money,
                "Investment interest expense for non-Georgia exempt income",
                "Investment interest expense attributable to income exempt from Georgia tax (Form 500 Line 12b).",
                C_CREDITS,
            ),
            (
                "ga.f500.l19.lived_183_or_dec31",
                QuestionKind::Bool,
                "Lived in Georgia at least 183 days or on Dec 31 (part-year itemizers)",
                "Part-year itemizers who resided in Georgia at least 183 days or on Dec 31, 2026 qualify for the Eligible Itemizer Tax Credit (Form 500 Line 19).",
                C_CREDITS,
            ),
            (
                "ga.sch3.ga_agi",
                QuestionKind::Money,
                "Georgia-source adjusted gross income (Schedule 3 Line 8 Col C)",
                "Override for Georgia-portion AGI for part-year or nonresident returns (defaults to GA W-2 wages when omitted).",
                C_SCH3,
            ),
            (
                "ga.f500.l31.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment credited to 2027 Georgia estimated tax",
                "Amount of overpayment applied to 2027 Georgia estimated tax (Form 500 Line 31).",
                C_F500,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "ga", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Georgia TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Georgia2026)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
    Unrecognized,
}

fn parse_residency(ctx: &EvalContext) -> Residency {
    match ctx.get_str("ga.residency") {
        None | Some("full_year_resident") => Residency::FullYear,
        Some("part_year_resident") => Residency::PartYear,
        Some("nonresident") => Residency::Nonresident,
        Some(_) => Residency::Unrecognized,
    }
}

fn is_py_nr(ctx: &EvalContext) -> bool {
    matches!(
        parse_residency(ctx),
        Residency::PartYear | Residency::Nonresident
    )
}

fn is_itemizing(ctx: &EvalContext) -> bool {
    let st = parse_status(ctx);
    ctx.get_bool("us.f1040.itemizes")
        || (st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OstcWorksheet {
    ratio: Rate,
    prorated_deductions: Money,
    credit_income: Money,
    ga_equiv_tax: Money,
    credit: Money,
}

impl OstcWorksheet {
    const ZERO: Self = Self {
        ratio: Rate::ZERO,
        prorated_deductions: Money::ZERO,
        credit_income: Money::ZERO,
        ga_equiv_tax: Money::ZERO,
        credit: Money::ZERO,
    };
}

fn compute_ostc(ctx: &EvalContext, flat_rate: Rate) -> OstcWorksheet {
    if !ctx.get_bool("ga.other_state_credit_claimed") {
        return OstcWorksheet::ZERO;
    }
    let _other_state = ctx.get_str("ga.ostc.other_state");

    let res = parse_residency(ctx);
    if res == Residency::Nonresident {
        ctx.emit_error(
            "Nonresidents are not eligible for the Georgia Form 500 Line 18 Other State(s) Tax Credit",
            vec!["ga.f500.l18".into(), "ga.other_state_credit_claimed".into()],
            Some(C_CREDITS.into()),
        );
        return OstcWorksheet::ZERO;
    }
    if res == Residency::Unrecognized {
        return OstcWorksheet::ZERO;
    }

    let qual = ctx.get_money("ga.ostc.qualifying_income").non_negative();
    let tax_paid = ctx.get_money("ga.ostc.tax_paid").non_negative();
    let l16 = ctx.get_money("ga.f500.l16").non_negative();
    let (base_agi, ded_and_exemp) = match res {
        Residency::FullYear => (
            ctx.get_money("ga.f500.l10"),
            ctx.get_money("ga.f500.l11")
                + ctx.get_money("ga.f500.l12c")
                + ctx.get_money("ga.f500.l14"),
        ),
        Residency::PartYear => (ctx.get_money("ga.sch3.l8c"), ctx.get_money("ga.sch3.l13")),
        Residency::Nonresident | Residency::Unrecognized => unreachable!(),
    };

    let ratio = compute_apportionment_ratio(
        qual,
        base_agi,
        ApportionmentRatioConfig {
            decimal_places: 4,
            cap_at_one: true,
        },
    );
    let prorated_deductions = prorate_by_ratio(ded_and_exemp, ratio, true);
    let credit_income = (qual - prorated_deductions).non_negative();
    let ga_equiv_tax = eval_flat_tax(credit_income, flat_rate).round_dollars();
    let credit = if qual.is_zero() || base_agi <= Money::ZERO || tax_paid.is_zero() || l16.is_zero()
    {
        Money::ZERO
    } else {
        tax_paid.min(ga_equiv_tax).min(l16).non_negative()
    };

    OstcWorksheet {
        ratio,
        prorated_deductions,
        credit_income,
        ga_equiv_tax,
        credit,
    }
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

fn has_overtime_or_tips_trigger(ctx: &EvalContext) -> bool {
    if ctx.get_money("us.sch1a.l13") > Money::ZERO || ctx.get_money("us.sch1a.l21") > Money::ZERO {
        return true;
    }
    for base in doc_bases(ctx, "w2") {
        if ctx.get_money(&format!("{base}.box7_qualified_tips")) > Money::ZERO {
            return true;
        }
        for slot in ["a", "b", "c", "d"] {
            let code = ctx
                .get_str(&format!("{base}.box12{slot}.code"))
                .unwrap_or("")
                .trim();
            if code.eq_ignore_ascii_case("TT") || code.eq_ignore_ascii_case("TP") {
                let amt_id = format!("{base}.box12{slot}.amount");
                if ctx.get(&amt_id).is_absent() || ctx.get_money(&amt_id) > Money::ZERO {
                    return true;
                }
            }
        }
        for (id, val) in ctx.query(&format!("{base}.box12.*.code")) {
            let code = val.as_str().unwrap_or("").trim();
            if code.eq_ignore_ascii_case("TT") || code.eq_ignore_ascii_case("TP") {
                let amt_id = format!("{}.amount", id.trim_end_matches(".code"));
                if ctx.get(&amt_id).is_absent() || ctx.get_money(&amt_id) > Money::ZERO {
                    return true;
                }
            }
        }
    }
    false
}

fn person_retirement_cap(
    ctx: &EvalContext,
    dob_id: &str,
    disabled_id: &str,
    p: &RetirementExclusionParams,
) -> Money {
    let cutoff65: Date = p.age_65_born_before.parse().expect("valid age 65 cutoff");
    let cutoff62: Date = p.age_62_born_before.parse().expect("valid age 62 cutoff");
    if ctx.get_date(dob_id).is_some_and(|d| d < cutoff65) {
        p.cap_age_65_plus
    } else if ctx.get_date(dob_id).is_some_and(|d| d < cutoff62) || ctx.get_bool(disabled_id) {
        p.cap_age_62_64_or_disabled
    } else {
        Money::ZERO
    }
}

fn split_joint_amount(amount: Money, person: &str) -> Money {
    let half = amount.mul_rate(Rate::new(1, 2));
    if person == "taxpayer" {
        half
    } else {
        amount - half
    }
}

fn compute_retirement_exclusion(
    ctx: &EvalContext,
    person: &str,
    p: &RetirementExclusionParams,
) -> Money {
    let st = parse_status(ctx);
    if person == "spouse" && st != FilingStatus::Mfj {
        return Money::ZERO;
    }
    let (dob_id, disabled_id, other_earned_id, other_unearned_id) = if person == "taxpayer" {
        (
            "us.taxpayer.dob",
            "ga.sch1.l7a.permanently_disabled",
            "ga.sch1.l7a.other_earned_income",
            "ga.sch1.l7a.other_unearned_income",
        )
    } else {
        (
            "us.spouse.dob",
            "ga.sch1.l7d.permanently_disabled",
            "ga.sch1.l7d.other_earned_income",
            "ga.sch1.l7d.other_unearned_income",
        )
    };
    let cap = person_retirement_cap(ctx, dob_id, disabled_id, p);
    if cap.is_zero() {
        return Money::ZERO;
    }

    let mut earned = ctx.get_money(other_earned_id).non_negative();
    for base in doc_bases(ctx, "w2") {
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj || owner == person {
            earned += ctx.get_money(&format!("{base}.box1")).non_negative();
        }
    }
    let earned_capped = earned.min(p.max_earned_income);

    let has_ira_taxable_node = !ctx.get(&format!("us.ira.{person}.taxable")).is_absent();
    let mut unearned = ctx.get_money(other_unearned_id).non_negative()
        + if has_ira_taxable_node {
            ctx.get_money(&format!("us.ira.{person}.taxable"))
                .non_negative()
        } else {
            Money::ZERO
        };

    for base in doc_bases(ctx, "1099-r") {
        let owner = doc_owner(ctx, &base);
        let is_ira = ctx.get_bool(&format!("{base}.ira_sep_simple"))
            || ctx.get_bool(&format!("{base}.box7.ira_sep_simple"));
        if (st != FilingStatus::Mfj || owner == person) && (!has_ira_taxable_node || !is_ira) {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                unearned += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    for base in doc_bases(ctx, "1099-int") {
        let box1 = ctx.get_money(&format!("{base}.box1")).non_negative();
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj {
            unearned += box1;
        } else if owner == "joint" {
            unearned += split_joint_amount(box1, person);
        } else if owner == person {
            unearned += box1;
        }
    }

    for base in doc_bases(ctx, "1099-div") {
        let box1a = ctx.get_money(&format!("{base}.box1a")).non_negative();
        let owner = doc_owner(ctx, &base);
        if st != FilingStatus::Mfj {
            unearned += box1a;
        } else if owner == "joint" {
            unearned += split_joint_amount(box1a, person);
        } else if owner == person {
            unearned += box1a;
        }
    }

    let net_cap_gain = ctx.get_money("us.f1040.l7a").non_negative();
    if st != FilingStatus::Mfj {
        unearned += net_cap_gain;
    } else {
        unearned += split_joint_amount(net_cap_gain, person);
    }

    (earned_capped + unearned).min(cap)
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

fn register_ga_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 1/Tier 2 boundaries
    node(
        g,
        "ga.scope",
        "Georgia scope check",
        "Verifies recognized residency status and checks explicit unsupported boundaries including TY2026 HB 463 overtime/tips exclusion",
        C_F500,
        &[
            "ga.residency",
            "ga.unsupported.*",
            "us.w2.*.**",
            "us.sch1a.l13",
            "us.sch1a.l21",
        ],
        |ctx| {
            let mut supported = true;
            if parse_residency(ctx) == Residency::Unrecognized {
                supported = false;
                let res = ctx.get_str("ga.residency").unwrap_or("<unknown>");
                ctx.emit_unsupported(
                    format!("Unrecognized Georgia residency status: {res}"),
                    vec!["ga.residency".into()],
                    Some(C_F500.into()),
                );
            }
            if has_overtime_or_tips_trigger(ctx) {
                supported = false;
                ctx.emit_unsupported(
                    "Georgia HB 463 TY2026 qualified overtime and cash tips exclusions (up to $1,750 each, O.C.G.A. § 48-7-27(a)(16)-(17)) are outside supported scope pending hourly full-time verification and 2026 Form 500 Schedule 1 line instructions",
                    vec!["ga.overtime_tips_exclusion".into()],
                    Some(C_OVERTIME_TIPS.into()),
                );
            }
            for (key, val) in ctx.query("ga.unsupported.*") {
                if is_non_zero_boundary_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Georgia scope"),
                        vec![key.to_string()],
                        Some(C_F500.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // Form 500 Header & Dependents
    node(
        g,
        "ga.f500.l4",
        "Georgia Residency Status",
        "1 (Full-year), 2 (Part-year), 3 (Nonresident)",
        C_F500,
        &["ga.residency"],
        |ctx| {
            Value::Text(
                match ctx.get_str("ga.residency") {
                    Some("part_year_resident") => "2",
                    Some("nonresident") => "3",
                    _ => "1",
                }
                .into(),
            )
        },
    )?;

    node(
        g,
        "ga.f500.l5",
        "Georgia Filing Status",
        "A (Single), B (MFJ), C (MFS), D (HOH/QSS)",
        C_F500,
        &["us.filing_status"],
        |ctx| {
            Value::Text(
                match parse_status(ctx) {
                    FilingStatus::Single => "A",
                    FilingStatus::Mfj => "B",
                    FilingStatus::Mfs => "C",
                    FilingStatus::Hoh | FilingStatus::Qss => "D",
                }
                .into(),
            )
        },
    )?;

    node(
        g,
        "ga.f500.l7a",
        "Number of Qualified Dependents",
        "us.dependents.total (fallback us.dependents.count)",
        C_F500,
        &["us.dependents.total", "us.dependents.count"],
        |ctx| {
            let count = if !ctx.get("us.dependents.total").is_absent() {
                ctx.get_integer("us.dependents.total")
            } else {
                ctx.get_integer("us.dependents.count")
            };
            Value::Integer(count.max(0))
        },
    )?;

    node(
        g,
        "ga.f500.l7b",
        "Number of Unborn Dependents",
        "ga.f500.l7b.unborn_dependents",
        C_F500,
        &["ga.f500.l7b.unborn_dependents"],
        |ctx| Value::Integer(ctx.get_integer("ga.f500.l7b.unborn_dependents").max(0)),
    )?;

    node(
        g,
        "ga.f500.l7c",
        "Total Number of Dependents",
        "ga.f500.l7a + ga.f500.l7b",
        C_F500,
        &["ga.f500.l7a", "ga.f500.l7b"],
        |ctx| Value::Integer(ctx.get_integer("ga.f500.l7a") + ctx.get_integer("ga.f500.l7b")),
    )?;

    // Schedule 1: Adjustments to Income
    money_line(
        g,
        "ga.sch1.l1",
        "Non-Georgia Municipal/State Bond Interest",
        "ga.sch1.l1.non_ga_muni_interest",
        C_SCH1,
        &["ga.sch1.l1.non_ga_muni_interest"],
        |ctx| {
            ctx.get_money("ga.sch1.l1.non_ga_muni_interest")
                .non_negative()
        },
    )?;

    boundary_money(
        g,
        "ga.sch1.l2",
        "Other Georgia Schedule 1 Additions",
        "ga.sch1.l2.other_additions",
        C_SCH1,
        "Georgia Schedule 1 Lines 2-5 additions (Form 4972, 81-86 depreciation, Fed NOL, other) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l6",
        "Total Additions",
        "ga.sch1.l1 + ga.sch1.l2",
        C_SCH1,
        &["ga.sch1.l1", "ga.sch1.l2"],
        |ctx| ctx.get_money("ga.sch1.l1") + ctx.get_money("ga.sch1.l2"),
    )?;

    let ret = &p.retirement_exclusion;
    let ret_deps = [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.w2.*.**",
        "us.1099-r.*.**",
        "us.1099-int.*.**",
        "us.1099-div.*.**",
        "us.ira.taxpayer.taxable",
        "us.ira.spouse.taxable",
        "us.f1040.l7a",
        "ga.sch1.l7a.permanently_disabled",
        "ga.sch1.l7d.permanently_disabled",
        "ga.sch1.l7a.other_earned_income",
        "ga.sch1.l7d.other_earned_income",
        "ga.sch1.l7a.other_unearned_income",
        "ga.sch1.l7d.other_unearned_income",
    ];

    money_line(
        g,
        "ga.sch1.l7a",
        "Taxpayer Retirement Income Exclusion",
        "min(earned_capped_5000 + unearned, max_excl)",
        C_SCH1,
        &ret_deps,
        move |ctx| compute_retirement_exclusion(ctx, "taxpayer", ret),
    )?;

    boundary_money(
        g,
        "ga.sch1.l7b",
        "Taxpayer Military Retirement Exclusion (< age 62)",
        "ga.sch1.l7b.military_retirement",
        C_SCH1,
        "Georgia Schedule 1 Line 7b military retirement exclusion (< age 62) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l7d",
        "Spouse Retirement Income Exclusion (MFJ)",
        "min(earned_capped_5000 + unearned, max_excl) if MFJ",
        C_SCH1,
        &ret_deps,
        move |ctx| compute_retirement_exclusion(ctx, "spouse", ret),
    )?;

    boundary_money(
        g,
        "ga.sch1.l7e",
        "Spouse Military Retirement Exclusion (< age 62)",
        "ga.sch1.l7e.military_retirement",
        C_SCH1,
        "Georgia Schedule 1 Line 7e spouse military retirement exclusion (< age 62) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l7",
        "Total Retirement Income Exclusion",
        "ga.sch1.l7a + ga.sch1.l7b + ga.sch1.l7d + ga.sch1.l7e",
        C_SCH1,
        &["ga.sch1.l7a", "ga.sch1.l7b", "ga.sch1.l7d", "ga.sch1.l7e"],
        |ctx| {
            ctx.get_money("ga.sch1.l7a")
                + ctx.get_money("ga.sch1.l7b")
                + ctx.get_money("ga.sch1.l7d")
                + ctx.get_money("ga.sch1.l7e")
        },
    )?;

    money_line(
        g,
        "ga.sch1.l8",
        "Social Security Benefits (taxable portion)",
        "us.f1040.l6b",
        C_SCH1,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative(),
    )?;

    let p2c_single = p.subtractions.path2college_529_limit_single;
    let p2c_mfj = p.subtractions.path2college_529_limit_mfj;
    money_line(
        g,
        "ga.sch1.l9",
        "Path2College 529 Plan Deduction",
        "min(contribution, per_beneficiary_cap) ($4,000 / $8,000 MFJ)",
        C_SCH1,
        &[
            "us.filing_status",
            "ga.sch1.l9.path2college_529",
            "ga.sch1.l9.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = if parse_status(ctx) == FilingStatus::Mfj {
                p2c_mfj
            } else {
                p2c_single
            };
            let per_ben: Money = ctx
                .query("ga.sch1.l9.beneficiary.*.amount")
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
                .get_money("ga.sch1.l9.path2college_529")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    money_line(
        g,
        "ga.sch1.l10",
        "Interest on U.S. Obligations",
        "sum(us.1099-int.*.box3)",
        C_SCH1,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    boundary_money(
        g,
        "ga.sch1.l11",
        "81-86 Depreciation and Other Subtractions",
        "ga.sch1.l11.other_subtractions",
        C_SCH1,
        "Georgia Schedule 1 Lines 11-12 depreciation and other subtractions are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.sch1.l13",
        "Total Subtractions",
        "l7 + l8 + l9 + l10 + l11",
        C_SCH1,
        &[
            "ga.sch1.l7",
            "ga.sch1.l8",
            "ga.sch1.l9",
            "ga.sch1.l10",
            "ga.sch1.l11",
        ],
        |ctx| {
            ctx.get_money("ga.sch1.l7")
                + ctx.get_money("ga.sch1.l8")
                + ctx.get_money("ga.sch1.l9")
                + ctx.get_money("ga.sch1.l10")
                + ctx.get_money("ga.sch1.l11")
        },
    )?;

    money_line(
        g,
        "ga.sch1.l14",
        "Net Adjustments",
        "ga.sch1.l6 - ga.sch1.l13 (signed)",
        C_SCH1,
        &["ga.sch1.l6", "ga.sch1.l13"],
        |ctx| ctx.get_money("ga.sch1.l6") - ctx.get_money("ga.sch1.l13"),
    )?;

    // Form 500 Income, Deductions, Tax, Credits, Payments
    money_line(
        g,
        "ga.f500.l8",
        "Federal adjusted gross income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_F500,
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
        "ga.f500.l9",
        "Adjustments from Schedule 1",
        "ga.sch1.l14",
        C_F500,
        &["ga.sch1.l14"],
        |ctx| ctx.get_money("ga.sch1.l14"),
    )?;

    money_line(
        g,
        "ga.f500.l10",
        "Georgia adjusted gross income",
        "ga.f500.l8 + ga.f500.l9",
        C_F500,
        &["ga.f500.l8", "ga.f500.l9"],
        |ctx| ctx.get_money("ga.f500.l8") + ctx.get_money("ga.f500.l9"),
    )?;

    money_line(
        g,
        "ga.f500.l11",
        "Georgia Standard Deduction",
        "$30,000 MFJ or $15,000 Single/MFS/HOH/QSS if not itemizing federally",
        &p.standard_deduction.source,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
        ],
        move |ctx| {
            if is_itemizing(ctx) {
                Money::ZERO
            } else {
                p.standard_deduction.for_status(parse_status(ctx))
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l12a",
        "Federal Itemized Deductions",
        "us.scha.l18 if federally itemizing (or MFS spouse itemizes), else $0",
        C_F500,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
            "us.scha.l18",
        ],
        |ctx| {
            if is_itemizing(ctx) {
                ctx.get_money("us.scha.l18").non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l12b",
        "Georgia Itemized Deduction Adjustments",
        "disallowed_salt_income_tax(other_state_tax, us.scha.l5d, us.scha.l5e, ProportionalToCappedSalt, true) + non_ga_inv_interest",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
            "us.scha.sales_tax_election",
            "ga.f500.l12b.other_state_tax",
            "us.scha.l5d",
            "us.scha.l5e",
            "ga.f500.l12b.non_ga_inv_interest",
        ],
        |ctx| {
            if !is_itemizing(ctx) {
                return Money::ZERO;
            }
            let other_state_tax = if ctx.get_bool("us.scha.sales_tax_election") {
                Money::ZERO
            } else {
                ctx.get_money("ga.f500.l12b.other_state_tax").non_negative()
            };
            let (l5d, l5e) =
                if ctx.get("us.scha.l5d").is_absent() && ctx.get("us.scha.l5e").is_absent() {
                    (other_state_tax, other_state_tax)
                } else {
                    (
                        ctx.get_money("us.scha.l5d").non_negative(),
                        ctx.get_money("us.scha.l5e").non_negative(),
                    )
                };
            let disallowed_tax = disallowed_salt_income_tax(
                other_state_tax,
                l5d,
                l5e,
                SaltDisallowanceMode::ProportionalToCappedSalt,
                true,
            );
            let non_ga_inv_int = ctx
                .get_money("ga.f500.l12b.non_ga_inv_interest")
                .non_negative();
            disallowed_tax + non_ga_inv_int
        },
    )?;

    money_line(
        g,
        "ga.f500.l12c",
        "Georgia Itemized Deductions",
        "max(0, ga.f500.l12a - ga.f500.l12b)",
        C_CREDITS,
        &["ga.f500.l12a", "ga.f500.l12b"],
        |ctx| (ctx.get_money("ga.f500.l12a") - ctx.get_money("ga.f500.l12b")).non_negative(),
    )?;

    money_line(
        g,
        "ga.f500.l13",
        "Balance after deduction",
        "ga.f500.l10 - (ga.f500.l11 + ga.f500.l12c)",
        C_F500,
        &["ga.f500.l10", "ga.f500.l11", "ga.f500.l12c"],
        |ctx| {
            ctx.get_money("ga.f500.l10")
                - ctx.get_money("ga.f500.l11")
                - ctx.get_money("ga.f500.l12c")
        },
    )?;

    let dep_ex = p.exemptions.dependent;
    money_line(
        g,
        "ga.f500.l14",
        "Dependent Exemption",
        "ga.f500.l7c * $5,000",
        &p.exemptions.source,
        &["ga.f500.l7c"],
        move |ctx| dep_ex.mul_rate(Rate::new(i128::from(ctx.get_integer("ga.f500.l7c")), 1)),
    )?;

    // Schedule 3: Part-Year and Nonresident Computation of Georgia Taxable Income
    money_line(
        g,
        "ga.sch3.l8a",
        "Schedule 3 Line 8 Col A: Total Adjusted Gross Income",
        "ga.f500.l10 for part-year/nonresident, else $0",
        C_SCH3,
        &["ga.residency", "ga.f500.l10"],
        |ctx| {
            if is_py_nr(ctx) {
                ctx.get_money("ga.f500.l10")
            } else {
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "ga.sch3.l8c",
        "Schedule 3 Line 8 Col C: Georgia Adjusted Gross Income",
        "ga.sch3.ga_agi override; else sum_state_w2_wages(GA) (or ga.f500.l10 for PY without non-GA W-2)",
        C_SCH3,
        &[
            "ga.residency",
            "ga.sch3.ga_agi",
            "ga.f500.l10",
            STATE_W2_WAGES_DEPS[0],
            STATE_W2_WAGES_DEPS[1],
        ],
        |ctx| match parse_residency(ctx) {
            Residency::Nonresident => {
                if !ctx.get("ga.sch3.ga_agi").is_absent() {
                    ctx.get_money("ga.sch3.ga_agi")
                } else {
                    sum_state_w2_wages(ctx, "GA")
                }
            }
            Residency::PartYear => {
                if !ctx.get("ga.sch3.ga_agi").is_absent() {
                    ctx.get_money("ga.sch3.ga_agi")
                } else {
                    let has_non_ga_w2 = ctx.query("us.w2.*.box15").into_iter().any(|(_, v)| {
                        v.as_str().is_some_and(|st| {
                            let t = st.trim();
                            !t.is_empty() && !t.eq_ignore_ascii_case("GA")
                        })
                    });
                    if has_non_ga_w2 {
                        sum_state_w2_wages(ctx, "GA")
                    } else {
                        ctx.get_money("ga.f500.l10")
                    }
                }
            }
            Residency::FullYear | Residency::Unrecognized => Money::ZERO,
        },
    )?;

    node(
        g,
        "ga.sch3.l9",
        "Schedule 3 Line 9: Georgia Income Ratio",
        "If l8a <= 0: 1.0000; else if l8c <= 0: 0.0000; else clamp_unit(round_places(l8c / l8a, 4))",
        C_SCH3,
        &["ga.residency", "ga.sch3.l8a", "ga.sch3.l8c"],
        |ctx| {
            if !is_py_nr(ctx) {
                return Value::Rate(Rate::ZERO);
            }
            let l8a = ctx.get_money("ga.sch3.l8a");
            let l8c = ctx.get_money("ga.sch3.l8c");
            let ratio = if l8a <= Money::ZERO {
                Rate::ONE
            } else if l8c <= Money::ZERO {
                Rate::ZERO
            } else {
                compute_apportionment_ratio(
                    l8c,
                    l8a,
                    ApportionmentRatioConfig {
                        decimal_places: 4,
                        cap_at_one: true,
                    },
                )
            };
            Value::Rate(ratio)
        },
    )?;

    money_line(
        g,
        "ga.sch3.l12",
        "Schedule 3 Line 12: Total Deductions and Exemptions",
        "(ga.f500.l11 + ga.f500.l12c) + ga.f500.l14 for PY/NR",
        C_SCH3,
        &["ga.residency", "ga.f500.l11", "ga.f500.l12c", "ga.f500.l14"],
        |ctx| {
            if is_py_nr(ctx) {
                ctx.get_money("ga.f500.l11")
                    + ctx.get_money("ga.f500.l12c")
                    + ctx.get_money("ga.f500.l14")
            } else {
                Money::ZERO
            }
        },
    )?;

    money_line(
        g,
        "ga.sch3.l13",
        "Schedule 3 Line 13: Prorated Deductions and Exemptions",
        "round_dollars(ga.sch3.l12 * ga.sch3.l9)",
        C_SCH3,
        &["ga.residency", "ga.sch3.l12", "ga.sch3.l9"],
        |ctx| {
            if !is_py_nr(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("ga.sch3.l9").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("ga.sch3.l12"), ratio, true)
        },
    )?;

    money_line(
        g,
        "ga.sch3.l14",
        "Schedule 3 Line 14: Georgia Taxable Income (PY/NR)",
        "max(0, ga.sch3.l8c - ga.sch3.l13)",
        C_SCH3,
        &["ga.residency", "ga.sch3.l8c", "ga.sch3.l12", "ga.sch3.l9"],
        |ctx| {
            if !is_py_nr(ctx) {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("ga.sch3.l9").unwrap_or(Rate::ZERO);
            direct_allocation_with_prorated_deductions(
                ctx.get_money("ga.sch3.l8c"),
                ctx.get_money("ga.sch3.l12"),
                ratio,
                true,
            )
        },
    )?;

    money_line(
        g,
        "ga.f500.l15a",
        "Income before Georgia NOL",
        "ga.sch3.l14 for PY/NR; ga.f500.l13 - ga.f500.l14 for full-year resident",
        C_F500,
        &["ga.residency", "ga.sch3.l14", "ga.f500.l13", "ga.f500.l14"],
        |ctx| {
            if is_py_nr(ctx) {
                ctx.get_money("ga.sch3.l14")
            } else {
                ctx.get_money("ga.f500.l13") - ctx.get_money("ga.f500.l14")
            }
        },
    )?;

    boundary_money(
        g,
        "ga.f500.l15b",
        "Georgia NOL utilized",
        "ga.f500.l15b.nol_utilized",
        C_F500,
        "Georgia Form 500 Line 15b NOL utilization (Schedule 4) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l15c",
        "Georgia Taxable Income",
        "ga.f500.l15a - ga.f500.l15b",
        C_F500,
        &["ga.f500.l15a", "ga.f500.l15b"],
        |ctx| ctx.get_money("ga.f500.l15a") - ctx.get_money("ga.f500.l15b"),
    )?;

    let flat_rate = p.tax_rate.flat_rate;
    money_line(
        g,
        "ga.f500.l16",
        "Tax (4.99% flat rate)",
        "round_dollars(max(0, ga.f500.l15c) * 4.99%)",
        C_TAX_RATE,
        &["ga.f500.l15c"],
        move |ctx| eval_flat_tax(ctx.get_money("ga.f500.l15c"), flat_rate),
    )?;

    let lic_limit = p.credits.low_income_credit_agi_limit;
    money_line(
        g,
        "ga.f500.l17",
        "Low Income Credit",
        "$0 in Tier 1 (Unsupported when tax > $0 and Federal AGI < $20,000)",
        C_CREDITS,
        &[
            "ga.f500.l16",
            "ga.f500.l8",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ga.f500.l17.low_income_credit_claimed",
        ],
        move |ctx| {
            let eligible_and_affects_tax = ctx.get_money("ga.f500.l16") > Money::ZERO
                && ctx.get_money("ga.f500.l8") < lic_limit
                && !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            if eligible_and_affects_tax || ctx.get_bool("ga.f500.l17.low_income_credit_claimed") {
                ctx.emit_unsupported(
                    "Georgia Low Income Credit (Form 500 Line 17) is outside Tier 1 scope",
                    vec!["ga.f500.l17".into()],
                    Some(C_CREDITS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "ga.f500.l18",
        "Other State(s) Tax Credit",
        "Full-Year 11-line & Part-Year 9-line OSTC worksheet (min(tax_paid, ga_equiv_tax, l16); Error/$0 if nonresident)",
        C_CREDITS,
        &[
            "ga.residency",
            "ga.other_state_credit_claimed",
            "ga.ostc.other_state",
            "ga.ostc.qualifying_income",
            "ga.ostc.tax_paid",
            "ga.f500.l10",
            "ga.f500.l11",
            "ga.f500.l12c",
            "ga.f500.l14",
            "ga.f500.l16",
            "ga.sch3.l8c",
            "ga.sch3.l13",
        ],
        move |ctx| compute_ostc(ctx, flat_rate).credit,
    )?;

    let itemizer_credit_max = p.credits.eligible_itemizer_credit_max_per_taxpayer;
    money_line(
        g,
        "ga.f500.l19",
        "Georgia Eligible Itemizer Tax Credit",
        "Up to $300 ($600 MFJ) if itemizing as full-year or 183-day/Dec-31 part-year resident, capped at max(0, l16 - l17 - l18)",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.spouse.itemizes_separate",
            "ga.residency",
            "ga.f500.l19.lived_183_or_dec31",
            "ga.f500.l16",
            "ga.f500.l17",
            "ga.f500.l18",
        ],
        move |ctx| {
            if !is_itemizing(ctx) {
                return Money::ZERO;
            }
            let eligible_residency = match parse_residency(ctx) {
                Residency::FullYear => true,
                Residency::PartYear => ctx.get_bool("ga.f500.l19.lived_183_or_dec31"),
                Residency::Nonresident | Residency::Unrecognized => false,
            };
            if !eligible_residency {
                return Money::ZERO;
            }
            let max_credit = if parse_status(ctx) == FilingStatus::Mfj {
                itemizer_credit_max.mul_rate(Rate::new(2, 1))
            } else {
                itemizer_credit_max
            };
            let remaining_tax = (ctx.get_money("ga.f500.l16")
                - ctx.get_money("ga.f500.l17")
                - ctx.get_money("ga.f500.l18"))
            .non_negative();
            max_credit.min(remaining_tax)
        },
    )?;

    let ctc_per_child = p.credits.child_tax_credit_per_child_under_6;
    let ctc_born_min: Date = p
        .credits
        .child_tax_credit_born_on_or_after
        .parse()
        .expect("valid IND-CR 215 cutoff");
    node(
        g,
        "ga.ind_cr_215.qualifying_children",
        "Qualifying children under age 6 (Form IND-CR 215 Line 1)",
        "Count of dependent children born 2021-01-01 through 2026-12-31 (capped at ga.f500.l7a)",
        C_CREDITS,
        &[
            "ga.f500.l7a",
            "us.person.*.dob",
            "us.person.*.is_dependent",
            "us.person.*.child_for_care_or_hoh_only",
        ],
        move |ctx| {
            let max_deps = ctx.get_integer("ga.f500.l7a").max(0);
            if max_deps == 0 {
                return Value::Integer(0);
            }
            let max_dob = Date::new(2026, 12, 31);
            let young_count = ctx
                .query("us.person.*.dob")
                .into_iter()
                .filter(|(id, v)| {
                    if let Some(prefix) = id.strip_suffix(".dob") {
                        if ctx.get(&format!("{prefix}.is_dependent")).as_bool() == Some(false)
                            || ctx.get_bool(&format!("{prefix}.child_for_care_or_hoh_only"))
                        {
                            return false;
                        }
                    }
                    v.as_date()
                        .is_some_and(|dob| dob >= ctc_born_min && dob <= max_dob)
                })
                .count() as i64;
            Value::Integer(young_count.min(max_deps))
        },
    )?;

    money_line(
        g,
        "ga.ind_cr_215.credit",
        "Georgia Child Tax Credit (Form IND-CR 215 Line 6)",
        "min(round($250 * qualifying_children * ga_ratio), max(0, l16 - l17 - l18 - l19))",
        C_CREDITS,
        &[
            "ga.residency",
            "ga.ind_cr_215.qualifying_children",
            "ga.sch3.l9",
            "ga.f500.l16",
            "ga.f500.l17",
            "ga.f500.l18",
            "ga.f500.l19",
        ],
        move |ctx| {
            let count = ctx.get_integer("ga.ind_cr_215.qualifying_children").max(0);
            if count == 0 {
                return Money::ZERO;
            }
            let base = ctc_per_child.mul_rate(Rate::new(i128::from(count), 1));
            let prorated = match parse_residency(ctx) {
                Residency::FullYear => base,
                Residency::PartYear | Residency::Nonresident => {
                    let ratio = ctx
                        .get_rate("ga.sch3.l9")
                        .unwrap_or(Rate::ZERO)
                        .clamp_unit();
                    prorate_by_ratio(base, ratio, true)
                }
                Residency::Unrecognized => Money::ZERO,
            };
            let remaining = (ctx.get_money("ga.f500.l16")
                - ctx.get_money("ga.f500.l17")
                - ctx.get_money("ga.f500.l18")
                - ctx.get_money("ga.f500.l19"))
            .non_negative();
            prorated.min(remaining)
        },
    )?;

    money_line(
        g,
        "ga.f500.l20",
        "Credits used from IND-CR Summary Worksheet",
        "ga.ind_cr_215.credit + ga.f500.l20.other_credits (other IND-CR credits guarded Unsupported)",
        C_CREDITS,
        &["ga.ind_cr_215.credit", "ga.f500.l20.other_credits"],
        |ctx| {
            let other = ctx.get_money("ga.f500.l20.other_credits");
            if other > Money::ZERO {
                ctx.emit_unsupported(
                    "Georgia Form 500 Line 20 other nonrefundable credits (IND-CR, Schedule 2) are outside supported scope",
                    vec!["ga.f500.l20.other_credits".into()],
                    Some(C_CREDITS.into()),
                );
            }
            ctx.get_money("ga.ind_cr_215.credit") + other.non_negative()
        },
    )?;

    money_line(
        g,
        "ga.f500.l22",
        "Total Credits Used",
        "min(ga.f500.l16, ga.f500.l17 + ga.f500.l18 + ga.f500.l19 + ga.f500.l20)",
        C_F500,
        &[
            "ga.f500.l16",
            "ga.f500.l17",
            "ga.f500.l18",
            "ga.f500.l19",
            "ga.f500.l20",
        ],
        |ctx| {
            ctx.get_money("ga.f500.l16").min(
                ctx.get_money("ga.f500.l17")
                    + ctx.get_money("ga.f500.l18")
                    + ctx.get_money("ga.f500.l19")
                    + ctx.get_money("ga.f500.l20"),
            )
        },
    )?;

    money_line(
        g,
        "ga.f500.l23",
        "Balance (tax after credits)",
        "max(0, ga.f500.l16 - ga.f500.l22)",
        C_F500,
        &["ga.f500.l16", "ga.f500.l22"],
        |ctx| (ctx.get_money("ga.f500.l16") - ctx.get_money("ga.f500.l22")).non_negative(),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "ga.f500.l24",
        "Georgia Income Tax Withheld (W-2 & 1099)",
        "sum_state_w2_withholding(GA) + sum_state_1099_withholding(GA)",
        C_F500,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "GA") + sum_state_1099_withholding(ctx, "GA"),
    )?;

    boundary_money(
        g,
        "ga.f500.l25",
        "Other GA Income Tax Withheld (G2-A/FL/LP/RP)",
        "ga.f500.l25.other_withholding",
        C_F500,
        "Georgia Form 500 Line 25 other withholding (G2-A/FL/LP/RP) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l26",
        "Estimated Tax Paid + Form IT-560",
        "ga.estimated_payments",
        C_F500,
        &["ga.estimated_payments"],
        |ctx| ctx.get_money("ga.estimated_payments").non_negative(),
    )?;

    boundary_money(
        g,
        "ga.f500.l27",
        "Schedule 2B Refundable Tax Credits",
        "ga.f500.l27.refundable_credits",
        C_CREDITS,
        "Georgia Schedule 2B refundable tax credits (Line 27) are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l28",
        "Total Payments",
        "l24 + l25 + l26 + l27",
        C_F500,
        &["ga.f500.l24", "ga.f500.l25", "ga.f500.l26", "ga.f500.l27"],
        |ctx| {
            ctx.get_money("ga.f500.l24")
                + ctx.get_money("ga.f500.l25")
                + ctx.get_money("ga.f500.l26")
                + ctx.get_money("ga.f500.l27")
        },
    )?;

    money_line(
        g,
        "ga.f500.l29",
        "Balance Due",
        "max(0, ga.f500.l23 - ga.f500.l28)",
        C_F500,
        &["ga.f500.l23", "ga.f500.l28"],
        |ctx| (ctx.get_money("ga.f500.l23") - ctx.get_money("ga.f500.l28")).non_negative(),
    )?;

    money_line(
        g,
        "ga.f500.l30",
        "Overpayment",
        "max(0, ga.f500.l28 - ga.f500.l23)",
        C_F500,
        &["ga.f500.l28", "ga.f500.l23"],
        |ctx| (ctx.get_money("ga.f500.l28") - ctx.get_money("ga.f500.l23")).non_negative(),
    )?;

    money_line(
        g,
        "ga.f500.l31",
        "Credited to 2027 Estimated Tax",
        "min(ga.f500.l30, ga.f500.l31.apply_to_estimated_tax)",
        C_F500,
        &["ga.f500.l30", "ga.f500.l31.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("ga.f500.l30").min(
                ctx.get_money("ga.f500.l31.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    boundary_money(
        g,
        "ga.f500.l42",
        "Form 500 UET, late penalty, and interest",
        "ga.f500.l42.penalties",
        C_F500,
        "Georgia Form 500 Lines 42-44 penalties and interest are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "ga.f500.l45",
        "Total Amount Due",
        "If l29 > 0: l29 + l42; else max(0, l42 - (l30 - l31))",
        C_F500,
        &["ga.f500.l29", "ga.f500.l30", "ga.f500.l31", "ga.f500.l42"],
        |ctx| {
            let l29 = ctx.get_money("ga.f500.l29");
            let l42 = ctx.get_money("ga.f500.l42");
            if l29 > Money::ZERO {
                l29 + l42
            } else {
                (l42 - (ctx.get_money("ga.f500.l30") - ctx.get_money("ga.f500.l31"))).non_negative()
            }
        },
    )?;

    money_line(
        g,
        "ga.f500.l46",
        "Refund",
        "max(0, ga.f500.l30 - ga.f500.l31 - ga.f500.l42)",
        C_F500,
        &["ga.f500.l30", "ga.f500.l31", "ga.f500.l42"],
        |ctx| {
            (ctx.get_money("ga.f500.l30")
                - ctx.get_money("ga.f500.l31")
                - ctx.get_money("ga.f500.l42"))
            .non_negative()
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "ga.summary.agi",
        "Georgia Adjusted Gross Income",
        "ga.f500.l10",
        C_F500,
        &["ga.f500.l10"],
        |ctx| ctx.get_money("ga.f500.l10"),
    )?;
    money_line(
        g,
        "ga.summary.total_tax",
        "Georgia Total Tax",
        "ga.f500.l23",
        C_F500,
        &["ga.f500.l23"],
        |ctx| ctx.get_money("ga.f500.l23"),
    )?;
    money_line(
        g,
        "ga.summary.refund_or_owed",
        "Georgia Refund or Amount Owed",
        "ga.f500.l28 - ga.f500.l23",
        C_F500,
        &["ga.f500.l28", "ga.f500.l23"],
        |ctx| ctx.get_money("ga.f500.l28") - ctx.get_money("ga.f500.l23"),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use t4a_graph::Severity;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ga_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn params_load_and_verify_hb463_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("4.99").unwrap());
        assert_eq!(p.flat_tax.rate, Rate::percent("4.99").unwrap());
        assert_eq!(p.standard_deduction.single, d(15_000));
        assert_eq!(p.standard_deduction.mfj, d(30_000));
        assert_eq!(p.exemptions.dependent, d(5_000));
        assert_eq!(p.retirement_exclusion.age_62_born_before, "1965-01-01");
        assert_eq!(p.retirement_exclusion.age_65_born_before, "1962-01-01");
        assert_eq!(p.subtractions.overtime_exclusion_cap, d(1_750));
        assert_eq!(p.subtractions.cash_tips_exclusion_cap, d(1_750));
        assert_eq!(p.credits.eligible_itemizer_credit_max_per_taxpayer, d(300));
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn forms_and_interview_include_tier2_schedule3_and_questions() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert_eq!(form_ids, vec!["ga.f500", "ga.f500.sch1", "ga.f500.sch3"]);
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        let page = reg.get_page(Some("ga"), &Graph::new()).unwrap();
        let facts: Vec<&str> = page.questions.iter().map(|q| q.fact.as_str()).collect();
        for expected in [
            "ga.residency",
            "ga.other_state_credit_claimed",
            "ga.ostc.other_state",
            "ga.ostc.qualifying_income",
            "ga.ostc.tax_paid",
            "ga.f500.l12b.other_state_tax",
            "ga.f500.l12b.non_ga_inv_interest",
            "ga.f500.l19.lived_183_or_dec31",
            "ga.sch3.ga_agi",
        ] {
            assert!(
                facts.contains(&expected),
                "missing interview question {expected}"
            );
        }
    }

    #[test]
    fn overtime_tips_and_unrecognized_residency_trigger_unsupported() {
        let mut g = setup_ga_graph();
        g.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g.set_value("us.w2.0.box12a.code", Value::Text("TT".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(d(2_000)));

        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ga.overtime_tips_exclusion")
        }));

        let mut g2 = setup_ga_graph();
        g2.set_value("ga.residency", Value::Enum("diplomat_other".into()));
        assert!(g2.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ga.residency")
        }));
    }

    #[test]
    fn worked_example_1_itemized_deductions_and_line19_credit() {
        // phase2.md Worked Example 1: Single resident, FAGI $100k, us.scha.l18 = $25k,
        // non-GA state tax $2k, total SALT $12k (uncapped) -> l12a=25k, l12b=2k, l12c=23k,
        // l15c=77k, l16=3842, l19=300, l23=3542.
        let mut g = setup_ga_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l18", Value::Money(d(25_000)));
        g.set_value("us.scha.l5d", Value::Money(d(12_000)));
        g.set_value("us.scha.l5e", Value::Money(d(12_000)));
        g.set_value("ga.f500.l12b.other_state_tax", Value::Money(d(2_000)));

        assert_eq!(g.get_value("ga.f500.l11").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("ga.f500.l12a").as_money(), Some(d(25_000)));
        assert_eq!(g.get_value("ga.f500.l12b").as_money(), Some(d(2_000)));
        assert_eq!(g.get_value("ga.f500.l12c").as_money(), Some(d(23_000)));
        assert_eq!(g.get_value("ga.f500.l15c").as_money(), Some(d(77_000)));
        assert_eq!(g.get_value("ga.f500.l16").as_money(), Some(d(3_842)));
        assert_eq!(g.get_value("ga.f500.l19").as_money(), Some(d(300)));
        assert_eq!(g.get_value("ga.f500.l22").as_money(), Some(d(300)));
        assert_eq!(g.get_value("ga.f500.l23").as_money(), Some(d(3_542)));
        assert_eq!(
            g.get_value("ga.summary.total_tax").as_money(),
            Some(d(3_542))
        );

        // Proportional SALT cap disallowance ($8k non-GA tax, $12k SALT capped at $10k -> $6,667)
        // plus $500 non-GA investment interest -> l12b = $7,167.
        g.set_value("us.scha.l5e", Value::Money(d(10_000)));
        g.set_value("ga.f500.l12b.other_state_tax", Value::Money(d(8_000)));
        g.set_value("ga.f500.l12b.non_ga_inv_interest", Value::Money(d(500)));
        assert_eq!(g.get_value("ga.f500.l12b").as_money(), Some(d(7_167)));
        assert_eq!(g.get_value("ga.f500.l12c").as_money(), Some(d(17_833)));

        // Sales tax election zeros out other_state_tax disallowance, leaving only non_ga_inv_interest.
        g.set_value("us.scha.sales_tax_election", Value::Bool(true));
        assert_eq!(g.get_value("ga.f500.l12b").as_money(), Some(d(500)));

        // MFJ Line 19 cap is $600; Part-Year requires lived_183_or_dec31 = true; Nonresident = $0.
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        assert_eq!(g.get_value("ga.f500.l19").as_money(), Some(d(600)));

        g.set_value("ga.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ga.sch3.ga_agi", Value::Money(d(100_000)));
        assert_eq!(g.get_value("ga.f500.l19").as_money(), Some(Money::ZERO));
        g.set_value("ga.f500.l19.lived_183_or_dec31", Value::Bool(true));
        assert_eq!(g.get_value("ga.f500.l19").as_money(), Some(d(600)));

        g.set_value("ga.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ga.f500.l19").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn worked_example_2_and_3_schedule3_nonresident_and_zero_rules() {
        // Worked Example 2: Nonresident with TX-only W-2 $100,000 -> sch3.l8c=0, l9=0, l14=0, l16=0.
        let mut g2 = setup_ga_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ga.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g2.get_value("ga.sch3.l8a").as_money(), Some(d(100_000)));
        assert_eq!(g2.get_value("ga.sch3.l8c").as_money(), Some(Money::ZERO));
        assert_eq!(g2.get_value("ga.sch3.l9").as_rate(), Some(Rate::ZERO));
        assert_eq!(g2.get_value("ga.sch3.l14").as_money(), Some(Money::ZERO));
        assert_eq!(g2.get_value("ga.f500.l16").as_money(), Some(Money::ZERO));

        // Worked Example 3: Nonresident $40k GA / $60k TX + 1 Dependent -> l9=0.4000, l12=20k,
        // l13=8k, l14=32k, l16=1597.
        let mut g3 = setup_ga_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ga.residency", Value::Enum("nonresident".into()));
        g3.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g3.set_value("us.dependents.count", Value::Integer(1));
        g3.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g3.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box15", Value::Text("GA".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert_eq!(g3.get_value("ga.sch3.l8a").as_money(), Some(d(100_000)));
        assert_eq!(g3.get_value("ga.sch3.l8c").as_money(), Some(d(40_000)));
        assert_eq!(
            g3.get_value("ga.sch3.l9").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g3.get_value("ga.sch3.l12").as_money(), Some(d(20_000)));
        assert_eq!(g3.get_value("ga.sch3.l13").as_money(), Some(d(8_000)));
        assert_eq!(g3.get_value("ga.sch3.l14").as_money(), Some(d(32_000)));
        assert_eq!(g3.get_value("ga.f500.l15a").as_money(), Some(d(32_000)));
        assert_eq!(g3.get_value("ga.f500.l16").as_money(), Some(d(1_597)));

        // IT-511 p. 26 negative/zero ratio rules & p. 27 proration check (39093 / 49500 = 0.7898)
        let mut g_edge = setup_ga_graph();
        g_edge.set_value("us.filing_status", Value::Enum("single".into()));
        g_edge.set_value("ga.residency", Value::Enum("part_year_resident".into()));
        g_edge.set_value("us.f1040.l11a", Value::Money(Money::ZERO));
        g_edge.set_value("ga.sch3.ga_agi", Value::Money(d(-5_000)));
        assert_eq!(g_edge.get_value("ga.sch3.l9").as_rate(), Some(Rate::ONE));

        g_edge.set_value("us.f1040.l11a", Value::Money(d(49_500)));
        g_edge.set_value("ga.sch3.ga_agi", Value::Money(d(39_093)));
        assert_eq!(
            g_edge.get_value("ga.sch3.l9").as_rate(),
            Some(Rate::decimal("0.7898").unwrap())
        );
    }

    #[test]
    fn worked_example_4_ostc_full_year_part_year_and_nonresident_error() {
        // Worked Example 4: Single FYR, $100k wages, NC qual=$40k, tax_paid=$1,500
        // -> l10=100k, l15c=85k, l16=4242, wksht_l3=0.4000, wksht_l7=6k, wksht_l8=34k,
        // wksht_l9=1697, l18=1500, l23=2742.
        let mut g = setup_ga_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("ga.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ga.ostc.other_state", Value::Text("NC".into()));
        g.set_value("ga.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ga.ostc.tax_paid", Value::Money(d(1_500)));

        assert_eq!(g.get_value("ga.f500.l10").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("ga.f500.l15c").as_money(), Some(d(85_000)));
        assert_eq!(g.get_value("ga.f500.l16").as_money(), Some(d(4_242)));
        assert_eq!(g.get_value("ga.f500.l18").as_money(), Some(d(1_500)));
        assert_eq!(g.get_value("ga.f500.l23").as_money(), Some(d(2_742)));

        let mut map = BTreeMap::new();
        for key in [
            "ga.residency",
            "ga.other_state_credit_claimed",
            "ga.ostc.other_state",
            "ga.ostc.qualifying_income",
            "ga.ostc.tax_paid",
            "ga.f500.l10",
            "ga.f500.l11",
            "ga.f500.l12c",
            "ga.f500.l14",
            "ga.f500.l16",
            "ga.sch3.l8c",
            "ga.sch3.l13",
        ] {
            map.insert(key.to_string(), g.get_value(key).clone());
        }
        let ctx = EvalContext::new(&map);
        let ws = compute_ostc(&ctx, Params::load().tax_rate.flat_rate);
        assert_eq!(ws.ratio, Rate::decimal("0.4000").unwrap());
        assert_eq!(ws.prorated_deductions, d(6_000));
        assert_eq!(ws.credit_income, d(34_000));
        assert_eq!(ws.ga_equiv_tax, d(1_697));
        assert_eq!(ws.credit, d(1_500));

        // Part-Year OSTC: 9-line worksheet uses sch3.l8c ($50k of $100k) and sch3.l13 ($7,500)
        // with $20k qualifying income -> ratio 0.4000 -> prorated_ded=$3,000 -> credit_income=$17,000
        // -> ga_equiv_tax=$848 vs tax_paid $1,000 -> l18=$848.
        let mut g_py = setup_ga_graph();
        g_py.set_value("us.filing_status", Value::Enum("single".into()));
        g_py.set_value("ga.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g_py.set_value("ga.sch3.ga_agi", Value::Money(d(50_000)));
        g_py.set_value("ga.other_state_credit_claimed", Value::Bool(true));
        g_py.set_value("ga.ostc.other_state", Value::Text("NC".into()));
        g_py.set_value("ga.ostc.qualifying_income", Value::Money(d(20_000)));
        g_py.set_value("ga.ostc.tax_paid", Value::Money(d(1_000)));

        assert_eq!(g_py.get_value("ga.sch3.l13").as_money(), Some(d(7_500)));
        assert_eq!(g_py.get_value("ga.sch3.l14").as_money(), Some(d(42_500)));
        assert_eq!(g_py.get_value("ga.f500.l16").as_money(), Some(d(2_121)));
        assert_eq!(g_py.get_value("ga.f500.l18").as_money(), Some(d(848)));

        // Nonresident claiming OSTC emits Severity::Error and returns $0.
        g_py.set_value("ga.residency", Value::Enum("nonresident".into()));
        assert_eq!(g_py.get_value("ga.f500.l18").as_money(), Some(Money::ZERO));
        assert!(g_py.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error && diag.ids.iter().any(|id| id == "ga.f500.l18")
        }));
    }

    #[test]
    fn ind_cr_215_child_tax_credit_age_cutoff_proration_and_cap() {
        let mut g = setup_ga_graph();
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g.set_value("us.dependents.total", Value::Integer(2));
        // Age 6 boundary: 2020-12-31 ineligible, 2021-01-01 eligible (under age 6 on 2026-12-31)
        g.set_value("us.person.0.dob", Value::Date(Date::new(2020, 12, 31)));
        g.set_value("us.person.1.dob", Value::Date(Date::new(2021, 1, 1)));
        assert_eq!(
            g.get_value("ga.ind_cr_215.qualifying_children")
                .as_integer(),
            Some(1)
        );
        assert_eq!(g.get_value("ga.ind_cr_215.credit").as_money(), Some(d(250)));
        assert_eq!(g.get_value("ga.f500.l20").as_money(), Some(d(250)));
        assert_eq!(
            g.get_value("ga.f500.l23").as_money(),
            Some(g.get_value("ga.f500.l16").as_money().unwrap() - d(250))
        );

        // Nonresident 50% GA Ratio prorates $250 -> $125
        g.set_value("ga.residency", Value::Enum("nonresident".into()));
        g.set_value("ga.sch3.ga_agi", Value::Money(d(50_000)));
        assert_eq!(g.get_value("ga.ind_cr_215.credit").as_money(), Some(d(125)));

        // Tax-liability cap: $0 remaining tax -> $0 credit
        g.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11a", Value::Money(d(35_000)));
        assert_eq!(g.get_value("ga.f500.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ga.ind_cr_215.credit").as_money(),
            Some(Money::ZERO)
        );

        // Non-dependent young household member alongside an older dependent -> 0 qualifying children, $0 credit
        let mut g_nondep = setup_ga_graph();
        g_nondep.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_nondep.set_value("ga.residency", Value::Enum("full_year_resident".into()));
        g_nondep.set_value("us.f1040.l11a", Value::Money(d(100_000)));
        g_nondep.set_value("us.dependents.total", Value::Integer(1));
        g_nondep.set_value("us.person.0.dob", Value::Date(Date::new(2015, 1, 1)));
        g_nondep.set_value("us.person.1.dob", Value::Date(Date::new(2023, 6, 1)));
        g_nondep.set_value("us.person.1.is_dependent", Value::Bool(false));
        assert_eq!(
            g_nondep
                .get_value("ga.ind_cr_215.qualifying_children")
                .as_integer(),
            Some(0)
        );
        assert_eq!(
            g_nondep.get_value("ga.ind_cr_215.credit").as_money(),
            Some(Money::ZERO)
        );

        // Same check with child_for_care_or_hoh_only = true
        g_nondep.set_value("us.person.1.is_dependent", Value::Absent);
        g_nondep.set_value("us.person.1.child_for_care_or_hoh_only", Value::Bool(true));
        assert_eq!(
            g_nondep
                .get_value("ga.ind_cr_215.qualifying_children")
                .as_integer(),
            Some(0)
        );
        assert_eq!(
            g_nondep.get_value("ga.ind_cr_215.credit").as_money(),
            Some(Money::ZERO)
        );
    }
}
