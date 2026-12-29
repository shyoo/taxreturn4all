//! Pure `#![no_std]` Wave 2D-B kernels: Forms 4562, 4797, 8829, 461, 8582, and Schedule K-1.
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target:
//! - Zero `std`, zero `alloc`, zero `serde`, zero `Hash`.
//! - Only `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on structs and enums.
//! - Explicit `while` loops, slice indexing, primitive integer arithmetic,
//!   [`t4a_money_core`] helpers, and `crate::{min_i64, max_i64}`.
//!
//! Primary citations:
//! - Form 4562: `irs.dft.f4562.2026`, `irs.p946.2025`, `irs.rp-25-32.2025 § 4.24`,
//!   `congress.pl119-21.2025 §§ 70301, 70306`, `congress.usc26.2026 §§ 168(k), 179, 195, 197, 280F`.
//! - Form 4797: `irs.dft.f4797.2026`, `irs.i4797.2025`, `irs.i1040sd.2025`,
//!   `congress.usc26.2026 §§ 1231, 1245, 1250`.
//! - Form 8829: `irs.f8829.2026`, `irs.dft.i8829.2026`, `irs.rp-13-13.2013 §§ 4.01-4.08`,
//!   `congress.pl119-21.2025 §§ 70108, 70120`, `congress.usc26.2026 § 280A`.
//! - Form 461: `irs.dft.f461.2026`, `irs.dft.i461.2026`, `irs.rp-25-32.2025 § 4.31`,
//!   `congress.pl119-21.2025 § 70601`, `congress.usc26.2026 § 461(l)`.
//! - Form 8582: `irs.dft.f8582.2026`, `irs.p925.2025`, `congress.usc26.2026 § 469`.
//! - Schedule K-1: `irs.dft.i1065sk1.2026`, `irs.dft.i1120ssk.2026`, `irs.dft.i1041sk1.2026`,
//!   `congress.usc26.2026 §§ 179, 199A, 469, 1402, 1411`.

use t4a_money_core::{
    ExactRate, cmp_rates, mul_rate_cents, mul_rate_dollars_cents, mul_rates, non_negative_cents,
    normalize_rate, round_dollars_cents,
};

use crate::{max_i64, min_i64};

// ============================================================================
// 1. Form 4562 — Depreciation and Amortization
//    (IRC §§ 168(k), 179, 195, 197, 280F; Rev. Proc. 2025-32 § 4.24;
//     P.L. 119-21 §§ 70301, 70306; irs.dft.f4562.2026; irs.p946.2025)
// ============================================================================

/// Multiplies `amount_cents` by exact rational `num / den`, rounding half away from zero to whole
/// dollars (returned in cents). Returns `0` when `den <= 0`, `num <= 0`, or `amount_cents == 0`
/// (`irs.dft.f4562.2026; irs.p946.2025`).
pub fn mul_rational_dollars(amount_cents: i64, num: i64, den: i64) -> i64 {
    if den <= 0 || amount_cents == 0 || num <= 0 {
        return 0;
    }
    mul_rate_dollars_cents(amount_cents, normalize_rate(num as i128, den as i128))
}

/// Resolves the placed-in-service quarter (`1..=4`) from an explicit quarter or month (`1..=12`),
/// defaulting to quarter `1` when neither is in range (`irs.p946.2025, Mid-Quarter Convention`).
#[allow(clippy::manual_range_contains)]
pub fn quarter_from_month(quarter_in: i64, month: i64) -> i64 {
    if quarter_in >= 1 && quarter_in <= 4 {
        quarter_in
    } else if month >= 1 && month <= 12 {
        (month - 1) / 3 + 1
    } else {
        1
    }
}

/// Computes Year 1 MACRS/ADS straight-line mid-month depreciation in whole-dollar cents:
/// `round(basis * (2 * (12 - month) + 1) / recovery_half_months)`
/// (`recovery_half_months` is `660` for 27.5-yr, `720` for 30-yr, `936` for 39-yr, `960` for
/// 40-yr, `1200` for 50-yr) (`irs.p946.2025, Tables A-6, A-7, A-7a, A-13; irs.p527.2025`).
#[allow(clippy::manual_range_contains)]
pub fn compute_f4562_sl_mid_month_y1(
    basis_cents: i64,
    month: i64,
    recovery_half_months: i64,
) -> i64 {
    if month < 1 || month > 12 || recovery_half_months <= 0 {
        return 0;
    }
    mul_rational_dollars(basis_cents, 2 * (12 - month) + 1, recovery_half_months)
}

/// Computes Year 1 MACRS/ADS straight-line mid-quarter depreciation in whole-dollar cents:
/// `round(basis * (2 * (4 - quarter) + 1) / (8 * recovery_years))` (`irs.p946.2025`).
#[allow(clippy::manual_range_contains)]
pub fn compute_f4562_sl_mid_quarter_y1(basis_cents: i64, quarter: i64, recovery_years: i64) -> i64 {
    if quarter < 1 || quarter > 4 || recovery_years <= 0 {
        return 0;
    }
    mul_rational_dollars(basis_cents, 2 * (4 - quarter) + 1, 8 * recovery_years)
}

/// Computes Year 1 MACRS/ADS straight-line half-year depreciation in whole-dollar cents:
/// `round(basis / (2 * recovery_years))` (`irs.p946.2025`).
pub fn compute_f4562_sl_half_year_y1(basis_cents: i64, recovery_years: i64) -> i64 {
    if recovery_years <= 0 {
        return 0;
    }
    mul_rational_dollars(basis_cents, 1, 2 * recovery_years)
}

/// Applies a Pub 946 Year 1 MACRS/ADS table rate to `basis_cents`, rounded to whole dollars
/// (`irs.p946.2025, Tables A-1..A-18`).
pub fn compute_f4562_macrs_table_y1(basis_cents: i64, table_rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(basis_cents, table_rate)
}

/// Computes current-year Form 4562 Part VI amortization:
/// `round(cost * current_year_months / total_months)`
/// (`irs.dft.f4562.2026, Part VI line 42(f); congress.usc26.2026 §§ 195, 197, 461(g)`).
pub fn compute_f4562_amortization_current_year(
    cost_cents: i64,
    current_year_months: i64,
    total_months: i64,
) -> i64 {
    mul_rational_dollars(cost_cents, current_year_months, total_months)
}

/// Computes elected Section 179 cost for a single non-listed property item, bounded by cost (when
/// nonzero) and the heavy SUV dollar cap (`congress.usc26.2026 § 179(b)(5); irs.rp-25-32.2025 § 4.24`).
pub fn compute_f4562_sec179_item_elected(
    cost_cents: i64,
    elected_cents: i64,
    is_heavy_suv: bool,
    suv_cap_cents: i64,
) -> i64 {
    let bounded = if cost_cents != 0 {
        min_i64(elected_cents, cost_cents)
    } else {
        elected_cents
    };
    if is_heavy_suv {
        min_i64(bounded, suv_cap_cents)
    } else {
        bounded
    }
}

/// Parameters for Form 4562 Part I Section 179 dollar limit and investment phase-out
/// (`irs.rp-25-32.2025 § 4.24; congress.pl119-21.2025 § 70306; congress.usc26.2026 § 179(b)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sec179ParamsKernel {
    pub max_amount_cents: i64,
    pub phaseout_threshold_cents: i64,
}

/// Form 4562 Part I Lines 12 and 13 deduction and carryover outputs in cents
/// (`irs.dft.f4562.2026, Part I lines 12-13; congress.usc26.2026 § 179(b)(3)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sec179DeductionOut {
    pub l12_deduction_cents: i64,
    pub l13_carryover_cents: i64,
}

/// Full Form 4562 Part I Section 179 summary (`l1, l3, l4, l5, l9, l11, l12, l13`) in cents
/// (`irs.dft.f4562.2026, Part I lines 1-13; congress.usc26.2026 § 179`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sec179Part1Out {
    pub l1_max_cents: i64,
    pub l3_threshold_cents: i64,
    pub l4_reduction_cents: i64,
    pub l5_dollar_limit_cents: i64,
    pub l9_tentative_cents: i64,
    pub l11_biz_income_limit_cents: i64,
    pub l12_deduction_cents: i64,
    pub l13_carryover_cents: i64,
}

/// Form 4562 Part I Line 4 reduction in Section 179 limitation: `max(0, l2 - l3)`
/// (`congress.usc26.2026 § 179(b)(2); irs.dft.f4562.2026, Line 4`).
pub fn compute_f4562_sec179_reduction(l2_total_cost_cents: i64, l3_threshold_cents: i64) -> i64 {
    non_negative_cents(l2_total_cost_cents - l3_threshold_cents)
}

/// Form 4562 Part I Line 5 dollar limitation after phase-out and optional MFS allocation
/// (`congress.usc26.2026 § 179(b)(1),(2),(4); irs.dft.f4562.2026, Line 5`).
pub fn compute_f4562_sec179_dollar_limit(
    l1_max_cents: i64,
    l4_reduction_cents: i64,
    is_mfs: bool,
    mfs_allocation_rate: ExactRate,
) -> i64 {
    let base = non_negative_cents(l1_max_cents - l4_reduction_cents);
    if base == 0 {
        return 0;
    }
    if is_mfs {
        mul_rate_dollars_cents(base, mfs_allocation_rate)
    } else {
        base
    }
}

/// Form 4562 Part I Line 9 tentative Section 179 deduction: `min(l5, l8)`
/// (`irs.dft.f4562.2026, Line 9`).
pub fn compute_f4562_sec179_tentative(
    l5_dollar_limit_cents: i64,
    l8_total_elected_cents: i64,
) -> i64 {
    min_i64(l5_dollar_limit_cents, l8_total_elected_cents)
}

/// Form 4562 Part I Line 11 business income limitation: `min(max(0, active_income), l5)`
/// (`congress.usc26.2026 § 179(b)(3)(A); irs.dft.f4562.2026, Line 11`).
pub fn compute_f4562_sec179_biz_income_limit(
    active_biz_income_cents: i64,
    l5_dollar_limit_cents: i64,
) -> i64 {
    if l5_dollar_limit_cents == 0 {
        0
    } else {
        min_i64(
            non_negative_cents(active_biz_income_cents),
            l5_dollar_limit_cents,
        )
    }
}

