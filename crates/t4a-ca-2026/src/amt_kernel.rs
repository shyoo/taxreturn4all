//! Pure arithmetic for resident Schedule P (540). The caller supplies the year/status
//! parameters and handles eligibility, overrides, and unsupported cases.

use t4a_money::{Money, Rate};
use t4a_tax_kernel::penalties_and_intake::compute_excess_above_cap_cents;

/// MFS add-back worksheet (`ftb.ischp.2025, Line 21`).
pub(crate) fn adjust_mfs_income(
    income: Money,
    threshold: Money,
    exemption: Money,
    rate: Rate,
) -> Money {
    income
        + positive_difference(income, threshold)
            .mul_rate(rate)
            .min(exemption)
}

/// Ordinary exemption before any child limitation (`ftb.ischp.2025, Line 22`).
pub(crate) fn phased_exemption(
    income: Money,
    exemption: Money,
    phaseout_start: Money,
    zero_exemption_at: Money,
    rate: Rate,
) -> Money {
    if income >= zero_exemption_at {
        return Money::ZERO;
    }
    let reduction = positive_difference(income, phaseout_start).mul_rate(rate);
    positive_difference(exemption, reduction)
}

/// Floor a worksheet subtraction at zero (`ftb.schp.2025, Lines 23 and 26`).
pub(crate) fn positive_difference(amount: Money, subtrahend: Money) -> Money {
    Money::from_cents(compute_excess_above_cap_cents(
        amount.cents(),
        subtrahend.cents(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mfs_addback_starts_above_threshold_and_caps_at_exemption() {
        let threshold = Money::from_dollars(479_188);
        let exemption = Money::from_dollars(61_830);
        let rate = Rate::new(1, 4);

        for income in [threshold - Money::from_cents(1), threshold] {
            assert_eq!(
                adjust_mfs_income(income, threshold, exemption, rate),
                income
            );
        }
        assert_eq!(
            adjust_mfs_income(threshold + Money::from_cents(2), threshold, exemption, rate),
            threshold + Money::from_cents(3)
        );
        let income = Money::from_dollars(800_000);
        assert_eq!(
            adjust_mfs_income(income, threshold, exemption, rate),
            income + exemption
        );
    }

    #[test]
    fn ordinary_exemption_respects_phaseout_and_explicit_cutoff() {
        let base = Money::from_cents(103);
        let start = Money::from_cents(100);
        let cutoff = Money::from_cents(200);
        let rate = Rate::new(1, 4);

        for (income, expected) in [
            (99, 103),
            (100, 103),
            (101, 103),
            (102, 102),
            (199, 78),
            (200, 0),
        ] {
            assert_eq!(
                phased_exemption(Money::from_cents(income), base, start, cutoff, rate),
                Money::from_cents(expected),
            );
        }
        assert_eq!(
            phased_exemption(
                Money::from_cents(600),
                base,
                start,
                Money::from_cents(800),
                rate
            ),
            Money::ZERO,
        );
    }
}
