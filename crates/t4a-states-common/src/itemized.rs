//! Shared state itemized-deduction decoupling primitives (medical floors, SALT disallowance,
//! and state Pease limitations). Zero floating-point arithmetic.

use t4a_money::{Money, Rate};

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
    let expenses = medical_expenses.non_negative();
    let base_agi = agi.non_negative();
    let floor = if round_dollars {
        base_agi.mul_rate_dollars(floor_rate)
    } else {
        base_agi.mul_rate(floor_rate)
    };
    (expenses - floor).non_negative()
}

/// Computes the disallowed income-tax portion of federal itemized deductions.
pub fn disallowed_salt_income_tax(
    disallowed_income_tax: Money,
    total_salt_before_cap: Money,
    capped_salt: Money,
    mode: SaltDisallowanceMode,
    round_dollars: bool,
) -> Money {
    let tax = disallowed_income_tax.non_negative();
    if tax.is_zero() {
        return Money::ZERO;
    }
    match mode {
        SaltDisallowanceMode::DirectStateIncomeTax => tax,
        SaltDisallowanceMode::ProportionalToCappedSalt => {
            let cap = capped_salt.non_negative();
            let raw_salt = total_salt_before_cap.non_negative();
            if raw_salt.is_zero() || cap.is_zero() {
                return Money::ZERO;
            }
            if raw_salt <= cap {
                return tax.min(raw_salt);
            }
            let ratio = cap.ratio(raw_salt).expect("positive raw_salt");
            let scaled = if round_dollars {
                tax.mul_rate_dollars(ratio)
            } else {
                tax.mul_rate(ratio)
            };
            scaled.min(cap).non_negative()
        }
    }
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
    let total = total_itemized.non_negative();
    if agi <= threshold || total.is_zero() {
        return total;
    }
    let subject = (total - exempt_from_pease.non_negative()).non_negative();
    if subject.is_zero() {
        return total;
    }
    let excess = (agi - threshold).non_negative();
    let phaseout = if round_dollars {
        excess.mul_rate_dollars(phaseout_rate)
    } else {
        excess.mul_rate(phaseout_rate)
    };
    let cap = if round_dollars {
        subject.mul_rate_dollars(max_reduction_rate)
    } else {
        subject.mul_rate(max_reduction_rate)
    };
    let reduction = phaseout.min(cap).non_negative();
    (total - reduction).non_negative()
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
