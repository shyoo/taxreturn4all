//! New York State rules and parameters for tax year 2026.
//!
//! Parameters live in `params.toml`, compiled in with `include_str!` and deserialized into typed
//! groups by [`Params::load`]. Citations reference `research/sources/ny-2026.toml` and
//! `research/sources/ny-2025.toml`.

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

pub mod credits;
pub mod interview_catalog;
pub mod it112r;
pub mod it203;
pub mod it360_1;
pub mod itemized;
pub mod modifications;
pub mod nyc;
pub mod rules;
pub mod yonkers;
pub use rules::NewYork2026;

/// The New York TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params.toml");

/// The New York Form IT-360.1 TY2026 parameter file, verbatim.
pub const IT360_1_PARAMS_TOML: &str = include_str!("../it360_1_params.toml");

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

/// Deserializes a percent string (`"5.40"` = 5.4%, `"3.90"` = 3.9%) into a [`Rate`].
pub(crate) fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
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
    #[serde(deserialize_with = "percent")]
    pub mfj_ws2_rate: Rate,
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
pub struct NycTaxTableParams {
    pub source: String,
    pub taxable_income_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycHouseholdCredit {
    pub source: String,
    pub table4: Vec<Table1Row>,
    pub table5: Vec<TableMultiRow>,
    pub table6: Vec<TableMultiRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycSchoolTaxCreditFixed {
    pub source: String,
    pub income_ceiling: Money,
    pub table1_single: Money,
    pub table1_mfj: Money,
    pub table1_mfs: Money,
    pub table1_hoh: Money,
    pub table1_qss: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycSchoolTaxCreditRateReduction {
    pub source: String,
    pub income_ceiling: Money,
    #[serde(deserialize_with = "percent")]
    pub rate_initial: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_excess: Rate,
    pub single_threshold: Money,
    pub single_base: Money,
    pub mfj_threshold: Money,
    pub mfj_base: Money,
    pub mfs_threshold: Money,
    pub mfs_base: Money,
    pub hoh_threshold: Money,
    pub hoh_base: Money,
    pub qss_threshold: Money,
    pub qss_base: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersResidentParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionTier {
    pub months: u8,
    pub tier1: Money,
    pub tier2: Money,
    pub tier3: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersNonresidentParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
    pub tier1_limit: Money,
    pub tier2_limit: Money,
    pub tier3_limit: Money,
    pub exclusion_table: Vec<ExclusionTier>,
}

impl YonkersNonresidentParams {
    /// Looks up the Form Y-203 statutory exclusion for `earnings` and `months` of nonresidence.
    pub fn lookup_exclusion(&self, earnings: Money, months: u8) -> Money {
        let m = months.clamp(1, 12);
        let Some(tier) = self.exclusion_table.iter().find(|t| t.months == m) else {
            return Money::ZERO;
        };
        if earnings <= Money::ZERO {
            Money::ZERO
        } else if earnings <= self.tier1_limit {
            tier.tier1
        } else if earnings <= self.tier2_limit {
            tier.tier2
        } else if earnings <= self.tier3_limit {
            tier.tier3
        } else {
            Money::ZERO
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MctmtParams {
    pub source: String,
    pub net_earnings_threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub zone1_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub zone2_rate: Rate,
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
    pub nyc_tax_brackets: TaxBrackets,
    pub nyc_tax_table: NycTaxTableParams,
    pub nyc_household_credit: NycHouseholdCredit,
    pub nyc_school_tax_credit_fixed: NycSchoolTaxCreditFixed,
    pub nyc_school_tax_credit_rate_reduction: NycSchoolTaxCreditRateReduction,
    pub yonkers_resident: YonkersResidentParams,
    pub yonkers_nonresident: YonkersNonresidentParams,
    pub mctmt: MctmtParams,
}

impl Params {
    /// Loads and verifies `params.toml`. Panics if the embedded file is malformed.
    pub fn load() -> &'static Params {
        static PARAMS: OnceLock<Params> = OnceLock::new();
        PARAMS.get_or_init(|| toml::from_str(PARAMS_TOML).expect("valid params.toml"))
    }
}

/// Computes tax on taxable income from a bracket schedule (`nys.it2105i.2026`, p. 10).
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

/// Divides `excess` by `divisor` and rounds to 4 decimal places (`ROUND_HALF_UP`, `nys.it2105i.2026` pp. 3-6).
pub fn round_4_decimals(excess: Money, divisor: Money) -> Rate {
    let excess_cents = excess.cents() as i128;
    let div_cents = divisor.cents() as i128;
    if div_cents <= 0 {
        return Rate::ZERO;
    }
    let units = (excess_cents * 10_000 + div_cents / 2) / div_cents;
    Rate::new(units, 10_000)
}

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

fn entry_recapture_worksheet(
    brackets: &[Bracket],
    taxable_income: Money,
    ny_agi: Money,
    flat_rate: Rate,
    stop_threshold: Money,
    recapture_threshold: Money,
    divisor: Money,
) -> Money {
    let line3 = taxable_income.mul_rate(flat_rate);
    if ny_agi >= stop_threshold {
        line3.round_dollars()
    } else {
        let line4 = bracket_tax(brackets, taxable_income);
        let line5 = (line3 - line4).non_negative();
        let line6 = (ny_agi - recapture_threshold).non_negative();
        let line7 = round_4_decimals(line6, divisor);
        let line8 = line5.mul_rate(line7);
        (line4 + line8).round_dollars()
    }
}

/// Computes New York State personal income tax for TY2026 Form IT-201 line 39.
///
/// Uses the published 2026 Rate Schedules (`nys.it2105i.2026`, p. 10) for `NYAGI <= $107,650`,
/// and 2026 Tax Computation Worksheets 1–16 (`nys.it2105i.2026`, pp. 3–7) for `NYAGI > $107,650`.
pub fn nys_tax(status: FilingStatus, ny_agi: Money, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let params = Params::load();
    let brackets = params.tax_brackets.get(status);

    if ny_agi <= params.tax_table.ny_agi_threshold {
        return bracket_tax(brackets, taxable_income).round_dollars();
    }

    let ws = &params.tax_computation_worksheets;
    match status {
        FilingStatus::Mfj | FilingStatus::Qss => {
            if ny_agi > ws.super_rich_threshold {
                taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
            } else if taxable_income > ws.mfj_ws4_ti_limit {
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
                compute_worksheet_recapture(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.mfj_ws3_phase_in_base,
                    ws.mfj_ws3_recapture_base,
                    ws.mfj_ws3_incremental_benefit,
                    ws.phase_in_divisor,
                )
            } else if taxable_income > ws.mfj_ws2_phase_in_base {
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
                entry_recapture_worksheet(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.mfj_ws1_rate,
                    ws.mfj_ws1_stop_threshold,
                    ws.recapture_threshold,
                    ws.phase_in_divisor,
                )
            }
        }
        FilingStatus::Single | FilingStatus::Mfs => {
            if ny_agi > ws.super_rich_threshold {
                taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
            } else if taxable_income > ws.single_ws9_ti_limit {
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
                compute_worksheet_recapture(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.single_ws9_phase_in_base,
                    ws.single_ws9_recapture_base,
                    ws.single_ws9_incremental_benefit,
                    ws.phase_in_divisor,
                )
            } else if taxable_income > ws.single_ws8_phase_in_base {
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
                entry_recapture_worksheet(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.single_ws7_rate,
                    ws.single_ws7_stop_threshold,
                    ws.recapture_threshold,
                    ws.phase_in_divisor,
                )
            }
        }
        FilingStatus::Hoh => {
            if ny_agi > ws.super_rich_threshold {
                taxable_income.mul_rate(ws.super_rich_rate).round_dollars()
            } else if taxable_income > ws.hoh_ws14_ti_limit {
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
                compute_worksheet_recapture(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.hoh_ws14_phase_in_base,
                    ws.hoh_ws14_recapture_base,
                    ws.hoh_ws14_incremental_benefit,
                    ws.phase_in_divisor,
                )
            } else if taxable_income > ws.hoh_ws13_phase_in_base {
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
                entry_recapture_worksheet(
                    brackets,
                    taxable_income,
                    ny_agi,
                    ws.hoh_ws12_rate,
                    ws.hoh_ws12_stop_threshold,
                    ws.recapture_threshold,
                    ws.phase_in_divisor,
                )
            }
        }
    }
}

/// Computes New York State household credit for Form IT-201 line 40 (`NY Tax Law § 606(b)`).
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
            for row in &hc.table1 {
                if federal_agi <= row.limit {
                    return row.amount;
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => {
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
            let combined_agi = federal_agi + mfs_spouse_federal_agi.unwrap_or(Money::ZERO);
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

#[cfg(test)]
mod tests {
    use super::*;
    use FilingStatus::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn params_file_parses_and_every_group_has_source() {
        let p = Params::load();
        assert_eq!(p.standard_deduction.single, d(8_000));
        assert_eq!(p.standard_deduction.single_dependent, d(3_100));
        assert_eq!(p.standard_deduction.mfj, d(16_050));
        assert_eq!(p.standard_deduction.hoh, d(11_200));
        assert_eq!(p.dependent_exemption.amount_per_dependent, d(1_000));
        assert_eq!(p.mctmt.net_earnings_threshold, d(150_000));

        for raw in [
            PARAMS_TOML,
            crate::itemized::ITEMIZED_PARAMS_TOML,
            crate::modifications::MODIFICATIONS_PARAMS_TOML,
            crate::credits::CREDITS_PARAMS_TOML,
            IT360_1_PARAMS_TOML,
        ] {
            let doc: toml::Table = toml::from_str(raw).unwrap();
            for (name, value) in &doc {
                let table = value
                    .as_table()
                    .unwrap_or_else(|| panic!("top-level `{name}` must be a table"));
                let source = table
                    .get("source")
                    .and_then(|s| s.as_str())
                    .unwrap_or_else(|| panic!("group `{name}` has no `source`"));
                assert!(source.trim().len() > 10, "trivial source in `{name}`");
            }
        }
    }

    #[test]
    fn brackets_start_at_zero_and_ascend() {
        let p = Params::load();
        for status in FilingStatus::ALL {
            let nys = p.tax_brackets.get(status);
            assert_eq!(nys.len(), 9, "{status:?}");
            assert_eq!(nys[0].over, Money::ZERO);
            for pair in nys.windows(2) {
                assert!(pair[0].over < pair[1].over && pair[0].rate < pair[1].rate);
            }

            let nyc = p.nyc_tax_brackets.get(status);
            assert_eq!(nyc.len(), 4, "{status:?}");
            assert_eq!(nyc[0].over, Money::ZERO);
            for pair in nyc.windows(2) {
                assert!(pair[0].over < pair[1].over && pair[0].rate < pair[1].rate);
            }
        }
    }

    #[test]
    fn nys_2026_tax_spot_checks() {
        assert_eq!(nys_tax(Single, d(59_700), d(51_700)), d(2_627));
        assert_eq!(nys_tax(Mfj, d(185_000), d(167_950)), d(9_480));
        assert_eq!(nys_tax(Mfj, d(149_000), d(131_950)), d(7_068));
        assert_eq!(nys_tax(Single, d(95_000), d(87_000)), d(4_566));
    }

    #[test]
    fn yonkers_nonresident_exclusion_table_all_36_cells() {
        let p = Params::load();
        assert_eq!(p.yonkers_nonresident.rate, Rate::percent("0.50").unwrap());
        assert_eq!(p.yonkers_nonresident.tier1_limit, d(10_000));
        assert_eq!(p.yonkers_nonresident.tier2_limit, d(20_000));
        assert_eq!(p.yonkers_nonresident.tier3_limit, d(30_000));
        assert_eq!(p.yonkers_nonresident.exclusion_table.len(), 12);

        let expected = [
            (1, 250, 167, 83),
            (2, 500, 333, 167),
            (3, 750, 500, 250),
            (4, 1000, 667, 333),
            (5, 1250, 833, 417),
            (6, 1500, 1000, 500),
            (7, 1750, 1167, 583),
            (8, 2000, 1333, 667),
            (9, 2250, 1500, 750),
            (10, 2500, 1667, 833),
            (11, 2750, 1833, 917),
            (12, 3000, 2000, 1000),
        ];
        for (months, t1, t2, t3) in expected {
            assert_eq!(
                p.yonkers_nonresident.lookup_exclusion(d(5_000), months),
                d(t1),
                "month {months} tier1"
            );
            assert_eq!(
                p.yonkers_nonresident.lookup_exclusion(d(15_000), months),
                d(t2),
                "month {months} tier2"
            );
            assert_eq!(
                p.yonkers_nonresident.lookup_exclusion(d(25_000), months),
                d(t3),
                "month {months} tier3"
            );
            assert_eq!(
                p.yonkers_nonresident.lookup_exclusion(d(35_000), months),
                Money::ZERO,
                "month {months} above tier3"
            );
        }
    }
}
