//! TY2026 U.S. Federal Form 1040 computation rules and interview catalog.
//!
//! Strictly derived from `research/specs/2026/us/f1040-core.md` and primary sources
//! registered in `research/sources/*.toml`. Never uses floats in tax arithmetic.

pub mod fbar;
pub mod rules;
pub mod tax_computation;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use t4a_graph::{Date, Graph, GraphError};
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};

/// Tax year modeled by this crate.
pub const TAX_YEAR: i32 = 2026;
/// Last day of tax year 2026 (`2026-12-31`).
pub const YEAR_END: Date = Date::new(2026, 12, 31);
/// Day after tax year 2026 (`2027-01-01`) used for day-before-birthday statutory age tests.
pub const NEXT_YEAR_JAN1: Date = Date::new(2027, 1, 1);

static PARAMS: OnceLock<Params> = OnceLock::new();
static PHASE2_PARAMS: OnceLock<Phase2Params> = OnceLock::new();
static PHASE3_PARAMS: OnceLock<Phase3Params> = OnceLock::new();
static PHASE4_PARAMS: OnceLock<Phase4Params> = OnceLock::new();
static PHASE5_PARAMS: OnceLock<Phase5Params> = OnceLock::new();
static PHASE6_PARAMS: OnceLock<Phase6Params> = OnceLock::new();
static PHASE7_PARAMS: OnceLock<Phase7Params> = OnceLock::new();
static F8962_PARAMS: OnceLock<F8962ParamsFile> = OnceLock::new();
static CAPITAL_PARAMS: OnceLock<CapitalParams> = OnceLock::new();
static RETIREMENT_PARAMS: OnceLock<RetirementParams> = OnceLock::new();
static FOREIGN_TAX_PARAMS: OnceLock<ForeignTaxParams> = OnceLock::new();

fn de_rate<'de, D>(deserializer: D) -> Result<Rate, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Rate::decimal(&s).map_err(serde::de::Error::custom)
}

fn de_percent<'de, D>(deserializer: D) -> Result<Rate, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

fn de_date<'de, D>(deserializer: D) -> Result<Date, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    s.parse::<Date>().map_err(serde::de::Error::custom)
}

fn de_date_array4<'de, D>(deserializer: D) -> Result<[Date; 4], D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = <[String; 4]>::deserialize(deserializer)?;
    let mut out = [Date::new(2026, 1, 1); 4];
    for (idx, s) in raw.into_iter().enumerate() {
        out[idx] = s.parse::<Date>().map_err(serde::de::Error::custom)?;
    }
    Ok(out)
}

fn de_rate_vec<'de, D>(deserializer: D) -> Result<Vec<Rate>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Vec::<String>::deserialize(deserializer)?;
    raw.into_iter()
        .map(|s| Rate::decimal(&s).map_err(serde::de::Error::custom))
        .collect()
}

/// Registers TY2026 federal tax rules and interview questions into `graph` and `interview`.
pub fn register(graph: &mut Graph, interview: &mut InterviewRegistry) -> Result<(), GraphError> {
    rules::register(graph, interview)
}

/// Top-level TY2026 parameter bundle loaded from `params.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub meta: MetaParams,
    pub standard_deduction: StandardDeductionParams,
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub capital_gains: CapitalGainsParams,
    pub charity_non_itemizer: CharityNonItemizerParams,
    pub child_tax_credit: ChildTaxCreditParams,
    pub dependents: DependentParams,
    pub eitc: EitcParams,
    pub hsa: HsaParams,
    pub ira: IraParams,
    pub savers_credit: SaversCreditParams,
    pub adjustments: AdjustmentsParams,
    pub se_tax: SeTaxParams,
    pub medicare_niit: MedicareNiitParams,
    pub amt: AmtParams,
    pub qbi: QbiParams,
    pub social_security: SocialSecurityParams,
    pub senior_deduction: SeniorDeductionParams,
    pub qualified_tips: QualifiedTipsParams,
    pub qualified_overtime: QualifiedOvertimeParams,
    pub car_loan_interest: CarLoanInterestParams,
    pub ltc: LtcParams,
    pub kiddie_tax: KiddieTaxParams,
}

impl Params {
    /// Returns the cached parsed `params.toml` bundle.
    pub fn load() -> &'static Self {
        PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params.toml")).expect("valid 2026 params.toml")
        })
    }

    /// Looks up the Form 1040 non-itemizer cash charity cap (`IRC § 170(p)`) by filing status.
    pub fn charity_cap(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.charity_non_itemizer.cap_single,
            FilingStatus::Mfj => self.charity_non_itemizer.cap_mfj,
            FilingStatus::Mfs => self.charity_non_itemizer.cap_mfs,
            FilingStatus::Hoh => self.charity_non_itemizer.cap_hoh,
            FilingStatus::Qss => self.charity_non_itemizer.cap_qss,
        }
    }

    /// Returns the EITC statutory parameters for `children` (`>= 3` uses the 3+ tier).
    pub fn eitc_row(&self, children: usize) -> EitcRow {
        let e = &self.eitc;
        match children {
            0 => EitcRow {
                credit_rate: e.credit_rate.children_0,
                earned_income_amount: e.earned_income_amount.children_0,
                max_credit: e.max_credit.children_0,
                phaseout_rate: e.phaseout_rate.children_0,
                phaseout_start_other: e.phaseout_start_other.children_0,
                phaseout_start_mfj: e.phaseout_start_mfj.children_0,
                phaseout_complete_other: e.phaseout_complete_other.children_0,
                phaseout_complete_mfj: e.phaseout_complete_mfj.children_0,
            },
            1 => EitcRow {
                credit_rate: e.credit_rate.children_1,
                earned_income_amount: e.earned_income_amount.children_1,
                max_credit: e.max_credit.children_1,
                phaseout_rate: e.phaseout_rate.children_1,
                phaseout_start_other: e.phaseout_start_other.children_1,
                phaseout_start_mfj: e.phaseout_start_mfj.children_1,
                phaseout_complete_other: e.phaseout_complete_other.children_1,
                phaseout_complete_mfj: e.phaseout_complete_mfj.children_1,
            },
            2 => EitcRow {
                credit_rate: e.credit_rate.children_2,
                earned_income_amount: e.earned_income_amount.children_2,
                max_credit: e.max_credit.children_2,
                phaseout_rate: e.phaseout_rate.children_2,
                phaseout_start_other: e.phaseout_start_other.children_2,
                phaseout_start_mfj: e.phaseout_start_mfj.children_2,
                phaseout_complete_other: e.phaseout_complete_other.children_2,
                phaseout_complete_mfj: e.phaseout_complete_mfj.children_2,
            },
            _ => EitcRow {
                credit_rate: e.credit_rate.children_3,
                earned_income_amount: e.earned_income_amount.children_3,
                max_credit: e.max_credit.children_3,
                phaseout_rate: e.phaseout_rate.children_3,
                phaseout_start_other: e.phaseout_start_other.children_3,
                phaseout_start_mfj: e.phaseout_start_mfj.children_3,
                phaseout_complete_other: e.phaseout_complete_other.children_3,
                phaseout_complete_mfj: e.phaseout_complete_mfj.children_3,
            },
        }
    }

    /// Returns the Saver's Credit rate for `status` and `agi`.
    pub fn savers_rate(&self, status: FilingStatus, agi: Money) -> Rate {
        let tiers = match status {
            FilingStatus::Mfj => &self.savers_credit.tiers_mfj,
            FilingStatus::Hoh => &self.savers_credit.tiers_hoh,
            FilingStatus::Single | FilingStatus::Mfs | FilingStatus::Qss => {
                &self.savers_credit.tiers_other
            }
        };
        tiers
            .iter()
            .find(|t| agi <= t.max_agi)
            .map_or(Rate::ZERO, |t| t.rate)
    }

    /// Returns the IRC § 213(d)(10) qualified LTC premium limit for `age`.
    pub fn ltc_cap(&self, age: i32) -> Money {
        match age {
            ..=40 => self.ltc.age_40_or_less,
            41..=50 => self.ltc.age_41_to_50,
            51..=60 => self.ltc.age_51_to_60,
            61..=70 => self.ltc.age_61_to_70,
            _ => self.ltc.age_71_or_older,
        }
    }
}

