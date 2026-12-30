//! Pure `#![no_std]` Wave 2D-A kernels: Form 1116 (Foreign Tax Credit), Direct FTC election
//! (`IRC § 904(j)`), Form 2555 (Foreign Earned Income Exclusion & Housing), FBAR (FinCEN Form 114)
//! & Form 8938 thresholds, Form 8839 (Adoption Credit & Exclusion), and Form 5695 (Residential
//! Energy Credit Carryforward).
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target:
//! - Zero `std`, zero `alloc`, zero `serde`, zero `Hash`.
//! - Only `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on structs and enums.
//! - Explicit `while` loops, slice indexing, fixed-size arrays, primitive integer arithmetic,
//!   [`t4a_money_core`] helpers, and `crate::{min_i64, max_i64, min_u32}`.

use t4a_money_core::{
    ExactRate, clamp_unit_rate, div_rate_ceil_dollars_cents, mul_rate_dollars_cents,
    non_negative_cents, normalize_rate, round_dollars_cents, round_rate_places,
};

use crate::{max_i64, min_i64};

// ============================================================================
// 1. Form 1116 — Foreign Tax Credit
//    (IRC §§ 904, 960(d)(4), 59(a); P.L. 119-21 §§ 70311-70312, 70323;
//     irs.dft.f1116.2026; irs.dft.i1116.2026)
// ============================================================================

/// Output of Form 1116 Part III category limitation calculation (lines 17, 19, 21, 23, 24)
/// plus excess foreign tax eligible for carryover under `IRC § 904(c)`
/// (`irs.dft.f1116.2026, Part III; congress.usc26.2026 §§ 904(a), 904(c)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F1116CategoryLimitation {
    pub l17_net_foreign_taxable_cents: i64,
    pub l19_ratio: ExactRate,
    pub l21_limitation_cents: i64,
    pub l23_total_limitation_cents: i64,
    pub l24_credit_cents: i64,
    pub excess_foreign_tax_cents: i64,
}

/// Output of Form 1116 Part IV summary (lines 32, 33, and 35) in cents
/// (`irs.dft.f1116.2026, Part IV; congress.usc26.2026 §§ 904(a), 908`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F1116Part4Result {
    pub l32_total_credits_cents: i64,
    pub l33_capped_credits_cents: i64,
    pub l35_final_credit_cents: i64,
}

/// Computes the `IRC § 68` itemized-deduction scaling factor `(pre - reduction) / pre`
/// applied to Form 1116 Lines 3a, 3b, and 4a when the taxpayer itemizes and has a positive
/// `§ 68` reduction (`congress.usc26.2026 § 68; irs.dft.i1116.2026`).
pub fn compute_f1116_sec68_scale_rate(
    itemizes: bool,
    pre_sec68_total_cents: i64,
    sec68_reduction_cents: i64,
) -> Option<ExactRate> {
    if !itemizes || sec68_reduction_cents <= 0 || pre_sec68_total_cents == 0 {
        return None;
    }
    Some(normalize_rate(
        non_negative_cents(pre_sec68_total_cents - sec68_reduction_cents) as i128,
        pre_sec68_total_cents as i128,
    ))
}

/// Applies an optional `IRC § 68` scaling factor to an itemized deduction amount, rounding to
/// whole dollars (`congress.usc26.2026 § 68; irs.dft.i1116.2026`).
pub fn apply_f1116_sec68_scale(amount_cents: i64, scale: Option<ExactRate>) -> i64 {
    match scale {
        Some(r) => mul_rate_dollars_cents(amount_cents, r),
        None => amount_cents,
    }
}

/// Computes Form 1116 Line 18 worldwide taxable income before exemptions with the
/// `IRC § 904(b)(6)` Schedule 1-A senior deduction addback
/// (`irs.dft.f1116.2026, Line 18; congress.usc26.2026 § 904(b)(6)`).
pub fn compute_f1116_worldwide_taxable_income(
    agi_l11b_cents: i64,
    deduction_l14_cents: i64,
    senior_addback_cents: i64,
) -> i64 {
    non_negative_cents((agi_l11b_cents - deduction_l14_cents) + senior_addback_cents)
}

/// Computes a Form 1116 foreign-to-worldwide income ratio (Line 3f or Line 19), rounded half away
/// from zero to `ratio_places` decimal places and clamped to `[0, 1]`
/// (`irs.dft.f1116.2026, Lines 3f & 19; irs.dft.i1116.2026`).
pub fn compute_f1116_income_ratio(
    foreign_cents: i64,
    worldwide_cents: i64,
    ratio_places: u32,
) -> ExactRate {
    if foreign_cents <= 0 || worldwide_cents <= 0 {
        ExactRate::ZERO
    } else {
        clamp_unit_rate(round_rate_places(
            normalize_rate(foreign_cents as i128, worldwide_cents as i128),
            ratio_places,
        ))
    }
}

/// Computes Form 1116 Line 3g apportioned general deductions (`round(l3c * l3f)`), forced to `$0`
/// for `section_951a` under `IRC § 904(b)(5)(C)`
/// (`congress.usc26.2026 § 904(b)(5)(C); congress.pl119-21.2025 § 70311; irs.dft.i1116.2026`).
pub fn compute_f1116_apportioned_deductions(
    l3c_cents: i64,
    l3f_ratio: ExactRate,
    is_section_951a: bool,
) -> i64 {
    if is_section_951a {
        0
    } else {
        mul_rate_dollars_cents(l3c_cents, l3f_ratio)
    }
}

/// Computes Form 1116 Line 4a apportioned home mortgage interest (`$0` for `section_951a`,
/// non-itemizers, or when total gross foreign-source income is `<= $5,000`)
/// (`irs.dft.f1116.2026, Line 4a; irs.dft.i1116.2026; congress.usc26.2026 § 904(b)(5)(B)`).
pub fn compute_f1116_home_mortgage_interest(
    mortgage_interest_cents: i64,
    l3f_ratio: ExactRate,
    total_gross_foreign_cents: i64,
    interest_exempt_threshold_cents: i64,
    itemizes: bool,
    is_section_951a: bool,
    sec68_scale: Option<ExactRate>,
) -> i64 {
    if is_section_951a || total_gross_foreign_cents <= interest_exempt_threshold_cents || !itemizes
    {
        return 0;
    }
    let l8e = apply_f1116_sec68_scale(non_negative_cents(mortgage_interest_cents), sec68_scale);
    mul_rate_dollars_cents(l8e, l3f_ratio)
}

/// Computes Form 1116 Line 4b apportioned other interest (`$0` for `section_951a`, zero basket
/// gross income, or when total gross foreign-source income is `<= $5,000`)
/// (`irs.dft.f1116.2026, Line 4b; irs.dft.i1116.2026; congress.usc26.2026 § 904(b)(5)(B)`).
pub fn compute_f1116_other_interest(
    total_gross_foreign_cents: i64,
    interest_exempt_threshold_cents: i64,
    cat_l1a_cents: i64,
    explicit_l4b_cents: i64,
    other_interest_cents: i64,
    asset_ratio: Option<ExactRate>,
    is_section_951a: bool,
) -> i64 {
    if is_section_951a
        || total_gross_foreign_cents <= interest_exempt_threshold_cents
        || cat_l1a_cents <= 0
    {
        return 0;
    }
    let explicit = non_negative_cents(explicit_l4b_cents);
    if explicit > 0 {
        return explicit;
    }
    let other = non_negative_cents(other_interest_cents);
    if other <= 0 {
        return 0;
    }
    match asset_ratio {
        Some(r) => mul_rate_dollars_cents(other, clamp_unit_rate(r)),
        None => 0,
    }
}

/// Computes creditable post-6/28/2025 `§ 951A` PTEP withholding tax after the `IRC § 960(d)(4)`
/// `10%` disallowance (`creditable_rate = 90%`)
/// (`congress.usc26.2026 § 960(d)(4); congress.pl119-21.2025 § 70312; irs.dft.i1116.2026`).
pub fn compute_f1116_ptep_creditable_tax(
    ptep_tax_paid_cents: i64,
    creditable_rate: ExactRate,
) -> i64 {
    let raw = non_negative_cents(ptep_tax_paid_cents);
    if raw > 0 {
        mul_rate_dollars_cents(raw, creditable_rate)
    } else {
        0
    }
}

