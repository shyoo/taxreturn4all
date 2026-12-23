//! West Virginia TY2026 personal income tax module (`wv` — Form IT-140, Schedule A, Schedule E, Schedule M & Schedule FTC-1).
//!
//! Implements Tier 1 full-year resident core and Tier 2 PY/NR + OSTC for West Virginia Form IT-140
//! (`StateTaxRegime::Progressive`: **SB 392** `5%` rate cut to `2.11% / 2.81% / 3.16% / 4.22% / 4.58%`)
//! per `research/specs/2026/wv/resident.md`, `research/specs/2026/wv/phase2.md`, and `crates/t4a-states-2026/params/wv.toml`:
//! - Rate Schedule I (`single`/`mfj`/`hoh`/`qss`) and Rate Schedule II (`mfs`, halved thresholds)
//! - **100% Social Security decreasing modification** (`wv.sch_m.l34`) at ALL FAGI levels beginning
//!   TY2026 (`W. Va. Code § 11-21-12(c)(8)`, eliminating TY2025 `$50k/$100k` cliff)
//! - Age `65+` (`dob <= 1961-12-31`) / disability `$8,000` per-spouse senior modification (`l47`)
//! - **2026 HHS Poverty Guidelines** (`wv-tax.tsd411.2026`) on Schedule FTC-1 (`$15,960 + (n - 1) × $5,680`,
//!   MFS `$7,980 + (n - 1) × $2,840`)
//! - `$2,000` per exemption (`$500` if zero exemptions) and `$10,000` (`$5,000` MFS) low-income earned
//!   income exclusion (`l5`).
//! - **Schedule A** (`wv.sch_a.*`): Part-Year Resident & Nonresident tax apportionment via uncapped
//!   4-decimal `wv.sch_a.l26 / wv.f_it140.l1` ratio applied to Rate Schedule I/II Tentative Tax on
//!   unprorated `IT-140 Line 7`, with unprorated `Schedule FTC-1` applied against apportioned `IT-140 Line 8`.
//! - **5-State Wage Reciprocity** (`KY, MD, OH, PA, VA`) and Schedule A Part II Special Nonresident,
//!   with `> 183`-day negation, `DD Form 2058` military guard, and `wv.nr.joint_mixed_residency` guard.
//! - **Schedule E** (`wv.sch_e.*`): Credit for Income Tax Paid to Another State for full-year and
//!   part-year WV residents (`min(l1, l2, l5, l8, l9)`), barring nonresidents, local/foreign taxes,
//!   no-tax states, and reciprocal-state wage/UI income (with non-wage and PA/VA `> 183`-day exceptions).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_brackets, is_wage_reciprocal, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim West Virginia TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/wv.toml");

const RATIO_DECIMAL_PLACES: u32 = 4;

const C_IT140: &str = "wv-tax.sb392-rate-cut.2026; wv-tax.tsd418.2026; wv-tax.i_it140.2025 pp.1-2, 15, 19, 21, 24-29 baseline";
const C_SCH_A: &str = "wv-tax.sch_a.2025; wv-tax.i_it140.2025 pp.17-20, 24-25, 30-32 baseline; wv-tax.sb392-rate-cut.2026";
const C_SCH_E: &str =
    "wv-tax.sch_e.2025; wv-tax.i_it140.2025 pp.5, 33 baseline; wv-tax.sb392-rate-cut.2026";
const C_SCH_M: &str = "wv-tax.ss-mod.2026; wv-tax.tsd413.2026; wv-tax.sch_m.2025 & wv-tax.i_it140.2025 pp.26-29 baseline";
const C_TAX: &str =
    "wv-tax.sb392-rate-cut.2026 (W. Va. Code § 11-21-4j); wv-tax.it100_2a.2026; wv-tax.tsd418.2026";
const C_EXEMPTIONS: &str = "wv-tax.it100_2a.2026; wv-tax.tsd413.2026; wv-tax.i_it140.2025 pp.1, 24 baseline; W. Va. Code § 11-21-16";
const C_SS: &str =
    "wv-tax.ss-mod.2026 (W. Va. Code § 11-21-12(c)(8)-(9)); wv-tax.sch_m.2025 Line 34 baseline";
const C_SENIOR: &str = "wv-tax.tsd413.2026; wv-tax.ss-mod.2026; wv-tax.sch_m.2025 Lines 47-48 baseline; W. Va. Code § 11-21-12";
const C_FTC1: &str = "wv-tax.tsd411.2026 (Rev. July 2026); wv-tax.it140esi.2026; wv-tax.ftc1.2025 baseline; W. Va. Code § 11-21-22";
const C_PAYMENTS: &str = "wv-tax.it140esi.2026; wv-tax.i_it140.2025 pp.2, 23, 25 baseline";
const C_SCOPE: &str = "wv-tax.i_it140.2025 pp.5, 17-20, 25, 30, 33-34, 43 baseline; wv-tax.sch_a.2025; wv-tax.sch_e.2025; wv-tax.heptc1.2025";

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
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub subtraction_rate: Rate,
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

/// Verified TY2026 West Virginia tax parameters from `params/wv.toml`.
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

/// West Virginia TY2026 [`StateModule`] (Form IT-140, Schedule M & Schedule FTC-1 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct WestVirginia2026;

impl StateModule for WestVirginia2026 {
    fn state_code(&self) -> &str {
        "wv"
    }