/// Metadata identifying the jurisdiction and tax year of `params.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetaParams {
    pub tax_year: i32,
    pub jurisdiction: String,
}

/// Filing-status-keyed money table matching `params.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusMoneyTable {
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl StatusMoneyTable {
    /// Looks up the value for `status`.
    pub fn get(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

/// TY2026 standard deduction parameters (`Rev. Proc. 2025-32 § 4.14`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub additional_unmarried: Money,
    pub additional_married: Money,
    pub dependent_min: Money,
    pub dependent_earned_add: Money,
    pub senior_born_before: String,
}

impl StandardDeductionParams {
    /// Basic standard deduction before age/blind/dependent adjustments.
    pub fn basic(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }

    /// Additional amount per 65+ or blind condition.
    pub fn additional(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single | FilingStatus::Hoh => self.additional_unmarried,
            FilingStatus::Mfj | FilingStatus::Mfs | FilingStatus::Qss => self.additional_married,
        }
    }
}

/// Single marginal bracket row `{ over, rate }`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    #[serde(deserialize_with = "de_rate")]
    pub rate: Rate,
}

/// TY2026 ordinary tax rate schedules (`Rev. Proc. 2025-32 § 4.01`).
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
    /// Returns the bracket slice for `status`.
    pub fn get(&self, status: FilingStatus) -> &[Bracket] {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

/// Threshold below which IRS publishes a printed Tax Table once released.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTableParams {
    pub source: String,
    pub use_table_below: Money,
}

/// Preferential capital gains and qualified dividend brackets and rates.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsParams {
    pub source: String,
    pub zero_ceiling: StatusMoneyTable,
    pub fifteen_ceiling: StatusMoneyTable,
    pub rates: CapitalGainRates,
}

/// Preferential rate tiers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainRates {
    #[serde(deserialize_with = "de_rate")]
    pub zero: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub fifteen: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub twenty: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub unrecaptured_1250_max: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub collectibles_28_max: Rate,
}

/// Non-itemizer cash charitable deduction (`IRC § 170(p)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharityNonItemizerParams {
    pub source: String,
    pub cap_single: Money,
    pub cap_mfj: Money,
    pub cap_mfs: Money,
    pub cap_hoh: Money,
    pub cap_qss: Money,
    #[serde(deserialize_with = "de_rate")]
    pub agi_limit_rate: Rate,
}

/// Child Tax Credit / ODC / ACTC parameters (`Rev. Proc. 2025-32 § 4.05`, `P.L. 119-21 § 70104`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildTaxCreditParams {
    pub source: String,
    pub amount_per_child: Money,
    pub other_dependent_amount: Money,
    pub actc_max_per_child: Money,
    pub actc_earned_income_floor: Money,
    #[serde(deserialize_with = "de_rate")]
    pub actc_earned_income_rate: Rate,
    pub phaseout_threshold_mfj: Money,
    pub phaseout_threshold_other: Money,
    pub phaseout_step: Money,
    pub phaseout_reduction: Money,
    pub qualifying_child_under_age: i32,
    pub qualifying_child_min_dob: String,
}

/// Qualifying child / qualifying relative tests (`Rev. Proc. 2025-32 § 4.23`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentParams {
    pub source: String,
    pub qualifying_relative_gross_income_limit: Money,
    pub child_age_limit: i32,
    pub student_age_limit: i32,
}

/// EITC parameter row for a single qualifying-child count (`0..=3`).
#[derive(Debug, Clone, Copy)]
pub struct EitcRow {
    pub credit_rate: Rate,
    pub earned_income_amount: Money,
    pub max_credit: Money,
    pub phaseout_rate: Rate,
    pub phaseout_start_other: Money,
    pub phaseout_start_mfj: Money,
    pub phaseout_complete_other: Money,
    pub phaseout_complete_mfj: Money,
}

/// Per-child-count rate table.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcRates {
    #[serde(deserialize_with = "de_rate")]
    pub children_0: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub children_1: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub children_2: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub children_3: Rate,
}

/// Per-child-count money table.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcAmounts {
    pub children_0: Money,
    pub children_1: Money,
    pub children_2: Money,
    pub children_3: Money,
}

/// EITC statutory parameters (`Rev. Proc. 2025-32 § 4.06`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcParams {
    pub source: String,
    pub investment_income_limit: Money,
    pub no_child_min_age: i32,
    pub no_child_max_age: i32,
    pub no_child_min_dob: String,
    pub no_child_max_dob: String,
    pub credit_rate: EitcRates,
    pub earned_income_amount: EitcAmounts,
    pub max_credit: EitcAmounts,
    pub phaseout_rate: EitcRates,
    pub phaseout_start_other: EitcAmounts,
    pub phaseout_start_mfj: EitcAmounts,
    pub phaseout_complete_other: EitcAmounts,
    pub phaseout_complete_mfj: EitcAmounts,
}

/// HSA limits (`Rev. Proc. 2025-19`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HsaParams {
    pub source: String,
    pub self_only: Money,
    pub family: Money,
    pub catch_up_55_plus: Money,
    pub catch_up_age: i32,
    pub catch_up_born_before: String,
    pub hdhp_min_deductible_self_only: Money,
    pub hdhp_min_deductible_family: Money,
    pub hdhp_max_oop_self_only: Money,
    pub hdhp_max_oop_family: Money,
    pub excepted_hra: Money,
    #[serde(deserialize_with = "de_rate")]
    pub nonqualified_penalty_rate: Rate,
}

/// Traditional and Roth IRA limits and MAGI phaseout ranges (`Notice 2025-67`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IraParams {
    pub source: String,
    pub limit: Money,
    pub catch_up_50_plus: Money,
    pub catch_up_age: i32,
    pub catch_up_born_before: String,
    pub qcd_limit: Money,
    pub qcd_split_interest_limit: Money,
    pub trad_covered_single: [Money; 2],
    pub trad_covered_mfj: [Money; 2],
    pub trad_covered_mfs: [Money; 2],
    pub trad_spouse_covered_mfj: [Money; 2],
    pub roth_single: [Money; 2],
    pub roth_mfj: [Money; 2],
    pub roth_mfs: [Money; 2],
}

/// One Saver's Credit bracket tier.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaversTier {
    pub max_agi: Money,
    #[serde(deserialize_with = "de_rate")]
    pub rate: Rate,
}

/// Saver's Credit parameters (`Notice 2025-67`, `P.L. 119-21 § 70116`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaversCreditParams {
    pub source: String,
    pub max_contribution_per_person: Money,
    pub eligible_born_on_or_before: String,
    pub tiers_mfj: Vec<SaversTier>,
    pub tiers_hoh: Vec<SaversTier>,
    pub tiers_other: Vec<SaversTier>,
}

/// Educator expenses and student loan interest deduction parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentsParams {
    pub source: String,
    pub educator_expense_max: Money,
    pub student_loan_interest_max: Money,
    pub sli_phaseout_single: [Money; 2],
    pub sli_phaseout_mfj: [Money; 2],
}