/// Form 4562 Part I Lines 12 & 13: allowed deduction and carryforward to the next tax year.
/// Conserves `l9 + l10 == l12 + l13` whenever `l9 + l10 >= 0` and `l11 >= 0`
/// (`congress.usc26.2026 § 179(b)(3)(B); irs.dft.f4562.2026, Lines 12-13`).
pub fn compute_f4562_sec179_deduction(
    l9_tentative_cents: i64,
    l10_prior_carryover_cents: i64,
    l11_biz_income_limit_cents: i64,
) -> Sec179DeductionOut {
    let available = l9_tentative_cents + l10_prior_carryover_cents;
    let l12_deduction_cents = min_i64(available, l11_biz_income_limit_cents);
    let l13_carryover_cents = non_negative_cents(available - l12_deduction_cents);
    Sec179DeductionOut {
        l12_deduction_cents,
        l13_carryover_cents,
    }
}

/// Computes Form 4562 Part I Section 179 lines 1, 3, 4, 5, 9, 11, 12, and 13
/// (`irs.dft.f4562.2026, Part I lines 1-13; irs.rp-25-32.2025 § 4.24; congress.usc26.2026 § 179`).
pub fn compute_f4562_sec179_part1(
    l2_total_cost_cents: i64,
    l8_total_elected_cents: i64,
    l10_prior_carryover_cents: i64,
    active_biz_income_cents: i64,
    is_mfs: bool,
    mfs_allocation_rate: ExactRate,
    params: Sec179ParamsKernel,
) -> Sec179Part1Out {
    let active =
        l2_total_cost_cents != 0 || l8_total_elected_cents != 0 || l10_prior_carryover_cents != 0;
    let l1_max_cents = if active { params.max_amount_cents } else { 0 };
    let l3_threshold_cents = if l1_max_cents != 0 {
        params.phaseout_threshold_cents
    } else {
        0
    };
    let l4_reduction_cents =
        compute_f4562_sec179_reduction(l2_total_cost_cents, l3_threshold_cents);
    let l5_dollar_limit_cents = compute_f4562_sec179_dollar_limit(
        l1_max_cents,
        l4_reduction_cents,
        is_mfs,
        mfs_allocation_rate,
    );
    let l9_tentative_cents =
        compute_f4562_sec179_tentative(l5_dollar_limit_cents, l8_total_elected_cents);
    let l11_biz_income_limit_cents =
        compute_f4562_sec179_biz_income_limit(active_biz_income_cents, l5_dollar_limit_cents);
    let ded = compute_f4562_sec179_deduction(
        l9_tentative_cents,
        l10_prior_carryover_cents,
        l11_biz_income_limit_cents,
    );
    Sec179Part1Out {
        l1_max_cents,
        l3_threshold_cents,
        l4_reduction_cents,
        l5_dollar_limit_cents,
        l9_tentative_cents,
        l11_biz_income_limit_cents,
        l12_deduction_cents: ded.l12_deduction_cents,
        l13_carryover_cents: ded.l13_carryover_cents,
    }
}

/// Computes Form 4562 Part II Line 14a § 168(k) special (bonus) depreciation allowance
/// (`congress.pl119-21.2025 § 70301; congress.usc26.2026 § 168(k); irs.dft.f4562.2026, Line 14a`).
pub fn compute_f4562_bonus_depreciation(
    eligible_basis_cents: i64,
    bonus_rate: ExactRate,
    opted_out: bool,
    user_override_cents: i64,
) -> i64 {
    if opted_out {
        0
    } else {
        mul_rate_dollars_cents(eligible_basis_cents, bonus_rate) + user_override_cents
    }
}

/// Inputs for a single Form 4562 Part V listed property item (excluding passenger autos gated by
/// IRC § 280F luxury caps) (`irs.dft.f4562.2026, Part V lines 25-29; congress.usc26.2026 § 280F`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedPropertyInputKernel {
    pub cost_cents: i64,
    pub business_use_rate: ExactRate,
    pub min_business_use_rate: ExactRate,
    pub is_heavy_suv: bool,
    pub suv_cap_cents: i64,
    pub elected_sec179_cents: i64,
    pub claim_bonus: bool,
    pub recovery_year: i64,
    pub bonus_rate: ExactRate,
    pub sl_rate: ExactRate,
    pub macrs_rate: ExactRate,
    pub manual_depreciation_cents: i64,
}

/// Output of a single Form 4562 Part V listed property calculation in cents
/// (`irs.dft.f4562.2026, Part V lines 25-29`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedPropertyOut {
    pub is_gt_50: bool,
    pub col_e_basis_cents: i64,
    pub bonus_l25_cents: i64,
    pub macrs_col_h_cents: i64,
    pub sec179_col_i_cents: i64,
}

/// Evaluates depreciation, bonus, and Section 179 allowance for one non-auto listed property item
/// (`irs.dft.f4562.2026, Part V lines 25-29; congress.usc26.2026 §§ 168(k), 179, 280F`).
pub fn compute_f4562_listed_property(input: ListedPropertyInputKernel) -> ListedPropertyOut {
    if input.cost_cents == 0 {
        return ListedPropertyOut {
            is_gt_50: true,
            col_e_basis_cents: 0,
            bonus_l25_cents: 0,
            macrs_col_h_cents: 0,
            sec179_col_i_cents: 0,
        };
    }
    let is_gt_50 = cmp_rates(input.business_use_rate, input.min_business_use_rate) > 0;
    let business_basis = mul_rate_dollars_cents(input.cost_cents, input.business_use_rate);

    if !is_gt_50 {
        let ded = mul_rate_dollars_cents(business_basis, input.sl_rate);
        return ListedPropertyOut {
            is_gt_50: false,
            col_e_basis_cents: business_basis,
            bonus_l25_cents: 0,
            macrs_col_h_cents: ded,
            sec179_col_i_cents: 0,
        };
    }

    let raw_elected_179 = min_i64(input.elected_sec179_cents, business_basis);
    let sec179_allowed = if input.is_heavy_suv {
        min_i64(raw_elected_179, input.suv_cap_cents)
    } else {
        raw_elected_179
    };

    let rem_after_179 = non_negative_cents(business_basis - sec179_allowed);
    let bonus_l25 = if input.claim_bonus && input.recovery_year == 1 {
        mul_rate_dollars_cents(rem_after_179, input.bonus_rate)
    } else {
        0
    };

    let rem_for_macrs = non_negative_cents(rem_after_179 - bonus_l25);
    let macrs_col_h = if input.manual_depreciation_cents != 0 {
        input.manual_depreciation_cents
    } else {
        mul_rate_dollars_cents(rem_for_macrs, input.macrs_rate)
    };

    ListedPropertyOut {
        is_gt_50: true,
        col_e_basis_cents: rem_for_macrs,
        bonus_l25_cents: bonus_l25,
        macrs_col_h_cents: macrs_col_h,
        sec179_col_i_cents: sec179_allowed,
    }
}

// ============================================================================
// 2. Form 4797 — Sales of Business Property
//    (IRC §§ 1231, 1245, 1250; irs.dft.f4797.2026; irs.i4797.2025;
//     irs.i1040sd.2025)
// ============================================================================

/// Property classification for Form 4797 Parts I–III sales
/// (`irs.dft.f4797.2026; congress.usc26.2026 §§ 1231, 1245, 1250`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum F4797PropertyKind {
    Sec1245,
    Sec1250,
    Nondepreciable1231,
    Ordinary,
}

/// Normalized input for a single Form 4797 property disposition in cents
/// (`irs.dft.f4797.2026, Parts I-III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F4797SaleInputKernel {
    pub gross_sales_price_cents: i64,
    pub cost_basis_cents: i64,
    pub improvements_cents: i64,
    pub expense_of_sale_cents: i64,
    pub depreciation_allowed_cents: i64,
    pub held_over_1_year: bool,
    pub property_kind: F4797PropertyKind,
    pub is_de_minimis_safe_harbor: bool,
    pub is_1099s_or_1099b: bool,
    pub is_partial_macrs_disposition: bool,
    pub additional_depr_post1975_cents: i64,
    pub sec1250_applicable_pct: ExactRate,
    pub is_residential_rental: bool,
    pub additional_depr_1970_1975_cents: i64,
    pub sec1250_pre1976_applicable_pct: ExactRate,
}

/// Aggregated Form 4797 sales totals across all dispositions in cents
/// (`irs.dft.f4797.2026, Lines 1a-1c, 2, 11, 27a-28g, 32-33; irs.i1040sd.2025, pp. 12-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F4797SaleSummaryKernel {
    pub l1a_from_sales_cents: i64,
    pub l1b_from_sales_cents: i64,
    pub l1c_from_sales_cents: i64,
    pub part1_l2_cents: i64,
    pub part2_l11_cents: i64,
    pub part3_l27a_cents: i64,
    pub part3_l27b_cents: i64,
    pub part3_l28a_cents: i64,
    pub part3_l28b_cents: i64,
    pub part3_l28c_cents: i64,
    pub part3_l28d_cents: i64,
    pub part3_l28e_cents: i64,
    pub part3_l28f_cents: i64,
    pub part3_l28g_cents: i64,
    pub part3_l32_cents: i64,
    pub part3_l33_cents: i64,
    pub unrecap_ws_l1_cents: i64,
    pub unrecap_ws_l2_cents: i64,
    pub unrecap_ws_l3_cents: i64,
}

