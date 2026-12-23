//! Federal rules for tax year 2025.
//!
//! [`register`] installs the cited federal form graph and interview metadata. [`Params::load`]
//! reads the compiled-in yearly parameters once. The exhaustive published Tax Table fixture and
//! synthetic return tests verify the supported calculations; unfinished upstream forms produce
//! explicit unsupported diagnostics. See `research/FEDERAL-2025-VERIFICATION.md` for the audit.

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

pub mod eic_table;
pub mod fbar;
pub mod rental_depreciation;
mod rules;
pub mod tax_computation;
pub use rules::{is_eic_node, register};

/// The parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params.toml");

/// Tax year constant for TY2025 federal calculations.
pub const TAX_YEAR: i32 = 2025;

/// Calendar year-end date for TY2025 (`2025-12-31`).
pub const YEAR_END: t4a_graph::Date = t4a_graph::Date::new(2025, 12, 31);

/// Deserializes an ISO `YYYY-MM-DD` date string into [`t4a_graph::Date`].
fn iso_date<'de, D: Deserializer<'de>>(d: D) -> Result<t4a_graph::Date, D::Error> {
    let s = String::deserialize(d)?;
    s.trim()
        .parse::<t4a_graph::Date>()
        .map_err(serde::de::Error::custom)
}

/// Pub 946 (2025) p.25, p.33 fn.1; Pub 527 (2025) p.14 Table 2-1 fn.1: residential ADS (30 yrs post-2017, 40 yrs 1987-2017).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignRentalAds {
    pub source: String,
    pub recovery_years: u16,
    pub earliest_service_year: i32,
    pub pre_tcja_recovery_years: u16,
    pub pre_tcja_earliest_service_year: i32,
}

/// Filing status, as on Form 1040 page 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

impl FilingStatus {
    pub const ALL: [FilingStatus; 5] = [
        FilingStatus::Single,
        FilingStatus::Mfj,
        FilingStatus::Mfs,
        FilingStatus::Hoh,
        FilingStatus::Qss,
    ];
}

/// One value per filing status; every status is present.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatus<T> {
    pub single: T,
    pub mfj: T,
    pub mfs: T,
    pub hoh: T,
    pub qss: T,
}

impl<T> ByStatus<T> {
    pub fn get(&self, status: FilingStatus) -> &T {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

/// One value per filing status, where an absent status means the item is not allowed for it
/// (e.g. married filing separately for the student loan interest deduction).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByAllowedStatus<T> {
    pub single: Option<T>,
    pub mfj: Option<T>,
    pub mfs: Option<T>,
    pub hoh: Option<T>,
    pub qss: Option<T>,
}

impl<T> ByAllowedStatus<T> {
    pub fn get(&self, status: FilingStatus) -> Option<&T> {
        match status {
            FilingStatus::Single => self.single.as_ref(),
            FilingStatus::Mfj => self.mfj.as_ref(),
            FilingStatus::Mfs => self.mfs.as_ref(),
            FilingStatus::Hoh => self.hoh.as_ref(),
            FilingStatus::Qss => self.qss.as_ref(),
        }
    }
}

/// Deserializes a percent string (`"22"` = 22%) into a [`Rate`].
fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

/// Deserializes a vector of percent strings into `Vec<Rate>`.
fn percent_vec<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Rate>, D::Error> {
    let items = Vec::<String>::deserialize(d)?;
    items
        .into_iter()
        .map(|s| Rate::percent(&s).map_err(serde::de::Error::custom))
        .collect()
}

/// Deserializes a vector of decimal rate strings (`"0.0200"`) into `Vec<Rate>`.
fn decimal_rate_vec<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Rate>, D::Error> {
    let items = Vec::<String>::deserialize(d)?;
    items
        .into_iter()
        .map(|s| Rate::decimal(&s).map_err(serde::de::Error::custom))
        .collect()
}

/// 2024 HHS Federal Poverty Line table used on TY2025 Form 8962 (`irs.i8962.2025`, pp. 8–9).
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

/// Exact IRS TY2025 Form 8962 Table 2 applicable figures for `151..=399`% FPL.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962Table2 {
    #[serde(deserialize_with = "decimal_rate_vec")]
    pub figures: Vec<Rate>,
}

/// TY2025 Form 8962 Premium Tax Credit parameters (`irs.f8962.2025`; `irs.i8962.2025`).
///
/// Retains ARPA/IRA enhanced applicable figures (`0.0000` at `<= 150%` FPL, `0.0850` at
/// `>= 400%` FPL, NO 400% FPL eligibility cliff) and Table 5 repayment caps under `400%` FPL.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962Params {
    pub source: String,
    #[serde(deserialize_with = "decimal_rate")]
    pub below_150_figure: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub at_or_above_400_figure: Rate,
    pub min_fpl_pct: i64,
    pub table2_start_pct: i64,
    pub table2_end_pct: i64,
    pub over_400_code: i64,
    pub repay_cap_under_200_single: Money,
    pub repay_cap_under_200_other: Money,
    pub repay_cap_200_to_299_single: Money,
    pub repay_cap_200_to_299_other: Money,
    pub repay_cap_300_to_399_single: Money,
    pub repay_cap_300_to_399_other: Money,
    pub fpl_contiguous: F8962FplTable,
    pub fpl_alaska: F8962FplTable,
    pub fpl_hawaii: F8962FplTable,
    pub table2: F8962Table2,
}