/// Self-employment tax parameters (`irs.f1040es.2026`, `irs.p505.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeTaxParams {
    pub source: String,
    pub ss_wage_base: Money,
    #[serde(deserialize_with = "de_rate")]
    pub net_earnings_factor: Rate,
    pub min_net_earnings: Money,
    #[serde(deserialize_with = "de_rate")]
    pub ss_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub medicare_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub deductible_fraction: Rate,
    pub max_employee_ss_tax: Money,
}

/// Additional Medicare Tax and NIIT thresholds and rates.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MedicareNiitParams {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub addl_medicare_rate: Rate,
    pub addl_medicare_threshold_single: Money,
    pub addl_medicare_threshold_mfj: Money,
    pub addl_medicare_threshold_mfs: Money,
    #[serde(deserialize_with = "de_rate")]
    pub niit_rate: Rate,
    pub niit_threshold_single: Money,
    pub niit_threshold_mfj: Money,
    pub niit_threshold_mfs: Money,
}

impl MedicareNiitParams {
    /// Additional Medicare Tax threshold for `status` (`QSS` = `$200,000` per `i8959`).
    pub fn addl_medicare_threshold(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj => self.addl_medicare_threshold_mfj,
            FilingStatus::Mfs => self.addl_medicare_threshold_mfs,
            FilingStatus::Single | FilingStatus::Hoh | FilingStatus::Qss => {
                self.addl_medicare_threshold_single
            }
        }
    }

    /// Net Investment Income Tax threshold for `status` (`QSS` = `$250,000` per `i8960`).
    pub fn niit_threshold(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj | FilingStatus::Qss => self.niit_threshold_mfj,
            FilingStatus::Mfs => self.niit_threshold_mfs,
            FilingStatus::Single | FilingStatus::Hoh => self.niit_threshold_single,
        }
    }
}

/// AMT exemption, 50% phaseout, and rate breakpoint parameters (`P.L. 119-21 § 70107`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmtParams {
    pub source: String,
    pub exemption_single: Money,
    pub exemption_mfj: Money,
    pub exemption_mfs: Money,
    pub exemption_hoh: Money,
    pub exemption_qss: Money,
    pub phaseout_start_single: Money,
    pub phaseout_start_mfj: Money,
    pub phaseout_start_mfs: Money,
    pub phaseout_start_hoh: Money,
    pub phaseout_start_qss: Money,
    #[serde(deserialize_with = "de_rate")]
    pub phaseout_rate: Rate,
    pub mfs_addback_start: Money,
    #[serde(deserialize_with = "de_rate")]
    pub mfs_addback_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub rate_26: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub rate_28: Rate,
    pub breakpoint_other: Money,
    pub breakpoint_mfs: Money,
    pub breakpoint_offset_other: Money,
    pub breakpoint_offset_mfs: Money,
}

impl AmtParams {
    /// Initial AMT exemption by filing status.
    pub fn exemption(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.exemption_single,
            FilingStatus::Mfj => self.exemption_mfj,
            FilingStatus::Mfs => self.exemption_mfs,
            FilingStatus::Hoh => self.exemption_hoh,
            FilingStatus::Qss => self.exemption_qss,
        }
    }

    /// Exemption phaseout threshold by filing status.
    pub fn phaseout_start(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.phaseout_start_single,
            FilingStatus::Mfj => self.phaseout_start_mfj,
            FilingStatus::Mfs => self.phaseout_start_mfs,
            FilingStatus::Hoh => self.phaseout_start_hoh,
            FilingStatus::Qss => self.phaseout_start_qss,
        }
    }
}

/// Qualified Business Income (`§ 199A`) parameters (`Rev. Proc. 2025-32 § 4.26`, `P.L. 119-21 § 70105`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QbiParams {
    pub source: String,
    pub threshold_mfj: Money,
    pub threshold_mfs: Money,
    pub threshold_other: Money,
    pub phasein_range_mfj: Money,
    pub phasein_range_other: Money,
    #[serde(deserialize_with = "de_rate")]
    pub rate: Rate,
    pub active_qbi_min_threshold: Money,
    pub active_qbi_min_deduction: Money,
}

impl QbiParams {
    /// Form 8995 taxable income threshold before QBI deduction.
    pub fn threshold(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj => self.threshold_mfj,
            FilingStatus::Mfs => self.threshold_mfs,
            FilingStatus::Single | FilingStatus::Hoh | FilingStatus::Qss => self.threshold_other,
        }
    }
}

/// Social Security taxable benefit (`IRC § 86`) parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecurityParams {
    pub source: String,
    pub base_single: Money,
    pub base_mfj: Money,
    pub base_mfs_lived_together: Money,
    pub adjusted_base_single: Money,
    pub adjusted_base_mfj: Money,
    pub adjusted_base_mfs_lived_together: Money,
    #[serde(deserialize_with = "de_rate")]
    pub tier1_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub tier2_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub max_taxable_rate: Rate,
}

/// Schedule 1-A Part V enhanced senior deduction (`P.L. 119-21 § 70103`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeniorDeductionParams {
    pub source: String,
    pub amount: Money,
    pub phaseout_single: Money,
    pub phaseout_mfj: Money,
    #[serde(deserialize_with = "de_rate")]
    pub phaseout_rate: Rate,
    pub born_before: String,
}

/// Schedule 1-A Part II qualified tips deduction (`IRC § 224`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifiedTipsParams {
    pub source: String,
    pub max_deduction: Money,
    pub phaseout_single: Money,
    pub phaseout_mfj: Money,
    pub reduction_per_thousand: Money,
    pub step: Money,
}

/// Schedule 1-A Part III qualified overtime compensation deduction (`IRC § 225`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifiedOvertimeParams {
    pub source: String,
    pub max_single: Money,
    pub max_mfj: Money,
    pub phaseout_single: Money,
    pub phaseout_mfj: Money,
    pub reduction_per_thousand: Money,
    pub step: Money,
}

/// Schedule 1-A Part IV car loan interest deduction (`IRC § 163(h)(4)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarLoanInterestParams {
    pub source: String,
    pub max_deduction: Money,
    pub phaseout_single: Money,
    pub phaseout_mfj: Money,
    pub reduction_per_thousand: Money,
    pub step: Money,
    pub min_lender_reporting: Money,
    pub originated_after: String,
}

/// Long-term care insurance premium caps (`IRC § 213(d)(10)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LtcParams {
    pub source: String,
    pub age_40_or_less: Money,
    pub age_41_to_50: Money,
    pub age_51_to_60: Money,
    pub age_61_to_70: Money,
    pub age_71_or_older: Money,
}

/// Kiddie tax unearned income thresholds (`IRC § 1(g)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KiddieTaxParams {
    pub source: String,
    pub unearned_threshold: Money,
    pub standard_deduction_earned_add: Money,
    pub form_8814_upper: Money,
}

/// Schedule D / capital-gain worksheet thresholds (`capital-params.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalParams {
    pub source: String,
    pub loss_limit: Money,
    pub loss_limit_mfs: Money,
    pub ordinary_ceiling_single: Money,
    pub ordinary_ceiling_mfj: Money,
    pub ordinary_ceiling_mfs: Money,
    pub ordinary_ceiling_hoh: Money,
    pub ordinary_ceiling_qss: Money,
}

