//! New York State rules and parameters for tax year 2025.
//!
//! This crate holds the year's New York State parameters: `params.toml`, compiled in with `include_str!`
//! and deserialized into typed groups by [`Params::load`]. Every group carries a `source` citation
//! into documents registered in `research/sources/ny-2025.toml` (docs/CONVENTIONS.md#parameters).

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

pub mod credits;
pub mod interview_catalog;
pub mod it112r;
pub mod it203;
pub mod it2105_9_regular;
pub mod it360_1;
pub mod itemized;
pub mod modifications;
pub mod ny7;
pub mod nyc;
pub mod rules;
pub mod yonkers_mctmt;
pub use rules::NewYork2025;

/// The New York parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params.toml");

/// New York filing status, as on Form IT-201 Item A boxes 1 through 5.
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

/// Deserializes a percent string (`"5.5"` = 5.5%, `"4.00"` = 4%) into a [`Rate`].
fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

/// Deserializes a decimal fraction or multiplier string (`"0.06313"`, `"2.50"`) into a [`Rate`].
fn decimal<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::decimal(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeduction {
    pub source: String,
    pub single: Money,
    pub single_dependent: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl StandardDeduction {
    pub fn for_status(&self, status: FilingStatus, is_dependent: bool) -> Money {
        match status {
            FilingStatus::Single => {
                if is_dependent {
                    self.single_dependent
                } else {
                    self.single
                }
            }
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentExemption {
    pub source: String,
    pub amount_per_dependent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxTableParams {
    pub source: String,
    pub ny_agi_threshold: Money,
    pub taxable_income_limit: Money,
    pub mfj_bracket_23600_unrounded_base: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    pub base: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBrackets {
    pub source: String,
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
pub struct TaxComputationWorksheets {
    pub source: String,
    pub phase_in_divisor: Money,
    pub recapture_threshold: Money,
    pub super_rich_threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub super_rich_rate: Rate,

    // MFJ / QSS
    #[serde(deserialize_with = "percent")]
    pub mfj_ws1_rate: Rate,
    pub mfj_ws1_stop_threshold: Money,
    pub mfj_ws2_ti_limit: Money,
    pub mfj_ws2_recapture_base: Money,
    pub mfj_ws2_incremental_benefit: Money,
    pub mfj_ws2_phase_in_base: Money,
    pub mfj_ws3_ti_limit: Money,
    pub mfj_ws3_recapture_base: Money,
    pub mfj_ws3_incremental_benefit: Money,
    pub mfj_ws3_phase_in_base: Money,
    pub mfj_ws4_ti_limit: Money,
    pub mfj_ws4_recapture_base: Money,
    pub mfj_ws4_incremental_benefit: Money,
    pub mfj_ws4_phase_in_base: Money,
    pub mfj_ws5_recapture_base: Money,
    pub mfj_ws5_incremental_benefit: Money,
    pub mfj_ws5_phase_in_base: Money,

    // Single / MFS
    #[serde(deserialize_with = "percent")]
    pub single_ws7_rate: Rate,
    pub single_ws7_stop_threshold: Money,
    pub single_ws8_ti_limit: Money,
    pub single_ws8_recapture_base: Money,
    pub single_ws8_incremental_benefit: Money,
    pub single_ws8_phase_in_base: Money,
    pub single_ws9_ti_limit: Money,
    pub single_ws9_recapture_base: Money,
    pub single_ws9_incremental_benefit: Money,
    pub single_ws9_phase_in_base: Money,
    pub single_ws10_recapture_base: Money,
    pub single_ws10_incremental_benefit: Money,
    pub single_ws10_phase_in_base: Money,

    // HOH
    #[serde(deserialize_with = "percent")]
    pub hoh_ws12_rate: Rate,
    pub hoh_ws12_stop_threshold: Money,
    pub hoh_ws13_ti_limit: Money,
    pub hoh_ws13_recapture_base: Money,
    pub hoh_ws13_incremental_benefit: Money,
    pub hoh_ws13_phase_in_base: Money,
    pub hoh_ws14_ti_limit: Money,
    pub hoh_ws14_recapture_base: Money,
    pub hoh_ws14_incremental_benefit: Money,
    pub hoh_ws14_phase_in_base: Money,
    pub hoh_ws15_recapture_base: Money,
    pub hoh_ws15_incremental_benefit: Money,
    pub hoh_ws15_phase_in_base: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table1Row {
    pub limit: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableMultiRow {
    pub limit: Money,
    pub base_1: Money,
    pub base_2: Money,
    pub base_3: Money,
    pub base_4: Money,
    pub base_5: Money,
    pub base_6: Money,
    pub base_7: Money,
    pub per_addl: Money,
}

impl TableMultiRow {
    pub fn amount_for_individuals(&self, count: usize) -> Money {
        match count {
            0 | 1 => self.base_1,
            2 => self.base_2,
            3 => self.base_3,
            4 => self.base_4,
            5 => self.base_5,
            6 => self.base_6,
            7 => self.base_7,
            n => self.base_7 + Money::from_cents(self.per_addl.cents() * ((n - 7) as i64)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseholdCredit {
    pub source: String,
    pub table1: Vec<Table1Row>,
    pub table2: Vec<TableMultiRow>,
    pub table3: Vec<TableMultiRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modifications {
    pub source: String,
    pub pension_exclusion_cap: Money,
    pub nys_529_deduction_cap_single: Money,
    pub nys_529_deduction_cap_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It2105_9Params {
    pub source: String,
    pub min_tax_threshold: Money,
    #[serde(deserialize_with = "decimal")]
    pub current_year_factor: Rate,
    #[serde(deserialize_with = "decimal")]
    pub prior_year_base_factor: Rate,
    #[serde(deserialize_with = "decimal")]
    pub prior_year_high_income_factor: Rate,
    pub high_income_nyagi_threshold: Money,
    pub high_income_nyagi_threshold_mfs: Money,
    #[serde(deserialize_with = "decimal")]
    pub short_method_factor: Rate,
    #[serde(deserialize_with = "decimal")]
    pub early_payment_daily_factor: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It209OneChildEic {
    pub source: String,
    pub earned_income_amount: Money,
    pub table_max_credit_start: Money,
    pub max_credit: Money,
    #[serde(deserialize_with = "decimal")]
    pub phase_in_rate: Rate,
    #[serde(deserialize_with = "decimal")]
    pub phaseout_rate: Rate,
    pub phaseout_start: Money,
    pub phaseout_end: Money,
    pub terminal_band_start: Money,
    pub terminal_band_credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It209ChildlessEic {
    pub source: String,
    pub earned_income_amount: Money,
    pub table_max_credit_start: Money,
    pub max_credit: Money,
    #[serde(deserialize_with = "decimal")]
    pub phase_in_rate: Rate,
    #[serde(deserialize_with = "decimal")]
    pub phaseout_rate: Rate,
    pub phaseout_start_other: Money,
    pub phaseout_table_start_other: Money,
    pub phaseout_end_other: Money,
    pub table_zero_start_other: Money,
    pub phaseout_start_mfj: Money,
    pub phaseout_table_start_mfj: Money,
    pub phaseout_end_mfj: Money,
    pub terminal_band_start_mfj: Money,
    pub terminal_band_credit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It209Params {
    pub source: String,
    pub min_age: i64,
    pub fagi_limit: Money,
    pub investment_income_limit: Money,
    pub one_child_fagi_phaseout_threshold: Money,
    pub childless_fagi_phaseout_threshold_other: Money,
    pub childless_fagi_phaseout_threshold_mfj: Money,
    #[serde(deserialize_with = "decimal")]
    pub one_child_credit_rate: Rate,
    #[serde(deserialize_with = "decimal")]
    pub childless_credit_multiplier: Rate,
    #[serde(deserialize_with = "decimal")]
    pub nys_eic_rate: Rate,
    pub eic_table_step: Money,
    pub eic_table_midpoint_offset: Money,
    pub one_child_eic: It209OneChildEic,
    pub childless_eic: It209ChildlessEic,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It227Params {
    pub source: String,
    pub olympic_fund_max_single: Money,
    pub olympic_fund_max_mfj: Money,
    pub campaign_finance_fund_max_single: Money,
    pub campaign_finance_fund_max_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub standard_deduction: StandardDeduction,
    pub dependent_exemption: DependentExemption,
    pub tax_table: TaxTableParams,
    pub tax_brackets: TaxBrackets,
    pub tax_computation_worksheets: TaxComputationWorksheets,
    pub household_credit: HouseholdCredit,
    pub modifications: Modifications,
    pub it2105_9: It2105_9Params,
    pub it209: It209Params,
    pub it227: It227Params,
}

impl Params {
    /// Loads and verifies `params.toml`. Panics if the embedded file is malformed.
    pub fn load() -> &'static Params {
        static PARAMS: OnceLock<Params> = OnceLock::new();
        PARAMS.get_or_init(|| toml::from_str(PARAMS_TOML).expect("valid params.toml"))
    }
}

/// Computes tax on taxable income from a bracket schedule (IT-201-I p.33).
pub fn bracket_tax(brackets: &[Bracket], income: Money) -> Money {
    if income <= Money::ZERO {
        return Money::ZERO;
    }
    let bracket = brackets
        .iter()
        .rev()
        .find(|b| income > b.over)
        .unwrap_or(&brackets[0]);
    let excess = income - bracket.over;
    bracket.base + excess.mul_rate(bracket.rate)
}

/// Divides `excess` by `divisor` and rounds to the fourth decimal place (IT-201-I pp.34–39).
pub fn round_4_decimals(excess: Money, divisor: Money) -> Rate {
    let excess_cents = excess.cents() as i128;
    let div_cents = divisor.cents() as i128;
    if div_cents <= 0 {
        return Rate::ZERO;
    }
    // Half-up rounding to nearest 1/10,000 unit
    let units = (excess_cents * 10_000 + div_cents / 2) / div_cents;
    Rate::new(units, 10_000)
}

/// Helper for Recapture Worksheets (WS 2–5, 8–10, 13–15).
fn compute_worksheet_recapture(
    brackets: &[Bracket],
    taxable_income: Money,
    ny_agi: Money,
    phase_in_base: Money,
    recapture_base: Money,
    incremental_benefit: Money,
    divisor: Money,
) -> Money {
    let tax_3 = bracket_tax(brackets, taxable_income);
    let excess_6 = (ny_agi - phase_in_base).non_negative();
    let capped_7 = excess_6.min(divisor);
    let ratio_8 = round_4_decimals(capped_7, divisor);
    let prod_9 = incremental_benefit.mul_rate(ratio_8);
    (tax_3 + recapture_base + prod_9).round_dollars()
}

/// Computes New York State personal income tax for Form IT-201 line 39.
///
/// Follows the method selection rules from IT-201-I (2025) p.12:
/// - If NYAGI <= $107,650 and Taxable Income < $65,000: NYS Tax Table (`nys.taxtables-it201.2025`)
/// - If NYAGI <= $107,650 and Taxable Income >= $65,000: NYS Tax Rate Schedule (IT-201-I p.33)
/// - If NYAGI > $107,650: Tax Computation Worksheets 1 through 16 (IT-201-I pp.34–39)
pub fn nys_tax(status: FilingStatus, ny_agi: Money, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let params = Params::load();
    let brackets = params.tax_brackets.get(status);

    if ny_agi <= params.tax_table.ny_agi_threshold {
        if taxable_income < params.tax_table.taxable_income_limit {
            // NYS Tax Table lookup
            if taxable_income < Money::from_dollars(13) {
                Money::ZERO
            } else if taxable_income < Money::from_dollars(25) {
                Money::from_dollars(1)
            } else if taxable_income < Money::from_dollars(50) {
                Money::from_dollars(2)
            } else {
                let lo_dollars = (taxable_income.cents() / 100 / 50) * 50;
                let mid = Money::from_dollars(lo_dollars + 25);
                // Note: For MFJ / QSS bracket [$23,600, $27,900), the published NYS Tax Table uses
                // the unrounded cumulative base $976.25 ($17,150 * 4% + $6,450 * 4.5% = $976.25).
                if matches!(status, FilingStatus::Mfj | FilingStatus::Qss)
                    && mid > Money::from_dollars(23_600)
                    && mid <= Money::from_dollars(27_900)
                {
                    let excess = mid - Money::from_dollars(23_600);
                    let marginal = excess.mul_rate(Rate::new(525, 10000));
                    (params.tax_table.mfj_bracket_23600_unrounded_base + marginal).round_dollars()
                } else {
                    bracket_tax(brackets, mid).round_dollars()
                }
            }
        } else {
            // NYS Tax Rate Schedule on taxable income
            bracket_tax(brackets, taxable_income).round_dollars()
        }
    } else {
        // Tax Computation Worksheets 1 through 16
        let ws = &params.tax_computation_worksheets;
        match status {
            FilingStatus::Mfj | FilingStatus::Qss => {
                if ny_agi > ws.super_rich_threshold {
                    // Worksheet 6
                    taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
                } else if taxable_income > Money::from_dollars(5_000_000) {
                    // Worksheet 5
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.mfj_ws5_phase_in_base,
                        ws.mfj_ws5_recapture_base,
                        ws.mfj_ws5_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > ws.mfj_ws3_ti_limit {
                    // Worksheet 4
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.mfj_ws4_phase_in_base,
                        ws.mfj_ws4_recapture_base,
                        ws.mfj_ws4_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > ws.mfj_ws2_ti_limit {
                    // Worksheet 3
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.mfj_ws3_phase_in_base,
                        ws.mfj_ws3_recapture_base,
                        ws.mfj_ws3_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > Money::from_dollars(161_550) {
                    // Worksheet 2
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.mfj_ws2_phase_in_base,
                        ws.mfj_ws2_recapture_base,
                        ws.mfj_ws2_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else {
                    // Worksheet 1
                    let line3 = taxable_income.mul_rate(ws.mfj_ws1_rate);
                    if ny_agi >= ws.mfj_ws1_stop_threshold {
                        line3.round_dollars()
                    } else {
                        let line4 = bracket_tax(brackets, taxable_income);
                        let line5 = (line3 - line4).non_negative();
                        let line6 = (ny_agi - ws.recapture_threshold).non_negative();
                        let line7 = round_4_decimals(line6, ws.phase_in_divisor);
                        let line8 = line5.mul_rate(line7);
                        (line4 + line8).round_dollars()
                    }
                }
            }
            FilingStatus::Single | FilingStatus::Mfs => {
                if ny_agi > ws.super_rich_threshold {
                    // Worksheet 11
                    taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
                } else if taxable_income > Money::from_dollars(5_000_000) {
                    // Worksheet 10
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.single_ws10_phase_in_base,
                        ws.single_ws10_recapture_base,
                        ws.single_ws10_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > ws.single_ws8_ti_limit {
                    // Worksheet 9
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.single_ws9_phase_in_base,
                        ws.single_ws9_recapture_base,
                        ws.single_ws9_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > Money::from_dollars(215_400) {
                    // Worksheet 8
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.single_ws8_phase_in_base,
                        ws.single_ws8_recapture_base,
                        ws.single_ws8_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else {
                    // Worksheet 7
                    let line3 = taxable_income.mul_rate(ws.single_ws7_rate);
                    if ny_agi >= ws.single_ws7_stop_threshold {
                        line3.round_dollars()
                    } else {
                        let line4 = bracket_tax(brackets, taxable_income);
                        let line5 = (line3 - line4).non_negative();
                        let line6 = (ny_agi - ws.recapture_threshold).non_negative();
                        let line7 = round_4_decimals(line6, ws.phase_in_divisor);
                        let line8 = line5.mul_rate(line7);
                        (line4 + line8).round_dollars()
                    }
                }
            }
            FilingStatus::Hoh => {
                if ny_agi > ws.super_rich_threshold {
                    // Worksheet 16
                    taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
                } else if taxable_income > Money::from_dollars(5_000_000) {
                    // Worksheet 15
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.hoh_ws15_phase_in_base,
                        ws.hoh_ws15_recapture_base,
                        ws.hoh_ws15_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > ws.hoh_ws13_ti_limit {
                    // Worksheet 14
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.hoh_ws14_phase_in_base,
                        ws.hoh_ws14_recapture_base,
                        ws.hoh_ws14_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else if taxable_income > Money::from_dollars(269_300) {
                    // Worksheet 13
                    compute_worksheet_recapture(
                        brackets,
                        taxable_income,
                        ny_agi,
                        ws.hoh_ws13_phase_in_base,
                        ws.hoh_ws13_recapture_base,
                        ws.hoh_ws13_incremental_benefit,
                        ws.phase_in_divisor,
                    )
                } else {
                    // Worksheet 12
                    let line3 = taxable_income.mul_rate(ws.hoh_ws12_rate);
                    if ny_agi >= ws.hoh_ws12_stop_threshold {
                        line3.round_dollars()
                    } else {
                        let line4 = bracket_tax(brackets, taxable_income);
                        let line5 = (line3 - line4).non_negative();
                        let line6 = (ny_agi - ws.recapture_threshold).non_negative();
                        let line7 = round_4_decimals(line6, ws.phase_in_divisor);
                        let line8 = line5.mul_rate(line7);
                        (line4 + line8).round_dollars()
                    }
                }
            }
        }
    }
}

/// Computes New York State household credit for Form IT-201 line 40.
///
/// Follows Household Credit Tables 1, 2, and 3 from IT-201-I (2025) pp.12–13.
/// If `item_c_dependent` is true (can be claimed as a dependent), credit is $0.
pub fn nys_household_credit(
    status: FilingStatus,
    federal_agi: Money,
    item_h_dependents: usize,
    item_c_dependent: bool,
    mfs_spouse_federal_agi: Option<Money>,
    mfs_spouse_dependents: Option<usize>,
) -> Money {
    if item_c_dependent {
        return Money::ZERO;
    }
    let params = Params::load();
    let hc = &params.household_credit;

    match status {
        FilingStatus::Single => {
            // Table 1: Single
            for row in &hc.table1 {
                if federal_agi <= row.limit {
                    return row.amount;
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => {
            // Table 2: MFJ, HOH, QSS
            // Number of qualifying individuals: dependents in Item H + 1 for taxpayer (+ 1 for spouse if MFJ)
            let individuals = if status == FilingStatus::Mfj {
                item_h_dependents.saturating_add(2)
            } else {
                item_h_dependents.saturating_add(1)
            };
            for row in &hc.table2 {
                if federal_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfs => {
            // Table 3: MFS
            // Combined federal AGI of both spouses
            let combined_agi = federal_agi + mfs_spouse_federal_agi.unwrap_or(Money::ZERO);
            // Number of individuals: dependents on both returns + 1 for taxpayer + 1 for spouse
            let individuals = item_h_dependents
                .saturating_add(mfs_spouse_dependents.unwrap_or(0))
                .saturating_add(2);
            for row in &hc.table3 {
                if combined_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
    }
}

/// Looks up Column a (1 qualifying child, without MFJ phaseout benefit) of the 2025 EIC Table
/// in Form IT-209-I (2025) pp.5–10.
pub fn it209_eic_table_col_a(amount: Money) -> Money {
    let params = &Params::load().it209;
    let col_a = &params.one_child_eic;
    if amount < Money::from_dollars(1) || amount >= col_a.phaseout_end {
        return Money::ZERO;
    }
    if amount >= col_a.terminal_band_start {
        return col_a.terminal_band_credit;
    }
    let step_cents = params.eic_table_step.cents();
    let low = Money::from_cents((amount.cents() / step_cents) * step_cents);
    let midpoint = low + params.eic_table_midpoint_offset;
    if low < col_a.table_max_credit_start {
        midpoint.mul_rate(col_a.phase_in_rate).round_dollars()
    } else if low < col_a.phaseout_start {
        col_a.max_credit
    } else {
        let reduction = (midpoint - col_a.phaseout_start).mul_rate(col_a.phaseout_rate);
        (col_a.max_credit - reduction)
            .round_dollars()
            .non_negative()
    }
}

/// Looks up Column b (all statuses except MFJ) or Column c (MFJ) of the 2025 EIC Table
/// (0 qualifying children) in Form IT-209-I (2025) pp.5–10.
pub fn it209_eic_table_col_bc(amount: Money, status: FilingStatus) -> Money {
    let params = &Params::load().it209;
    let col_bc = &params.childless_eic;
    if amount < Money::from_dollars(1) {
        return Money::ZERO;
    }
    let is_mfj = status == FilingStatus::Mfj;
    if is_mfj {
        if amount >= col_bc.phaseout_end_mfj {
            return Money::ZERO;
        }
        if amount >= col_bc.terminal_band_start_mfj {
            return col_bc.terminal_band_credit_mfj;
        }
    } else if amount >= col_bc.table_zero_start_other {
        return Money::ZERO;
    }

    let step_cents = params.eic_table_step.cents();
    let low = Money::from_cents((amount.cents() / step_cents) * step_cents);
    let midpoint = low + params.eic_table_midpoint_offset;
    let (phaseout_table_start, phaseout_start) = if is_mfj {
        (col_bc.phaseout_table_start_mfj, col_bc.phaseout_start_mfj)
    } else {
        (
            col_bc.phaseout_table_start_other,
            col_bc.phaseout_start_other,
        )
    };

    if low < col_bc.table_max_credit_start {
        midpoint.mul_rate(col_bc.phase_in_rate).round_dollars()
    } else if low < phaseout_table_start {
        col_bc.max_credit
    } else {
        let reduction = (midpoint - phaseout_start).mul_rate(col_bc.phaseout_rate);
        (col_bc.max_credit - reduction)
            .round_dollars()
            .non_negative()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_file_parses() {
        let params = Params::load();
        assert_eq!(params.standard_deduction.single, Money::from_dollars(8000));
        assert_eq!(
            params.standard_deduction.single_dependent,
            Money::from_dollars(3100)
        );
        assert_eq!(params.standard_deduction.mfj, Money::from_dollars(16050));
        assert_eq!(params.standard_deduction.hoh, Money::from_dollars(11200));
        assert_eq!(
            params.dependent_exemption.amount_per_dependent,
            Money::from_dollars(1000)
        );
    }

    #[test]
    fn every_group_has_a_source_citation() {
        let params = Params::load();
        assert!(params.standard_deduction.source.contains("IT-201-I"));
        assert!(params.dependent_exemption.source.contains("IT-201-I"));
        assert!(params.tax_table.source.contains("IT-201-I"));
        assert!(params.tax_brackets.source.contains("IT-201-I"));
        assert!(
            params
                .tax_computation_worksheets
                .source
                .contains("IT-201-I")
        );
        assert!(params.household_credit.source.contains("IT-201-I"));
        assert!(params.modifications.source.contains("IT-201-I"));
        assert!(params.it2105_9.source.contains("IT-2105.9"));
        assert!(params.it209.source.contains("IT-209"));
        assert!(params.it209.one_child_eic.source.contains("IT-209-I"));
        assert!(params.it209.childless_eic.source.contains("IT-209-I"));
        assert!(params.it227.source.contains("IT-227"));
    }

    #[test]
    fn it209_eic_table_matches_published_2025_eic_table() {
        for d in 0..=51_000 {
            let amt = Money::from_dollars(d);
            assert_eq!(
                it209_eic_table_col_a(amt),
                t4a_fed_2025::eic_table::lookup(amt, t4a_fed_2025::FilingStatus::Single, 1),
                "Col a mismatch at ${d}"
            );
            assert_eq!(
                it209_eic_table_col_bc(amt, FilingStatus::Single),
                t4a_fed_2025::eic_table::lookup(amt, t4a_fed_2025::FilingStatus::Single, 0),
                "Col b mismatch at ${d}"
            );
            assert_eq!(
                it209_eic_table_col_bc(amt, FilingStatus::Mfj),
                t4a_fed_2025::eic_table::lookup(amt, t4a_fed_2025::FilingStatus::Mfj, 0),
                "Col c mismatch at ${d}"
            );
        }
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let bad_toml = r#"
            source = "test"
            unexpected_field = 42
        "#;
        let res: Result<DependentExemption, _> = toml::from_str(bad_toml);
        assert!(res.is_err(), "unknown field should be rejected");
    }

    #[test]
    fn all_tax_table_rows_match() {
        let text = include_str!("../tests/data/tax-table-2025.csv");
        let mut count = 0;
        for line in text.lines().skip(1) {
            let cells: Vec<&str> = line.split(',').collect();
            let [low_s, _high_s, single_s, mfj_s, hoh_s] = cells[..] else {
                panic!("malformed row: {line}");
            };
            let low: i64 = low_s.parse().unwrap();
            let expected_single = Money::from_dollars(single_s.parse().unwrap());
            let expected_mfj = Money::from_dollars(mfj_s.parse().unwrap());
            let expected_hoh = Money::from_dollars(hoh_s.parse().unwrap());

            let income = Money::from_dollars(low);
            let ny_agi = Money::from_dollars(50_000); // under $107,650 threshold

            assert_eq!(
                nys_tax(FilingStatus::Single, ny_agi, income),
                expected_single,
                "Single mismatch at {low}"
            );
            assert_eq!(
                nys_tax(FilingStatus::Mfs, ny_agi, income),
                expected_single,
                "MFS mismatch at {low}"
            );
            assert_eq!(
                nys_tax(FilingStatus::Mfj, ny_agi, income),
                expected_mfj,
                "MFJ mismatch at {low}"
            );
            assert_eq!(
                nys_tax(FilingStatus::Qss, ny_agi, income),
                expected_mfj,
                "QSS mismatch at {low}"
            );
            assert_eq!(
                nys_tax(FilingStatus::Hoh, ny_agi, income),
                expected_hoh,
                "HOH mismatch at {low}"
            );
            count += 1;
        }
        assert_eq!(count, 1302);
    }

    #[test]
    fn tax_rate_schedule_scenario_n2_and_p33() {
        // Scenario N2: MFJ, NYAGI $90,000, Taxable Income $71,950
        // Bracket over $27,900: $1,202 + 5.5% * ($71,950 - $27,900) = $3,624.75 -> $3,625
        assert_eq!(
            nys_tax(
                FilingStatus::Mfj,
                Money::from_dollars(90_000),
                Money::from_dollars(71_950)
            ),
            Money::from_dollars(3625)
        );

        // Single Rate schedule: Taxable income $70,000 (over $65,000, NYAGI <= $107,650)
        // Bracket over $13,900: $600 + 5.5% * ($70,000 - $13,900) = $600 + 5.5% * $56,100 = $600 + $3,085.50 = $3,685.50 -> $3,686
        assert_eq!(
            nys_tax(
                FilingStatus::Single,
                Money::from_dollars(100_000),
                Money::from_dollars(70_000)
            ),
            Money::from_dollars(3686)
        );
    }

    #[test]
    fn worksheets_1_through_16_computations() {
        // Worksheet 1 (Example 2 from spec): MFJ, NYAGI $132,000, TI $113,950 -> tax $6,097
        assert_eq!(
            nys_tax(
                FilingStatus::Mfj,
                Money::from_dollars(132_000),
                Money::from_dollars(113_950)
            ),
            Money::from_dollars(6097)
        );

        // Worksheet 1 flat rate at NYAGI >= $157,650: MFJ, NYAGI $158,000, TI $100,000 -> 5.5% * $100k = $5,500
        assert_eq!(
            nys_tax(
                FilingStatus::Mfj,
                Money::from_dollars(158_000),
                Money::from_dollars(100_000)
            ),
            Money::from_dollars(5500)
        );

        // Worksheet 2: MFJ, NYAGI $200,000, TI $200,000
        // Base rate schedule tax on $200k (bracket over $161,550: $8,553 + 6% * ($200k - $161,550) = $8,553 + $2,307 = $10,860)
        // Recapture base $333, Incremental benefit $807
        // Line 6: $200k - $161,550 = $38,450
        // Line 7: $38,450 / $50,000 = 0.7690
        // Line 9: $807 * 0.7690 = $620.583
        // Line 10: $10,860 + $333 + $620.583 = $11,813.583 -> $11,814
        assert_eq!(
            nys_tax(
                FilingStatus::Mfj,
                Money::from_dollars(200_000),
                Money::from_dollars(200_000)
            ),
            Money::from_dollars(11814)
        );

        // Worksheet 7 (Scenario N3 from spec): Single, NYAGI $130,000, TI $122,000 -> tax $7,006
        assert_eq!(
            nys_tax(
                FilingStatus::Single,
                Money::from_dollars(130_000),
                Money::from_dollars(122_000)
            ),
            Money::from_dollars(7006)
        );

        // Worksheet 7 flat rate at NYAGI >= $157,650: Single, NYAGI $160,000, TI $100,000 -> 6.0% * $100k = $6,000
        assert_eq!(
            nys_tax(
                FilingStatus::Single,
                Money::from_dollars(160_000),
                Money::from_dollars(100_000)
            ),
            Money::from_dollars(6000)
        );

        // Worksheet 12 (HOH): NYAGI $130,000, TI $100,000
        // Line 3: $100,000 * 6.0% = $6,000
        // Line 4: Rate schedule on $100,000 (HOH bracket over $20,900: $901 + 5.5% * ($100k - $20,900) = $901 + $4,350.50 = $5,251.50)
        // Line 5: $6,000 - $5,251.50 = $748.50
        // Line 6: $130,000 - $107,650 = $22,350
        // Line 7: $22,350 / $50,000 = 0.4470
        // Line 8: $748.50 * 0.4470 = $334.5795
        // Line 9: $5,251.50 + $334.5795 = $5,586.0795 -> $5,586
        assert_eq!(
            nys_tax(
                FilingStatus::Hoh,
                Money::from_dollars(130_000),
                Money::from_dollars(100_000)
            ),
            Money::from_dollars(5586)
        );

        // Super-rich top flat rate 10.9% (WS 6, 11, 16): NYAGI $30,000,000, TI $26,000,000 -> $26M * 10.9% = $2,834,000
        assert_eq!(
            nys_tax(
                FilingStatus::Single,
                Money::from_dollars(30_000_000),
                Money::from_dollars(26_000_000)
            ),
            Money::from_dollars(2834000)
        );
        assert_eq!(
            nys_tax(
                FilingStatus::Mfj,
                Money::from_dollars(30_000_000),
                Money::from_dollars(26_000_000)
            ),
            Money::from_dollars(2834000)
        );
        assert_eq!(
            nys_tax(
                FilingStatus::Hoh,
                Money::from_dollars(30_000_000),
                Money::from_dollars(26_000_000)
            ),
            Money::from_dollars(2834000)
        );
    }

    #[test]
    fn household_credit_tables_1_2_3() {
        // Table 1 (Single)
        assert_eq!(
            nys_household_credit(
                FilingStatus::Single,
                Money::from_dollars(4000),
                0,
                false,
                None,
                None
            ),
            Money::from_dollars(75)
        );
        assert_eq!(
            nys_household_credit(
                FilingStatus::Single,
                Money::from_dollars(5500),
                0,
                false,
                None,
                None
            ),
            Money::from_dollars(60)
        );
        assert_eq!(
            nys_household_credit(
                FilingStatus::Single,
                Money::from_dollars(27000),
                0,
                false,
                None,
                None
            ),
            Money::from_dollars(20)
        );
        assert_eq!(
            nys_household_credit(
                FilingStatus::Single,
                Money::from_dollars(29000),
                0,
                false,
                None,
                None
            ),
            Money::ZERO
        );
        // Item C Yes -> $0
        assert_eq!(
            nys_household_credit(
                FilingStatus::Single,
                Money::from_dollars(4000),
                0,
                true,
                None,
                None
            ),
            Money::ZERO
        );

        // Table 2 (MFJ) - Scenario N4 check: MFJ, federal AGI $31,000, 0 dependents -> 2 individuals = $25
        assert_eq!(
            nys_household_credit(
                FilingStatus::Mfj,
                Money::from_dollars(31000),
                0,
                false,
                None,
                None
            ),
            Money::from_dollars(25)
        );
        // Over 7 individuals test: 8 dependents + 2 spouses = 10 individuals, AGI $4,000
        // Base 7 is $180, +3 * $15 = $225
        assert_eq!(
            nys_household_credit(
                FilingStatus::Mfj,
                Money::from_dollars(4000),
                8,
                false,
                None,
                None
            ),
            Money::from_dollars(225)
        );

        // Table 3 (MFS): AGI $15,000, Spouse AGI $5,000 (Combined $20,000)
        // 1 dependent on this return + 0 on spouse + 2 = 3 individuals
        // Row $7,000 to $20,000, 3 indiv: $45
        assert_eq!(
            nys_household_credit(
                FilingStatus::Mfs,
                Money::from_dollars(15000),
                1,
                false,
                Some(Money::from_dollars(5000)),
                Some(0)
            ),
            Money::from_dollars(45)
        );
    }
}
