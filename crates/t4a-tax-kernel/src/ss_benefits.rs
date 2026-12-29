//! Taxable Social Security Benefits (`irs.p505.2026, Ws 2-2, p. 33; congress.usc26.2026 § 86`).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

use crate::min_i64;

/// Filing-status-specific thresholds and statutory percentages for IRC § 86.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SsBenefitsParams {
    pub base_cents: i64,
    pub adjusted_base_cents: i64,
    pub tier1_rate: ExactRate,
    pub tier2_rate: ExactRate,
    pub max_taxable_rate: ExactRate,
    pub mfs_lived_together: bool,
}

/// Computes taxable Social Security benefits (IRS Pub 505 Worksheet 2-2 line 18) in whole-dollar
/// cents (`irs.p505.2026, Ws 2-2, p. 33; congress.usc26.2026 § 86`).
pub fn compute_ss_benefits_taxable(
    gross_ss_cents: i64,
    other_income_cents: i64,
    tax_exempt_interest_cents: i64,
    ws_adjustments_cents: i64,
    p: SsBenefitsParams,
) -> i64 {
    if gross_ss_cents <= 0 {
        return 0;
    }
    let half_ss = mul_rate_cents(gross_ss_cents, ExactRate { num: 1, den: 2 });
    let combined = non_negative_cents(
        half_ss + other_income_cents + tax_exempt_interest_cents - ws_adjustments_cents,
    );
    if combined <= p.base_cents {
        return 0;
    }
    let cap = round_dollars_cents(mul_rate_cents(gross_ss_cents, p.max_taxable_rate));
    if p.mfs_lived_together {
        let tier2 = round_dollars_cents(mul_rate_cents(combined, p.tier2_rate));
        return min_i64(tier2, cap);
    }

    let l9 = non_negative_cents(combined - p.base_cents);
    let tier1_max = mul_rate_cents(
        non_negative_cents(p.adjusted_base_cents - p.base_cents),
        p.tier1_rate,
    );
    let l12 = min_i64(
        min_i64(mul_rate_cents(l9, p.tier1_rate), tier1_max),
        half_ss,
    );
    let l13 = non_negative_cents(combined - p.adjusted_base_cents);
    let l14 = mul_rate_cents(l13, p.tier2_rate);
    let l15 = round_dollars_cents(l12 + l14);
    min_i64(l15, cap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    fn single_params() -> SsBenefitsParams {
        SsBenefitsParams {
            base_cents: d(25_000),
            adjusted_base_cents: d(34_000),
            tier1_rate: normalize_rate(50, 100),
            tier2_rate: normalize_rate(85, 100),
            max_taxable_rate: normalize_rate(85, 100),
            mfs_lived_together: false,
        }
    }

    #[test]
    fn zero_tier1_tier2_cap_and_mfs_together() {
        let sp = single_params();
        assert_eq!(compute_ss_benefits_taxable(0, d(50_000), 0, 0, sp), 0);
        assert_eq!(compute_ss_benefits_taxable(d(-100), d(50_000), 0, 0, sp), 0);
        // Combined = 10k + 15k = 25k <= 25k base -> 0
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(15_000), 0, 0, sp),
            0
        );
        // Tier 1: combined = 10k + 20k = 30k -> 50% * (30k - 25k) = 2,500
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(20_000), 0, 0, sp),
            d(2_500)
        );
        // Non-zero tax-exempt interest (+$5k) pushes combined from $25k to $30k -> $2,500
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(15_000), d(5_000), 0, sp),
            d(2_500)
        );
        // Non-zero worksheet adjustments (-$5k) pulls combined from $30k back to $25k -> $0
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(20_000), 0, d(5_000), sp),
            0
        );
        // Tier 2: combined = 10k + 30k = 40k -> min(4,500, 10k) + 85% * 6k = 4,500 + 5,100 = 9,600
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(30_000), 0, 0, sp),
            d(9_600)
        );
        // 85% cap: 20k * 85% = 17,000
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(100_000), 0, 0, sp),
            d(17_000)
        );
        // MFS lived together (base = 0): combined = 10k + 10k = 20k -> 85% * 20k = 17,000
        let mfs = SsBenefitsParams {
            base_cents: 0,
            adjusted_base_cents: 0,
            mfs_lived_together: true,
            ..sp
        };
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(10_000), 0, 0, mfs),
            d(17_000)
        );
        assert_eq!(
            compute_ss_benefits_taxable(d(20_000), d(2_000), 0, 0, mfs),
            d(10_200)
        );
    }
}
