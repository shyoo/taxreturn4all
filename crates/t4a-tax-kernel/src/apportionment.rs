//! Shared Part-Year Resident and Nonresident (PY/NR) apportionment and proration primitives (Wave 2A).

use t4a_money_core::{
    ExactRate, clamp_unit_rate, mul_rate_cents, mul_rate_dollars_cents, non_negative_cents,
    normalize_rate, pow10_i128, round_rate_places,
};

use crate::min_u32;

/// Configuration for computing a state PY/NR apportionment ratio (`state_income / total_income`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApportionmentConfigKernel {
    pub decimal_places: u32,
    pub cap_at_one: bool,
}

/// Computes `state_income_cents / total_income_cents` as an exact [`ExactRate`] rounded half away
/// from zero to `cfg.decimal_places`.
pub fn compute_apportionment_ratio(
    state_income_cents: i64,
    total_income_cents: i64,
    cfg: ApportionmentConfigKernel,
) -> ExactRate {
    if state_income_cents <= 0 || total_income_cents <= 0 {
        return ExactRate::ZERO;
    }
    let raw = normalize_rate(state_income_cents as i128, total_income_cents as i128);
    let rounded = round_rate_places(raw, cfg.decimal_places);
    if cfg.cap_at_one {
        clamp_unit_rate(rounded)
    } else {
        rounded
    }
}

/// Computes `state_income_cents / total_income_cents` as an exact [`ExactRate`] **truncated**
/// (rounded toward zero) to `cfg.decimal_places`.
pub fn compute_apportionment_ratio_truncated(
    state_income_cents: i64,
    total_income_cents: i64,
    cfg: ApportionmentConfigKernel,
) -> ExactRate {
    if state_income_cents <= 0 || total_income_cents <= 0 {
        return ExactRate::ZERO;
    }
    let raw = normalize_rate(state_income_cents as i128, total_income_cents as i128);
    let scale = pow10_i128(cfg.decimal_places);
    let truncated = normalize_rate((raw.num * scale) / raw.den, scale);
    if cfg.cap_at_one {
        clamp_unit_rate(truncated)
    } else {
        truncated
    }
}

/// Multiplies `max(amount_cents, 0)` by `ratio`, rounding either to whole dollars (in cents) or
/// exact cents (half away from zero).
pub fn prorate_by_ratio(amount_cents: i64, ratio: ExactRate, round_dollars: bool) -> i64 {
    let base = non_negative_cents(amount_cents);
    if round_dollars {
        non_negative_cents(mul_rate_dollars_cents(base, ratio))
    } else {
        non_negative_cents(mul_rate_cents(base, ratio))
    }
}

/// Prorates `amount_cents` by `min(months_resident, 12) / 12`.
pub fn prorate_by_months(amount_cents: i64, months_resident: u32, round_dollars: bool) -> i64 {
    let clamped = min_u32(months_resident, 12);
    let ratio = normalize_rate(clamped as i128, 12);
    prorate_by_ratio(amount_cents, ratio, round_dollars)
}

/// Prorates `amount_cents` by `min(days_in_state, days_in_year) / days_in_year`, optionally
/// rounding the day ratio to `ratio_decimal_places` first. Returns `0` if `days_in_year == 0`.
pub fn prorate_by_days(
    amount_cents: i64,
    days_in_state: u32,
    days_in_year: u32,
    ratio_decimal_places: Option<u32>,
    round_dollars: bool,
) -> i64 {
    if days_in_year == 0 {
        return 0;
    }
    let clamped = min_u32(days_in_state, days_in_year);
    let raw = normalize_rate(clamped as i128, days_in_year as i128);
    let ratio = match ratio_decimal_places {
        Some(places) => clamp_unit_rate(round_rate_places(raw, places)),
        None => raw,
    };
    prorate_by_ratio(amount_cents, ratio, round_dollars)
}

/// "Tax base then prorate" method: multiplies full-year tax by the apportionment ratio.
pub fn tax_base_then_prorate(
    full_year_tax_cents: i64,
    ratio: ExactRate,
    round_dollars: bool,
) -> i64 {
    prorate_by_ratio(full_year_tax_cents, ratio, round_dollars)
}

/// "Direct allocation with prorated deductions/exemptions" method.
pub fn direct_allocation_with_prorated_deductions(
    state_agi_cents: i64,
    full_deductions_and_exemptions_cents: i64,
    ratio: ExactRate,
    round_dollars: bool,
) -> i64 {
    let prorated_deductions =
        prorate_by_ratio(full_deductions_and_exemptions_cents, ratio, round_dollars);
    non_negative_cents(state_agi_cents - prorated_deductions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn ratios_rounded_truncated_and_uncapped() {
        let capped_3 = ApportionmentConfigKernel {
            decimal_places: 3,
            cap_at_one: true,
        };
        assert_eq!(
            compute_apportionment_ratio(0, d(100_000), capped_3),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(-5_000), d(100_000), capped_3),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(50_000), 0, capped_3),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio(d(120_000), d(100_000), capped_3),
            ExactRate::ONE
        );
        assert_eq!(
            compute_apportionment_ratio(d(1), d(3), capped_3),
            normalize_rate(333, 1000)
        );
        assert_eq!(
            compute_apportionment_ratio(d(2), d(3), capped_3),
            normalize_rate(667, 1000)
        );

        let nj_cfg = ApportionmentConfigKernel {
            decimal_places: 4,
            cap_at_one: false,
        };
        let ratio = compute_apportionment_ratio(d(50_000), d(40_000), nj_cfg);
        assert_eq!(ratio, normalize_rate(125, 100));
        assert_eq!(tax_base_then_prorate(d(2_000), ratio, true), d(2_500));

        let trunc_4 = ApportionmentConfigKernel {
            decimal_places: 4,
            cap_at_one: true,
        };
        assert_eq!(
            compute_apportionment_ratio_truncated(0, d(100_000), trunc_4),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(-100), d(100_000), trunc_4),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(50_000), 0, trunc_4),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(50_000), d(-100), trunc_4),
            ExactRate::ZERO
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(2), d(3), trunc_4),
            normalize_rate(6666, 10_000)
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(120_000), d(100_000), trunc_4),
            ExactRate::ONE
        );
        assert_eq!(
            compute_apportionment_ratio_truncated(d(50_000), d(40_000), nj_cfg),
            normalize_rate(125, 100)
        );
    }

    #[test]
    fn month_day_and_direct_allocation_proration() {
        assert_eq!(prorate_by_months(d(1_500), 6, true), d(750));
        assert_eq!(prorate_by_months(d(1_500), 15, true), d(1_500));
        assert_eq!(prorate_by_days(d(930), 184, 365, Some(3), true), d(469));
        assert_eq!(prorate_by_days(d(930), 100, 0, Some(3), true), 0);
        assert_eq!(prorate_by_days(d(1_000), 182, 364, None, false), d(500));
        let ga_ratio = normalize_rate(7898, 10_000);
        assert_eq!(
            direct_allocation_with_prorated_deductions(d(39_093), d(16_000), ga_ratio, true),
            d(26_456)
        );
    }
}
