//! California rules and parameters for tax year 2025.
//!
//! This crate holds the year's California parameters: `params.toml`, compiled in with `include_str!`
//! and deserialized into typed groups by [`Params::load`]. Every group carries a `source` citation
//! into documents registered in `research/sources/ca-2025.toml` (docs/CONVENTIONS.md#parameters).

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

pub mod amt;
pub mod charity;
pub mod credits;
pub mod f540nr;
pub mod hoh;
pub mod interview_catalog;
pub mod rental;
pub mod rules;
pub mod schd;
pub use rules::California2025;

/// The California parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params.toml");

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
fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

/// Deserializes an exact fraction `"n/d"` (`"1/10000"`) into a [`Rate`].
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

/// A bracket row: income over `over` is taxed at `rate`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    /// Base tax printed in the FTB rate schedule (not a sum of rounded brackets).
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
    pub dependent_min: Money,
    pub dependent_earned_add: Money,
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
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_step_single: Money,
    pub phaseout_step_mfs: Money,
    pub reduction_per_step: Money,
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
pub struct CalEitc {
    pub source: String,
    pub note: String,
    pub max_earned_income_and_agi: Money,
    pub investment_income_limit: Money,
    pub phaseout_start_zero_children: Money,
    pub phaseout_start_one_child: Money,
    pub phaseout_start_two_or_more: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Yctc {
    pub source: String,
    pub note: String,
    pub max_credit: Money,
    pub phaseout_threshold: Money,
    pub reduction_rate_cents: Money,
    pub complete_phaseout: Money,
    pub zero_income_max_loss: Money,
    pub zero_income_max_wages: Money,
    pub zero_income_max_agi: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fytc {
    pub source: String,
    pub note: String,
    pub max_credit_single: Money,
    pub max_credit_both: Money,
    pub phaseout_threshold: Money,
    pub reduction_rate_single_cents: Money,
    pub reduction_rate_both_cents: Money,
    pub complete_phaseout: Money,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsLimitation {
    pub source: String,
    pub note: String,
    pub threshold: ByStatus<Money>,
    #[serde(deserialize_with = "percent")]
    pub reduction_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub max_reduction_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirementRow {
    pub gross_0: Option<Money>,
    pub gross_1: Money,
    pub gross_2_plus: Money,
    pub agi_0: Option<Money>,
    pub agi_1: Money,
    pub agi_2_plus: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirements {
    pub source: String,
    pub note: String,
    pub single_under_65: FilingRequirementRow,
    pub single_65_plus: FilingRequirementRow,
    pub mfj_both_under_65: FilingRequirementRow,
    pub mfj_one_65_plus: FilingRequirementRow,
    pub mfj_both_65_plus: FilingRequirementRow,
    pub qss_under_65: FilingRequirementRow,
    pub qss_65_plus: FilingRequirementRow,
    pub children_unearned_income_ftb3800: Money,
    pub children_unearned_income_ftb3803_min: Money,
    pub children_unearned_income_ftb3803_max: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EstimatedTax {
    pub source: String,
    pub note: String,
    pub min_liability: Money,
    pub min_liability_mfs: Money,
    #[serde(deserialize_with = "percent")]
    pub short_method_factor: Rate,
    #[serde(deserialize_with = "percent")]
    pub early_payment_daily_factor: Rate,
    #[serde(deserialize_with = "percent")]
    pub current_year_pct: Rate,
    #[serde(deserialize_with = "percent")]
    pub prior_year_pct: Rate,
    #[serde(deserialize_with = "percent")]
    pub prior_year_pct_high_agi: Rate,
    pub high_agi_threshold: Money,
    pub high_agi_threshold_mfs: Money,
    pub millionaire_threshold: Money,
    pub millionaire_threshold_mfs: Money,
    #[serde(deserialize_with = "percent")]
    pub installment_pct_q1: Rate,
    #[serde(deserialize_with = "percent")]
    pub installment_pct_q2: Rate,
    #[serde(deserialize_with = "percent")]
    pub installment_pct_q3: Rate,
    #[serde(deserialize_with = "percent")]
    pub installment_pct_q4: Rate,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTaxRow {
    pub agi_up_to: Money,
    pub tax: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseTax {
    pub source: String,
    pub note: String,
    pub table: Vec<UseTaxRow>,
    #[serde(deserialize_with = "fraction")]
    pub over_200k_rate: Rate,
}

impl UseTax {
    pub fn lookup_tax(&self, ca_agi: Money) -> Money {
        for row in &self.table {
            if ca_agi <= row.agi_up_to {
                return row.tax;
            }
        }
        // Over $199,999: multiply AGI by 0.010% (0.0001) rounded to whole dollar
        ca_agi.mul_rate(self.over_200k_rate).round_dollars()
    }
}

/// All California TY2025 parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub amt: Amt,
    pub tax_brackets: TaxBrackets,
    pub tax_table: TaxTable,
    pub standard_deduction: StandardDeduction,
    pub exemption_credits: ExemptionCredits,
    pub renters_credit: RentersCredit,
    pub caleitc: CalEitc,
    pub yctc: Yctc,
    pub fytc: Fytc,
    pub mental_health_tax: MentalHealthTax,
    pub dependent_care: DependentCare,
    pub itemized_deductions_limitation: ItemizedDeductionsLimitation,
    pub filing_requirements: FilingRequirements,
    pub estimated_tax: EstimatedTax,
    pub use_tax: UseTax,
    pub hoh_schedule: HohSchedule,
    pub f540nr: F540nrParams,
    pub schd: SchdParams,
}

/// Schedule D (540) (2025) annual capital loss deduction limits.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchdParams {
    pub source: String,
    pub note: String,
    pub loss_limit_default: Money,
    pub loss_limit_mfs: Money,
}

impl SchdParams {
    pub fn loss_limit(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Mfs => self.loss_limit_mfs,
            _ => self.loss_limit_default,
        }
    }
}

/// FTB 3532 (2025) Part III lines 4-5 thresholds.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HohSchedule {
    pub source: String,
    pub note: String,
    pub qualifying_relative_gross_income_limit: Money,
    pub days_in_year: i64,
    pub more_than_half_year_days: i64,
}

/// Form 540NR (2025) special credits and part-year Renter's Credit parameters.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F540nrParams {
    pub source: String,
    pub note: String,
    pub joint_custody_hoh_max: Money,
    pub dependent_parent_max: Money,
    pub senior_hoh_max: Money,
    #[serde(deserialize_with = "percent")]
    pub special_credit_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub senior_hoh_rate: Rate,
    pub senior_hoh_agi_limit: Money,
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
pub struct Amt {
    pub source: String,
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

impl Params {
    /// The compiled-in California TY2025 parameters, parsed once.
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

/// FTB 540 Booklet (2025) pp.13,69-73,75, registered as `ftb.p540.2025`.
/// Table intervals are inclusive whole dollars; round line 19 before lookup.
/// The interval representative is independently checked against every published cell.
pub fn california_tax(status: FilingStatus, taxable_income: Money) -> Money {
    let income = taxable_income.round_dollars().max(Money::ZERO);
    let p = Params::load();
    if income == Money::ZERO {
        return Money::ZERO;
    }
    let representative = if income <= p.tax_table.use_table_below {
        let dollars = income.cents() / 100;
        // First and last published intervals are half-width; others center on $100.
        Money::from_dollars(if dollars <= 50 {
            25
        } else if dollars >= 99_951 {
            99_975
        } else {
            ((dollars + 49) / 100) * 100
        })
    } else {
        income
    };
    bracket_tax(p.tax_brackets.get(status), representative).round_dollars()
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
        assert_eq!(*p.standard_deduction.basic.get(Single), d(5_706));
        assert_eq!(*p.standard_deduction.basic.get(Mfj), d(11_412));
    }

    #[test]
    fn every_group_has_a_source_citation() {
        let doc: toml::Table = toml::from_str(PARAMS_TOML).unwrap();
        assert!(
            doc.len() >= 14,
            "expected at least 14 parameter groups, got {}",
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
        let typo = PARAMS_TOML.replace("agi_limit_single", "agi_limitt_single");
        assert!(Params::parse(&typo).is_err());
    }

    #[test]
    fn brackets_start_at_zero_and_ascend() {
        let p = Params::load();
        for status in FilingStatus::ALL {
            let rows = p.tax_brackets.get(status);
            assert_eq!(rows.len(), 9, "{status:?}");
            assert_eq!(rows[0].over, Money::ZERO);
            for pair in rows.windows(2) {
                assert!(pair[0].over < pair[1].over && pair[0].rate < pair[1].rate);
            }
        }
    }

    /// FTB 540 Booklet (2025) p.75:
    /// "Example: Chris and Pat Smith are filing a joint tax return using Form 540.
    /// Their taxable income on Form 540, line 19 is $125,000.
    /// Step 1: Range $115,084 to $145,448.
    /// Step 2: $125,000 - $115,084 = $9,916.
    /// Step 3: $9,916 x .08 = $793.28.
    /// Step 4: $3,974.82 + $793.28 = $4,768.10, rounds to $4,768."
    #[test]
    fn ftb_540_booklet_2025_tax_rate_schedule_example() {
        let p = Params::load();
        let mfj_brackets = p.tax_brackets.get(Mfj);
        let tax_exact = bracket_tax(mfj_brackets, d(125_000));
        assert_eq!(tax_exact, Money::from_cents(476_810));
        assert_eq!(tax_exact.round_dollars(), d(4_768));
    }

    #[test]
    fn exemption_credits_and_phaseout_thresholds() {
        let p = Params::load();
        assert_eq!(p.exemption_credits.personal, d(153));
        assert_eq!(p.exemption_credits.dependent, d(475));
        assert_eq!(
            *p.exemption_credits.phaseout_threshold.get(Single),
            d(252_203)
        );
        assert_eq!(*p.exemption_credits.phaseout_threshold.get(Mfj), d(504_411));
        assert_eq!(*p.exemption_credits.phaseout_threshold.get(Hoh), d(378_310));
    }

    #[test]
    fn renters_credit_limits_and_amounts() {
        let p = Params::load();
        assert_eq!(p.renters_credit.agi_limit(Single), d(53_994));
        assert_eq!(p.renters_credit.agi_limit(Mfj), d(107_988));
        assert_eq!(p.renters_credit.standard_amount(Single), d(60));
        assert_eq!(p.renters_credit.standard_amount(Mfj), d(120));
    }

    #[test]
    fn mental_health_tax_threshold_and_rate() {
        let p = Params::load();
        assert_eq!(p.mental_health_tax.threshold, d(1_000_000));
        assert_eq!(p.mental_health_tax.rate, pct("1"));
    }

    #[test]
    fn dependent_care_rate_tables() {
        let p = Params::load();
        let dc = &p.dependent_care;
        assert_eq!(dc.line7_rate(d(10_000)).unwrap(), pct("35"));
        assert_eq!(dc.line7_rate(d(22_000)).unwrap(), pct("31"));
        assert_eq!(dc.line7_rate(d(50_000)).unwrap(), pct("20"));

        assert_eq!(dc.line9_rate(d(35_000)).unwrap(), pct("50"));
        assert_eq!(dc.line9_rate(d(65_000)).unwrap(), pct("43"));
        assert_eq!(dc.line9_rate(d(95_000)).unwrap(), pct("34"));
        assert!(dc.line9_rate(d(105_000)).is_none());
    }

    #[test]
    fn use_tax_lookup_table() {
        let p = Params::load();
        assert_eq!(p.use_tax.lookup_tax(d(5_000)), d(1));
        assert_eq!(p.use_tax.lookup_tax(d(25_000)), d(2));
        assert_eq!(p.use_tax.lookup_tax(d(75_000)), d(7));
        assert_eq!(p.use_tax.lookup_tax(d(110_000)), d(11));
        assert_eq!(p.use_tax.lookup_tax(d(180_000)), d(19));
        // Over $199,999: $250,000 x 0.0001 = $25.00
        assert_eq!(p.use_tax.lookup_tax(d(250_000)), d(25));
    }
}