/// Computes Form 1116 Lines 11 and 14 (foreign taxes available for credit), forcing Line 10
/// carryovers to `$0` for `section_951a` under `IRC § 904(c)`
/// (`irs.dft.f1116.2026, Lines 9-14; congress.usc26.2026 § 904(c)`).
pub fn compute_f1116_taxes_available(
    tax_paid_l9_cents: i64,
    carryover_l10_cents: i64,
    tax_reduction_l12_cents: i64,
    is_section_951a: bool,
) -> (i64, i64) {
    let l10 = if is_section_951a {
        0
    } else {
        non_negative_cents(carryover_l10_cents)
    };
    let l11 = tax_paid_l9_cents + l10;
    let l14 = compute_f1116_net_taxes_l14(l11, tax_reduction_l12_cents);
    (l11, l14)
}

/// Computes Form 1116 Line 14: `max(0, l11 - l12)`
/// (`irs.dft.f1116.2026, Line 14`).
pub fn compute_f1116_net_taxes_l14(l11_cents: i64, l12_reduction_cents: i64) -> i64 {
    non_negative_cents(l11_cents - l12_reduction_cents)
}

/// Computes Form 1116 Line 21: `round(max(0, us_tax_l20) * ratio_l19)`
/// (`irs.dft.f1116.2026, Line 21; congress.usc26.2026 § 904(a)`).
pub fn compute_f1116_limitation_l21(us_tax_l20_cents: i64, ratio_l19: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(us_tax_l20_cents), ratio_l19)
}

/// Computes Form 1116 Line 24: `min(l14_taxes_available, l23_limitation)`
/// (`irs.dft.f1116.2026, Line 24; congress.usc26.2026 § 904(a)`).
pub fn compute_f1116_credit_l24(taxes_available_l14_cents: i64, limitation_l23_cents: i64) -> i64 {
    min_i64(taxes_available_l14_cents, limitation_l23_cents)
}

/// Computes excess foreign tax eligible for `IRC § 904(c)` 1-year carryback / 10-year carryover
/// (`$0` for `section_951a` where carryover is disallowed by statute)
/// (`congress.usc26.2026 § 904(c); irs.dft.i1116.2026`).
pub fn compute_f1116_carryover_eligible_excess(
    taxes_available_l14_cents: i64,
    credit_l24_cents: i64,
    is_section_951a: bool,
) -> i64 {
    if is_section_951a {
        0
    } else {
        non_negative_cents(taxes_available_l14_cents - credit_l24_cents)
    }
}

/// Computes Form 1116 Part III limitation and credit for one basket (lines 17, 19, 21, 23, 24)
/// plus carryover-eligible excess foreign tax
/// (`irs.dft.f1116.2026, Part III; congress.usc26.2026 §§ 904(a), 904(c)`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f1116_category_limitation(
    l14_taxes_available_cents: i64,
    l15_foreign_taxable_cents: i64,
    l16_adjustment_cents: i64,
    l18_worldwide_taxable_cents: i64,
    l20_us_tax_cents: i64,
    l22_sec960c_increase_cents: i64,
    ratio_places: u32,
    is_section_951a: bool,
) -> F1116CategoryLimitation {
    let l17 = non_negative_cents(l15_foreign_taxable_cents + l16_adjustment_cents);
    let l19 = compute_f1116_income_ratio(l17, l18_worldwide_taxable_cents, ratio_places);
    let l21 = compute_f1116_limitation_l21(l20_us_tax_cents, l19);
    let l23 = l21 + l22_sec960c_increase_cents;
    let l24 = compute_f1116_credit_l24(l14_taxes_available_cents, l23);
    let excess =
        compute_f1116_carryover_eligible_excess(l14_taxes_available_cents, l24, is_section_951a);
    F1116CategoryLimitation {
        l17_net_foreign_taxable_cents: l17,
        l19_ratio: l19,
        l21_limitation_cents: l21,
        l23_total_limitation_cents: l23,
        l24_credit_cents: l24,
        excess_foreign_tax_cents: excess,
    }
}

/// Computes Form 1116 Line 35: `max(0, l33 - l34)` after international boycott reduction
/// (`irs.dft.f1116.2026, Line 35; congress.usc26.2026 § 908`).
pub fn compute_f1116_net_credit_l35(l33_capped_cents: i64, l34_boycott_cents: i64) -> i64 {
    non_negative_cents(l33_capped_cents - l34_boycott_cents)
}

/// Computes Form 1116 Part IV summary (lines 32, 33, 35) over a slice of basket credits
/// (`irs.dft.f1116.2026, Part IV; congress.usc26.2026 §§ 904(a), 908`).
pub fn compute_f1116_part4(
    basket_credits: &[i64],
    us_tax_l20_cents: i64,
    boycott_reduction_l34_cents: i64,
) -> F1116Part4Result {
    let mut l32: i64 = 0;
    let mut i: usize = 0;
    while i < basket_credits.len() {
        l32 += basket_credits[i];
        i += 1;
    }
    let l33 = min_i64(us_tax_l20_cents, l32);
    let l35 = compute_f1116_net_credit_l35(l33, boycott_reduction_l34_cents);
    F1116Part4Result {
        l32_total_credits_cents: l32,
        l33_capped_credits_cents: l33,
        l35_final_credit_cents: l35,
    }
}

/// Checks the `IRC § 904(b)(2)(B)` QDCG rate-differential adjustment exception
/// (`congress.usc26.2026 § 904(b)(2)(B); irs.dft.i1116.2026`).
pub fn f1116_qdcg_exception_applies(
    foreign_qdcg_cents: i64,
    foreign_gain_limit_cents: i64,
    ordinary_income_line_cents: i64,
    ordinary_ceiling_cents: i64,
) -> bool {
    foreign_qdcg_cents >= 0
        && foreign_qdcg_cents < foreign_gain_limit_cents
        && ordinary_income_line_cents <= ordinary_ceiling_cents
}

// ============================================================================
// 2. Direct Foreign Tax Credit Election
//    (IRC § 904(j); irs.dft.f1116.2026; irs.dft.i1116.2026;
//     irs.dft.f1040s3.2026, Line 1)
// ============================================================================

/// Statutory caps for the `IRC § 904(j)` direct no-Form-1116 election (`$300` / `$600` MFJ)
/// (`congress.usc26.2026 § 904(j); irs.dft.i1116.2026, pp. 2-3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectFtcParams {
    pub direct_credit_limit_single_cents: i64,
    pub direct_credit_limit_mfj_cents: i64,
}

/// Returns the `IRC § 904(j)` direct credit ceiling (`$600` MFJ, `$300` otherwise)
/// (`congress.usc26.2026 § 904(j)`).
pub fn direct_ftc_election_limit(is_mfj: bool, params: DirectFtcParams) -> i64 {
    if is_mfj {
        params.direct_credit_limit_mfj_cents
    } else {
        params.direct_credit_limit_single_cents
    }
}

/// Evaluates whether the `IRC § 904(j)` direct no-Form-1116 election applies
/// (`congress.usc26.2026 § 904(j); irs.dft.i1116.2026, pp. 2-3`).
#[allow(clippy::too_many_arguments)]
pub fn is_direct_ftc_election_eligible(
    paid_cents: i64,
    is_mfj: bool,
    elect_full_form: bool,
    has_any_f1116_category_activity: bool,
    is_eligible_individual: bool,
    all_div_eligible: bool,
    has_disqualifying_f1116_adjustments: bool,
    params: DirectFtcParams,
) -> bool {
    if elect_full_form || has_any_f1116_category_activity || paid_cents <= 0 {
        return false;
    }
    let limit = direct_ftc_election_limit(is_mfj, params);
    if paid_cents > limit {
        return false;
    }
    is_eligible_individual && all_div_eligible && !has_disqualifying_f1116_adjustments
}

/// Computes the nonrefundable direct foreign tax credit clamped to regular tax (Form 1040 line 16)
/// (`congress.usc26.2026 § 904(j); irs.dft.f1040s3.2026, Line 1`).
pub fn compute_direct_ftc_credit(
    div_box7_cents: i64,
    int_box6_cents: i64,
    paid_direct_cents: i64,
    regular_tax_l16_cents: i64,
) -> i64 {
    let paid = non_negative_cents(div_box7_cents + int_box6_cents + paid_direct_cents);
    min_i64(paid, non_negative_cents(regular_tax_l16_cents))
}

