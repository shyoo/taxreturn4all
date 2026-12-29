//! Shared Other-State Tax Credit (OSTC) calculation primitives (Wave 2A).

use t4a_money_core::{ExactRate, cmp_rates, non_negative_cents};

use crate::apportionment::{
    ApportionmentConfigKernel, compute_apportionment_ratio, compute_apportionment_ratio_truncated,
    prorate_by_ratio,
};
use crate::min_i64;

/// Output of an Other-State Tax Credit computation in exact cents and rational ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OstcKernelResult {
    pub ratio: ExactRate,
    pub home_tax_limit_cents: i64,
    pub credit_cents: i64,
}

fn eval_proportional_ostc_inner(
    other_qualifying_income_cents: i64,
    home_income_base_cents: i64,
    home_tax_before_credit_cents: i64,
    other_state_tax_paid_cents: i64,
    decimal_places: u32,
    round_credit_to_dollars: bool,
    truncate: bool,
) -> OstcKernelResult {
    let base = non_negative_cents(home_income_base_cents);
    let home_tax = non_negative_cents(home_tax_before_credit_cents);
    let other_tax = non_negative_cents(other_state_tax_paid_cents);
    let qual = min_i64(non_negative_cents(other_qualifying_income_cents), base);
    if qual == 0 || base == 0 || home_tax == 0 || other_tax == 0 {
        return OstcKernelResult {
            ratio: ExactRate::ZERO,
            home_tax_limit_cents: 0,
            credit_cents: 0,
        };
    }

    let ratio_cfg = ApportionmentConfigKernel {
        decimal_places,
        cap_at_one: true,
    };
    let ratio = if truncate {
        compute_apportionment_ratio_truncated(qual, base, ratio_cfg)
    } else {
        compute_apportionment_ratio(qual, base, ratio_cfg)
    };
    let home_tax_limit_cents = prorate_by_ratio(home_tax, ratio, round_credit_to_dollars);
    let credit_cents =
        non_negative_cents(min_i64(min_i64(other_tax, home_tax_limit_cents), home_tax));
    OstcKernelResult {
        ratio,
        home_tax_limit_cents,
        credit_cents,
    }
}

/// Evaluates the standard proportional Other-State Tax Credit with rounded ratio precision.
pub fn eval_proportional_ostc(
    other_qualifying_income_cents: i64,
    home_income_base_cents: i64,
    home_tax_before_credit_cents: i64,
    other_state_tax_paid_cents: i64,
    decimal_places: u32,
    round_credit_to_dollars: bool,
) -> OstcKernelResult {
    eval_proportional_ostc_inner(
        other_qualifying_income_cents,
        home_income_base_cents,
        home_tax_before_credit_cents,
        other_state_tax_paid_cents,
        decimal_places,
        round_credit_to_dollars,
        false,
    )
}

/// Evaluates proportional Other-State Tax Credit using truncated ratio precision (e.g. OH IT RC).
pub fn eval_proportional_ostc_truncated(
    other_qualifying_income_cents: i64,
    home_income_base_cents: i64,
    home_tax_before_credit_cents: i64,
    other_state_tax_paid_cents: i64,
    decimal_places: u32,
    round_credit_to_dollars: bool,
) -> OstcKernelResult {
    eval_proportional_ostc_inner(
        other_qualifying_income_cents,
        home_income_base_cents,
        home_tax_before_credit_cents,
        other_state_tax_paid_cents,
        decimal_places,
        round_credit_to_dollars,
        true,
    )
}

/// Evaluates a flat-rate Other-State Tax Credit (e.g. Pennsylvania Schedule G-L).
pub fn eval_flat_rate_ostc(
    other_qualifying_income_cents: i64,
    home_flat_rate: ExactRate,
    home_tax_before_credit_cents: i64,
    other_state_tax_paid_cents: i64,
    round_credit_to_dollars: bool,
) -> OstcKernelResult {
    let home_tax = non_negative_cents(home_tax_before_credit_cents);
    let other_tax = non_negative_cents(other_state_tax_paid_cents);
    let qual = non_negative_cents(other_qualifying_income_cents);
    if qual == 0
        || home_tax == 0
        || other_tax == 0
        || cmp_rates(home_flat_rate, ExactRate::ZERO) <= 0
    {
        return OstcKernelResult {
            ratio: ExactRate::ZERO,
            home_tax_limit_cents: 0,
            credit_cents: 0,
        };
    }

    let home_tax_limit_cents = prorate_by_ratio(qual, home_flat_rate, round_credit_to_dollars);
    let credit_cents =
        non_negative_cents(min_i64(min_i64(other_tax, home_tax_limit_cents), home_tax));
    OstcKernelResult {
        ratio: home_flat_rate,
        home_tax_limit_cents,
        credit_cents,
    }
}

