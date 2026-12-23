//! Puerto Rico TY2026 individual income tax module (`pr` — Form 482.0, Schedules A, C, FF, IE & P).
//!
//! Implements Tier 1 full-year resident core and Tier 2 Form 482.0 PY/NR + Schedule C Individual
//! (`StateTaxRegime::Territory`: Act 1-2011 unindexed regular brackets `0% / 7% / 14% / 25% / 33%`,
//! Schedule P gradual adjustment, `92% / 95%` normal tax factor, Form 482.0 Heading Q.A–C PY/NR
//! U.S. citizen vs. Nonresident Alien `29%` Oval 3, Schedule A Part II 4-dec proration, Schedule IE
//! Part II Line 20, and Schedule C Individual OSTC) per `research/specs/2026/pr/resident.md`,
//! `research/specs/2026/pr/phase2.md`, `research/sources/pr-2026.toml`, and
//! `research/sources/pr-2025.toml`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_brackets, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Embedded Puerto Rico TY2026 parameter definition, verbatim TOML.
pub const PARAMS_TOML: &str = r#"# Puerto Rico parameters for tax year 2026 (returns filed in 2027).
#
# Every group carries `source`: citations into documents registered in
# research/sources/pr-2026.toml and research/sources/pr-2025.toml.
# Amounts are dollar strings (parsed into Money); rates are percent strings ("33" = 33%).
# Filing-status keys: single | mfj | mfs | hoh | qss.

[regime]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.convocatoria_portal.2026; pr-hacienda.f482_en.2025 p. 1; pr-hacienda.i482_en.2025 pp. 4, 13-14; PR IRC §§ 1010.01(a)(30), 1021.01"
regime = "territory"
filing_required = true

[tax_brackets]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.i482_en.2025 p. 19 (Part 3 Line 14 Tax Computation Table); pr-hacienda.i482_es.2025 p. 20; PR IRC § 1021.01(a)"
note = "Act 1-2011 unindexed normal tax table applies uniformly to all individual filing statuses (Married, Individual Taxpayer, MFS; HOH and QSS map to Individual Taxpayer under Form 482.0 Heading H). Bases at bracket boundaries: $0, $1,120, $3,430, $8,430. Before gradual adjustment (Schedule P) and 92%/95% normal tax factor (Part 3 Line 17)."
single = [
    { over = "0", rate = "0" },
    { over = "9000", rate = "7" },
    { over = "25000", rate = "14" },
    { over = "41500", rate = "25" },
    { over = "61500", rate = "33" },
]
mfj = [
    { over = "0", rate = "0" },
    { over = "9000", rate = "7" },
    { over = "25000", rate = "14" },
    { over = "41500", rate = "25" },
    { over = "61500", rate = "33" },
]
mfs = [
    { over = "0", rate = "0" },
    { over = "9000", rate = "7" },
    { over = "25000", rate = "14" },
    { over = "41500", rate = "25" },
    { over = "61500", rate = "33" },
]
hoh = [
    { over = "0", rate = "0" },
    { over = "9000", rate = "7" },
    { over = "25000", rate = "14" },
    { over = "41500", rate = "25" },
    { over = "61500", rate = "33" },
]
qss = [
    { over = "0", rate = "0" },
    { over = "9000", rate = "7" },
    { over = "25000", rate = "14" },
    { over = "41500", rate = "25" },
    { over = "61500", rate = "33" },
]

[gradual_adjustment]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Schedule P Individual (p. 52); pr-hacienda.i482_en.2025 pp. 20, 84 (Line 15 / Schedule P); PR IRC § 1021.01(b)"
note = "When Net Taxable Income exceeds $500,000, add min(5% * (NTI - $500,000), $8,895 + 33% * (personal + dependent + veteran exemptions))."
threshold = "500000"
excess_rate = "5"
base_limit = "8895"
exemption_recapture_rate = "33"

[normal_tax_reduction]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 3 Line 17; pr-hacienda.i482_en.2025 p. 20 (Line 17); pr-hacienda.i482_es.2025 p. 21; PR IRC § 1021.01(c)"
note = "Multiply Total Normal Tax (Line 16 = Line 14 + Line 15) by 92% when gross income (pr.f482.l3 + pr.sch_ie.p2.l2a) <= $100,000, or by 95% when > $100,000."
gross_income_threshold = "100000"
factor_up_to_threshold = "92"
factor_above_threshold = "95"

[exemptions]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 2 Lines 7-9; pr-hacienda.i482_en.2025 p. 18; PR IRC § 1033.18"
note = "Personal exemption granted unconditionally regardless of federal dependent status: $7,000 Married (MFJ), $3,500 Individual Taxpayer / MFS. Dependents: $2,500 each ($1,250 MFS). Veterans: $1,500 per qualifying veteran spouse ($3,000 if MFJ and both veterans)."
personal_single = "3500"
personal_mfj = "7000"
personal_mfs = "3500"
personal_hoh = "3500"
personal_qss = "3500"
dependent_full = "2500"
dependent_half = "1250"
veteran_per_person = "1500"

[exempt_income]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Schedule IE Individual (pp. 39-40), Schedule FF Individual (p. 34); pr-hacienda.i482_en.2025 pp. 60, 65; PR IRC §§ 1031.01(b)(4), 1031.02(a)(3)"
note = "Federal old-age/survivors Social Security benefits are 100% excluded (Schedule IE Part I Line 4). U.S./state/territory obligation interest is 100% exempt (Schedule IE Part II Line 2A). PR financial institution deposit interest is exempt up to $100 ($200 MFJ; $100 MFS); foreign/U.S. bank 1099-INT interest in Column G has no $100 exclusion."
pr_bank_interest_exclusion_single = "100"
pr_bank_interest_exclusion_mfj = "200"
pr_bank_interest_exclusion_mfs = "100"

[alternate_basic_tax]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Schedule O Individual (p. 51); pr-hacienda.i482_en.2025 pp. 20, 82-83; pr-hacienda.i482_es.2025 pp. 91-92; PR IRC § 1021.02"
note = "Out-of-scope Tier 1 boundary when net income subject to ABT > $25,000 (wage-only filers on Form 482 Lines 1B/1C and Oval 3 29% nonresident aliens are exempt from Schedule O)."
threshold = "25000"

[nonresident_alien]
source = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 3 Line 14 Oval 3; pr-hacienda.i482_en.2025 pp. 20, 46; PR IRC § 1091.01"
note = "Nonresident aliens (Form 482.0 Heading Question A = No) not engaged in trade or business in Puerto Rico pay fixed 29% tax (Oval 3) without Schedule P gradual adjustment or 92%/95% reduction."
fixed_rate = "29"
"#;

const RATIO_DECIMAL_PLACES: u32 = 4;
const C_F482: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.convocatoria_portal.2026; pr-hacienda.f482_en.2025 pp.1-3; pr-hacienda.i482_en.2025 pp.13-21";
const C_EXEMPTIONS: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 2 Lines 7-9; pr-hacienda.i482_en.2025 pp.4, 13, 18, 28; PR IRC § 1033.18";
const C_SCH_A: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 p.4 (Schedule A Part II); pr-hacienda.i482_en.2025 pp.13, 18, 27";
const C_SCH_C: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 pp.3, 15-16 (Schedule C Individual); pr-hacienda.i482_en.2025 pp.39-42; PR IRC § 1051.01";
const C_NRA: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 pp.1-3; pr-hacienda.i482_en.2025 pp.4, 13, 19-20, 28, 46; PR IRC § 1091.01";
const C_SCH_IE: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 pp.39-40 (Schedule IE); pr-hacienda.i482_en.2025 pp.65, 68; PR IRC §§ 1031.01(b)(4), 1031.02(a)(3)";
const C_SCH_FF: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 p.34 (Schedule FF); pr-hacienda.i482_en.2025 p.60";
const C_TAX: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 p.3 Line 14; pr-hacienda.i482_en.2025 pp.19-20, 46; pr-hacienda.i482_es.2025 p.20; PR IRC §§ 1021.01(a), 1091.01";
const C_SCH_P: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 p.52 (Schedule P); pr-hacienda.i482_en.2025 pp.20, 84; PR IRC § 1021.01(b)";
const C_FACTOR: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 3 Line 17; pr-hacienda.i482_en.2025 p.20; pr-hacienda.i482_es.2025 p.21; PR IRC § 1021.01(c)";
const C_PAYMENTS: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 Part 3 Lines 27-31; pr-hacienda.i482_en.2025 p.21";
const C_SCOPE: &str = "pr-hacienda.convocatoria_efile.2026; pr-hacienda.convocatoria_portal.2026; pr-hacienda.f482_en.2025; pr-hacienda.f482_es.2025; pr-hacienda.i482_en.2025 pp.11-14, 18-21, 60-61, 82-84; pr-hacienda.i482_es.2025 pp.91-92; pr-hacienda.sch_ct_en.2025";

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonresidentAlienParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub fixed_rate: Rate,
}

/// Verified TY2026 Puerto Rico tax parameters from [`PARAMS_TOML`].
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
    pub nonresident_alien: NonresidentAlienParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid embedded pr PARAMS_TOML"))
    }
}

/// Puerto Rico TY2026 [`StateModule`] (Form 482.0, Schedules A, C, FF, IE & P).
#[derive(Debug, Clone, Copy, Default)]
pub struct PuertoRico2026;