/// Computes Schedule 3 Line 1 foreign tax credit by routing between the `IRC § 904(j)` direct
/// election and Form 1116 Line 35 (`irs.dft.f1040s3.2026, Line 1; congress.usc26.2026 § 904(j)`).
pub fn compute_sch3_l1_foreign_tax_credit(
    direct_election_applied: bool,
    div_box7_cents: i64,
    int_box6_cents: i64,
    paid_direct_cents: i64,
    regular_tax_l16_cents: i64,
    f1116_l35_cents: i64,
) -> i64 {
    if direct_election_applied {
        compute_direct_ftc_credit(
            div_box7_cents,
            int_box6_cents,
            paid_direct_cents,
            regular_tax_l16_cents,
        )
    } else {
        f1116_l35_cents
    }
}

// ============================================================================
// 3. Form 2555 — Foreign Earned Income Exclusion & Housing
//    (IRC § 911; Rev. Proc. 2025-32 § 4.39; irs.dft.f2555.2026;
//     irs.dft.i2555.2026; irs.dft.i1040gi.2026, p. 40)
// ============================================================================

/// Parameters for Form 2555 daily proration and housing base/limit calculations in cents
/// (`congress.usc26.2026 § 911; irs.rp-25-32.2025 § 4.39, p. 25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2555ParamsKernel {
    pub max_exclusion_cents: i64,
    pub tax_year_days: i64,
    pub housing_base_daily_cents: i64,
    pub housing_base_annual_cents: i64,
    pub housing_limit_daily_cents: i64,
    pub housing_limit_annual_cents: i64,
}

/// Inputs for Form 2555 Parts IV–IX (`irs.dft.f2555.2026, pp. 2-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2555Input {
    pub elected: bool,
    pub qualifies_test: bool,
    pub qualifying_days_opt: Option<i64>,
    pub l19_cents: i64,
    pub l20a_cents: i64,
    pub l20b_cents: i64,
    pub l21a_cents: i64,
    pub l21b_cents: i64,
    pub l21c_cents: i64,
    pub l21d_cents: i64,
    pub l22g_cents: i64,
    pub l23_cents: i64,
    pub l25_cents: i64,
    pub claiming_housing: bool,
    pub l28_cents: i64,
    pub l29b_override_cents: Option<i64>,
    pub l34_override_cents: Option<i64>,
    pub l44_cents: i64,
    pub l49_prior_carryover_cents: i64,
}

/// Outputs for Form 2555 Parts IV–IX (`l24..l50`) (`irs.dft.f2555.2026, pp. 2-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2555Output {
    pub filed: bool,
    pub l24_cents: i64,
    pub l26_cents: i64,
    pub l29b_cents: i64,
    pub l30_cents: i64,
    pub l31_days: i64,
    pub l32_cents: i64,
    pub l33_cents: i64,
    pub l35_ratio: ExactRate,
    pub l36_cents: i64,
    pub l37_cents: i64,
    pub l39_ratio: ExactRate,
    pub l40_cents: i64,
    pub l41_cents: i64,
    pub l42_cents: i64,
    pub l43_cents: i64,
    pub l45_cents: i64,
    pub l46_cents: i64,
    pub l47_cents: i64,
    pub l48_cents: i64,
    pub l49_cents: i64,
    pub l50_cents: i64,
}

impl F2555Output {
    pub const ZERO: Self = Self {
        filed: false,
        l24_cents: 0,
        l26_cents: 0,
        l29b_cents: 0,
        l30_cents: 0,
        l31_days: 0,
        l32_cents: 0,
        l33_cents: 0,
        l35_ratio: ExactRate::ZERO,
        l36_cents: 0,
        l37_cents: 0,
        l39_ratio: ExactRate::ZERO,
        l40_cents: 0,
        l41_cents: 0,
        l42_cents: 0,
        l43_cents: 0,
        l45_cents: 0,
        l46_cents: 0,
        l47_cents: 0,
        l48_cents: 0,
        l49_cents: 0,
        l50_cents: 0,
    };
}

/// Computes the Form 2555 Line 39 daily proration decimal (`days / tax_year_days`), rounded half
/// away from zero to 4 decimal places and clamped to `[0, 1]`
/// (`irs.dft.f2555.2026, Line 39; congress.usc26.2026 § 911(b)(2)(A)`).
pub fn compute_f2555_proration_rate(qualifying_days: i64, tax_year_days: i64) -> ExactRate {
    if tax_year_days <= 0 {
        return ExactRate::ZERO;
    }
    let days = min_i64(max_i64(qualifying_days, 0), tax_year_days);
    if days >= tax_year_days {
        ExactRate::ONE
    } else {
        clamp_unit_rate(round_rate_places(
            normalize_rate(days as i128, tax_year_days as i128),
            4,
        ))
    }
}

/// Computes Form 2555 Parts IV–IX (`l24..l50`): foreign earned income total, daily-prorated
/// exclusion, housing base/limit, employer-provided housing exclusion, and self-employed housing
/// deduction with 1-year carryover (`congress.usc26.2026 § 911; irs.dft.f2555.2026, pp. 2-4`).
pub fn compute_f2555(input: F2555Input, p: F2555ParamsKernel) -> F2555Output {
    let l19 = non_negative_cents(input.l19_cents);
    let l20a = non_negative_cents(input.l20a_cents);
    let l20b = non_negative_cents(input.l20b_cents);
    let l21a = non_negative_cents(input.l21a_cents);
    let l21b = non_negative_cents(input.l21b_cents);
    let l21c = non_negative_cents(input.l21c_cents);
    let l21d = non_negative_cents(input.l21d_cents);
    let l22g = non_negative_cents(input.l22g_cents);
    let l23 = non_negative_cents(input.l23_cents);
    let l24 = l19 + l20a + l20b + l21a + l21b + l21c + l21d + l22g + l23;
    let l25 = non_negative_cents(input.l25_cents);
    let l26 = non_negative_cents(l24 - l25);

    let has_data = l26 > 0 || input.l28_cents > 0 || input.elected;
    if !has_data || !input.qualifies_test {
        return F2555Output::ZERO;
    }

    let raw_days = match input.qualifying_days_opt {
        Some(d) => d,
        None => p.tax_year_days,
    };
    let l31 = min_i64(max_i64(raw_days, 0), p.tax_year_days);
    let has_l28 = crate::penalties_and_intake::is_positive_cents(input.l28_cents);
    let claiming_housing = input.claiming_housing || has_l28;
    let l28 = non_negative_cents(input.l28_cents);

    let (l29b, l30, l32, l33, l35, l36) = if claiming_housing {
        let limit = match input.l29b_override_cents {
            Some(v) => non_negative_cents(v),
            None => {
                if l31 >= p.tax_year_days {
                    p.housing_limit_annual_cents
                } else {
                    p.housing_limit_daily_cents * l31
                }
            }
        };
        let l30 = min_i64(l28, limit);
        let l32 = if l31 >= p.tax_year_days {
            p.housing_base_annual_cents
        } else {
            round_dollars_cents(p.housing_base_daily_cents * l31)
        };
        let l33 = non_negative_cents(l30 - l32);
        let emp_default = l19 + l21a + l21b + l21c + l21d + l22g + l23;
        let l34 = match input.l34_override_cents {
            Some(v) => non_negative_cents(v),
            None => emp_default,
        };
        let l35 = if l33 <= 0 || l26 <= 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate(l34 as i128, l26 as i128),
                4,
            ))
        };
        let l36 = min_i64(l34, mul_rate_dollars_cents(l33, l35));
        (limit, l30, l32, l33, l35, l36)
    } else {
        (0, 0, 0, 0, ExactRate::ZERO, 0)
    };

    let l37 = p.max_exclusion_cents;
    let l39 = compute_f2555_proration_rate(l31, p.tax_year_days);
    let l40 = mul_rate_dollars_cents(l37, l39);
    let l41 = non_negative_cents(l26 - l36);
    let l42 = min_i64(l40, l41);
    let l43 = l36 + l42;
    let l44 = non_negative_cents(input.l44_cents);
    let l45 = non_negative_cents(l43 - l44);

    let (l46, l47, l48, l49, l50) = if l33 > l36 && l26 > l43 {
        let l46 = l33 - l36;
        let l47 = l26 - l43;
        let l48 = min_i64(l46, l47);
        let prior = non_negative_cents(input.l49_prior_carryover_cents);
        let l49 = min_i64(prior, non_negative_cents(l47 - l48));
        let l50 = l48 + l49;
        (l46, l47, l48, l49, l50)
    } else {
        (0, 0, 0, 0, 0)
    };

    F2555Output {
        filed: l45 > 0 || l50 > 0 || input.elected,
        l24_cents: l24,
        l26_cents: l26,
        l29b_cents: l29b,
        l30_cents: l30,
        l31_days: l31,
        l32_cents: l32,
        l33_cents: l33,
        l35_ratio: l35,
        l36_cents: l36,
        l37_cents: l37,
        l39_ratio: l39,
        l40_cents: l40,
        l41_cents: l41,
        l42_cents: l42,
        l43_cents: l43,
        l45_cents: l45,
        l46_cents: l46,
        l47_cents: l47,
        l48_cents: l48,
        l49_cents: l49,
        l50_cents: l50,
    }
}