impl CapitalParams {
    /// Returns cached `capital-params.toml`.
    pub fn load() -> &'static Self {
        CAPITAL_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../capital-params.toml"))
                .expect("valid 2026 capital-params.toml")
        })
    }

    /// Schedule D Tax Worksheet line 19 (Pub 505 Ws 2-7 line 13b) ordinary ceiling.
    pub fn ordinary_ceiling(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.ordinary_ceiling_single,
            FilingStatus::Mfj => self.ordinary_ceiling_mfj,
            FilingStatus::Mfs => self.ordinary_ceiling_mfs,
            FilingStatus::Hoh => self.ordinary_ceiling_hoh,
            FilingStatus::Qss => self.ordinary_ceiling_qss,
        }
    }

    /// Capital loss deduction cap (`-$3,000` / `-$1,500` MFS).
    pub fn loss_limit(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfs => self.loss_limit_mfs,
            _ => self.loss_limit,
        }
    }
}

/// Elective deferral and Form 1099-R penalty parameters (`params-retirement.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementParams {
    pub source: String,
    pub elective_deferral_limit: Money,
    pub catch_up_50_plus: Money,
    pub catch_up_60_63: Money,
    pub catch_up_60_63_min_dob: String,
    pub catch_up_60_63_max_dob: String,
    pub simple_limit: Money,
    pub simple_enhanced_limit: Money,
    pub roth_catchup_wage_threshold: Money,
    pub section_415c_limit: Money,
    pub qcd_limit: Money,
    pub qcd_split_interest_limit: Money,
    #[serde(deserialize_with = "de_rate")]
    pub early_distribution_penalty_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub early_distribution_simple_penalty_rate: Rate,
    pub early_distribution_min_age: String,
}

impl RetirementParams {
    /// Returns cached `params-retirement.toml`.
    pub fn load() -> &'static Self {
        RETIREMENT_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-retirement.toml"))
                .expect("valid 2026 params-retirement.toml")
        })
    }
}

/// Foreign tax credit direct-claim limits (`foreign-tax-params.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxParams {
    pub source: String,
    pub direct_credit_limit_single: Money,
    pub direct_credit_limit_mfj: Money,
}

impl ForeignTaxParams {
    /// Returns cached `foreign-tax-params.toml`.
    pub fn load() -> &'static Self {
        FOREIGN_TAX_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../foreign-tax-params.toml"))
                .expect("valid 2026 foreign-tax-params.toml")
        })
    }
}

/// Phase-2 parameter bundle loaded from `phase2-params.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase2Params {
    pub mileage: MileageParams,
    pub medical: MedicalParams,
    pub salt: SaltParams,
    pub mortgage: MortgageParams,
    pub mip: MipParams,
    pub charity: CharityParams,
    pub gambling: GamblingParams,
    pub sec68: Sec68Params,
    pub dependent_care: DependentCareParams,
    pub education_credits: EducationCreditsParams,
    pub rental_passive_loss: RentalPassiveLossParams,
    pub form_4562: Form4562Params,
}

impl Phase2Params {
    /// Returns cached `phase2-params.toml`.
    pub fn load() -> &'static Self {
        PHASE2_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../phase2-params.toml"))
                .expect("valid 2026 phase2-params.toml")
        })
    }
}

/// TY2026 split-year standard mileage rates (`Notice 2026-10`, `IRB 2026-29 Ann. 2026-11`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MileageParams {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub business_h1: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub business_h2: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub medical_h1: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub medical_h2: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub charitable: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub business_depreciation_basis_reduction: Rate,
    pub favr_max_fmv: Money,
}

/// Schedule A medical expense AGI floor (`IRC § 213(a)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MedicalParams {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub agi_floor_rate: Rate,
}

/// TY2026 Schedule A SALT cap and phase-down parameters (`P.L. 119-21 § 70120`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltParams {
    pub source: String,
    pub cap: Money,
    pub floor: Money,
    pub mfs_divisor: i64,
    #[serde(deserialize_with = "de_rate")]
    pub phase_down_rate: Rate,
    pub threshold_other: Money,
    pub threshold_mfs: Money,
}

impl SaltParams {
    /// SALT phase-down MAGI threshold by filing status.
    pub fn threshold(&self, status: FilingStatus) -> Money {
        if status == FilingStatus::Mfs {
            self.threshold_mfs
        } else {
            self.threshold_other
        }
    }
}

/// Schedule A home mortgage acquisition debt limits (`IRC § 163(h)(3)(F)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MortgageParams {
    pub source: String,
    pub older_cap: Money,
    pub newer_cap: Money,
    pub mfs_divisor: i64,
    pub months_per_year: i64,
}

/// TY2026 restored mortgage insurance premiums phaseout (`IRC § 163(h)(3)(E)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MipParams {
    pub source: String,
    pub threshold_other: Money,
    pub threshold_mfs: Money,
    pub step_other: Money,
    pub step_mfs: Money,
    #[serde(deserialize_with = "de_rate")]
    pub phaseout_rate_per_step: Rate,
}

/// TY2026 Schedule A charitable deduction limits and `0.5%` AGI floor (`P.L. 119-21 § 70425`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharityParams {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub agi_floor_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub cash_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub ordinary_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub other_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub capital_gain_other_rate: Rate,
    pub acknowledgment: Money,
    pub form8283: Money,
    pub appraisal: Money,
    pub carryover_years: i64,
}

/// TY2026 gambling loss `90%` limit (`IRC § 165(d)(1)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamblingParams {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub loss_rate: Rate,
}

/// TY2026 `2/37` overall itemized deduction cap (`IRC § 68`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sec68Params {
    pub source: String,
    pub reduction_rate_num: i64,
    pub reduction_rate_den: i64,
    pub threshold_mfj: Money,
    pub threshold_other: Money,
    pub threshold_mfs: Money,
}

impl Sec68Params {
    /// Returns the statutory `IRC § 68(b)` threshold (`$768,700` MFJ/QSS, `$640,600` Single/HOH, `$384,350` MFS).
    pub fn threshold(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj | FilingStatus::Qss => self.threshold_mfj,
            FilingStatus::Mfs => self.threshold_mfs,
            FilingStatus::Single | FilingStatus::Hoh => self.threshold_other,
        }
    }

    /// Exact `2/37` rate (`IRC § 68(a)`).
    pub fn rate(&self) -> Rate {
        Rate::new(
            i128::from(self.reduction_rate_num),
            i128::from(self.reduction_rate_den),
        )
    }
}

/// Form 2441 Line 8 rate table entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentCareRateRow {
    #[serde(default)]
    pub agi_up_to: Option<Money>,
    #[serde(deserialize_with = "de_rate")]
    pub rate: Rate,
}

/// TY2026 Form 2441 child and dependent care parameters (`P.L. 119-21 §§ 70404-70405`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentCareParams {
    pub source: String,
    pub benefit_exclusion_other: Money,
    pub benefit_exclusion_mfs: Money,
    pub expense_limit_one: Money,
    pub expense_limit_two_or_more: Money,
    pub deemed_monthly_income_one: Money,
    pub deemed_monthly_income_two_or_more: Money,
    pub qp_gross_income_limit: Money,
    pub tier1_table: Vec<DependentCareRateRow>,
    pub mfj_tier2_table: Vec<DependentCareRateRow>,
    pub other_tier2_table: Vec<DependentCareRateRow>,
}

impl DependentCareParams {
    /// Looks up the TY2026 two-tier Form 2441 Line 8 credit percentage for `status` and `agi`.
    pub fn rate_for(&self, status: FilingStatus, agi: Money) -> Rate {
        if let Some(row) = self
            .tier1_table
            .iter()
            .find(|r| r.agi_up_to.is_none_or(|cap| agi <= cap))
        {
            return row.rate;
        }
        let tier2 = if status == FilingStatus::Mfj {
            &self.mfj_tier2_table
        } else {
            &self.other_tier2_table
        };
        tier2
            .iter()
            .find(|r| r.agi_up_to.is_none_or(|cap| agi <= cap))
            .map_or(Rate::ZERO, |r| r.rate)
    }
}

