//! Form 8959 — Additional Medicare Tax (`irs.p505.2026, p. 34; irs.f8959.2025; irs.i8959.2025, p. 4`).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

/// One Form W-2's Medicare wages (Box 5) and Medicare tax withheld (Box 6) in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W2MedicareRow {
    pub box5_wages_cents: i64,
    pub box6_withheld_cents: i64,
}

/// Returns `true` when a W-2 reports positive Box 6 withholding with blank or non-positive Box 5
/// Medicare wages (`irs.i8959.2025, p. 4`).
pub const fn w2_has_blank_box5_with_box6(row: W2MedicareRow) -> bool {
    row.box6_withheld_cents > 0 && row.box5_wages_cents <= 0
}

/// Computes Form 8959 Part I + Part II Additional Medicare Tax (line 18), rounded to whole dollars
/// in cents (`irs.p505.2026, p. 34; irs.f8959.2025`).
pub fn compute_f8959_part1_2_tax(
    medicare_wages_cents: i64,
    se_net_earnings_cents: i64,
    threshold_cents: i64,
    addl_rate: ExactRate,
) -> i64 {
    let w_excess = non_negative_cents(medicare_wages_cents - threshold_cents);
    let rem_thr = non_negative_cents(threshold_cents - medicare_wages_cents);
    let se_excess = non_negative_cents(se_net_earnings_cents - rem_thr);
    round_dollars_cents(mul_rate_cents(w_excess + se_excess, addl_rate))
}

/// Computes Form 8959 Part V Additional Medicare Tax withholding credit (line 24) in whole-dollar
/// cents (`irs.i8959.2025, p. 4`).
///
/// Sums Box 5 and Box 6 **only** over rows with `box5_wages_cents > 0`, rounds regular Medicare
/// tax (`total_box5 * regular_medicare_rate`) to whole dollars before subtracting, and floors at
/// zero so W-2 Box 6 half-dollar rounding ties never produce a phantom `$1` credit.
pub fn compute_f8959_part5_withholding(
    w2s: &[W2MedicareRow],
    regular_medicare_rate: ExactRate,
) -> i64 {
    let mut total_box5: i64 = 0;
    let mut total_box6: i64 = 0;
    let mut i: usize = 0;
    while i < w2s.len() {
        let row = w2s[i];
        if row.box5_wages_cents > 0 {
            total_box5 += row.box5_wages_cents;
            total_box6 += row.box6_withheld_cents;
        }
        i += 1;
    }
    if total_box5 <= 0 {
        return 0;
    }
    let regular = round_dollars_cents(mul_rate_cents(total_box5, regular_medicare_rate));
    non_negative_cents(round_dollars_cents(total_box6) - regular)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn part1_2_handles_wage_and_se_threshold_interaction() {
        let addl = normalize_rate(9, 1000);
        // Below threshold combined -> 0
        assert_eq!(
            compute_f8959_part1_2_tax(d(120_000), d(50_000), d(200_000), addl),
            0
        );
        // Wages below threshold, SE pushes $30,000 over -> $270
        assert_eq!(
            compute_f8959_part1_2_tax(d(150_000), d(80_000), d(200_000), addl),
            d(270)
        );
        // Wages above threshold ($50k over) + SE ($40k) -> $90k * 0.9% = $810
        assert_eq!(
            compute_f8959_part1_2_tax(d(250_000), d(40_000), d(200_000), addl),
            d(810)
        );
    }

    #[test]
    fn part5_excludes_blank_box5_and_handles_rounding_tie() {
        let reg = normalize_rate(145, 10_000);
        // Empty slice -> 0
        assert_eq!(compute_f8959_part5_withholding(&[], reg), 0);
        // Single blank Box 5 row with $33 Box 6 -> 0
        let single_blank = W2MedicareRow {
            box5_wages_cents: 0,
            box6_withheld_cents: d(33),
        };
        assert!(w2_has_blank_box5_with_box6(single_blank));
        assert!(!w2_has_blank_box5_with_box6(W2MedicareRow {
            box5_wages_cents: 0,
            box6_withheld_cents: 0,
        }));
        assert_eq!(compute_f8959_part5_withholding(&[single_blank], reg), 0);

        // Two W-2s: $50k/$725 + blank/$33 -> 0
        let w2s = [
            W2MedicareRow {
                box5_wages_cents: d(50_000),
                box6_withheld_cents: d(725),
            },
            single_blank,
        ];
        assert!(!w2_has_blank_box5_with_box6(w2s[0]));
        assert_eq!(compute_f8959_part5_withholding(&w2s, reg), 0);

        // Half-dollar tie: $35,000 * 1.45% = $507.50 -> $508 regular Medicare
        let tie = [W2MedicareRow {
            box5_wages_cents: d(35_000),
            box6_withheld_cents: d(508),
        }];
        assert_eq!(compute_f8959_part5_withholding(&tie, reg), 0);

        // Multi-W-2 excess: ($150k + $250k) * 1.45% = $5,800; ($2,175 + $4,075) = $6,250 -> $450
        let multi = [
            W2MedicareRow {
                box5_wages_cents: d(150_000),
                box6_withheld_cents: d(2_175),
            },
            W2MedicareRow {
                box5_wages_cents: d(250_000),
                box6_withheld_cents: d(4_075),
            },
        ];
        assert_eq!(compute_f8959_part5_withholding(&multi, reg), d(450));
    }
}