/// Computes aggregated Form 4797 Parts I–III lines and Unrecaptured § 1250 Gain Worksheet Lines 1–3
/// across a slice of dispositions (`irs.dft.f4797.2026; congress.usc26.2026 §§ 1231, 1245, 1250`).
pub fn compute_f4797_sales_summary(sales: &[F4797SaleInputKernel]) -> F4797SaleSummaryKernel {
    let mut out = F4797SaleSummaryKernel {
        l1a_from_sales_cents: 0,
        l1b_from_sales_cents: 0,
        l1c_from_sales_cents: 0,
        part1_l2_cents: 0,
        part2_l11_cents: 0,
        part3_l27a_cents: 0,
        part3_l27b_cents: 0,
        part3_l28a_cents: 0,
        part3_l28b_cents: 0,
        part3_l28c_cents: 0,
        part3_l28d_cents: 0,
        part3_l28e_cents: 0,
        part3_l28f_cents: 0,
        part3_l28g_cents: 0,
        part3_l32_cents: 0,
        part3_l33_cents: 0,
        unrecap_ws_l1_cents: 0,
        unrecap_ws_l2_cents: 0,
        unrecap_ws_l3_cents: 0,
    };

    let mut i: usize = 0;
    while i < sales.len() {
        let s = sales[i];
        let gross = round_dollars_cents(s.gross_sales_price_cents);
        let cost = round_dollars_cents(s.cost_basis_cents);
        let impr = round_dollars_cents(s.improvements_cents);
        let exp = round_dollars_cents(s.expense_of_sale_cents);
        let depr = round_dollars_cents(s.depreciation_allowed_cents);

        let total_cost = cost + impr + exp;
        let adj_basis = total_cost - depr;
        let gain = gross - adj_basis;

        if s.is_1099s_or_1099b {
            out.l1a_from_sales_cents += gross;
        }
        if s.is_partial_macrs_disposition {
            if gain > 0 {
                out.l1b_from_sales_cents += gain;
            } else if gain < 0 {
                out.l1c_from_sales_cents += -gain;
            }
        }

        let is_ordinary = matches!(s.property_kind, F4797PropertyKind::Ordinary);
        let is_sec1245 = matches!(s.property_kind, F4797PropertyKind::Sec1245);
        let is_sec1250 = matches!(s.property_kind, F4797PropertyKind::Sec1250);

        if !s.held_over_1_year || is_ordinary || s.is_de_minimis_safe_harbor {
            out.part2_l11_cents += gain;
        } else if gain > 0 && (is_sec1245 || is_sec1250) {
            out.part3_l32_cents += gain;
            if is_sec1245 {
                let l27a = non_negative_cents(depr);
                let l27b = min_i64(gain, l27a);
                out.part3_l27a_cents += l27a;
                out.part3_l27b_cents += l27b;
                out.part3_l33_cents += l27b;
            } else {
                let l28a = non_negative_cents(s.additional_depr_post1975_cents);
                let l28b = mul_rate_dollars_cents(min_i64(gain, l28a), s.sec1250_applicable_pct);
                let l28c = non_negative_cents(gain - l28a);
                let l28d = if s.is_residential_rental || gain <= l28a {
                    0
                } else {
                    non_negative_cents(s.additional_depr_1970_1975_cents)
                };
                let l28e = if s.is_residential_rental || gain <= l28a {
                    0
                } else {
                    mul_rate_dollars_cents(min_i64(l28c, l28d), s.sec1250_pre1976_applicable_pct)
                };
                let l28f: i64 = 0;
                let l28g = l28b + l28e + l28f;

                out.part3_l28a_cents += l28a;
                out.part3_l28b_cents += l28b;
                out.part3_l28c_cents += l28c;
                out.part3_l28d_cents += l28d;
                out.part3_l28e_cents += l28e;
                out.part3_l28f_cents += l28f;
                out.part3_l28g_cents += l28g;
                out.part3_l33_cents += l28g;

                if gain - l28g > 0 {
                    let ws1 = min_i64(non_negative_cents(depr), gain);
                    let ws2 = l28g;
                    out.unrecap_ws_l1_cents += ws1;
                    out.unrecap_ws_l2_cents += ws2;
                    out.unrecap_ws_l3_cents += non_negative_cents(ws1 - ws2);
                }
            }
        } else {
            out.part1_l2_cents += gain;
        }
        i += 1;
    }

    out
}

/// Form 4797 Part III Line 34 remaining § 1231 gain: `max(0, l32 - l33)`
/// (`irs.dft.f4797.2026, Line 34`).
pub fn compute_f4797_part3_remaining_1231(
    l32_total_gains_cents: i64,
    l33_recapture_cents: i64,
) -> i64 {
    non_negative_cents(l32_total_gains_cents - l33_recapture_cents)
}

/// Output of Form 4797 Part I § 1231(c) 5-year lookback recapture netting in cents
/// (`irs.dft.f4797.2026, Lines 9-10, 12-13; congress.usc26.2026 § 1231(c)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F4797Sec1231LookbackOut {
    pub l9_prior_5yr_applied_cents: i64,
    pub l10_net_1231_after_lookback_cents: i64,
    pub schd_l11_gain_cents: i64,
    pub l12_net_1231_loss_cents: i64,
    pub l13_recaptured_1231_ordinary_cents: i64,
}

/// Applies the IRC § 1231(c) 5-year lookback recapture rule to net § 1231 gain or (loss) (Line 8).
/// Conserves `schd_l11_gain + l13_recaptured_1231_ordinary == l8` whenever `l8 > 0`
/// (`irs.dft.f4797.2026, Lines 8-10, 12-13; congress.usc26.2026 § 1231(c)`).
pub fn compute_f4797_sec1231_lookback(
    l8_net_1231_cents: i64,
    prior_5yr_nonrecaptured_cents: i64,
) -> F4797Sec1231LookbackOut {
    let l9 = if l8_net_1231_cents > 0 {
        non_negative_cents(prior_5yr_nonrecaptured_cents)
    } else {
        0
    };
    let l10 = if l8_net_1231_cents > 0 && l9 > 0 {
        non_negative_cents(l8_net_1231_cents - l9)
    } else {
        0
    };
    let schd_l11 = if l8_net_1231_cents <= 0 {
        0
    } else if l9 == 0 {
        l8_net_1231_cents
    } else {
        l10
    };
    let l12 = if l8_net_1231_cents < 0 {
        l8_net_1231_cents
    } else {
        0
    };
    let l13 = if l8_net_1231_cents > 0 && l9 > 0 {
        min_i64(l8_net_1231_cents, l9)
    } else {
        0
    };
    F4797Sec1231LookbackOut {
        l9_prior_5yr_applied_cents: l9,
        l10_net_1231_after_lookback_cents: l10,
        schd_l11_gain_cents: schd_l11,
        l12_net_1231_loss_cents: l12,
        l13_recaptured_1231_ordinary_cents: l13,
    }
}

/// Form 4797 Part II Line 20b net ordinary gain or (loss): `l19 - l20a`
/// (`irs.dft.f4797.2026, Line 20b`).
pub fn compute_f4797_ordinary_net(l19_combined_cents: i64, l20a_casualty_loss_cents: i64) -> i64 {
    l19_combined_cents - l20a_casualty_loss_cents
}

/// Output of Unrecaptured § 1250 Gain Worksheet Lines 7–9 in cents
/// (`irs.i1040sd.2025, pp. 12-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unrecap1250WorksheetOut {
    pub l7_cents: i64,
    pub l8_cents: i64,
    pub l9_cents: i64,
}

/// Evaluates Unrecaptured § 1250 Gain Worksheet Lines 7–9 from WS Line 6 and Form 4797 Lines 8–9
/// (`irs.i1040sd.2025, pp. 12-13`).
pub fn compute_f4797_unrecap_1250_ws(
    ws_l6_cents: i64,
    f4797_l8_cents: i64,
    f4797_l9_cents: i64,
) -> Unrecap1250WorksheetOut {
    if f4797_l8_cents <= 0 {
        return Unrecap1250WorksheetOut {
            l7_cents: 0,
            l8_cents: 0,
            l9_cents: 0,
        };
    }
    let l7 = min_i64(ws_l6_cents, f4797_l8_cents);
    let l8 = f4797_l9_cents;
    let l9 = non_negative_cents(l7 - l8);
    Unrecap1250WorksheetOut {
        l7_cents: l7,
        l8_cents: l8,
        l9_cents: l9,
    }
}

// ============================================================================
// 3. Form 8829 — Expenses for Business Use of Your Home
//    (IRC § 280A; irs.f8829.2026; irs.dft.i8829.2026; irs.rp-13-13.2013;
//     P.L. 119-21 §§ 70108, 70120)
// ============================================================================

/// Output of Form 8829 Part I business-use percentage (Lines 3–7)
/// (`irs.f8829.2026, Part I lines 1-7; congress.usc26.2026 § 280A(c)(4)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8829BusinessUseOut {
    pub l3_area_pct: ExactRate,
    pub l4_daycare_hours: ExactRate,
    pub l5_avail_hours: ExactRate,
    pub l6_time_pct: ExactRate,
    pub l7_business_pct: ExactRate,
}

/// Computes Form 8829 Part I business-use percentage (`business_sqft / total_sqft`), optionally
/// multiplied by the non-exclusive daycare time-use fraction (`l4 / l5`)
/// (`irs.f8829.2026, Part I lines 1-7; congress.usc26.2026 § 280A(c)(4)`).
pub fn compute_f8829_business_use_pct(
    l1_business_area: ExactRate,
    l2_total_area: ExactRate,
    is_daycare_nonexclusive: bool,
    daycare_days: i64,
    daycare_hours_per_day: i64,
    daycare_days_available: i64,
    hours_per_day: i64,
) -> F8829BusinessUseOut {
    if l2_total_area.num <= 0 || l2_total_area.den <= 0 {
        return F8829BusinessUseOut {
            l3_area_pct: ExactRate::ZERO,
            l4_daycare_hours: ExactRate::ZERO,
            l5_avail_hours: ExactRate::ZERO,
            l6_time_pct: ExactRate::ZERO,
            l7_business_pct: ExactRate::ZERO,
        };
    }
    let l3 = normalize_rate(
        l1_business_area.num * l2_total_area.den,
        l1_business_area.den * l2_total_area.num,
    );
    if is_daycare_nonexclusive {
        let days = max_i64(daycare_days, 0);
        let hours = max_i64(daycare_hours_per_day, 0);
        let avail_days = max_i64(daycare_days_available, 1);
        let hpd = max_i64(hours_per_day, 1);
        let hrs = days * hours;
        let denom = hpd * avail_days;
        let l4 = ExactRate {
            num: hrs as i128,
            den: 1,
        };
        let l5 = ExactRate {
            num: denom as i128,
            den: 1,
        };
        let l6 = normalize_rate(hrs as i128, denom as i128);
        let l7 = mul_rates(l3, l6);
        F8829BusinessUseOut {
            l3_area_pct: l3,
            l4_daycare_hours: l4,
            l5_avail_hours: l5,
            l6_time_pct: l6,
            l7_business_pct: l7,
        }
    } else {
        F8829BusinessUseOut {
            l3_area_pct: l3,
            l4_daycare_hours: ExactRate::ZERO,
            l5_avail_hours: ExactRate::ZERO,
            l6_time_pct: ExactRate::ZERO,
            l7_business_pct: l3,
        }
    }
}

/// Computes the simplified home-office safe harbor deduction (`$5/sqft`, capped at `300 sqft`
/// and at non-negative gross income limit)
/// (`irs.rp-13-13.2013 §§ 4.01-4.04; congress.usc26.2026 § 280A(c)(5)`).
pub fn compute_f8829_simplified_deduction(
    business_sqft: i64,
    gross_income_limit_cents: i64,
    rate_per_sqft_cents: i64,
    max_sqft: i64,
) -> i64 {
    let capped_sqft = min_i64(max_i64(business_sqft, 0), max_i64(max_sqft, 0));
    let tentative = capped_sqft * max_i64(rate_per_sqft_cents, 0);
    min_i64(tentative, non_negative_cents(gross_income_limit_cents))
}

