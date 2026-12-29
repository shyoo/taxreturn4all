//! Shared state itemized-deduction decoupling primitives (Wave 2A).

use t4a_money_core::{
    ExactRate, mul_rate_cents, mul_rate_dollars_cents, non_negative_cents, normalize_rate,
};

use crate::min_i64;

/// How state/local/foreign income taxes included in federal Schedule A are removed on a state return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaltDisallowanceModeKernel {
    ProportionalToCappedSalt,
    DirectStateIncomeTax,
}

/// Computes `max(medical_expenses_cents - max(agi_cents, 0) * floor_rate, 0)`.
pub fn medical_deduction(
    medical_expenses_cents: i64,
    agi_cents: i64,
    floor_rate: ExactRate,
    round_dollars: bool,
) -> i64 {
    let expenses = non_negative_cents(medical_expenses_cents);
    let base_agi = non_negative_cents(agi_cents);
    let floor = if round_dollars {
        mul_rate_dollars_cents(base_agi, floor_rate)
    } else {
        mul_rate_cents(base_agi, floor_rate)
    };
    non_negative_cents(expenses - floor)
}

/// Computes the disallowed income-tax portion of federal itemized deductions.
pub fn disallowed_salt_income_tax(
    disallowed_income_tax_cents: i64,
    total_salt_before_cap_cents: i64,
    capped_salt_cents: i64,
    mode: SaltDisallowanceModeKernel,
    round_dollars: bool,
) -> i64 {
    let tax = non_negative_cents(disallowed_income_tax_cents);
    if tax == 0 {
        return 0;
    }
    match mode {
        SaltDisallowanceModeKernel::DirectStateIncomeTax => tax,
        SaltDisallowanceModeKernel::ProportionalToCappedSalt => {
            let cap = non_negative_cents(capped_salt_cents);
            let raw_salt = non_negative_cents(total_salt_before_cap_cents);
            if raw_salt <= cap {
                return min_i64(tax, raw_salt);
            }
            let ratio = normalize_rate(cap as i128, raw_salt as i128);
            let scaled = if round_dollars {
                mul_rate_dollars_cents(tax, ratio)
            } else {
                mul_rate_cents(tax, ratio)
            };
            non_negative_cents(min_i64(scaled, cap))
        }
    }
}

/// Applies a statutory Pease overall itemized-deduction limitation and returns the limited total.
pub fn apply_pease_limitation(
    total_itemized_cents: i64,
    exempt_from_pease_cents: i64,
    agi_cents: i64,
    threshold_cents: i64,
    phaseout_rate: ExactRate,
    max_reduction_rate: ExactRate,
    round_dollars: bool,
) -> i64 {
    let total = non_negative_cents(total_itemized_cents);
    if agi_cents <= threshold_cents {
        return total;
    }
    let subject = non_negative_cents(total - non_negative_cents(exempt_from_pease_cents));
    if subject == 0 {
        return total;
    }
    let excess = non_negative_cents(agi_cents - threshold_cents);
    let phaseout = if round_dollars {
        mul_rate_dollars_cents(excess, phaseout_rate)
    } else {
        mul_rate_cents(excess, phaseout_rate)
    };
    let cap = if round_dollars {
        mul_rate_dollars_cents(subject, max_reduction_rate)
    } else {
        mul_rate_cents(subject, max_reduction_rate)
    };
    let reduction = non_negative_cents(min_i64(phaseout, cap));
    non_negative_cents(total - reduction)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn medical_salt_and_pease_helpers() {
        let r10 = normalize_rate(1, 10);
        assert_eq!(
            medical_deduction(d(12_000), d(100_000), r10, true),
            d(2_000)
        );
        assert_eq!(medical_deduction(d(8_000), d(100_000), r10, true), 0);

        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(12_000),
                d(10_000),
                SaltDisallowanceModeKernel::ProportionalToCappedSalt,
                true,
            ),
            d(6_667)
        );
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(9_000),
                d(10_000),
                SaltDisallowanceModeKernel::ProportionalToCappedSalt,
                true,
            ),
            d(8_000)
        );
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                0,
                d(10_000),
                SaltDisallowanceModeKernel::ProportionalToCappedSalt,
                true,
            ),
            0
        );
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(12_000),
                0,
                SaltDisallowanceModeKernel::ProportionalToCappedSalt,
                true,
            ),
            0
        );
        assert_eq!(
            disallowed_salt_income_tax(
                d(8_000),
                d(12_000),
                d(10_000),
                SaltDisallowanceModeKernel::DirectStateIncomeTax,
                true,
            ),
            d(8_000)
        );

        let r3 = normalize_rate(3, 100);
        let r80 = normalize_rate(80, 100);
        assert_eq!(
            apply_pease_limitation(d(40_000), 0, d(332_700), d(332_700), r3, r80, true),
            d(40_000)
        );
        assert_eq!(
            apply_pease_limitation(0, 0, d(500_000), d(332_700), r3, r80, true),
            0
        );
        assert_eq!(
            apply_pease_limitation(d(40_000), 0, d(432_700), d(332_700), r3, r80, true),
            d(37_000)
        );
        // Capped at 80% of non-exempt subject itemized ($20,000 * 80% = $16,000)
        assert_eq!(
            apply_pease_limitation(
                d(40_000),
                d(20_000),
                d(2_000_000),
                d(332_700),
                r3,
                r80,
                true,
            ),
            d(24_000)
        );
    }
}