impl StateModule for PuertoRico2026 {
    fn state_code(&self) -> &str {
        "pr"
    }

    fn display_name(&self) -> &str {
        "Puerto Rico"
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
                "pr.sch_a",
                "Schedule A Individual — Deductions Applicable to Individual Taxpayers",
            ),
            StateFormMeta::new(
                "pr.sch_c",
                "Schedule C Individual — Credit for Taxes Paid to Foreign Countries, the United States, its States, Territories, and Possessions",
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 482.0 release.
        Some(false)
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_pr_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "pr", "Puerto Rico", C_F482, false);
        register_tier2_ostc_interview(registry, "pr", "Puerto Rico", C_SCH_C);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("pr.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_nra(g: &Graph) -> bool {
            g.get_value("pr.residency").as_str() == Some("nonresident")
                && g.get_value("pr.is_us_citizen").as_bool() == Some(false)
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("pr.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "pr.is_us_citizen",
                QuestionKind::Bool,
                "pr",
                "U.S. citizen (or Green Card / treaty individual treated as U.S. citizen) (Form 482.0 Heading Question A)",
            )
            .with_topic("state_nonresident")
            .with_help("Defaults to Yes unless answered No (nonresident alien). Required for Schedule A deductions and personal/dependent/veteran exemptions.")
            .with_condition(is_pynr)
            .with_citation(C_NRA),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.nr.engaged_in_pr_trade_or_business",
                QuestionKind::Bool,
                "pr",
                "Nonresident alien engaged in trade or business in Puerto Rico",
            )
            .with_topic("state_nonresident")
            .with_help("For nonresident aliens (Question A = No): No uses fixed 29% tax (Oval 3, no Schedule P or 92%/95% reduction); Yes uses regular tax brackets (Oval 1).")
            .with_condition(is_nra)
            .with_citation(C_NRA),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.f482.pr_wages",
                QuestionKind::Money,
                "pr",
                "Puerto Rico-taxable wages (Form 482.0 Part 1 Line 1 / Line 2M)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for PR-taxable wages (including Form 480.6C nonresident compensation or remote-worker wages); defaults to PR W-2 Box 16 wages.")
            .with_condition(is_pynr)
            .with_citation(C_F482),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.f482.pr_other_income",
                QuestionKind::Money,
                "pr",
                "Puerto Rico-taxable non-wage income (Form 482.0 Part 1 Line 2C / Line 3)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for PR-taxable non-wage income (defaults to Schedule FF Part I Line 5 for residents/part-year residents).")
            .with_condition(is_pynr)
            .with_citation(C_F482),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.f482.non_pr_income",
                QuestionKind::Money,
                "pr",
                "Non-Puerto Rico gross income earned while not a PR resident (Form 482.0 Heading Question C)",
            )
            .with_topic("state_nonresident")
            .with_help("Reported on Schedule IE Part II Line 20 Col 1 (not taxed in PR; enters Schedule A Part II proration and 92%/95% gross income test).")
            .with_condition(is_pynr)
            .with_citation(C_SCH_IE),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.f482.sch_a_part1_total",
                QuestionKind::Money,
                "pr",
                "Schedule A Individual Part I Line 11 total deductions before Part II proration",
            )
            .with_topic("state_nonresident")
            .with_help("Total Schedule A deductions prior to Schedule A Part II PY/NR proration ($0 if nonresident alien).")
            .with_condition(is_pynr)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.ostc.direct_expenses_losses",
                QuestionKind::Money,
                "pr",
                "Expenses and losses directly attributable to non-Puerto Rico income (Schedule C Part I Line 2)",
            )
            .with_topic("state_credits")
            .with_help("Directly related expenses and foreign/U.S.-source losses deducted on Schedule C Part I Lines 2(a) and 2(b).")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_C),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.ostc.other_exempt_income",
                QuestionKind::Money,
                "pr",
                "Net income taxed outside PR that is exempt in Puerto Rico (Schedule C Part III Line 1)",
            )
            .with_topic("state_credits")
            .with_help("Income taxed by the foreign/U.S. jurisdiction that is exempt from Puerto Rico tax; reduces creditable tax proportionally.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_C),
        );

        registry.register_question(
            QuestionDef::new(
                "pr.ostc.other_total_income",
                QuestionKind::Money,
                "pr",
                "Total net income taxed in the foreign or U.S. jurisdiction (Schedule C Part III Line 2)",
            )
            .with_topic("state_credits")
            .with_help("Denominator for Schedule C Part III Line 3 reduction ratio; defaults to qualifying_income + other_exempt_income when exempt income > $0.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_C),
        );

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
                "Puerto Rico Earned Income Credit claimed on Schedule CT Individual (Part 3 Line 27C; full-year resident only, CPI-indexed and unpublished for TY2026).",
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

/// Builds the Puerto Rico TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(PuertoRico2026)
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

fn rate_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Rate + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Rate(compute(ctx))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
    Unrecognized,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("pr.residency").map(str::trim) {
            None | Some("" | "full_year_resident") => Self::FullYear,
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            Some(_) => Self::Unrecognized,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn is_us_citizen(ctx: &EvalContext) -> bool {
    ctx.get("pr.is_us_citizen").as_bool().unwrap_or(true)
}

fn is_oval3_nra(ctx: &EvalContext) -> bool {
    Residency::from_ctx(ctx) == Residency::Nonresident
        && !is_us_citizen(ctx)
        && !ctx.get_bool("pr.nr.engaged_in_pr_trade_or_business")
}

fn is_ostc_blocked(ctx: &EvalContext) -> bool {
    let res = Residency::from_ctx(ctx);
    let other_state = ctx.get_str("pr.ostc.other_state").unwrap_or("").trim();
    matches!(res, Residency::Nonresident | Residency::Unrecognized)
        || other_state.eq_ignore_ascii_case("PR")
}

fn is_active_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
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
    } else if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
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

    let mut l1_deps = vec!["pr.f482.pr_wages"];
    l1_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "pr.f482.l1",
        "Wages, commissions, allowances, and tips",
        "pr.f482.pr_wages if supplied, else sum_state_w2_wages(\"PR\")",
        C_F482,
        &l1_deps,
        |ctx| {
            if !ctx.get("pr.f482.pr_wages").is_absent() {
                ctx.get_money("pr.f482.pr_wages")
                    .non_negative()
                    .round_dollars()
            } else {
                sum_state_w2_wages(ctx, "PR").non_negative().round_dollars()
            }
        },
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
        "pr.sch_ie.p2.l20",
        "Income from sources outside Puerto Rico (Schedule IE Part II Line 20 Col 1)",
        "round_dollars(max(0, pr.f482.non_pr_income)) for PY/NR U.S. citizens ($0 for FY or nonresident aliens)",
        C_SCH_IE,
        &["pr.residency", "pr.is_us_citizen", "pr.f482.non_pr_income"],
        |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() && is_us_citizen(ctx) {
                ctx.get_money("pr.f482.non_pr_income")
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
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
        "PR-taxable non-wage income / Interests (Part 1 Line 2C)",
        "pr.f482.pr_other_income if supplied, else pr.sch_ff.p1.l5 (or PR bank interest above cap for nonresidents)",
        C_F482,
        &[
            "pr.residency",
            "us.filing_status",
            "pr.pr_bank_interest",
            "pr.f482.pr_other_income",
            "pr.sch_ff.p1.l5",
        ],
        move |ctx| {
            if !ctx.get("pr.f482.pr_other_income").is_absent() {
                ctx.get_money("pr.f482.pr_other_income")
                    .non_negative()
                    .round_dollars()
            } else if Residency::from_ctx(ctx) == Residency::Nonresident {
                let status = FilingStatus::from_ctx(ctx);
                let pr_bank = ctx.get_money("pr.pr_bank_interest").non_negative();
                let cap = p.exempt_income.pr_bank_cap(status);
                (pr_bank - cap).non_negative().round_dollars()
            } else {
                ctx.get_money("pr.sch_ff.p1.l5")
            }
        },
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

    rate_node(
        g,
        "pr.sch_a.p2.l4",
        "Schedule A Part II residency income ratio",
        "1.0000 for FY; for PY/NR: 0.0000 if l5 <= 0, 1.0000 if sch_ie.p2.l20 <= 0, else round_4(l5 / (l5 + sch_ie.p2.l20))",
        C_SCH_A,
        &["pr.residency", "pr.f482.l5", "pr.sch_ie.p2.l20"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Rate::ONE;
            }
            let l5 = ctx.get_money("pr.f482.l5");
            let l20 = ctx.get_money("pr.sch_ie.p2.l20");
            if l5 <= Money::ZERO {
                Rate::ZERO
            } else if l20 <= Money::ZERO {
                Rate::ONE
            } else {
                compute_apportionment_ratio(
                    l5,
                    l5 + l20,
                    ApportionmentRatioConfig {
                        decimal_places: RATIO_DECIMAL_PLACES,
                        cap_at_one: true,
                    },
                )
            }
        },
    )?;

    money_node(
        g,
        "pr.f482.l6",
        "Total Deductions (Schedule A)",
        "$0 if !pr.is_us_citizen (Heading Q.A = No) or sch_a_part1_total == 0; else round_dollars(sch_a_part1_total * sch_a.p2.l4)",
        C_SCH_A,
        &[
            "pr.is_us_citizen",
            "pr.f482.sch_a_part1_total",
            "pr.sch_a.p2.l4",
        ],
        |ctx| {
            if !is_us_citizen(ctx) {
                return Money::ZERO;
            }
            let total = ctx
                .get_money("pr.f482.sch_a_part1_total")
                .non_negative()
                .round_dollars();
            if total.is_zero() {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("pr.sch_a.p2.l4").unwrap_or(Rate::ONE);
            prorate_by_ratio(total, ratio, true)
        },
    )?;

    // PR IRC § 1033.18(a) grants the personal exemption unconditionally to U.S. citizens
    // (Form 482.0 Heading Q.A = "Yes"), regardless of `us.taxpayer.can_be_claimed_as_dependent`;
    // nonresident aliens (Heading Q.A = "No") receive $0.
    money_node(
        g,
        "pr.f482.l7",
        "Personal Exemption",
        "$0 if !pr.is_us_citizen; else $7,000 Married (mfj) or $3,500 Individual Taxpayer/MFS",
        C_EXEMPTIONS,
        &["us.filing_status", "pr.is_us_citizen"],
        move |ctx| {
            if !is_us_citizen(ctx) {
                return Money::ZERO;
            }
            p.exemptions.personal(FilingStatus::from_ctx(ctx))
        },
    )?;

    money_node(
        g,
        "pr.f482.l8",
        "Exemption for Dependents",
        "$0 if !pr.is_us_citizen; else dependents * $2,500 ($1,250 MFS)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "pr.is_us_citizen",
            "pr.dependents.count",
            "us.dependents.total",
            "us.dependents.count",
        ],
        move |ctx| {
            if !is_us_citizen(ctx) {
                return Money::ZERO;
            }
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
        "$0 if !pr.is_us_citizen; else (taxpayer_veteran + (mfj && spouse_veteran)) * $1,500",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "pr.is_us_citizen",
            "pr.taxpayer.is_veteran",
            "pr.spouse.is_veteran",
        ],
        move |ctx| {
            if !is_us_citizen(ctx) {
                return Money::ZERO;
            }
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

    let nra_fixed_rate = p.nonresident_alien.fixed_rate;
    money_node(
        g,
        "pr.f482.l14",
        "Tax (Part 3 Line 14 — Oval 1 Regular Table or Oval 3 Fixed 29% NRA)",
        "Oval 3 fixed 29% for nonresident aliens not engaged in PR T/B; else Oval 1 regular brackets",
        C_TAX,
        &[
            "pr.residency",
            "pr.is_us_citizen",
            "pr.nr.engaged_in_pr_trade_or_business",
            "us.filing_status",
            "pr.f482.l13",
        ],
        move |ctx| {
            let nti = ctx.get_money("pr.f482.l13");
            if is_oval3_nra(ctx) {
                nti.mul_rate_dollars(nra_fixed_rate).non_negative()
            } else {
                let status = FilingStatus::from_ctx(ctx);
                eval_brackets(nti, p.tax_brackets.get(status)).round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "pr.sch_p.l7",
        "Gradual Adjustment (Schedule P)",
        "$0 if Oval 3 or NTI <= $500,000; else min(5% * (NTI - $500,000), $8,895 + 33% * (l7 + l8 + l9))",
        C_SCH_P,
        &[
            "pr.residency",
            "pr.is_us_citizen",
            "pr.nr.engaged_in_pr_trade_or_business",
            "pr.f482.l13",
            "pr.f482.l7",
            "pr.f482.l8",
            "pr.f482.l9",
        ],
        move |ctx| {
            if is_oval3_nra(ctx) {
                return Money::ZERO;
            }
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
        "pr.f482.l3 + pr.sch_ie.p2.l2a + pr.sch_ie.p2.l20",
        C_FACTOR,
        &["pr.f482.l3", "pr.sch_ie.p2.l2a", "pr.sch_ie.p2.l20"],
        |ctx| {
            ctx.get_money("pr.f482.l3")
                + ctx.get_money("pr.sch_ie.p2.l2a")
                + ctx.get_money("pr.sch_ie.p2.l20")
        },
    )?;

    money_node(
        g,
        "pr.f482.l17",
        "Regular Tax before the Credit",
        "pr.f482.l16 if Oval 3 NRA; else 92% if gross_income_for_factor <= $100,000 else 95%",
        C_FACTOR,
        &[
            "pr.residency",
            "pr.is_us_citizen",
            "pr.nr.engaged_in_pr_trade_or_business",
            "pr.f482.l16",
            "pr.f482.gross_income_for_factor",
        ],
        move |ctx| {
            let normal_tax = ctx.get_money("pr.f482.l16");
            if is_oval3_nra(ctx) {
                return normal_tax.non_negative();
            }
            let gross = ctx.get_money("pr.f482.gross_income_for_factor");
            let factor = if gross <= p.normal_tax_reduction.gross_income_threshold {
                p.normal_tax_reduction.factor_up_to_threshold
            } else {
                p.normal_tax_reduction.factor_above_threshold
            };
            normal_tax.mul_rate_dollars(factor).non_negative()
        },
    )?;

    // Schedule C Individual — Credit for Taxes Paid Outside Puerto Rico
    money_node(
        g,
        "pr.sch_c.p1.l1i",
        "Non-Puerto Rico taxable gross income (Schedule C Part I Line 1(i))",
        "round_dollars(max(0, pr.ostc.qualifying_income)) for eligible FY/PY filers, else $0",
        C_SCH_C,
        &[
            "pr.residency",
            "pr.other_state_credit_claimed",
            "pr.ostc.other_state",
            "pr.ostc.qualifying_income",
        ],
        |ctx| {
            if !ctx.get_bool("pr.other_state_credit_claimed") || is_ostc_blocked(ctx) {
                return Money::ZERO;
            }
            ctx.get_money("pr.ostc.qualifying_income")
                .non_negative()
                .round_dollars()
        },
    )?;

    rate_node(
        g,
        "pr.sch_c.p1.l2cvi",
        "Pro rata share ratio of deductions & exemptions (Schedule C Part I Line 2(c)(vi))",
        "clamp_unit(round_4(pr.sch_c.p1.l1i / pr.f482.gross_income_for_factor))",
        C_SCH_C,
        &["pr.sch_c.p1.l1i", "pr.f482.gross_income_for_factor"],
        |ctx| {
            compute_apportionment_ratio(
                ctx.get_money("pr.sch_c.p1.l1i"),
                ctx.get_money("pr.f482.gross_income_for_factor"),
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            )
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p1.l2cvii",
        "Pro rata share of deductions & exemptions (Schedule C Part I Line 2(c)(vii))",
        "round_dollars(pr.f482.l10 * pr.sch_c.p1.l2cvi)",
        C_SCH_C,
        &["pr.f482.l10", "pr.sch_c.p1.l2cvi"],
        |ctx| {
            let ratio = ctx.get_rate("pr.sch_c.p1.l2cvi").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("pr.f482.l10"), ratio, true)
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p1.l3",
        "Net income from sources outside Puerto Rico (Schedule C Part I Line 3)",
        "max(0, pr.sch_c.p1.l1i - (pr.ostc.direct_expenses_losses + pr.sch_c.p1.l2cvii))",
        C_SCH_C,
        &[
            "pr.sch_c.p1.l1i",
            "pr.ostc.direct_expenses_losses",
            "pr.sch_c.p1.l2cvii",
        ],
        |ctx| {
            let direct = ctx
                .get_money("pr.ostc.direct_expenses_losses")
                .non_negative()
                .round_dollars();
            (ctx.get_money("pr.sch_c.p1.l1i") - (direct + ctx.get_money("pr.sch_c.p1.l2cvii")))
                .non_negative()
                .round_dollars()
        },
    )?;

    rate_node(
        g,
        "pr.sch_c.p3.l3",
        "Schedule C Part III exempt-income tax reduction ratio",
        "clamp_unit(round_4(other_exempt_income / other_total_income)) (0.0000 if exempt <= 0)",
        C_SCH_C,
        &[
            "pr.residency",
            "pr.other_state_credit_claimed",
            "pr.ostc.other_state",
            "pr.ostc.other_exempt_income",
            "pr.ostc.other_total_income",
            "pr.ostc.qualifying_income",
        ],
        |ctx| {
            let exempt = ctx
                .get_money("pr.ostc.other_exempt_income")
                .non_negative()
                .round_dollars();
            let explicit_total = ctx
                .get_money("pr.ostc.other_total_income")
                .non_negative()
                .round_dollars();
            if !ctx.get_bool("pr.other_state_credit_claimed")
                || is_ostc_blocked(ctx)
                || exempt <= Money::ZERO
            {
                return Rate::ZERO;
            }
            let total = if !ctx.get("pr.ostc.other_total_income").is_absent() {
                explicit_total
            } else {
                ctx.get_money("pr.ostc.qualifying_income")
                    .non_negative()
                    .round_dollars()
                    + exempt
            };
            compute_apportionment_ratio(
                exempt,
                total,
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            )
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p3.l4",
        "Reduction of foreign/U.S. tax attributable to exempt income (Schedule C Part III Line 4)",
        "round_dollars(pr.ostc.tax_paid * pr.sch_c.p3.l3)",
        C_SCH_C,
        &[
            "pr.residency",
            "pr.other_state_credit_claimed",
            "pr.ostc.other_state",
            "pr.ostc.tax_paid",
            "pr.sch_c.p3.l3",
        ],
        |ctx| {
            if !ctx.get_bool("pr.other_state_credit_claimed") || is_ostc_blocked(ctx) {
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("pr.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            let ratio = ctx.get_rate("pr.sch_c.p3.l3").unwrap_or(Rate::ZERO);
            prorate_by_ratio(tax_paid, ratio, true)
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p3.l5",
        "Available foreign/U.S. tax paid or accrued (Schedule C Part III Line 5)",
        "max(0, pr.ostc.tax_paid - pr.sch_c.p3.l4)",
        C_SCH_C,
        &[
            "pr.residency",
            "pr.other_state_credit_claimed",
            "pr.ostc.other_state",
            "pr.ostc.tax_paid",
            "pr.sch_c.p3.l4",
        ],
        |ctx| {
            if !ctx.get_bool("pr.other_state_credit_claimed") || is_ostc_blocked(ctx) {
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("pr.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            (tax_paid - ctx.get_money("pr.sch_c.p3.l4"))
                .non_negative()
                .round_dollars()
        },
    )?;

    rate_node(
        g,
        "pr.sch_c.p4.l3",
        "Schedule C limitation ratio (Part IV Line 3 / Line 6(a))",
        "clamp_unit(round_4(pr.sch_c.p1.l3 / pr.f482.l13))",
        C_SCH_C,
        &["pr.sch_c.p1.l3", "pr.f482.l13"],
        |ctx| {
            compute_apportionment_ratio(
                ctx.get_money("pr.sch_c.p1.l3"),
                ctx.get_money("pr.f482.l13"),
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: true,
                },
            )
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p4.l5a",
        "Schedule C Puerto Rico tax limitation (Part IV Line 5(a))",
        "round_dollars(pr.f482.l17 * pr.sch_c.p4.l3)",
        C_SCH_C,
        &["pr.f482.l17", "pr.sch_c.p4.l3"],
        |ctx| {
            let ratio = ctx.get_rate("pr.sch_c.p4.l3").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("pr.f482.l17"), ratio, true)
        },
    )?;

    money_node(
        g,
        "pr.sch_c.p4.l6c",
        "Allowable Credit for Taxes Paid Outside Puerto Rico (Schedule C Part IV Line 6(c))",
        "min(pr.sch_c.p4.l5a, pr.sch_c.p3.l5, pr.f482.l17) for eligible FY/PY filers ($0 with Error if nonresident)",
        C_SCH_C,
        &[
            "pr.residency",
            "pr.other_state_credit_claimed",
            "pr.ostc.other_state",
            "pr.sch_c.p4.l5a",
            "pr.sch_c.p3.l5",
            "pr.f482.l17",
        ],
        |ctx| {
            if !ctx.get_bool("pr.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let res = Residency::from_ctx(ctx);
            if res == Residency::Nonresident {
                ctx.emit_error(
                    "Puerto Rico Schedule C Individual credit for taxes paid outside PR is not available to nonresidents (taxed only on PR-source income)",
                    vec![
                        "pr.other_state_credit_claimed".into(),
                        "pr.residency".into(),
                    ],
                    Some(C_SCH_C.into()),
                );
                return Money::ZERO;
            }
            let other_state = ctx.get_str("pr.ostc.other_state").unwrap_or("").trim();
            if other_state.eq_ignore_ascii_case("PR") {
                ctx.emit_error(
                    "Puerto Rico Schedule C Individual applies only to income taxes paid to jurisdictions outside Puerto Rico",
                    vec![
                        "pr.ostc.other_state".into(),
                        "pr.other_state_credit_claimed".into(),
                    ],
                    Some(C_SCH_C.into()),
                );
                return Money::ZERO;
            }
            if res == Residency::Unrecognized {
                return Money::ZERO;
            }
            ctx.get_money("pr.sch_c.p4.l5a")
                .min(ctx.get_money("pr.sch_c.p3.l5"))
                .min(ctx.get_money("pr.f482.l17"))
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "pr.f482.l18",
        "Credit for Taxes Paid to Foreign Countries, the United States, its States, Territories, and Possessions",
        "pr.sch_c.p4.l6c",
        C_SCH_C,
        &["pr.sch_c.p4.l6c"],
        |ctx| ctx.get_money("pr.sch_c.p4.l6c"),
    )?;

    money_node(
        g,
        "pr.f482.l19",
        "Net Regular Tax",
        "max(0, pr.f482.l17 - pr.f482.l18)",
        C_F482,
        &["pr.f482.l17", "pr.f482.l18"],
        |ctx| {
            (ctx.get_money("pr.f482.l17") - ctx.get_money("pr.f482.l18"))
                .non_negative()
                .round_dollars()
        },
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
        "Puerto Rico Tier 2 scope boundary check",
        "Validates residency and preserves Unsupported gates (IRC § 933 dual return, Schedule O ABT, Schedule X, Schedule CO, Act 60, Schedule A line-item, Schedule CT FY-only/CPI, Schedule A2, pr.unsupported.*)",
        C_SCOPE,
        &[
            "pr.residency",
            "pr.is_us_citizen",
            "pr.nr.engaged_in_pr_trade_or_business",
            "pr.irc933_dual_return",
            "pr.alternate_basic_tax_applicable",
            "pr.optional_tax_elected",
            "pr.schedule_co_elected",
            "pr.act60_decree",
            "pr.schedule_a_claimed",
            "pr.schedule_ct_claimed",
            "pr.preferential_rates_claimed",
            "pr.f482.l2c",
            "pr.f482.l13",
            "pr.pr_bank_interest",
            "pr.f482.pr_wages",
            "pr.f482.pr_other_income",
            "pr.f482.non_pr_income",
            "pr.f482.sch_a_part1_total",
            "pr.ostc.qualifying_income",
            "pr.ostc.direct_expenses_losses",
            "pr.ostc.tax_paid",
            "pr.ostc.other_exempt_income",
            "pr.ostc.other_total_income",
            "pr.estimated_payments",
            "us.1099-int.*.box1",
            "us.1099-div.*.box1a",
            "us.1099-oid.*.box1",
            "us.1099-r.*.box1",
            "us.schc.l31",
            "us.f1040.l7a",
            "pr.unsupported.*",
        ],
        move |ctx| {
            let res = Residency::from_ctx(ctx);
            if res == Residency::Unrecognized {
                let raw = ctx.get_str("pr.residency").unwrap_or("");
                ctx.emit_unsupported(
                    format!(
                        "Unrecognized Puerto Rico residency status {raw:?} (expected full_year_resident, part_year_resident, or nonresident)"
                    ),
                    vec!["pr.residency".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.irc933_dual_return") {
                ctx.emit_unsupported(
                    "Bona fide PR resident with federal Form 1040-SS / IRC § 933 dual-return sourcing is outside Tier 1/Tier 2 scope",
                    vec!["pr.irc933_dual_return".into()],
                    Some("pr-hacienda.convocatoria_efile.2026; pr-hacienda.i482_en.2025 pp.11-12; IRC § 933".into()),
                );
            }

            let has_non_wage_income = if res == Residency::Nonresident {
                ctx.get_money("pr.f482.l2c") > Money::ZERO
                    || ctx.get_money("pr.pr_bank_interest") > Money::ZERO
            } else {
                ctx.get_money("pr.f482.l2c") > Money::ZERO
                    || ctx.get_money("pr.pr_bank_interest") > Money::ZERO
                    || ctx.sum_money("us.1099-int.*.box1") > Money::ZERO
                    || ctx.sum_money("us.1099-div.*.box1a") > Money::ZERO
                    || ctx.sum_money("us.1099-oid.*.box1") > Money::ZERO
                    || ctx.sum_money("us.1099-r.*.box1") > Money::ZERO
                    || ctx.get_money("us.schc.l31") != Money::ZERO
                    || ctx.get_money("us.f1040.l7a") != Money::ZERO
            };
            let net_abt_income = ctx.get_money("pr.f482.l13");

            if ctx.get_bool("pr.alternate_basic_tax_applicable")
                || (!is_oval3_nra(ctx) && has_non_wage_income && net_abt_income > abt_threshold)
            {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule O Alternate Basic Tax (net ABT income > $25,000 for non-wage filers) is outside scope",
                    vec!["pr.alternate_basic_tax".into()],
                    Some("pr-hacienda.convocatoria_efile.2026; pr-hacienda.f482_en.2025 p.51 (Schedule O); pr-hacienda.i482_en.2025 pp.20, 82-83".into()),
                );
            }

            if ctx.get_bool("pr.optional_tax_elected") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule X Optional Tax (PR IRC § 1021.06) is outside scope",
                    vec!["pr.optional_tax".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_co_elected") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule CO Optional Joint Computation is outside scope",
                    vec!["pr.schedule_co".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.act60_decree") {
                ctx.emit_unsupported(
                    "Puerto Rico Act 60-2019 / Act 14-2017 / Schedule F1 exemption decree is outside scope",
                    vec!["pr.act60".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_a_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule A Individual itemized deductions are outside scope",
                    vec!["pr.schedule_a".into()],
                    Some(C_SCOPE.into()),
                );
            }

            if ctx.get_bool("pr.schedule_ct_claimed") {
                if res.is_py_or_nr() {
                    ctx.emit_error(
                        "Puerto Rico Schedule CT Earned Income Credit (Crédito por Trabajo) requires full-year Puerto Rico residency and cannot be claimed by part-year residents or nonresidents",
                        vec!["pr.schedule_ct_claimed".into(), "pr.residency".into()],
                        Some("pr-hacienda.convocatoria_efile.2026; pr-hacienda.sch_ct_en.2025 p.1".into()),
                    );
                } else {
                    ctx.emit_unsupported(
                        "Puerto Rico Schedule CT Earned Income Credit (Crédito por Trabajo) is outside scope (CPI-indexed and unpublished for TY2026)",
                        vec!["pr.schedule_ct".into()],
                        Some("pr-hacienda.convocatoria_efile.2026; pr-hacienda.sch_ct_en.2025".into()),
                    );
                }
            }

            if ctx.get_bool("pr.preferential_rates_claimed") {
                ctx.emit_unsupported(
                    "Puerto Rico Schedule A2 preferential tax rates are outside scope",
                    vec!["pr.schedule_a2".into()],
                    Some(C_SCOPE.into()),
                );
            }

            for money_id in [
                "pr.f482.pr_wages",
                "pr.f482.pr_other_income",
                "pr.f482.non_pr_income",
                "pr.f482.sch_a_part1_total",
                "pr.ostc.qualifying_income",
                "pr.ostc.direct_expenses_losses",
                "pr.ostc.tax_paid",
                "pr.ostc.other_exempt_income",
                "pr.ostc.other_total_income",
                "pr.pr_bank_interest",
                "pr.estimated_payments",
            ] {
                if ctx.get_money(money_id).is_negative() {
                    ctx.emit_error(
                        format!("{money_id} cannot be negative"),
                        vec![money_id.into()],
                        Some(C_F482.into()),
                    );
                }
            }

            for (key, val) in ctx.query("pr.unsupported.*") {
                if is_active_unsupported(val) {
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Puerto Rico scope"),
                        vec![key.to_string()],
                        Some(C_SCOPE.into()),
                    );
                }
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

    fn new_fed_pr_graph() -> (Graph, InterviewRegistry) {
        crate::cached_fed_state_graph("pr", module().as_ref())
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = new_fed_pr_graph();
        scenario.populate_graph(&mut graph);

        let mut diags: Vec<Diagnostic> = graph
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity != Severity::Info)
            .collect();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id == e || id.starts_with(&format!("{e}.")))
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
        assert_eq!(p.exemptions.personal_single, Money::from_dollars(3_500));
        assert_eq!(p.exemptions.personal_mfj, Money::from_dollars(7_000));
        assert_eq!(p.exemptions.personal_mfs, Money::from_dollars(3_500));
        assert_eq!(p.exemptions.personal_hoh, Money::from_dollars(3_500));
        assert_eq!(p.exemptions.personal_qss, Money::from_dollars(3_500));
        assert_eq!(p.exemptions.dependent_full, Money::from_dollars(2_500));
        assert_eq!(p.exemptions.dependent_half, Money::from_dollars(1_250));
        assert_eq!(p.exemptions.veteran_per_person, Money::from_dollars(1_500));
        assert_eq!(p.gradual_adjustment.threshold, Money::from_dollars(500_000));
        assert_eq!(
            p.gradual_adjustment.excess_rate,
            Rate::percent("5").unwrap()
        );
        assert_eq!(p.gradual_adjustment.base_limit, Money::from_dollars(8_895));
        assert_eq!(
            p.gradual_adjustment.exemption_recapture_rate,
            Rate::percent("33").unwrap()
        );
        assert_eq!(
            p.normal_tax_reduction.gross_income_threshold,
            Money::from_dollars(100_000)
        );
        assert_eq!(
            p.normal_tax_reduction.factor_up_to_threshold,
            Rate::percent("92").unwrap()
        );
        assert_eq!(
            p.normal_tax_reduction.factor_above_threshold,
            Rate::percent("95").unwrap()
        );
        assert_eq!(
            p.exempt_income.pr_bank_interest_exclusion_single,
            Money::from_dollars(100)
        );
        assert_eq!(
            p.exempt_income.pr_bank_interest_exclusion_mfj,
            Money::from_dollars(200)
        );
        assert_eq!(p.alternate_basic_tax.threshold, Money::from_dollars(25_000));

        let bad = PARAMS_TOML.replace("veteran_per_person", "bad_field");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn worked_examples_and_bracket_bases() {
        let p = Params::load();
        // Statutory Act 1-2011 bracket bases: $0 @ $9,000, $1,120 @ $25,000, $3,430 @ $41,500, $8,430 @ $61,500
        for (nti, expected) in [
            (9_000, 0),
            (25_000, 1_120),
            (41_500, 3_430),
            (61_500, 8_430),
        ] {
            assert_eq!(
                eval_brackets(
                    Money::from_dollars(nti),
                    p.tax_brackets.get(FilingStatus::Single)
                )
                .round_dollars(),
                Money::from_dollars(expected),
                "bracket base mismatch at NTI {nti}"
            );
        }

        // Worked Example 1: Single Wage Earner ($45,000 PR wages, $3,000 PR wh)
        let mut g1 = Graph::new();
        module().register_rules(&mut g1).unwrap();
        g1.recompute_all();
        g1.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g1.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(45_000)));
        g1.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(3_000)));
        assert_eq!(
            g1.get_value("pr.f482.filing_status"),
            &Value::Enum("2".into())
        );
        assert_eq!(
            g1.get_value("pr.f482.l5").as_money(),
            Some(Money::from_dollars(45_000))
        );
        assert_eq!(
            g1.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );
        assert_eq!(
            g1.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(41_500))
        );
        assert_eq!(
            g1.get_value("pr.f482.l14").as_money(),
            Some(Money::from_dollars(3_430))
        );
        assert_eq!(
            g1.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(3_156))
        );
        assert_eq!(
            g1.get_value("pr.f482.l26").as_money(),
            Some(Money::from_dollars(3_156))
        );
        assert_eq!(
            g1.get_value("pr.f482.l28").as_money(),
            Some(Money::from_dollars(156))
        );
        assert_eq!(g1.get_value("pr.f482.l29").as_money(), Some(Money::ZERO));

        // Worked Example 2: MFJ + 2 Dependents ($90,000 PR wages, $10,000 PR wh)
        let mut g2 = Graph::new();
        module().register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.dependents.total", Value::Integer(2));
        g2.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g2.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(90_000)));
        g2.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(10_000)));
        assert_eq!(
            g2.get_value("pr.f482.filing_status"),
            &Value::Enum("1".into())
        );
        assert_eq!(
            g2.get_value("pr.f482.l5").as_money(),
            Some(Money::from_dollars(90_000))
        );
        assert_eq!(
            g2.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(7_000))
        );
        assert_eq!(
            g2.get_value("pr.f482.l8").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            g2.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(78_000))
        );
        assert_eq!(
            g2.get_value("pr.f482.l14").as_money(),
            Some(Money::from_dollars(13_875))
        );
        assert_eq!(
            g2.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(12_765))
        );
        assert_eq!(
            g2.get_value("pr.f482.l26").as_money(),
            Some(Money::from_dollars(12_765))
        );
        assert_eq!(
            g2.get_value("pr.f482.l28").as_money(),
            Some(Money::from_dollars(2_765))
        );

        // Worked Example 3: High-Income Gradual Adjustment (Schedule P)
        let mut g3 = Graph::new();
        module().register_rules(&mut g3).unwrap();
        g3.recompute_all();
        g3.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g3.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(600_000)));
        g3.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(175_000)));
        assert_eq!(
            g3.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(596_500))
        );
        assert_eq!(
            g3.get_value("pr.f482.l14").as_money(),
            Some(Money::from_dollars(184_980))
        );
        assert_eq!(
            g3.get_value("pr.sch_p.l7").as_money(),
            Some(Money::from_dollars(4_825))
        );
        assert_eq!(
            g3.get_value("pr.f482.l15").as_money(),
            Some(Money::from_dollars(4_825))
        );
        assert_eq!(
            g3.get_value("pr.f482.l16").as_money(),
            Some(Money::from_dollars(189_805))
        );
        assert_eq!(
            g3.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(180_315))
        );
        assert_eq!(
            g3.get_value("pr.f482.l28").as_money(),
            Some(Money::from_dollars(5_315))
        );

        // Worked Example 4: Veteran Exemption + Exempt Social Security
        let mut g4 = Graph::new();
        module().register_rules(&mut g4).unwrap();
        g4.recompute_all();
        g4.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("pr.taxpayer.is_veteran", Value::Bool(true));
        g4.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g4.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(45_000)));
        g4.set_value(
            "us.ssa-1099.0.box5",
            Value::Money(Money::from_dollars(20_000)),
        );
        assert_eq!(
            g4.get_value("pr.sch_ie.p1.l4").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            g4.get_value("pr.f482.l5").as_money(),
            Some(Money::from_dollars(45_000))
        );
        assert_eq!(
            g4.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );
        assert_eq!(
            g4.get_value("pr.f482.l9").as_money(),
            Some(Money::from_dollars(1_500))
        );
        assert_eq!(
            g4.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert_eq!(
            g4.get_value("pr.f482.l14").as_money(),
            Some(Money::from_dollars(3_220))
        );
        assert_eq!(
            g4.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(2_962))
        );
    }

    #[test]
    fn personal_exemptions_unconditional_dependents_mfs_and_veteran() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        // Single dependent-eligible taxpayer still receives full $3,500 personal exemption.
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        assert_eq!(
            g.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );

        // HoH, QSS -> $3,500 (code "2"); MFS -> $3,500 (code "3") and $1,250/dependent; MFJ -> $7,000 (code "1").
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        assert_eq!(
            g.get_value("pr.f482.filing_status"),
            &Value::Enum("2".into())
        );
        assert_eq!(
            g.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );

        g.set_value("us.filing_status", Value::Enum("qss".into()));
        assert_eq!(
            g.get_value("pr.f482.filing_status"),
            &Value::Enum("2".into())
        );
        assert_eq!(
            g.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );

        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("pr.dependents.count", Value::Integer(2));
        g.set_value("pr.taxpayer.is_veteran", Value::Bool(true));
        g.set_value("pr.spouse.is_veteran", Value::Bool(true));
        assert_eq!(
            g.get_value("pr.f482.filing_status"),
            &Value::Enum("3".into())
        );
        assert_eq!(
            g.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(3_500))
        );
        assert_eq!(
            g.get_value("pr.f482.l8").as_money(),
            Some(Money::from_dollars(2_500))
        );
        // MFS does not include spouse veteran exemption.
        assert_eq!(
            g.get_value("pr.f482.l9").as_money(),
            Some(Money::from_dollars(1_500))
        );

        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        assert_eq!(
            g.get_value("pr.f482.filing_status"),
            &Value::Enum("1".into())
        );
        assert_eq!(
            g.get_value("pr.f482.l7").as_money(),
            Some(Money::from_dollars(7_000))
        );
        assert_eq!(
            g.get_value("pr.f482.l8").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            g.get_value("pr.f482.l9").as_money(),
            Some(Money::from_dollars(3_000))
        );
    }

    #[test]
    fn schedule_p_gradual_adjustment_cap_and_factor_boundary() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();

        // Schedule P exact $500,000 NTI boundary ($503,500 wages - $3,500 personal = $500,000 NTI -> $0).
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(503_500)));
        assert_eq!(
            g.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(500_000))
        );
        assert_eq!(g.get_value("pr.sch_p.l7").as_money(), Some(Money::ZERO));

        // Schedule P hitting the cap: $803,500 wages -> $800,000 NTI;
        // 5% * ($800,000 - $500,000) = $15,000 vs cap = $8,895 + 33% * $3,500 = $10,050.
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(803_500)));
        assert_eq!(
            g.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(800_000))
        );
        assert_eq!(
            g.get_value("pr.sch_p.l7").as_money(),
            Some(Money::from_dollars(10_050))
        );

        // With 2 dependents ($5,000) + veteran ($1,500) -> exemptions = $10,000 -> cap = $8,895 + $3,300 = $12,195.
        g.set_value("pr.dependents.count", Value::Integer(2));
        g.set_value("pr.taxpayer.is_veteran", Value::Bool(true));
        g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(810_000)));
        assert_eq!(
            g.get_value("pr.f482.l13").as_money(),
            Some(Money::from_dollars(800_000))
        );
        assert_eq!(
            g.get_value("pr.sch_p.l7").as_money(),
            Some(Money::from_dollars(12_195))
        );

        // 92% / 95% normal tax factor boundary at $100,000 on `pr.f482.l3 + pr.sch_ie.p2.l2a`.
        let mut gf = Graph::new();
        module().register_rules(&mut gf).unwrap();
        gf.recompute_all();
        gf.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        gf.set_value("us.filing_status", Value::Enum("single".into()));
        gf.set_value("us.w2.0.box15", Value::Text("PR".into()));
        gf.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(96_000)));
        gf.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(4_000)),
        );
        // Social Security and excluded $100 PR bank interest do NOT count toward gross_income_for_factor.
        gf.set_value(
            "us.ssa-1099.0.box5",
            Value::Money(Money::from_dollars(25_000)),
        );
        gf.set_value(
            "pr.pr_bank_interest",
            Value::Money(Money::from_dollars(100)),
        );

        // NTI = $96,000 - $3,500 = $92,500 -> l14 = $8,430 + 33% * ($92,500 - $61,500) = $18,660
        // gross_income_for_factor = $96,000 + $4,000 = $100,000 <= $100,000 -> 92% * $18,660 = $17,167.20 -> $17,167
        assert_eq!(
            gf.get_value("pr.f482.gross_income_for_factor").as_money(),
            Some(Money::from_dollars(100_000))
        );
        assert_eq!(
            gf.get_value("pr.f482.l16").as_money(),
            Some(Money::from_dollars(18_660))
        );
        assert_eq!(
            gf.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(17_167))
        );

        // +$1 of exempt Treasury interest pushes gross_income_for_factor to $100,001 -> 95% * $18,660 = $17,727!
        gf.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(4_001)),
        );
        assert_eq!(
            gf.get_value("pr.f482.gross_income_for_factor").as_money(),
            Some(Money::from_dollars(100_001))
        );
        assert_eq!(
            gf.get_value("pr.f482.l17").as_money(),
            Some(Money::from_dollars(17_727))
        );
    }

    #[test]
    fn pr_bank_interest_exclusion_and_schedule_ie_unit() {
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

        // Schedule IE Part II Line 2A aggregates 1099-INT Box 3, Box 8, and 1099-OID Box 8.
        g.set_value(
            "us.1099-int.0.box3",
            Value::Money(Money::from_dollars(1_000)),
        );
        g.set_value("us.1099-int.0.box8", Value::Money(Money::from_dollars(500)));
        g.set_value("us.1099-oid.0.box8", Value::Money(Money::from_dollars(250)));
        assert_eq!(
            g.get_value("pr.sch_ie.p2.l2a").as_money(),
            Some(Money::from_dollars(1_750))
        );
    }

    #[test]
    fn conformance_suite_equivalent_checks_for_pr_2026() {
        let m = module();

        // Check 1 & 2: Metadata, forms, summary lines, citation integrity, zero cycles
        let meta = m.metadata();
        assert_eq!(meta.code, "pr");
        assert_eq!(meta.tax_year, 2026);
        assert_eq!(meta.regime, StateTaxRegime::Territory);
        assert_eq!(meta.primary_form, "pr.f482");
        assert_eq!(meta.forms.len(), 6);
        for form_id in [
            "pr.f482",
            "pr.sch_a",
            "pr.sch_c",
            "pr.sch_ff",
            "pr.sch_ie",
            "pr.sch_p",
        ] {
            assert!(
                meta.forms.iter().any(|f| f.id == form_id),
                "missing {form_id}"
            );
            assert_eq!(m.form_required(form_id, &Graph::new()), Some(false));
        }

        let (mut g, _) = new_fed_pr_graph();
        g.rebuild_topo_order().expect("no cycles");
        for (id, def) in g.derived_defs() {
            if id.starts_with("pr.") {
                assert!(!def.label.trim().is_empty(), "empty label on {id}");
                assert!(!def.citations.is_empty(), "missing citations on {id}");
                assert!(
                    def.citations.iter().all(|c| !c.text.trim().is_empty()),
                    "empty citation on {id}"
                );
            }
        }
        let cfg = m.summary_config();
        let total_tax_line = cfg.total_tax_line.as_deref().unwrap();
        let refund_line = cfg.refund_or_owed_line.as_deref().unwrap();
        let agi_line = cfg.agi_line.as_deref().unwrap();

        // Check 3: Zero-income baseline Single & MFJ
        for status in ["single", "mfj"] {
            let (mut gz, _) = new_fed_pr_graph();
            gz.set_value("us.filing_status", Value::Enum(status.into()));
            gz.set_value("pr.residency", Value::Enum("full_year_resident".into()));
            let bad: Vec<_> = gz
                .get_diagnostics()
                .into_iter()
                .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
                .collect();
            assert!(bad.is_empty(), "({status}) zero income diags: {bad:?}");
            assert_eq!(gz.get_value(agi_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(total_tax_line).as_money(), Some(Money::ZERO));
            assert_eq!(gz.get_value(refund_line).as_money(), Some(Money::ZERO));
        }

        // Check 4: Incremental vs cold recompute_all parity
        let (mut g_inc, _) = new_fed_pr_graph();
        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
        g_inc.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g_inc.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(90_000)));
        g_inc.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g_inc.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(90_000)));
        g_inc.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_500)));
        let mut g_full = g_inc.clone();
        g_full.recompute_all();
        assert_eq!(g_inc.get_value(agi_line), g_full.get_value(agi_line));
        assert_eq!(
            g_inc.get_value(total_tax_line),
            g_full.get_value(total_tax_line)
        );
        assert_eq!(g_inc.get_value(refund_line), g_full.get_value(refund_line));

        // Check 5: Withholding linearity & "ZZ" state isolation
        let tax_before = g_inc.get_value(total_tax_line).as_money().unwrap();
        let refund_before = g_inc.get_value(refund_line).as_money().unwrap();
        g_inc.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.1.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.1.box15", Value::Text("PR".into()));
        g_inc.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_234)));
        assert_eq!(g_inc.get_value(total_tax_line).as_money(), Some(tax_before));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(1_234))
        );
        g_inc.set_value("us.w2.2.owner", Value::Enum("taxpayer".into()));
        g_inc.set_value("us.w2.2.box1", Value::Money(Money::ZERO));
        g_inc.set_value("us.w2.2.box15", Value::Text("ZZ".into()));
        g_inc.set_value("us.w2.2.box17", Value::Money(Money::from_dollars(999)));
        assert_eq!(
            g_inc.get_value(refund_line).as_money(),
            Some(refund_before + Money::from_dollars(1_234))
        );

        // Check 6: Wage-only income monotonicity across $0..$1,000,000 for Single & MFJ
        // (Note: the 92% -> 95% normal tax jump at $100,000 -> $100,001 is also monotonically increasing.)
        let pts = [
            0, 5_000, 10_000, 20_000, 30_000, 45_000, 65_000, 99_999, 100_000, 100_001, 150_000,
            250_000, 500_000, 600_000, 800_000, 1_000_000,
        ];
        for status in ["single", "mfj"] {
            let mut prev = Money::ZERO;
            for wages in pts {
                let (mut gm, _) = new_fed_pr_graph();
                gm.set_value("us.filing_status", Value::Enum(status.into()));
                gm.set_value("pr.residency", Value::Enum("full_year_resident".into()));
                if wages > 0 {
                    gm.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
                    gm.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(wages)));
                    gm.set_value("us.w2.0.box15", Value::Text("PR".into()));
                    gm.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(wages)));
                }
                let tax = gm.get_value(total_tax_line).as_money().unwrap();
                assert!(
                    tax >= prev,
                    "({status}) non-monotonic at {wages}: {tax} < {prev}"
                );
                prev = tax;
            }
        }

        // Check 8: Unsupported scope gates (preserving pr.irc933_dual_return, Schedule CT FY, etc.)
        let (mut gs, _) = new_fed_pr_graph();
        gs.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        gs.set_value("pr.irc933_dual_return", Value::Bool(true));
        gs.set_value("pr.alternate_basic_tax_applicable", Value::Bool(true));
        gs.set_value("pr.optional_tax_elected", Value::Bool(true));
        gs.set_value("pr.schedule_co_elected", Value::Bool(true));
        gs.set_value("pr.act60_decree", Value::Bool(true));
        gs.set_value("pr.schedule_a_claimed", Value::Bool(true));
        gs.set_value("pr.schedule_ct_claimed", Value::Bool(true));
        gs.set_value("pr.preferential_rates_claimed", Value::Bool(true));
        gs.set_value("pr.unsupported.schedule_d", Value::Bool(true));
        // Inactive pr.unsupported.* must NOT emit Unsupported.
        gs.set_value("pr.unsupported.inactive_flag", Value::Bool(false));

        let ids: Vec<String> = gs
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected in [
            "pr.irc933_dual_return",
            "pr.alternate_basic_tax",
            "pr.optional_tax",
            "pr.schedule_co",
            "pr.act60",
            "pr.schedule_a",
            "pr.schedule_ct",
            "pr.schedule_a2",
            "pr.unsupported.schedule_d",
        ] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} in {ids:?}"
            );
        }
        assert!(!ids.iter().any(|id| id == "pr.unsupported.inactive_flag"));

        // Unrecognized residency emits Unsupported on pr.residency
        gs.set_value("pr.residency", Value::Enum("foreign_visitor".into()));
        assert!(gs.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "pr.residency")
        }));
    }

    #[test]
    fn tier2_forms_and_interview_registration() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert_eq!(
            form_ids,
            vec![
                "pr.f482",
                "pr.sch_a",
                "pr.sch_c",
                "pr.sch_ff",
                "pr.sch_ie",
                "pr.sch_p",
            ]
        );
        let empty = Graph::new();
        for id in &form_ids {
            assert_eq!(m.form_required(id, &empty), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);

        // Full-year resident without OSTC does not see state_nonresident or conditional OSTC questions
        let (mut g_fy, _) = new_fed_pr_graph();
        g_fy.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        let fy_page = reg.get_page(Some("pr"), &g_fy).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"pr.is_us_citizen"));
        assert!(!fy_facts.contains(&"pr.f482.non_pr_income"));
        assert!(!fy_facts.contains(&"pr.nr.engaged_in_pr_trade_or_business"));
        assert!(!fy_facts.contains(&"pr.ostc.direct_expenses_losses"));

        // Nonresident U.S. citizen sees state_nonresident questions except NRA trade/business
        let (mut g_nr, _) = new_fed_pr_graph();
        g_nr.set_value("pr.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("pr"), &g_nr).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"pr.is_us_citizen"));
        assert!(nr_facts.contains(&"pr.f482.pr_wages"));
        assert!(nr_facts.contains(&"pr.f482.non_pr_income"));
        assert!(nr_facts.contains(&"pr.f482.sch_a_part1_total"));
        assert!(!nr_facts.contains(&"pr.nr.engaged_in_pr_trade_or_business"));
        assert!(
            nr_page
                .questions
                .iter()
                .filter(|q| matches!(
                    q.fact.as_str(),
                    "pr.is_us_citizen"
                        | "pr.f482.pr_wages"
                        | "pr.f482.pr_other_income"
                        | "pr.f482.non_pr_income"
                        | "pr.f482.sch_a_part1_total"
                ))
                .all(|q| q.topic.as_deref() == Some("state_nonresident"))
        );

        // Nonresident alien (pr.is_us_citizen = false) exposes pr.nr.engaged_in_pr_trade_or_business
        g_nr.set_value("pr.is_us_citizen", Value::Bool(false));
        let nra_page = reg.get_page(Some("pr"), &g_nr).unwrap();
        let nra_facts: Vec<&str> = nra_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nra_facts.contains(&"pr.nr.engaged_in_pr_trade_or_business"));

        // Claiming OSTC exposes all Schedule C questions under state_credits topic
        g_fy.set_value("pr.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("pr"), &g_fy).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"pr.ostc.other_state"));
        assert!(ostc_facts.contains(&"pr.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"pr.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"pr.ostc.direct_expenses_losses"));
        assert!(ostc_facts.contains(&"pr.ostc.other_exempt_income"));
        assert!(ostc_facts.contains(&"pr.ostc.other_total_income"));
        assert!(
            ostc_page
                .questions
                .iter()
                .filter(|q| q.fact.starts_with("pr.ostc."))
                .all(|q| q.topic.as_deref() == Some("state_credits"))
        );
    }

    #[test]
    fn tier2_worked_examples_exact_rates_and_guards() {
        let d = Money::from_dollars;
        let setup = || {
            let mut g = Graph::new();
            module().register_rules(&mut g).unwrap();
            g.recompute_all();
            g
        };

        // Verify NRA 29% parameter loads cleanly
        assert_eq!(
            Params::load().nonresident_alien.fixed_rate,
            Rate::percent("29").unwrap()
        );

        // Worked Example 3: Part-Year MFJ + 1 Dependent, Schedule A Part II ratio = 0.6000
        let mut g_py = setup();
        g_py.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_py.set_value("us.dependents.total", Value::Integer(1));
        g_py.set_value("pr.residency", Value::Enum("part_year_resident".into()));
        g_py.set_value("pr.is_us_citizen", Value::Bool(true));
        g_py.set_value("us.w2.0.box15", Value::Text("PR".into()));
        g_py.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g_py.set_value("us.w2.0.box17", Value::Money(d(3_000)));
        g_py.set_value("pr.f482.non_pr_income", Value::Money(d(40_000)));
        g_py.set_value("pr.f482.sch_a_part1_total", Value::Money(d(10_000)));
        assert_eq!(
            g_py.get_value("pr.sch_a.p2.l4").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(g_py.get_value("pr.f482.l6").as_money(), Some(d(6_000)));
        assert_eq!(g_py.get_value("pr.f482.l7").as_money(), Some(d(7_000)));
        assert_eq!(g_py.get_value("pr.f482.l8").as_money(), Some(d(2_500)));
        assert_eq!(g_py.get_value("pr.f482.l13").as_money(), Some(d(44_500)));
        assert_eq!(g_py.get_value("pr.f482.l17").as_money(), Some(d(3_846)));

        // Worked Example 4: Full-Year Resident Schedule C OSTC exact 4-decimal rates
        let mut g_ostc = setup();
        g_ostc.set_value("us.filing_status", Value::Enum("single".into()));
        g_ostc.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        g_ostc.set_value("pr.f482.pr_wages", Value::Money(d(100_000)));
        g_ostc.set_value("pr.other_state_credit_claimed", Value::Bool(true));
        g_ostc.set_value("pr.ostc.other_state", Value::Text("US".into()));
        g_ostc.set_value("pr.ostc.qualifying_income", Value::Money(d(40_000)));
        g_ostc.set_value("pr.ostc.tax_paid", Value::Money(d(8_000)));
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p1.l2cvi").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p1.l2cvii").as_money(),
            Some(d(1_400))
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p1.l3").as_money(),
            Some(d(38_600))
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p4.l3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p4.l5a").as_money(),
            Some(d(7_353))
        );
        assert_eq!(g_ostc.get_value("pr.f482.l18").as_money(), Some(d(7_353)));
        assert_eq!(g_ostc.get_value("pr.f482.l19").as_money(), Some(d(11_029)));

        // Schedule C Part III reduction for foreign/U.S. tax on exempt income (10k / 50k = 0.2000)
        g_ostc.set_value("pr.ostc.other_exempt_income", Value::Money(d(10_000)));
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p3.l3").as_rate(),
            Some(Rate::decimal("0.2000").unwrap())
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p3.l4").as_money(),
            Some(d(1_600))
        );
        assert_eq!(
            g_ostc.get_value("pr.sch_c.p3.l5").as_money(),
            Some(d(6_400))
        );
        assert_eq!(g_ostc.get_value("pr.f482.l18").as_money(), Some(d(6_400)));

        // Part-year Schedule C OSTC includes pr.sch_ie.p2.l20 in gross_income_for_factor (l2cv)
        // $40k qualifying / ($60k PR + $40k non-PR = $100k) = 0.4000
        let mut g_py_ostc = setup();
        g_py_ostc.set_value("us.filing_status", Value::Enum("single".into()));
        g_py_ostc.set_value("pr.residency", Value::Enum("part_year_resident".into()));
        g_py_ostc.set_value("pr.f482.pr_wages", Value::Money(d(60_000)));
        g_py_ostc.set_value("pr.f482.non_pr_income", Value::Money(d(40_000)));
        g_py_ostc.set_value("pr.other_state_credit_claimed", Value::Bool(true));
        g_py_ostc.set_value("pr.ostc.other_state", Value::Text("NY".into()));
        g_py_ostc.set_value("pr.ostc.qualifying_income", Value::Money(d(40_000)));
        g_py_ostc.set_value("pr.ostc.tax_paid", Value::Money(d(5_000)));
        assert_eq!(
            g_py_ostc.get_value("pr.sch_c.p1.l2cvi").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g_py_ostc.get_value("pr.sch_c.p1.l2cvii").as_money(),
            Some(d(1_400))
        );
        assert_eq!(
            g_py_ostc.get_value("pr.sch_c.p1.l3").as_money(),
            Some(d(38_600))
        );

        // Nonresident claiming Schedule C OSTC emits Error + $0 credit
        let mut g_nr_ostc = setup();
        g_nr_ostc.set_value("pr.residency", Value::Enum("nonresident".into()));
        g_nr_ostc.set_value("pr.f482.pr_wages", Value::Money(d(50_000)));
        g_nr_ostc.set_value("pr.other_state_credit_claimed", Value::Bool(true));
        g_nr_ostc.set_value("pr.ostc.other_state", Value::Text("NY".into()));
        g_nr_ostc.set_value("pr.ostc.qualifying_income", Value::Money(d(20_000)));
        g_nr_ostc.set_value("pr.ostc.tax_paid", Value::Money(d(1_000)));
        assert_eq!(
            g_nr_ostc.get_value("pr.f482.l18").as_money(),
            Some(Money::ZERO)
        );
        assert!(g_nr_ostc.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "pr.other_state_credit_claimed")
        }));

        // NRA engaged in PR trade/business uses Oval 1 regular brackets, $0 exemptions, 92%/95% factor
        let mut g_nra_eci = setup();
        g_nra_eci.set_value("us.filing_status", Value::Enum("single".into()));
        g_nra_eci.set_value("pr.residency", Value::Enum("nonresident".into()));
        g_nra_eci.set_value("pr.is_us_citizen", Value::Bool(false));
        g_nra_eci.set_value("pr.nr.engaged_in_pr_trade_or_business", Value::Bool(true));
        g_nra_eci.set_value("pr.f482.pr_wages", Value::Money(d(50_000)));
        assert_eq!(
            g_nra_eci.get_value("pr.f482.l7").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nra_eci.get_value("pr.f482.l13").as_money(),
            Some(d(50_000))
        );
        // $3,430 + 25% * ($50,000 - $41,500) = $5,555; 92% -> $5,110.60 -> $5,111
        assert_eq!(
            g_nra_eci.get_value("pr.f482.l14").as_money(),
            Some(d(5_555))
        );
        assert_eq!(
            g_nra_eci.get_value("pr.f482.l17").as_money(),
            Some(d(5_111))
        );

        // NRA Oval 3 (29%) is exempt from Schedule P (> $500k) and Schedule O ABT even with non-wage PR comp
        let mut g_nra_oval3 = setup();
        g_nra_oval3.set_value("us.filing_status", Value::Enum("single".into()));
        g_nra_oval3.set_value("pr.residency", Value::Enum("nonresident".into()));
        g_nra_oval3.set_value("pr.is_us_citizen", Value::Bool(false));
        g_nra_oval3.set_value("pr.nr.engaged_in_pr_trade_or_business", Value::Bool(false));
        g_nra_oval3.set_value("pr.f482.pr_other_income", Value::Money(d(600_000)));
        assert_eq!(
            g_nra_oval3.get_value("pr.sch_p.l7").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_nra_oval3.get_value("pr.f482.l14").as_money(),
            Some(d(174_000))
        );
        assert_eq!(
            g_nra_oval3.get_value("pr.f482.l17").as_money(),
            Some(d(174_000))
        );
        assert!(
            !g_nra_oval3
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Schedule CT is FY-only: PY or NR claiming Schedule CT emits Error (not Unsupported)
        for res in ["part_year_resident", "nonresident"] {
            let mut g_ct = setup();
            g_ct.set_value("pr.residency", Value::Enum(res.into()));
            g_ct.set_value("pr.schedule_ct_claimed", Value::Bool(true));
            assert!(g_ct.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "pr.schedule_ct_claimed")
            }));
            assert!(!g_ct.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Unsupported
                    && diag.ids.iter().any(|id| id == "pr.schedule_ct")
            }));
        }
    }

    #[test]
    fn tier2_pynr_ostc_invariants_and_incremental_parity() {
        let d = Money::from_dollars;
        // Mirrors assert_tier2_pynr_and_ostc_invariants_for_year(2026, "pr")
        // 1. Zero-source nonresident ($100k TX W-2 -> $0 tax, zero blocking diagnostics)
        let (mut g_zero, _) = new_fed_pr_graph();
        g_zero.set_value("us.filing_status", Value::Enum("single".into()));
        g_zero.set_value("pr.residency", Value::Enum("nonresident".into()));
        g_zero.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g_zero.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            g_zero.get_value("pr.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 2, 3 & 4. Full-year ($100k PR W-2) -> nonresident -> part-year -> FY + OSTC NY $40k/$3k -> clear
        let (mut live, _) = new_fed_pr_graph();
        live.recompute_all();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("PR".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let resident_tax = live.get_value("pr.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        live.set_value("pr.residency", Value::Enum("nonresident".into()));
        let mut cold_nr = live.clone();
        cold_nr.recompute_all();
        assert_eq!(
            live.get_value("pr.summary.total_tax"),
            cold_nr.get_value("pr.summary.total_tax")
        );
        let nr_tax = live.get_value("pr.summary.total_tax").as_money().unwrap();
        assert!(nr_tax > Money::ZERO && nr_tax <= resident_tax);
        assert!(
            !live
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        live.set_value("pr.residency", Value::Enum("part_year_resident".into()));
        let mut cold_py = live.clone();
        cold_py.recompute_all();
        assert_eq!(
            live.get_value("pr.summary.total_tax"),
            cold_py.get_value("pr.summary.total_tax")
        );

        live.set_value("pr.residency", Value::Enum("full_year_resident".into()));
        live.set_value("pr.other_state_credit_claimed", Value::Bool(true));
        live.set_value("pr.ostc.other_state", Value::Text("NY".into()));
        live.set_value("pr.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("pr.ostc.tax_paid", Value::Money(d(3_000)));
        let mut cold_ostc = live.clone();
        cold_ostc.recompute_all();
        assert_eq!(
            live.get_value("pr.summary.total_tax"),
            cold_ostc.get_value("pr.summary.total_tax")
        );
        let net_with_ostc = live.get_value("pr.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);
        assert!(
            !live
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        live.set_value("pr.other_state_credit_claimed", Value::Bool(false));
        let mut cold_clear = live.clone();
        cold_clear.recompute_all();
        assert_eq!(
            live.get_value("pr.summary.total_tax"),
            cold_clear.get_value("pr.summary.total_tax")
        );
        assert_eq!(
            live.get_value("pr.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_veteran() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-mfj-dependents-veteran.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_exempt() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-senior-ss-exempt.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_gradual_adj() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-high-earner-gradual-adj.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_irc933_dual_return_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-irc933-dual-return-boundary.toml"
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
            "../../../fixtures/states/2026/pr/pr-abt-schedule-o-boundary.toml"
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
    fn fixture_schedule_ct_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-schedule-ct-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["pr.schedule_ct".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_us_citizen_nonresident() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-us-citizen-nonresident.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_nra_oval3_fixed_29() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-nra-oval3-fixed-29.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_sch_a_part2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-part-year-sch-a-part2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_resident_schedule_c_ostc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2026/pr/pr-resident-schedule-c-ostc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }
}
