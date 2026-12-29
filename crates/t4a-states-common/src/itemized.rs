//! Shared state itemized-deduction decoupling primitives (medical floors, SALT disallowance,
//! and state Pease limitations). Zero floating-point arithmetic.

use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::itemized as kernel;

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

/// How state/local/foreign income taxes included in federal Schedule A are removed on a state return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaltDisallowanceMode {
    /// Proportional SALT-cap proration (e.g. Georgia Form 500 Line 12b per `IT-511` p. 17):
    /// `disallowed_income_tax * min(total_salt_before_cap, capped_salt) / total_salt_before_cap`
    /// when `total_salt_before_cap > capped_salt > 0`, otherwise `disallowed_income_tax.min(capped_salt)`.
    ProportionalToCappedSalt,
    /// Direct subtraction of claimed state/local income taxes (e.g. Virginia Schedule A Line 18
    /// when not limited by the Virginia Limited Itemized Deduction Worksheet).
    DirectStateIncomeTax,
}

/// Computes `(medical_expenses - agi.non_negative() * floor_rate).non_negative()`, e.g. Virginia's
/// decoupled 10% AGI floor vs federal 7.5%.
pub fn medical_deduction(
    medical_expenses: Money,
    agi: Money,
    floor_rate: Rate,
    round_dollars: bool,
) -> Money {
    Money::from_cents(kernel::medical_deduction(
        medical_expenses.cents(),
        agi.cents(),
        to_exact(floor_rate),
        round_dollars,
    ))
}

/// Computes the disallowed income-tax portion of federal itemized deductions.
pub fn disallowed_salt_income_tax(
    disallowed_income_tax: Money,
    total_salt_before_cap: Money,
    capped_salt: Money,
    mode: SaltDisallowanceMode,
    round_dollars: bool,
) -> Money {
    let kmode = match mode {
        SaltDisallowanceMode::ProportionalToCappedSalt => {
            kernel::SaltDisallowanceModeKernel::ProportionalToCappedSalt
        }
        SaltDisallowanceMode::DirectStateIncomeTax => {
            kernel::SaltDisallowanceModeKernel::DirectStateIncomeTax
        }
    };
    Money::from_cents(kernel::disallowed_salt_income_tax(
        disallowed_income_tax.cents(),
        total_salt_before_cap.cents(),
        capped_salt.cents(),
        kmode,
        round_dollars,
    ))
}

/// Applies a statutory Pease overall itemized-deduction limitation (`min(phaseout_rate * (agi - threshold),
/// max_reduction_rate * (total_itemized - exempt_from_pease))`) and returns the limited total.
pub fn apply_pease_limitation(
    total_itemized: Money,
    exempt_from_pease: Money,
    agi: Money,
    threshold: Money,
    phaseout_rate: Rate,
    max_reduction_rate: Rate,
    round_dollars: bool,
) -> Money {
    Money::from_cents(kernel::apply_pease_limitation(
        total_itemized.cents(),
        exempt_from_pease.cents(),
        agi.cents(),
        threshold.cents(),
        to_exact(phaseout_rate),
        to_exact(max_reduction_rate),
        round_dollars,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn medical_salt_and_pease_helpers_match_statutes() {
        // VA 10% floor: $12,000 expenses, $100,000 AGI -> $2,000
        assert_eq!(
            medical_deduction(d(12_000), d(100_000), Rate::percent("10").unwrap(), true),
            d(2_000)
        );
        assert_eq!(
            medical_deduction(d(8_000), d(100_000), Rate::percent("10").unwrap(), true),
            Money::ZERO
        );

        // GA proportional SALT disallowance: $8k non-GA tax, $12k total SALT, capped at $10k -> $6,667
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(12_000),
                d(10_000),
                SaltDisallowanceMode::ProportionalToCappedSalt,
                true,
            ),
            d(6_667)
        );
        // Uncapped SALT ($9k <= $10k) -> direct $8k
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(9_000),
                d(10_000),
                SaltDisallowanceMode::ProportionalToCappedSalt,
                true,
            ),
            d(8_000)
        );

        // Pease 3% / 80%: $40,000 subject itemized, AGI $432,700 vs $332,700 -> $100k * 3% = $3,000 reduction
        assert_eq!(
            apply_pease_limitation(
                d(40_000),
                Money::ZERO,
                d(432_700),
                d(332_700),
                Rate::percent("3").unwrap(),
                Rate::percent("80").unwrap(),
                true,
            ),
            d(37_000)
        );
    }
}