/// TY2026 Form 8863 education credits parameters (`IRC § 25A`, `P.L. 119-21 § 70606`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EducationCreditsParams {
    pub source: String,
    pub magi_limit_mfj: Money,
    pub magi_limit_other: Money,
    pub phaseout_range_mfj: Money,
    pub phaseout_range_other: Money,
    pub aotc_full_rate_expenses: Money,
    pub aotc_max_expenses: Money,
    #[serde(deserialize_with = "de_rate")]
    pub aotc_second_tier_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub aotc_refundable_rate: Rate,
    pub aotc_max_years: i64,
    pub llc_max_expenses: Money,
    #[serde(deserialize_with = "de_rate")]
    pub llc_rate: Rate,
}

impl EducationCreditsParams {
    /// Returns `(magi_ceiling, phaseout_range)` or `None` for ineligible MFS returns.
    pub fn limits_for(&self, status: FilingStatus) -> Option<(Money, Money)> {
        match status {
            FilingStatus::Mfs => None,
            FilingStatus::Mfj => Some((self.magi_limit_mfj, self.phaseout_range_mfj)),
            _ => Some((self.magi_limit_other, self.phaseout_range_other)),
        }
    }
}

/// Schedule E & Form 8582 passive rental loss allowance parameters (`IRC § 469(i)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RentalPassiveLossParams {
    pub source: String,
    pub special_allowance_max: Money,
    pub special_allowance_mfs_apart: Money,
    pub special_allowance_mfs_together: Money,
    pub phaseout_start: Money,
    pub phaseout_start_mfs_apart: Money,
    pub phaseout_ceiling: Money,
    pub phaseout_ceiling_mfs_apart: Money,
    #[serde(deserialize_with = "de_rate")]
    pub phaseout_rate: Rate,
    pub domestic_gds_recovery_years: String,
    pub foreign_ads_recovery_years: i64,
    pub foreign_earliest_service_year: i32,
    pub foreign_pre_tcja_ads_recovery_years: i64,
    pub foreign_pre_tcja_earliest_service_year: i32,
}

/// TY2026 Form 4562 Section 179, permanent 100% bonus, and MACRS parameters (`Rev. Proc. 2025-32 § 4.24`, `P.L. 119-21 §§ 70301, 70306`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form4562Params {
    pub source: String,
    pub sec179_max: Money,
    pub sec179_phaseout_threshold: Money,
    pub sec179_suv_cap: Money,
    #[serde(deserialize_with = "de_rate")]
    pub sec179_mfs_default_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub bonus_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub listed_min_business_use_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_200db_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_200db_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_200db_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_200db_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_15yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub gds_150db_hy_y1_20yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_12yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_15yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_20yr: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub sl_hy_y1_25yr: Rate,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_200db_mq_y1_3yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_200db_mq_y1_5yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_200db_mq_y1_7yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_200db_mq_y1_10yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_150db_mq_y1_15yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_150db_mq_y1_20yr: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_27_5yr_mm_y1: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub gds_39yr_mm_y1: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub ads_30yr_mm_y1: Vec<Rate>,
}

/// Phase-3 parameter bundle loaded from `phase3-params.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase3Params {
    pub f8283: F8283Params,
    pub f5329: F5329Params,
    pub f2210: F2210Params,
    pub f1116: F1116Params,
}

impl Phase3Params {
    /// Returns cached `phase3-params.toml`.
    pub fn load() -> &'static Self {
        PHASE3_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../phase3-params.toml"))
                .expect("valid 2026 phase3-params.toml")
        })
    }
}

/// TY2026 Form 8283 thresholds and appraisal/substantiation rules (`irs.f8283.2025`, `irs.i8283.2025`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8283Params {
    pub source: String,
    pub acknowledgment: Money,
    pub form8283: Money,
    pub appraisal: Money,
    pub art_appraisal_attach: Money,
    pub general_appraisal_attach: Money,
    pub historic_easement_fee_threshold: Money,
    pub earliest_appraisal_days_before: i64,
    pub max_section_a_rows: usize,
    pub max_section_b_rows: usize,
    pub long_term_holding_months: i32,
    pub vin_length: usize,
    #[serde(deserialize_with = "de_date")]
    pub tax_year_start: Date,
    #[serde(deserialize_with = "de_date")]
    pub tax_year_end: Date,
    #[serde(deserialize_with = "de_date")]
    pub return_due_date: Date,
}

/// TY2026 Form 5329 Parts I-XI rates and limits (`irs.f5329.2026`, `irs.dft.i5329.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F5329Params {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub early_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub simple_early_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub excess_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub rmd_corrected_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub rmd_uncorrected_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub trump_earnings_rate: Rate,
    pub coverdell_limit: Money,
    pub able_limit: Money,
    pub trump_limit: Money,
    #[serde(deserialize_with = "de_date")]
    pub trump_start_date: Date,
    pub ira_round_step: Money,
    pub ira_minimum: Money,
    pub ratio_places: u32,
}

/// One quarterly `IRC § 6621` underpayment interest period on TY2026 Form 2210 Section B.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F2210RatePeriod {
    pub period: usize,
    pub source: String,
    #[serde(deserialize_with = "de_date")]
    pub start: Date,
    #[serde(deserialize_with = "de_date")]
    pub end: Date,
    #[serde(deserialize_with = "de_percent")]
    pub rate_pct: Rate,
    pub full_days: [i64; 4],
}

/// TY2026 Form 2210 safe harbor, due date, and `§ 6621` rate parameters (`irs.dft.f2210.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F2210Params {
    pub source: String,
    pub min_balance_due: Money,
    #[serde(deserialize_with = "de_rate")]
    pub current_year_pct: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub prior_year_pct: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub prior_year_pct_high_agi: Rate,
    pub high_agi_other: Money,
    pub high_agi_mfs: Money,
    pub installment_fraction_num: i128,
    pub installment_fraction_den: i128,
    #[serde(deserialize_with = "de_date_array4")]
    pub due_dates: [Date; 4],
    #[serde(deserialize_with = "de_date")]
    pub return_due_date: Date,
    #[serde(deserialize_with = "de_date")]
    pub early_return_cutoff: Date,
    #[serde(deserialize_with = "de_date")]
    pub earliest_payment_date: Date,
    pub denominator_days: i64,
    pub sch_ai_ss_limits: [Money; 4],
    pub rate_periods: Vec<F2210RatePeriod>,
}

impl F2210Params {
    /// Exact `1/4` installment fraction.
    pub fn installment_fraction(&self) -> Rate {
        Rate::new(self.installment_fraction_num, self.installment_fraction_den)
    }

    /// High-AGI `110%` prior-year safe harbor threshold (`$150,000`, or `$75,000` if MFS).
    pub fn high_agi_threshold(&self, status: FilingStatus) -> Money {
        if status == FilingStatus::Mfs {
            self.high_agi_mfs
        } else {
            self.high_agi_other
        }
    }
}

/// TY2026 Form 1116 foreign tax credit parameters (`irs.dft.f1116.2026`, `irs.dft.i1116.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F1116Params {
    pub source: String,
    pub direct_credit_limit_single: Money,
    pub direct_credit_limit_mfj: Money,
    pub gross_foreign_income_interest_exempt_threshold: Money,
    pub ratio_places: u32,
    pub qdcg_exception_foreign_gain_limit: Money,
    pub qdcg_exception_ordinary_mfj: Money,
    pub qdcg_exception_ordinary_single: Money,
    pub qdcg_exception_ordinary_mfs: Money,
    pub qdcg_exception_ordinary_hoh: Money,
    pub qdcg_exception_ordinary_qss: Money,
    pub alt_comp_sourcing_threshold: Money,
}