/// Computes the Foreign Earned Income Tax Worksheet Lines 2c and 3 stacking bases
/// (`irs.dft.i1040gi.2026, p. 40; congress.usc26.2026 § 911(f)`).
pub fn compute_f2555_feiw_stacking_bases(
    taxable_income_l15_cents: i64,
    excluded_income_cents: i64,
    disallowed_itemized_cents: i64,
) -> (i64, i64) {
    let line2c =
        non_negative_cents(excluded_income_cents - non_negative_cents(disallowed_itemized_cents));
    let line3 = taxable_income_l15_cents + line2c;
    (line2c, line3)
}

/// Computes the Foreign Earned Income Tax Worksheet Line 6 tax: `max(0, tax(l3) - tax(l2c))`
/// (`irs.dft.i1040gi.2026, p. 40; congress.usc26.2026 § 911(f)`).
pub fn compute_f2555_feiw_tax(tax_on_line3_cents: i64, tax_on_line2c_cents: i64) -> i64 {
    non_negative_cents(tax_on_line3_cents - tax_on_line2c_cents)
}

// ============================================================================
// 4. FBAR (FinCEN Form 114) & Form 8938 Threshold Checks
//    (31 CFR 1010.350; IRC § 6038D; FinCEN Form 114 instructions (v1.4);
//     irs.i8938.2021, p. 4)
// ============================================================================

/// Outcome of the FBAR aggregate `> $10,000` filing-threshold check
/// (`FinCEN Form 114 instructions (v1.4) p. 4; 31 CFR 1010.350(a)-(b)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbarThresholdDecision {
    Required,
    NotRequired,
    Undecided,
}

/// Aggregate maximum USD value and threshold decision across a filer's reportable accounts
/// (`FinCEN Form 114 instructions (v1.4) pp. 4, 10-11; 31 CFR 1010.350`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FbarAggregateResult {
    pub known_total_cents: i64,
    pub all_values_known: bool,
    pub decision: FbarThresholdDecision,
}

/// Flat representation of an optional account USD maximum value (avoids multi-variant enum
/// expansion behind a slice index in Aeneas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FbarAccountValue {
    pub known: bool,
    pub usd_cents: i64,
}

/// Filing-status grouping used by Form 8938 threshold tables (`irs.i8938.2021, p. 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum F8938FilingCategory {
    Unmarried,
    Mfj,
    Mfs,
}

/// Form 8938 last-day and any-time-during-year reporting thresholds in cents
/// (`irs.i8938.2021, p. 4; congress.usc26.2026 § 6038D`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8938Thresholds {
    pub us_unmarried_last_day_cents: i64,
    pub us_unmarried_any_time_cents: i64,
    pub us_mfj_last_day_cents: i64,
    pub us_mfj_any_time_cents: i64,
    pub us_mfs_last_day_cents: i64,
    pub us_mfs_any_time_cents: i64,
    pub abroad_unmarried_last_day_cents: i64,
    pub abroad_unmarried_any_time_cents: i64,
    pub abroad_mfj_last_day_cents: i64,
    pub abroad_mfj_any_time_cents: i64,
    pub abroad_mfs_last_day_cents: i64,
    pub abroad_mfs_any_time_cents: i64,
}

/// Converts a non-negative foreign-currency maximum account value to USD rounded up to the next
/// whole dollar (`FinCEN Form 114 instructions (v1.4) pp. 10-11, Step 2; Item 15`).
pub fn convert_fbar_account_value_usd(
    max_value_cents: i64,
    exchange_rate: ExactRate,
) -> Option<i64> {
    div_rate_ceil_dollars_cents(non_negative_cents(max_value_cents), exchange_rate)
}

/// Sums known reportable account USD maximum values and evaluates the FBAR strict `> threshold`
/// filing test (returning `Required` even with unknown accounts once known values exceed the
/// threshold) (`FinCEN Form 114 instructions (v1.4) pp. 4, 10-11; 31 CFR 1010.350`).
pub fn compute_fbar_aggregate_and_threshold(
    account_usd_values: &[FbarAccountValue],
    threshold_cents: i64,
) -> FbarAggregateResult {
    let mut known_total_cents: i64 = 0;
    let mut all_values_known = true;
    let mut i: usize = 0;
    while i < account_usd_values.len() {
        let item = account_usd_values[i];
        if item.known {
            known_total_cents += item.usd_cents;
        } else {
            all_values_known = false;
        }
        i += 1;
    }
    let decision = if known_total_cents > threshold_cents {
        FbarThresholdDecision::Required
    } else if all_values_known {
        FbarThresholdDecision::NotRequired
    } else {
        FbarThresholdDecision::Undecided
    };
    FbarAggregateResult {
        known_total_cents,
        all_values_known,
        decision,
    }
}

/// Checks whether the count of financial-interest accounts meets the FBAR Item 14a threshold
/// (typically `>= 25` accounts) (`FinCEN Form 114 instructions (v1.4) p. 14, Item 14`).
pub fn is_fbar_many_accounts(
    financial_account_count: usize,
    many_accounts_threshold: usize,
) -> bool {
    financial_account_count >= many_accounts_threshold
}

/// Looks up the Form 8938 last-day-of-the-year threshold in cents
/// (`irs.i8938.2021, p. 4; congress.usc26.2026 § 6038D`).
pub fn f8938_last_day_threshold(
    category: F8938FilingCategory,
    lives_abroad: bool,
    t: F8938Thresholds,
) -> i64 {
    match (category, lives_abroad) {
        (F8938FilingCategory::Mfj, false) => t.us_mfj_last_day_cents,
        (F8938FilingCategory::Mfj, true) => t.abroad_mfj_last_day_cents,
        (F8938FilingCategory::Mfs, false) => t.us_mfs_last_day_cents,
        (F8938FilingCategory::Mfs, true) => t.abroad_mfs_last_day_cents,
        (F8938FilingCategory::Unmarried, false) => t.us_unmarried_last_day_cents,
        (F8938FilingCategory::Unmarried, true) => t.abroad_unmarried_last_day_cents,
    }
}

/// Looks up the Form 8938 any-time-during-the-year threshold in cents
/// (`irs.i8938.2021, p. 4; congress.usc26.2026 § 6038D`).
pub fn f8938_any_time_threshold(
    category: F8938FilingCategory,
    lives_abroad: bool,
    t: F8938Thresholds,
) -> i64 {
    match (category, lives_abroad) {
        (F8938FilingCategory::Mfj, false) => t.us_mfj_any_time_cents,
        (F8938FilingCategory::Mfj, true) => t.abroad_mfj_any_time_cents,
        (F8938FilingCategory::Mfs, false) => t.us_mfs_any_time_cents,
        (F8938FilingCategory::Mfs, true) => t.abroad_mfs_any_time_cents,
        (F8938FilingCategory::Unmarried, false) => t.us_unmarried_any_time_cents,
        (F8938FilingCategory::Unmarried, true) => t.abroad_unmarried_any_time_cents,
    }
}

/// Sums Form 8938 financial-interest account values and tests strictly against the last-day
/// threshold; returns `None` if any account's USD value is undecided
/// (`irs.i8938.2021, pp. 4-5; congress.usc26.2026 § 6038D`).
pub fn check_f8938_threshold(
    account_usd_values: &[FbarAccountValue],
    last_day_threshold_cents: i64,
) -> Option<(i64, bool)> {
    let agg = compute_fbar_aggregate_and_threshold(account_usd_values, last_day_threshold_cents);
    if agg.all_values_known {
        Some((
            agg.known_total_cents,
            agg.known_total_cents > last_day_threshold_cents,
        ))
    } else {
        None
    }
}

