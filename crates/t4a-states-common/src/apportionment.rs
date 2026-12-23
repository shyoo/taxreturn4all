//! Shared Part-Year Resident and Nonresident (PY/NR) apportionment and proration primitives.
//!
//! Zero floating-point arithmetic: all ratios use exact [`Rate`] rationals rounded to the
//! statutorily specified number of decimal places via [`Rate::round_places`].

use t4a_money::{Money, Rate};

/// Configuration for computing a state PY/NR apportionment ratio (`state_income / total_income`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApportionmentRatioConfig {
    /// Decimal places on the decimal fraction (e.g. `4` for 4 decimal places like NJ `0.6667`,
    /// `3` for 3 decimal places / 1 decimal percent like IL `0.500` or VA `31.6%` -> `0.316`).
    pub decimal_places: u32,
    /// Whether to clamp the ratio to `[0, 1]`. Note: some forms (e.g. NJ-1040NR Line 41) do NOT
    /// cap above 1.0000 when out-of-state losses make `state_income > total_income`.
    pub cap_at_one: bool,
}

/// Computes `state_income / total_income` as an exact [`Rate`] rounded to `cfg.decimal_places`.
///
/// Returns [`Rate::ZERO`] when either `state_income <= 0` or `total_income <= 0`. When
/// `cfg.cap_at_one` is `true`, clamps the rounded ratio to `[0, 1]`.
pub fn compute_apportionment_ratio(
    state_income: Money,
    total_income: Money,
    cfg: ApportionmentRatioConfig,
) -> Rate {
    if state_income <= Money::ZERO || total_income <= Money::ZERO {
        return Rate::ZERO;
    }
    let raw = state_income
        .ratio(total_income)
        .expect("positive denominator guarded above");
    let rounded = raw.round_places(cfg.decimal_places);
    if cfg.cap_at_one {
        rounded.clamp_unit()
    } else if rounded < Rate::ZERO {
        Rate::ZERO
    } else {
        rounded
    }
}

/// Computes `state_income / total_income` as an exact [`Rate`] **truncated** (rounded toward
/// zero) to `cfg.decimal_places`, e.g. Ohio `Form IT NRC` Line 19 and `Form IT RC` Line 4
/// ("Carry to four digits without rounding. If greater than 1, enter 1.").
///
/// Returns [`Rate::ZERO`] when either `state_income <= 0` or `total_income <= 0`. When
/// `cfg.cap_at_one` is `true`, clamps the truncated ratio to `[0, 1]`.
pub fn compute_apportionment_ratio_truncated(
    state_income: Money,
    total_income: Money,
    cfg: ApportionmentRatioConfig,
) -> Rate {
    if state_income <= Money::ZERO || total_income <= Money::ZERO {
        return Rate::ZERO;
    }
    let raw = state_income
        .ratio(total_income)
        .expect("positive denominator guarded above");
    let scale = 10i128.pow(cfg.decimal_places);
    let truncated = Rate::new((raw.numerator() * scale) / raw.denominator(), scale);
    if cfg.cap_at_one {
        truncated.clamp_unit()
    } else if truncated < Rate::ZERO {
        Rate::ZERO
    } else {
        truncated
    }
}

/// Multiplies `amount` by `ratio`, rounding either to whole dollars or exact cents (half away from zero).
pub fn prorate_by_ratio(amount: Money, ratio: Rate, round_dollars: bool) -> Money {
    let base = amount.non_negative();
    if round_dollars {
        base.mul_rate_dollars(ratio).non_negative()
    } else {
        base.mul_rate(ratio).non_negative()
    }
}

/// Prorates `amount` by `months_resident / 12` (clamped to `0..=12`), e.g. New Jersey part-year
/// exemptions and property-tax limits (`15+ days = 1 month`).
pub fn prorate_by_months(amount: Money, months_resident: u32, round_dollars: bool) -> Money {
    let ratio = Rate::new(i128::from(months_resident.min(12)), 12);
    prorate_by_ratio(amount, ratio, round_dollars)
}