    fn display_name(&self) -> &str {
        "West Virginia"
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
                "wv.sch_a",
                "Schedule A — Nonresidents and Part-Year Residents (Part I & Part II)",
            ),
            StateFormMeta::new(
                "wv.sch_e",
                "Schedule E — Credit for Income Tax Paid to Another State",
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

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form IT-140 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("wv.f_it140.l24")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses per wv-tax.tsd418.2026 ("Mailing Addresses").
        let mailing_address = if due > Money::ZERO {
            vec![
                "West Virginia State Tax Department".into(),
                "P.O. Box 3694".into(),
                "Charleston, WV 25336-3694".into(),
            ]
        } else {
            vec![
                "West Virginia State Tax Department".into(),
                "P.O. Box 1071".into(),
                "Charleston, WV 25324-1071".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form IT-140 PDF export is disabled pending final 2026 West Virginia Tax Division forms.".into(),
            "Attach copies of all W-2 and 1099 statements showing West Virginia tax withheld.".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"West Virginia State Tax Department\" with Form IT-140V.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_wv_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "wv", "West Virginia", C_IT140, false);
        register_tier2_ostc_interview(registry, "wv", "West Virginia", C_SCH_E);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("wv.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("wv.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_part_year(g: &Graph) -> bool {
            g.get_value("wv.residency").as_str() == Some("part_year_resident")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("wv.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "wv.nr.domicile_state",
                QuestionKind::Text,
                "wv",
                "Nonresident domicile state (two-letter USPS code)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresidents domiciled in reciprocal states (KY, MD, OH, PA, VA) are exempt from WV tax on WV W-2 wages (Schedule A Part II) unless physically present in WV > 183 days.")
            .with_condition(is_nonresident)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.nr.more_than_183_days",
                QuestionKind::Bool,
                "wv",
                "Physically present in West Virginia for more than 183 days in 2026",
            )
            .with_topic("state_nonresident")
            .with_help("Negates 5-state wage reciprocity (KY, MD, OH, PA, VA); non-military PA/VA domiciliaries present > 183 days are statutory WV residents.")
            .with_condition(is_nonresident)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.nr.active_military_non_domicile",
                QuestionKind::Bool,
                "wv",
                "Active-duty military (or SCRA spouse) stationed in WV with non-WV domicile (DD Form 2058)",
            )
            .with_topic("state_nonresident")
            .with_help("Schedule A Part II Box 6 military non-domicile claim requiring DD Form 2058.")
            .with_condition(is_nonresident)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "wv",
                "Married filing jointly with mixed residency (one spouse changed residence while the other did not)",
            )
            .with_topic("state_nonresident")
            .with_help("Spouses with mixed residency cannot file a single combined Schedule A return.")
            .with_condition(is_pynr)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.sch_a.wv_wages",
                QuestionKind::Money,
                "wv",
                "WV-period and WV-source W-2 wages override (Schedule A Line 1 Col B + Col C)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for West Virginia W-2 wages. Defaults to $0 for reciprocal nonresidents (KY, MD, OH, PA, VA) when <= 183 days, else WV W-2 wages.")
            .with_condition(is_pynr)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.sch_a.wv_other_income",
                QuestionKind::Money,
                "wv",
                "WV-period and WV-source non-wage income net of adjustments (Schedule A Lines 2–21 Col B + Col C)",
            )
            .with_topic("state_nonresident")
            .with_help("WV-period and WV-source business, rental, capital gain, and other non-wage income net of WV-allocated federal adjustments (signed).")
            .with_condition(is_pynr)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.sch_a.wv_exempt_fed_additions",
                QuestionKind::Money,
                "wv",
                "Income subject to WV tax while a WV resident but exempt from federal tax (Schedule A Line 25)",
            )
            .with_topic("state_nonresident")
            .with_help("Part-year resident out-of-state municipal bond interest received while a WV resident; defaults to Schedule M Line 52 when unset.")
            .with_condition(is_part_year)
            .with_citation(C_SCH_A),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.ostc.non_wage_income",
                QuestionKind::Bool,
                "wv",
                "Other-state income from reciprocal state is non-wage income (business/rental/capital gain)",
            )
            .with_topic("state_credits")
            .with_help("Required to claim Schedule E for non-wage income taxed by a reciprocal state (KY, MD, OH, PA, VA); wage and unemployment income in those states is barred.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.ostc.pa_va_statutory_resident",
                QuestionKind::Bool,
                "wv",
                "WV resident spent > 183 days in PA or VA and was taxed as a statutory resident on wages",
            )
            .with_topic("state_credits")
            .with_help("Permits Schedule E on PA or VA wage income when taxed as an actual PA/VA statutory resident (> 183 days) per IT-140 p. 33 special instructions.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "wv.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "wv",
                "Tax was paid to a city, township, borough, county, or foreign country",
            )
            .with_topic("state_credits")
            .with_help("Schedule E applies only to income taxes paid to another U.S. state, D.C., or U.S. territory, not local political subdivisions or foreign countries.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_SCH_E),
        );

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

/// Builds the West Virginia TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(WestVirginia2026)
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

fn is_active_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