// ============================================================================
// 5. Form 8839 — Qualified Adoption Expenses & Schedule 3-A Public Benefit
//    (IRC §§ 23, 137; Rev. Proc. 2025-32 §§ 4.04(1)-(3), 4.18;
//     P.L. 119-21 §§ 70402-70403; irs.dft.f8839.2026; irs.dft.f1040s3a.2026)
// ============================================================================

/// Parameters for Form 8839 adoption credit and employer exclusion in cents
/// (`irs.rp-25-32.2025 §§ 4.04, 4.18; congress.pl119-21.2025 §§ 70402-70403`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8839ParamsKernel {
    pub max_credit_per_child_cents: i64,
    pub max_exclusion_per_child_cents: i64,
    pub refundable_cap_per_child_cents: i64,
    pub magi_phaseout_start_cents: i64,
    pub magi_phaseout_span_cents: i64,
}

/// Per-child Form 8839 Lines 10, 11a, and 11b phaseout and refundable split in cents
/// (`irs.dft.f8839.2026, Part II, Lines 10-11b; congress.usc26.2026 § 23`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8839ChildCreditSplit {
    pub l10_reduction_cents: i64,
    pub l11a_after_phaseout_cents: i64,
    pub l11b_refundable_cents: i64,
}

/// Full 5-year FIFO consumption and rollover result for nonrefundable Form 8839 carryforwards
/// (`irs.dft.f8839.2026, Lines 15-18b; congress.usc26.2026 § 23(c)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8839FifoCarryforwardResult {
    pub allowed_credit_l18a_cents: i64,
    pub expired_oldest_cents: i64,
    pub next_year_buckets_cents: [i64; 5],
    pub total_carryforward_l18b_cents: i64,
}

/// Computes a per-child Form 8839 Line 2 (credit) or Line 19 (exclusion) cap, applying any
/// shared divided limit clamped to `[0, max_per_child_cents]`
/// (`irs.dft.f8839.2026, Lines 2 & 19; congress.usc26.2026 §§ 23(b)(1), 137(b)(1)`).
pub fn compute_f8839_child_cap(
    active: bool,
    max_per_child_cents: i64,
    shared_limit_cents: Option<i64>,
) -> i64 {
    if !active {
        return 0;
    }
    match shared_limit_cents {
        Some(s) => min_i64(non_negative_cents(s), max_per_child_cents),
        None => max_per_child_cents,
    }
}

/// Computes per-child Form 8839 Line 5 qualified adoption expenses eligible for TY2026 based on
/// domestic/foreign finality timing and special-needs deemed maximum rule
/// (`irs.dft.f8839.2026, Line 5; irs.dft.i8839.2026, pp. 4-6; congress.usc26.2026 § 23(a)(2)-(3)`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f8839_child_l5_expenses(
    max_credit_cents: i64,
    prior_claimed_l3_cents: i64,
    foreign_child: bool,
    final_in_2026: bool,
    final_before_2026: bool,
    special_needs: bool,
    direct_qualified_expenses_cents: Option<i64>,
    paid_2025_cents: i64,
    paid_2026_cents: i64,
    paid_prior_foreign_cents: i64,
) -> i64 {
    let final_or_earlier = final_in_2026 || final_before_2026;
    if foreign_child && !final_or_earlier {
        return 0;
    }
    let l3 = non_negative_cents(prior_claimed_l3_cents);
    if !foreign_child && final_in_2026 && special_needs {
        return non_negative_cents(max_credit_cents - l3);
    }
    if let Some(direct) = direct_qualified_expenses_cents {
        return non_negative_cents(direct);
    }
    let p25 = non_negative_cents(paid_2025_cents);
    let p26 = non_negative_cents(paid_2026_cents);
    let pfor = non_negative_cents(paid_prior_foreign_cents);
    if final_before_2026 {
        p26
    } else if final_in_2026 {
        p25 + p26 + if foreign_child { pfor } else { 0 }
    } else {
        p25
    }
}

/// Computes per-child Form 8839 Part III Line 24 excludable adoption-benefit limit
/// (`irs.dft.f8839.2026, Line 24; congress.usc26.2026 § 137(a)-(e)`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f8839_child_l24_exclusion_limit(
    l21_cents: i64,
    l22_cents: i64,
    special_needs: bool,
    final_in_2026: bool,
    final_before_2026: bool,
    foreign_child: bool,
    has_qualified_plan: bool,
    mfs_disallowed: bool,
    scorp_over_2pct: bool,
) -> i64 {
    let final_or_earlier = final_in_2026 || final_before_2026;
    if mfs_disallowed || scorp_over_2pct || (foreign_child && !final_or_earlier) {
        return 0;
    }
    if special_needs && final_in_2026 && !foreign_child && has_qualified_plan {
        l21_cents
    } else {
        min_i64(l21_cents, l22_cents)
    }
}

/// Computes Form 8839 Line 8 or Line 26 excess MAGI above the phaseout start threshold
/// (`irs.dft.f8839.2026, Lines 8 & 26; congress.usc26.2026 §§ 23(b)(2), 137(b)(2)`).
pub fn compute_f8839_excess_magi(magi_cents: i64, phaseout_start_cents: i64) -> i64 {
    non_negative_cents(magi_cents - phaseout_start_cents)
}

/// Computes Form 8839 Line 9 or Line 27 phaseout decimal: `min(1.000, round_4(excess / span))`
/// (`irs.dft.f8839.2026, Lines 9 & 27; congress.usc26.2026 §§ 23(b)(2), 137(b)(2)`).
pub fn compute_f8839_phaseout_rate(excess_magi_cents: i64, phaseout_span_cents: i64) -> ExactRate {
    if excess_magi_cents <= 0 || phaseout_span_cents <= 0 {
        return ExactRate::ZERO;
    }
    clamp_unit_rate(round_rate_places(
        normalize_rate(excess_magi_cents as i128, phaseout_span_cents as i128),
        4,
    ))
}

/// Computes a per-child Form 8839 Line 10 or Line 28 MAGI phaseout reduction rounded to dollars
/// (`irs.dft.f8839.2026, Lines 10 & 28`).
pub fn compute_f8839_child_phaseout_reduction(
    tentative_cents: i64,
    phaseout_rate: ExactRate,
) -> i64 {
    mul_rate_dollars_cents(tentative_cents, phaseout_rate)
}

/// Caps per-child after-phaseout adoption credit at the refundable limit (`$5,120` in TY2026)
/// (`irs.dft.f8839.2026, Line 11b; congress.pl119-21.2025 § 70402; congress.usc26.2026 § 23`).
pub fn compute_f8839_child_refundable_cap(
    l11a_after_phaseout_cents: i64,
    refundable_cap_cents: i64,
) -> i64 {
    min_i64(l11a_after_phaseout_cents, refundable_cap_cents)
}

/// Computes per-child Form 8839 Lines 10, 11a, and 11b MAGI reduction and refundable split
/// (`irs.dft.f8839.2026, Lines 10-11b; congress.pl119-21.2025 § 70402`).
pub fn compute_f8839_child_credit_split(
    l6_tentative_cents: i64,
    phaseout_rate: ExactRate,
    refundable_cap_cents: i64,
) -> F8839ChildCreditSplit {
    let l10 = compute_f8839_child_phaseout_reduction(l6_tentative_cents, phaseout_rate);
    let l11a = non_negative_cents(l6_tentative_cents - l10);
    let l11b = compute_f8839_child_refundable_cap(l11a, refundable_cap_cents);
    F8839ChildCreditSplit {
        l10_reduction_cents: l10,
        l11a_after_phaseout_cents: l11a,
        l11b_refundable_cents: l11b,
    }
}

/// Computes signed Form 8839 Line 31 taxable employer-provided adoption benefits
/// (`round_dollars(l23 - l30)`, preserving negative adjustments flowing to Form 1040 line 1f)
/// (`irs.dft.f8839.2026, Line 31`).
pub fn compute_f8839_taxable_benefits_l31(
    total_benefits_l23_cents: i64,
    total_excluded_l30_cents: i64,
) -> i64 {
    round_dollars_cents(total_benefits_l23_cents - total_excluded_l30_cents)
}

