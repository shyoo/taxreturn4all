//! West Virginia TY2025 personal income tax module (`wv` — Form IT-140, Schedule M & Schedule FTC-1).
//!
//! Implements Tier 1 full-year resident core for West Virginia Form IT-140
//! (`StateTaxRegime::Progressive`: 2.22% / 2.96% / 3.33% / 4.44% / 4.82% brackets) per
//! `research/specs/2025/wv/resident.md` and `params/wv.toml`.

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

/// Verbatim West Virginia TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/wv.toml");

const C_IT140: &str = "wv-tax.i_it140.2025 pp.1-2, 15, 19, 21, 24-29";
const C_SCH_M: &str = "wv-tax.sch_m.2025; wv-tax.i_it140.2025 pp.26-29";
const C_TAX: &str =
    "wv-tax.tax_rate_schedules.2025 p.35; wv-tax.i_it140.2025 pp.24-25, 35; W. Va. Code § 11-21-4h";
const C_EXEMPTIONS: &str = "wv-tax.i_it140.2025 pp.1, 24; W. Va. Code § 11-21-16";
const C_SS: &str =
    "wv-tax.sch_m.2025 Line 34; wv-tax.i_it140.2025 pp.15, 26; W. Va. Code § 11-21-12";
const C_SENIOR: &str =
    "wv-tax.sch_m.2025 Lines 47-48; wv-tax.i_it140.2025 pp.21, 27-28; W. Va. Code § 11-21-12";
