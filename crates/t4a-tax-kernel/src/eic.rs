//! Earned Income Credit statutory formula (`irs.rp-25-32.2025 § 4.06; congress.usc26.2026 § 32`).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

use crate::{max_i64, min_i64};

/// Per-child-count EITC parameters needed for the statutory phase-in / plateau / phaseout formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EitcRowKernel {
    pub credit_rate: ExactRate,
    pub max_credit_cents: i64,
    pub phaseout_rate: ExactRate,
}

/// Computes the statutory Earned Income Credit in whole-dollar cents
/// (`irs.rp-25-32.2025 § 4.06; congress.usc26.2026 § 32`).
pub fn compute_statutory_eitc(
    earned_cents: i64,
    agi_cents: i64,
    phaseout_start_cents: i64,
    row: EitcRowKernel,
) -> i64 {
    let earned_pos = non_negative_cents(earned_cents);
    if earned_pos == 0 {
        return 0;
    }
    let phase_in = min_i64(
        round_dollars_cents(mul_rate_cents(earned_pos, row.credit_rate)),
        row.max_credit_cents,
    );
    let phaseout_base = max_i64(agi_cents, earned_pos);
    let reduction = round_dollars_cents(mul_rate_cents(
        non_negative_cents(phaseout_base - phaseout_start_cents),
        row.phaseout_rate,
    ));
    non_negative_cents(phase_in - reduction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn phase_in_plateau_phaseout_and_zero_floor() {
        let row = EitcRowKernel {
            credit_rate: normalize_rate(34, 100),
            max_credit_cents: d(4_328),
            phaseout_rate: normalize_rate(1598, 10_000),
        };
        let start = d(23_350);

        assert_eq!(compute_statutory_eitc(0, d(10_000), start, row), 0);
        assert_eq!(compute_statutory_eitc(d(-500), d(10_000), start, row), 0);
        // Phase-in: $10,000 * 34% = $3,400
        assert_eq!(
            compute_statutory_eitc(d(10_000), d(10_000), start, row),
            d(3_400)
        );
        // Plateau: capped at $4,328
        assert_eq!(
            compute_statutory_eitc(d(20_000), d(20_000), start, row),
            d(4_328)
        );
        // Phaseout triggered by AGI above start
        assert_eq!(
            compute_statutory_eitc(d(20_000), d(33_350), start, row),
            d(2_730)
        );
        // Phaseout triggered by earned income above start even if AGI is lower
        assert_eq!(
            compute_statutory_eitc(d(33_350), d(15_000), start, row),
            d(2_730)
        );
        // Fully phased out
        assert_eq!(compute_statutory_eitc(d(20_000), d(80_000), start, row), 0);
    }
}