/// Computes Form 8839 Line 15 prior-year nonrefundable carryforward from either an explicit
/// override or the sum of the 5 prior-year buckets (`cf_2021..cf_2025`)
/// (`irs.dft.f8839.2026, Line 15; congress.usc26.2026 § 23(c)`).
pub fn compute_f8839_prior_carryforward_l15(
    explicit_l15_cents: Option<i64>,
    buckets_5yr_cents: &[i64; 5],
) -> i64 {
    if let Some(explicit) = explicit_l15_cents {
        return non_negative_cents(explicit);
    }
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < 5 {
        total += non_negative_cents(buckets_5yr_cents[i]);
        i += 1;
    }
    total
}

/// Computes Form 8839 Line 17 credit limit: `min(l16, max(0, f1040_l18 - prior_credits))`
/// (`irs.dft.i8839.2026, p. 9, Credit Limit Worksheet`).
pub fn compute_f8839_credit_limit_l17(
    l16_available_cents: i64,
    f1040_l18_tax_cents: i64,
    prior_credits_cents: i64,
) -> i64 {
    if l16_available_cents <= 0 {
        return 0;
    }
    let cap = non_negative_cents(f1040_l18_tax_cents - prior_credits_cents);
    min_i64(l16_available_cents, cap)
}

/// Computes Form 8839 Line 18b carryforward to next year after dropping any unabsorbed amount
/// from the oldest expiring 5th-year bucket (`cf_2021` in TY2026)
/// (`irs.dft.f8839.2026, Line 18b; congress.usc26.2026 § 23(c)`).
pub fn compute_f8839_carryforward_l18b(
    l16_available_cents: i64,
    l18a_allowed_cents: i64,
    oldest_expiring_bucket_cents: i64,
) -> i64 {
    let unused = non_negative_cents(l16_available_cents - l18a_allowed_cents);
    let expiring =
        non_negative_cents(non_negative_cents(oldest_expiring_bucket_cents) - l18a_allowed_cents);
    non_negative_cents(unused - expiring)
}

/// Computes full 5-year FIFO nonrefundable adoption credit carryforward consumption and rollover.
/// Consumes `prior_5yr_buckets_cents[0]` (oldest, expiring after this year) through `[4]`
/// (most recent prior year), then `current_nonrefundable_l14_cents`
/// (`irs.dft.f8839.2026, Lines 14-18b; congress.usc26.2026 § 23(c)`).
pub fn compute_f8839_fifo_carryforward(
    prior_5yr_buckets_cents: &[i64; 5],
    current_nonrefundable_l14_cents: i64,
    credit_limit_l17_cents: i64,
) -> F8839FifoCarryforwardResult {
    let mut remaining_limit = non_negative_cents(credit_limit_l17_cents);
    let mut allowed: i64 = 0;
    let mut expired_oldest_cents: i64 = 0;
    let mut next_year = [0_i64; 5];
    let mut total_cf: i64 = 0;

    let mut i: usize = 0;
    while i < 5 {
        let avail = non_negative_cents(prior_5yr_buckets_cents[i]);
        let used = min_i64(avail, remaining_limit);
        let left = avail - used;
        allowed += used;
        remaining_limit -= used;
        if i == 0 {
            expired_oldest_cents = left;
        } else {
            next_year[i - 1] = left;
            total_cf += left;
        }
        i += 1;
    }

    let curr_avail = non_negative_cents(current_nonrefundable_l14_cents);
    let curr_used = min_i64(curr_avail, remaining_limit);
    let curr_left = curr_avail - curr_used;
    allowed += curr_used;
    next_year[4] = curr_left;
    total_cf += curr_left;

    F8839FifoCarryforwardResult {
        allowed_credit_l18a_cents: allowed,
        expired_oldest_cents,
        next_year_buckets_cents: next_year,
        total_carryforward_l18b_cents: total_cf,
    }
}

/// Computes Schedule 3-A Line 6 federal public benefit: `max(0, l2_selected_refundable - l24_tax)`
/// (`irs.dft.f1040s3a.2026, Line 6; 8 U.S.C. § 1611`).
pub fn compute_sch3a_public_benefit_from_l2(
    l2_selected_refundable_cents: i64,
    total_tax_l24_cents: i64,
) -> i64 {
    non_negative_cents(l2_selected_refundable_cents - total_tax_l24_cents)
}

// ============================================================================
// 6. Form 5695 — Residential Energy Credit Carryforward
//    (IRC § 25D(c); P.L. 119-21 §§ 70505-70506; irs.dft.f5695.2026, Lines 1-4)
// ============================================================================

/// Output of TY2026 Form 5695 Lines 1–4 residential clean energy credit carryforward
/// (`irs.dft.f5695.2026, Lines 1-4; congress.usc26.2026 § 25D(c)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F5695CarryforwardResult {
    pub l1_carryforward_in_cents: i64,
    pub l2_tax_liability_limit_cents: i64,
    pub l3_credit_allowed_cents: i64,
    pub l4_carryforward_out_cents: i64,
}

/// Sums prior nonrefundable credits for the Form 5695 Credit Limit Worksheet Line 2
/// (`irs.dft.i5695.2026, p. 1, Credit Limit Worksheet`).
pub fn compute_f5695_prior_credits(prior_credits: &[i64]) -> i64 {
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < prior_credits.len() {
        total += prior_credits[i];
        i += 1;
    }
    total
}

/// Computes the Form 5695 Credit Limit Worksheet Line 3 tax liability limit:
/// `max(0, tax_before_credits_l18 - prior_credits)`
/// (`irs.dft.i5695.2026, p. 1; irs.dft.f5695.2026, Line 2`).
pub fn compute_f5695_tax_liability_limit(
    tax_before_credits_l18_cents: i64,
    prior_credits_cents: i64,
) -> i64 {
    non_negative_cents(tax_before_credits_l18_cents - prior_credits_cents)
}

/// Computes Form 5695 Line 4 remaining carryforward to the next tax year: `max(0, l1 - l3)`
/// (`irs.dft.f5695.2026, Line 4; congress.usc26.2026 § 25D(c)`).
pub fn compute_f5695_remaining_carryforward(l1_cents: i64, l3_allowed_cents: i64) -> i64 {
    non_negative_cents(l1_cents - l3_allowed_cents)
}

/// Computes Form 5695 Line 3 allowed credit (`min(l1, l2)`) and Line 4 carryforward out
/// (`max(0, l1 - l3)`) (`irs.dft.f5695.2026, Lines 3-4; congress.usc26.2026 § 25D(c)`).
pub fn compute_f5695_allowed_and_carryforward(l1_cents: i64, l2_limit_cents: i64) -> (i64, i64) {
    let l3 = min_i64(l1_cents, l2_limit_cents);
    let l4 = compute_f5695_remaining_carryforward(l1_cents, l3);
    (l3, l4)
}