impl F8962Params {
    /// Returns cached TY2025 Form 8962 parameters loaded from `params-f8962.toml`.
    pub fn load() -> &'static Self {
        static F8962_PARAMS: OnceLock<F8962ParamsFile> = OnceLock::new();
        &F8962_PARAMS
            .get_or_init(|| {
                toml::from_str(include_str!("../params-f8962.toml"))
                    .expect("valid 2025 params-f8962.toml")
            })
            .f8962
    }

    /// Looks up Table 1-1 (48 states & DC), Table 1-2 (`AK`), or Table 1-3 (`HI`) FPL.
    pub fn fpl_for(&self, state: &str, family_size: i64) -> Money {
        match state.trim().to_ascii_uppercase().as_str() {
            "AK" | "ALASKA" => self.fpl_alaska.amount(family_size),
            "HI" | "HAWAII" => self.fpl_hawaii.amount(family_size),
            _ => self.fpl_contiguous.amount(family_size),
        }
    }

    /// Looks up TY2025 Table 2 applicable figure (`<= 150` -> `0.0000`, `>= 400` -> `0.0850`).
    pub fn applicable_figure(&self, fpl_pct: i64) -> Rate {
        if fpl_pct < self.table2_start_pct {
            return self.below_150_figure;
        }
        if fpl_pct > self.table2_end_pct {
            return self.at_or_above_400_figure;
        }
        let idx = (fpl_pct - self.table2_start_pct) as usize;
        self.table2
            .figures
            .get(idx)
            .copied()
            .unwrap_or(self.at_or_above_400_figure)
    }

    /// Looks up TY2025 Table 5 repayment limitation (`None` when `fpl_pct >= 400`).
    pub fn repayment_cap(&self, fpl_pct: i64, is_single: bool) -> Option<Money> {
        if fpl_pct >= 400 {
            None
        } else if fpl_pct < 200 {
            Some(if is_single {
                self.repay_cap_under_200_single
            } else {
                self.repay_cap_under_200_other
            })
        } else if fpl_pct < 300 {
            Some(if is_single {
                self.repay_cap_200_to_299_single
            } else {
                self.repay_cap_200_to_299_other
            })
        } else {
            Some(if is_single {
                self.repay_cap_300_to_399_single
            } else {
                self.repay_cap_300_to_399_other
            })
        }
    }
}

/// Top-level wrapper for `params-f8962.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8962ParamsFile {
    pub f8962: F8962Params,
}

/// TY2025 Form 4797 parameters (`irs.f4797.2025`, `irs.i4797.2025`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F4797Params {
    pub source: String,
    pub lookback_years: i32,
    #[serde(deserialize_with = "decimal_rate")]
    pub sec1250_default_applicable_pct: Rate,
    pub long_term_holding_years: i32,
}

/// TY2025 Form 8829 parameters (`irs.i1040sc.2025`, `irs.p946.2025`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8829Params {
    pub source: String,
    pub hours_per_day: i64,
    pub days_in_year: i64,
    pub hours_in_year: i64,
    #[serde(deserialize_with = "decimal_rate")]
    pub prior_year_39yr_rate: Rate,
    #[serde(deserialize_with = "iso_date")]
    pub earliest_39yr_macrs_date: t4a_graph::Date,
    #[serde(deserialize_with = "decimal_rate_vec")]
    pub macrs_39yr_y1_rates: Vec<Rate>,
    pub iteration_tolerance: Money,
    pub max_iterations: usize,
}

/// TY2025 Form 461 parameters (`irs.rp-24-40.2024 § 2.32`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F461Params {
    pub source: String,
    pub ebl_threshold_mfj: Money,
    pub ebl_threshold_other: Money,
    pub single_line_trigger: Money,
}

/// TY2025 Schedule H parameters (`irs.i1040gi.2025`, `irs.rp-24-40.2024 § 2.17`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchHParams {
    pub source: String,
    pub cash_wage_threshold: Money,
    pub ss_wage_base: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub ss_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub medicare_rate: Rate,
    pub addl_medicare_threshold: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub addl_medicare_rate: Rate,
    pub futa_quarterly_threshold: Money,
    pub futa_wage_base: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub futa_gross_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub futa_max_credit_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub futa_net_rate: Rate,
    pub transit_parking_monthly_limit: Money,
    pub credit_reduction_states: Vec<String>,
    #[serde(deserialize_with = "iso_date")]
    pub suta_timely_due_date: t4a_graph::Date,
    pub household_child_under_age: i32,
    pub household_minor_under_age: i32,
}

/// Compiled-in TY2025 Category B Batch 3 parameter tables (`params-batch3.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch3Params {
    pub f4797: F4797Params,
    pub f8829: F8829Params,
    pub f461: F461Params,
    pub schh: SchHParams,
}

impl Batch3Params {
    /// Returns the parsed, compiled-in TY2025 Batch 3 parameters.
    pub fn load() -> &'static Batch3Params {
        static PARAMS: OnceLock<Batch3Params> = OnceLock::new();
        PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-batch3.toml"))
                .expect("compiled-in params-batch3.toml must parse")
        })
    }
}

