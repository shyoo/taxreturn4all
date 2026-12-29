//! Schedule 8812 — Child Tax Credit, ODC, and Additional Child Tax Credit
//! (`irs.rp-25-32.2025 § 4.05; congress.pl119-21.2025 § 70104; congress.usc26.2026 § 24`).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

use crate::{max_i64, min_i64};

/// Parameters for Schedule 8812 CTC / ODC / ACTC calculation in cents and exact rational rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtcParams {
    pub amount_per_child_cents: i64,
    pub other_dependent_amount_cents: i64,
    pub actc_max_per_child_cents: i64,
    pub actc_earned_income_floor_cents: i64,
    pub actc_earned_income_rate: ExactRate,
    pub phaseout_threshold_cents: i64,
    pub phaseout_step_cents: i64,
    pub phaseout_reduction_cents: i64,
}

/// Computes Schedule 8812 line 11 phaseout reduction (`$50` per `$1,000` or fraction thereof over
/// the filing-status threshold).
pub fn compute_ctc_phaseout_reduction(magi_cents: i64, p: CtcParams) -> i64 {
    let excess = non_negative_cents(magi_cents - p.phaseout_threshold_cents);
    if excess <= 0 || p.phaseout_step_cents <= 0 {
        return 0;
    }
    let steps = (excess + p.phaseout_step_cents - 1) / p.phaseout_step_cents;
    p.phaseout_reduction_cents * steps
}

/// Computes Schedule 8812 line 14 nonrefundable Child Tax Credit / ODC (`min(max(0, l8 - l11), l13)`).
pub fn compute_ctc_nonrefundable(
    tentative_credits_cents: i64,
    phaseout_reduction_cents: i64,
    credit_limit_cents: i64,
) -> i64 {
    let after_phaseout =
        non_negative_cents(tentative_credits_cents - non_negative_cents(phaseout_reduction_cents));
    min_i64(after_phaseout, non_negative_cents(credit_limit_cents))
}

/// Computes Schedule 8812 line 27 refundable Additional Child Tax Credit (ACTC).
///
/// Supports both the standard earned-income formula (`15% * max(0, earned - floor)`) and the
/// 3+-qualifying-child Part II-B payroll-tax alternative (`alt_payroll_tax_cents`).
pub fn compute_actc_refundable(
    ctc_count: i64,
    initial_ctc_cents: i64,
    credits_after_phaseout_cents: i64,
    nonrefundable_used_cents: i64,
    earned_income_cents: i64,
    alt_payroll_tax_cents: i64,
    p: CtcParams,
) -> i64 {
    if ctc_count <= 0 {
        return 0;
    }
    let remaining = non_negative_cents(credits_after_phaseout_cents - nonrefundable_used_cents);
    let unused_ctc = min_i64(remaining, initial_ctc_cents);
    if unused_ctc <= 0 {
        return 0;
    }
    let max_actc = p.actc_max_per_child_cents * ctc_count;
    let cap1 = min_i64(unused_ctc, max_actc);
    let excess_earned = non_negative_cents(
        non_negative_cents(earned_income_cents) - p.actc_earned_income_floor_cents,
    );
    let pct15 = round_dollars_cents(mul_rate_cents(excess_earned, p.actc_earned_income_rate));
    if ctc_count >= 3 {
        min_i64(
            cap1,
            max_i64(pct15, non_negative_cents(alt_payroll_tax_cents)),
        )
    } else {
        min_i64(cap1, pct15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    fn base_params() -> CtcParams {
        CtcParams {
            amount_per_child_cents: d(2_200),
            other_dependent_amount_cents: d(500),
            actc_max_per_child_cents: d(1_700),
            actc_earned_income_floor_cents: d(2_500),
            actc_earned_income_rate: normalize_rate(15, 100),
            phaseout_threshold_cents: d(200_000),
            phaseout_step_cents: d(1_000),
            phaseout_reduction_cents: d(50),
        }
    }

    #[test]
    fn phaseout_ceiling_nonrefundable_and_actc_paths() {
        let p = base_params();
        assert_eq!(compute_ctc_phaseout_reduction(d(200_000), p), 0);
        // Exact step: +$1,000 -> $50
        assert_eq!(compute_ctc_phaseout_reduction(d(201_000), p), d(50));
        // +$1 over step: $201,001 -> 2 steps = $100
        assert_eq!(compute_ctc_phaseout_reduction(20_100_100, p), d(100));
        // Zero phaseout step guards against divide-by-zero
        let zero_step = CtcParams {
            phaseout_step_cents: 0,
            ..p
        };
        assert_eq!(compute_ctc_phaseout_reduction(d(250_000), zero_step), 0);

        assert_eq!(
            compute_ctc_nonrefundable(d(4_400), d(100), d(1_500)),
            d(1_500)
        );
        assert_eq!(compute_ctc_nonrefundable(d(2_200), d(5_000), d(1_500)), 0);

        // 1 child, earned $12,500 -> 15% * ($12,500 - $2,500) = $1,500 <= $1,700
        assert_eq!(
            compute_actc_refundable(1, d(2_200), d(2_200), 0, d(12_500), d(99_999), p),
            d(1_500)
        );
        // 1 child, $1,000 nonrefundable already used -> remaining unused CTC is $1,200
        assert_eq!(
            compute_actc_refundable(1, d(2_200), d(2_200), d(1_000), d(30_000), 0, p),
            d(1_200)
        );
        // 3 children, low earned income ($0) but payroll tax alt = $2,400 -> $2,400
        assert_eq!(
            compute_actc_refundable(3, d(6_600), d(6_600), 0, 0, d(2_400), p),
            d(2_400)
        );
        // 0 children -> 0
        assert_eq!(
            compute_actc_refundable(0, 0, d(500), 0, d(50_000), d(5_000), p),
            0
        );
    }
}