/// Evaluates a nonresident "reverse credit" (e.g. Virginia Form 763 Schedule OSC).
pub fn eval_reverse_ostc(
    home_taxable_cents: i64,
    other_qualifying_taxable_cents: i64,
    home_tax_cents: i64,
    other_state_tax_paid_cents: i64,
    decimal_places: u32,
    round_credit_to_dollars: bool,
) -> OstcKernelResult {
    let home_tax = non_negative_cents(home_tax_cents);
    let other_tax = non_negative_cents(other_state_tax_paid_cents);
    let home_inc = non_negative_cents(home_taxable_cents);
    let other_inc = non_negative_cents(other_qualifying_taxable_cents);
    if home_tax == 0 || other_tax == 0 || home_inc == 0 || other_inc == 0 {
        return OstcKernelResult {
            ratio: ExactRate::ZERO,
            home_tax_limit_cents: 0,
            credit_cents: 0,
        };
    }

    let ratio = compute_apportionment_ratio(
        home_inc,
        other_inc,
        ApportionmentConfigKernel {
            decimal_places,
            cap_at_one: true,
        },
    );
    let scaled_other_tax = prorate_by_ratio(other_tax, ratio, round_credit_to_dollars);
    let credit_cents = non_negative_cents(min_i64(home_tax, scaled_other_tax));
    OstcKernelResult {
        ratio,
        home_tax_limit_cents: scaled_other_tax,
        credit_cents,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn proportional_truncated_flat_and_reverse_ostc() {
        let res = eval_proportional_ostc(d(40_000), d(100_000), d(4_800), d(2_500), 3, true);
        assert_eq!(res.ratio, normalize_rate(400, 1000));
        assert_eq!(res.home_tax_limit_cents, d(1_920));
        assert_eq!(res.credit_cents, d(1_920));

        // Capped when other income > home base
        let capped = eval_proportional_ostc(d(150_000), d(100_000), d(4_800), d(6_000), 3, true);
        assert_eq!(capped.ratio, ExactRate::ONE);
        assert_eq!(capped.credit_cents, d(4_800));

        // Truncated (OH IT RC): 2/3 -> 0.6666 -> $1,000 * 0.6666 = $666.60 -> $667
        let oh = eval_proportional_ostc_truncated(d(20_000), d(30_000), d(1_000), d(900), 4, true);
        assert_eq!(oh.ratio, normalize_rate(6666, 10_000));
        assert_eq!(oh.home_tax_limit_cents, d(667));
        assert_eq!(oh.credit_cents, d(667));

        // PA flat 3.07%
        let pa = eval_flat_rate_ostc(
            d(50_000),
            normalize_rate(307, 10_000),
            d(3_070),
            d(2_500),
            true,
        );
        assert_eq!(pa.home_tax_limit_cents, d(1_535));
        assert_eq!(pa.credit_cents, d(1_535));

        // Zero/negative rate returns zero
        let zero_flat = eval_flat_rate_ostc(d(50_000), ExactRate::ZERO, d(3_070), d(2_500), true);
        assert_eq!(zero_flat.credit_cents, 0);

        // VA reverse credit
        let rev = eval_reverse_ostc(d(20_000), d(80_000), d(1_000), d(3_200), 3, true);
        assert_eq!(rev.ratio, normalize_rate(250, 1000));
        assert_eq!(rev.home_tax_limit_cents, d(800));
        assert_eq!(rev.credit_cents, d(800));

        // Zero edge cases: test every single zero guard individually
        let zero_out = OstcKernelResult {
            ratio: ExactRate::ZERO,
            home_tax_limit_cents: 0,
            credit_cents: 0,
        };
        assert_eq!(
            eval_proportional_ostc(0, d(100_000), d(4_800), d(2_500), 3, true),
            zero_out
        );
        assert_eq!(
            eval_proportional_ostc(d(40_000), 0, d(4_800), d(2_500), 3, true),
            zero_out
        );
        assert_eq!(
            eval_proportional_ostc(d(40_000), d(100_000), 0, d(2_500), 3, true),
            zero_out
        );
        assert_eq!(
            eval_proportional_ostc(d(40_000), d(100_000), d(4_800), 0, 3, true),
            zero_out
        );
        let r307 = normalize_rate(307, 10_000);
        assert_eq!(
            eval_flat_rate_ostc(0, r307, d(3_070), d(2_500), true),
            zero_out
        );
        assert_eq!(
            eval_flat_rate_ostc(d(50_000), r307, 0, d(2_500), true),
            zero_out
        );
        assert_eq!(
            eval_flat_rate_ostc(d(50_000), r307, d(3_070), 0, true),
            zero_out
        );
        assert_eq!(
            eval_flat_rate_ostc(d(50_000), ExactRate::ZERO, d(3_070), d(2_500), true),
            zero_out
        );
        assert_eq!(
            eval_reverse_ostc(0, d(80_000), d(1_000), d(3_200), 3, true),
            zero_out
        );
        assert_eq!(
            eval_reverse_ostc(d(20_000), 0, d(1_000), d(3_200), 3, true),
            zero_out
        );
        assert_eq!(
            eval_reverse_ostc(d(20_000), d(80_000), 0, d(3_200), 3, true),
            zero_out
        );
        assert_eq!(
            eval_reverse_ostc(d(20_000), d(80_000), d(1_000), 0, 3, true),
            zero_out
        );
    }
}