/// Prorates `amount` by `days_in_state / days_in_year` (`days_in_state` clamped to `days_in_year`),
/// optionally rounding the day ratio to `ratio_decimal_places` first (e.g. Virginia Form 760PY's
/// 3-decimal-place Ratio Schedule). Returns [`Money::ZERO`] if `days_in_year == 0`.
pub fn prorate_by_days(
    amount: Money,
    days_in_state: u32,
    days_in_year: u32,
    ratio_decimal_places: Option<u32>,
    round_dollars: bool,
) -> Money {
    if days_in_year == 0 {
        return Money::ZERO;
    }
    let clamped = days_in_state.min(days_in_year);
    let mut ratio = Rate::new(i128::from(clamped), i128::from(days_in_year));
    if let Some(places) = ratio_decimal_places {
        ratio = ratio.round_places(places).clamp_unit();
    }
    prorate_by_ratio(amount, ratio, round_dollars)
}

/// "Tax base then prorate" method (e.g. New Jersey `Form NJ-1040NR` Line 42):
/// computes tax on everywhere taxable income and multiplies by the income percentage.
pub fn tax_base_then_prorate(full_year_tax: Money, ratio: Rate, round_dollars: bool) -> Money {
    prorate_by_ratio(full_year_tax, ratio, round_dollars)
}

/// "Direct allocation with prorated deductions/exemptions" method (e.g. Illinois `Schedule NR`
/// Line 51, Georgia `Schedule 3` Line 14):
/// `(state_agi - prorate_by_ratio(full_deductions_and_exemptions, ratio, round_dollars)).non_negative()`.
pub fn direct_allocation_with_prorated_deductions(
    state_agi: Money,
    full_deductions_and_exemptions: Money,
    ratio: Rate,
    round_dollars: bool,
) -> Money {
    let prorated_deductions =
        prorate_by_ratio(full_deductions_and_exemptions, ratio, round_dollars);
    (state_agi - prorated_deductions).non_negative()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn ratio_handles_zero_negative_rounding_and_uncapped() {
        let capped_3 = ApportionmentRatioConfig {
            decimal_places: 3,
            cap_at_one: true,
        };
        assert_eq!(
            compute_apportionment_ratio(Money::ZERO, d(100_000), capped_3),
            Rate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(-5_000), d(100_000), capped_3),
            Rate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(50_000), Money::ZERO, capped_3),
            Rate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(120_000), d(100_000), capped_3),
            Rate::ONE
        );
        assert_eq!(
            compute_apportionment_ratio(d(1), d(3), capped_3),
            Rate::new(333, 1000)
        );

        // NJ-1040NR Line 41 example: $50,000 NJ / $40,000 everywhere = 1.25 (uncapped)
        let nj_cfg = ApportionmentRatioConfig {
            decimal_places: 4,
            cap_at_one: false,
        };
        let ratio = compute_apportionment_ratio(d(50_000), d(40_000), nj_cfg);
        assert_eq!(ratio, Rate::new(125, 100));
        assert_eq!(tax_base_then_prorate(d(2_000), ratio, true), d(2_500));

        // OH IT NRC / IT RC 4-decimal truncation without rounding: 1/3 -> 0.3333; 2/3 -> 0.6666 (NOT 0.6667!)
        let trunc_4 = ApportionmentRatioConfig {
            decimal_places: 4,
            cap_at_one: true,
        };
        assert_eq!(
            compute_apportionment_ratio_truncated(d(2), d(3), trunc_4),
            Rate::new(6666, 10_000)
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(120_000), d(100_000), trunc_4),
            Rate::ONE
        );
    }

    #[test]
    fn month_day_and_direct_allocation_proration() {
        // 6 months = 50% of $1,500 = $750
        assert_eq!(prorate_by_months(d(1_500), 6, true), d(750));
        // Over 12 clamps to 12/12
        assert_eq!(prorate_by_months(d(1_500), 15, true), d(1_500));

        // VA Form 760PY July 1 move (184 of 365 days -> .504 -> $930 * .504 = $468.72 -> $469)
        assert_eq!(prorate_by_days(d(930), 184, 365, Some(3), true), d(469));
        assert_eq!(prorate_by_days(d(930), 100, 0, Some(3), true), Money::ZERO);

        // GA IT-511 Schedule 3 p.27 style: GA AGI $39,093, ded+exemp $16,000, ratio 0.7898 -> 12,637 -> 26,456
        let ga_ratio = Rate::decimal("0.7898").unwrap();
        assert_eq!(
            direct_allocation_with_prorated_deductions(d(39_093), d(16_000), ga_ratio, true),
            d(26_456)
        );
    }
}
