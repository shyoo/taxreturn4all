//! Capital Loss Carryover Worksheet and annual deduction limit
//! (`irs.i1040sd.2025, pp. 10-16; congress.usc26.2026 § 1212(b)`).

use t4a_money_core::{abs_i64, non_negative_cents};

use crate::min_i64;

/// Output of the Capital Loss Carryover Worksheet (short-term line 8, long-term line 13) in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapitalCarryoverOut {
    pub st_carryover_cents: i64,
    pub lt_carryover_cents: i64,
}

/// Computes short-term and long-term capital loss carryovers to the following tax year
/// (`irs.i1040sd.2025, pp. 10-16; congress.usc26.2026 § 1212(b)`).
pub fn compute_capital_loss_carryover(
    prior_ti_cents: i64,
    prior_l7_cents: i64,
    prior_l15_cents: i64,
    prior_l16_cents: i64,
    prior_l21_cents: i64,
) -> CapitalCarryoverOut {
    if prior_l21_cents >= 0
        || (abs_i64(prior_l21_cents) >= abs_i64(prior_l16_cents) && prior_ti_cents >= 0)
    {
        return CapitalCarryoverOut {
            st_carryover_cents: 0,
            lt_carryover_cents: 0,
        };
    }
    let l1 = prior_ti_cents;
    let l2 = non_negative_cents(-prior_l21_cents);
    let l3 = non_negative_cents(l1 + l2);
    let l4 = min_i64(l2, l3);

    let mut l5: i64 = 0;
    let mut st_carryover_cents: i64 = 0;
    if prior_l7_cents < 0 {
        l5 = -prior_l7_cents;
        let l6 = non_negative_cents(prior_l15_cents);
        let l7 = l4 + l6;
        st_carryover_cents = non_negative_cents(l5 - l7);
    }

    let mut lt_carryover_cents: i64 = 0;
    if prior_l15_cents < 0 {
        let l9 = -prior_l15_cents;
        let l10 = non_negative_cents(prior_l7_cents);
        let l11 = non_negative_cents(l4 - l5);
        let l12 = l10 + l11;
        lt_carryover_cents = non_negative_cents(l9 - l12);
    }

    CapitalCarryoverOut {
        st_carryover_cents,
        lt_carryover_cents,
    }
}

/// Computes Schedule D line 21 allowed capital loss deduction (negative cents or `0`).
pub fn compute_capital_loss_deduction(schd_l16_cents: i64, loss_limit_cents: i64) -> i64 {
    if schd_l16_cents < 0 {
        -min_i64(-schd_l16_cents, non_negative_cents(loss_limit_cents))
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn carryover_st_lt_mixed_negative_ti_and_deduction_cap() {
        // No carryover when prior_l21 >= 0 (including l21 == 0 with negative l16, and l21 > 0 with negative TI)
        assert_eq!(
            compute_capital_loss_carryover(d(50_000), d(1_000), d(2_000), d(3_000), d(3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: 0,
                lt_carryover_cents: 0,
            }
        );
        assert_eq!(
            compute_capital_loss_carryover(d(50_000), d(-5_000), 0, d(-5_000), 0),
            CapitalCarryoverOut {
                st_carryover_cents: 0,
                lt_carryover_cents: 0,
            }
        );
        assert_eq!(
            compute_capital_loss_carryover(d(-1_000), d(2_000), d(3_000), d(5_000), d(1_000)),
            CapitalCarryoverOut {
                st_carryover_cents: 0,
                lt_carryover_cents: 0,
            }
        );
        // Slightly negative prior TI (-$1k) with l21 -$3k -> l3 = $2k, l4 = $2k -> ST CO = $3k
        assert_eq!(
            compute_capital_loss_carryover(d(-1_000), d(-5_000), 0, d(-5_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: d(3_000),
                lt_carryover_cents: 0,
            }
        );
        // Small ST loss -$1k + larger LT loss -$5k, TI $50k, l21 -$3k -> ST CO $0, LT CO $3k
        assert_eq!(
            compute_capital_loss_carryover(d(50_000), d(-1_000), d(-5_000), d(-6_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: 0,
                lt_carryover_cents: d(3_000),
            }
        );
        // Positive ST gain +$2k + LT loss -$8k, TI $50k, l21 -$3k -> l10=$2k, l11=$3k, l12=$5k, LT CO=$3k
        assert_eq!(
            compute_capital_loss_carryover(d(50_000), d(2_000), d(-8_000), d(-6_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: 0,
                lt_carryover_cents: d(3_000),
            }
        );
        // Mixed ST -$5k, LT -$5k, prior TI $50k, l21 -$3k -> ST CO $2k, LT CO $5k
        assert_eq!(
            compute_capital_loss_carryover(d(50_000), d(-5_000), d(-5_000), d(-10_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: d(2_000),
                lt_carryover_cents: d(5_000),
            }
        );
        // ST-only loss -$10k with LT gain +$2k -> l16 -$8k, l21 -$3k -> ST CO $5k
        assert_eq!(
            compute_capital_loss_carryover(d(20_000), d(-10_000), d(2_000), d(-8_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: d(5_000),
                lt_carryover_cents: 0,
            }
        );
        // Negative prior TI preserves unused loss (TI -$10k, l21 -$3k -> l3 = 0, l4 = 0)
        assert_eq!(
            compute_capital_loss_carryover(d(-10_000), d(-2_000), d(-1_000), d(-3_000), d(-3_000)),
            CapitalCarryoverOut {
                st_carryover_cents: d(2_000),
                lt_carryover_cents: d(1_000),
            }
        );

        assert_eq!(compute_capital_loss_deduction(d(5_000), d(3_000)), 0);
        assert_eq!(
            compute_capital_loss_deduction(d(-1_200), d(3_000)),
            d(-1_200)
        );
        assert_eq!(
            compute_capital_loss_deduction(d(-8_000), d(3_000)),
            d(-3_000)
        );
        assert_eq!(
            compute_capital_loss_deduction(d(-8_000), d(1_500)),
            d(-1_500)
        );
    }
}