/// TY2025 Form 5695 parameters (`congress.usc26.2026 §§ 25C, 25D; P.L. 119-21 §§ 70505-70506`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F5695Params {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub credit_rate: Rate,
    pub fuel_cell_per_half_kw: Money,
    pub sec25c_general_annual_cap: Money,
    pub sec25c_energy_property_item_cap: Money,
    pub sec25c_windows_cap: Money,
    pub sec25c_door_per_item_cap: Money,
    pub sec25c_doors_aggregate_cap: Money,
    pub sec25c_heat_pump_biomass_cap: Money,
    pub sec25c_home_energy_audit_cap: Money,
}

/// TY2025 Form 8839 parameters (`irs.rp-24-40.2024 §§ 2.04, 2.19; P.L. 119-21 §§ 70402-70403`).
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

/// TY2025 Form 8814 parameters (`irs.rp-24-40.2024 § 2.02; IRC § 1(g)(7)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8814Params {
    pub source: String,
    pub base_amount: Money,
    pub unearned_threshold: Money,
    pub gross_income_ceiling: Money,
    #[serde(deserialize_with = "percent")]
    pub child_rate: Rate,
    pub max_tax_per_child: Money,
}

/// TY2025 Form 8615 parameters (`irs.rp-24-40.2024 § 2.02; irs.i8615.2025; IRC § 1(g)`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8615Params {
    pub source: String,
    pub dep_min_std_deduction: Money,
    pub unearned_threshold: Money,
}

/// TY2025 Form 2555 parameters (`irs.rp-24-40.2024 § 2.39; IRC § 911`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F2555Params {
    pub source: String,
    pub max_exclusion: Money,
    #[serde(deserialize_with = "percent")]
    pub housing_base_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub housing_limit_rate: Rate,
    pub days_in_year: i64,
}

impl F2555Params {
    pub fn housing_base_annual(&self) -> Money {
        self.max_exclusion.mul_rate_dollars(self.housing_base_rate)
    }

    pub fn housing_limit_annual(&self) -> Money {
        self.max_exclusion.mul_rate_dollars(self.housing_limit_rate)
    }
}

/// Compiled-in TY2025 Category B Batch 4 parameter tables (`params-batch4.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch4Params {
    pub f5695: F5695Params,
    pub f8839: F8839Params,
    pub f8814: F8814Params,
    pub f8615: F8615Params,
    pub f2555: F2555Params,
}

impl Batch4Params {
    /// Returns the parsed, compiled-in TY2025 Batch 4 parameters.
    pub fn load() -> &'static Batch4Params {
        static PARAMS: OnceLock<Batch4Params> = OnceLock::new();
        PARAMS.get_or_init(|| {
            toml::from_str(include_str!("../params-batch4.toml"))
                .expect("compiled-in params-batch4.toml must parse")
        })
    }
}

/// Deserializes a decimal number (`"27.5"`) into an exact [`Rate`].
fn decimal_rate<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::decimal(&s).map_err(serde::de::Error::custom)
}

/// Deserializes an exact fraction `"n/d"` (`"2/3"`) into a [`Rate`], for rates no finite
/// decimal expresses.
fn fraction<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    let (n, den) = s
        .split_once('/')
        .ok_or_else(|| serde::de::Error::custom(format!("expected n/d, got {s:?}")))?;
    let parse = |x: &str| x.trim().parse::<i128>().map_err(serde::de::Error::custom);
    let (n, den) = (parse(n)?, parse(den)?);
    if den <= 0 {
        return Err(serde::de::Error::custom("denominator must be positive"));
    }
    Ok(Rate::new(n, den))
}

/// A bracket row: income over `over` is taxed at `rate` (until the next row's `over`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