/// Computes the complete TY2026 Form 5695 carryforward summary (Lines 1–4)
/// (`irs.dft.f5695.2026, Lines 1-4; congress.usc26.2026 § 25D(c)`).
pub fn compute_f5695_carryforward(
    carryforward_2025_cents: i64,
    tax_before_credits_l18_cents: i64,
    prior_credits_cents: i64,
) -> F5695CarryforwardResult {
    let l1 = non_negative_cents(carryforward_2025_cents);
    let l2 = compute_f5695_tax_liability_limit(tax_before_credits_l18_cents, prior_credits_cents);
    let (l3, l4) = compute_f5695_allowed_and_carryforward(l1, l2);
    F5695CarryforwardResult {
        l1_carryforward_in_cents: l1,
        l2_tax_liability_limit_cents: l2,
        l3_credit_allowed_cents: l3,
        l4_carryforward_out_cents: l4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn f1116_limitation_baskets_sec68_and_ptep() {
        // Basic limitation: min(foreign_tax, us_tax * foreign / worldwide)
        let lim = compute_f1116_category_limitation(
            d(3_000),
            d(20_000),
            0,
            d(100_000),
            d(12_000),
            0,
            4,
            false,
        );
        assert_eq!(lim.l17_net_foreign_taxable_cents, d(20_000));
        assert_eq!(lim.l19_ratio, normalize_rate(2000, 10_000));
        assert_eq!(lim.l21_limitation_cents, d(2_400));
        assert_eq!(lim.l24_credit_cents, d(2_400));
        assert_eq!(lim.excess_foreign_tax_cents, d(600));

        // 4-decimal rounding & clamp to 1.0
        assert_eq!(
            compute_f1116_income_ratio(d(1), d(3), 4),
            normalize_rate(3333, 10_000)
        );
        assert_eq!(
            compute_f1116_income_ratio(d(120), d(100), 4),
            ExactRate::ONE
        );
        assert_eq!(compute_f1116_income_ratio(0, d(100), 4), ExactRate::ZERO);
        assert_eq!(compute_f1116_income_ratio(d(100), 0, 4), ExactRate::ZERO);

        // section_951a rules: $0 indirect/interest/carryover, 90% PTEP creditable
        assert_eq!(
            compute_f1116_apportioned_deductions(d(10_000), normalize_rate(1, 2), true),
            0
        );
        assert_eq!(
            compute_f1116_apportioned_deductions(d(10_000), normalize_rate(1, 2), false),
            d(5_000)
        );
        assert_eq!(
            compute_f1116_home_mortgage_interest(
                d(20_000),
                normalize_rate(1, 4),
                d(10_000),
                d(5_000),
                true,
                true,
                None,
            ),
            0
        );
        assert_eq!(
            compute_f1116_other_interest(
                d(10_000),
                d(5_000),
                d(10_000),
                d(1_000),
                d(2_000),
                Some(normalize_rate(1, 2)),
                true,
            ),
            0
        );
        let (l11_951a, l14_951a) = compute_f1116_taxes_available(d(1_000), d(500), d(100), true);
        assert_eq!(l11_951a, d(1_000));
        assert_eq!(l14_951a, d(900));
        assert_eq!(
            compute_f1116_carryover_eligible_excess(d(3_000), d(2_400), true),
            0
        );
        assert_eq!(
            compute_f1116_ptep_creditable_tax(d(1_000), normalize_rate(9, 10)),
            d(900)
        );

        // $5,000 gross foreign income interest exemption boundary
        assert_eq!(
            compute_f1116_home_mortgage_interest(
                d(20_000),
                normalize_rate(1, 4),
                d(5_000),
                d(5_000),
                true,
                false,
                None,
            ),
            0
        );
        let scale = compute_f1116_sec68_scale_rate(true, d(100_000), d(10_000));
        assert_eq!(
            compute_f1116_home_mortgage_interest(
                d(20_000),
                normalize_rate(1, 4),
                d(5_001),
                d(5_000),
                true,
                false,
                scale,
            ),
            d(4_500)
        );
        assert_eq!(
            compute_f1116_other_interest(
                d(5_001),
                d(5_000),
                d(5_001),
                0,
                d(4_000),
                Some(normalize_rate(1, 4)),
                false,
            ),
            d(1_000)
        );

        // Worldwide taxable income with § 904(b)(6) senior addback
        assert_eq!(
            compute_f1116_worldwide_taxable_income(d(100_000), d(16_100), d(6_000)),
            d(89_900)
        );

        // Part IV sum, US tax cap, and boycott reduction
        let p4 = compute_f1116_part4(&[d(500), d(1_000), d(2_000)], d(3_000), d(200));
        assert_eq!(p4.l32_total_credits_cents, d(3_500));
        assert_eq!(p4.l33_capped_credits_cents, d(3_000));
        assert_eq!(p4.l35_final_credit_cents, d(2_800));

        // QDCG exception boundary (< $20,000)
        assert!(f1116_qdcg_exception_applies(
            d(19_999),
            d(20_000),
            d(100_000),
            d(200_000)
        ));
        assert!(!f1116_qdcg_exception_applies(
            d(20_000),
            d(20_000),
            d(100_000),
            d(200_000)
        ));
        assert!(!f1116_qdcg_exception_applies(
            d(10_000),
            d(20_000),
            d(200_001),
            d(200_000)
        ));
    }

    #[test]
    fn direct_ftc_caps_and_routing() {
        let p = DirectFtcParams {
            direct_credit_limit_single_cents: d(300),
            direct_credit_limit_mfj_cents: d(600),
        };
        assert!(is_direct_ftc_election_eligible(
            d(300),
            false,
            false,
            false,
            true,
            true,
            false,
            p
        ));
        assert!(!is_direct_ftc_election_eligible(
            d(301),
            false,
            false,
            false,
            true,
            true,
            false,
            p
        ));
        assert!(is_direct_ftc_election_eligible(
            d(600),
            true,
            false,
            false,
            true,
            true,
            false,
            p
        ));
        assert!(!is_direct_ftc_election_eligible(
            d(601),
            true,
            false,
            false,
            true,
            true,
            false,
            p
        ));
        assert!(!is_direct_ftc_election_eligible(
            d(200),
            false,
            true,
            false,
            true,
            true,
            false,
            p
        ));
        assert!(!is_direct_ftc_election_eligible(
            d(200),
            false,
            false,
            true,
            true,
            true,
            false,
            p
        ));
        assert!(!is_direct_ftc_election_eligible(
            d(200),
            false,
            false,
            false,
            true,
            true,
            true,
            p
        ));
        assert_eq!(compute_direct_ftc_credit(d(200), d(100), 0, d(250)), d(250));
        assert_eq!(
            compute_sch3_l1_foreign_tax_credit(true, d(200), d(50), 0, d(1_000), d(99)),
            d(250)
        );
        assert_eq!(
            compute_sch3_l1_foreign_tax_credit(false, d(200), d(50), 0, d(1_000), d(99)),
            d(99)
        );
    }

    #[test]
    fn f2555_proration_housing_and_feiw() {
        let p = F2555ParamsKernel {
            max_exclusion_cents: d(132_900),
            tax_year_days: 365,
            housing_base_daily_cents: 5_826,
            housing_base_annual_cents: d(21_264),
            housing_limit_daily_cents: 10_923,
            housing_limit_annual_cents: d(39_870),
        };
        assert_eq!(compute_f2555_proration_rate(365, 365), ExactRate::ONE);
        assert_eq!(
            compute_f2555_proration_rate(182, 365),
            normalize_rate(4986, 10_000)
        );

        let full = compute_f2555(
            F2555Input {
                elected: true,
                qualifies_test: true,
                qualifying_days_opt: None,
                l19_cents: d(160_000),
                l20a_cents: 0,
                l20b_cents: 0,
                l21a_cents: 0,
                l21b_cents: 0,
                l21c_cents: 0,
                l21d_cents: 0,
                l22g_cents: 0,
                l23_cents: 0,
                l25_cents: 0,
                claiming_housing: true,
                l28_cents: d(35_000),
                l29b_override_cents: None,
                l34_override_cents: None,
                l44_cents: 0,
                l49_prior_carryover_cents: 0,
            },
            p,
        );
        assert!(full.filed);
        assert_eq!(full.l29b_cents, d(39_870));
        assert_eq!(full.l32_cents, d(21_264));
        assert_eq!(full.l33_cents, d(13_736));
        assert_eq!(full.l36_cents, d(13_736));
        assert_eq!(full.l42_cents, d(132_900));
        assert_eq!(full.l45_cents, d(146_636));
        assert_eq!(full.l50_cents, 0);

        // Self-employed housing deduction + prior-year carryover
        let se = compute_f2555(
            F2555Input {
                elected: true,
                qualifies_test: true,
                qualifying_days_opt: Some(200),
                l19_cents: 0,
                l20a_cents: d(120_000),
                l20b_cents: 0,
                l21a_cents: 0,
                l21b_cents: 0,
                l21c_cents: 0,
                l21d_cents: 0,
                l22g_cents: 0,
                l23_cents: 0,
                l25_cents: 0,
                claiming_housing: true,
                l28_cents: d(25_000),
                l29b_override_cents: None,
                l34_override_cents: None,
                l44_cents: 0,
                l49_prior_carryover_cents: d(2_000),
            },
            p,
        );
        assert_eq!(se.l29b_cents, 10_923 * 200);
        assert_eq!(se.l32_cents, round_dollars_cents(5_826 * 200));
        assert_eq!(se.l36_cents, 0);
        assert_eq!(se.l39_ratio, normalize_rate(5479, 10_000));
        assert!(se.l48_cents > 0);
        assert_eq!(se.l49_cents, d(2_000));
        assert_eq!(se.l50_cents, se.l48_cents + se.l49_cents);

        // FEITW stacking bases and tax difference
        let (l2c, l3) = compute_f2555_feiw_stacking_bases(d(50_000), d(132_900), d(2_900));
        assert_eq!(l2c, d(130_000));
        assert_eq!(l3, d(180_000));
        assert_eq!(compute_f2555_feiw_tax(d(35_000), d(24_000)), d(11_000));
    }

    #[test]
    fn fbar_and_f8938_thresholds() {
        // USD rounding up to whole dollar
        assert_eq!(
            convert_fbar_account_value_usd(100_001, ExactRate::ONE),
            Some(d(1_001))
        );
        assert_eq!(
            convert_fbar_account_value_usd(100_000, ExactRate::ONE),
            Some(d(1_000))
        );
        assert_eq!(
            convert_fbar_account_value_usd(d(10_000), ExactRate::ZERO),
            None
        );

        // Strict > $10,000 FBAR boundary
        let known = |cents: i64| FbarAccountValue {
            known: true,
            usd_cents: cents,
        };
        let unknown = FbarAccountValue {
            known: false,
            usd_cents: 0,
        };

        let at_limit = compute_fbar_aggregate_and_threshold(&[known(d(10_000))], d(10_000));
        assert!(at_limit.all_values_known);
        assert_eq!(at_limit.decision, FbarThresholdDecision::NotRequired);

        let over_limit = compute_fbar_aggregate_and_threshold(&[known(d(10_001))], d(10_000));
        assert_eq!(over_limit.decision, FbarThresholdDecision::Required);

        let partial_req =
            compute_fbar_aggregate_and_threshold(&[known(d(12_000)), unknown], d(10_000));
        assert!(!partial_req.all_values_known);
        assert_eq!(partial_req.decision, FbarThresholdDecision::Required);

        let partial_und =
            compute_fbar_aggregate_and_threshold(&[known(d(4_000)), unknown], d(10_000));
        assert_eq!(partial_und.decision, FbarThresholdDecision::Undecided);

        assert!(!is_fbar_many_accounts(24, 25));
        assert!(is_fbar_many_accounts(25, 25));

        let t = F8938Thresholds {
            us_unmarried_last_day_cents: d(50_000),
            us_unmarried_any_time_cents: d(75_000),
            us_mfj_last_day_cents: d(100_000),
            us_mfj_any_time_cents: d(150_000),
            us_mfs_last_day_cents: d(50_000),
            us_mfs_any_time_cents: d(75_000),
            abroad_unmarried_last_day_cents: d(200_000),
            abroad_unmarried_any_time_cents: d(300_000),
            abroad_mfj_last_day_cents: d(400_000),
            abroad_mfj_any_time_cents: d(600_000),
            abroad_mfs_last_day_cents: d(200_000),
            abroad_mfs_any_time_cents: d(300_000),
        };
        assert_eq!(
            f8938_last_day_threshold(F8938FilingCategory::Unmarried, false, t),
            d(50_000)
        );
        assert_eq!(
            f8938_last_day_threshold(F8938FilingCategory::Mfj, true, t),
            d(400_000)
        );
        assert_eq!(
            f8938_any_time_threshold(F8938FilingCategory::Mfs, true, t),
            d(300_000)
        );
        let known = |cents: i64| FbarAccountValue {
            known: true,
            usd_cents: cents,
        };
        let unknown = FbarAccountValue {
            known: false,
            usd_cents: 0,
        };
        assert_eq!(
            check_f8938_threshold(&[known(d(30_000)), known(d(20_001))], d(50_000)),
            Some((d(50_001), true))
        );
        assert_eq!(
            check_f8938_threshold(&[known(d(30_000)), unknown], d(50_000)),
            None
        );
    }

    #[test]
    fn f8839_phaseout_refundable_cap_and_fifo_carryforward() {
        assert_eq!(compute_f8839_child_cap(true, d(17_670), None), d(17_670));
        assert_eq!(
            compute_f8839_child_cap(true, d(17_670), Some(d(20_000))),
            d(17_670)
        );
        assert_eq!(
            compute_f8839_child_cap(true, d(17_670), Some(d(8_000))),
            d(8_000)
        );
        assert_eq!(
            compute_f8839_child_l5_expenses(
                d(17_670),
                d(2_000),
                false,
                true,
                false,
                true,
                None,
                0,
                0,
                0
            ),
            d(15_670)
        );
        assert_eq!(
            compute_f8839_child_l5_expenses(
                d(17_670),
                0,
                true,
                false,
                false,
                false,
                Some(d(10_000)),
                d(5_000),
                d(5_000),
                0
            ),
            0
        );
        assert_eq!(
            compute_f8839_child_l24_exclusion_limit(
                d(17_670),
                d(10_000),
                true,
                true,
                false,
                false,
                true,
                false,
                false
            ),
            d(17_670)
        );
        assert_eq!(
            compute_f8839_child_l24_exclusion_limit(
                d(17_670),
                d(10_000),
                true,
                true,
                false,
                false,
                true,
                true,
                false
            ),
            0
        );

        // MAGI phaseout: $265,080 start, $40,000 span -> $285,080 = 0.5000
        let excess = compute_f8839_excess_magi(d(285_080), d(265_080));
        let rate = compute_f8839_phaseout_rate(excess, d(40_000));
        assert_eq!(rate, normalize_rate(1, 2));
        let split = compute_f8839_child_credit_split(d(17_670), rate, d(5_120));
        assert_eq!(split.l10_reduction_cents, d(8_835));
        assert_eq!(split.l11a_after_phaseout_cents, d(8_835));
        assert_eq!(split.l11b_refundable_cents, d(5_120));

        // Signed line 31
        assert_eq!(
            compute_f8839_taxable_benefits_l31(d(10_000), d(15_000)),
            -d(5_000)
        );

        // 5-year FIFO bucket expiration & equivalence with l18b formula
        let buckets = [d(3_000), d(2_000), 0, 0, d(1_000)];
        let l15 = compute_f8839_prior_carryforward_l15(None, &buckets);
        assert_eq!(l15, d(6_000));
        let l14 = d(4_000);
        let l16 = l14 + l15;
        let l17 = compute_f8839_credit_limit_l17(l16, d(2_500), d(500));
        assert_eq!(l17, d(2_000));
        let fifo = compute_f8839_fifo_carryforward(&buckets, l14, l17);
        assert_eq!(fifo.allowed_credit_l18a_cents, d(2_000));
        assert_eq!(fifo.expired_oldest_cents, d(1_000));
        assert_eq!(
            fifo.next_year_buckets_cents,
            [d(2_000), 0, 0, d(1_000), d(4_000)]
        );
        assert_eq!(fifo.total_carryforward_l18b_cents, d(7_000));
        assert_eq!(
            compute_f8839_carryforward_l18b(l16, fifo.allowed_credit_l18a_cents, buckets[0]),
            fifo.total_carryforward_l18b_cents
        );

        // Schedule 3-A public benefit
        assert_eq!(
            compute_sch3a_public_benefit_from_l2(d(5_120), d(3_000)),
            d(2_120)
        );
        assert_eq!(compute_sch3a_public_benefit_from_l2(d(2_000), d(3_000)), 0);
    }

    #[test]
    fn f5695_carryforward_and_tax_limit() {
        let prior = compute_f5695_prior_credits(&[d(500), d(1_000), d(500)]);
        assert_eq!(prior, d(2_000));
        let partial = compute_f5695_carryforward(d(6_000), d(5_000), prior);
        assert_eq!(partial.l1_carryforward_in_cents, d(6_000));
        assert_eq!(partial.l2_tax_liability_limit_cents, d(3_000));
        assert_eq!(partial.l3_credit_allowed_cents, d(3_000));
        assert_eq!(partial.l4_carryforward_out_cents, d(3_000));

        let full = compute_f5695_carryforward(d(2_500), d(10_000), d(2_000));
        assert_eq!(full.l3_credit_allowed_cents, d(2_500));
        assert_eq!(full.l4_carryforward_out_cents, 0);

        let zero_lim = compute_f5695_carryforward(d(2_500), d(1_000), d(3_000));
        assert_eq!(zero_lim.l2_tax_liability_limit_cents, 0);
        assert_eq!(zero_lim.l3_credit_allowed_cents, 0);
        assert_eq!(zero_lim.l4_carryforward_out_cents, d(2_500));

        let neg = compute_f5695_carryforward(-d(100), d(5_000), 0);
        assert_eq!(neg.l1_carryforward_in_cents, 0);
        assert_eq!(neg.l3_credit_allowed_cents, 0);
        assert_eq!(neg.l4_carryforward_out_cents, 0);
    }
}