/// Inputs for Form 8829 Part II expense tier ordering and Part IV carryovers in cents
/// (`irs.f8829.2026, Parts II & IV lines 8-36, 43-44; congress.usc26.2026 § 280A(c)(5)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8829TierExpensesInputKernel {
    pub l7_business_pct: ExactRate,
    pub l8_tentative_profit_cents: i64,
    pub l9_a_cents: i64,
    pub l9_b_cents: i64,
    pub l10_b_cents: i64,
    pub l11_a_cents: i64,
    pub l11_b_cents: i64,
    pub l16_b_cents: i64,
    pub l17_a_cents: i64,
    pub l17_b_cents: i64,
    pub l18_a_cents: i64,
    pub l18_b_cents: i64,
    pub l19_a_cents: i64,
    pub l19_b_cents: i64,
    pub l20_a_cents: i64,
    pub l20_b_cents: i64,
    pub l21_a_cents: i64,
    pub l21_b_cents: i64,
    pub l22_a_cents: i64,
    pub l22_b_cents: i64,
    pub l25_prior_op_carryover_cents: i64,
    pub l29_excess_casualty_cents: i64,
    pub l30_depreciation_cents: i64,
    pub l31_prior_depr_carryover_cents: i64,
    pub l35_override_cents: i64,
}

/// Output of Form 8829 Parts II & IV expense tier ordering in cents
/// (`irs.f8829.2026, Lines 12-36, 43-44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8829TierExpensesOut {
    pub l12_a_cents: i64,
    pub l12_b_cents: i64,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l15_cents: i64,
    pub l23_a_cents: i64,
    pub l23_b_cents: i64,
    pub l24_cents: i64,
    pub l26_cents: i64,
    pub l27_cents: i64,
    pub l28_cents: i64,
    pub l32_cents: i64,
    pub l33_cents: i64,
    pub l34_cents: i64,
    pub l35_cents: i64,
    pub l36_cents: i64,
    pub l43_cents: i64,
    pub l44_cents: i64,
}

/// Computes Form 8829 Parts II & IV three-tier expense ordering (Tier 1 casualty/mortgage/RE tax,
/// Tier 2 operating expenses, Tier 3 excess casualty/depreciation) with income cap and carryover
/// conservation (`l27 + l43 == l26`, `l33 + l44 == l32`)
/// (`irs.f8829.2026, Lines 12-36, 43-44; congress.usc26.2026 § 280A(c)(5)`).
pub fn compute_f8829_expense_tiers(inp: F8829TierExpensesInputKernel) -> F8829TierExpensesOut {
    let l12_a_cents = inp.l9_a_cents + inp.l11_a_cents;
    let l12_b_cents = inp.l9_b_cents + inp.l10_b_cents + inp.l11_b_cents;
    let l13_cents = mul_rate_dollars_cents(l12_b_cents, inp.l7_business_pct);
    let l14_cents = l12_a_cents + l13_cents;
    let l15_cents = non_negative_cents(inp.l8_tentative_profit_cents - l14_cents);

    let l23_a_cents = inp.l17_a_cents
        + inp.l18_a_cents
        + inp.l19_a_cents
        + inp.l20_a_cents
        + inp.l21_a_cents
        + inp.l22_a_cents;
    let l23_b_cents = inp.l16_b_cents
        + inp.l17_b_cents
        + inp.l18_b_cents
        + inp.l19_b_cents
        + inp.l20_b_cents
        + inp.l21_b_cents
        + inp.l22_b_cents;
    let l24_cents = mul_rate_dollars_cents(l23_b_cents, inp.l7_business_pct);
    let l26_cents = l23_a_cents + l24_cents + inp.l25_prior_op_carryover_cents;
    let l27_cents = min_i64(l15_cents, l26_cents);
    let l28_cents = non_negative_cents(l15_cents - l27_cents);

    let l32_cents = inp.l29_excess_casualty_cents
        + inp.l30_depreciation_cents
        + inp.l31_prior_depr_carryover_cents;
    let l33_cents = min_i64(l28_cents, l32_cents);
    let l34_cents = l14_cents + l27_cents + l33_cents;
    let l35_cents = inp.l35_override_cents;
    let l36_cents = non_negative_cents(l34_cents - l35_cents);

    let l43_cents = non_negative_cents(l26_cents - l27_cents);
    let l44_cents = non_negative_cents(l32_cents - l33_cents);

    F8829TierExpensesOut {
        l12_a_cents,
        l12_b_cents,
        l13_cents,
        l14_cents,
        l15_cents,
        l23_a_cents,
        l23_b_cents,
        l24_cents,
        l26_cents,
        l27_cents,
        l28_cents,
        l32_cents,
        l33_cents,
        l34_cents,
        l35_cents,
        l36_cents,
        l43_cents,
        l44_cents,
    }
}

/// Output of Form 8829 Part III home depreciation lines (Lines 37, 39, 40, 42) in cents
/// (`irs.f8829.2026, Part III lines 37-42; irs.p946.2025, Table A-7a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8829DepreciationOut {
    pub l37_basis_or_fmv_cents: i64,
    pub l39_building_basis_cents: i64,
    pub l40_business_basis_cents: i64,
    pub l42_depreciation_cents: i64,
}

/// Computes Form 8829 Part III basis of building (less land), business share, and depreciation
/// (`irs.f8829.2026, Part III lines 37-42; irs.p946.2025, Table A-7a`).
pub fn compute_f8829_part3_depreciation(
    adj_basis_cents: i64,
    has_fmv: bool,
    fmv_cents: i64,
    land_value_cents: i64,
    l7_business_pct: ExactRate,
    l41_depr_rate: ExactRate,
) -> F8829DepreciationOut {
    let adj = non_negative_cents(adj_basis_cents);
    let l37 = if has_fmv {
        min_i64(adj, non_negative_cents(fmv_cents))
    } else {
        adj
    };
    let l39 = non_negative_cents(l37 - non_negative_cents(land_value_cents));
    let l40 = mul_rate_dollars_cents(l39, l7_business_pct);
    let l42 = mul_rate_dollars_cents(l40, l41_depr_rate);
    F8829DepreciationOut {
        l37_basis_or_fmv_cents: l37,
        l39_building_basis_cents: l39,
        l40_business_basis_cents: l40,
        l42_depreciation_cents: l42,
    }
}

/// Computes Form 8829 Step 1 allowable mortgage insurance premiums after AGI phaseout
/// (10% per `step_cents` over `threshold_cents`, capped at 100%)
/// (`congress.pl119-21.2025 § 70108; irs.dft.i8829.2026, p. 3`).
pub fn compute_f8829_step1_mip_allowable(
    raw_mip_cents: i64,
    step1_agi_cents: i64,
    threshold_cents: i64,
    step_cents: i64,
) -> i64 {
    if raw_mip_cents <= 0 {
        return 0;
    }
    let excess = non_negative_cents(non_negative_cents(step1_agi_cents) - threshold_cents);
    if excess == 0 || step_cents <= 0 {
        return round_dollars_cents(raw_mip_cents);
    }
    let steps = (excess + step_cents - 1) / step_cents;
    let pct_num = min_i64(steps, 10);
    let disallowed = mul_rate_dollars_cents(raw_mip_cents, normalize_rate(pct_num as i128, 10));
    non_negative_cents(round_dollars_cents(raw_mip_cents) - disallowed)
}

/// Output of one iteration of the Form 8829 Line 11 SALT Worksheet split in cents
/// (`congress.pl119-21.2025 § 70120; irs.dft.i8829.2026, Line 11 Worksheet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8829SaltSplitOut {
    pub ws_l9_headroom_cents: i64,
    pub l11_a_tier1_cents: i64,
    pub l17_a_tier2_cents: i64,
}

/// Splits business-use real estate taxes (`ws_l6`) between Tier 1 Line 11(a) and Tier 2 Line 17(a)
/// given the current SALT cap (`cur_ws_l8`) and personal SALT (`ws_l7a`).
/// Conserves `l11_a_tier1_cents + l17_a_tier2_cents == ws_l6_cents` when `ws_l6_cents >= 0`
/// (`congress.pl119-21.2025 § 70120; irs.dft.i8829.2026, Line 11 Worksheet`).
pub fn compute_f8829_salt_ws_split(
    cur_ws_l8_cents: i64,
    ws_l6_cents: i64,
    ws_l7a_cents: i64,
) -> F8829SaltSplitOut {
    let ws_l9 = non_negative_cents(cur_ws_l8_cents - ws_l7a_cents);
    let l11_a = min_i64(ws_l6_cents, ws_l9);
    let l17_a = non_negative_cents(ws_l6_cents - l11_a);
    F8829SaltSplitOut {
        ws_l9_headroom_cents: ws_l9,
        l11_a_tier1_cents: l11_a,
        l17_a_tier2_cents: l17_a,
    }
}

// ============================================================================
// 4. Form 461 — Limitation on Business Losses
//    (IRC § 461(l); Rev. Proc. 2025-32 § 4.31; P.L. 119-21 § 70601;
//     irs.dft.f461.2026; irs.dft.i461.2026)
// ============================================================================

/// Form 461 Part II Line 10 non-trade-or-business income or gain:
/// `max(0, max(0, l3) - min(max(0, l3), max(0, biz_cap_gain))) + max(0, nonbiz_income)`
/// (`irs.dft.f461.2026, Line 10; irs.dft.i461.2026, pp. 2-3`).
pub fn compute_f461_nonbusiness_income(
    l3_cap_cents: i64,
    business_capital_gain_cents: i64,
    nonbusiness_income_cents: i64,
) -> i64 {
    let cap_gain = non_negative_cents(l3_cap_cents);
    let biz_cap = min_i64(cap_gain, non_negative_cents(business_capital_gain_cents));
    non_negative_cents(cap_gain - biz_cap) + non_negative_cents(nonbusiness_income_cents)
}

/// Form 461 Part II Line 11 non-trade-or-business losses (positive):
/// `max(0, -l3) + max(0, nonbiz_losses)` (`irs.dft.f461.2026, Line 11`).
pub fn compute_f461_nonbusiness_losses(l3_cap_cents: i64, nonbusiness_losses_cents: i64) -> i64 {
    non_negative_cents(-l3_cap_cents) + non_negative_cents(nonbusiness_losses_cents)
}

/// Form 461 Part III Line 15 excess business loss threshold (`$512,000` MFJ / `$256,000` other)
/// (`irs.rp-25-32.2025 § 4.31; congress.pl119-21.2025 § 70601; congress.usc26.2026 § 461(l)(3)`).
pub fn compute_f461_threshold(
    is_mfj: bool,
    threshold_mfj_cents: i64,
    threshold_other_cents: i64,
) -> i64 {
    if is_mfj {
        threshold_mfj_cents
    } else {
        threshold_other_cents
    }
}