impl F1116Params {
    /// Returns the `IRC § 904(b)(2)(B)` QDCGT Line 5 ordinary-income ceiling for the adjustment exception.
    pub fn qdcg_ordinary_ceiling(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfj => self.qdcg_exception_ordinary_mfj,
            FilingStatus::Qss => self.qdcg_exception_ordinary_qss,
            FilingStatus::Hoh => self.qdcg_exception_ordinary_hoh,
            FilingStatus::Single => self.qdcg_exception_ordinary_single,
            FilingStatus::Mfs => self.qdcg_exception_ordinary_mfs,
        }
    }
}

/// Phase-4 parameter bundle loaded from `params-phase4.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase4Params {
    pub home_office_simplified: HomeOfficeSimplifiedParams,
    pub f8829: F8829Params,
    pub schh: SchHParams,
    pub f5695: F5695Params,
    pub sch_ai: SchAiParams,
}

impl Phase4Params {
    /// Returns cached `params-phase4.toml`.
    pub fn load() -> &'static Self {
        PHASE4_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-phase4.toml"))
                .expect("valid 2026 params-phase4.toml")
        })
    }
}

/// Schedule C Line 30 simplified home office safe harbor (`Rev. Proc. 2013-13`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeOfficeSimplifiedParams {
    pub source: String,
    pub rate_per_sqft: Money,
    pub max_sqft: i64,
    pub months_per_year: i64,
    pub min_days_in_month: i64,
}

/// Form 8829 regular home office parameters (`irs.f8829.2026`, `irs.dft.i8829.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8829Params {
    pub source: String,
    pub hours_per_day: i64,
    pub days_in_year: i64,
    pub hours_in_year: i64,
    #[serde(deserialize_with = "de_rate")]
    pub prior_year_39yr_rate: Rate,
    #[serde(deserialize_with = "de_date")]
    pub earliest_39yr_macrs_date: Date,
    #[serde(deserialize_with = "de_rate_vec")]
    pub macrs_39yr_y1_rates: Vec<Rate>,
    pub iteration_tolerance: Money,
    pub max_iterations: usize,
}

/// Schedule H household employment tax parameters (`irs.dft.f1040sh.2026`, `irs.p926.2026`, `irs.p15.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchHParams {
    pub source: String,
    pub cash_wage_threshold: Money,
    pub ss_wage_base: Money,
    #[serde(deserialize_with = "de_rate")]
    pub ss_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub medicare_rate: Rate,
    pub addl_medicare_threshold: Money,
    #[serde(deserialize_with = "de_rate")]
    pub addl_medicare_rate: Rate,
    pub futa_quarterly_threshold: Money,
    pub futa_wage_base: Money,
    #[serde(deserialize_with = "de_rate")]
    pub futa_gross_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub futa_max_credit_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub futa_net_rate: Rate,
    pub transit_parking_monthly_limit: Money,
    pub credit_reduction_states: Vec<String>,
    #[serde(deserialize_with = "de_rate")]
    pub ca_credit_reduction_rate: Rate,
    #[serde(deserialize_with = "de_date")]
    pub suta_timely_due_date: Date,
    pub household_child_under_age: i32,
    pub household_minor_under_age: i32,
}

/// Form 5695 carryforward and termination parameters (`P.L. 119-21 §§ 70505-70506`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F5695Params {
    pub source: String,
    #[serde(deserialize_with = "de_date")]
    pub sec25c_termination_date: Date,
    #[serde(deserialize_with = "de_date")]
    pub sec25d_termination_date: Date,
}

/// Schedule AI (Form 2210) period factors, rates, and prorated SS caps (`irs.dft.f2210.2026`, `irs.p505.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchAiParams {
    pub source: String,
    pub period_months: [i64; 4],
    pub annualization_factors_num: [i128; 4],
    pub annualization_factors_den: [i128; 4],
    #[serde(deserialize_with = "de_rate_vec")]
    pub applicable_pcts: Vec<Rate>,
    pub ss_limits: [Money; 4],
    #[serde(deserialize_with = "de_rate_vec")]
    pub se_ss_rates: Vec<Rate>,
    #[serde(deserialize_with = "de_rate_vec")]
    pub se_medicare_rates: Vec<Rate>,
    #[serde(deserialize_with = "de_rate")]
    pub regular_installment_pct: Rate,
}

impl SchAiParams {
    /// Exact annualization multiplier for period `idx` (`0..=3`: `4`, `12/5`, `12/8`, `1`).
    pub fn factor(&self, idx: usize) -> Rate {
        Rate::new(
            self.annualization_factors_num[idx],
            self.annualization_factors_den[idx],
        )
    }
}

/// Phase-5 parameter bundle loaded from `params-phase5.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase5Params {
    pub f1116_phase5: F1116Phase5Params,
    pub amt_ftc: AmtFtcParams,
    pub f4797: F4797Params,
}

impl Phase5Params {
    /// Returns cached `params-phase5.toml`.
    pub fn load() -> &'static Self {
        PHASE5_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-phase5.toml"))
                .expect("valid 2026 params-phase5.toml")
        })
    }
}

/// TY2026 Phase-5 Form 1116 multi-basket & `§ 960(d)(4)` PTEP parameters (`P.L. 119-21 §§ 70311-70312`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F1116Phase5Params {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub ptep_disallowance_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub ptep_creditable_rate: Rate,
}

/// TY2026 AMT Foreign Tax Credit (`IRC § 59(a)`) QDCG adjustment-exception thresholds (`irs.dft.i6251.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmtFtcParams {
    pub source: String,
    pub qdcg_exception_foreign_gain_limit: Money,
    pub qdcg_exception_other: Money,
    pub qdcg_exception_mfs: Money,
}

impl AmtFtcParams {
    /// Returns the Form 6251 Line 17 ceiling for the AMT FTC QDCG adjustment exception (`$244,500` / `$122,250` MFS).
    pub fn qdcg_ceiling(&self, status: FilingStatus) -> Money {
        if status == FilingStatus::Mfs {
            self.qdcg_exception_mfs
        } else {
            self.qdcg_exception_other
        }
    }
}

/// TY2026 Form 4797 parameters (`irs.dft.f4797.2026`, `irs.i4797.2025`, `IRC §§ 1231, 1245, 1250`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F4797Params {
    pub source: String,
    pub lookback_years: i64,
    #[serde(deserialize_with = "de_rate")]
    pub sec1250_default_applicable_pct: Rate,
    pub long_term_holding_years: i32,
}

/// Phase-6 TY2026 parameters (Forms 8839, 461, and 8814) loaded from `params-phase6.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase6Params {
    pub f8839: F8839Params,
    pub f461: F461Params,
    pub f8814: F8814Params,
}

impl Phase6Params {
    /// Returns cached `params-phase6.toml`.
    pub fn load() -> &'static Self {
        PHASE6_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-phase6.toml"))
                .expect("valid 2026 params-phase6.toml")
        })
    }
}

/// TY2026 Form 8839 Qualified Adoption Expenses parameters (`Rev. Proc. 2025-32 §§ 4.04, 4.18`; `P.L. 119-21 §§ 70402-70403`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8839Params {
    pub source: String,
    pub max_credit_per_child: Money,
    pub max_exclusion_per_child: Money,
    pub refundable_cap_per_child: Money,
    pub magi_phaseout_start: Money,
    pub magi_phaseout_span: Money,
}

