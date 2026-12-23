//! Maryland TY2025 personal income tax module (`md` — Form 502, 502B, 502SU, 502CG, 502R).
//!
//! Implements Tier 1 full-year resident core for Maryland Form 502
//! (`StateTaxRegime::Progressive` with BRFA 2025 brackets up to 6.50%, 2% capital gains surtax,
//! flat $3,350/$6,700 standard deduction, Chart 10A exemptions with Worksheet 13C, Worksheet 13A
//! pension exclusion, Worksheet 13D two-income subtraction, State/Local EIC & Poverty Level
//! Credit, and all 24 Maryland county/Baltimore City local income taxes) per
//! `research/specs/2025/md/resident.md` and `params/md.toml`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim Maryland TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/md.toml");

const C_F502: &str = "md-comptroller.f502.2025; md-comptroller.resident_booklet.2025 pp.1-19";
const C_TAX: &str = "md-comptroller.f502.2025 Line 21; md-comptroller.resident_booklet.2025 pp.14, 26-33; md-comptroller.tax_alert_brfa.2025 p.2";
const C_SURTAX: &str = "md-comptroller.f502.2025 Lines 20a, 21b; md-comptroller.f502cg.2025; md-comptroller.tax_alert_brfa.2025 p.2; md-comptroller.tb58.2025";
const C_STD_DED: &str = "md-comptroller.f502.2025 Line 17; md-comptroller.resident_booklet.2025 p.13; md-comptroller.tax_alert_brfa.2025 p.3";
const C_EXEMPTIONS: &str = "md-comptroller.f502.2025 p.2; md-comptroller.f502b.2025; md-comptroller.resident_booklet.2025 pp.4-5, 10";
const C_SUBTRACTIONS: &str = "md-comptroller.f502.2025 Lines 8-15; md-comptroller.f502su.2025; md-comptroller.resident_booklet.2025 pp.6-13";
const C_CREDITS: &str = "md-comptroller.f502.2025 Lines 22-23, 29-30, 44; md-comptroller.resident_booklet.2025 pp.14-15, 18-19";
const C_LOCAL: &str = "md-comptroller.f502.2025 Line 28; md-comptroller.resident_booklet.2025 pp.ii, 17, 34-44; md-comptroller.tax_alert_brfa.2025 pp.1-2";
const C_PAYMENTS: &str =
    "md-comptroller.f502.2025 Lines 41-52; md-comptroller.resident_booklet.2025 pp.18-19";
const C_SCOPE: &str = "md-comptroller.f502.2025; md-comptroller.f505.2025; md-comptroller.f502cr.2025; md-comptroller.resident_booklet.2025";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
    Dependent,
}