/// A phase-out range in MAGI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseOut {
    pub start: Money,
    pub end: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBrackets {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBrackets {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTable {
    pub source: String,
    pub note: String,
    pub use_table_below: Money,
    pub small_rows: Vec<Money>,
    pub narrow_rows_below: Money,
    pub narrow_width: Money,
    pub regular_width: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGains {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub rate_zero: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_fifteen: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_twenty: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_twenty_five: Rate,
    pub zero_rate_max: ByStatus<Money>,
    pub fifteen_rate_max: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalLoss {
    pub source: String,
    pub note: String,
    pub limit: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KiddieTax {
    pub source: String,
    pub note: String,
    pub unearned_income_threshold: Money,
    pub election_min: Money,
    pub election_max: Money,
    pub under_age: i32,
    pub student_under_age: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeduction {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
    pub additional_married: Money,
    pub additional_unmarried: Money,
    /// ISO date: "65 or older" means born before this date.
    pub aged_born_before: String,
    pub dependent_min: Money,
    pub dependent_earned_add: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Salt {
    pub source: String,
    pub note: String,
    pub cap: Money,
    pub floor: Money,
    pub mfs_divisor: u32,
    #[serde(deserialize_with = "percent")]
    pub phase_down_rate: Rate,
    pub phase_down_threshold: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Medical {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub agi_floor_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudentLoanInterest {
    pub source: String,
    pub note: String,
    pub max_deduction: Money,
    pub phaseout_start: ByAllowedStatus<Money>,
    pub phaseout_range: ByAllowedStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Qbi {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
    pub threshold: ByStatus<Money>,
    pub phase_in_end: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TipsDeduction {
    pub source: String,
    pub note: String,
    pub max_deduction: Money,
    pub phaseout_start: ByAllowedStatus<Money>,
    pub step: Money,
    pub reduction_per_step: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OvertimeDeduction {
    pub source: String,
    pub note: String,
    pub max_deduction: ByAllowedStatus<Money>,
    pub phaseout_start: ByAllowedStatus<Money>,
    pub step: Money,
    pub reduction_per_step: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarLoanInterestDeduction {
    pub source: String,
    pub note: String,
    pub max_deduction: Money,
    pub phaseout_start: ByStatus<Money>,
    pub step: Money,
    pub reduction_per_step: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeniorDeduction {
    pub source: String,
    pub note: String,
    pub amount: Money,
    /// ISO date: qualifies if born before this date.
    pub born_before: String,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    pub phaseout_start: ByAllowedStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildTaxCredit {
    pub source: String,
    pub note: String,
    pub per_child: Money,
    pub per_other_dependent: Money,
    pub phaseout_start: ByStatus<Money>,
    pub phaseout_step: Money,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    pub actc_max_per_child: Money,
    pub actc_earned_income_threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub actc_rate: Rate,
}

/// EITC amounts for one number of qualifying children (3 means three or more).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EitcRow {
    pub children: u8,
    pub earned_income_amount: Money,
    pub max_credit: Money,
    #[serde(deserialize_with = "percent")]
    pub credit_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    pub phaseout_start_mfj: Money,
    pub phaseout_end_mfj: Money,
    pub phaseout_start_other: Money,
    pub phaseout_end_other: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eitc {
    pub no_child_min_age: i32,
    pub no_child_max_age: i32,
    pub source: String,
    pub note: String,
    pub investment_income_limit: Money,
    pub schedule: Vec<EitcRow>,
}

impl Eitc {
    /// The row for `children` qualifying children (three or more share a row).
    pub fn row(&self, children: u8) -> &EitcRow {
        let n = children.min(3);
        self.schedule
            .iter()
            .find(|r| r.children == n)
            .expect("params.toml has EITC rows 0..=3 (checked by tests)")
    }
}

/// A Form 2441 line 8 row; `agi_up_to` is absent on the last ("no limit") row.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentCareRateRow {
    pub agi_up_to: Option<Money>,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentCare {
    pub source: String,
    pub note: String,
    pub expense_limit_one: Money,
    pub expense_limit_two_or_more: Money,
    pub deemed_monthly_income_one: Money,
    pub deemed_monthly_income_two_or_more: Money,
    pub benefit_exclusion: ByStatus<Money>,
    pub rate_table: Vec<DependentCareRateRow>,
}

impl DependentCare {
    /// The Form 2441 line 8 decimal for `agi` (line 7).
    pub fn rate_for(&self, agi: Money) -> Rate {
        self.rate_table
            .iter()
            .find(|row| row.agi_up_to.is_none_or(|top| agi <= top))
            .expect("params.toml rate_table ends with a no-limit row (checked by tests)")
            .rate
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EducationCredits {
    pub source: String,
    pub note: String,
    pub magi_limit: ByAllowedStatus<Money>,
    pub phaseout_range: ByAllowedStatus<Money>,
    pub aotc_full_rate_expenses: Money,
    pub aotc_max_expenses: Money,
    #[serde(deserialize_with = "percent")]
    pub aotc_second_tier_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub aotc_refundable_rate: Rate,
    pub aotc_max_years: u32,
    pub llc_max_expenses: Money,
    #[serde(deserialize_with = "percent")]
    pub llc_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amt {
    pub source: String,
    pub note: String,
    pub exemption: ByStatus<Money>,
    pub phaseout_start: ByStatus<Money>,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_low: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_high: Rate,
    pub rate_breakpoint: ByStatus<Money>,
    pub mfs_addback_start: Money,
    pub child_exemption_add: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelfEmployment {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub net_earnings_factor: Rate,
    pub min_net_earnings: Money,
    pub ss_wage_base: Money,
    #[serde(deserialize_with = "percent")]
    pub ss_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub medicare_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub deduction_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdditionalMedicare {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
    pub threshold: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Niit {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
    pub threshold: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EstimatedTax {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub current_year_pct: Rate,
    #[serde(deserialize_with = "fraction")]
    pub current_year_fraction_farm_fish: Rate,
    #[serde(deserialize_with = "percent")]
    pub prior_year_pct: Rate,
    #[serde(deserialize_with = "percent")]
    pub prior_year_pct_high_agi: Rate,
    pub high_agi_threshold: ByStatus<Money>,
    pub min_balance_due: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hsa {
    pub catch_up_age: i32,
    #[serde(deserialize_with = "percent")]
    pub distribution_additional_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub testing_additional_rate: Rate,
    pub source: String,
    pub note: String,
    pub self_only: Money,
    pub family: Money,
    pub catch_up: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ira {
    pub source: String,
    pub note: String,
    pub contribution_limit: Money,
    pub catch_up: Money,
    pub covered_phaseout: ByStatus<PhaseOut>,
    pub spouse_covered_phaseout: ByAllowedStatus<PhaseOut>,
    pub roth_phaseout: ByStatus<PhaseOut>,
}

/// Standard mileage rates, dollars per mile.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mileage {
    pub source: String,
    pub note: String,
    pub business: Money,
    pub medical_moving: Money,
    pub charitable: Money,
}

/// Rental real estate and passive activity loss parameters (Schedule E / Form 8582).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RentalPassiveLoss {
    pub source: String,
    pub special_allowance_max: Money,
    pub special_allowance_mfs_apart: Money,
    pub special_allowance_mfs_together: Money,
    pub phaseout_start: Money,
    pub phaseout_start_mfs_apart: Money,
    pub phaseout_ceiling: Money,
    pub phaseout_ceiling_mfs_apart: Money,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub domestic_gds_recovery_years: Rate,
    pub foreign_ads_recovery_years: u16,
}

/// Form 4562 (Depreciation and Amortization) parameters for TY2025.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form4562Params {
    pub source: String,
    pub note: String,
    pub sec179_max: Money,
    pub sec179_phaseout_threshold: Money,
    pub sec179_suv_cap: Money,
    #[serde(deserialize_with = "percent")]
    pub sec179_mfs_default_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub bonus_post_jan19_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub bonus_pre_jan20_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub bonus_long_prod_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub listed_min_business_use_rate: Rate,
    pub auto_year1_with_bonus: Money,
    pub auto_year1_no_bonus: Money,
    pub auto_year2: Money,
    pub auto_year3: Money,
    pub auto_year4_plus: Money,
    #[serde(deserialize_with = "percent")]
    pub gds_200db_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_200db_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_200db_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_200db_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_15yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub gds_150db_hy_y1_20yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_3yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_5yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_7yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_10yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_12yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_15yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_20yr: Rate,
    #[serde(deserialize_with = "percent")]
    pub sl_hy_y1_25yr: Rate,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_200db_mq_y1_3yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_200db_mq_y1_5yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_200db_mq_y1_7yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_200db_mq_y1_10yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_150db_mq_y1_15yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_150db_mq_y1_20yr: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_27_5yr_mm_y1: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub gds_39yr_mm_y1: Vec<Rate>,
    #[serde(deserialize_with = "percent_vec")]
    pub ads_30yr_mm_y1: Vec<Rate>,
}

/// All TY2025 federal parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub foreign_rental_ads: ForeignRentalAds,
    pub rental_passive_loss: RentalPassiveLoss,
    pub form_4562: Form4562Params,
    pub savers_credit: SaversCredit,
    pub social_security: SocialSecurity,
    pub schedule_b: ScheduleB,
    pub elective_deferral: ElectiveDeferral,
    pub core: Core,
    pub tax_brackets: TaxBrackets,
    pub tax_table: TaxTable,
    pub capital_gains: CapitalGains,
    pub capital_loss: CapitalLoss,
    pub kiddie_tax: KiddieTax,
    pub standard_deduction: StandardDeduction,
    pub salt: Salt,
    pub medical: Medical,
    pub student_loan_interest: StudentLoanInterest,
    pub qbi: Qbi,
    pub tips_deduction: TipsDeduction,
    pub overtime_deduction: OvertimeDeduction,
    pub car_loan_interest_deduction: CarLoanInterestDeduction,
    pub senior_deduction: SeniorDeduction,
    pub child_tax_credit: ChildTaxCredit,
    pub eitc: Eitc,
    pub dependent_care: DependentCare,
    pub education_credits: EducationCredits,
    pub amt: Amt,
    pub self_employment: SelfEmployment,
    pub additional_medicare: AdditionalMedicare,
    pub niit: Niit,
    pub estimated_tax: EstimatedTax,
    pub hsa: Hsa,
    pub ira: Ira,
    pub mileage: Mileage,
    pub home_office_simplified: HomeOfficeSimplified,
    pub business_meals: BusinessMeals,
    pub ltc_premium_limit: LtcPremiumLimit,
    pub es_2026: Es2026,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaversCredit {
    pub source: String,
    pub max_contribution: Money,
    pub latest_birth_date: String,
    pub half_limit: ByStatus<Money>,
    pub fifth_limit: ByStatus<Money>,
    pub tenth_limit: ByStatus<Money>,
    #[serde(deserialize_with = "percent")]
    pub half_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub fifth_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub tenth_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeOfficeSimplified {
    pub source: String,
    pub note: String,
    pub rate_per_sqft: Money,
    pub max_sqft: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessMeals {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LtcPremiumLimit {
    pub source: String,
    pub note: String,
    pub age_40_or_under: Money,
    pub age_41_50: Money,
    pub age_51_60: Money,
    pub age_61_70: Money,
    pub age_71_plus: Money,
}

impl LtcPremiumLimit {
    pub fn limit_for_age(&self, age: i32) -> Money {
        if age <= 40 {
            self.age_40_or_under
        } else if age <= 50 {
            self.age_41_50
        } else if age <= 60 {
            self.age_51_60
        } else if age <= 70 {
            self.age_61_70
        } else {
            self.age_71_plus
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharityNonItemizer {
    pub mfj: Money,
    pub other: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Es2026RateSchedules {
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl Es2026RateSchedules {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Es2026 {
    pub source: String,
    pub note: String,
    pub ss_wage_base: Money,
    #[serde(deserialize_with = "percent")]
    pub net_earnings_factor: Rate,
    #[serde(deserialize_with = "percent")]
    pub ss_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub medicare_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub deduction_rate: Rate,
    pub standard_deduction: ByStatus<Money>,
    pub additional_married: Money,
    pub additional_unmarried: Money,
    pub charity_non_itemizer: CharityNonItemizer,
    pub rate_schedule: Es2026RateSchedules,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSecurity {
    pub source: String,
    pub base: ByStatus<Money>,
    pub band: ByStatus<Money>,
    #[serde(deserialize_with = "percent")]
    pub half_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub taxable_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectiveDeferral {
    pub source: String,
    pub note: String,
    pub limit: Money,
    pub simple_only_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleB {
    pub source: String,
    pub filing_threshold: Money,
}

/// Constants used by the form and eligibility worksheets, with primary-source citations.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Core {
    pub source: String,
    pub educator_limit: Money,
    pub dependent_gross_income_limit: Money,
    pub child_age_limit: i32,
    pub student_age_limit: i32,
    pub ctc_age_limit: i32,
    pub ira_catchup_age: i32,
    pub ira_round_step: Money,
    pub ira_minimum: Money,
    #[serde(deserialize_with = "percent")]
    pub employee_ss_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub employee_medicare_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub early_distribution_rate: Rate,
    pub actc_alternative_children: i64,
}

impl Params {
    /// The compiled-in TY2025 parameters, parsed once.
    pub fn load() -> &'static Params {
        static PARAMS: OnceLock<Params> = OnceLock::new();
        PARAMS.get_or_init(|| {
            Params::parse(PARAMS_TOML).expect("params.toml is valid (checked by tests)")
        })
    }

    pub fn parse(text: &str) -> Result<Params, toml::de::Error> {
        toml::from_str(text)
    }
}

/// Regular tax on `taxable_income` from the bracket rows, in exact cents (no Tax Table lookup).
pub fn bracket_tax(brackets: &[Bracket], taxable_income: Money) -> Money {
    let mut tax = Money::ZERO;
    for (i, row) in brackets.iter().enumerate() {
        if taxable_income <= row.over {
            break;
        }
        let top = brackets
            .get(i + 1)
            .map_or(taxable_income, |next| next.over.min(taxable_income));
        tax += (top - row.over).mul_rate(row.rate);
    }
    tax
}

#[cfg(test)]
mod tests {
    use super::*;
    use FilingStatus::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn pct(s: &str) -> Rate {
        Rate::percent(s).unwrap()
    }

    #[test]
    fn params_file_parses() {
        Params::parse(PARAMS_TOML).unwrap();
        let p = Params::load();
        assert_eq!(*p.standard_deduction.basic.get(Mfj), d(31_500));
    }

    /// docs/CONVENTIONS.md#citations: every value group carries a non-empty `source`.
    #[test]
    fn every_group_has_a_source_citation() {
        let doc: toml::Table = toml::from_str(PARAMS_TOML).unwrap();
        assert!(
            doc.len() >= 25,
            "expected every parameter group, got {}",
            doc.len()
        );
        for (name, value) in &doc {
            let table = value
                .as_table()
                .unwrap_or_else(|| panic!("top-level `{name}` must be a group table"));
            let source = table
                .get("source")
                .and_then(|s| s.as_str())
                .unwrap_or_else(|| panic!("group `{name}` has no `source`"));
            assert!(
                source.trim().len() > 10,
                "group `{name}` has an empty or trivial source citation"
            );
        }
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let typo = PARAMS_TOML.replace("per_other_dependent", "per_other_dependant");
        assert!(Params::parse(&typo).is_err());
        let bad_f8962 = include_str!("../params-f8962.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<F8962ParamsFile>(&bad_f8962).is_err());
        let bad_b3 = include_str!("../params-batch3.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Batch3Params>(&bad_b3).is_err());
        let bad_b4 = include_str!("../params-batch4.toml").to_string() + "\nextra_field = true\n";
        assert!(toml::from_str::<Batch4Params>(&bad_b4).is_err());
    }

    #[test]
    fn batch4_2025_params_match_published_constants() {
        let p = Batch4Params::load();
        assert_eq!(p.f5695.credit_rate, pct("30"));
        assert_eq!(p.f5695.fuel_cell_per_half_kw, d(500));
        assert_eq!(p.f5695.sec25c_general_annual_cap, d(1_200));
        assert_eq!(p.f5695.sec25c_windows_cap, d(600));
        assert_eq!(p.f5695.sec25c_door_per_item_cap, d(250));
        assert_eq!(p.f5695.sec25c_doors_aggregate_cap, d(500));
        assert_eq!(p.f5695.sec25c_heat_pump_biomass_cap, d(2_000));
        assert_eq!(p.f5695.sec25c_home_energy_audit_cap, d(150));
        assert_eq!(p.f8839.max_credit_per_child, d(17_280));
        assert_eq!(p.f8839.max_exclusion_per_child, d(17_280));
        assert_eq!(p.f8839.refundable_cap_per_child, d(5_000));
        assert_eq!(p.f8839.magi_phaseout_start, d(259_190));
        assert_eq!(p.f8839.magi_phaseout_span, d(40_000));
        assert_eq!(p.f8814.base_amount, d(2_700));
        assert_eq!(p.f8814.unearned_threshold, d(1_350));
        assert_eq!(p.f8814.gross_income_ceiling, d(13_500));
        assert_eq!(p.f8814.child_rate, pct("10"));
        assert_eq!(p.f8814.max_tax_per_child, d(135));
        assert_eq!(p.f8615.dep_min_std_deduction, d(1_350));
        assert_eq!(p.f8615.unearned_threshold, d(2_700));
        assert_eq!(p.f2555.max_exclusion, d(130_000));
        assert_eq!(p.f2555.housing_base_annual(), d(20_800));
        assert_eq!(p.f2555.housing_limit_annual(), d(39_000));
        assert_eq!(p.f2555.days_in_year, 365);
    }

    #[test]
    fn batch3_2025_params_match_published_constants() {
        let p = Batch3Params::load();
        assert_eq!(p.f4797.lookback_years, 5);
        assert_eq!(p.f8829.macrs_39yr_y1_rates.len(), 12);
        assert_eq!(
            p.f8829.prior_year_39yr_rate,
            Rate::decimal("0.02564").unwrap()
        );
        assert_eq!(p.f461.ebl_threshold_other, d(313_000));
        assert_eq!(p.f461.ebl_threshold_mfj, d(626_000));
        assert_eq!(p.f461.single_line_trigger, d(156_500));
        assert_eq!(p.schh.cash_wage_threshold, d(2_800));
        assert_eq!(p.schh.ss_wage_base, d(176_100));
        assert_eq!(p.schh.transit_parking_monthly_limit, d(325));
        assert_eq!(
            p.schh.suta_timely_due_date,
            t4a_graph::Date::new(2026, 4, 15)
        );
        assert!(p.schh.credit_reduction_states.contains(&"CA".to_string()));
        assert!(p.schh.credit_reduction_states.contains(&"VI".to_string()));
    }

    #[test]
    fn f8962_2025_params_match_published_tables() {
        let p = F8962Params::load();
        assert!(p.source.contains("irs.i8962.2025"));
        assert_eq!(p.table2.figures.len(), 249);
        assert_eq!(p.applicable_figure(100), Rate::decimal("0.0000").unwrap());
        assert_eq!(p.applicable_figure(150), Rate::decimal("0.0000").unwrap());
        assert_eq!(p.applicable_figure(151), Rate::decimal("0.0004").unwrap());
        assert_eq!(p.applicable_figure(200), Rate::decimal("0.0200").unwrap());
        assert_eq!(p.applicable_figure(250), Rate::decimal("0.0400").unwrap());
        assert_eq!(p.applicable_figure(300), Rate::decimal("0.0600").unwrap());
        assert_eq!(p.applicable_figure(350), Rate::decimal("0.0725").unwrap());
        assert_eq!(p.applicable_figure(399), Rate::decimal("0.0848").unwrap());
        assert_eq!(p.applicable_figure(400), Rate::decimal("0.0850").unwrap());
        assert_eq!(p.applicable_figure(401), Rate::decimal("0.0850").unwrap());
        assert_eq!(p.fpl_for("CA", 1), d(15_060));
        assert_eq!(p.fpl_for("CA", 4), d(31_200));
        assert_eq!(p.fpl_for("CA", 11), d(68_860));
        assert_eq!(p.fpl_for("AK", 1), d(18_810));
        assert_eq!(p.fpl_for("AK", 11), d(86_110));
        assert_eq!(p.fpl_for("HI", 1), d(17_310));
        assert_eq!(p.fpl_for("HI", 11), d(79_210));
        assert_eq!(p.repayment_cap(199, true), Some(d(375)));
        assert_eq!(p.repayment_cap(199, false), Some(d(750)));
        assert_eq!(p.repayment_cap(200, true), Some(d(975)));
        assert_eq!(p.repayment_cap(299, false), Some(d(1_950)));
        assert_eq!(p.repayment_cap(300, true), Some(d(1_625)));
        assert_eq!(p.repayment_cap(399, false), Some(d(3_250)));
        assert_eq!(p.repayment_cap(400, true), None);
        assert_eq!(p.repayment_cap(401, false), None);
    }

    #[test]
    fn brackets_start_at_zero_and_ascend() {
        let p = Params::load();
        for status in FilingStatus::ALL {
            let rows = p.tax_brackets.get(status);
            assert_eq!(rows.len(), 7, "{status:?}");
            assert_eq!(rows[0].over, Money::ZERO);
            for pair in rows.windows(2) {
                assert!(pair[0].over < pair[1].over && pair[0].rate < pair[1].rate);
            }
        }
    }

    /// i1040 (2025) p.80, 2025 Tax Computation Worksheet: at the bottom of each row,
    /// rate x income - subtraction equals the bracket tax.
    #[test]
    fn i1040_2025_tax_computation_worksheet_matches_brackets() {
        let p = Params::load();
        // (status, row floor, rate, subtraction in cents)
        let rows: &[(FilingStatus, i64, &str, i64)] = &[
            (Single, 100_000, "22", 508_600),
            (Single, 103_350, "24", 715_300),
            (Single, 197_300, "32", 2_293_700),
            (Single, 250_525, "35", 3_045_275),
            (Single, 626_350, "37", 4_297_975),
            (Mfj, 100_000, "22", 1_017_200),
            (Mfj, 206_700, "24", 1_430_600),
            (Mfj, 394_600, "32", 4_587_400),
            (Mfj, 501_050, "35", 6_090_550),
            (Mfj, 751_600, "37", 7_593_750),
            (Mfs, 375_800, "37", 3_796_875),
            (Hoh, 100_000, "22", 682_500),
            (Hoh, 103_350, "24", 889_200),
            (Hoh, 197_300, "32", 2_467_600),
            (Hoh, 250_500, "35", 3_219_100),
            (Hoh, 626_350, "37", 4_471_800),
        ];
        for &(status, floor, rate, sub) in rows {
            for income in [d(floor), d(floor + 1_000)] {
                let expected = income.mul_rate(pct(rate)) - Money::from_cents(sub);
                let brackets = p.tax_brackets.get(status);
                assert_eq!(
                    bracket_tax(brackets, income),
                    expected,
                    "{status:?} {income}"
                );
            }
        }
        assert_eq!(p.tax_brackets.qss, p.tax_brackets.mfj);
    }

    /// Rev. Proc. 2024-40 §2.01 Table 3: "Over $626,350 ... $188,769.75 plus 37%".
    #[test]
    fn rev_proc_2024_40_table_3_top_bracket_base() {
        let single = &Params::load().tax_brackets.single;
        assert_eq!(
            bracket_tax(single, d(626_350)),
            Money::from_cents(18_876_975)
        );
    }

    /// Rev. Proc. 2024-40 §2.06: max credit = credit rate x earned income amount (rounded), and
    /// completed phase-out = threshold + max credit / phase-out rate (to the dollar).
    #[test]
    fn eitc_rows_are_internally_consistent() {
        let eitc = &Params::load().eitc;
        assert_eq!(eitc.schedule.len(), 4);
        for (i, row) in eitc.schedule.iter().enumerate() {
            assert_eq!(usize::from(row.children), i);
            let max = row
                .earned_income_amount
                .mul_rate(row.credit_rate)
                .round_dollars();
            assert_eq!(max, row.max_credit, "children={}", row.children);
            for (start, end) in [
                (row.phaseout_start_mfj, row.phaseout_end_mfj),
                (row.phaseout_start_other, row.phaseout_end_other),
            ] {
                let lost = (end - start).mul_rate(row.phaseout_rate);
                assert!(
                    (lost - row.max_credit).abs() <= d(1),
                    "children={}",
                    row.children
                );
            }
        }
        assert_eq!(eitc.row(5).max_credit, d(8_046));
    }

    /// Rev. Proc. 2024-40 §2.11 complete phase-out amounts: start + exemption / 25%.
    #[test]
    fn amt_exemption_fully_phases_out_where_rev_proc_says() {
        let amt = &Params::load().amt;
        for (status, complete) in [(Single, 978_750), (Mfj, 1_800_700), (Mfs, 900_350)] {
            let gone = *amt.phaseout_start.get(status)
                + amt.exemption.get(status).mul_rate(Rate::new(4, 1));
            assert_eq!(gone, d(complete), "{status:?}");
        }
        assert_eq!(amt.mfs_addback_start, d(900_350));
    }

    #[test]
    fn dependent_care_table_matches_form_2441_line_8() {
        let dc = &Params::load().dependent_care;
        assert_eq!(dc.rate_for(d(15_000)), pct("35"));
        assert_eq!(dc.rate_for(Money::from_cents(1_500_001)), pct("34"));
        assert_eq!(dc.rate_for(d(43_000)), pct("21"));
        assert_eq!(dc.rate_for(d(43_001)), pct("20"));
        assert!(dc.rate_table.last().unwrap().agi_up_to.is_none());
    }

    #[test]
    fn statuses_that_cannot_claim_are_absent() {
        let p = Params::load();
        assert!(p.student_loan_interest.phaseout_start.get(Mfs).is_none());
        assert!(p.tips_deduction.phaseout_start.get(Mfs).is_none());
        assert!(p.overtime_deduction.max_deduction.get(Mfs).is_none());
        assert!(p.senior_deduction.phaseout_start.get(Mfs).is_none());
        assert!(p.education_credits.magi_limit.get(Mfs).is_none());
        assert!(p.education_credits.phaseout_range.get(Mfs).is_none());
        assert_eq!(
            *p.car_loan_interest_deduction.phaseout_start.get(Mfs),
            d(100_000)
        );
        for status in [Single, Mfj, Hoh, Qss] {
            assert!(p.student_loan_interest.phaseout_start.get(status).is_some());
            assert!(p.senior_deduction.phaseout_start.get(status).is_some());
            assert!(p.education_credits.magi_limit.get(status).is_some());
            assert!(p.education_credits.phaseout_range.get(status).is_some());
        }
    }

    #[test]
    fn exact_rates_and_fractions() {
        let p = Params::load();
        assert_eq!(
            p.self_employment.net_earnings_factor,
            Rate::new(9235, 10_000)
        );
        assert_eq!(
            p.estimated_tax.current_year_fraction_farm_fish,
            Rate::new(2, 3)
        );
        assert_eq!(p.mileage.business, Money::from_cents(70));
        assert_eq!(*p.niit.threshold.get(Qss), d(250_000));
        assert_eq!(*p.additional_medicare.threshold.get(Qss), d(200_000));
    }
}