/// Form 461 disallowed excess business loss adjustment (-> Schedule 1 Line 8p & NOL carryover):
/// `max(0, -l16)` (`congress.usc26.2026 § 461(l)(2); irs.dft.f461.2026, Line 16`).
pub fn compute_f461_excess_business_loss(l16_cents: i64) -> i64 {
    if l16_cents < 0 { -l16_cents } else { 0 }
}

/// Output of full Form 461 Parts I–III computation in cents, including NOL carryforward conservation
/// (`allowed_business_loss_cents + excess_business_loss_nol_cents == -l14_cents` when `l14 < 0`)
/// (`irs.dft.f461.2026, Lines 9-16; congress.usc26.2026 § 461(l)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F461Out {
    pub l9_cents: i64,
    pub l10_cents: i64,
    pub l11_cents: i64,
    pub l12_cents: i64,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l15_threshold_cents: i64,
    pub l16_limitation_cents: i64,
    pub allowed_business_loss_cents: i64,
    pub excess_business_loss_nol_cents: i64,
}

/// Computes Form 461 Parts I–III excess business loss limitation and NOL carryforward conservation
/// (`irs.dft.f461.2026, Lines 1-16; congress.usc26.2026 § 461(l)(1)-(3)`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f461_limitation(
    part1_lines_cents: &[i64],
    l3_cap_cents: i64,
    business_capital_gain_cents: i64,
    nonbusiness_income_cents: i64,
    nonbusiness_losses_cents: i64,
    is_mfj: bool,
    threshold_mfj_cents: i64,
    threshold_other_cents: i64,
) -> F461Out {
    let mut l9_cents: i64 = 0;
    let mut i: usize = 0;
    while i < part1_lines_cents.len() {
        l9_cents += part1_lines_cents[i];
        i += 1;
    }
    let l10_cents = compute_f461_nonbusiness_income(
        l3_cap_cents,
        business_capital_gain_cents,
        nonbusiness_income_cents,
    );
    let l11_cents = compute_f461_nonbusiness_losses(l3_cap_cents, nonbusiness_losses_cents);
    let l12_cents = l10_cents - l11_cents;
    let l13_cents = -l12_cents;
    let l14_cents = l9_cents + l13_cents;
    let l15_threshold_cents =
        compute_f461_threshold(is_mfj, threshold_mfj_cents, threshold_other_cents);
    let l16_limitation_cents = l14_cents + l15_threshold_cents;
    let excess_business_loss_nol_cents = compute_f461_excess_business_loss(l16_limitation_cents);
    let allowed_business_loss_cents = if l14_cents < 0 {
        min_i64(-l14_cents, l15_threshold_cents)
    } else {
        0
    };
    F461Out {
        l9_cents,
        l10_cents,
        l11_cents,
        l12_cents,
        l13_cents,
        l14_cents,
        l15_threshold_cents,
        l16_limitation_cents,
        allowed_business_loss_cents,
        excess_business_loss_nol_cents,
    }
}

/// Returns `true` when Form 461 filing is required: aggregate net business loss exceeds the
/// statutory threshold OR any single Part I line loss exceeds `single_line_trigger_cents`
/// (`irs.dft.i461.2026, p. 1; irs.dft.f461.2026`).
pub fn compute_f461_required(
    part1_lines_cents: &[i64],
    l14_cents: i64,
    l15_threshold_cents: i64,
    single_line_trigger_cents: i64,
) -> bool {
    let single_neg = -single_line_trigger_cents;
    let mut i: usize = 0;
    while i < part1_lines_cents.len() {
        if part1_lines_cents[i] < single_neg {
            return true;
        }
        i += 1;
    }
    l14_cents < -l15_threshold_cents
}

// ============================================================================
// 5. Form 8582 — Passive Activity Loss Limitations
//    (IRC § 469; irs.dft.f8582.2026; irs.p925.2025)
// ============================================================================

/// Output of Form 8582 Part I aggregation (Lines 1a–1d, 3, 4) in cents
/// (`irs.dft.f8582.2026, Part I lines 1a-4; congress.usc26.2026 § 469`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8582Part1Out {
    pub l1a_rental_income_cents: i64,
    pub l1b_rental_loss_cents: i64,
    pub l1c_prior_unallowed_cents: i64,
    pub l1d_rental_net_cents: i64,
    pub l3_total_net_cents: i64,
    pub l4_loss_for_allowance_cents: i64,
}

/// Aggregates rental real estate passive activity income, current-year loss, prior unallowed loss,
/// and other passive net income/loss (`irs.dft.f8582.2026, Part I lines 1a-4`).
pub fn compute_f8582_part1(
    property_net_cents: &[i64],
    prior_unallowed_cents: &[i64],
    other_passive_net_cents: i64,
) -> F8582Part1Out {
    let mut l1a: i64 = 0;
    let mut l1b: i64 = 0;
    let mut i: usize = 0;
    while i < property_net_cents.len() {
        let net = property_net_cents[i];
        l1a += non_negative_cents(net);
        l1b += non_negative_cents(-net);
        i += 1;
    }
    let mut l1c: i64 = 0;
    let mut j: usize = 0;
    while j < prior_unallowed_cents.len() {
        l1c += prior_unallowed_cents[j];
        j += 1;
    }
    let l1d = l1a - l1b - l1c;
    let l3 = l1d + other_passive_net_cents;
    let l4 = if l3 < 0 { -l3 } else { 0 };
    F8582Part1Out {
        l1a_rental_income_cents: l1a,
        l1b_rental_loss_cents: l1b,
        l1c_prior_unallowed_cents: l1c,
        l1d_rental_net_cents: l1d,
        l3_total_net_cents: l3,
        l4_loss_for_allowance_cents: l4,
    }
}

/// Parameters for Form 8582 Part II § 469(i) rental real estate special allowance
/// (`congress.usc26.2026 § 469(i); irs.dft.f8582.2026, Part II lines 5-9; irs.p925.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8582AllowanceParamsKernel {
    pub phaseout_ceiling_cents: i64,
    pub phaseout_ceiling_mfs_apart_cents: i64,
    pub special_allowance_max_cents: i64,
    pub special_allowance_mfs_apart_cents: i64,
    pub special_allowance_mfs_together_cents: i64,
    pub phaseout_rate: ExactRate,
}

/// Output of Form 8582 Part II special allowance and Line 11 total allowed loss in cents
/// (`irs.dft.f8582.2026, Lines 5-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8582AllowanceOut {
    pub l5_base_limit_cents: i64,
    pub l7_excess_cents: i64,
    pub l8_phased_allowance_cents: i64,
    pub l9_special_allowance_cents: i64,
    pub l11_total_allowed_loss_cents: i64,
}

/// Form 8582 Line 5 MAGI phaseout ceiling (`$150k`, `$75k` MFS lived apart, `$0` MFS together)
/// (`congress.usc26.2026 § 469(i)(3),(5); irs.dft.f8582.2026, Line 5`).
pub fn compute_f8582_base_limit(
    is_mfs: bool,
    mfs_lived_apart: bool,
    p: F8582AllowanceParamsKernel,
) -> i64 {
    if is_mfs {
        if mfs_lived_apart {
            p.phaseout_ceiling_mfs_apart_cents
        } else {
            0
        }
    } else {
        p.phaseout_ceiling_cents
    }
}

/// Form 8582 maximum statutory § 469(i) allowance (`$25k`, `$12.5k` MFS apart, `$0` MFS together)
/// (`congress.usc26.2026 § 469(i)(2),(5); irs.dft.f8582.2026, Line 8`).
pub fn compute_f8582_max_allowance(
    is_mfs: bool,
    mfs_lived_apart: bool,
    p: F8582AllowanceParamsKernel,
) -> i64 {
    if is_mfs {
        if mfs_lived_apart {
            p.special_allowance_mfs_apart_cents
        } else {
            p.special_allowance_mfs_together_cents
        }
    } else {
        p.special_allowance_max_cents
    }
}

/// Form 8582 Line 8 phased allowance: `min(round_dollars(mul_rate(l7, rate)), max_allowance)`
/// (`congress.usc26.2026 § 469(i)(3); irs.dft.f8582.2026, Line 8`).
pub fn compute_f8582_phased_allowance(
    l7_excess_cents: i64,
    max_allowance_cents: i64,
    phaseout_rate: ExactRate,
) -> i64 {
    let half = round_dollars_cents(mul_rate_cents(l7_excess_cents, phaseout_rate));
    min_i64(half, max_allowance_cents)
}

/// Computes Form 8582 Part II Lines 5, 7, 8, 9, and Line 11 total allowed passive loss
/// (`irs.dft.f8582.2026, Lines 5-11; congress.usc26.2026 § 469(i)`).
pub fn compute_f8582_special_allowance(
    l4_cents: i64,
    l5_cents: i64,
    l6_magi_cents: i64,
    l1a_cents: i64,
    is_mfs: bool,
    mfs_lived_apart: bool,
    p: F8582AllowanceParamsKernel,
) -> F8582AllowanceOut {
    let l7_excess_cents = non_negative_cents(l5_cents - l6_magi_cents);
    let max_allowance = compute_f8582_max_allowance(is_mfs, mfs_lived_apart, p);
    let l8_phased_allowance_cents =
        compute_f8582_phased_allowance(l7_excess_cents, max_allowance, p.phaseout_rate);
    let l9_special_allowance_cents = min_i64(l4_cents, l8_phased_allowance_cents);
    let l11_total_allowed_loss_cents = l9_special_allowance_cents + l1a_cents;
    F8582AllowanceOut {
        l5_base_limit_cents: l5_cents,
        l7_excess_cents,
        l8_phased_allowance_cents,
        l9_special_allowance_cents,
        l11_total_allowed_loss_cents,
    }
}