impl FilingStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
            return Self::Dependent;
        }
        Self::federal_only(ctx)
    }

    fn federal_only(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hoh,
            Some("qss") => Self::Qss,
            _ => Self::Single,
        }
    }

    fn md_code(self) -> &'static str {
        match self {
            Self::Single => "1",
            Self::Mfj => "2",
            Self::Mfs => "3",
            Self::Hoh => "4",
            Self::Qss => "5",
            Self::Dependent => "6",
        }
    }

    fn is_joint_schedule(self) -> bool {
        matches!(self, Self::Mfj | Self::Hoh | Self::Qss)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatusBrackets {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl ByStatusBrackets {
    fn get(&self, status: FilingStatus) -> &[Bracket] {
        match status {
            FilingStatus::Single | FilingStatus::Dependent => &self.single,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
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
pub struct TaxTableParams {
    pub source: String,
    pub note: String,
    pub use_table_below: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsSurtaxParams {
    pub source: String,
    pub note: String,
    pub fagi_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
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
    pub dependent: Money,
}

impl StandardDeductionParams {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
            FilingStatus::Dependent => self.dependent,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionPhaseoutParams {
    pub source: String,
    pub note: String,
    pub fagi_threshold_general: Money,
    pub fagi_threshold_mfs: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub reduction_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub base_amount: Money,
    pub step1_amount: Money,
    pub step2_amount: Money,
    pub step3_amount: Money,
    pub age_65_or_blind: Money,
    pub age_65_born_on_or_before: String,
    pub phaseout_single_step1_over: Money,
    pub phaseout_single_step2_over: Money,
    pub phaseout_single_zero_over: Money,
    pub phaseout_joint_step1_over: Money,
    pub phaseout_joint_step2_over: Money,
    pub phaseout_joint_zero_over: Money,
}

impl ExemptionsParams {
    fn chart_10a(&self, status: FilingStatus, adj_fagi: Money) -> Money {
        let (s1, s2, s3) = if status.is_joint_schedule() {
            (
                self.phaseout_joint_step1_over,
                self.phaseout_joint_step2_over,
                self.phaseout_joint_zero_over,
            )
        } else {
            (
                self.phaseout_single_step1_over,
                self.phaseout_single_step2_over,
                self.phaseout_single_zero_over,
            )
        };
        if adj_fagi <= s1 {
            self.base_amount
        } else if adj_fagi <= s2 {
            self.step1_amount
        } else if adj_fagi <= s3 {
            self.step2_amount
        } else {
            self.step3_amount
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub note: String,
    pub pension_exclusion_max: Money,
    pub two_income_max: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EicAndPovertyCreditParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub state_eic_rate_standard: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub state_eic_refundable_rate_standard: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub state_eic_rate_no_child_unmarried: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub poverty_credit_rate: Rate,
    pub poverty_guideline_1: Money,
    pub poverty_guideline_2: Money,
    pub poverty_guideline_3: Money,
    pub poverty_guideline_4: Money,
    pub poverty_guideline_5: Money,
    pub poverty_guideline_6: Money,
    pub poverty_guideline_7: Money,
    pub poverty_guideline_8: Money,
    pub poverty_guideline_per_additional: Money,
}

impl EicAndPovertyCreditParams {
    fn poverty_guideline(&self, household_size: i64) -> Money {
        match household_size {
            ..=1 => self.poverty_guideline_1,
            2 => self.poverty_guideline_2,
            3 => self.poverty_guideline_3,
            4 => self.poverty_guideline_4,
            5 => self.poverty_guideline_5,
            6 => self.poverty_guideline_6,
            7 => self.poverty_guideline_7,
            8 => self.poverty_guideline_8,
            n => {
                let extra = n - 8;
                self.poverty_guideline_8
                    + Money::from_cents(
                        self.poverty_guideline_per_additional
                            .cents()
                            .saturating_mul(extra),
                    )
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalTaxRatesParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub allegany: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub baltimore_city: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub baltimore_county: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub calvert: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub caroline: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub carroll: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub cecil: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub charles: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub dorchester: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub garrett: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub harford: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub howard: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub kent: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub montgomery: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub prince_georges: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub queen_annes: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub st_marys: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub somerset: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub talbot: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub washington: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub wicomico: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub worcester: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub nonresident: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub anne_arundel_eic_rate_proxy: Rate,
}

impl LocalTaxRatesParams {
    fn flat_rate(&self, county: &str) -> Option<Rate> {
        match county {
            "allegany" => Some(self.allegany),
            "baltimore_city" => Some(self.baltimore_city),
            "baltimore_county" => Some(self.baltimore_county),
            "calvert" => Some(self.calvert),
            "caroline" => Some(self.caroline),
            "carroll" => Some(self.carroll),
            "cecil" => Some(self.cecil),
            "charles" => Some(self.charles),
            "dorchester" => Some(self.dorchester),
            "garrett" => Some(self.garrett),
            "harford" => Some(self.harford),
            "howard" => Some(self.howard),
            "kent" => Some(self.kent),
            "montgomery" => Some(self.montgomery),
            "prince_georges" => Some(self.prince_georges),
            "queen_annes" => Some(self.queen_annes),
            "st_marys" => Some(self.st_marys),
            "somerset" => Some(self.somerset),
            "talbot" => Some(self.talbot),
            "washington" => Some(self.washington),
            "wicomico" => Some(self.wicomico),
            "worcester" => Some(self.worcester),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MinimumFilingLevelsParams {
    pub source: String,
    pub under_65_single: Money,
    pub under_65_mfj: Money,
    pub under_65_mfs: Money,
    pub under_65_hoh: Money,
    pub under_65_qss: Money,
    pub age_65_single: Money,
    pub age_65_mfj_one: Money,
    pub age_65_mfj_both: Money,
    pub age_65_mfs: Money,
    pub age_65_hoh: Money,
    pub age_65_qss: Money,
}

/// Verified TY2025 Maryland tax parameters from `params/md.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub tax_brackets: ByStatusBrackets,
    pub tax_table: TaxTableParams,
    pub capital_gains_surtax: CapitalGainsSurtaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deduction_phaseout: ItemizedDeductionPhaseoutParams,
    pub exemptions: ExemptionsParams,
    pub subtractions: SubtractionsParams,
    pub eic_and_poverty_credit: EicAndPovertyCreditParams,
    pub local_tax_rates: LocalTaxRatesParams,
    pub local_tax_anne_arundel: ByStatusBrackets,
    pub local_tax_frederick: ByStatusBrackets,
    pub minimum_filing_levels: MinimumFilingLevelsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/md.toml"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CountyKind {
    Unset,
    Flat(Rate),
    AnneArundel,
    Frederick,
    Unrecognized,
}

fn classify_county(ctx: &EvalContext, p: &Params) -> CountyKind {
    let Some(raw) = ctx.get_str("md.county") else {
        return CountyKind::Unset;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return CountyKind::Unset;
    }
    let norm = trimmed.to_ascii_lowercase();
    if norm == "anne_arundel" {
        CountyKind::AnneArundel
    } else if norm == "frederick" {
        CountyKind::Frederick
    } else if let Some(rate) = p.local_tax_rates.flat_rate(&norm) {
        CountyKind::Flat(rate)
    } else {
        CountyKind::Unrecognized
    }
}

/// Maryland TY2025 [`StateModule`] (Form 502 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Maryland2025;

impl StateModule for Maryland2025 {
    fn state_code(&self) -> &str {
        "md"
    }

    fn display_name(&self) -> &str {
        "Maryland"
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
        Some("md.f502")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new("md.f502", "Form 502 — Maryland Resident Income Tax Return"),
            StateFormMeta::new("md.f502b", "Form 502B — Dependents' Information"),
            StateFormMeta::new("md.f502su", "Form 502SU — Subtractions from Income"),
            StateFormMeta::new("md.f502cg", "Form 502CG — Capital Gains Tax"),
            StateFormMeta::new("md.f502r", "Form 502R — Retirement Income"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("md.summary.total_tax".to_string()),
            refund_or_owed_line: Some("md.summary.refund_or_owed".to_string()),
            agi_line: Some("md.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f502" | "md.f502" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("md.f502.l47")
            .as_money()
            .unwrap_or(Money::ZERO);
        // md-comptroller.resident_booklet.2025 pp.21-22 (PDF pp.29-30) & md-comptroller.f502.2025 p.4
        let mailing_address = if due > Money::ZERO {
            vec![
                "Comptroller of Maryland".into(),
                "Payment Processing".into(),
                "PO Box 8888".into(),
                "Annapolis, MD 21401-8888".into(),
            ]
        } else {
            vec![
                "Comptroller of Maryland".into(),
                "Revenue Administration Division".into(),
                "110 Carroll Street".into(),
                "Annapolis, MD 21411-0001".into(),
            ]
        };
        let mut attachments = vec![
            "Attach Forms W-2, W-2G, and 1099 showing Maryland tax withheld to the front of Form 502.".into(),
            "Attach any required Maryland forms and schedules (except Form PV) after page 4 of Form 502.".into(),
            "Sign and date Form 502 page 4 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Attach check or money order payable to Comptroller of Maryland to Form PV and place on top of Form 502.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_md_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "md", "Maryland", C_F502, true);

        registry.register_question(
            QuestionDef::new(
                "md.county",
                QuestionKind::Choice,
                "md",
                "Maryland county or Baltimore City of residence on Dec. 31, 2025",
            )
            .with_choices(vec![
                Choice::new("allegany", "Allegany County (3.03%)"),
                Choice::new(
                    "anne_arundel",
                    "Anne Arundel County (2.70% / 2.94% / 3.20%)",
                ),
                Choice::new("baltimore_city", "Baltimore City (3.20%)"),
                Choice::new("baltimore_county", "Baltimore County (3.20%)"),
                Choice::new("calvert", "Calvert County (3.20%)"),
                Choice::new("caroline", "Caroline County (3.20%)"),
                Choice::new("carroll", "Carroll County (3.03%)"),
                Choice::new("cecil", "Cecil County (2.74%)"),
                Choice::new("charles", "Charles County (3.03%)"),
                Choice::new("dorchester", "Dorchester County (3.30%)"),
                Choice::new("frederick", "Frederick County (2.25%–3.20%)"),
                Choice::new("garrett", "Garrett County (2.65%)"),
                Choice::new("harford", "Harford County (3.06%)"),
                Choice::new("howard", "Howard County (3.20%)"),
                Choice::new("kent", "Kent County (3.20%)"),
                Choice::new("montgomery", "Montgomery County (3.20%)"),
                Choice::new("prince_georges", "Prince George's County (3.20%)"),
                Choice::new("queen_annes", "Queen Anne's County (3.20%)"),
                Choice::new("st_marys", "St. Mary's County (3.20%)"),
                Choice::new("somerset", "Somerset County (3.20%)"),
                Choice::new("talbot", "Talbot County (2.40%)"),
                Choice::new("washington", "Washington County (2.95%)"),
                Choice::new("wicomico", "Wicomico County (3.20%)"),
                Choice::new("worcester", "Worcester County (2.25%)"),
            ])
            .with_citation(C_LOCAL),
        );

        for (fact, kind, label, help, cite) in [
            (
                "md.use_standard_deduction",
                QuestionKind::Bool,
                "Elect Maryland standard deduction",
                "Elect flat Maryland standard deduction ($3,350/$6,700) even if itemizing on federal return (Instruction 16).",
                C_STD_DED,
            ),
            (
                "md.form502cr_claimed",
                QuestionKind::Bool,
                "Claiming credits on Maryland Form 502CR",
                "Claiming Form 502CR credits other than out-of-state tax credit.",
                C_SCOPE,
            ),
            (
                "md.adj.non_md_muni_interest",
                QuestionKind::Money,
                "Non-Maryland municipal or state bond interest",
                "Tax-exempt interest on obligations of states other than Maryland (Form 502 Line 2).",
                C_F502,
            ),
            (
                "md.sub.us_gov_dividend_income",
                QuestionKind::Money,
                "Qualifying U.S. government mutual-fund dividends/gains",
                "Qualifying U.S. government obligation dividends not already reported on Form 1099-INT/OID Box 3/8 (Form 502SU Line ab).",
                C_SUBTRACTIONS,
            ),
            (
                "md.pension_exclusion.taxpayer_qualifying_pension",
                QuestionKind::Money,
                "Taxpayer qualifying IRC 401(a)/403/457(b) pension (override)",
                "Optional override for taxpayer pension eligible for Worksheet 13A exclusion (excludes IRAs/Roth IRAs).",
                C_SUBTRACTIONS,
            ),
            (
                "md.pension_exclusion.spouse_qualifying_pension",
                QuestionKind::Money,
                "Spouse qualifying IRC 401(a)/403/457(b) pension (override)",
                "Optional override for spouse pension eligible for Worksheet 13A exclusion (excludes IRAs/Roth IRAs).",
                C_SUBTRACTIONS,
            ),
            (
                "md.taxpayer.is_totally_disabled",
                QuestionKind::Bool,
                "Taxpayer is totally and permanently disabled",
                "Used for Maryland Pension Exclusion (Worksheet 13A) if under age 65.",
                C_SUBTRACTIONS,
            ),
            (
                "md.spouse.is_totally_disabled",
                QuestionKind::Bool,
                "Spouse is totally and permanently disabled",
                "Used for Maryland Pension Exclusion (Worksheet 13A) if under age 65.",
                C_SUBTRACTIONS,
            ),
            (
                "md.f502cg.exempt_gains",
                QuestionKind::Money,
                "Form 502CG exempt capital gains (Lines 2–7)",
                "Exempt capital gains for the 2% surtax (primary residence <$1.5M, retirement assets, qualifying farming/easement/§179).",
                C_SURTAX,
            ),
            (
                "md.f502cg.net_capital_gain",
                QuestionKind::Money,
                "Form 502CG Line 1 net capital gain (override)",
                "Optional override for Form 502CG Line 1 net capital gain (defaults to max(0, us.f1040.l7a)).",
                C_SURTAX,
            ),
            (
                "md.spouse_net_income",
                QuestionKind::Money,
                "Spouse Maryland net income (Worksheet 13D override)",
                "Optional override for spouse Maryland net income on Two-Income Married Couple Subtraction (Line 14).",
                C_SUBTRACTIONS,
            ),
            (
                "md.dependents.count",
                QuestionKind::Count,
                "Number of Maryland dependents (Form 502B)",
                "Optional override for Form 502B dependent count; defaults to federal dependent count.",
                C_EXEMPTIONS,
            ),
            (
                "md.dependents.age_65_plus_count",
                QuestionKind::Count,
                "Number of dependents age 65 or older (Form 502B Box 5)",
                "Additional exemption count for dependents age 65 or older on Form 502B.",
                C_EXEMPTIONS,
            ),
            (
                "md.taxpayer.is_blind",
                QuestionKind::Bool,
                "Taxpayer is legally blind (Maryland override)",
                "Optional override for Form 502 Exemptions Box B ($1,000 blind exemption).",
                C_EXEMPTIONS,
            ),
            (
                "md.spouse.is_blind",
                QuestionKind::Bool,
                "Spouse is legally blind (Maryland override)",
                "Optional override for spouse Form 502 Exemptions Box B ($1,000 blind exemption).",
                C_EXEMPTIONS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "md", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Maryland TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Maryland2025)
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
    if !ctx.get("md.dependents.count").is_absent() {
        ctx.get_integer("md.dependents.count").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn is_age_65_plus(ctx: &EvalContext, dob_id: &str, p: &ExemptionsParams) -> bool {
    let cutoff: Date = p
        .age_65_born_on_or_before
        .parse()
        .expect("valid age_65 cutoff");
    ctx.get_date(dob_id).is_some_and(|dob| dob <= cutoff)
}

fn is_blind(ctx: &EvalContext, person: &str) -> bool {
    let md_id = format!("md.{person}.is_blind");
    if !ctx.get(&md_id).is_absent() {
        ctx.get_bool(&md_id)
    } else {
        let fed_line = format!("us.f1040.l12d.{person}.blind");
        if !ctx.get(&fed_line).is_absent() {
            ctx.get_bool(&fed_line)
        } else {
            ctx.get_bool(&format!("us.{person}.is_blind"))
        }
    }
}

fn earned_income(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.ws.std_ded_dep.earned_income").is_absent() {
        ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
            .non_negative()
    } else {
        ctx.get_money("us.f1040.l1z").non_negative()
    }
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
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
    for base in doc_bases(ctx, "1099-int") {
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

fn total_ss_rr_for_person(ctx: &EvalContext, person: &str) -> Money {
    let mut total = Money::ZERO;
    for kind in ["ssa-1099", "rrb-1099"] {
        for base in doc_bases(ctx, kind) {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if owner == person {
                total += ctx.get_money(&format!("{base}.box5")).non_negative();
            }
        }
    }
    total
}

fn qualifying_pension_for_person(ctx: &EvalContext, person: &str) -> Money {
    let override_id = format!("md.pension_exclusion.{person}_qualifying_pension");
    if !ctx.get(&override_id).is_absent() {
        return ctx.get_money(&override_id).non_negative();
    }
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner != person {
            continue;
        }
        if ctx.get_bool(&format!("{base}.box7.ira_sep_simple"))
            || ctx.get_bool(&format!("{base}.is_roth"))
        {
            continue;
        }
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
        if matches!(code, "1" | "2" | "7") {
            total += ctx.get_money(&format!("{base}.box2a")).non_negative();
        }
    }
    total
}

/// Computes Worksheet 13A Pension Exclusion `(taxpayer, spouse)`.
fn compute_pension_exclusion_per_spouse(ctx: &EvalContext, p: &Params) -> (Money, Money) {
    let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
    let max_excl = p.subtractions.pension_exclusion_max;

    let tp_65 = is_age_65_plus(ctx, "us.taxpayer.dob", &p.exemptions);
    let sp_65 = is_mfj && is_age_65_plus(ctx, "us.spouse.dob", &p.exemptions);
    let tp_dis = ctx.get_bool("md.taxpayer.is_totally_disabled");
    let sp_dis = is_mfj && ctx.get_bool("md.spouse.is_totally_disabled");

    let tp_elig = tp_65 || tp_dis || sp_dis;
    let sp_elig = is_mfj && (sp_65 || sp_dis || tp_dis);

    let tp_excl = if tp_elig {
        let cap = (max_excl - total_ss_rr_for_person(ctx, "taxpayer")).non_negative();
        qualifying_pension_for_person(ctx, "taxpayer")
            .min(cap)
            .round_dollars()
    } else {
        Money::ZERO
    };

    let sp_excl = if sp_elig {
        let cap = (max_excl - total_ss_rr_for_person(ctx, "spouse")).non_negative();
        qualifying_pension_for_person(ctx, "spouse")
            .min(cap)
            .round_dollars()
    } else {
        Money::ZERO
    };

    (tp_excl, sp_excl)
}

/// Computes MFJ Two-Income Subtraction (`Worksheet 13D`) and detects unattributed joint non-wage
/// income when `md.spouse_net_income` is absent.
fn compute_two_income_subtraction(
    ctx: &EvalContext,
    p: &Params,
    tp_pension_excl: Money,
    sp_pension_excl: Money,
) -> (Money, bool) {
    if FilingStatus::federal_only(ctx) != FilingStatus::Mfj {
        return (Money::ZERO, false);
    }

    let net_before_14 = (ctx.get_money("md.f502.l7")
        - ctx.get_money("md.f502.l8")
        - ctx.get_money("md.f502.l10a")
        - ctx.get_money("md.f502.l11")
        - ctx.get_money("md.f502.l13"))
    .non_negative();

    if !ctx.get("md.spouse_net_income").is_absent() {
        let net_sp = ctx.get_money("md.spouse_net_income").non_negative();
        let net_tp = (net_before_14 - net_sp).non_negative();
        let sub = net_tp
            .min(net_sp)
            .min(p.subtractions.two_income_max)
            .round_dollars();
        return (sub, false);
    }

    let mut tp_income = Money::ZERO;
    let mut sp_income = Money::ZERO;
    let mut ambiguous = false;

    let mut add_owner_amount = |base: &str, amt: Money| {
        if amt.is_zero() {
            return;
        }
        match ctx.get_str(&format!("{base}.owner")) {
            Some("spouse") => sp_income += amt,
            Some("taxpayer") | None => tp_income += amt,
            Some(_) => ambiguous = true,
        }
    };

    for base in doc_bases(ctx, "w2") {
        add_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-int") {
        // `box3` (U.S. Treasury interest) is subtracted on Form 502SU Line ab (`l13`).
        add_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-div") {
        let amt = ctx.get_money(&format!("{base}.box1a")) + ctx.get_money(&format!("{base}.box2a"));
        add_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "1099-oid") {
        let amt = ctx.get_money(&format!("{base}.box1")) + ctx.get_money(&format!("{base}.box2"));
        add_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "1099-r") {
        add_owner_amount(&base, ctx.get_money(&format!("{base}.box2a")));
    }
    for base in doc_bases(ctx, "1099-nec") {
        add_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }
    for base in doc_bases(ctx, "1099-misc") {
        let amt = ctx.get_money(&format!("{base}.box1"))
            + ctx.get_money(&format!("{base}.box2"))
            + ctx.get_money(&format!("{base}.box3"));
        add_owner_amount(&base, amt);
    }
    for base in doc_bases(ctx, "w2g") {
        add_owner_amount(&base, ctx.get_money(&format!("{base}.box1")));
    }

    let unattributed = !ctx.get_money("us.f1040.l7a").is_zero()
        || !ctx.get_money("us.f1040.l10").is_zero()
        || (ctx.get_money("us.f1040.l8") - ctx.get_money("us.sch1.l1")) != Money::ZERO;
    if unattributed {
        ambiguous = true;
    }

    let net_tp = (tp_income - tp_pension_excl).non_negative();
    let net_sp = (sp_income - sp_pension_excl).non_negative();
    let sub = net_tp
        .min(net_sp)
        .min(p.subtractions.two_income_max)
        .round_dollars();
    (sub, ambiguous)
}

/// Evaluates the 2025 Maryland Tax Table (`<$100,000`) or Tax Computation Worksheet Schedules I/II
/// (`>=$100,000`).
fn eval_md_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.tax_brackets.get(status);
    if taxable >= p.tax_table.use_table_below {
        return eval_brackets(taxable, brackets).round_dollars();
    }
    if taxable < Money::from_dollars(50) {
        return Money::ZERO;
    }
    if taxable < Money::from_dollars(75) {
        return Money::from_dollars(1);
    }
    if taxable < Money::from_dollars(100) {
        return Money::from_dollars(2);
    }
    let whole = taxable.truncate_dollars().whole_dollars().unwrap_or(0);
    let band_low = (whole / 50) * 50;
    let midpoint = Money::from_dollars(band_low + 25);
    eval_brackets(midpoint, brackets).round_dollars()
}

/// Evaluates Anne Arundel County progressive local tax (Tax Table `<$100k`, Worksheet 19D `>=$100k`).
fn eval_anne_arundel_tax(taxable: Money, status: FilingStatus, p: &Params) -> Money {
    if taxable <= Money::ZERO {
        return Money::ZERO;
    }
    let brackets = p.local_tax_anne_arundel.get(status);
    if taxable >= p.tax_table.use_table_below {
        return eval_brackets(taxable, brackets).round_dollars();
    }
    if taxable < Money::from_dollars(50) {
        return Money::from_dollars(1);
    }
    if taxable < Money::from_dollars(100) {
        return Money::from_dollars(2);
    }
    let whole = taxable.truncate_dollars().whole_dollars().unwrap_or(0);
    let band_low = (whole / 50) * 50;
    let midpoint = Money::from_dollars(band_low + 25);
    eval_brackets(midpoint, brackets).round_dollars()
}

/// Looks up Frederick County tiered local rate (`Local Tax Worksheet 19A`).
fn frederick_rate(taxable: Money, status: FilingStatus, p: &Params) -> Rate {
    let brackets = p.local_tax_frederick.get(status);
    let mut rate = brackets.first().map_or(Rate::ZERO, |b| b.rate);
    for b in brackets {
        if taxable > b.over {
            rate = b.rate;
        }
    }
    rate
}

fn effective_local_rate(
    ctx: &EvalContext,
    p: &Params,
    status: FilingStatus,
    taxable: Money,
) -> Rate {
    match classify_county(ctx, p) {
        CountyKind::Flat(rate) => rate,
        CountyKind::AnneArundel => p.local_tax_rates.anne_arundel_eic_rate_proxy,
        CountyKind::Frederick => frederick_rate(taxable, status, p),
        CountyKind::Unset | CountyKind::Unrecognized => Rate::ZERO,
    }
}

fn is_poverty_credit_eligible(ctx: &EvalContext, p: &Params) -> bool {
    let status = FilingStatus::from_ctx(ctx);
    if status == FilingStatus::Dependent {
        return false;
    }
    let earned = earned_income(ctx);
    if earned <= Money::ZERO {
        return false;
    }
    let household_size = 1 + i64::from(status == FilingStatus::Mfj) + dependent_count(ctx);
    let guideline = p.eic_and_poverty_credit.poverty_guideline(household_size);
    let income_test = ctx.get_money("md.f502.l7").max(earned);
    income_test < guideline
}

fn is_unmarried_no_child_eic(ctx: &EvalContext) -> bool {
    let status = FilingStatus::federal_only(ctx);
    !matches!(status, FilingStatus::Mfj | FilingStatus::Mfs)
        && ctx.get_integer("us.eic.qualifying_children") == 0
}

fn register_md_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    node(
        g,
        "md.f502.filing_status",
        "Maryland Form 502 filing status",
        "6 if dependent taxpayer; else 1 (single), 2 (mfj), 3 (mfs), 4 (hoh), 5 (qss)",
        C_F502,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |ctx| Value::Enum(FilingStatus::from_ctx(ctx).md_code().to_string()),
    )?;

    for (suffix, code, label) in [
        ("single", "1", "Single"),
        ("mfj", "2", "Married filing joint return"),
        ("mfs", "3", "Married filing separately"),
        ("hoh", "4", "Head of household"),
        ("qss", "5", "Qualifying surviving spouse"),
        ("dependent", "6", "Dependent taxpayer"),
    ] {
        node(
            g,
            format!("md.f502.l0.filing.{suffix}"),
            format!("Form 502 filing status checkbox: {label}"),
            format!("md.f502.filing_status == \"{code}\""),
            C_F502,
            &["md.f502.filing_status"],
            move |ctx| Value::Bool(ctx.get_str("md.f502.filing_status") == Some(code)),
        )?;
    }

    node(
        g,
        "md.f502.l17.standard",
        "Form 502 standard deduction method checkbox",
        "true in Tier 1",
        C_STD_DED,
        &[],
        |_ctx| Value::Bool(true),
    )?;

    node(
        g,
        "md.f502.l17.itemized",
        "Form 502 itemized deduction method checkbox",
        "false in Tier 1",
        C_STD_DED,
        &[],
        |_ctx| Value::Bool(false),
    )?;

    money_node(
        g,
        "md.f502.l1",
        "Federal adjusted gross income",
        "us.f1040.l11b if present, else us.f1040.l11a",
        C_F502,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| fed_agi(ctx).round_dollars(),
    )?;

    money_node(
        g,
        "md.f502.l2",
        "Tax-exempt non-MD state/local bond interest",
        "md.adj.non_md_muni_interest (default $0)",
        C_F502,
        &["md.adj.non_md_muni_interest"],
        |ctx| {
            ctx.get_money("md.adj.non_md_muni_interest")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "md.f502.l6",
        "Total additions",
        "md.f502.l2",
        C_F502,
        &["md.f502.l2"],
        |ctx| ctx.get_money("md.f502.l2"),
    )?;

    money_node(
        g,
        "md.f502.l7",
        "Total federal income + MD additions",
        "md.f502.l1 + md.f502.l6",
        C_F502,
        &["md.f502.l1", "md.f502.l6"],
        |ctx| ctx.get_money("md.f502.l1") + ctx.get_money("md.f502.l6"),
    )?;

    money_node(
        g,
        "md.f502.l8",
        "Taxable state/local tax refunds",
        "us.sch1.l1",
        C_SUBTRACTIONS,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "md.f502.l10a",
        "Pension exclusion (Worksheet 13A)",
        "Per eligible spouse (age 65+ or totally disabled): min(qualifying_pension, max(0, $41,200 - total_ss_rr))",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "md.taxpayer.is_totally_disabled",
            "md.spouse.is_totally_disabled",
            "md.pension_exclusion.taxpayer_qualifying_pension",
            "md.pension_exclusion.spouse_qualifying_pension",
            "us.1099-r.*.**",
            "us.ssa-1099.*.**",
            "us.rrb-1099.*.**",
        ],
        move |ctx| {
            let (tp, sp) = compute_pension_exclusion_per_spouse(ctx, p);
            tp + sp
        },
    )?;

    money_node(
        g,
        "md.f502.l11",
        "Taxable Social Security & RR benefits",
        "us.f1040.l6b",
        C_SUBTRACTIONS,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "md.f502su.ab",
        "Income from U.S. Government obligations",
        "sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + md.sub.us_gov_dividend_income",
        C_SUBTRACTIONS,
        &[
            "us.1099-int.*.**",
            "us.1099-oid.*.box8",
            "md.sub.us_gov_dividend_income",
        ],
        |ctx| {
            (sum_us_treasury_interest(ctx)
                + ctx.sum_money("us.1099-oid.*.box8")
                + ctx
                    .get_money("md.sub.us_gov_dividend_income")
                    .non_negative())
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "md.f502.l13",
        "Subtractions from Form 502SU",
        "md.f502su.ab",
        C_SUBTRACTIONS,
        &["md.f502su.ab"],
        |ctx| ctx.get_money("md.f502su.ab"),
    )?;

    let two_income_deps: &[&str] = &[
        "us.filing_status",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "md.taxpayer.is_totally_disabled",
        "md.spouse.is_totally_disabled",
        "md.pension_exclusion.taxpayer_qualifying_pension",
        "md.pension_exclusion.spouse_qualifying_pension",
        "md.spouse_net_income",
        "md.f502.l7",
        "md.f502.l8",
        "md.f502.l10a",
        "md.f502.l11",
        "md.f502.l13",
        "us.f1040.l7a",
        "us.f1040.l8",
        "us.f1040.l10",
        "us.sch1.l1",
        "us.w2.*.**",
        "us.1099-int.*.**",
        "us.1099-div.*.**",
        "us.1099-oid.*.**",
        "us.1099-r.*.**",
        "us.1099-nec.*.**",
        "us.1099-misc.*.**",
        "us.w2g.*.**",
        "us.ssa-1099.*.**",
        "us.rrb-1099.*.**",
    ];

    money_node(
        g,
        "md.f502.l14",
        "Two-income subtraction (Worksheet 13D)",
        "MFJ only: min($1,200, max(0, min(net_you, net_spouse)))",
        C_SUBTRACTIONS,
        two_income_deps,
        move |ctx| {
            let (tp_excl, sp_excl) = compute_pension_exclusion_per_spouse(ctx, p);
            compute_two_income_subtraction(ctx, p, tp_excl, sp_excl).0
        },
    )?;

    money_node(
        g,
        "md.f502.l15",
        "Total subtractions",
        "md.f502.l8 + md.f502.l10a + md.f502.l11 + md.f502.l13 + md.f502.l14",
        C_SUBTRACTIONS,
        &[
            "md.f502.l8",
            "md.f502.l10a",
            "md.f502.l11",
            "md.f502.l13",
            "md.f502.l14",
        ],
        |ctx| {
            ctx.get_money("md.f502.l8")
                + ctx.get_money("md.f502.l10a")
                + ctx.get_money("md.f502.l11")
                + ctx.get_money("md.f502.l13")
                + ctx.get_money("md.f502.l14")
        },
    )?;

    money_node(
        g,
        "md.f502.l16",
        "Maryland adjusted gross income (MAGI)",
        "md.f502.l7 - md.f502.l15",
        C_F502,
        &["md.f502.l7", "md.f502.l15"],
        |ctx| ctx.get_money("md.f502.l7") - ctx.get_money("md.f502.l15"),
    )?;

    money_node(
        g,
        "md.f502.l17",
        "Deduction amount (Standard Deduction)",
        "Flat BRFA 2025 standard deduction: $3,350 (single/mfs/dependent) or $6,700 (mfj/hoh/qss)",
        C_STD_DED,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        move |ctx| p.standard_deduction.for_status(FilingStatus::from_ctx(ctx)),
    )?;

    money_node(
        g,
        "md.f502.l18",
        "Net income",
        "md.f502.l16 - md.f502.l17",
        C_F502,
        &["md.f502.l16", "md.f502.l17"],
        |ctx| ctx.get_money("md.f502.l16") - ctx.get_money("md.f502.l17"),
    )?;

    money_node(
        g,
        "md.f502.l19.box_a",
        "Personal exemptions (Box A)",
        "$0 if FS 6; else (1 + (1 if FS 2)) * chart_10a(FAGI - md.f502su.ab)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "md.f502.l1",
            "md.f502su.ab",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if status == FilingStatus::Dependent {
                return Money::ZERO;
            }
            let adj_fagi =
                (ctx.get_money("md.f502.l1") - ctx.get_money("md.f502su.ab")).non_negative();
            let per = p.exemptions.chart_10a(status, adj_fagi);
            let count = 1 + i64::from(status == FilingStatus::Mfj);
            Money::from_cents(per.cents().saturating_mul(count))
        },
    )?;

    money_node(
        g,
        "md.f502.l19.box_b",
        "Age 65+ and blind exemptions (Box B)",
        "(taxpayer_65_plus + spouse_65_plus + taxpayer_blind + spouse_blind) * $1,000",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.f1040.l12d.taxpayer.blind",
            "us.f1040.l12d.spouse.blind",
            "md.taxpayer.is_blind",
            "md.spouse.is_blind",
        ],
        move |ctx| {
            let is_mfj = FilingStatus::federal_only(ctx) == FilingStatus::Mfj;
            let tp_65 = i64::from(is_age_65_plus(ctx, "us.taxpayer.dob", &p.exemptions));
            let tp_bl = i64::from(is_blind(ctx, "taxpayer"));
            let (sp_65, sp_bl) = if is_mfj {
                (
                    i64::from(is_age_65_plus(ctx, "us.spouse.dob", &p.exemptions)),
                    i64::from(is_blind(ctx, "spouse")),
                )
            } else {
                (0, 0)
            };
            let count = tp_65 + tp_bl + sp_65 + sp_bl;
            Money::from_cents(p.exemptions.age_65_or_blind.cents().saturating_mul(count))
        },
    )?;

    money_node(
        g,
        "md.f502.l19.box_c",
        "Dependent exemptions (Box C)",
        "(dependents + dependents_age_65_plus) * chart_10a(FAGI - md.f502su.ab)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.count",
            "md.dependents.count",
            "md.dependents.age_65_plus_count",
            "md.f502.l1",
            "md.f502su.ab",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let adj_fagi =
                (ctx.get_money("md.f502.l1") - ctx.get_money("md.f502su.ab")).non_negative();
            let per = p.exemptions.chart_10a(status, adj_fagi);
            let count =
                dependent_count(ctx) + ctx.get_integer("md.dependents.age_65_plus_count").max(0);
            Money::from_cents(per.cents().saturating_mul(count))
        },
    )?;

    money_node(
        g,
        "md.f502.l19",
        "Total exemptions",
        "md.f502.l19.box_a + md.f502.l19.box_b + md.f502.l19.box_c",
        C_EXEMPTIONS,
        &[
            "md.f502.l19.box_a",
            "md.f502.l19.box_b",
            "md.f502.l19.box_c",
        ],
        |ctx| {
            ctx.get_money("md.f502.l19.box_a")
                + ctx.get_money("md.f502.l19.box_b")
                + ctx.get_money("md.f502.l19.box_c")
        },
    )?;

    money_node(
        g,
        "md.f502.l20",
        "Taxable net income",
        "max(0, md.f502.l18 - md.f502.l19)",
        C_F502,
        &["md.f502.l18", "md.f502.l19"],
        |ctx| (ctx.get_money("md.f502.l18") - ctx.get_money("md.f502.l19")).non_negative(),
    )?;

    money_node(
        g,
        "md.f502.l20a",
        "Net capital gain subject to 2% surtax",
        "If md.f502.l1 > $350,000: max(0, net_cap_gain - md.f502cg.exempt_gains); else $0",
        C_SURTAX,
        &[
            "md.f502.l1",
            "us.f1040.l7a",
            "md.f502cg.net_capital_gain",
            "md.f502cg.exempt_gains",
        ],
        move |ctx| {
            if ctx.get_money("md.f502.l1") <= p.capital_gains_surtax.fagi_threshold {
                return Money::ZERO;
            }
            let gross = if !ctx.get("md.f502cg.net_capital_gain").is_absent() {
                ctx.get_money("md.f502cg.net_capital_gain").non_negative()
            } else {
                ctx.get_money("us.f1040.l7a").non_negative()
            };
            if gross <= Money::ZERO {
                return Money::ZERO;
            }
            (gross - ctx.get_money("md.f502cg.exempt_gains").non_negative())
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "md.f502.l21",
        "Maryland tax",
        "2025 MD Tax Table (<$100,000) or Tax Computation Worksheet Schedules I/II (>=$100,000, up to 6.50%)",
        C_TAX,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "md.f502.l20",
        ],
        move |ctx| eval_md_tax(ctx.get_money("md.f502.l20"), FilingStatus::from_ctx(ctx), p),
    )?;

    money_node(
        g,
        "md.f502.l21a",
        "Special nonresident/other state tax",
        "$0 in Tier 1",
        C_F502,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l21b",
        "Additional 2% tax on net capital gain",
        "round_dollars(md.f502.l20a * 2%)",
        C_SURTAX,
        &["md.f502.l20a"],
        move |ctx| {
            ctx.get_money("md.f502.l20a")
                .mul_rate_dollars(p.capital_gains_surtax.rate)
        },
    )?;

    money_node(
        g,
        "md.f502.l22",
        "State Earned Income Credit (nonrefundable)",
        "50% of fed EIC (with child or married) or 100% (unmarried without child); $0 if investment income > $11,950",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.f1040.l27a",
            "us.eic.qualifying_children",
            "us.eic.investment_income",
        ],
        move |ctx| {
            if ctx.get_money("us.eic.investment_income") > Money::from_dollars(11_950) {
                return Money::ZERO;
            }
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let rate = if is_unmarried_no_child_eic(ctx) {
                p.eic_and_poverty_credit.state_eic_rate_no_child_unmarried
            } else {
                p.eic_and_poverty_credit.state_eic_rate_standard
            };
            fed_eic.mul_rate_dollars(rate)
        },
    )?;

    money_node(
        g,
        "md.f502.l23",
        "State Poverty Level Credit",
        "If not FS 6 and max(l7, earned_income) < poverty_guideline and state tax > l22: round_dollars(earned_income * 5%)",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.count",
            "md.dependents.count",
            "md.f502.l7",
            "md.f502.l21",
            "md.f502.l21a",
            "md.f502.l21b",
            "md.f502.l22",
            "us.f1040.ws.std_ded_dep.earned_income",
            "us.f1040.l1z",
        ],
        move |ctx| {
            let state_tax = ctx.get_money("md.f502.l21")
                + ctx.get_money("md.f502.l21a")
                + ctx.get_money("md.f502.l21b");
            if state_tax <= ctx.get_money("md.f502.l22") {
                return Money::ZERO;
            }
            if !is_poverty_credit_eligible(ctx, p) {
                return Money::ZERO;
            }
            earned_income(ctx).mul_rate_dollars(p.eic_and_poverty_credit.poverty_credit_rate)
        },
    )?;

    money_node(
        g,
        "md.f502.l24",
        "Credit for income taxes paid to other states",
        "$0 in Tier 1 (md.other_state_credit_claimed emits Unsupported md.form502cr_osc)",
        C_F502,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l25",
        "Other credits from Form 502CR",
        "$0 in Tier 1 (md.form502cr_claimed emits Unsupported md.form502cr)",
        C_F502,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l26",
        "Total nonrefundable state credits",
        "md.f502.l22 + md.f502.l23 + md.f502.l24 + md.f502.l25",
        C_F502,
        &["md.f502.l22", "md.f502.l23", "md.f502.l24", "md.f502.l25"],
        |ctx| {
            ctx.get_money("md.f502.l22")
                + ctx.get_money("md.f502.l23")
                + ctx.get_money("md.f502.l24")
                + ctx.get_money("md.f502.l25")
        },
    )?;

    money_node(
        g,
        "md.f502.l27",
        "Maryland tax after credits",
        "max(0, md.f502.l21 + md.f502.l21a + md.f502.l21b - md.f502.l26)",
        C_F502,
        &["md.f502.l21", "md.f502.l21a", "md.f502.l21b", "md.f502.l26"],
        |ctx| {
            (ctx.get_money("md.f502.l21")
                + ctx.get_money("md.f502.l21a")
                + ctx.get_money("md.f502.l21b")
                - ctx.get_money("md.f502.l26"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "md.f502.l28",
        "Local income tax",
        "Evaluates all 24 MD subdivisions (flat rates incl. Dorchester 3.30%, Anne Arundel progressive table/Worksheet 19D, Frederick Worksheet 19A); $0 + Warning if md.county unset",
        C_LOCAL,
        &[
            "md.county",
            "md.residency",
            "md.local_tax_applicable",
            "md.f502.l20",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        move |ctx| {
            let taxable = ctx.get_money("md.f502.l20");
            if taxable <= Money::ZERO {
                return Money::ZERO;
            }
            let status = FilingStatus::from_ctx(ctx);
            match classify_county(ctx, p) {
                CountyKind::Unset => {
                    let res = ctx.get_str("md.residency");
                    if matches!(res, None | Some("" | "full_year_resident"))
                        && ctx.get("md.local_tax_applicable").as_bool() != Some(false)
                    {
                        ctx.emit_warning(
                            "Maryland county (md.county) is not selected; local income tax defaults to $0.00 until a county or Baltimore City is chosen",
                            vec!["md.county".into()],
                            Some(C_LOCAL.into()),
                        );
                    }
                    Money::ZERO
                }
                CountyKind::Unrecognized => Money::ZERO,
                CountyKind::Flat(rate) => taxable.mul_rate_dollars(rate),
                CountyKind::AnneArundel => eval_anne_arundel_tax(taxable, status, p),
                CountyKind::Frederick => {
                    let rate = frederick_rate(taxable, status, p);
                    taxable.mul_rate_dollars(rate)
                }
            }
        },
    )?;

    money_node(
        g,
        "md.f502.l29",
        "Local earned income credit",
        "round_dollars(us.f1040.l27a * 10 * local_rate)",
        C_CREDITS,
        &[
            "md.county",
            "md.f502.l20",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.f1040.l27a",
            "us.eic.investment_income",
        ],
        move |ctx| {
            if ctx.get_money("us.eic.investment_income") > Money::from_dollars(11_950) {
                return Money::ZERO;
            }
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let rate = effective_local_rate(
                ctx,
                p,
                FilingStatus::from_ctx(ctx),
                ctx.get_money("md.f502.l20"),
            );
            if rate == Rate::ZERO {
                return Money::ZERO;
            }
            fed_eic.mul_rate_dollars(Rate::new(10, 1) * rate)
        },
    )?;

    money_node(
        g,
        "md.f502.l30",
        "Local poverty level credit",
        "If eligible for State Poverty Level Credit: round_dollars(earned_income * local_rate)",
        C_CREDITS,
        &[
            "md.county",
            "md.f502.l20",
            "md.f502.l7",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.count",
            "md.dependents.count",
            "us.f1040.ws.std_ded_dep.earned_income",
            "us.f1040.l1z",
        ],
        move |ctx| {
            if !is_poverty_credit_eligible(ctx, p) {
                return Money::ZERO;
            }
            let rate = effective_local_rate(
                ctx,
                p,
                FilingStatus::from_ctx(ctx),
                ctx.get_money("md.f502.l20"),
            );
            if rate == Rate::ZERO {
                return Money::ZERO;
            }
            earned_income(ctx).mul_rate_dollars(rate)
        },
    )?;

    money_node(
        g,
        "md.f502.l31",
        "Other local credits",
        "$0 in Tier 1",
        C_F502,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l32",
        "Total local credits",
        "md.f502.l29 + md.f502.l30 + md.f502.l31",
        C_F502,
        &["md.f502.l29", "md.f502.l30", "md.f502.l31"],
        |ctx| {
            ctx.get_money("md.f502.l29")
                + ctx.get_money("md.f502.l30")
                + ctx.get_money("md.f502.l31")
        },
    )?;

    money_node(
        g,
        "md.f502.l33",
        "Local tax after credits",
        "max(0, md.f502.l28 - md.f502.l32)",
        C_F502,
        &["md.f502.l28", "md.f502.l32"],
        |ctx| (ctx.get_money("md.f502.l28") - ctx.get_money("md.f502.l32")).non_negative(),
    )?;

    money_node(
        g,
        "md.f502.l34",
        "Total Maryland and local tax",
        "md.f502.l27 + md.f502.l33",
        C_F502,
        &["md.f502.l27", "md.f502.l33"],
        |ctx| ctx.get_money("md.f502.l27") + ctx.get_money("md.f502.l33"),
    )?;

    money_node(
        g,
        "md.f502.l40",
        "Total MD tax, local tax, and contributions",
        "md.f502.l34",
        C_F502,
        &["md.f502.l34"],
        |ctx| ctx.get_money("md.f502.l34"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);

    money_node(
        g,
        "md.f502.l41",
        "Total MD and local tax withheld",
        "sum_state_w2_withholding(\"MD\") + sum_state_1099_withholding(\"MD\")",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "MD") + sum_state_1099_withholding(ctx, "MD"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "md.f502.l42",
        "Other Maryland payments",
        "$0 in Tier 1",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l43",
        "Estimated & extension payments",
        "md.estimated_payments",
        C_PAYMENTS,
        &["md.estimated_payments"],
        |ctx| {
            ctx.get_money("md.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "md.f502.l44",
        "Refundable earned income credit",
        "max(0, round_dollars(fed_eic * 45%) - state_tax) (or 100% if unmarried without child)",
        C_CREDITS,
        &[
            "us.filing_status",
            "us.f1040.l27a",
            "us.eic.qualifying_children",
            "us.eic.investment_income",
            "md.f502.l21",
            "md.f502.l21a",
            "md.f502.l21b",
        ],
        move |ctx| {
            if ctx.get_money("us.eic.investment_income") > Money::from_dollars(11_950) {
                return Money::ZERO;
            }
            let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let rate = if is_unmarried_no_child_eic(ctx) {
                p.eic_and_poverty_credit.state_eic_rate_no_child_unmarried
            } else {
                p.eic_and_poverty_credit.state_eic_refundable_rate_standard
            };
            let gross_refundable = fed_eic.mul_rate_dollars(rate);
            let state_tax = ctx.get_money("md.f502.l21")
                + ctx.get_money("md.f502.l21a")
                + ctx.get_money("md.f502.l21b");
            (gross_refundable - state_tax).non_negative()
        },
    )?;

    money_node(
        g,
        "md.f502.l45",
        "Other refundable credits",
        "$0 in Tier 1",
        C_PAYMENTS,
        &[],
        |_ctx| Money::ZERO,
    )?;

    money_node(
        g,
        "md.f502.l46",
        "Total payments and credits",
        "md.f502.l41 + md.f502.l42 + md.f502.l43 + md.f502.l44 + md.f502.l45",
        C_PAYMENTS,
        &[
            "md.f502.l41",
            "md.f502.l42",
            "md.f502.l43",
            "md.f502.l44",
            "md.f502.l45",
        ],
        |ctx| {
            ctx.get_money("md.f502.l41")
                + ctx.get_money("md.f502.l42")
                + ctx.get_money("md.f502.l43")
                + ctx.get_money("md.f502.l44")
                + ctx.get_money("md.f502.l45")
        },
    )?;

    money_node(
        g,
        "md.f502.l47",
        "Balance due",
        "max(0, md.f502.l40 - md.f502.l46)",
        C_PAYMENTS,
        &["md.f502.l40", "md.f502.l46"],
        |ctx| (ctx.get_money("md.f502.l40") - ctx.get_money("md.f502.l46")).non_negative(),
    )?;

    money_node(
        g,
        "md.f502.l48",
        "Overpayment",
        "max(0, md.f502.l46 - md.f502.l40)",
        C_PAYMENTS,
        &["md.f502.l46", "md.f502.l40"],
        |ctx| (ctx.get_money("md.f502.l46") - ctx.get_money("md.f502.l40")).non_negative(),
    )?;

    money_node(
        g,
        "md.f502.l50",
        "Refund",
        "md.f502.l48",
        C_PAYMENTS,
        &["md.f502.l48"],
        |ctx| ctx.get_money("md.f502.l48"),
    )?;

    money_node(
        g,
        "md.f502.l52",
        "Total amount due",
        "md.f502.l47",
        C_PAYMENTS,
        &["md.f502.l47"],
        |ctx| ctx.get_money("md.f502.l47"),
    )?;

    money_node(
        g,
        "md.summary.agi",
        "Maryland Adjusted Gross Income (summary)",
        "md.f502.l16",
        C_F502,
        &["md.f502.l16"],
        |ctx| ctx.get_money("md.f502.l16"),
    )?;

    money_node(
        g,
        "md.summary.total_tax",
        "Total Maryland + local tax (summary)",
        "md.f502.l34",
        C_F502,
        &["md.f502.l34"],
        |ctx| ctx.get_money("md.f502.l34"),
    )?;

    money_node(
        g,
        "md.summary.refund_or_owed",
        "Maryland refund (+) or owed (-)",
        "md.f502.l46 - md.f502.l40",
        C_PAYMENTS,
        &["md.f502.l46", "md.f502.l40"],
        |ctx| ctx.get_money("md.f502.l46") - ctx.get_money("md.f502.l40"),
    )?;

    let mut scope_deps: Vec<&str> = vec![
        "md.residency",
        "md.county",
        "md.local_tax_applicable",
        "md.f502.l20",
        "md.other_state_credit_claimed",
        "md.form502cr_claimed",
        "us.f1040.itemizes",
        "md.use_standard_deduction",
        "us.1099-int.*.box8",
        "md.adj.non_md_muni_interest",
        "md.unsupported.*",
    ];
    scope_deps.extend(two_income_deps.iter().copied());

    node(
        g,
        "md.scope",
        "Maryland Tier 1 scope boundary check",
        "Emits Unsupported for part-year/nonresident Form 505, Form 502CR credits, MD itemized deductions, unrecognized county or disabled local tax, ambiguous tax-exempt interest, ambiguous MFJ two-income attribution, or md.unsupported.*",
        C_SCOPE,
        &scope_deps,
        move |ctx| {
            let res = ctx.get_str("md.residency");
            match res {
                None | Some("" | "full_year_resident") => {}
                Some("nonresident") => {
                    ctx.emit_unsupported(
                        "Maryland nonresident return (Form 505) is outside Tier 1 full-year resident scope",
                        vec!["md.form505".into()],
                        Some("md-comptroller.f505.2025".into()),
                    );
                }
                Some(other) => {
                    ctx.emit_unsupported(
                        format!(
                            "Maryland residency {other:?} requires part-year proration and is outside Tier 1 full-year resident scope"
                        ),
                        vec!["md.part_year_resident".into()],
                        Some(C_SCOPE.into()),
                    );
                }
            }

            if ctx.get_bool("md.other_state_credit_claimed") {
                ctx.emit_unsupported(
                    "Maryland Form 502CR Part A credit for income taxes paid to other states is outside Tier 1 scope",
                    vec!["md.form502cr_osc".into()],
                    Some("md-comptroller.f502cr.2025".into()),
                );
            }

            if ctx.get_bool("md.form502cr_claimed") {
                ctx.emit_unsupported(
                    "Maryland Form 502CR credits are outside Tier 1 scope",
                    vec!["md.form502cr".into()],
                    Some("md-comptroller.f502cr.2025".into()),
                );
            }

            if ctx.get_bool("us.f1040.itemizes") && !ctx.get_bool("md.use_standard_deduction") {
                ctx.emit_unsupported(
                    "Maryland itemized deductions (Form 502 Line 17 / Worksheet 14A) are outside Tier 1 scope unless standard deduction is elected",
                    vec!["md.itemized_deductions".into()],
                    Some(C_STD_DED.into()),
                );
            }

            if ctx.sum_money("us.1099-int.*.box8") > Money::ZERO
                && ctx.get("md.adj.non_md_muni_interest").is_absent()
            {
                ctx.emit_unsupported(
                    "1099-INT Box 8 tax-exempt interest requires md.adj.non_md_muni_interest classification",
                    vec!["md.non_md_muni_interest".into()],
                    Some(C_F502.into()),
                );
            }

            let is_full_year = matches!(res, None | Some("" | "full_year_resident"));
            if is_full_year {
                let taxable = ctx.get_money("md.f502.l20");
                match classify_county(ctx, p) {
                    CountyKind::Unrecognized => {
                        ctx.emit_unsupported(
                            "Unrecognized Maryland county/Baltimore City code for local income tax",
                            vec!["md.local_tax".into()],
                            Some(C_LOCAL.into()),
                        );
                    }
                    _ if ctx.get("md.local_tax_applicable").as_bool() == Some(false)
                        && taxable > Money::ZERO =>
                    {
                        ctx.emit_unsupported(
                            "Maryland full-year residents with positive taxable income are subject to local income tax",
                            vec!["md.local_tax".into()],
                            Some(C_LOCAL.into()),
                        );
                    }
                    _ => {}
                }

                if FilingStatus::federal_only(ctx) == FilingStatus::Mfj {
                    let (tp_excl, sp_excl) = compute_pension_exclusion_per_spouse(ctx, p);
                    if compute_two_income_subtraction(ctx, p, tp_excl, sp_excl).1 {
                        ctx.emit_unsupported(
                            "MFJ Two-Income Subtraction (Worksheet 13D) with joint or unattributed non-wage income requires md.spouse_net_income",
                            vec!["md.spouse_net_income_ambiguous".into()],
                            Some(C_SUBTRACTIONS.into()),
                        );
                    }
                }
            }

            for (key, _) in ctx.query("md.unsupported.*") {
                ctx.emit_unsupported(
                    format!("{key} is outside supported Maryland Tier 1 scope"),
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
        m.register_rules(&mut graph).expect("md register_rules");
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
        assert_eq!(p.standard_deduction.single, Money::from_dollars(3_350));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(6_700));
        assert_eq!(p.exemptions.base_amount, Money::from_dollars(3_200));
        assert_eq!(
            p.subtractions.pension_exclusion_max,
            Money::from_dollars(41_200)
        );
        assert_eq!(p.subtractions.two_income_max, Money::from_dollars(1_200));
        assert_eq!(
            p.capital_gains_surtax.fagi_threshold,
            Money::from_dollars(350_000)
        );
        assert_eq!(p.capital_gains_surtax.rate, Rate::percent("2.00").unwrap());
        assert_eq!(p.local_tax_rates.dorchester, Rate::percent("3.30").unwrap());
        assert_eq!(p.local_tax_rates.montgomery, Rate::percent("3.20").unwrap());

        let bad = PARAMS_TOML.replace("dorchester", "unknown_county");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn frederick_and_all_24_counties_recognized() {
        let p = Params::load();
        let counties = [
            "allegany",
            "anne_arundel",
            "baltimore_city",
            "baltimore_county",
            "calvert",
            "caroline",
            "carroll",
            "cecil",
            "charles",
            "dorchester",
            "frederick",
            "garrett",
            "harford",
            "howard",
            "kent",
            "montgomery",
            "prince_georges",
            "queen_annes",
            "st_marys",
            "somerset",
            "talbot",
            "washington",
            "wicomico",
            "worcester",
        ];
        for c in counties {
            let mut g = Graph::new();
            module().register_rules(&mut g).unwrap();
            g.recompute_all();
            g.set_value("md.residency", Value::Enum("full_year_resident".into()));
            g.set_value("md.county", Value::Enum(c.into()));
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
                "county {c} produced unexpected diagnostic"
            );
        }
        assert_eq!(
            frederick_rate(Money::from_dollars(25_000), FilingStatus::Single, p),
            Rate::percent("2.25").unwrap()
        );
        assert_eq!(
            frederick_rate(Money::from_dollars(25_001), FilingStatus::Single, p),
            Rate::percent("2.75").unwrap()
        );
        assert_eq!(
            frederick_rate(Money::from_dollars(160_000), FilingStatus::Single, p),
            Rate::percent("3.20").unwrap()
        );
    }

    #[test]
    fn fixture_single_w2_montgomery() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-single-w2-montgomery.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_dorchester_two_income() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-mfj-dependents-dorchester-two-income.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_pension_exclusion() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-senior-ss-pension-exclusion.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_cg_surtax_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-investor-cg-surtax-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_anne_arundel_progressive_local() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-anne-arundel-progressive-local.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn unset_county_warns_only_when_taxable_positive_and_unrecognized_is_unsupported() {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("md.residency", Value::Enum("full_year_resident".into()));

        // $0 income + unset md.county -> $0 tax, zero diagnostics
        assert_eq!(g.get_value("md.f502.l28").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().is_empty());

        // Positive taxable income + unset md.county -> $0 local tax + Warning only (no Error/Unsupported)
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(50_000)));
        assert_eq!(g.get_value("md.f502.l28").as_money(), Some(Money::ZERO));
        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| d.severity == Severity::Warning));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        );

        // Unrecognized county -> Unsupported("md.local_tax")
        g.set_value("md.county", Value::Text("atlantis".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.contains(&"md.local_tax".to_string())
        }));
    }

    #[test]
    fn fixture_nonresident_505_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/md/md-nonresident-505-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["md.form505".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }
}
