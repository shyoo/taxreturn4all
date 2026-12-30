//! California rules and parameters for tax year 2026.
//!
//! Parameters live in `params.toml`, compiled in with `include_str!` and deserialized into typed
//! groups by [`Params::load`]. Citations reference `research/sources/ca-2026.toml` and
//! `research/sources/ca-2025.toml`.

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

pub mod amt;
mod amt_kernel;
pub mod charity;
pub mod credits;
pub mod f540nr;
pub mod hoh;
pub mod interview_catalog;
pub mod rental;
pub mod rules;
pub mod schd;
pub use rules::California2026;

/// The California TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params.toml");

/// The California TY2026 Phase-2 itemized deduction parameter file, verbatim.
pub const PHASE2_PARAMS_TOML: &str = include_str!("../phase2-params.toml");

/// California filing status, as on Form 540 line 1 through line 5.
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

/// Deserializes a percent string (`"9.3"` = 9.3%, `"1"` = 1%) into a [`Rate`].
pub(crate) fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

/// A bracket row: income over `over` is taxed at `rate`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    /// Base tax printed in the FTB rate schedule.
    pub base: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeduction {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionCredits {
    pub source: String,
    pub note: String,
    pub personal: Money,
    pub blind: Money,
    pub senior: Money,
    pub dependent: Money,
    pub phaseout_floor_2025: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RentersCredit {
    pub source: String,
    pub note: String,
    pub agi_limit_single: Money,
    pub agi_limit_mfs: Money,
    pub agi_limit_mfj: Money,
    pub agi_limit_hoh: Money,
    pub agi_limit_qss: Money,
    pub amount_single: Money,
    pub amount_mfs: Money,
    pub amount_mfj: Money,
    pub amount_hoh: Money,
    pub amount_qss: Money,
}

impl RentersCredit {
    pub fn agi_limit(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.agi_limit_single,
            FilingStatus::Mfs => self.agi_limit_mfs,
            FilingStatus::Mfj => self.agi_limit_mfj,
            FilingStatus::Hoh => self.agi_limit_hoh,
            FilingStatus::Qss => self.agi_limit_qss,
        }
    }

    pub fn standard_amount(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.amount_single,
            FilingStatus::Mfs => self.amount_mfs,
            FilingStatus::Mfj => self.amount_mfj,
            FilingStatus::Hoh => self.amount_hoh,
            FilingStatus::Qss => self.amount_qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MentalHealthTax {
    pub source: String,
    pub note: String,
    pub threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsLimitation {
    pub source: String,
    pub note: String,
    pub phaseout_floor_2025: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharityParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "percent")]
    pub cash_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub ordinary_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub other_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub capital_gain_other_rate: Rate,
    pub carryover_years: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalLossParams {
    pub source: String,
    pub note: String,
    pub regular: Money,
    pub mfs: Money,
}

impl CapitalLossParams {
    pub fn loss_limit(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfs => self.mfs,
            _ => self.regular,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
    pub max_federal_agi: Money,
    pub benefit_exclusion_limit: Money,
    pub rate_table_line7: Vec<DependentCareRateRow>,
    pub rate_table_line9: Vec<DependentCareRateRow>,
}

impl DependentCare {
    pub fn line7_rate(&self, agi: Money) -> Option<Rate> {
        self.rate_table_line7
            .iter()
            .find(|row| row.agi_up_to.is_none_or(|top| agi <= top))
            .map(|row| row.rate)
    }

    pub fn line9_rate(&self, agi: Money) -> Option<Rate> {
        self.rate_table_line9
            .iter()
            .find(|row| row.agi_up_to.is_none_or(|top| agi <= top))
            .map(|row| row.rate)
    }
}

/// FTB 3532 Part III lines 4-5 thresholds.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HohSchedule {
    pub source: String,
    pub note: String,
    pub qualifying_relative_gross_income_limit: Money,
    pub days_in_year: i64,
    pub more_than_half_year_days: i64,
}

/// Form 540NR part-year Renter's Credit statutory monthly proration parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F540nrParams {
    pub source: String,
    pub note: String,
    pub renters_credit_min_months: i64,
    pub renters_credit_min_days: i64,
    pub renters_credit_single_by_months: Vec<Money>,
    pub renters_credit_mfj_by_months: Vec<Money>,
}

impl F540nrParams {
    /// Prorated Renter's Credit for `months` (6..=12) as a California resident.
    pub fn renters_credit_for_months(&self, status: FilingStatus, months: i64) -> Money {
        if months < self.renters_credit_min_months {
            return Money::ZERO;
        }
        let idx = ((months - self.renters_credit_min_months) as usize).min(6);
        match status {
            FilingStatus::Single | FilingStatus::Mfs => self
                .renters_credit_single_by_months
                .get(idx)
                .copied()
                .unwrap_or(Money::ZERO),
            FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => self
                .renters_credit_mfj_by_months
                .get(idx)
                .copied()
                .unwrap_or(Money::ZERO),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MedicalPhase2Params {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub agi_floor_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiscPhase2Params {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub agi_floor_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MortgagePhase2Params {
    pub source: String,
    pub acq_limit: Money,
    pub he_limit: Money,
    pub mfs_divisor: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharityPhase2Params {
    pub source: String,
    pub form8283: Money,
}

/// California TY2026 Phase-2 Schedule CA Part II parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase2Params {
    pub medical: MedicalPhase2Params,
    pub misc: MiscPhase2Params,
    pub mortgage: MortgagePhase2Params,
    pub charity_phase2: CharityPhase2Params,
}

impl Phase2Params {
    /// Loads the compiled-in California TY2026 Phase-2 parameters.
    pub fn load() -> &'static Phase2Params {
        static PHASE2: OnceLock<Phase2Params> = OnceLock::new();
        PHASE2.get_or_init(|| {
            toml::from_str(PHASE2_PARAMS_TOML).expect("phase2-params.toml is valid")
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmtFloorParams {
    pub source: String,
    pub note: String,
    pub exemption: ByStatus<Money>,
    pub phaseout_start: ByStatus<Money>,
    pub zero_exemption_at: ByStatus<Money>,
    pub mfs_addback_threshold: Money,
    pub child_earned_add: Money,
    #[serde(deserialize_with = "percent")]
    pub phaseout_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub tax_rate: Rate,
}

/// All California TY2026 parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBrackets,
    pub tax_table: TaxTable,
    pub standard_deduction: StandardDeduction,
    pub exemption_credits: ExemptionCredits,
    pub renters_credit: RentersCredit,
    pub mental_health_tax: MentalHealthTax,
    pub itemized_deductions_limitation: ItemizedDeductionsLimitation,
    pub charity: CharityParams,
    pub capital_loss: CapitalLossParams,
    pub dependent_care: DependentCare,
    pub hoh_schedule: HohSchedule,
    pub f540nr: F540nrParams,
    pub amt_floor_2025: AmtFloorParams,
}

impl Params {
    /// The compiled-in California TY2026 parameters, parsed once.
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

/// Regular tax on `taxable_income` from bracket rows in exact cents.
pub fn bracket_tax(brackets: &[Bracket], taxable_income: Money) -> Money {
    brackets
        .iter()
        .rev()
        .find(|row| taxable_income > row.over)
        .map_or(Money::ZERO, |row| {
            row.base + (taxable_income - row.over).mul_rate(row.rate)
        })
}

/// Computes California TY2026 Form 540 line 31 tax directly from Schedules X, Y, Z
/// (`ftb.taxnews-2026-10.2026`), rounded to whole dollars.
pub fn california_tax(status: FilingStatus, taxable_income: Money) -> Money {
    let income = taxable_income.round_dollars().max(Money::ZERO);
    if income == Money::ZERO {
        return Money::ZERO;
    }
    let p = Params::load();
    bracket_tax(p.tax_brackets.get(status), income).round_dollars()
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
        let p = Params::parse(PARAMS_TOML).unwrap();
        assert_eq!(*p.standard_deduction.basic.get(Single), d(5_900));
        assert_eq!(*p.standard_deduction.basic.get(Mfj), d(11_800));

        for raw in [PARAMS_TOML, PHASE2_PARAMS_TOML] {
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
        let p2 = Phase2Params::load();
        assert_eq!(p2.mortgage.acq_limit, d(1_000_000));
        assert_eq!(p2.mortgage.he_limit, d(100_000));
        assert_eq!(
            p.hoh_schedule.qualifying_relative_gross_income_limit,
            d(5_300)
        );
        assert_eq!(p.dependent_care.expense_limit_one, d(3_000));
        assert_eq!(p.f540nr.renters_credit_for_months(Single, 6), d(30));
        assert_eq!(p.f540nr.renters_credit_for_months(Mfj, 12), d(120));
    }

    #[test]
    fn brackets_start_at_zero_and_ascend() {
        let p = Params::load();
        for status in FilingStatus::ALL {
            let rows = p.tax_brackets.get(status);
            assert_eq!(rows.len(), 9, "{status:?}");
            assert_eq!(rows[0].over, Money::ZERO);
            assert_eq!(rows[0].base, Money::ZERO);
            for pair in rows.windows(2) {
                assert!(pair[0].over < pair[1].over && pair[0].rate < pair[1].rate);
            }
        }
    }
}