/// Allocates Form 8582 Part VII unallowed (suspended) passive loss pro-rata to property `target_idx`
/// across an arbitrary slice of properties without heap allocation
/// (`irs.dft.f8582.2026, Part VII; irs.p925.2025`).
pub fn compute_f8582_property_unallowed_loss(
    l3_cents: i64,
    l9_special_allowance_cents: i64,
    property_net_cents: &[i64],
    prior_unallowed_cents: &[i64],
    target_idx: usize,
) -> i64 {
    let n = property_net_cents.len();
    if target_idx >= n || l3_cents >= 0 {
        return 0;
    }
    let total_loss = -l3_cents;
    let unallowed_total = non_negative_cents(total_loss - l9_special_allowance_cents);
    if unallowed_total == 0 {
        return 0;
    }

    let mut total_overall_loss: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        let l21 = property_net_cents[i];
        let prior = if i < prior_unallowed_cents.len() {
            prior_unallowed_cents[i]
        } else {
            0
        };
        let cur_loss = non_negative_cents(-l21);
        let cur_inc = non_negative_cents(l21);
        let overall_loss = non_negative_cents(cur_loss + prior - cur_inc);
        total_overall_loss += overall_loss;
        i += 1;
    }

    if total_overall_loss == 0 {
        return 0;
    }

    let mut total_remaining_loss: i64 = 0;
    let mut target_rem: i64 = 0;
    let mut j: usize = 0;
    while j < n {
        let l21 = property_net_cents[j];
        let prior = if j < prior_unallowed_cents.len() {
            prior_unallowed_cents[j]
        } else {
            0
        };
        let cur_loss = non_negative_cents(-l21);
        let cur_inc = non_negative_cents(l21);
        let overall_loss = non_negative_cents(cur_loss + prior - cur_inc);
        if overall_loss != 0 {
            let allowance_j = round_dollars_cents(mul_rate_cents(
                l9_special_allowance_cents,
                normalize_rate(overall_loss as i128, total_overall_loss as i128),
            ));
            let rem_j = non_negative_cents(overall_loss - allowance_j);
            total_remaining_loss += rem_j;
            if j == target_idx {
                target_rem = rem_j;
            }
        }
        j += 1;
    }

    if total_remaining_loss == 0 {
        return 0;
    }

    round_dollars_cents(mul_rate_cents(
        unallowed_total,
        normalize_rate(target_rem as i128, total_remaining_loss as i128),
    ))
}

/// Computes Form 8582 Part VIII allowed passive loss for property `target_idx`:
/// `max(0, (-l21 + prior_unallowed) - unallowed)` when `l21 < 0`, else `0`
/// (`irs.dft.f8582.2026, Part VIII; irs.p925.2025`).
pub fn compute_f8582_property_allowed_loss(
    l3_cents: i64,
    l9_special_allowance_cents: i64,
    property_net_cents: &[i64],
    prior_unallowed_cents: &[i64],
    target_idx: usize,
) -> i64 {
    if target_idx >= property_net_cents.len() {
        return 0;
    }
    let l21 = property_net_cents[target_idx];
    if l21 >= 0 {
        return 0;
    }
    let prior = if target_idx < prior_unallowed_cents.len() {
        prior_unallowed_cents[target_idx]
    } else {
        0
    };
    let total_loss = -l21 + prior;
    let unallowed = compute_f8582_property_unallowed_loss(
        l3_cents,
        l9_special_allowance_cents,
        property_net_cents,
        prior_unallowed_cents,
        target_idx,
    );
    non_negative_cents(total_loss - unallowed)
}

// ============================================================================
// 6. Schedule K-1 (Forms 1065, 1120-S, and 1041) Aggregation
//    (IRC §§ 179, 199A, 469, 1402, 1411; irs.dft.i1065sk1.2026;
//     irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026)
// ============================================================================

/// Schedule K-1 issuing entity type (`irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum K1EntityKindKernel {
    Partnership1065,
    SCorp1120S,
    TrustEstate1041,
}

/// Normalized input record for one Schedule K-1 slot in cents
/// (`irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct K1SlotInputKernel {
    pub active: bool,
    pub entity: K1EntityKindKernel,
    pub is_passive: bool,
    pub owner_is_spouse: bool,
    pub ordinary_income_cents: i64,
    pub net_rental_real_estate_cents: i64,
    pub other_rental_income_cents: i64,
    pub guaranteed_payments_cents: i64,
    pub royalties_cents: i64,
    pub interest_cents: i64,
    pub tax_exempt_interest_cents: i64,
    pub ordinary_dividends_cents: i64,
    pub qualified_dividends_cents: i64,
    pub st_cap_gain_cents: i64,
    pub lt_cap_gain_cents: i64,
    pub se_earnings_cents: i64,
    pub sec_179_deduction_cents: i64,
    pub reit_dividends_cents: i64,
}

impl K1SlotInputKernel {
    /// Returns an inactive zeroed Schedule K-1 slot.
    pub const fn empty() -> Self {
        Self {
            active: false,
            entity: K1EntityKindKernel::Partnership1065,
            is_passive: false,
            owner_is_spouse: false,
            ordinary_income_cents: 0,
            net_rental_real_estate_cents: 0,
            other_rental_income_cents: 0,
            guaranteed_payments_cents: 0,
            royalties_cents: 0,
            interest_cents: 0,
            tax_exempt_interest_cents: 0,
            ordinary_dividends_cents: 0,
            qualified_dividends_cents: 0,
            st_cap_gain_cents: 0,
            lt_cap_gain_cents: 0,
            se_earnings_cents: 0,
            sec_179_deduction_cents: 0,
            reit_dividends_cents: 0,
        }
    }
}

/// Aggregated Schedule K-1 totals across Forms 1065, 1120-S, and 1041 in cents
/// (`irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026;
///  congress.usc26.2026 §§ 179, 199A, 469, 1402, 1411`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct K1AggregateOut {
    pub part1_royalties_cents: i64,
    pub part2_passive_income_cents: i64,
    pub part2_passive_loss_cents: i64,
    pub part2_nonpassive_income_cents: i64,
    pub part2_nonpassive_loss_cents: i64,
    pub part3_passive_income_cents: i64,
    pub part3_passive_loss_cents: i64,
    pub part3_nonpassive_income_cents: i64,
    pub part3_nonpassive_loss_cents: i64,
    pub total_interest_cents: i64,
    pub total_tax_exempt_interest_cents: i64,
    pub total_ordinary_dividends_cents: i64,
    pub total_qualified_dividends_cents: i64,
    pub total_st_cap_gain_cents: i64,
    pub total_lt_cap_gain_cents: i64,
    pub se_taxpayer_cents: i64,
    pub se_spouse_cents: i64,
    pub total_sec_179_deduction_cents: i64,
    pub total_reit_dividends_cents: i64,
    pub net_passive_loss_exceeds_income: bool,
    pub nii_cents: i64,
}