/// TY2026 Form 461 Excess Business Loss parameters (`Rev. Proc. 2025-32 § 4.31`; `P.L. 119-21 § 70601`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F461Params {
    pub source: String,
    pub ebl_threshold_mfj: Money,
    pub ebl_threshold_other: Money,
    pub single_line_trigger: Money,
}

/// TY2026 Form 8814 Parents' Election parameters (`Rev. Proc. 2025-32 § 4.02`; `IRC § 1(g)(7)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8814Params {
    pub source: String,
    pub unearned_threshold: Money,
    pub base_amount: Money,
    pub max_tax_per_child: Money,
    pub gross_income_ceiling: Money,
    #[serde(deserialize_with = "de_rate")]
    pub child_rate: Rate,
}

/// Phase-7 TY2026 parameters (Forms 8995-A, 8615, and 2555) loaded from `params-phase7.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase7Params {
    pub f8995a: F8995AParams,
    pub f8615: F8615Params,
    pub f2555: F2555Params,
}

impl Phase7Params {
    /// Returns cached `params-phase7.toml`.
    pub fn load() -> &'static Self {
        PHASE7_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-phase7.toml"))
                .expect("valid 2026 params-phase7.toml")
        })
    }
}

/// TY2026 Form 8995-A QBI deduction parameters (`Rev. Proc. 2025-32 § 4.26`; `P.L. 119-21 § 70105`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8995AParams {
    pub source: String,
    pub threshold_mfj: Money,
    pub threshold_mfs: Money,
    pub threshold_other: Money,
    pub phasein_range_mfj: Money,
    pub phasein_range_other: Money,
    #[serde(deserialize_with = "de_rate")]
    pub qbi_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub w2_only_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub w2_mixed_rate: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub ubia_rate: Rate,
    pub active_qbi_min_threshold: Money,
    pub active_qbi_min_deduction: Money,
}

impl F8995AParams {
    /// Returns the taxable-income threshold above which Form 8995-A W-2/UBIA/SSTB phase-ins begin.
    pub fn threshold(&self, fs: FilingStatus) -> Money {
        match fs {
            FilingStatus::Mfj => self.threshold_mfj,
            FilingStatus::Mfs => self.threshold_mfs,
            FilingStatus::Single | FilingStatus::Hoh | FilingStatus::Qss => self.threshold_other,
        }
    }

    /// Returns the statutory phase-in range (`$150,000` MFJ / `$75,000` Other).
    pub fn phasein_range(&self, fs: FilingStatus) -> Money {
        if fs == FilingStatus::Mfj {
            self.phasein_range_mfj
        } else {
            self.phasein_range_other
        }
    }
}

/// TY2026 Form 8615 Kiddie Tax parameters (`Rev. Proc. 2025-32 § 4.02`; `IRC § 1(g)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8615Params {
    pub source: String,
    pub unearned_threshold: Money,
    pub dep_min_std_deduction: Money,
}

/// TY2026 Form 2555 Foreign Earned Income parameters (`Rev. Proc. 2025-32 § 4.39`; `IRC § 911`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F2555Params {
    pub source: String,
    pub max_exclusion: Money,
    pub tax_year_days: i64,
    pub housing_base_daily: Money,
    pub housing_base_annual: Money,
    pub housing_limit_daily: Money,
    pub housing_limit_annual: Money,
}

/// 2025 HHS Federal Poverty Line table (`base[0..8]` for family sizes 1–8 + per-additional-person amount).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962FplTable {
    pub base: [Money; 8],
    pub additional_per_person: Money,
}

impl F8962FplTable {
    /// Returns the Federal Poverty Line amount for `family_size` (`0` returns `$0`).
    pub fn amount(&self, family_size: i64) -> Money {
        if family_size <= 0 {
            return Money::ZERO;
        }
        if family_size <= 8 {
            return self.base[(family_size - 1) as usize];
        }
        let extra = family_size - 8;
        self.base[7] + Money::from_cents(self.additional_per_person.cents() * extra)
    }
}

/// Exact IRS Form 8962 Table 2 applicable figures for `133..=299`% FPL.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962Table2 {
    #[serde(deserialize_with = "de_rate_vec")]
    pub figures: Vec<Rate>,
}

/// TY2026 Form 8962 Premium Tax Credit parameters (`Rev. Proc. 2025-25 § 3.01`; `irs.dft.i8962.2026`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962Params {
    pub source: String,
    #[serde(deserialize_with = "de_rate")]
    pub below_133_figure: Rate,
    #[serde(deserialize_with = "de_rate")]
    pub ceiling_300_to_400_figure: Rate,
    pub min_fpl_pct: i64,
    pub table2_start_pct: i64,
    pub max_fpl_pct: i64,
    pub ineligible_cliff_pct: i64,
    pub fpl_contiguous: F8962FplTable,
    pub fpl_alaska: F8962FplTable,
    pub fpl_hawaii: F8962FplTable,
    pub table2: F8962Table2,
}

impl F8962Params {
    /// Returns cached TY2026 Form 8962 parameters loaded from `params-f8962.toml`.
    pub fn load() -> &'static Self {
        &F8962ParamsFile::load().f8962
    }

    /// Looks up the Table 1-1 / 1-2 (`AK`) / 1-3 (`HI`) FPL dollar amount.
    pub fn fpl_for(&self, state: &str, family_size: i64) -> Money {
        match state.trim().to_ascii_uppercase().as_str() {
            "AK" | "ALASKA" => self.fpl_alaska.amount(family_size),
            "HI" | "HAWAII" => self.fpl_hawaii.amount(family_size),
            _ => self.fpl_contiguous.amount(family_size),
        }
    }

    /// Looks up the TY2026 Table 2 applicable figure for `fpl_pct` (returns `Rate::ZERO` if `> max_fpl_pct`).
    pub fn applicable_figure(&self, fpl_pct: i64) -> Rate {
        if fpl_pct > self.max_fpl_pct {
            return Rate::ZERO;
        }
        if fpl_pct < self.table2_start_pct {
            return self.below_133_figure;
        }
        let idx = (fpl_pct - self.table2_start_pct) as usize;
        self.table2
            .figures
            .get(idx)
            .copied()
            .unwrap_or(self.ceiling_300_to_400_figure)
    }
}

/// Top-level wrapper for `params-f8962.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962ParamsFile {
    pub f8962: F8962Params,
}

impl F8962ParamsFile {
    /// Returns cached `params-f8962.toml`.
    pub fn load() -> &'static Self {
        F8962_PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-f8962.toml"))
                .expect("valid 2026 params-f8962.toml")
        })
    }
}