const C_FTC1: &str = "wv-tax.ftc1.2025; wv-tax.i_it140.2025 p.12; W. Va. Code § 11-21-22";
const C_PAYMENTS: &str = "wv-tax.i_it140.2025 pp.2, 23, 25";
const C_SCOPE: &str = "wv-tax.i_it140.2025 pp.5, 17-18, 25, 33-34, 43; wv-tax.sch_a.2025; wv-tax.sch_e.2025; wv-tax.heptc1.2025";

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

    fn wv_code(self) -> &'static str {
        match self {
            Self::Single => "1",
            Self::Hoh => "2",
            Self::Mfj => "3",
            Self::Mfs => "4",
            Self::Qss => "5",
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
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub per_exemption: Money,
    pub zero_exemption_amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecurityParams {
    pub source: String,
    pub note: String,
    pub fagi_threshold_single: Money,
    pub fagi_threshold_mfj: Money,
    pub fagi_threshold_mfs: Money,
    pub fagi_threshold_hoh: Money,
    pub fagi_threshold_qss: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub below_threshold_subtraction_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub above_threshold_subtraction_rate: Rate,
}

impl SocialSecurityParams {
    fn threshold(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.fagi_threshold_single,
            FilingStatus::Mfj => self.fagi_threshold_mfj,
            FilingStatus::Mfs => self.fagi_threshold_mfs,
            FilingStatus::Hoh => self.fagi_threshold_hoh,
            FilingStatus::Qss => self.fagi_threshold_qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementAndSeniorParams {
    pub source: String,
    pub note: String,
    pub other_retirement_cap_per_spouse: Money,
    pub senior_or_disability_cap_per_spouse: Money,
    pub senior_born_on_or_before: String,
    pub surviving_spouse_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowIncomeEarnedIncomeParams {
    pub source: String,
    pub note: String,
    pub single_fagi_cap: Money,
    pub mfj_fagi_cap: Money,
    pub mfs_fagi_cap: Money,
    pub hoh_fagi_cap: Money,
    pub qss_fagi_cap: Money,
    pub single_max_exclusion: Money,
    pub mfj_max_exclusion: Money,
    pub mfs_max_exclusion: Money,
    pub hoh_max_exclusion: Money,
    pub qss_max_exclusion: Money,
}

impl LowIncomeEarnedIncomeParams {
    fn caps(&self, status: FilingStatus) -> (Money, Money) {
        match status {
            FilingStatus::Single => (self.single_fagi_cap, self.single_max_exclusion),
            FilingStatus::Mfj => (self.mfj_fagi_cap, self.mfj_max_exclusion),
            FilingStatus::Mfs => (self.mfs_fagi_cap, self.mfs_max_exclusion),
            FilingStatus::Hoh => (self.hoh_fagi_cap, self.hoh_max_exclusion),
            FilingStatus::Qss => (self.qss_fagi_cap, self.qss_max_exclusion),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyTaxCreditParams {
    pub source: String,
    pub note: String,
    pub table1_base_1: Money,
    pub table1_base_step: Money,
    pub table1_band_width: Money,
    pub table2_base_1: Money,
    pub table2_base_step: Money,
    pub table2_band_width: Money,
    pub max_family_size: i64,
}

/// Verified TY2025 West Virginia tax parameters from `params/wv.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: ByStatusBrackets,
    pub exemptions: ExemptionsParams,
    pub social_security: SocialSecurityParams,
    pub retirement_and_senior: RetirementAndSeniorParams,
    pub low_income_earned_income_exclusion: LowIncomeEarnedIncomeParams,
    pub family_tax_credit: FamilyTaxCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/wv.toml"))
    }
}

/// West Virginia TY2025 [`StateModule`] (Form IT-140, Schedule M & Schedule FTC-1 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct WestVirginia2025;

impl StateModule for WestVirginia2025 {
    fn state_code(&self) -> &str {
        "wv"
    }

    fn display_name(&self) -> &str {
        "West Virginia"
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
        Some("wv.f_it140")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "wv.f_it140",
                "Form IT-140 — West Virginia Personal Income Tax Return",
            ),
            StateFormMeta::new(
                "wv.sch_m",
                "Schedule M — Modifications to Adjusted Gross Income",
            ),
            StateFormMeta::new("wv.ftc1", "Schedule FTC-1 — Family Tax Credit"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("wv.summary.total_tax".to_string()),
            refund_or_owed_line: Some("wv.summary.refund_or_owed".to_string()),
            agi_line: Some("wv.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f_it140" | "wv.f_it140" => Some(true),
            "sch_m" | "wv.sch_m" => {
                Some(m("wv.f_it140.l2") > Money::ZERO || m("wv.f_it140.l3") > Money::ZERO)
            }
            "ftc1" | "wv.ftc1" => Some(m("wv.ftc1.l8") > Money::ZERO),
            _ => None,
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_wv_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "wv", "West Virginia", C_IT140, false);

        for (fact, kind, label, help, cite) in [
            (
                "wv.sctc_claimed",
                QuestionKind::Bool,
                "Claiming Senior Citizen Tax Credit (Schedule SCTC-A)",
                "Refundable property tax credit for West Virginia seniors on Schedule SCTC-A (Form IT-140 Line 18).",
                C_SCOPE,
            ),
            (
                "wv.heptc_claimed",
                QuestionKind::Bool,
                "Claiming Homestead Excess Property Tax Credit (Schedule HEPTC-1)",
                "Refundable property tax credit on Schedule HEPTC-1 (Form IT-140 Line 19).",
                C_SCOPE,
            ),
            (
                "wv.use_tax_applicable",
                QuestionKind::Bool,
                "Reporting West Virginia purchaser's use tax (Schedule UT)",
                "West Virginia use tax due on untaxed out-of-state purchases (Form IT-140 Line 13).",
                C_SCOPE,
            ),
            (
                "wv.other_recap_credits_claimed",
                QuestionKind::Bool,
                "Claiming other RECAP or property-tax credits",
                "Credits on Form IT-140 Tax Credit Recap Schedule Lines 3–20 or Lines 17/20/21.",
                C_SCOPE,
            ),
            (
                "wv.sch_m.non_wv_muni_interest",
                QuestionKind::Money,
                "Out-of-state municipal bond interest (Schedule M Line 52)",
                "Tax-exempt interest/dividends on obligations of states or political subdivisions other than West Virginia.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.us_gov_dividends",
                QuestionKind::Money,
                "Qualifying U.S. government RIC dividends / WV bond interest",
                "U.S. government obligation mutual-fund dividends or WV bond interest not in 1099-INT Box 3 or 1099-OID Box 8.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.fed_law_enf_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer federal law enforcement / firefighter retirement",
                "Taxable federal law enforcement or firefighter retirement benefits included in FAGI (Schedule M Line 30).",
                C_SCH_M,
            ),
            (
                "wv.sch_m.fed_law_enf_retirement.spouse",
                QuestionKind::Money,
                "Spouse federal law enforcement / firefighter retirement",
                "Spouse taxable federal law enforcement or firefighter retirement benefits included in FAGI (Schedule M Line 30).",
                C_SCH_M,
            ),
            (
                "wv.sch_m.wv_police_fire_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer WV police / deputy sheriff / firemen's retirement",
                "Taxable WV municipal police, deputy sheriffs', or firemen's retirement (excluding PERS) on Schedule M Line 31.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.wv_police_fire_retirement.spouse",
                QuestionKind::Money,
                "Spouse WV police / deputy sheriff / firemen's retirement",
                "Spouse taxable WV police, deputy sheriffs', or firemen's retirement (excluding PERS) on Schedule M Line 31.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.military_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer military retirement income (Schedule M Line 32)",
                "Taxable military retirement income included in federal AGI.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.military_retirement.spouse",
                QuestionKind::Money,
                "Spouse military retirement income (Schedule M Line 32)",
                "Spouse taxable military retirement income included in federal AGI.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.wv_trs_pers_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer WV Teachers' (TRS) or Public Employees' (PERS) retirement",
                "Taxable WV TRS or PERS retirement income eligible for up to $2,000 combined Line 33 cap.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.wv_trs_pers_retirement.spouse",
                QuestionKind::Money,
                "Spouse WV Teachers' (TRS) or Public Employees' (PERS) retirement",
                "Spouse taxable WV TRS or PERS retirement income eligible for up to $2,000 combined Line 33 cap.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.fed_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer Federal Retirement Systems income (4 U.S.C. § 111)",
                "Taxable federal civil service retirement income not claimed on Line 30 (Schedule M Line 33b).",
                C_SCH_M,
            ),
            (
                "wv.sch_m.fed_retirement.spouse",
                QuestionKind::Money,
                "Spouse Federal Retirement Systems income (4 U.S.C. § 111)",
                "Spouse taxable federal civil service retirement income not claimed on Line 30 (Schedule M Line 33b).",
                C_SCH_M,
            ),
            (
                "wv.sch_m.railroad_retirement.taxpayer",
                QuestionKind::Money,
                "Taxpayer U.S. Railroad Retirement Board income (Schedule M Line 40)",
                "Taxable Railroad Retirement Board benefits included in federal AGI.",
                C_SCH_M,
            ),
            (
                "wv.sch_m.railroad_retirement.spouse",
                QuestionKind::Money,
                "Spouse U.S. Railroad Retirement Board income (Schedule M Line 40)",
                "Spouse taxable Railroad Retirement Board benefits included in federal AGI.",
                C_SCH_M,
            ),
            (
                "wv.taxpayer.is_disabled",
                QuestionKind::Bool,
                "Taxpayer is permanently and totally disabled (Schedule H)",
                "Physician-certified permanent and total disability for Schedule M Line 47b.",
                C_SENIOR,
            ),
            (
                "wv.spouse.is_disabled",
                QuestionKind::Bool,
                "Spouse is permanently and totally disabled (Schedule H)",
                "Physician-certified permanent and total disability for spouse on Schedule M Line 47b.",
                C_SENIOR,
            ),
            (
                "wv.dependents.count",
                QuestionKind::Count,
                "Number of West Virginia qualifying dependents (Box c)",
                "Optional override for Form IT-140 Box (c) dependent exemptions ($2,000 each); defaults to federal dependents.",
                C_EXEMPTIONS,
            ),
            (
                "wv.surviving_spouse_exemption",
                QuestionKind::Bool,
                "Eligible for WV surviving spouse exemption (Box d / Line 48)",
                "Surviving spouse within 2 years following death of spouse (if not filing MFJ).",
                C_SENIOR,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "wv", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the West Virginia TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(WestVirginia2025)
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

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
        return 0;
    }
    if !ctx.get("wv.dependents.count").is_absent() {
        ctx.get_integer("wv.dependents.count").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

/// Computes `(box_a, box_b, box_c, box_d)` exemption counts on Form IT-140.
fn exemption_boxes(ctx: &EvalContext) -> (i64, i64, i64, i64) {
    let status = FilingStatus::from_ctx(ctx);
    let tp_dep = ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent");
    let sp_dep = ctx.get_bool("us.spouse.can_be_claimed_as_dependent");
    let box_a = i64::from(!tp_dep);
    let box_b = i64::from(status == FilingStatus::Mfj && !sp_dep);
    let box_c = dependent_count(ctx);
    let box_d =
        i64::from(status != FilingStatus::Mfj && ctx.get_bool("wv.surviving_spouse_exemption"));
    (box_a, box_b, box_c, box_d)
}

fn is_senior(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid parameter cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob <= cutoff)
}

fn mul_money_i64(amount: Money, count: i64) -> Money {
    if count <= 0 || amount.is_zero() {
        return Money::ZERO;
    }
    Money::from_cents(amount.cents().saturating_mul(count))
}

fn split_by_owner(ctx: &EvalContext, pattern: &str, suffix: &str) -> (Money, Money) {
    let mut tp = Money::ZERO;
    let mut sp = Money::ZERO;
    for (id, val) in ctx.query(pattern) {
        let amt = val.as_money().unwrap_or(Money::ZERO);
        if amt.is_zero() {
            continue;
        }
        let Some(prefix) = id.strip_suffix(suffix) else {
            tp += amt;
            continue;
        };
        let owner_id = format!("{prefix}.owner");
        match ctx.get_str(&owner_id) {
            Some("spouse") => sp += amt,
            Some("joint") => {
                let half = Money::from_cents(amt.cents() / 2);
                tp += half;
                sp += amt - half;
            }
            _ => tp += amt,
        }
    }
    (tp, sp)
}

/// Computes `(tp_line33, sp_line33)` for Schedule M Line 33 ($2,000 cap per spouse).
fn line33_per_spouse(ctx: &EvalContext, cap: Money) -> (Money, Money) {
    let tp_raw = (ctx
        .get_money("wv.sch_m.wv_trs_pers_retirement.taxpayer")
        .non_negative()
        + ctx
            .get_money("wv.sch_m.fed_retirement.taxpayer")
            .non_negative())
    .min(cap)
    .round_dollars();
    let sp_raw = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
        (ctx.get_money("wv.sch_m.wv_trs_pers_retirement.spouse")
            .non_negative()
            + ctx
                .get_money("wv.sch_m.fed_retirement.spouse")
                .non_negative())
        .min(cap)
        .round_dollars()
    } else {
        Money::ZERO
    };
    (tp_raw, sp_raw)
}

/// Prorates Schedule M Line 34 Social Security subtraction between taxpayer and spouse by SSA-1099 Box 5 ownership.
fn split_ss_by_owner(ctx: &EvalContext, total: Money) -> (Money, Money) {
    if total.is_zero() || FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
        return (total, Money::ZERO);
    }
    let (ssa_tp, ssa_sp) = split_by_owner(ctx, "us.ssa-1099.*.box5", ".box5");
    let ssa_sum = ssa_tp + ssa_sp;
    if ssa_sum <= Money::ZERO {
        return (total, Money::ZERO);
    }
    let Some(ratio) = ssa_tp.ratio(ssa_sum) else {
        return (total, Money::ZERO);
    };
    let tp_share = total.mul_rate_dollars(ratio);
    let sp_share = (total - tp_share).non_negative();
    (tp_share, sp_share)
}

/// Computes `(tp_doc_income, sp_doc_income)` from owned federal documents for Schedule M Line 47 MFJ attribution.
fn attributed_spouse_income_mfj(ctx: &EvalContext, fagi_net_38_40: Money) -> (Money, Money) {
    let (w2_tp, w2_sp) = split_by_owner(ctx, "us.w2.*.box1", ".box1");
    let (int1_tp, int1_sp) = split_by_owner(ctx, "us.1099-int.*.box1", ".box1");
    let (int3_tp, int3_sp) = split_by_owner(ctx, "us.1099-int.*.box3", ".box3");
    let (div_tp, div_sp) = split_by_owner(ctx, "us.1099-div.*.box1a", ".box1a");
    let (oid1_tp, oid1_sp) = split_by_owner(ctx, "us.1099-oid.*.box1", ".box1");
    let (oid8_tp, oid8_sp) = split_by_owner(ctx, "us.1099-oid.*.box8", ".box8");
    let (nec_tp, nec_sp) = split_by_owner(ctx, "us.1099-nec.*.box1", ".box1");
    let (w2g_tp, w2g_sp) = split_by_owner(ctx, "us.w2g.*.box1", ".box1");

    let mut pen_tp = Money::ZERO;
    let mut pen_sp = Money::ZERO;
    for (id, val) in ctx.query("us.1099-r.*.box1") {
        let Some(prefix) = id.strip_suffix(".box1") else {
            continue;
        };
        let box2a_id = format!("{prefix}.box2a");
        let amt = if !ctx.get(&box2a_id).is_absent() {
            ctx.get_money(&box2a_id)
        } else {
            val.as_money().unwrap_or(Money::ZERO)
        };
        match ctx.get_str(&format!("{prefix}.owner")) {
            Some("spouse") => pen_sp += amt,
            _ => pen_tp += amt,
        }
    }

    let (ss_tp, ss_sp) = split_ss_by_owner(ctx, ctx.get_money("us.f1040.l6b").non_negative());

    let tp_docs =
        w2_tp + int1_tp + int3_tp + div_tp + oid1_tp + oid8_tp + nec_tp + w2g_tp + pen_tp + ss_tp;
    let sp_docs =
        w2_sp + int1_sp + int3_sp + div_sp + oid1_sp + oid8_sp + nec_sp + w2g_sp + pen_sp + ss_sp;

    let remainder = (fagi_net_38_40 - (tp_docs + sp_docs)).non_negative();
    (tp_docs + remainder, sp_docs)
}

/// Computes Schedule FTC-1 Family Tax Credit percentage (`0%..=100%`).
fn ftc_percentage(
    status: FilingStatus,
    family_size: i64,
    mfagi: Money,
    ftc: &FamilyTaxCreditParams,
) -> Rate {
    if family_size <= 0 {
        return Rate::ZERO;
    }
    let sz = family_size.min(ftc.max_family_size);
    let (base, band) = if status == FilingStatus::Mfs {
        (
            ftc.table2_base_1 + mul_money_i64(ftc.table2_base_step, sz - 1),
            ftc.table2_band_width,
        )
    } else {
        (
            ftc.table1_base_1 + mul_money_i64(ftc.table1_base_step, sz - 1),
            ftc.table1_band_width,
        )
    };

    if mfagi <= base {
        return Rate::percent("100").expect("valid rate");
    }
    let excess_cents = (mfagi - base).cents();
    let band_cents = band.cents();
    if band_cents <= 0 {
        return Rate::ZERO;
    }
    let step = (excess_cents + band_cents - 1) / band_cents;
    if step >= 10 {
        Rate::ZERO
    } else {
        let pct = 100 - step * 10;
        Rate::new(i128::from(pct), 100)
    }
}

fn register_wv_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    node(
        g,
        "wv.f_it140.filing_status",
        "West Virginia Form IT-140 filing status",
        "1 Single, 2 Head of Household, 3 Married Filing Jointly, 4 Married Filing Separately, 5 Widow(er) with dependent child",
        C_IT140,
        &["us.filing_status"],
        |ctx| Value::Enum(FilingStatus::from_ctx(ctx).wv_code().to_string()),
    )?;

    money_node(
        g,
        "wv.f_it140.l1",
        "Federal Adjusted Gross Income",
        "us.f1040.l11b if present, else us.f1040.l11a",
        C_IT140,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| fed_agi(ctx).round_dollars(),
    )?;

    money_node(
        g,
        "wv.sch_m.l29",
        "Interest or dividends on U.S. or West Virginia obligations",
        "sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + wv.sch_m.us_gov_dividends",
        C_SCH_M,
        &[
            "us.1099-int.*.box3",
            "us.1099-oid.*.box8",
            "wv.sch_m.us_gov_dividends",
        ],
        |ctx| {
            (ctx.sum_money("us.1099-int.*.box3").non_negative()
                + ctx.sum_money("us.1099-oid.*.box8").non_negative()
                + ctx.get_money("wv.sch_m.us_gov_dividends").non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l30",
        "Federal law enforcement / firefighter retirement",
        "wv.sch_m.fed_law_enf_retirement.taxpayer + spouse (if MFJ)",
        C_SCH_M,
        &[
            "us.filing_status",
            "wv.sch_m.fed_law_enf_retirement.taxpayer",
            "wv.sch_m.fed_law_enf_retirement.spouse",
        ],
        |ctx| {
            let tp = ctx
                .get_money("wv.sch_m.fed_law_enf_retirement.taxpayer")
                .non_negative();
            let sp = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("wv.sch_m.fed_law_enf_retirement.spouse")
                    .non_negative()
            } else {
                Money::ZERO
            };
            (tp + sp).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l31",
        "WV state/local police, deputy sheriffs', or firemen's retirement",
        "wv.sch_m.wv_police_fire_retirement.taxpayer + spouse (if MFJ)",
        C_SCH_M,
        &[
            "us.filing_status",
            "wv.sch_m.wv_police_fire_retirement.taxpayer",
            "wv.sch_m.wv_police_fire_retirement.spouse",
        ],
        |ctx| {
            let tp = ctx
                .get_money("wv.sch_m.wv_police_fire_retirement.taxpayer")
                .non_negative();
            let sp = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("wv.sch_m.wv_police_fire_retirement.spouse")
                    .non_negative()
            } else {
                Money::ZERO
            };
            (tp + sp).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l32",
        "Military retirement modification",
        "wv.sch_m.military_retirement.taxpayer + spouse (if MFJ)",
        C_SCH_M,
        &[
            "us.filing_status",
            "wv.sch_m.military_retirement.taxpayer",
            "wv.sch_m.military_retirement.spouse",
        ],
        |ctx| {
            let tp = ctx
                .get_money("wv.sch_m.military_retirement.taxpayer")
                .non_negative();
            let sp = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("wv.sch_m.military_retirement.spouse")
                    .non_negative()
            } else {
                Money::ZERO
            };
            (tp + sp).round_dollars()
        },
    )?;

    let l33_cap = p.retirement_and_senior.other_retirement_cap_per_spouse;
    money_node(
        g,
        "wv.sch_m.l33",
        "Other retirement (WV TRS/PERS & Federal Retirement)",
        "Per spouse: min($2,000, wv_trs_pers_retirement + fed_retirement); sum Col A + Col B",
        C_SCH_M,
        &[
            "us.filing_status",
            "wv.sch_m.wv_trs_pers_retirement.taxpayer",
            "wv.sch_m.fed_retirement.taxpayer",
            "wv.sch_m.wv_trs_pers_retirement.spouse",
            "wv.sch_m.fed_retirement.spouse",
        ],
        move |ctx| {
            let (tp, sp) = line33_per_spouse(ctx, l33_cap);
            tp + sp
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l34",
        "Social Security benefits subtraction",
        "100% of us.f1040.l6b if FAGI <= $50,000 ($100,000 MFJ); else 65%",
        C_SS,
        &["us.filing_status", "wv.f_it140.l1", "us.f1040.l6b"],
        move |ctx| {
            let ss_taxable = ctx.get_money("us.f1040.l6b").non_negative();
            if ss_taxable.is_zero() {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let fagi = ctx.get_money("wv.f_it140.l1");
            let rate = if fagi <= p.social_security.threshold(status) {
                p.social_security.below_threshold_subtraction_rate
            } else {
                p.social_security.above_threshold_subtraction_rate
            };
            ss_taxable.mul_rate_dollars(rate)
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l38",
        "Refunds of state and local income taxes",
        "us.sch1.l1",
        C_SCH_M,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "wv.sch_m.l40",
        "Railroad Retirement Board income",
        "wv.sch_m.railroad_retirement.taxpayer + spouse (if MFJ)",
        C_SCH_M,
        &[
            "us.filing_status",
            "wv.sch_m.railroad_retirement.taxpayer",
            "wv.sch_m.railroad_retirement.spouse",
        ],
        |ctx| {
            let tp = ctx
                .get_money("wv.sch_m.railroad_retirement.taxpayer")
                .non_negative();
            let sp = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("wv.sch_m.railroad_retirement.spouse")
                    .non_negative()
            } else {
                Money::ZERO
            };
            (tp + sp).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l47",
        "Senior citizen or disability deduction",
        "Per spouse age 65+ (born <= 1960-12-31) or disabled: max(0, min($8,000, spouse_income) - sum(spouse_lines_29_to_34))",
        C_SENIOR,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "wv.taxpayer.is_disabled",
            "wv.spouse.is_disabled",
            "wv.f_it140.l1",
            "wv.sch_m.l29",
            "wv.sch_m.l30",
            "wv.sch_m.l31",
            "wv.sch_m.l32",
            "wv.sch_m.l33",
            "wv.sch_m.l34",
            "wv.sch_m.l38",
            "wv.sch_m.l40",
            "wv.sch_m.l52",
            "wv.sch_m.us_gov_dividends",
            "wv.sch_m.fed_law_enf_retirement.taxpayer",
            "wv.sch_m.fed_law_enf_retirement.spouse",
            "wv.sch_m.wv_police_fire_retirement.taxpayer",
            "wv.sch_m.wv_police_fire_retirement.spouse",
            "wv.sch_m.military_retirement.taxpayer",
            "wv.sch_m.military_retirement.spouse",
            "wv.sch_m.wv_trs_pers_retirement.taxpayer",
            "wv.sch_m.wv_trs_pers_retirement.spouse",
            "wv.sch_m.fed_retirement.taxpayer",
            "wv.sch_m.fed_retirement.spouse",
            "us.f1040.l6b",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.1099-int.*.box1",
            "us.1099-int.*.box3",
            "us.1099-int.*.owner",
            "us.1099-div.*.box1a",
            "us.1099-div.*.owner",
            "us.1099-oid.*.box1",
            "us.1099-oid.*.box8",
            "us.1099-oid.*.owner",
            "us.1099-nec.*.box1",
            "us.1099-nec.*.owner",
            "us.w2g.*.box1",
            "us.w2g.*.owner",
            "us.1099-r.*.box1",
            "us.1099-r.*.box2a",
            "us.1099-r.*.owner",
            "us.ssa-1099.*.box5",
            "us.ssa-1099.*.owner",
        ],
        move |ctx| {
            let rs = &p.retirement_and_senior;
            let status = FilingStatus::from_ctx(ctx);
            let tp_eligible = is_senior(ctx, "us.taxpayer.dob", &rs.senior_born_on_or_before)
                || ctx.get_bool("wv.taxpayer.is_disabled");
            let sp_eligible = status == FilingStatus::Mfj
                && (is_senior(ctx, "us.spouse.dob", &rs.senior_born_on_or_before)
                    || ctx.get_bool("wv.spouse.is_disabled"));

            if !tp_eligible && !sp_eligible {
                return Money::ZERO;
            }

            let net_fagi = (ctx.get_money("wv.f_it140.l1") + ctx.get_money("wv.sch_m.l52")
                - ctx.get_money("wv.sch_m.l38")
                - ctx.get_money("wv.sch_m.l40"))
            .non_negative();

            if status != FilingStatus::Mfj {
                let offset = ctx.get_money("wv.sch_m.l29")
                    + ctx.get_money("wv.sch_m.l30")
                    + ctx.get_money("wv.sch_m.l31")
                    + ctx.get_money("wv.sch_m.l32")
                    + ctx.get_money("wv.sch_m.l33")
                    + ctx.get_money("wv.sch_m.l34");
                return (net_fagi.min(rs.senior_or_disability_cap_per_spouse) - offset)
                    .non_negative()
                    .round_dollars();
            }

            let (tp_inc, sp_inc) = attributed_spouse_income_mfj(ctx, net_fagi);

            let (int3_tp, int3_sp) = split_by_owner(ctx, "us.1099-int.*.box3", ".box3");
            let (oid8_tp, oid8_sp) = split_by_owner(ctx, "us.1099-oid.*.box8", ".box8");
            let us_div = ctx.get_money("wv.sch_m.us_gov_dividends").non_negative();
            let us_div_tp = Money::from_cents(us_div.cents() / 2);
            let us_div_sp = us_div - us_div_tp;

            let l29_tp = (int3_tp + oid8_tp + us_div_tp).round_dollars();
            let l29_sp = (int3_sp + oid8_sp + us_div_sp).round_dollars();

            let l30_tp = ctx
                .get_money("wv.sch_m.fed_law_enf_retirement.taxpayer")
                .non_negative();
            let l30_sp = ctx
                .get_money("wv.sch_m.fed_law_enf_retirement.spouse")
                .non_negative();
            let l31_tp = ctx
                .get_money("wv.sch_m.wv_police_fire_retirement.taxpayer")
                .non_negative();
            let l31_sp = ctx
                .get_money("wv.sch_m.wv_police_fire_retirement.spouse")
                .non_negative();
            let l32_tp = ctx
                .get_money("wv.sch_m.military_retirement.taxpayer")
                .non_negative();
            let l32_sp = ctx
                .get_money("wv.sch_m.military_retirement.spouse")
                .non_negative();
            let (l33_tp, l33_sp) = line33_per_spouse(ctx, rs.other_retirement_cap_per_spouse);
            let (l34_tp, l34_sp) = split_ss_by_owner(ctx, ctx.get_money("wv.sch_m.l34"));

            let tp_ded = if tp_eligible {
                let tp_off = l29_tp + l30_tp + l31_tp + l32_tp + l33_tp + l34_tp;
                (tp_inc.min(rs.senior_or_disability_cap_per_spouse) - tp_off)
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            };

            let sp_ded = if sp_eligible {
                let sp_off = l29_sp + l30_sp + l31_sp + l32_sp + l33_sp + l34_sp;
                (sp_inc.min(rs.senior_or_disability_cap_per_spouse) - sp_off)
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            };

            tp_ded + sp_ded
        },
    )?;

    let surv_cap = p.retirement_and_senior.surviving_spouse_cap;
    money_node(
        g,
        "wv.sch_m.l48",
        "Surviving spouse deduction",
        "If wv.surviving_spouse_exemption == true: max(0, $8,000 - sum(lines_29_to_34_and_47)); else $0",
        C_SENIOR,
        &[
            "us.filing_status",
            "wv.surviving_spouse_exemption",
            "wv.sch_m.l29",
            "wv.sch_m.l30",
            "wv.sch_m.l31",
            "wv.sch_m.l32",
            "wv.sch_m.l33",
            "wv.sch_m.l34",
            "wv.sch_m.l47",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                || !ctx.get_bool("wv.surviving_spouse_exemption")
            {
                return Money::ZERO;
            }
            let offset = ctx.get_money("wv.sch_m.l29")
                + ctx.get_money("wv.sch_m.l30")
                + ctx.get_money("wv.sch_m.l31")
                + ctx.get_money("wv.sch_m.l32")
                + ctx.get_money("wv.sch_m.l33")
                + ctx.get_money("wv.sch_m.l34")
                + ctx.get_money("wv.sch_m.l47");
            (surv_cap - offset).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l50",
        "Total Subtractions",
        "l29 + l30 + l31 + l32 + l33 + l34 + l38 + l40 + l47 + l48",
        C_SCH_M,
        &[
            "wv.sch_m.l29",
            "wv.sch_m.l30",
            "wv.sch_m.l31",
            "wv.sch_m.l32",
            "wv.sch_m.l33",
            "wv.sch_m.l34",
            "wv.sch_m.l38",
            "wv.sch_m.l40",
            "wv.sch_m.l47",
            "wv.sch_m.l48",
        ],
        |ctx| {
            ctx.get_money("wv.sch_m.l29")
                + ctx.get_money("wv.sch_m.l30")
                + ctx.get_money("wv.sch_m.l31")
                + ctx.get_money("wv.sch_m.l32")
                + ctx.get_money("wv.sch_m.l33")
                + ctx.get_money("wv.sch_m.l34")
                + ctx.get_money("wv.sch_m.l38")
                + ctx.get_money("wv.sch_m.l40")
                + ctx.get_money("wv.sch_m.l47")
                + ctx.get_money("wv.sch_m.l48")
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l52",
        "Non-WV state and local bond interest",
        "wv.sch_m.non_wv_muni_interest (default $0)",
        C_SCH_M,
        &["wv.sch_m.non_wv_muni_interest"],
        |ctx| {
            ctx.get_money("wv.sch_m.non_wv_muni_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_m.l59",
        "Total Additions",
        "wv.sch_m.l52",
        C_SCH_M,
        &["wv.sch_m.l52"],
        |ctx| ctx.get_money("wv.sch_m.l52"),
    )?;

    money_node(
        g,
        "wv.f_it140.l2",
        "Additions to income",
        "wv.sch_m.l59",
        C_IT140,
        &["wv.sch_m.l59"],
        |ctx| ctx.get_money("wv.sch_m.l59"),
    )?;

    money_node(
        g,
        "wv.f_it140.l3",
        "Subtractions from income",
        "wv.sch_m.l50",
        C_IT140,
        &["wv.sch_m.l50"],
        |ctx| ctx.get_money("wv.sch_m.l50"),
    )?;

    money_node(
        g,
        "wv.f_it140.l4",
        "West Virginia Adjusted Gross Income",
        "wv.f_it140.l1 + wv.f_it140.l2 - wv.f_it140.l3",
        C_IT140,
        &["wv.f_it140.l1", "wv.f_it140.l2", "wv.f_it140.l3"],
        |ctx| {
            ctx.get_money("wv.f_it140.l1") + ctx.get_money("wv.f_it140.l2")
                - ctx.get_money("wv.f_it140.l3")
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l5",
        "Low-Income Earned Income Exclusion",
        "If FAGI <= $10,000 ($5,000 MFS): max(0, min(FAGI, earned_income, cap)); else $0",
        C_IT140,
        &[
            "us.filing_status",
            "wv.f_it140.l1",
            "us.f1040.l1z",
            "us.schc.l31",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let fagi = ctx.get_money("wv.f_it140.l1");
            let (fagi_cap, max_excl) = p.low_income_earned_income_exclusion.caps(status);
            if fagi <= Money::ZERO || fagi > fagi_cap {
                return Money::ZERO;
            }
            let earned = (ctx.get_money("us.f1040.l1z").non_negative()
                + ctx.get_money("us.schc.l31").non_negative())
            .round_dollars();
            fagi.min(earned).min(max_excl).non_negative()
        },
    )?;

    node(
        g,
        "wv.f_it140.exemption_count",
        "Total Exemptions (Box e)",
        "box_a (1 if not dependent) + box_b (1 if MFJ and spouse not dependent) + box_c (dependents) + box_d (surviving spouse)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.dependents.count",
            "wv.dependents.count",
            "wv.surviving_spouse_exemption",
        ],
        |ctx| {
            let (a, b, c, d) = exemption_boxes(ctx);
            Value::Integer(a + b + c + d)
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l6",
        "Exemptions deduction",
        "$500 if exemption_count == 0; else exemption_count * $2,000",
        C_EXEMPTIONS,
        &["wv.f_it140.exemption_count"],
        move |ctx| {
            let count = ctx.get_integer("wv.f_it140.exemption_count").max(0);
            if count == 0 {
                p.exemptions.zero_exemption_amount
            } else {
                mul_money_i64(p.exemptions.per_exemption, count)
            }
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l7",
        "West Virginia Taxable Income",
        "max(0, wv.f_it140.l4 - wv.f_it140.l5 - wv.f_it140.l6)",
        C_IT140,
        &["wv.f_it140.l4", "wv.f_it140.l5", "wv.f_it140.l6"],
        |ctx| {
            (ctx.get_money("wv.f_it140.l4")
                - ctx.get_money("wv.f_it140.l5")
                - ctx.get_money("wv.f_it140.l6"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l8",
        "West Virginia Income Tax",
        "eval_brackets(wv.f_it140.l7, rate_schedule(FS)).round_dollars()",
        C_TAX,
        &["us.filing_status", "wv.f_it140.l7"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let ti = ctx.get_money("wv.f_it140.l7");
            eval_brackets(ti, p.tax_brackets.get(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.ftc1.l4",
        "Modified FAGI for Family Tax Credit",
        "wv.f_it140.l1 + wv.f_it140.l2 + max(0, sum(us.1099-int.*.box8) - wv.sch_m.l52)",
        C_FTC1,
        &[
            "wv.f_it140.l1",
            "wv.f_it140.l2",
            "wv.sch_m.l52",
            "us.1099-int.*.box8",
        ],
        |ctx| {
            let tax_exempt_int = ctx.sum_money("us.1099-int.*.box8").non_negative();
            let extra_exempt = (tax_exempt_int - ctx.get_money("wv.sch_m.l52")).non_negative();
            (ctx.get_money("wv.f_it140.l1") + ctx.get_money("wv.f_it140.l2") + extra_exempt)
                .round_dollars()
        },
    )?;

    node(
        g,
        "wv.ftc1.l5",
        "Family Size (boxes a + b + c)",
        "box_a + box_b + box_c",
        C_FTC1,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.dependents.count",
            "wv.dependents.count",
            "wv.surviving_spouse_exemption",
        ],
        |ctx| {
            let (a, b, c, _) = exemption_boxes(ctx);
            Value::Integer(a + b + c)
        },
    )?;

    money_node(
        g,
        "wv.ftc1.l8",
        "Family Tax Credit",
        "0 if l5 == 0 or us.f6251.l11 > 0; else round_dollars(wv.f_it140.l8 * table_pct(FS, min(8, l5), l4))",
        C_FTC1,
        &[
            "us.filing_status",
            "wv.ftc1.l4",
            "wv.ftc1.l5",
            "wv.f_it140.l8",
            "us.f6251.l11",
        ],
        move |ctx| {
            let family_size = ctx.get_integer("wv.ftc1.l5").max(0);
            if family_size == 0 || ctx.get_money("us.f6251.l11") > Money::ZERO {
                return Money::ZERO;
            }
            let tax = ctx.get_money("wv.f_it140.l8");
            if tax <= Money::ZERO {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let mfagi = ctx.get_money("wv.ftc1.l4");
            let pct = ftc_percentage(status, family_size, mfagi, &p.family_tax_credit);
            tax.mul_rate_dollars(pct)
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l9",
        "Credits from Tax Credit Recap Schedule",
        "wv.ftc1.l8",
        C_IT140,
        &["wv.ftc1.l8"],
        |ctx| ctx.get_money("wv.ftc1.l8"),
    )?;

    money_node(
        g,
        "wv.f_it140.l10",
        "Total Income Tax Due",
        "max(0, wv.f_it140.l8 - wv.f_it140.l9)",
        C_IT140,
        &["wv.f_it140.l8", "wv.f_it140.l9"],
        |ctx| (ctx.get_money("wv.f_it140.l8") - ctx.get_money("wv.f_it140.l9")).non_negative(),
    )?;

    money_node(
        g,
        "wv.f_it140.l14",
        "Total Amount Due",
        "wv.f_it140.l10",
        C_PAYMENTS,
        &["wv.f_it140.l10"],
        |ctx| ctx.get_money("wv.f_it140.l10"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);

    money_node(
        g,
        "wv.f_it140.l15",
        "West Virginia Income Tax Withheld",
        "sum_state_w2_withholding(\"WV\") + sum_state_1099_withholding(\"WV\")",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "WV") + sum_state_1099_withholding(ctx, "WV"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l16",
        "Estimated Tax Payments",
        "wv.estimated_payments",
        C_PAYMENTS,
        &["wv.estimated_payments"],
        |ctx| {
            ctx.get_money("wv.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l23",
        "Payments and Refundable Credits",
        "wv.f_it140.l15 + wv.f_it140.l16",
        C_PAYMENTS,
        &["wv.f_it140.l15", "wv.f_it140.l16"],
        |ctx| ctx.get_money("wv.f_it140.l15") + ctx.get_money("wv.f_it140.l16"),
    )?;

    money_node(
        g,
        "wv.f_it140.l24",
        "Balance Due",
        "max(0, wv.f_it140.l14 - wv.f_it140.l23)",
        C_PAYMENTS,
        &["wv.f_it140.l14", "wv.f_it140.l23"],
        |ctx| (ctx.get_money("wv.f_it140.l14") - ctx.get_money("wv.f_it140.l23")).non_negative(),
    )?;

    money_node(
        g,
        "wv.f_it140.l25",
        "Total Overpayment",
        "max(0, wv.f_it140.l23 - wv.f_it140.l14)",
        C_PAYMENTS,
        &["wv.f_it140.l23", "wv.f_it140.l14"],
        |ctx| (ctx.get_money("wv.f_it140.l23") - ctx.get_money("wv.f_it140.l14")).non_negative(),
    )?;

    money_node(
        g,
        "wv.f_it140.l28",
        "Refund due to you",
        "wv.f_it140.l25",
        C_PAYMENTS,
        &["wv.f_it140.l25"],
        |ctx| ctx.get_money("wv.f_it140.l25"),
    )?;

    money_node(
        g,
        "wv.summary.agi",
        "West Virginia Adjusted Gross Income (summary)",
        "wv.f_it140.l4",
        C_IT140,
        &["wv.f_it140.l4"],
        |ctx| ctx.get_money("wv.f_it140.l4"),
    )?;

    money_node(
        g,
        "wv.summary.total_tax",
        "West Virginia net tax (summary)",
        "wv.f_it140.l10",
        C_IT140,
        &["wv.f_it140.l10"],
        |ctx| ctx.get_money("wv.f_it140.l10"),
    )?;

    money_node(
        g,
        "wv.summary.refund_or_owed",
        "West Virginia refund (+) or owed (-)",
        "wv.f_it140.l23 - wv.f_it140.l14",
        C_PAYMENTS,
        &["wv.f_it140.l23", "wv.f_it140.l14"],
        |ctx| ctx.get_money("wv.f_it140.l23") - ctx.get_money("wv.f_it140.l14"),
    )?;

    node(
        g,
        "wv.scope",
        "West Virginia Tier 1 scope boundary check",
        "Emits Unsupported for Schedule A (nonresident/part-year), Schedule E, SCTC-A, HEPTC-1, Schedule UT, other RECAP credits, unclassified tax-exempt interest, or wv.unsupported.*",
        C_SCOPE,
        &[
            "wv.residency",
            "wv.other_state_credit_claimed",
            "wv.sctc_claimed",
            "wv.heptc_claimed",
            "wv.use_tax_applicable",
            "wv.other_recap_credits_claimed",
            "wv.sch_m.non_wv_muni_interest",
            "us.1099-int.*.box8",
            "wv.unsupported.*",
        ],
        |ctx| {
            let res = ctx.get_str("wv.residency");
            if let Some(other) = res
                && !other.is_empty()
                && other != "full_year_resident"
            {
                ctx.emit_unsupported(
                    format!("West Virginia residency {other:?} requires Schedule A and is outside Tier 1 full-year resident scope"),
                    vec!["wv.schedule_a".into()],
                    Some("wv-tax.sch_a.2025; wv-tax.i_it140.2025 pp.17-18, 25".into()),
                );
            }

            if ctx.get_bool("wv.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "West Virginia Credit for Income Tax Paid to Another State (Schedule E) is outside Tier 1 scope",
                    vec!["wv.schedule_e".into()],
                    Some("wv-tax.sch_e.2025; wv-tax.i_it140.2025 pp.5, 33".into()),
                );
            }

            if ctx.get_bool("wv.sctc_claimed") {
                ctx.emit_unsupported(
                    "West Virginia Senior Citizen Tax Credit (Schedule SCTC-A) is outside Tier 1 scope",
                    vec!["wv.sctc".into()],
                    Some("wv-tax.i_it140.2025 pp.25, 34".into()),
                );
            }

            if ctx.get_bool("wv.heptc_claimed") {
                ctx.emit_unsupported(
                    "West Virginia Homestead Excess Property Tax Credit (Schedule HEPTC-1) is outside Tier 1 scope",
                    vec!["wv.heptc1".into()],
                    Some("wv-tax.heptc1.2025; wv-tax.i_it140.2025 p.25".into()),
                );
            }

            if ctx.get_bool("wv.use_tax_applicable") {
                ctx.emit_unsupported(
                    "West Virginia Purchaser's Use Tax (Schedule UT) is outside Tier 1 scope",
                    vec!["wv.schedule_ut".into()],
                    Some("wv-tax.i_it140.2025 pp.25, 43".into()),
                );
            }

            if ctx.get_bool("wv.other_recap_credits_claimed") {
                ctx.emit_unsupported(
                    "Other West Virginia RECAP or property-tax credits are outside Tier 1 scope",
                    vec!["wv.recap_credits".into()],
                    Some("wv-tax.i_it140.2025 pp.5, 25".into()),
                );
            }

            if ctx.sum_money("us.1099-int.*.box8") > Money::ZERO
                && ctx.get("wv.sch_m.non_wv_muni_interest").is_absent()
            {
                ctx.emit_unsupported(
                    "1099-INT Box 8 tax-exempt interest requires wv.sch_m.non_wv_muni_interest classification",
                    vec!["wv.non_wv_muni_interest".into()],
                    Some(C_SCH_M.into()),
                );
            }

            for (key, _) in ctx.query("wv.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported West Virginia Tier 1 scope"),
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
        m.register_rules(&mut graph).expect("wv register_rules");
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
        assert_eq!(p.regime.regime, "progressive");
        assert!(p.regime.filing_required);
        assert_eq!(p.exemptions.per_exemption, Money::from_dollars(2_000));
        assert_eq!(p.exemptions.zero_exemption_amount, Money::from_dollars(500));
        assert_eq!(
            p.social_security.above_threshold_subtraction_rate,
            Rate::percent("65").unwrap()
        );
        let bad = PARAMS_TOML.replace("per_exemption", "bad_field");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_rate_schedules_worked_examples() {
        let p = Params::load();
        assert_eq!(
            eval_brackets(
                Money::from_dollars(117_635),
                p.tax_brackets.get(FilingStatus::Single)
            )
            .round_dollars(),
            Money::from_dollars(4_832)
        );
        assert_eq!(
            eval_brackets(
                Money::from_dollars(118_460),
                p.tax_brackets.get(FilingStatus::Mfs)
            )
            .round_dollars(),
            Money::from_dollars(5_291)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_ftc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-mfj-dependents-ftc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-senior-ss-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_low_income_dependent() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-low-income-dependent.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_schedule_a_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-part-year-schedule-a-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["wv.schedule_a".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_schedule_e_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wv/wv-schedule-e-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["wv.schedule_e".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn metadata_ftc_and_scope_boundaries() {
        let m = module();
        assert_eq!(m.state_code(), "wv");
        assert_eq!(m.tax_regime(), StateTaxRegime::Progressive);
        assert_eq!(m.primary_form(), Some("wv.f_it140"));
        assert_eq!(m.forms().len(), 3);

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.1099-int.0.box8", Value::Money(Money::from_dollars(500)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.contains(&"wv.non_wv_muni_interest".to_string())
        }));

        g.set_value(
            "wv.sch_m.non_wv_muni_interest",
            Value::Money(Money::from_dollars(200)),
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
        assert_eq!(
            g.get_value("wv.sch_m.l52").as_money(),
            Some(Money::from_dollars(200))
        );

        g.set_value("wv.sctc_claimed", Value::Bool(true));
        g.set_value("wv.heptc_claimed", Value::Bool(true));
        g.set_value("wv.use_tax_applicable", Value::Bool(true));
        g.set_value("wv.other_recap_credits_claimed", Value::Bool(true));
        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected in ["wv.sctc", "wv.heptc1", "wv.schedule_ut", "wv.recap_credits"] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} in {ids:?}"
            );
        }
    }
}