/// Aggregates ordinary, passive, rental, guaranteed payment, royalty, interest, dividend, capital
/// gain, self-employment, § 179, REIT, and NII buckets across a slice of Schedule K-1 slots
/// (`irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026`).
pub fn compute_k1_aggregate(slots: &[K1SlotInputKernel]) -> K1AggregateOut {
    let mut out = K1AggregateOut {
        part1_royalties_cents: 0,
        part2_passive_income_cents: 0,
        part2_passive_loss_cents: 0,
        part2_nonpassive_income_cents: 0,
        part2_nonpassive_loss_cents: 0,
        part3_passive_income_cents: 0,
        part3_passive_loss_cents: 0,
        part3_nonpassive_income_cents: 0,
        part3_nonpassive_loss_cents: 0,
        total_interest_cents: 0,
        total_tax_exempt_interest_cents: 0,
        total_ordinary_dividends_cents: 0,
        total_qualified_dividends_cents: 0,
        total_st_cap_gain_cents: 0,
        total_lt_cap_gain_cents: 0,
        se_taxpayer_cents: 0,
        se_spouse_cents: 0,
        total_sec_179_deduction_cents: 0,
        total_reit_dividends_cents: 0,
        net_passive_loss_exceeds_income: false,
        nii_cents: 0,
    };

    let mut total_royalties: i64 = 0;
    let mut i: usize = 0;
    while i < slots.len() {
        let s = slots[i];
        if !s.active {
            i += 1;
            continue;
        }

        let is_partnership = matches!(s.entity, K1EntityKindKernel::Partnership1065);
        let is_trust = matches!(s.entity, K1EntityKindKernel::TrustEstate1041);

        if !is_trust {
            if s.is_passive {
                if s.ordinary_income_cents >= 0 {
                    out.part2_passive_income_cents += s.ordinary_income_cents;
                } else {
                    out.part2_passive_loss_cents += -s.ordinary_income_cents;
                }
            } else if s.ordinary_income_cents >= 0 {
                out.part2_nonpassive_income_cents += s.ordinary_income_cents;
            } else {
                out.part2_nonpassive_loss_cents += -s.ordinary_income_cents;
            }

            if s.net_rental_real_estate_cents >= 0 {
                out.part2_passive_income_cents += s.net_rental_real_estate_cents;
            } else {
                out.part2_passive_loss_cents += -s.net_rental_real_estate_cents;
            }
            if s.other_rental_income_cents >= 0 {
                out.part2_passive_income_cents += s.other_rental_income_cents;
            } else {
                out.part2_passive_loss_cents += -s.other_rental_income_cents;
            }

            if is_partnership {
                out.part2_nonpassive_income_cents +=
                    non_negative_cents(s.guaranteed_payments_cents);
            }
            let roy_pos = non_negative_cents(s.royalties_cents);
            out.part1_royalties_cents += roy_pos;
            total_royalties += roy_pos;
        } else {
            if s.is_passive {
                if s.ordinary_income_cents >= 0 {
                    out.part3_passive_income_cents += s.ordinary_income_cents;
                } else {
                    out.part3_passive_loss_cents += -s.ordinary_income_cents;
                }
            } else if s.ordinary_income_cents >= 0 {
                out.part3_nonpassive_income_cents += s.ordinary_income_cents;
            } else {
                out.part3_nonpassive_loss_cents += -s.ordinary_income_cents;
            }

            if s.net_rental_real_estate_cents >= 0 {
                out.part3_passive_income_cents += s.net_rental_real_estate_cents;
            } else {
                out.part3_passive_loss_cents += -s.net_rental_real_estate_cents;
            }
            if s.other_rental_income_cents >= 0 {
                out.part3_passive_income_cents += s.other_rental_income_cents;
            } else {
                out.part3_passive_loss_cents += -s.other_rental_income_cents;
            }

            if s.royalties_cents >= 0 {
                out.part3_nonpassive_income_cents += s.royalties_cents;
                total_royalties += s.royalties_cents;
            } else {
                out.part3_nonpassive_loss_cents += -s.royalties_cents;
            }
        }

        out.total_interest_cents += non_negative_cents(s.interest_cents);
        out.total_tax_exempt_interest_cents += non_negative_cents(s.tax_exempt_interest_cents);
        out.total_ordinary_dividends_cents += non_negative_cents(s.ordinary_dividends_cents);
        out.total_qualified_dividends_cents += non_negative_cents(s.qualified_dividends_cents);
        out.total_st_cap_gain_cents += s.st_cap_gain_cents;
        out.total_lt_cap_gain_cents += s.lt_cap_gain_cents;
        out.total_sec_179_deduction_cents += non_negative_cents(s.sec_179_deduction_cents);
        out.total_reit_dividends_cents += non_negative_cents(s.reit_dividends_cents);

        if is_partnership && s.se_earnings_cents != 0 {
            if s.owner_is_spouse {
                out.se_spouse_cents += s.se_earnings_cents;
            } else {
                out.se_taxpayer_cents += s.se_earnings_cents;
            }
        }

        i += 1;
    }

    let total_passive_income = out.part2_passive_income_cents + out.part3_passive_income_cents;
    let total_passive_loss = out.part2_passive_loss_cents + out.part3_passive_loss_cents;
    out.net_passive_loss_exceeds_income = total_passive_loss > total_passive_income;
    out.nii_cents = non_negative_cents(total_passive_income - total_passive_loss) + total_royalties;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn f4562_sec179_bonus_macrs_listed_and_amortization() {
        let p = Sec179ParamsKernel {
            max_amount_cents: d(2_560_000),
            phaseout_threshold_cents: d(4_090_000),
        };
        // Below phaseout, income-limited -> conserves l9 + l10 == l12 + l13
        let out = compute_f4562_sec179_part1(
            d(500_000),
            d(500_000),
            d(50_000),
            d(200_000),
            false,
            ExactRate { num: 1, den: 2 },
            p,
        );
        assert_eq!(out.l1_max_cents, d(2_560_000));
        assert_eq!(out.l4_reduction_cents, 0);
        assert_eq!(out.l5_dollar_limit_cents, d(2_560_000));
        assert_eq!(out.l9_tentative_cents, d(500_000));
        assert_eq!(out.l11_biz_income_limit_cents, d(200_000));
        assert_eq!(out.l12_deduction_cents, d(200_000));
        assert_eq!(out.l13_carryover_cents, d(350_000));
        assert_eq!(
            out.l9_tentative_cents + d(50_000),
            out.l12_deduction_cents + out.l13_carryover_cents
        );

        // Above phaseout + MFS 50% split
        let mfs = compute_f4562_sec179_part1(
            d(4_590_000),
            d(2_000_000),
            0,
            d(3_000_000),
            true,
            ExactRate { num: 1, den: 2 },
            p,
        );
        assert_eq!(mfs.l4_reduction_cents, d(500_000));
        assert_eq!(mfs.l5_dollar_limit_cents, d(1_030_000));
        assert_eq!(mfs.l12_deduction_cents, d(1_030_000));
        assert_eq!(mfs.l13_carryover_cents, 0);

        // Heavy SUV cap on item election
        assert_eq!(
            compute_f4562_sec179_item_elected(d(80_000), d(80_000), true, d(32_000)),
            d(32_000)
        );
        assert_eq!(
            compute_f4562_sec179_item_elected(d(25_000), d(30_000), true, d(32_000)),
            d(25_000)
        );

        // Bonus depreciation and opt-out
        assert_eq!(
            compute_f4562_bonus_depreciation(d(100_000), ExactRate::ONE, false, d(5_000)),
            d(105_000)
        );
        assert_eq!(
            compute_f4562_bonus_depreciation(d(100_000), ExactRate::ONE, true, d(5_000)),
            0
        );

        // MACRS/ADS SL mid-month, mid-quarter, half-year, table, amortization
        assert_eq!(compute_f4562_sl_mid_month_y1(d(275_000), 1, 660), d(9_583));
        assert_eq!(compute_f4562_sl_mid_month_y1(d(390_000), 12, 936), d(417));
        assert_eq!(compute_f4562_sl_mid_quarter_y1(d(40_000), 1, 5), d(7_000));
        assert_eq!(compute_f4562_sl_half_year_y1(d(10_000), 5), d(1_000));
        assert_eq!(
            compute_f4562_macrs_table_y1(d(10_000), ExactRate { num: 20, den: 100 }),
            d(2_000)
        );
        assert_eq!(
            compute_f4562_amortization_current_year(d(18_000), 6, 180),
            d(600)
        );
        assert_eq!(quarter_from_month(0, 10), 4);
        assert_eq!(quarter_from_month(2, 10), 2);

        // Listed property >50% vs <=50%
        let gt50 = compute_f4562_listed_property(ListedPropertyInputKernel {
            cost_cents: d(60_000),
            business_use_rate: ExactRate { num: 80, den: 100 },
            min_business_use_rate: ExactRate { num: 50, den: 100 },
            is_heavy_suv: true,
            suv_cap_cents: d(32_000),
            elected_sec179_cents: d(40_000),
            claim_bonus: true,
            recovery_year: 1,
            bonus_rate: ExactRate { num: 100, den: 100 },
            sl_rate: ExactRate { num: 10, den: 100 },
            macrs_rate: ExactRate { num: 20, den: 100 },
            manual_depreciation_cents: 0,
        });
        assert!(gt50.is_gt_50);
        assert_eq!(gt50.sec179_col_i_cents, d(32_000));
        assert_eq!(gt50.bonus_l25_cents, d(16_000));
        assert_eq!(gt50.col_e_basis_cents, 0);
        assert_eq!(gt50.macrs_col_h_cents, 0);

        let le50 = compute_f4562_listed_property(ListedPropertyInputKernel {
            cost_cents: d(40_000),
            business_use_rate: ExactRate { num: 50, den: 100 },
            min_business_use_rate: ExactRate { num: 50, den: 100 },
            is_heavy_suv: false,
            suv_cap_cents: d(32_000),
            elected_sec179_cents: d(20_000),
            claim_bonus: true,
            recovery_year: 1,
            bonus_rate: ExactRate::ONE,
            sl_rate: ExactRate { num: 10, den: 100 },
            macrs_rate: ExactRate { num: 20, den: 100 },
            manual_depreciation_cents: 0,
        });
        assert!(!le50.is_gt_50);
        assert_eq!(le50.col_e_basis_cents, d(20_000));
        assert_eq!(le50.macrs_col_h_cents, d(2_000));
        assert_eq!(le50.sec179_col_i_cents, 0);
        assert_eq!(le50.bonus_l25_cents, 0);
    }

    #[test]
    fn f4797_recapture_1231_lookback_and_unrecap_1250() {
        let sales = [
            // § 1245 gain of $15k with $10k depr -> $10k recapture, $5k § 1231
            F4797SaleInputKernel {
                gross_sales_price_cents: d(35_000),
                cost_basis_cents: d(30_000),
                improvements_cents: 0,
                expense_of_sale_cents: 0,
                depreciation_allowed_cents: d(10_000),
                held_over_1_year: true,
                property_kind: F4797PropertyKind::Sec1245,
                is_de_minimis_safe_harbor: false,
                is_1099s_or_1099b: true,
                is_partial_macrs_disposition: false,
                additional_depr_post1975_cents: 0,
                sec1250_applicable_pct: ExactRate::ONE,
                is_residential_rental: false,
                additional_depr_1970_1975_cents: 0,
                sec1250_pre1976_applicable_pct: ExactRate::ONE,
            },
            // § 1250 commercial gain of $50k with $20k depr, $4k post-75 addl, $2k 70-75 addl
            F4797SaleInputKernel {
                gross_sales_price_cents: d(150_000),
                cost_basis_cents: d(120_000),
                improvements_cents: 0,
                expense_of_sale_cents: 0,
                depreciation_allowed_cents: d(20_000),
                held_over_1_year: true,
                property_kind: F4797PropertyKind::Sec1250,
                is_de_minimis_safe_harbor: false,
                is_1099s_or_1099b: false,
                is_partial_macrs_disposition: false,
                additional_depr_post1975_cents: d(4_000),
                sec1250_applicable_pct: ExactRate::ONE,
                is_residential_rental: false,
                additional_depr_1970_1975_cents: d(2_000),
                sec1250_pre1976_applicable_pct: ExactRate::ONE,
            },
            // Short-term ordinary loss -$3k, partial MACRS disposition
            F4797SaleInputKernel {
                gross_sales_price_cents: d(2_000),
                cost_basis_cents: d(5_000),
                improvements_cents: 0,
                expense_of_sale_cents: 0,
                depreciation_allowed_cents: 0,
                held_over_1_year: false,
                property_kind: F4797PropertyKind::Ordinary,
                is_de_minimis_safe_harbor: false,
                is_1099s_or_1099b: false,
                is_partial_macrs_disposition: true,
                additional_depr_post1975_cents: 0,
                sec1250_applicable_pct: ExactRate::ONE,
                is_residential_rental: false,
                additional_depr_1970_1975_cents: 0,
                sec1250_pre1976_applicable_pct: ExactRate::ONE,
            },
        ];
        let sum = compute_f4797_sales_summary(&sales);
        assert_eq!(sum.l1a_from_sales_cents, d(35_000));
        assert_eq!(sum.l1c_from_sales_cents, d(3_000));
        assert_eq!(sum.part2_l11_cents, d(-3_000));
        assert_eq!(sum.part3_l27b_cents, d(10_000));
        assert_eq!(sum.part3_l28b_cents, d(4_000));
        assert_eq!(sum.part3_l28e_cents, d(2_000));
        assert_eq!(sum.part3_l28g_cents, d(6_000));
        assert_eq!(sum.part3_l32_cents, d(65_000));
        assert_eq!(sum.part3_l33_cents, d(16_000));
        assert_eq!(sum.unrecap_ws_l1_cents, d(20_000));
        assert_eq!(sum.unrecap_ws_l2_cents, d(6_000));
        assert_eq!(sum.unrecap_ws_l3_cents, d(14_000));

        let l34 = compute_f4797_part3_remaining_1231(sum.part3_l32_cents, sum.part3_l33_cents);
        assert_eq!(l34, d(49_000));

        let lb = compute_f4797_sec1231_lookback(l34, d(10_000));
        assert_eq!(lb.l13_recaptured_1231_ordinary_cents, d(10_000));
        assert_eq!(lb.schd_l11_gain_cents, d(39_000));
        assert_eq!(
            lb.schd_l11_gain_cents + lb.l13_recaptured_1231_ordinary_cents,
            l34
        );

        let ws = compute_f4797_unrecap_1250_ws(
            sum.unrecap_ws_l3_cents,
            l34,
            lb.l9_prior_5yr_applied_cents,
        );
        assert_eq!(ws.l7_cents, d(14_000));
        assert_eq!(ws.l8_cents, d(10_000));
        assert_eq!(ws.l9_cents, d(4_000));
        assert_eq!(compute_f4797_ordinary_net(d(15_000), d(2_000)), d(13_000));
    }

    #[test]
    fn f8829_pct_simplified_tiers_depreciation_mip_and_salt() {
        // Regular 300 / 1500 = 20%
        let reg = compute_f8829_business_use_pct(
            ExactRate { num: 300, den: 1 },
            ExactRate { num: 1500, den: 1 },
            false,
            0,
            0,
            0,
            24,
        );
        assert_eq!(reg.l7_business_pct, ExactRate { num: 1, den: 5 });

        // Daycare non-exclusive: 250 days * 10 hrs = 2500 / (24 * 365 = 8760)
        let dc = compute_f8829_business_use_pct(
            ExactRate { num: 500, den: 1 },
            ExactRate { num: 2000, den: 1 },
            true,
            250,
            10,
            365,
            24,
        );
        assert_eq!(dc.l4_daycare_hours, ExactRate { num: 2500, den: 1 });
        assert_eq!(dc.l5_avail_hours, ExactRate { num: 8760, den: 1 });

        // Simplified $5/sqft capped at 300 sqft and gross income
        assert_eq!(
            compute_f8829_simplified_deduction(400, d(5_000), d(5), 300),
            d(1_500)
        );
        assert_eq!(
            compute_f8829_simplified_deduction(250, d(800), d(5), 300),
            d(800)
        );

        // Tier ordering and carryover conservation
        let tiers = compute_f8829_expense_tiers(F8829TierExpensesInputKernel {
            l7_business_pct: ExactRate { num: 1, den: 5 },
            l8_tentative_profit_cents: d(5_000),
            l9_a_cents: 0,
            l9_b_cents: 0,
            l10_b_cents: d(10_000),
            l11_a_cents: d(1_000),
            l11_b_cents: 0,
            l16_b_cents: 0,
            l17_a_cents: d(500),
            l17_b_cents: 0,
            l18_a_cents: 0,
            l18_b_cents: d(1_500),
            l19_a_cents: 0,
            l19_b_cents: 0,
            l20_a_cents: d(1_000),
            l20_b_cents: 0,
            l21_a_cents: 0,
            l21_b_cents: d(5_000),
            l22_a_cents: 0,
            l22_b_cents: 0,
            l25_prior_op_carryover_cents: d(200),
            l29_excess_casualty_cents: 0,
            l30_depreciation_cents: d(1_200),
            l31_prior_depr_carryover_cents: d(300),
            l35_override_cents: 0,
        });
        assert_eq!(tiers.l14_cents, d(3_000));
        assert_eq!(tiers.l15_cents, d(2_000));
        assert_eq!(tiers.l26_cents, d(3_000));
        assert_eq!(tiers.l27_cents, d(2_000));
        assert_eq!(tiers.l43_cents, d(1_000));
        assert_eq!(tiers.l27_cents + tiers.l43_cents, tiers.l26_cents);
        assert_eq!(tiers.l32_cents, d(1_500));
        assert_eq!(tiers.l33_cents, 0);
        assert_eq!(tiers.l44_cents, d(1_500));
        assert_eq!(tiers.l33_cents + tiers.l44_cents, tiers.l32_cents);
        assert_eq!(tiers.l36_cents, d(5_000));

        // Part III depreciation
        let depr = compute_f8829_part3_depreciation(
            d(400_000),
            true,
            d(350_000),
            d(50_000),
            ExactRate { num: 1, den: 5 },
            normalize_rate(2564, 100_000),
        );
        assert_eq!(depr.l37_basis_or_fmv_cents, d(350_000));
        assert_eq!(depr.l39_building_basis_cents, d(300_000));
        assert_eq!(depr.l40_business_basis_cents, d(60_000));
        assert_eq!(depr.l42_depreciation_cents, d(1_538));

        // MIP phaseout (3 steps -> 30% disallowed)
        assert_eq!(
            compute_f8829_step1_mip_allowable(d(1_000), d(102_500), d(100_000), d(1_000)),
            d(700)
        );
        assert_eq!(
            compute_f8829_step1_mip_allowable(d(1_000), d(120_000), d(100_000), d(1_000)),
            0
        );

        // SALT split conservation
        let salt = compute_f8829_salt_ws_split(d(40_400), d(3_000), d(39_000));
        assert_eq!(salt.ws_l9_headroom_cents, d(1_400));
        assert_eq!(salt.l11_a_tier1_cents, d(1_400));
        assert_eq!(salt.l17_a_tier2_cents, d(1_600));
        assert_eq!(salt.l11_a_tier1_cents + salt.l17_a_tier2_cents, d(3_000));
    }

    #[test]
    fn f461_threshold_and_nol_conservation() {
        let lines = [0, d(-400_000), d(20_000), 0, 0, d(-100_000), 0, 0];
        let out = compute_f461_limitation(
            &lines,
            d(20_000),
            d(5_000),
            d(10_000),
            0,
            false,
            d(512_000),
            d(256_000),
        );
        assert_eq!(out.l9_cents, d(-480_000));
        assert_eq!(out.l10_cents, d(25_000));
        assert_eq!(out.l11_cents, 0);
        assert_eq!(out.l14_cents, d(-505_000));
        assert_eq!(out.l15_threshold_cents, d(256_000));
        assert_eq!(out.l16_limitation_cents, d(-249_000));
        assert_eq!(out.allowed_business_loss_cents, d(256_000));
        assert_eq!(out.excess_business_loss_nol_cents, d(249_000));
        assert_eq!(
            out.allowed_business_loss_cents + out.excess_business_loss_nol_cents,
            -out.l14_cents
        );

        let mfj = compute_f461_limitation(
            &lines,
            d(20_000),
            d(5_000),
            d(10_000),
            0,
            true,
            d(512_000),
            d(256_000),
        );
        assert_eq!(mfj.excess_business_loss_nol_cents, 0);
        assert_eq!(mfj.allowed_business_loss_cents, d(505_000));

        assert!(compute_f461_required(
            &lines,
            out.l14_cents,
            d(256_000),
            d(128_000)
        ));
        assert!(!compute_f461_required(
            &[d(-10_000)],
            d(-10_000),
            d(256_000),
            d(128_000)
        ));
    }

    #[test]
    fn f8582_aggregation_allowance_and_prorata_allocation() {
        let params = F8582AllowanceParamsKernel {
            phaseout_ceiling_cents: d(150_000),
            phaseout_ceiling_mfs_apart_cents: d(75_000),
            special_allowance_max_cents: d(25_000),
            special_allowance_mfs_apart_cents: d(12_500),
            special_allowance_mfs_together_cents: 0,
            phaseout_rate: ExactRate { num: 1, den: 2 },
        };
        let props = [d(-30_000), d(-10_000), 0];
        let priors = [0, 0, 0];
        let pt1 = compute_f8582_part1(&props, &priors, 0);
        assert_eq!(pt1.l1b_rental_loss_cents, d(40_000));
        assert_eq!(pt1.l3_total_net_cents, d(-40_000));
        assert_eq!(pt1.l4_loss_for_allowance_cents, d(40_000));

        let l5 = compute_f8582_base_limit(false, false, params);
        let allow = compute_f8582_special_allowance(
            pt1.l4_loss_for_allowance_cents,
            l5,
            d(120_000),
            pt1.l1a_rental_income_cents,
            false,
            false,
            params,
        );
        assert_eq!(allow.l7_excess_cents, d(30_000));
        assert_eq!(allow.l8_phased_allowance_cents, d(15_000));
        assert_eq!(allow.l9_special_allowance_cents, d(15_000));
        assert_eq!(allow.l11_total_allowed_loss_cents, d(15_000));

        let u0 = compute_f8582_property_unallowed_loss(
            pt1.l3_total_net_cents,
            allow.l9_special_allowance_cents,
            &props,
            &priors,
            0,
        );
        let u1 = compute_f8582_property_unallowed_loss(
            pt1.l3_total_net_cents,
            allow.l9_special_allowance_cents,
            &props,
            &priors,
            1,
        );
        assert_eq!(u0, d(18_750));
        assert_eq!(u1, d(6_250));
        assert_eq!(u0 + u1, d(25_000));

        let a0 = compute_f8582_property_allowed_loss(
            pt1.l3_total_net_cents,
            allow.l9_special_allowance_cents,
            &props,
            &priors,
            0,
        );
        let a1 = compute_f8582_property_allowed_loss(
            pt1.l3_total_net_cents,
            allow.l9_special_allowance_cents,
            &props,
            &priors,
            1,
        );
        assert_eq!(a0 + a1, d(15_000));
    }

    #[test]
    fn k1_aggregates_1065_1120s_and_1041() {
        let mut s0 = K1SlotInputKernel::empty();
        s0.active = true;
        s0.entity = K1EntityKindKernel::Partnership1065;
        s0.is_passive = false;
        s0.ordinary_income_cents = d(40_000);
        s0.guaranteed_payments_cents = d(12_000);
        s0.royalties_cents = d(1_000);
        s0.interest_cents = d(500);
        s0.ordinary_dividends_cents = d(2_000);
        s0.qualified_dividends_cents = d(1_500);
        s0.se_earnings_cents = d(52_000);
        s0.sec_179_deduction_cents = d(3_000);

        let mut s1 = K1SlotInputKernel::empty();
        s1.active = true;
        s1.entity = K1EntityKindKernel::SCorp1120S;
        s1.is_passive = true;
        s1.owner_is_spouse = true;
        s1.ordinary_income_cents = d(8_000);
        s1.net_rental_real_estate_cents = d(-2_000);
        s1.st_cap_gain_cents = d(1_200);
        s1.lt_cap_gain_cents = d(4_500);
        s1.reit_dividends_cents = d(900);

        let mut s2 = K1SlotInputKernel::empty();
        s2.active = true;
        s2.entity = K1EntityKindKernel::TrustEstate1041;
        s2.is_passive = true;
        s2.ordinary_income_cents = d(-1_000);
        s2.royalties_cents = d(600);
        s2.tax_exempt_interest_cents = d(400);

        let agg = compute_k1_aggregate(&[s0, s1, s2]);
        assert_eq!(agg.part1_royalties_cents, d(1_000));
        assert_eq!(agg.part2_nonpassive_income_cents, d(52_000));
        assert_eq!(agg.part2_passive_income_cents, d(8_000));
        assert_eq!(agg.part2_passive_loss_cents, d(2_000));
        assert_eq!(agg.part3_passive_loss_cents, d(1_000));
        assert_eq!(agg.part3_nonpassive_income_cents, d(600));
        assert_eq!(agg.total_interest_cents, d(500));
        assert_eq!(agg.total_tax_exempt_interest_cents, d(400));
        assert_eq!(agg.total_ordinary_dividends_cents, d(2_000));
        assert_eq!(agg.total_qualified_dividends_cents, d(1_500));
        assert_eq!(agg.total_st_cap_gain_cents, d(1_200));
        assert_eq!(agg.total_lt_cap_gain_cents, d(4_500));
        assert_eq!(agg.se_taxpayer_cents, d(52_000));
        assert_eq!(agg.se_spouse_cents, 0);
        assert_eq!(agg.total_sec_179_deduction_cents, d(3_000));
        assert_eq!(agg.total_reit_dividends_cents, d(900));
        assert!(!agg.net_passive_loss_exceeds_income);
        assert_eq!(agg.nii_cents, d(6_600));
    }
}