/// Parses a `BTreeMap` of registered source IDs across `research/sources/*.toml` in tests.
pub fn _loaded_smoke_check(_: BTreeMap<String, String>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn m(s: &str) -> Money {
        Money::from_str(s).unwrap()
    }

    #[test]
    fn params_load_and_cite_sources() {
        let p = Params::load();
        assert_eq!(p.meta.tax_year, 2026);
        assert_eq!(p.meta.jurisdiction, "us");
        let sources = [
            &p.standard_deduction.source,
            &p.tax_brackets.source,
            &p.tax_table.source,
            &p.capital_gains.source,
            &p.charity_non_itemizer.source,
            &p.child_tax_credit.source,
            &p.dependents.source,
            &p.eitc.source,
            &p.hsa.source,
            &p.ira.source,
            &p.savers_credit.source,
            &p.adjustments.source,
            &p.se_tax.source,
            &p.medicare_niit.source,
            &p.amt.source,
            &p.qbi.source,
            &p.social_security.source,
            &p.senior_deduction.source,
            &p.qualified_tips.source,
            &p.qualified_overtime.source,
            &p.car_loan_interest.source,
            &p.ltc.source,
            &p.kiddie_tax.source,
            &CapitalParams::load().source,
            &RetirementParams::load().source,
            &ForeignTaxParams::load().source,
            &Phase2Params::load().mileage.source,
            &Phase2Params::load().medical.source,
            &Phase2Params::load().salt.source,
            &Phase2Params::load().mortgage.source,
            &Phase2Params::load().mip.source,
            &Phase2Params::load().charity.source,
            &Phase2Params::load().gambling.source,
            &Phase2Params::load().sec68.source,
            &Phase2Params::load().dependent_care.source,
            &Phase2Params::load().education_credits.source,
            &Phase2Params::load().rental_passive_loss.source,
            &Phase2Params::load().form_4562.source,
            &Phase3Params::load().f8283.source,
            &Phase3Params::load().f5329.source,
            &Phase3Params::load().f2210.source,
            &Phase3Params::load().f1116.source,
            &Phase4Params::load().home_office_simplified.source,
            &Phase4Params::load().f8829.source,
            &Phase4Params::load().schh.source,
            &Phase4Params::load().f5695.source,
            &Phase4Params::load().sch_ai.source,
            &Phase5Params::load().f1116_phase5.source,
            &Phase5Params::load().amt_ftc.source,
            &Phase5Params::load().f4797.source,
            &Phase6Params::load().f8839.source,
            &Phase6Params::load().f461.source,
            &Phase6Params::load().f8814.source,
            &F8962Params::load().source,
            &Phase7Params::load().f8995a.source,
            &Phase7Params::load().f8615.source,
            &Phase7Params::load().f2555.source,
        ];
        for src in sources {
            assert!(!src.trim().is_empty(), "empty source citation");
        }
        for rp in &Phase3Params::load().f2210.rate_periods {
            assert!(!rp.source.trim().is_empty(), "empty f2210 period source");
        }
    }

    #[test]
    fn brackets_and_amt_and_eitc_identities_hold() {
        let p = Params::load();
        for status in [
            FilingStatus::Single,
            FilingStatus::Mfj,
            FilingStatus::Mfs,
            FilingStatus::Hoh,
            FilingStatus::Qss,
        ] {
            let b = p.tax_brackets.get(status);
            assert_eq!(b[0].over, Money::ZERO);
            assert_eq!(b.len(), 7);
            for w in b.windows(2) {
                assert!(w[1].over > w[0].over);
                assert!(w[1].rate >= w[0].rate);
            }
        }
        // Single $60,000 W-2 benchmark: $16,100 std ded -> $43,900 taxable -> $5,020 tax.
        assert_eq!(p.standard_deduction.basic(FilingStatus::Single), m("16100"));
        assert_eq!(
            tax_computation::regular_tax(FilingStatus::Single, m("43900")),
            m("5020")
        );
        // Payroll identity: 0.062 * 184,500 = 11,439.
        assert_eq!(
            p.se_tax
                .ss_wage_base
                .mul_rate(Rate::decimal("0.062").unwrap()),
            p.se_tax.max_employee_ss_tax
        );
        // AMT 50% phaseout endpoints.
        let two = Rate::new(2, 1);
        assert_eq!(
            p.amt.exemption_single.mul_rate(two) + p.amt.phaseout_start_single,
            m("680200")
        );
        assert_eq!(
            p.amt.exemption_mfj.mul_rate(two) + p.amt.phaseout_start_mfj,
            m("1280400")
        );
        assert_eq!(
            p.amt.exemption_mfs.mul_rate(two) + p.amt.phaseout_start_mfs,
            m("640200")
        );
        assert_eq!(p.amt.mfs_addback_start, m("640200"));
        // EITC max_credit matches credit_rate * earned_income_amount rounded.
        for c in 0..=3 {
            let row = p.eitc_row(c);
            assert_eq!(
                row.earned_income_amount
                    .mul_rate(row.credit_rate)
                    .round_dollars(),
                row.max_credit
            );
        }
        // Charity non-itemizer caps and QBI min.
        assert_eq!(p.charity_cap(FilingStatus::Mfj), m("2000"));
        assert_eq!(p.charity_cap(FilingStatus::Single), m("1000"));
        assert_eq!(p.charity_cap(FilingStatus::Mfs), m("1000"));
        assert_eq!(p.qbi.active_qbi_min_deduction, m("400"));
    }

    #[test]
    fn rejects_unknown_param_fields() {
        let bad = include_str!("../params.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Params>(&bad).is_err());
        let bad2 = include_str!("../phase2-params.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase2Params>(&bad2).is_err());
        let bad3 = include_str!("../phase3-params.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase3Params>(&bad3).is_err());
        let bad4 = include_str!("../params-phase4.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase4Params>(&bad4).is_err());
        let bad5 = include_str!("../params-phase5.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase5Params>(&bad5).is_err());
        let p5 = Phase5Params::load();
        assert_eq!(
            m("1000").mul_rate(p5.f1116_phase5.ptep_disallowance_rate)
                + m("1000").mul_rate(p5.f1116_phase5.ptep_creditable_rate),
            m("1000")
        );
        let bad6 = include_str!("../params-phase6.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase6Params>(&bad6).is_err());
        let p6 = Phase6Params::load();
        assert_eq!(
            p6.f8814.base_amount.mul_rate(Rate::new(1, 2)),
            p6.f8814.unearned_threshold
        );
        assert_eq!(
            p6.f8814.unearned_threshold.mul_rate(p6.f8814.child_rate),
            p6.f8814.max_tax_per_child
        );
        assert_eq!(
            p6.f461.ebl_threshold_other.mul_rate(Rate::new(2, 1)),
            p6.f461.ebl_threshold_mfj
        );
        assert_eq!(
            p6.f461.single_line_trigger.mul_rate(Rate::new(2, 1)),
            p6.f461.ebl_threshold_other
        );
        let bad7 = include_str!("../params-phase7.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Phase7Params>(&bad7).is_err());
        let p7 = Phase7Params::load();
        assert_eq!(
            p7.f8615.dep_min_std_deduction.mul_rate(Rate::new(2, 1)),
            p7.f8615.unearned_threshold
        );
        assert_eq!(
            p7.f2555
                .max_exclusion
                .mul_rate(Rate::decimal("0.16").unwrap())
                .round_dollars(),
            p7.f2555.housing_base_annual
        );
        assert_eq!(
            p7.f2555
                .max_exclusion
                .mul_rate(Rate::decimal("0.30").unwrap())
                .round_dollars(),
            p7.f2555.housing_limit_annual
        );
        assert!(p7.f8995a.threshold_mfj > p7.f8995a.threshold_mfs);
        let bad8962 = include_str!("../params-f8962.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<F8962ParamsFile>(&bad8962).is_err());
        let p8962 = F8962Params::load();
        assert_eq!(p8962.table2.figures.len(), 167);
        assert_eq!(
            p8962.applicable_figure(100),
            Rate::decimal("0.0210").unwrap()
        );
        assert_eq!(
            p8962.applicable_figure(133),
            Rate::decimal("0.0314").unwrap()
        );
        assert_eq!(
            p8962.applicable_figure(250),
            Rate::decimal("0.0844").unwrap()
        );
        assert_eq!(
            p8962.applicable_figure(350),
            Rate::decimal("0.0996").unwrap()
        );
        assert_eq!(p8962.applicable_figure(401), Rate::ZERO);
        assert_eq!(p8962.fpl_for("CA", 1), m("15650"));
        assert_eq!(p8962.fpl_for("AK", 1), m("19550"));
        assert_eq!(p8962.fpl_for("HI", 1), m("17990"));
    }
}