fn dependent_count(ctx: &EvalContext) -> i64 {
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
        return 0;
    }
    if !ctx.get("wv.dependents.count").is_absent() {
        ctx.get_integer("wv.dependents.count").max(0)
    } else if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("wv.residency").map(str::trim) {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn effective_wv_wages(ctx: &EvalContext, residency: Residency) -> Money {
    if !ctx.get("wv.sch_a.wv_wages").is_absent() {
        return ctx.get_money("wv.sch_a.wv_wages").non_negative();
    }
    match residency {
        Residency::FullYear => Money::ZERO,
        Residency::Nonresident => {
            let domicile = ctx.get_str("wv.nr.domicile_state").unwrap_or("").trim();
            let reciprocal = !domicile.is_empty()
                && is_wage_reciprocal("wv", domicile)
                && !ctx.get_bool("wv.nr.more_than_183_days");
            if reciprocal {
                Money::ZERO
            } else {
                sum_state_w2_wages(ctx, "WV").non_negative()
            }
        }
        Residency::PartYear => {
            if has_any_w2_state_code(ctx) {
                sum_state_w2_wages(ctx, "WV").non_negative()
            } else {
                ctx.get_money("us.f1040.l1z").non_negative()
            }
        }
    }
}

struct OstcEligibility {
    nonresident: bool,
    local_or_foreign_flag: bool,
    foreign_code: bool,
    no_tax_jurisdiction: bool,
    reciprocal_wage: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("wv.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let nonresident = Residency::from_ctx(ctx) == Residency::Nonresident;
        let local_or_foreign_flag = ctx.get_bool("wv.ostc.is_local_or_foreign");
        let foreign_code = other_upper == "FOREIGN";
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "WV"
        );
        let is_pa_va = matches!(other_upper.as_str(), "PA" | "VA");
        let reciprocal_exempt = ctx.get_bool("wv.ostc.non_wage_income")
            || (is_pa_va && ctx.get_bool("wv.ostc.pa_va_statutory_resident"));
        let reciprocal_wage =
            !other_state.is_empty() && is_wage_reciprocal("wv", &other_state) && !reciprocal_exempt;
        Self {
            nonresident,
            local_or_foreign_flag,
            foreign_code,
            no_tax_jurisdiction,
            reciprocal_wage,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.nonresident
            || self.local_or_foreign_flag
            || self.foreign_code
            || self.no_tax_jurisdiction
            || self.reciprocal_wage
    }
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
    let mut pen_prefixes = BTreeSet::new();
    for (id, _) in ctx.query("us.1099-r.*.**") {
        let mut parts = id.split('.');
        if let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next())
            && c.parse::<usize>().is_ok()
        {
            pen_prefixes.insert(format!("{a}.{b}.{c}"));
        }
    }
    for prefix in pen_prefixes {
        let box2a_id = format!("{prefix}.box2a");
        let amt = if !ctx.get(&box2a_id).is_absent() {
            ctx.get_money(&box2a_id)
        } else {
            ctx.get_money(&format!("{prefix}.box1"))
        }
        .non_negative();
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

    let ss_rate = p.social_security.subtraction_rate;
    money_node(
        g,
        "wv.sch_m.l34",
        "Social Security benefits subtraction",
        "100% of us.f1040.l6b at ALL FAGI levels (TY2026 W. Va. Code § 11-21-12(c)(8))",
        C_SS,
        &["us.f1040.l6b"],
        move |ctx| {
            let ss_taxable = ctx.get_money("us.f1040.l6b").non_negative();
            if ss_taxable.is_zero() {
                return Money::ZERO;
            }
            ss_taxable.mul_rate_dollars(ss_rate)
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
        "Per spouse age 65+ (born <= 1961-12-31) or disabled: max(0, min($8,000, spouse_income) - sum(spouse_lines_29_to_34))",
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
            "us.1099-r.*.**",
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
            "us.dependents.total",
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

    // Schedule A (Nonresidents / Part-Year Residents & 5-State Wage Reciprocity)
    let mut sch_a_l24_deps = vec![
        "wv.residency",
        "wv.nr.domicile_state",
        "wv.nr.more_than_183_days",
        "wv.nr.active_military_non_domicile",
        "wv.sch_a.wv_wages",
        "wv.sch_a.wv_other_income",
        "us.f1040.l1z",
    ];
    sch_a_l24_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_node(
        g,
        "wv.sch_a.l24",
        "West Virginia income (Schedule A Lines 1–23 Col B + Col C)",
        "Full-year: $0; PY/NR: round_dollars(effective_wv_wages + wv.sch_a.wv_other_income) with 5-state reciprocity (KY, MD, OH, PA, VA) when <= 183 days",
        C_SCH_A,
        &sch_a_l24_deps,
        |ctx| {
            let residency = Residency::from_ctx(ctx);
            if !residency.is_py_or_nr() {
                return Money::ZERO;
            }
            if residency == Residency::Nonresident
                && ctx.get_bool("wv.nr.more_than_183_days")
                && !ctx.get_bool("wv.nr.active_military_non_domicile")
                && matches!(
                    ctx.get_str("wv.nr.domicile_state")
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase()
                        .as_str(),
                    "PA" | "VA"
                )
            {
                ctx.emit_warning(
                    "Non-military PA/VA domiciliaries physically present in West Virginia > 183 days may be required to file as full-year WV statutory residents (Form IT-140 p. 30)",
                    vec![
                        "wv.nr.domicile_state".into(),
                        "wv.nr.more_than_183_days".into(),
                    ],
                    Some(C_SCH_A.into()),
                );
            }
            let wages = effective_wv_wages(ctx, residency);
            (wages + ctx.get_money("wv.sch_a.wv_other_income")).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_a.l25",
        "Income subject to WV tax but exempt from federal tax (Schedule A Line 25)",
        "Part-year: round_dollars(wv.sch_a.wv_exempt_fed_additions if present else wv.sch_m.l52); $0 for NR/FY",
        C_SCH_A,
        &[
            "wv.residency",
            "wv.sch_a.wv_exempt_fed_additions",
            "wv.sch_m.l52",
        ],
        |ctx| {
            if Residency::from_ctx(ctx) != Residency::PartYear {
                return Money::ZERO;
            }
            if !ctx.get("wv.sch_a.wv_exempt_fed_additions").is_absent() {
                ctx.get_money("wv.sch_a.wv_exempt_fed_additions")
                    .non_negative()
                    .round_dollars()
            } else {
                ctx.get_money("wv.sch_m.l52").non_negative().round_dollars()
            }
        },
    )?;

    money_node(
        g,
        "wv.sch_a.l26",
        "Total West Virginia income (Schedule A Line 26 / Part I Line 2)",
        "PY/NR: wv.sch_a.l24 + wv.sch_a.l25; Full-year: $0",
        C_SCH_A,
        &["wv.residency", "wv.sch_a.l24", "wv.sch_a.l25"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            ctx.get_money("wv.sch_a.l24") + ctx.get_money("wv.sch_a.l25")
        },
    )?;

    let brackets_sch_a = p.tax_brackets.clone();
    money_node(
        g,
        "wv.sch_a.part1.l1",
        "Tentative Tax (Schedule A Part I Line 1)",
        "PY/NR: round_dollars(eval_brackets(wv.f_it140.l7, sb392_rate_schedule(FS))); Full-year: $0",
        C_SCH_A,
        &["wv.residency", "us.filing_status", "wv.f_it140.l7"],
        move |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let ti = ctx.get_money("wv.f_it140.l7");
            eval_brackets(ti, brackets_sch_a.get(status)).round_dollars()
        },
    )?;

    node(
        g,
        "wv.sch_a.part1.ratio",
        "West Virginia income apportionment ratio (Schedule A Part I Line 2 / Line 3)",
        "Full-year: 1.0000; PY/NR: 0.0000 if l26 <= 0, 1.0000 (Unsupported negative_fagi) if l1 <= 0 < l26, else uncapped round_4(l26 / l1)",
        C_SCH_A,
        &["wv.residency", "wv.sch_a.l26", "wv.f_it140.l1"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Value::Rate(Rate::ONE);
            }
            let wv_inc = ctx.get_money("wv.sch_a.l26");
            if wv_inc <= Money::ZERO {
                return Value::Rate(Rate::ZERO);
            }
            let fagi = ctx.get_money("wv.f_it140.l1");
            if fagi <= Money::ZERO {
                ctx.emit_unsupported(
                    "West Virginia Schedule A Part I Line 2 is positive while Federal AGI (IT-140 Line 1) is zero or negative",
                    vec!["wv.sch_a.negative_fagi".into()],
                    Some(C_SCH_A.into()),
                );
                return Value::Rate(Rate::ONE);
            }
            Value::Rate(compute_apportionment_ratio(
                wv_inc,
                fagi,
                ApportionmentRatioConfig {
                    decimal_places: RATIO_DECIMAL_PLACES,
                    cap_at_one: false,
                },
            ))
        },
    )?;

    money_node(
        g,
        "wv.sch_a.part1.l4",
        "Apportioned West Virginia income tax (Schedule A Part I Line 4)",
        "PY/NR: round_dollars(wv.sch_a.part1.l1 * wv.sch_a.part1.ratio); $0 for Special Nonresidents and full-year residents",
        C_SCH_A,
        &["wv.residency", "wv.sch_a.part1.l1", "wv.sch_a.part1.ratio"],
        |ctx| {
            if !Residency::from_ctx(ctx).is_py_or_nr() {
                return Money::ZERO;
            }
            let tentative = ctx.get_money("wv.sch_a.part1.l1");
            let ratio = ctx.get_rate("wv.sch_a.part1.ratio").unwrap_or(Rate::ZERO);
            prorate_by_ratio(tentative, ratio, true)
        },
    )?;

    let brackets_l8 = p.tax_brackets.clone();
    money_node(
        g,
        "wv.f_it140.l8",
        "West Virginia Income Tax",
        "Full-year: eval_brackets(wv.f_it140.l7, sb392_rate_schedule(FS)).round_dollars(); PY/NR: wv.sch_a.part1.l4",
        C_TAX,
        &[
            "wv.residency",
            "us.filing_status",
            "wv.f_it140.l7",
            "wv.sch_a.part1.l4",
        ],
        move |ctx| {
            if Residency::from_ctx(ctx).is_py_or_nr() {
                return ctx.get_money("wv.sch_a.part1.l4");
            }
            let status = FilingStatus::from_ctx(ctx);
            let ti = ctx.get_money("wv.f_it140.l7");
            eval_brackets(ti, brackets_l8.get(status)).round_dollars()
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
            "us.dependents.total",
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
        "0 if l5 == 0 or us.f6251.l11 > 0; else round_dollars(wv.f_it140.l8 * table_pct_2026(FS, min(8, l5), l4))",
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

    // Schedule E — Credit for Income Tax Paid to Another State
    money_node(
        g,
        "wv.sch_e.l1",
        "Income tax computed on other state's return (Schedule E Line 1)",
        "max(0, wv.ostc.tax_paid); $0 if unclaimed or ineligible",
        C_SCH_E,
        &[
            "wv.residency",
            "wv.other_state_credit_claimed",
            "wv.ostc.other_state",
            "wv.ostc.non_wage_income",
            "wv.ostc.pa_va_statutory_resident",
            "wv.ostc.is_local_or_foreign",
            "wv.ostc.tax_paid",
        ],
        |ctx| {
            if !ctx.get_bool("wv.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("wv.ostc.tax_paid")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l2",
        "West Virginia total income tax due (Schedule E Line 2)",
        "wv.f_it140.l8",
        C_SCH_E,
        &["wv.f_it140.l8"],
        |ctx| ctx.get_money("wv.f_it140.l8"),
    )?;

    money_node(
        g,
        "wv.sch_e.l4",
        "Total West Virginia Adjusted Gross Income (Schedule E Line 4)",
        "Full-year: max(0, wv.f_it140.l4); Part-year: max(0, wv.sch_a.l26); Nonresident: $0",
        C_SCH_E,
        &["wv.residency", "wv.f_it140.l4", "wv.sch_a.l26"],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => ctx.get_money("wv.f_it140.l4").non_negative(),
            Residency::PartYear => ctx.get_money("wv.sch_a.l26").non_negative(),
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l3",
        "Net income from other state included in WV income (Schedule E Line 3)",
        "Eligible min(max(0, wv.ostc.qualifying_income), wv.sch_e.l4); $0 if NR, local/foreign, no-tax state, or barred reciprocal wage state",
        C_SCH_E,
        &[
            "wv.residency",
            "wv.other_state_credit_claimed",
            "wv.ostc.other_state",
            "wv.ostc.non_wage_income",
            "wv.ostc.pa_va_statutory_resident",
            "wv.ostc.is_local_or_foreign",
            "wv.ostc.qualifying_income",
            "wv.sch_e.l4",
        ],
        |ctx| {
            if !ctx.get_bool("wv.other_state_credit_claimed")
                || OstcEligibility::from_ctx(ctx).is_blocked()
            {
                return Money::ZERO;
            }
            ctx.get_money("wv.ostc.qualifying_income")
                .non_negative()
                .min(ctx.get_money("wv.sch_e.l4"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l5",
        "Proportional limitation (Schedule E Line 5)",
        "$0 if wv.sch_e.l4 <= 0 or l3 <= 0; else round_dollars(wv.sch_e.l2 * min(1, wv.sch_e.l3 / wv.sch_e.l4))",
        C_SCH_E,
        &["wv.sch_e.l2", "wv.sch_e.l3", "wv.sch_e.l4"],
        |ctx| {
            let l2 = ctx.get_money("wv.sch_e.l2");
            let l3 = ctx.get_money("wv.sch_e.l3");
            let l4 = ctx.get_money("wv.sch_e.l4");
            if l2 <= Money::ZERO || l3 <= Money::ZERO || l4 <= Money::ZERO {
                return Money::ZERO;
            }
            let ratio = l3.ratio(l4).unwrap_or(Rate::ZERO).clamp_unit();
            l2.mul_rate_dollars(ratio).non_negative()
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l6",
        "Alternative West Virginia taxable income (Schedule E Line 6)",
        "Full-year: max(0, wv.f_it140.l7 - wv.sch_e.l3); Part-year: max(0, wv.sch_e.l4 - wv.sch_e.l3); NR: $0",
        C_SCH_E,
        &[
            "wv.residency",
            "wv.f_it140.l7",
            "wv.sch_e.l4",
            "wv.sch_e.l3",
        ],
        |ctx| match Residency::from_ctx(ctx) {
            Residency::FullYear => {
                (ctx.get_money("wv.f_it140.l7") - ctx.get_money("wv.sch_e.l3")).non_negative()
            }
            Residency::PartYear => {
                (ctx.get_money("wv.sch_e.l4") - ctx.get_money("wv.sch_e.l3")).non_negative()
            }
            Residency::Nonresident => Money::ZERO,
        },
    )?;

    let brackets_sch_e = p.tax_brackets.clone();
    money_node(
        g,
        "wv.sch_e.l7",
        "Alternative West Virginia income tax (Schedule E Line 7)",
        "round_dollars(eval_brackets(wv.sch_e.l6, sb392_rate_schedule(FS))); $0 if wv.sch_e.l3 == 0",
        C_SCH_E,
        &["us.filing_status", "wv.sch_e.l3", "wv.sch_e.l6"],
        move |ctx| {
            if ctx.get_money("wv.sch_e.l3") <= Money::ZERO {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            let alt_ti = ctx.get_money("wv.sch_e.l6");
            eval_brackets(alt_ti, brackets_sch_e.get(status)).round_dollars()
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l8",
        "Incremental limitation (Schedule E Line 8)",
        "max(0, wv.sch_e.l2 - wv.sch_e.l7); $0 if wv.sch_e.l3 == 0",
        C_SCH_E,
        &["wv.sch_e.l2", "wv.sch_e.l3", "wv.sch_e.l7"],
        |ctx| {
            if ctx.get_money("wv.sch_e.l3") <= Money::ZERO {
                return Money::ZERO;
            }
            (ctx.get_money("wv.sch_e.l2") - ctx.get_money("wv.sch_e.l7")).non_negative()
        },
    )?;

    money_node(
        g,
        "wv.sch_e.l9",
        "Maximum credit after other RECAP credits (Schedule E Line 9)",
        "max(0, wv.sch_e.l2 - wv.ftc1.l8)",
        C_SCH_E,
        &["wv.sch_e.l2", "wv.ftc1.l8"],
        |ctx| (ctx.get_money("wv.sch_e.l2") - ctx.get_money("wv.ftc1.l8")).non_negative(),
    )?;

    money_node(
        g,
        "wv.sch_e.l10",
        "Allowable Schedule E credit (RECAP Line 1)",
        "min(wv.sch_e.l1, wv.sch_e.l2, wv.sch_e.l5, wv.sch_e.l8, wv.sch_e.l9); $0 with Error if NR, local/foreign, no-tax state, or barred reciprocal wage state",
        C_SCH_E,
        &[
            "wv.residency",
            "wv.other_state_credit_claimed",
            "wv.ostc.other_state",
            "wv.ostc.non_wage_income",
            "wv.ostc.pa_va_statutory_resident",
            "wv.ostc.is_local_or_foreign",
            "wv.sch_e.l1",
            "wv.sch_e.l2",
            "wv.sch_e.l5",
            "wv.sch_e.l8",
            "wv.sch_e.l9",
        ],
        |ctx| {
            if !ctx.get_bool("wv.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let elig = OstcEligibility::from_ctx(ctx);
            if elig.nonresident {
                ctx.emit_error(
                    "West Virginia Schedule E credit for income tax paid to another state is available only to full-year and part-year residents, not nonresidents",
                    vec![
                        "wv.other_state_credit_claimed".into(),
                        "wv.residency".into(),
                    ],
                    Some(C_SCH_E.into()),
                );
                return Money::ZERO;
            }
            if elig.local_or_foreign_flag || elig.foreign_code {
                let mut ids = vec!["wv.other_state_credit_claimed".into()];
                if elig.local_or_foreign_flag {
                    ids.push("wv.ostc.is_local_or_foreign".into());
                }
                if elig.foreign_code {
                    ids.push("wv.ostc.other_state".into());
                }
                ctx.emit_error(
                    "West Virginia Schedule E applies only to income taxes paid to another U.S. state, D.C., or U.S. territory, not cities, townships, boroughs, counties, or foreign countries",
                    ids,
                    Some(C_SCH_E.into()),
                );
            }
            if elig.no_tax_jurisdiction {
                ctx.emit_error(
                    format!(
                        "West Virginia Schedule E does not allow a credit for {} because it does not impose a qualifying individual income tax",
                        elig.other_state
                    ),
                    vec![
                        "wv.ostc.other_state".into(),
                        "wv.other_state_credit_claimed".into(),
                    ],
                    Some(C_SCH_E.into()),
                );
            }
            if elig.reciprocal_wage {
                ctx.emit_error(
                    format!(
                        "West Virginia has a 5-state wage reciprocity agreement with {} (KY, MD, OH, PA, VA); Schedule E is barred for wage/unemployment income unless wv.ostc.non_wage_income is true (or wv.ostc.pa_va_statutory_resident for PA/VA)",
                        elig.other_state
                    ),
                    vec![
                        "wv.ostc.other_state".into(),
                        "wv.other_state_credit_claimed".into(),
                    ],
                    Some(C_SCH_E.into()),
                );
            }
            if elig.is_blocked() {
                return Money::ZERO;
            }
            ctx.get_money("wv.sch_e.l1")
                .min(ctx.get_money("wv.sch_e.l2"))
                .min(ctx.get_money("wv.sch_e.l5"))
                .min(ctx.get_money("wv.sch_e.l8"))
                .min(ctx.get_money("wv.sch_e.l9"))
                .non_negative()
        },
    )?;

    money_node(
        g,
        "wv.f_it140.l9",
        "Credits from Tax Credit Recap Schedule",
        "min(wv.f_it140.l8, wv.sch_e.l10 + wv.ftc1.l8)",
        C_IT140,
        &["wv.f_it140.l8", "wv.sch_e.l10", "wv.ftc1.l8"],
        |ctx| {
            (ctx.get_money("wv.sch_e.l10") + ctx.get_money("wv.ftc1.l8"))
                .min(ctx.get_money("wv.f_it140.l8"))
                .non_negative()
        },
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
        "West Virginia Tier 2 scope boundary check",
        "Validates residency enum and emits Unsupported for DD Form 2058 military non-domicile, MFJ mixed residency, SCTC-A, HEPTC-1, Schedule UT, other RECAP credits, unclassified tax-exempt interest, or wv.unsupported.*",
        C_SCOPE,
        &[
            "wv.residency",
            "wv.nr.active_military_non_domicile",
            "wv.nr.joint_mixed_residency",
            "wv.sctc_claimed",
            "wv.heptc_claimed",
            "wv.use_tax_applicable",
            "wv.other_recap_credits_claimed",
            "wv.sch_m.non_wv_muni_interest",
            "us.1099-int.*.box8",
            "wv.unsupported.*",
        ],
        |ctx| {
            if let Some(res) = ctx.get_str("wv.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res.trim(),
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                ctx.emit_unsupported(
                    format!("Unrecognized West Virginia residency {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                    vec!["wv.residency".into()],
                    Some(C_SCH_A.into()),
                );
            }

            if ctx.get_bool("wv.nr.active_military_non_domicile") {
                ctx.emit_unsupported(
                    "West Virginia Schedule A Part II Box 6 active-duty military non-domicile claim (DD Form 2058) is outside Tier 2 scope",
                    vec!["wv.nr.active_military_non_domicile".into()],
                    Some(C_SCH_A.into()),
                );
            }

            if ctx.get_bool("wv.nr.joint_mixed_residency") {
                ctx.emit_unsupported(
                    "West Virginia married filing jointly mixed-residency returns cannot file a single combined Schedule A and are outside Tier 2 scope",
                    vec!["wv.nr.joint_mixed_residency".into()],
                    Some(C_SCH_A.into()),
                );
            }

            if ctx.get_bool("wv.sctc_claimed") {
                ctx.emit_unsupported(
                    "West Virginia Senior Citizen Tax Credit (Schedule SCTC-A) is outside Tier 1 scope",
                    vec!["wv.sctc".into()],
                    Some("wv-tax.i_it140.2025 pp.25, 34 baseline".into()),
                );
            }

            if ctx.get_bool("wv.heptc_claimed") {
                ctx.emit_unsupported(
                    "West Virginia Homestead Excess Property Tax Credit (Schedule HEPTC-1) is outside Tier 1 scope",
                    vec!["wv.heptc1".into()],
                    Some("wv-tax.heptc1.2025; wv-tax.i_it140.2025 p.25 baseline".into()),
                );
            }

            if ctx.get_bool("wv.use_tax_applicable") {
                ctx.emit_unsupported(
                    "West Virginia Purchaser's Use Tax (Schedule UT) is outside Tier 1 scope",
                    vec!["wv.schedule_ut".into()],
                    Some("wv-tax.i_it140.2025 pp.25, 43 baseline".into()),
                );
            }

            if ctx.get_bool("wv.other_recap_credits_claimed") {
                ctx.emit_unsupported(
                    "Other West Virginia RECAP or property-tax credits are outside Tier 1 scope",
                    vec!["wv.recap_credits".into()],
                    Some("wv-tax.i_it140.2025 pp.5, 25 baseline".into()),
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

            for (key, val) in ctx.query("wv.unsupported.*") {
                if is_active_unsupported(val) {
                    ctx.emit_unsupported(
                        format!("{key} is outside supported West Virginia Tier 1 scope"),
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

    #[test]
    fn params_load_and_verify_sb392_and_2026_fpl() {
        let p = Params::load();
        assert_eq!(p.regime.regime, "progressive");
        assert!(p.regime.filing_required);
        assert_eq!(
            p.tax_brackets.single[0].rate,
            Rate::percent("2.11").unwrap()
        );
        assert_eq!(
            p.tax_brackets.single[4].rate,
            Rate::percent("4.58").unwrap()
        );
        assert_eq!(p.tax_brackets.mfs[4].over, Money::from_dollars(30_000));
        assert_eq!(
            p.social_security.subtraction_rate,
            Rate::percent("100").unwrap()
        );
        assert_eq!(
            p.retirement_and_senior.senior_born_on_or_before,
            "1961-12-31"
        );
        assert_eq!(
            p.family_tax_credit.table1_base_1,
            Money::from_dollars(15_960)
        );
        assert_eq!(
            p.family_tax_credit.table1_base_step,
            Money::from_dollars(5_680)
        );
        assert_eq!(
            p.family_tax_credit.table2_base_1,
            Money::from_dollars(7_980)
        );
        assert_eq!(
            p.family_tax_credit.table2_base_step,
            Money::from_dollars(2_840)
        );

        let bad = PARAMS_TOML.replace("per_exemption", "bad_field");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_sb392_100pct_ss_and_ftc1() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("wv.f_it140", &Graph::new()), Some(false));

        let p = Params::load();
        // Worked Example 1: Single, $50,000 taxable -> $1,106.50 + 4.22% * $10,000 = $1,528.50 -> $1,529
        assert_eq!(
            eval_brackets(
                Money::from_dollars(50_000),
                p.tax_brackets.get(FilingStatus::Single)
            )
            .round_dollars(),
            Money::from_dollars(1_529)
        );
        // Worked Example 2: MFS Schedule II, $25,000 taxable -> $553.25 + 4.22% * $5,000 = $764.25 -> $764
        assert_eq!(
            eval_brackets(
                Money::from_dollars(25_000),
                p.tax_brackets.get(FilingStatus::Mfs)
            )
            .round_dollars(),
            Money::from_dollars(764)
        );

        // Worked Example 3: MFJ High-FAGI ($130k) Senior (dob 1961-05-01) -> 100% SS ($30k) + SP $8k
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 5, 1)));
        g.set_value("us.spouse.dob", Value::Date(Date::new(1961, 5, 1)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(130_000)));
        g.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(30_000)));
        g.set_value("us.ssa-1099.0.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.ssa-1099.0.box5",
            Value::Money(Money::from_dollars(35_294)),
        );
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(90_000)),
        );
        g.set_value("us.1099-r.1.owner", Value::Text("spouse".into()));
        g.set_value(
            "us.1099-r.1.box2a",
            Value::Money(Money::from_dollars(10_000)),
        );

        assert_eq!(
            g.get_value("wv.sch_m.l34").as_money(),
            Some(Money::from_dollars(30_000))
        );
        assert_eq!(
            g.get_value("wv.sch_m.l47").as_money(),
            Some(Money::from_dollars(8_000))
        );
        assert_eq!(
            g.get_value("wv.f_it140.l4").as_money(),
            Some(Money::from_dollars(92_000))
        );
        assert_eq!(
            g.get_value("wv.f_it140.l7").as_money(),
            Some(Money::from_dollars(88_000))
        );
        assert_eq!(
            g.get_value("wv.f_it140.l8").as_money(),
            Some(Money::from_dollars(3_233))
        );

        // DOB boundary: 1961-12-31 eligible vs 1962-01-01 ineligible
        g.set_value("us.spouse.dob", Value::Date(Date::new(1961, 12, 31)));
        assert_eq!(
            g.get_value("wv.sch_m.l47").as_money(),
            Some(Money::from_dollars(8_000))
        );
        g.set_value("us.spouse.dob", Value::Date(Date::new(1962, 1, 1)));
        assert_eq!(g.get_value("wv.sch_m.l47").as_money(), Some(Money::ZERO));

        // Worked Example 4: MFJ FTC-1 with 2026 FPL ($27,320 for n=3, $28k FAGI -> 70%)
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(28_000)));
        g2.set_value("us.dependents.count", Value::Integer(1));
        assert_eq!(
            g2.get_value("wv.f_it140.l8").as_money(),
            Some(Money::from_dollars(548))
        );
        assert_eq!(
            g2.get_value("wv.ftc1.l8").as_money(),
            Some(Money::from_dollars(384))
        );
        assert_eq!(
            g2.get_value("wv.f_it140.l10").as_money(),
            Some(Money::from_dollars(164))
        );

        let _ = Diagnostic::info("", vec![], None);
        let _ = Severity::Info;
        let _ = Scenario::from_toml_str("");
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_wv_graph() -> Graph {
        crate::cached_fed_state_graph("wv", module().as_ref()).0
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("wv", module().as_ref());
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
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
            let val = graph.get_value(line_id);
            if let Value::Integer(actual) = val {
                let expected_int: i64 = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad int {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    *actual, expected_int,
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
    fn fixtures_tier1_and_tier2_all_pass() {
        for fixture in [
            include_str!("../../../fixtures/states/2026/wv/wv-single-w2.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-mfs-w2.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-mfj-senior-100pct-ss.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-mfj-ftc1-2026.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-senior-ineligible-boundary.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-resident-ostc-ny.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-part-year-schedule-a-e.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-nonresident-schedule-a.toml"),
            include_str!("../../../fixtures/states/2026/wv/wv-nonresident-reciprocity-oh.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(fixture);
            assert!(
                !diags
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
                "unexpected error/unsupported in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    #[test]
    fn phase2_worked_examples_and_exact_uncapped_rate_assertions() {
        // Worked Example 1: WV Nonresident (zero WV source, TX W-2 $100,000)
        let mut g1 = setup_wv_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("wv.residency", Value::Enum("nonresident".into()));
        g1.set_value("wv.nr.domicile_state", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("wv.f_it140.l7").as_money(), Some(d(98_000)));
        assert_eq!(g1.get_value("wv.sch_a.part1.l1").as_money(), Some(d(3_691)));
        assert_eq!(g1.get_value("wv.sch_a.l26").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(g1.get_value("wv.f_it140.l8").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("wv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: WV Nonresident (OH Reciprocity / Special Nonresident, $60k WV W-2, $2,400 WH)
        let mut g2 = setup_wv_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("wv.residency", Value::Enum("nonresident".into()));
        g2.set_value("wv.nr.domicile_state", Value::Text("OH".into()));
        g2.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("WV".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(2_400)));
        assert_eq!(g2.get_value("wv.f_it140.l7").as_money(), Some(d(58_000)));
        assert_eq!(g2.get_value("wv.sch_a.l26").as_money(), Some(Money::ZERO));
        assert_eq!(
            g2.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(g2.get_value("wv.f_it140.l8").as_money(), Some(Money::ZERO));
        assert_eq!(g2.get_value("wv.f_it140.l15").as_money(), Some(d(2_400)));
        assert_eq!(
            g2.get_value("wv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g2.get_value("wv.summary.refund_or_owed").as_money(),
            Some(d(2_400))
        );

        // Worked Example 3: WV Part-Year Resident ($40k WV + $60k TX)
        let mut g3 = setup_wv_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("wv.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g3.set_value("us.w2.0.box15", Value::Text("WV".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        assert_eq!(g3.get_value("wv.f_it140.l7").as_money(), Some(d(98_000)));
        assert_eq!(g3.get_value("wv.sch_a.part1.l1").as_money(), Some(d(3_691)));
        assert_eq!(g3.get_value("wv.sch_a.l26").as_money(), Some(d(40_000)));
        assert_eq!(
            g3.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g3.get_value("wv.f_it140.l8").as_money(), Some(d(1_476)));
        assert_eq!(
            g3.get_value("wv.summary.total_tax").as_money(),
            Some(d(1_476))
        );

        // Worked Example 4: WV Resident Schedule E (NY $40k, $3k paid)
        let mut g4 = setup_wv_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g4.set_value("us.w2.0.box15", Value::Text("WV".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g4.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g4.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g4.set_value("wv.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("wv.ostc.other_state", Value::Text("NY".into()));
        g4.set_value("wv.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("wv.ostc.tax_paid", Value::Money(d(3_000)));
        assert_eq!(
            g4.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::ONE)
        );
        assert_eq!(g4.get_value("wv.f_it140.l7").as_money(), Some(d(98_000)));
        assert_eq!(g4.get_value("wv.f_it140.l8").as_money(), Some(d(3_691)));
        assert_eq!(g4.get_value("wv.sch_e.l5").as_money(), Some(d(1_476)));
        assert_eq!(g4.get_value("wv.sch_e.l6").as_money(), Some(d(58_000)));
        assert_eq!(g4.get_value("wv.sch_e.l7").as_money(), Some(d(1_866)));
        assert_eq!(g4.get_value("wv.sch_e.l8").as_money(), Some(d(1_825)));
        assert_eq!(g4.get_value("wv.sch_e.l10").as_money(), Some(d(1_476)));
        assert_eq!(g4.get_value("wv.f_it140.l9").as_money(), Some(d(1_476)));
        assert_eq!(
            g4.get_value("wv.summary.total_tax").as_money(),
            Some(d(2_215))
        );

        // Uncapped 4-decimal ratio (> 1.0000 when WV income > positive FAGI) and negative FAGI Unsupported
        let mut gu = setup_wv_graph();
        gu.set_value("us.filing_status", Value::Enum("single".into()));
        gu.set_value("wv.residency", Value::Enum("nonresident".into()));
        gu.set_value("wv.nr.domicile_state", Value::Text("TX".into()));
        gu.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        gu.set_value("wv.sch_a.wv_wages", Value::Money(d(50_000)));
        // Tentative tax on $38,000 TI: $211 + $421.50 + 3.16% * $13,000 = $1,043.30 -> $1,043
        // Uncapped ratio = 50,000 / 40,000 = 1.2500 -> $1,043 * 1.2500 = $1,303.75 -> $1,304
        assert_eq!(
            gu.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::decimal("1.2500").unwrap())
        );
        assert_eq!(gu.get_value("wv.sch_a.part1.l1").as_money(), Some(d(1_043)));
        assert_eq!(gu.get_value("wv.sch_a.part1.l4").as_money(), Some(d(1_304)));
        assert_eq!(gu.get_value("wv.f_it140.l8").as_money(), Some(d(1_304)));
        assert!(
            !gu.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Rounding 4-decimal ratio: 20,000 / 30,000 = 0.6667
        gu.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        gu.set_value("wv.sch_a.wv_wages", Value::Money(d(20_000)));
        assert_eq!(
            gu.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::decimal("0.6667").unwrap())
        );

        // Positive WV income with zero/negative FAGI emits Unsupported wv.sch_a.negative_fagi and ratio 1.0000
        gu.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(
            gu.get_value("wv.sch_a.part1.ratio").as_rate(),
            Some(Rate::ONE)
        );
        assert!(gu.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "wv.sch_a.negative_fagi")
        }));
    }

    #[test]
    fn schedule_a_unprorated_exemptions_low_income_and_ftc1() {
        // Low-income exclusion ($10,000 FAGI cap, unprorated) + unprorated $2,000 exemption
        let mut g = setup_wv_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("wv.residency", Value::Enum("nonresident".into()));
        g.set_value("wv.nr.domicile_state", Value::Text("TX".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(5_000)));
        g.set_value("us.w2.0.box15", Value::Text("WV".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(5_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(4_000)));
        g.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(4_000)));
        assert_eq!(g.get_value("wv.f_it140.l5").as_money(), Some(d(9_000)));
        assert_eq!(g.get_value("wv.f_it140.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("wv.f_it140.l8").as_money(), Some(Money::ZERO));

        // Unprorated FTC-1 on apportioned IT-140 Line 8:
        // MFJ with 1 dependent (n=3), $28,000 worldwide FAGI (70% FTC-1), 50% WV-source ($14k WV / $28k total)
        let mut g2 = setup_wv_graph();
        g2.set_value("us.filing_status", Value::Enum("mfj".into()));
        g2.set_value("wv.residency", Value::Enum("part_year_resident".into()));
        g2.set_value("wv.dependents.count", Value::Integer(1));
        g2.set_value("us.w2.0.box1", Value::Money(d(14_000)));
        g2.set_value("us.w2.0.box15", Value::Text("WV".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(14_000)));
        g2.set_value("us.w2.1.box1", Value::Money(d(14_000)));
        g2.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(14_000)));
        // Everywhere TI = $22,000 -> tentative = $211 + 2.81% * $12,000 = $548.20 -> $548
        // Apportioned IT-140 Line 8 = $548 * 0.5000 = $274
        // FTC-1 (70% of $274) = $191.80 -> $192 -> net tax = $274 - $192 = $82
        assert_eq!(g2.get_value("wv.sch_a.part1.l1").as_money(), Some(d(548)));
        assert_eq!(g2.get_value("wv.f_it140.l8").as_money(), Some(d(274)));
        assert_eq!(g2.get_value("wv.ftc1.l8").as_money(), Some(d(192)));
        assert_eq!(g2.get_value("wv.f_it140.l10").as_money(), Some(d(82)));

        // Schedule A Line 25: defaults to wv.sch_m.l52 for PY, overrides cleanly, and is $0 for NR
        g2.set_value("wv.sch_m.non_wv_muni_interest", Value::Money(d(1_200)));
        assert_eq!(g2.get_value("wv.sch_a.l25").as_money(), Some(d(1_200)));
        g2.set_value("wv.sch_a.wv_exempt_fed_additions", Value::Money(d(500)));
        assert_eq!(g2.get_value("wv.sch_a.l25").as_money(), Some(d(500)));
        g2.set_value("wv.residency", Value::Enum("nonresident".into()));
        assert_eq!(g2.get_value("wv.sch_a.l25").as_money(), Some(Money::ZERO));
    }

    #[test]
    fn reciprocity_all_5_states_183_day_override_and_special_nonresident() {
        for dom in ["KY", "MD", "OH", "PA", "VA"] {
            let mut g = setup_wv_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("wv.residency", Value::Enum("nonresident".into()));
            g.set_value("wv.nr.domicile_state", Value::Text(dom.into()));
            g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
            g.set_value("us.w2.0.box15", Value::Text("WV".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
            g.set_value("us.w2.0.box17", Value::Money(d(2_400)));
            assert_eq!(
                g.get_value("wv.sch_a.l24").as_money(),
                Some(Money::ZERO),
                "5-state reciprocity should exempt WV wages for {dom}"
            );
            assert_eq!(g.get_value("wv.f_it140.l8").as_money(), Some(Money::ZERO));
            assert_eq!(
                g.get_value("wv.summary.refund_or_owed").as_money(),
                Some(d(2_400))
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
                "unexpected blocker for reciprocal {dom}"
            );

            // > 183 days physical presence in WV negates reciprocity
            g.set_value("wv.nr.more_than_183_days", Value::Bool(true));
            assert_eq!(
                g.get_value("wv.sch_a.l24").as_money(),
                Some(d(60_000)),
                "> 183 days should negate reciprocity for {dom}"
            );
            // $58,000 TI -> $1,106.50 + 4.22% * $18,000 = $1,866.10 -> $1,866
            assert_eq!(g.get_value("wv.f_it140.l8").as_money(), Some(d(1_866)));
            assert_eq!(
                g.get_value("wv.summary.refund_or_owed").as_money(),
                Some(d(534))
            );
            if matches!(dom, "PA" | "VA") {
                assert!(
                    g.get_diagnostics()
                        .iter()
                        .any(|diag| diag.severity == Severity::Warning),
                    "PA/VA > 183 days should emit non-blocking statutory-residency Warning"
                );
            }

            // Reciprocal NR with non-wage WV income files Schedule A Part I with $0 wages in Col C
            g.set_value("wv.nr.more_than_183_days", Value::Bool(false));
            g.set_value("wv.sch_a.wv_other_income", Value::Money(d(15_000)));
            // Need worldwide income to cover $15k non-wage WV income cleanly
            g.set_value("us.f1040.l11b", Value::Money(d(75_000)));
            assert_eq!(g.get_value("wv.sch_a.l24").as_money(), Some(d(15_000)));
            assert_eq!(
                g.get_value("wv.sch_a.part1.ratio").as_rate(),
                Some(Rate::decimal("0.2000").unwrap())
            );
        }
    }

    #[test]
    fn schedule_e_guards_part_year_ftc1_and_reciprocity_exceptions() {
        let mut g = setup_wv_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("wv.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("wv.sch_a.wv_wages", Value::Money(d(70_000)));
        g.set_value("wv.other_state_credit_claimed", Value::Bool(true));
        g.set_value("wv.ostc.other_state", Value::Text("NY".into()));
        g.set_value("wv.ostc.qualifying_income", Value::Money(d(30_000)));
        g.set_value("wv.ostc.tax_paid", Value::Money(d(2_000)));
        // Part-year Schedule E is allowed
        assert_eq!(g.get_value("wv.sch_e.l10").as_money(), Some(d(1_107)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Nonresident claiming Schedule E emits Error + $0
        g.set_value("wv.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("wv.sch_e.l10").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "wv.other_state_credit_claimed")
        }));

        // Full-year resident with all 5 reciprocal states (KY, MD, OH, PA, VA)
        g.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g.set_value("wv.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("wv.ostc.tax_paid", Value::Money(d(3_000)));
        for st in ["KY", "MD", "OH", "PA", "VA"] {
            g.set_value("wv.ostc.non_wage_income", Value::Bool(false));
            g.set_value("wv.ostc.pa_va_statutory_resident", Value::Bool(false));
            g.set_value("wv.ostc.other_state", Value::Text(st.into()));
            assert_eq!(
                g.get_value("wv.sch_e.l10").as_money(),
                Some(Money::ZERO),
                "reciprocal wage OSTC should be barred for {st}"
            );
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "wv.ostc.other_state")
            }));

            // Non-wage income permits Schedule E for all 5 reciprocal states
            g.set_value("wv.ostc.non_wage_income", Value::Bool(true));
            assert_eq!(
                g.get_value("wv.sch_e.l10").as_money(),
                Some(d(1_476)),
                "non-wage OSTC should be allowed for {st}"
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );

            // PA/VA > 183-day statutory residency exception permits Schedule E ONLY for PA & VA
            g.set_value("wv.ostc.non_wage_income", Value::Bool(false));
            g.set_value("wv.ostc.pa_va_statutory_resident", Value::Bool(true));
            let expected = if matches!(st, "PA" | "VA") {
                d(1_476)
            } else {
                Money::ZERO
            };
            assert_eq!(
                g.get_value("wv.sch_e.l10").as_money(),
                Some(expected),
                "pa_va_statutory_resident should apply only to PA/VA, got wrong result for {st}"
            );
        }

        // Local/foreign & no-tax states emit Error + $0
        g.set_value("wv.ostc.pa_va_statutory_resident", Value::Bool(false));
        g.set_value("wv.ostc.other_state", Value::Text("FOREIGN".into()));
        assert_eq!(g.get_value("wv.sch_e.l10").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        g.set_value("wv.ostc.other_state", Value::Text("NY".into()));
        g.set_value("wv.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("wv.sch_e.l10").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "wv.ostc.is_local_or_foreign")
        }));

        g.set_value("wv.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("wv.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("wv.sch_e.l10").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "wv.ostc.other_state")
        }));

        // Schedule E Line 9 RECAP residual cap: FTC-1 reduces l9 = l2 - ftc1.l8
        let mut g_recap = setup_wv_graph();
        g_recap.set_value("us.filing_status", Value::Enum("mfj".into()));
        g_recap.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g_recap.set_value("wv.dependents.count", Value::Integer(1));
        g_recap.set_value("us.f1040.l11b", Value::Money(d(28_000)));
        g_recap.set_value("wv.other_state_credit_claimed", Value::Bool(true));
        g_recap.set_value("wv.ostc.other_state", Value::Text("NY".into()));
        g_recap.set_value("wv.ostc.qualifying_income", Value::Money(d(20_000)));
        g_recap.set_value("wv.ostc.tax_paid", Value::Money(d(1_000)));
        // IT-140 Line 8 = $548, FTC-1 = $384 -> l9 = $164 -> sch_e.l10 <= $164, IT-140 Line 9 = $548
        assert_eq!(g_recap.get_value("wv.sch_e.l9").as_money(), Some(d(164)));
        assert_eq!(g_recap.get_value("wv.sch_e.l10").as_money(), Some(d(164)));
        assert_eq!(g_recap.get_value("wv.f_it140.l9").as_money(), Some(d(548)));
        assert_eq!(
            g_recap.get_value("wv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn scope_gates_and_forms_metadata_tier2() {
        let m = module();
        let forms = m.forms();
        let form_ids: Vec<&str> = forms.iter().map(|f| f.id.as_str()).collect();
        for expected_form in ["wv.f_it140", "wv.sch_a", "wv.sch_e", "wv.sch_m", "wv.ftc1"] {
            assert!(
                form_ids.contains(&expected_form),
                "missing form {expected_form} in {form_ids:?}"
            );
        }

        let mut g = setup_wv_graph();
        g.set_value("wv.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("wv.nr.active_military_non_domicile", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "wv.nr.active_military_non_domicile")
        }));
        g.set_value("wv.nr.active_military_non_domicile", Value::Bool(false));

        g.set_value("wv.nr.joint_mixed_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "wv.nr.joint_mixed_residency")
        }));
        g.set_value("wv.nr.joint_mixed_residency", Value::Bool(false));

        for (fact, diag_id) in [
            ("wv.sctc_claimed", "wv.sctc"),
            ("wv.heptc_claimed", "wv.heptc1"),
            ("wv.use_tax_applicable", "wv.schedule_ut"),
            ("wv.other_recap_credits_claimed", "wv.recap_credits"),
            ("wv.unsupported.custom", "wv.unsupported.custom"),
        ] {
            g.set_value(fact, Value::Bool(true));
            assert!(
                g.get_diagnostics().iter().any(|d| {
                    d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == diag_id)
                }),
                "expected Unsupported {diag_id} for {fact}"
            );
            g.set_value(fact, Value::Bool(false));
        }
    }

    #[test]
    fn interview_registers_nonresident_and_ostc_topics_and_conditions() {
        let mut reg = InterviewRegistry::new();
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut reg);

        // Full-year resident without OSTC hides NR and conditional OSTC questions
        g.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        let fy_page = reg.get_page(Some("wv"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"wv.nr.domicile_state"));
        assert!(!fy_facts.contains(&"wv.sch_a.wv_wages"));
        assert!(!fy_facts.contains(&"wv.sch_a.wv_exempt_fed_additions"));
        assert!(!fy_facts.contains(&"wv.ostc.non_wage_income"));

        // Nonresident shows NR + PY/NR questions under state_nonresident topic (but not PY-only Line 25 override)
        g.set_value("wv.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("wv"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"wv.nr.domicile_state"));
        assert!(nr_facts.contains(&"wv.nr.more_than_183_days"));
        assert!(nr_facts.contains(&"wv.nr.active_military_non_domicile"));
        assert!(nr_facts.contains(&"wv.nr.joint_mixed_residency"));
        assert!(nr_facts.contains(&"wv.sch_a.wv_wages"));
        assert!(nr_facts.contains(&"wv.sch_a.wv_other_income"));
        assert!(!nr_facts.contains(&"wv.sch_a.wv_exempt_fed_additions"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "wv.nr.domicile_state"
                    | "wv.nr.more_than_183_days"
                    | "wv.nr.active_military_non_domicile"
                    | "wv.nr.joint_mixed_residency"
                    | "wv.sch_a.wv_wages"
                    | "wv.sch_a.wv_other_income"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        // Part-year resident reveals wv.sch_a.wv_exempt_fed_additions under state_nonresident
        g.set_value("wv.residency", Value::Enum("part_year_resident".into()));
        let py_page = reg.get_page(Some("wv"), &g).unwrap();
        let py_facts: Vec<&str> = py_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(py_facts.contains(&"wv.sch_a.wv_exempt_fed_additions"));

        // OSTC claimed reveals OSTC conditional questions under state_credits topic
        g.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        g.set_value("wv.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("wv"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"wv.ostc.other_state"));
        assert!(ostc_facts.contains(&"wv.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"wv.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"wv.ostc.non_wage_income"));
        assert!(ostc_facts.contains(&"wv.ostc.pa_va_statutory_resident"));
        assert!(ostc_facts.contains(&"wv.ostc.is_local_or_foreign"));
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("wv.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn tier2_pynr_and_ostc_invariants_and_incremental_parity() {
        fn assert_cold_parity(live: &Graph, label: &str) {
            let mut cold = live.clone();
            cold.recompute_all();
            let node_ids: Vec<String> = live
                .derived_defs()
                .keys()
                .filter(|id| id.starts_with("wv."))
                .cloned()
                .collect();
            for id in node_ids {
                assert_eq!(
                    live.get_value(&id),
                    cold.get_value(&id),
                    "incremental vs cold parity mismatch on {id} ({label})"
                );
            }
        }

        // 1. Zero-source nonresident
        let mut nr_zero = setup_wv_graph();
        nr_zero.set_value("us.filing_status", Value::Enum("single".into()));
        nr_zero.set_value("wv.residency", Value::Enum("nonresident".into()));
        nr_zero.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        nr_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        nr_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            nr_zero.get_value("wv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !nr_zero
                .get_diagnostics()
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        // 2. Full-year resident baseline ($100k WV W-2)
        let mut live = setup_wv_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("WV".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));
        assert_cold_parity(&live, "full-year baseline 100k");
        let resident_tax = live.get_value("wv.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        // 3. Toggle to full-source nonresident -> 0 < nr_full_tax <= resident_tax
        live.set_value("wv.residency", Value::Enum("nonresident".into()));
        assert_cold_parity(&live, "full-source nonresident 100k");
        let nr_full_tax = live.get_value("wv.summary.total_tax").as_money().unwrap();
        assert!(nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax);

        // 4. Toggle to part-year resident
        live.set_value("wv.residency", Value::Enum("part_year_resident".into()));
        assert_cold_parity(&live, "part-year transition");

        // 5. Toggle back to full-year resident + OSTC ($40k NY, $3k paid)
        live.set_value("wv.residency", Value::Enum("full_year_resident".into()));
        live.set_value("wv.other_state_credit_claimed", Value::Bool(true));
        live.set_value("wv.ostc.other_state", Value::Text("NY".into()));
        live.set_value("wv.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("wv.ostc.tax_paid", Value::Money(d(3_000)));
        assert_cold_parity(&live, "resident ostc NY");
        let net_with_ostc = live.get_value("wv.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        // 6. Clear OSTC back off
        live.set_value("wv.other_state_credit_claimed", Value::Bool(false));
        assert_cold_parity(&live, "ostc cleared");
        assert_eq!(
            live.get_value("wv.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }
}
