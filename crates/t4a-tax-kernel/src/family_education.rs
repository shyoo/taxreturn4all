//! Pure `#![no_std]` Wave 2D-C kernels: Forms 2441, 8863, 8615, 8814, 8283, and Schedule H.
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target:
//! - Zero `std`, zero `alloc`, zero `serde`, zero `Hash`.
//! - Only `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on structs and enums.
//! - Explicit `while` loops, slice indexing, fixed-size arrays, primitive integer arithmetic,
//!   [`t4a_money_core`] helpers, and `crate::{min_i64, max_i64}`.

use t4a_money_core::{
    ExactRate, clamp_unit_rate, mul_rate_cents, mul_rate_dollars_cents, non_negative_cents,
    normalize_rate, round_dollars_cents, round_rate_places,
};

use crate::{max_i64, min_i64};

// ============================================================================
// 1. Form 2441 — Child and Dependent Care Expenses
//    (congress.pl119-21.2025 §§ 70404-70405; congress.usc26.2026 §§ 21, 129;
//     irs.dft.f2441.2026 pp.1-2; irs.dft.i2441.2026 pp.1-7; irs.p503.2025 pp.1-13)
// ============================================================================

/// One row of the Form 2441 Line 8 credit rate table in cents and exact rational rate
/// (`congress.pl119-21.2025 § 70405; irs.dft.f2441.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2441RateRow {
    pub has_agi_cap: bool,
    pub agi_up_to_cents: i64,
    pub rate: ExactRate,
}

/// Monthly earned-income and student/disabled flags for one person on Form 2441
/// (`irs.dft.i2441.2026 p.4; irs.p503.2025 pp.7-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2441MonthInput {
    pub actual_cents: i64,
    pub is_student_or_disabled: bool,
    pub other_actual_cents: i64,
    pub other_student_or_disabled: bool,
}

/// Form 2441 Part III (Dependent Care Benefits) output lines 15..=31 in cents
/// (`congress.usc26.2026 § 129; irs.dft.f2441.2026 p.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2441DcbResult {
    pub l15_cents: i64,
    pub l17_cents: i64,
    pub l20_cents: i64,
    pub l21_cents: i64,
    pub l23_cents: i64,
    pub l24_cents: i64,
    pub l25_cents: i64,
    pub l26_cents: i64,
    pub l27_cents: i64,
    pub l28_cents: i64,
    pub l29_cents: i64,
    pub l31_cents: i64,
}

/// Form 2441 Part II (Credit for Child and Dependent Care Expenses) output lines in cents
/// (`congress.usc26.2026 § 21; irs.dft.f2441.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2441CreditResult {
    pub l3_cents: i64,
    pub l6_cents: i64,
    pub l8_rate: ExactRate,
    pub l9a_cents: i64,
    pub l9c_cents: i64,
    pub l10_cents: i64,
    pub l11_cents: i64,
}

/// Form 2441 line 27 statutory expense limit (`$3,000` for 1 qualifying person, `$6,000` for 2+,
/// `$0` for 0) (`congress.usc26.2026 § 21(c); irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_expense_limit(
    qualifying_persons_count: i64,
    limit_one_cents: i64,
    limit_two_or_more_cents: i64,
) -> i64 {
    if qualifying_persons_count >= 2 {
        limit_two_or_more_cents
    } else if qualifying_persons_count == 1 {
        limit_one_cents
    } else {
        0
    }
}

/// Form 2441 deemed monthly earned income for a full-time student or disabled spouse/taxpayer
/// (`$250`/mo for 1 qualifying person, `$500`/mo for 2+)
/// (`congress.usc26.2026 § 21(d)(2); irs.dft.i2441.2026 p.4`).
pub const fn compute_f2441_deemed_monthly_income(
    qualifying_persons_count: i64,
    deemed_one_cents: i64,
    deemed_two_or_more_cents: i64,
) -> i64 {
    if qualifying_persons_count >= 2 {
        deemed_two_or_more_cents
    } else {
        deemed_one_cents
    }
}

/// Net W-2 Box 10 dependent care benefits less benefits already included in Box 1
/// (`irs.dft.i2441.2026 p.5, Line 12`).
pub const fn compute_f2441_net_w2_benefits(
    gross_box10_cents: i64,
    included_in_box1_cents: i64,
) -> i64 {
    non_negative_cents(gross_box10_cents - included_in_box1_cents)
}

/// Form 2441 line 15: `max(0, line 12 + line 13 - line 14)`
/// (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_net_benefits(l12_cents: i64, l13_cents: i64, l14_cents: i64) -> i64 {
    non_negative_cents(l12_cents + l13_cents - l14_cents)
}

/// Form 2441 line 21: statutory `IRC § 129` dependent care benefit exclusion limit
/// (`$7,500`, or `$3,750` if MFS not considered unmarried), capped at optional plan maximum
/// (`congress.pl119-21.2025 § 70404; congress.usc26.2026 § 129(a)(2); irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_statutory_limit(
    is_mfs_not_unmarried: bool,
    exclusion_mfs_cents: i64,
    exclusion_other_cents: i64,
    plan_max_cents: Option<i64>,
) -> i64 {
    let limit = if is_mfs_not_unmarried {
        exclusion_mfs_cents
    } else {
        exclusion_other_cents
    };
    match plan_max_cents {
        Some(pm) => min_i64(limit, pm),
        None => limit,
    }
}

/// Form 2441 line 20: `max(0, min(line 17, line 18, line 19))`
/// (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_earned_limit(l17_cents: i64, l18_cents: i64, l19_cents: i64) -> i64 {
    non_negative_cents(min_i64(min_i64(l17_cents, l18_cents), l19_cents))
}

/// Form 2441 line 23: `max(0, line 15 - line 22)` (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_employee_benefits(l15_cents: i64, l22_cents: i64) -> i64 {
    non_negative_cents(l15_cents - l22_cents)
}

/// Form 2441 line 24: `min(line 20, line 21, line 22)` (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_deductible(l20_cents: i64, l21_cents: i64, l22_cents: i64) -> i64 {
    min_i64(min_i64(l20_cents, l21_cents), l22_cents)
}

/// Form 2441 line 25: excluded dependent care benefits
/// (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_excluded(
    l20_cents: i64,
    l21_cents: i64,
    l22_cents: i64,
    l24_cents: i64,
) -> i64 {
    let min_20_21 = min_i64(l20_cents, l21_cents);
    if l22_cents == 0 {
        min_20_21
    } else {
        non_negative_cents(min_20_21 - l24_cents)
    }
}

/// Form 2441 line 26: taxable dependent care benefits `max(0, line 23 - line 25)`
/// (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_dcb_taxable(l23_cents: i64, l25_cents: i64) -> i64 {
    non_negative_cents(l23_cents - l25_cents)
}

/// Form 2441 line 29: remaining statutory expense limit `max(0, line 27 - line 28)`
/// (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_remaining_expense_limit(l27_cents: i64, l28_cents: i64) -> i64 {
    non_negative_cents(l27_cents - l28_cents)
}

/// Form 2441 line 31: benefits-adjusted allowable expenses (`0` if `line 27 <= line 28`,
/// else `min(line 29, line 30)`) (`irs.dft.f2441.2026 p.2`).
pub const fn compute_f2441_part3_credit_expenses(
    l27_cents: i64,
    l28_cents: i64,
    l29_cents: i64,
    l30_cents: i64,
) -> i64 {
    if l27_cents <= l28_cents {
        0
    } else {
        min_i64(l29_cents, l30_cents)
    }
}

/// End-to-end Form 2441 Part III computation (lines 15..=31)
/// (`congress.pl119-21.2025 § 70404; congress.usc26.2026 § 129; irs.dft.f2441.2026 p.2`).
#[allow(clippy::too_many_arguments)]
pub const fn compute_f2441_dcb_part3(
    l12_cents: i64,
    l13_cents: i64,
    l14_cents: i64,
    l16_cents: i64,
    l18_cents: i64,
    l19_cents: i64,
    is_mfs_not_unmarried: bool,
    exclusion_mfs_cents: i64,
    exclusion_other_cents: i64,
    plan_max_cents: Option<i64>,
    l22_cents: i64,
    qualifying_persons_count: i64,
    limit_one_cents: i64,
    limit_two_or_more_cents: i64,
    l30_cents: i64,
) -> F2441DcbResult {
    let l15_cents = compute_f2441_net_benefits(l12_cents, l13_cents, l14_cents);
    let l17_cents = min_i64(l15_cents, l16_cents);
    let l20_cents = compute_f2441_dcb_earned_limit(l17_cents, l18_cents, l19_cents);
    let l21_cents = compute_f2441_dcb_statutory_limit(
        is_mfs_not_unmarried,
        exclusion_mfs_cents,
        exclusion_other_cents,
        plan_max_cents,
    );
    let l23_cents = compute_f2441_dcb_employee_benefits(l15_cents, l22_cents);
    let l24_cents = compute_f2441_dcb_deductible(l20_cents, l21_cents, l22_cents);
    let l25_cents = compute_f2441_dcb_excluded(l20_cents, l21_cents, l22_cents, l24_cents);
    let l26_cents = compute_f2441_dcb_taxable(l23_cents, l25_cents);
    let l27_cents = compute_f2441_expense_limit(
        qualifying_persons_count,
        limit_one_cents,
        limit_two_or_more_cents,
    );
    let l28_cents = l24_cents + l25_cents;
    let l29_cents = compute_f2441_remaining_expense_limit(l27_cents, l28_cents);
    let l31_cents = compute_f2441_part3_credit_expenses(l27_cents, l28_cents, l29_cents, l30_cents);
    F2441DcbResult {
        l15_cents,
        l17_cents,
        l20_cents,
        l21_cents,
        l23_cents,
        l24_cents,
        l25_cents,
        l26_cents,
        l27_cents,
        l28_cents,
        l29_cents,
        l31_cents,
    }
}

/// Form 2441 line 3: allowable qualifying expenses (`line 31` if Part III completed, else
/// `min(line 30, line 27)`) (`irs.dft.f2441.2026 p.1`).
pub const fn compute_f2441_allowable_expenses(
    l12_cents: i64,
    l13_cents: i64,
    l31_cents: i64,
    l27_cents: i64,
    l30_cents: i64,
) -> i64 {
    if l12_cents > 0 || l13_cents > 0 {
        l31_cents
    } else {
        min_i64(l30_cents, l27_cents)
    }
}

/// Form 2441 line 6: `min(line 3, line 4, line 5)`, or `0` if MFS not considered unmarried
/// (`congress.usc26.2026 § 21(d),(e)(3); irs.dft.f2441.2026 p.1`).
pub const fn compute_f2441_earned_income_limit(
    is_mfs_not_unmarried: bool,
    l3_cents: i64,
    l4_cents: i64,
    l5_cents: i64,
) -> i64 {
    if is_mfs_not_unmarried {
        0
    } else {
        non_negative_cents(min_i64(min_i64(l3_cents, l4_cents), l5_cents))
    }
}

fn lookup_f2441_rate(rows: &[F2441RateRow], agi_cents: i64) -> (bool, ExactRate) {
    let mut found = false;
    let mut rate = ExactRate::ZERO;
    let mut i: usize = 0;
    while i < rows.len() {
        let row = rows[i];
        if !found && (!row.has_agi_cap || agi_cents <= row.agi_up_to_cents) {
            found = true;
            rate = row.rate;
        }
        i += 1;
    }
    (found, rate)
}

/// Form 2441 line 8: two-tier credit decimal rate lookup by filing status and AGI
/// (`congress.pl119-21.2025 § 70405; irs.dft.f2441.2026 p.1`).
pub fn compute_f2441_rate(
    agi_cents: i64,
    is_mfj: bool,
    tier1: &[F2441RateRow],
    mfj_tier2: &[F2441RateRow],
    other_tier2: &[F2441RateRow],
) -> ExactRate {
    let (found1, rate1) = lookup_f2441_rate(tier1, agi_cents);
    if found1 {
        rate1
    } else {
        let tier2 = if is_mfj { mfj_tier2 } else { other_tier2 };
        let (_, rate2) = lookup_f2441_rate(tier2, agi_cents);
        rate2
    }
}

/// Form 2441 line 9a: tentative credit `line 6 * line 8` rounded to whole dollars
/// (`irs.dft.f2441.2026 p.1`).
pub const fn compute_f2441_tentative_credit(l6_cents: i64, l8_rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(l6_cents, l8_rate)
}

/// Form 2441 line 10: Credit Limit Worksheet `max(0, 1040 line 18 - (Sch 3 lines 1 + 6l))`
/// (`irs.dft.i2441.2026 p.4`).
pub const fn compute_f2441_liability_limit(
    tax_1040_l18_cents: i64,
    sch3_l1_cents: i64,
    sch3_l6l_cents: i64,
) -> i64 {
    non_negative_cents(tax_1040_l18_cents - (sch3_l1_cents + sch3_l6l_cents))
}

/// Form 2441 line 11: credit after liability limit `min(line 9c, line 10)`
/// (`irs.dft.f2441.2026 p.1`).
pub const fn compute_f2441_credit_after_limit(l9c_cents: i64, l10_cents: i64) -> i64 {
    min_i64(l9c_cents, l10_cents)
}

/// End-to-end Form 2441 Part II credit computation
/// (`congress.pl119-21.2025 § 70405; congress.usc26.2026 § 21; irs.dft.f2441.2026 p.1`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f2441_credit(
    l12_cents: i64,
    l13_cents: i64,
    l31_cents: i64,
    l27_cents: i64,
    l30_cents: i64,
    l4_cents: i64,
    l5_cents: i64,
    is_mfs_not_unmarried: bool,
    is_mfj: bool,
    agi_cents: i64,
    tier1: &[F2441RateRow],
    mfj_tier2: &[F2441RateRow],
    other_tier2: &[F2441RateRow],
    l9b_cents: i64,
    tax_1040_l18_cents: i64,
    sch3_l1_cents: i64,
    sch3_l6l_cents: i64,
) -> F2441CreditResult {
    let l3_cents =
        compute_f2441_allowable_expenses(l12_cents, l13_cents, l31_cents, l27_cents, l30_cents);
    let l6_cents =
        compute_f2441_earned_income_limit(is_mfs_not_unmarried, l3_cents, l4_cents, l5_cents);
    let l8_rate = compute_f2441_rate(agi_cents, is_mfj, tier1, mfj_tier2, other_tier2);
    let l9a_cents = compute_f2441_tentative_credit(l6_cents, l8_rate);
    let l9c_cents = l9a_cents + l9b_cents;
    let l10_cents =
        compute_f2441_liability_limit(tax_1040_l18_cents, sch3_l1_cents, sch3_l6l_cents);
    let l11_cents = compute_f2441_credit_after_limit(l9c_cents, l10_cents);
    F2441CreditResult {
        l3_cents,
        l6_cents,
        l8_rate,
        l9a_cents,
        l9c_cents,
        l10_cents,
        l11_cents,
    }
}

/// Computes monthly Form 2441 earned income with student/disabled deemed income and the
/// one-spouse-per-month tie-breaker (`congress.usc26.2026 § 21(d)(2); irs.dft.i2441.2026 p.4`).
pub fn compute_f2441_monthly_earned_income(
    months: &[F2441MonthInput; 12],
    is_mfj: bool,
    is_taxpayer: bool,
    deemed_monthly_cents: i64,
) -> i64 {
    let mut total: i64 = 0;
    let mut m: usize = 0;
    while m < 12 {
        let entry = months[m];
        if !entry.is_student_or_disabled {
            total += entry.actual_cents;
        } else {
            let other_sd = is_mfj && entry.other_student_or_disabled;
            let qualifies_for_deemed = if other_sd {
                if entry.actual_cents < entry.other_actual_cents {
                    true
                } else if entry.actual_cents > entry.other_actual_cents {
                    false
                } else {
                    is_taxpayer
                }
            } else {
                true
            };
            if qualifies_for_deemed {
                total += max_i64(entry.actual_cents, deemed_monthly_cents);
            } else {
                total += entry.actual_cents;
            }
        }
        m += 1;
    }
    total
}

/// Adjusts Schedule C net profit by the deductible fraction (1/2) of self-employment tax,
/// rounded to whole dollars (`irs.dft.i2441.2026 p.4`).
pub const fn compute_f2441_se_earned_income_adj(
    se_profit_cents: i64,
    se_tax_cents: i64,
    deductible_fraction: ExactRate,
) -> i64 {
    se_profit_cents - round_dollars_cents(mul_rate_cents(se_tax_cents, deductible_fraction))
}

/// Applies annual deemed earned income floor for a student/disabled person over `0..=12` months
/// (`congress.usc26.2026 § 21(d)(2); irs.dft.i2441.2026 p.4`).
pub const fn compute_f2441_deemed_total_earned_income(
    actual_total_cents: i64,
    deemed_per_month_cents: i64,
    person_months: i64,
) -> i64 {
    let clamped = min_i64(max_i64(person_months, 0), 12);
    max_i64(actual_total_cents, deemed_per_month_cents * clamped)
}

// ============================================================================
// 2. Form 8863 — Education Credits (AOTC & LLC)
//    (congress.pl119-21.2025 § 70606; congress.usc26.2026 § 25A;
//     irs.dft.f8863.2026 pp.1-3; irs.dft.i8863.2026 pp.1-10; irs.p970.2025 pp.9-32)
// ============================================================================

/// Per-student AOTC parameters in cents and exact rational rate
/// (`congress.usc26.2026 § 25A(b); irs.dft.f8863.2026 p.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8863AotcStudentParams {
    pub max_expenses_cents: i64,
    pub full_rate_expenses_cents: i64,
    pub second_tier_rate: ExactRate,
}

/// Per-student Form 8863 Part III lines 27..=31 in cents (`irs.dft.f8863.2026 p.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8863StudentResult {
    pub l27_cents: i64,
    pub l28_cents: i64,
    pub l29_cents: i64,
    pub l30_cents: i64,
    pub l31_cents: i64,
}

/// Filing-status-specific Form 8863 Parts I & II parameters
/// (`congress.usc26.2026 § 25A(c),(d),(i); irs.dft.f8863.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8863CreditParams {
    pub magi_ceiling_cents: i64,
    pub phaseout_range_cents: i64,
    pub aotc_refundable_rate: ExactRate,
    pub llc_max_expenses_cents: i64,
    pub llc_rate: ExactRate,
}

/// Form 8863 Parts I & II summary output in cents and exact rational ratio
/// (`irs.dft.f8863.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8863CreditsResult {
    pub l4_headroom_cents: i64,
    pub l6_ratio: ExactRate,
    pub l7_allowable_aotc_cents: i64,
    pub l8_refundable_aotc_cents: i64,
    pub l9_nonrefundable_aotc_cents: i64,
    pub l11_capped_llc_expenses_cents: i64,
    pub l12_tentative_llc_cents: i64,
    pub l18_allowable_llc_cents: i64,
    pub l19_nonrefundable_total_cents: i64,
}

/// Computes adjusted qualified education expenses (AQEE) for one academic period or student:
/// `round_dollars(max(0, qee - tax_free_assistance))` (`irs.dft.i8863.2026 p.6`).
pub const fn compute_f8863_period_aqee(qee_cents: i64, assistance_cents: i64) -> i64 {
    round_dollars_cents(non_negative_cents(qee_cents - assistance_cents))
}

/// Computes Form 8863 Part III lines 27..=31 for one student:
/// AOTC `100%` of first `$2,000` + `25%` of next `$2,000`, or routes AQEE to line 31 for LLC
/// (`congress.usc26.2026 § 25A(b); irs.dft.f8863.2026 p.2`).
pub const fn compute_f8863_student(
    aqee_cents: i64,
    aotc_eligible: bool,
    to_llc: bool,
    params: F8863AotcStudentParams,
) -> F8863StudentResult {
    let l27_cents = if aotc_eligible {
        min_i64(aqee_cents, params.max_expenses_cents)
    } else {
        0
    };
    let l28_cents = non_negative_cents(l27_cents - params.full_rate_expenses_cents);
    let l29_cents = mul_rate_dollars_cents(l28_cents, params.second_tier_rate);
    let l30_cents = if l28_cents == 0 {
        l27_cents
    } else {
        params.full_rate_expenses_cents + l29_cents
    };
    let l31_cents = if to_llc { aqee_cents } else { 0 };
    F8863StudentResult {
        l27_cents,
        l28_cents,
        l29_cents,
        l30_cents,
        l31_cents,
    }
}

/// Form 8863 lines 4 and 15: remaining MAGI phaseout headroom `max(0, ceiling - magi)`
/// (`congress.usc26.2026 § 25A(d); irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_magi_headroom(magi_ceiling_cents: i64, magi_cents: i64) -> i64 {
    non_negative_cents(magi_ceiling_cents - magi_cents)
}

/// Form 8863 lines 6 and 17: MAGI phaseout ratio `round_3(headroom / range)` clamped to
/// `{0, 1}` at the bounds (`irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_phaseout_ratio(
    headroom_cents: i64,
    phaseout_range_cents: i64,
) -> ExactRate {
    if headroom_cents == 0 || phaseout_range_cents == 0 {
        ExactRate::ZERO
    } else if headroom_cents >= phaseout_range_cents {
        ExactRate::ONE
    } else {
        round_rate_places(
            normalize_rate(headroom_cents as i128, phaseout_range_cents as i128),
            3,
        )
    }
}

/// Form 8863 line 7: allowable AOTC `line 1 * line 6` rounded to whole dollars
/// (`irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_allowable_aotc(
    l1_tentative_aotc_cents: i64,
    l6_ratio: ExactRate,
) -> i64 {
    mul_rate_dollars_cents(l1_tentative_aotc_cents, l6_ratio)
}

/// Form 8863 line 8: refundable AOTC (`40%` of line 7; `0` if ineligible or under-24 restricted)
/// (`congress.usc26.2026 § 25A(i); irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_refundable_aotc(
    l7_allowable_aotc_cents: i64,
    eligibility_confirmed: bool,
    under_24_restricted: bool,
    refundable_rate: ExactRate,
) -> i64 {
    if !eligibility_confirmed || under_24_restricted {
        0
    } else {
        mul_rate_dollars_cents(l7_allowable_aotc_cents, refundable_rate)
    }
}

/// Form 8863 line 9: nonrefundable AOTC `max(0, line 7 - line 8)`
/// (`irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_nonrefundable_aotc(l7_cents: i64, l8_cents: i64) -> i64 {
    non_negative_cents(l7_cents - l8_cents)
}

/// Form 8863 line 11: capped LLC expenses `min(line 10, $10,000)`
/// (`congress.usc26.2026 § 25A(c); irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_llc_capped_expenses(
    l10_expenses_cents: i64,
    llc_max_expenses_cents: i64,
) -> i64 {
    min_i64(l10_expenses_cents, llc_max_expenses_cents)
}

/// Form 8863 line 12: tentative LLC `line 11 * 20%` rounded to whole dollars
/// (`congress.usc26.2026 § 25A(c); irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_llc_tentative(
    l11_capped_expenses_cents: i64,
    llc_rate: ExactRate,
) -> i64 {
    mul_rate_dollars_cents(l11_capped_expenses_cents, llc_rate)
}

/// Form 8863 line 18: allowable LLC `line 12 * line 17` (`0` if line 10 or line 15 is zero)
/// (`irs.dft.f8863.2026 p.1`).
pub const fn compute_f8863_llc_allowable(
    l10_expenses_cents: i64,
    l12_tentative_cents: i64,
    l15_headroom_cents: i64,
    l17_ratio: ExactRate,
) -> i64 {
    if l10_expenses_cents == 0 || l15_headroom_cents == 0 {
        0
    } else {
        mul_rate_dollars_cents(l12_tentative_cents, l17_ratio)
    }
}

/// Form 8863 line 19: Credit Limit Worksheet capping nonrefundable education credits at
/// `max(0, 1040 line 18 - prior_credits)` (`irs.dft.i8863.2026 p.6`).
pub const fn compute_f8863_nonrefundable_credit_limit(
    eligibility_confirmed: bool,
    l18_llc_cents: i64,
    l9_aotc_cents: i64,
    tax_1040_l18_cents: i64,
    prior_credits_cents: i64,
) -> i64 {
    if !eligibility_confirmed {
        0
    } else {
        let total_tentative = l18_llc_cents + l9_aotc_cents;
        let limit = non_negative_cents(tax_1040_l18_cents - prior_credits_cents);
        min_i64(total_tentative, limit)
    }
}

/// End-to-end Form 8863 Parts I & II computation
/// (`congress.usc26.2026 § 25A; irs.dft.f8863.2026 p.1`).
#[allow(clippy::too_many_arguments)]
pub const fn compute_f8863_credits(
    l1_tentative_aotc_cents: i64,
    l10_llc_expenses_cents: i64,
    magi_cents: i64,
    eligibility_confirmed: bool,
    under_24_restricted: bool,
    tax_1040_l18_cents: i64,
    prior_credits_cents: i64,
    params: F8863CreditParams,
) -> F8863CreditsResult {
    let l4_headroom_cents = compute_f8863_magi_headroom(params.magi_ceiling_cents, magi_cents);
    let l6_ratio = compute_f8863_phaseout_ratio(l4_headroom_cents, params.phaseout_range_cents);
    let l7_allowable_aotc_cents = compute_f8863_allowable_aotc(l1_tentative_aotc_cents, l6_ratio);
    let l8_refundable_aotc_cents = compute_f8863_refundable_aotc(
        l7_allowable_aotc_cents,
        eligibility_confirmed,
        under_24_restricted,
        params.aotc_refundable_rate,
    );
    let l9_nonrefundable_aotc_cents =
        compute_f8863_nonrefundable_aotc(l7_allowable_aotc_cents, l8_refundable_aotc_cents);
    let l11_capped_llc_expenses_cents =
        compute_f8863_llc_capped_expenses(l10_llc_expenses_cents, params.llc_max_expenses_cents);
    let l12_tentative_llc_cents =
        compute_f8863_llc_tentative(l11_capped_llc_expenses_cents, params.llc_rate);
    let l18_allowable_llc_cents = compute_f8863_llc_allowable(
        l10_llc_expenses_cents,
        l12_tentative_llc_cents,
        l4_headroom_cents,
        l6_ratio,
    );
    let l19_nonrefundable_total_cents = compute_f8863_nonrefundable_credit_limit(
        eligibility_confirmed,
        l18_allowable_llc_cents,
        l9_nonrefundable_aotc_cents,
        tax_1040_l18_cents,
        prior_credits_cents,
    );
    F8863CreditsResult {
        l4_headroom_cents,
        l6_ratio,
        l7_allowable_aotc_cents,
        l8_refundable_aotc_cents,
        l9_nonrefundable_aotc_cents,
        l11_capped_llc_expenses_cents,
        l12_tentative_llc_cents,
        l18_allowable_llc_cents,
        l19_nonrefundable_total_cents,
    }
}

// ============================================================================
// 3. Form 8615 — Tax for Certain Children Who Have Unearned Income (Kiddie Tax)
//    (congress.usc26.2026 § 1(g); irs.rp-25-32.2025 § 4.02, p. 12;
//     irs.dft.f8615.2026 pp. 1-2; irs.dft.i8615.2026 pp. 1-7)
// ============================================================================

/// Form 8615 Part I (Net Unearned Income) lines 1..=5 in cents (`irs.dft.f8615.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8615Part1Result {
    pub l1_cents: i64,
    pub l2_cents: i64,
    pub l3_cents: i64,
    pub l4_cents: i64,
    pub l5_cents: i64,
}

/// Form 8615 Parts II & III allocable parental tax and final tax lines in cents and exact ratio
/// (`congress.usc26.2026 § 1(g)(3); irs.dft.f8615.2026 pp.1-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8615AllocResult {
    pub l11_cents: i64,
    pub l12a_cents: i64,
    pub l12b_ratio: ExactRate,
    pub l13_cents: i64,
    pub l16_cents: i64,
    pub l18_cents: i64,
}

/// Child's earned income for Form 8615: `max(0, 1040 line 1z + max(0, Sch C net profit))`
/// (`irs.dft.i8615.2026 p.2`).
pub const fn compute_f8615_earned_income(f1040_l1z_cents: i64, schc_net_profit_cents: i64) -> i64 {
    non_negative_cents(f1040_l1z_cents + non_negative_cents(schc_net_profit_cents))
}

/// Child's unearned income for Form 8615 line 1 when not overridden:
/// `max(0, 1040 line 9 + Form 2555 excluded - max(0, earned) - Sch 1 line 18)`
/// (`irs.dft.i8615.2026 p.3`).
pub const fn compute_f8615_unearned_income(
    f1040_l9_cents: i64,
    f2555_excluded_cents: i64,
    earned_cents: i64,
    sch1_l18_cents: i64,
) -> i64 {
    non_negative_cents(
        f1040_l9_cents + f2555_excluded_cents - non_negative_cents(earned_cents) - sch1_l18_cents,
    )
}

/// Tests `earned * 2 <= max(0, total_support)` without `i64` overflow
/// (`congress.usc26.2026 § 1(g)(2)(A); irs.dft.i8615.2026 p.2`).
pub const fn is_f8615_earned_at_most_half_support(
    earned_cents: i64,
    total_support_cents: i64,
) -> bool {
    ((earned_cents as i128) * 2) <= (non_negative_cents(total_support_cents) as i128)
}

/// Computes Form 8615 Part I lines 1..=5, including the itemized directly-connected alternative
/// on line 2 (`congress.usc26.2026 § 1(g)(4); irs.rp-25-32.2025 § 4.02; irs.dft.f8615.2026 p.1`).
pub const fn compute_f8615_part1(
    unearned_cents: i64,
    itemizes: bool,
    directly_connected_itemized_cents: i64,
    child_taxable_income_cents: i64,
    unearned_threshold_cents: i64,
    dep_min_std_deduction_cents: i64,
) -> F8615Part1Result {
    let l1_cents = non_negative_cents(unearned_cents);
    let l2_cents = if itemizes {
        max_i64(
            unearned_threshold_cents,
            dep_min_std_deduction_cents + non_negative_cents(directly_connected_itemized_cents),
        )
    } else {
        unearned_threshold_cents
    };
    let l3_cents = non_negative_cents(l1_cents - l2_cents);
    let l4_cents = non_negative_cents(child_taxable_income_cents);
    let l5_cents = min_i64(l3_cents, l4_cents);
    F8615Part1Result {
        l1_cents,
        l2_cents,
        l3_cents,
        l4_cents,
        l5_cents,
    }
}

/// Form 8615 line 8: combined taxable income `line 5 + max(0, parent TI) + max(0, sibling line 5)`
/// (`irs.dft.f8615.2026 p.1`).
pub const fn compute_f8615_combined_taxable_income(
    l5_cents: i64,
    parent_ti_cents: i64,
    sibling_l5_cents: i64,
) -> i64 {
    l5_cents + non_negative_cents(parent_ti_cents) + non_negative_cents(sibling_l5_cents)
}

/// Form 8615 line 14: child's non-kiddie taxable income `max(0, line 4 - line 5)`
/// (`irs.dft.f8615.2026 p.2`).
pub const fn compute_f8615_child_non_kiddie_income(l4_cents: i64, l5_cents: i64) -> i64 {
    non_negative_cents(l4_cents - l5_cents)
}

/// Computes Form 8615 allocable parental tax and sibling proration (lines 11, 12a, 12b, 13, 16, 18)
/// (`congress.usc26.2026 § 1(g)(3)(B); irs.dft.f8615.2026 pp.1-2`).
pub const fn compute_f8615_allocable_tax(
    l5_cents: i64,
    l7_sibling_cents: i64,
    l9_combined_tax_cents: i64,
    l10_parent_tax_cents: i64,
    l15_child_rem_tax_cents: i64,
    l17_child_total_tax_cents: i64,
) -> F8615AllocResult {
    let l11_cents = non_negative_cents(l9_combined_tax_cents - l10_parent_tax_cents);
    let l12a_cents = l5_cents + l7_sibling_cents;
    let l12b_ratio;
    let l13_cents;
    if l7_sibling_cents <= 0 {
        l12b_ratio = ExactRate::ONE;
        l13_cents = l11_cents;
    } else {
        l12b_ratio = if l12a_cents == 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate(l5_cents as i128, l12a_cents as i128),
                4,
            ))
        };
        l13_cents = mul_rate_dollars_cents(l11_cents, l12b_ratio);
    }
    let l16_cents = l13_cents + l15_child_rem_tax_cents;
    let l18_cents = max_i64(l16_cents, l17_child_total_tax_cents);
    F8615AllocResult {
        l11_cents,
        l12a_cents,
        l12b_ratio,
        l13_cents,
        l16_cents,
        l18_cents,
    }
}

// ============================================================================
// 4. Form 8814 — Parents' Election To Report Child's Interest and Dividends
//    (congress.usc26.2026 § 1(g)(7); irs.rp-25-32.2025 § 4.02, p. 12;
//     irs.dft.f8814.2026 pp. 1-2; irs.dft.i8814.2026 pp. 2-5)
// ============================================================================

/// Parameters for Form 8814 child income and 10% bracket tax cap
/// (`congress.usc26.2026 § 1(g)(7)(B); irs.rp-25-32.2025 § 4.02, p. 12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8814ParamsKernel {
    pub unearned_threshold_cents: i64,
    pub base_amount_cents: i64,
    pub max_tax_per_child_cents: i64,
    pub gross_income_ceiling_cents: i64,
    pub child_rate: ExactRate,
}

/// Raw income inputs for one electing child on Form 8814 in cents (`irs.dft.f8814.2026 p.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8814ChildInput {
    pub l1a_taxable_interest_cents: i64,
    pub l2a_ordinary_dividends_cents: i64,
    pub l2b_qualified_dividends_cents: i64,
    pub l3_cap_gain_dist_cents: i64,
    pub alaska_pfd_cents: i64,
}

/// Computed lines 4..=15, NIIT-adjusted line 12, and validation flags for one child on Form 8814
/// (`irs.dft.f8814.2026 pp.1-2; irs.dft.i8814.2026 pp.2-5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8814ChildResult {
    pub l4_cents: i64,
    pub l5_cents: i64,
    pub l6_cents: i64,
    pub l7_ratio: ExactRate,
    pub l8_ratio: ExactRate,
    pub l9_cents: i64,
    pub l10_cents: i64,
    pub l11_cents: i64,
    pub l12_cents: i64,
    pub l12_nii_cents: i64,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l15_cents: i64,
    pub exceeds_gross_ceiling: bool,
    pub qual_div_exceeds_ord: bool,
}

/// Computes Form 8814 Part I allocation ratios, parent-reportable income, Alaska PFD NIIT
/// adjustment, and Part II 10% bracket tax cap for one child
/// (`congress.usc26.2026 § 1(g)(7); irs.rp-25-32.2025 § 4.02; irs.dft.f8814.2026 pp.1-2`).
pub const fn compute_f8814_child(
    input: F8814ChildInput,
    params: F8814ParamsKernel,
) -> F8814ChildResult {
    let l1a = non_negative_cents(input.l1a_taxable_interest_cents);
    let l2a = non_negative_cents(input.l2a_ordinary_dividends_cents);
    let l2b = non_negative_cents(input.l2b_qualified_dividends_cents);
    let l3 = non_negative_cents(input.l3_cap_gain_dist_cents);
    let apfd = non_negative_cents(input.alaska_pfd_cents);

    let l4_cents = l1a + l2a + l3;
    let exceeds_gross_ceiling = l4_cents >= params.gross_income_ceiling_cents;
    let qual_div_exceeds_ord = l2b > l2a;

    let l5_cents = params.base_amount_cents;
    let l6_cents = non_negative_cents(l4_cents - l5_cents);

    let l7_ratio;
    let l8_ratio;
    let l9_cents;
    let l10_cents;
    let l11_cents;
    let l12_cents;
    if l6_cents == 0 || (l2b == 0 && l3 == 0) {
        l7_ratio = ExactRate::ZERO;
        l8_ratio = ExactRate::ZERO;
        l9_cents = 0;
        l10_cents = 0;
        l11_cents = 0;
        l12_cents = l6_cents;
    } else {
        l7_ratio = if l4_cents == 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate(l2b as i128, l4_cents as i128),
                4,
            ))
        };
        l8_ratio = if l4_cents == 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate(l3 as i128, l4_cents as i128),
                4,
            ))
        };
        l9_cents = mul_rate_dollars_cents(l6_cents, l7_ratio);
        l10_cents = mul_rate_dollars_cents(l6_cents, l8_ratio);
        l11_cents = l9_cents + l10_cents;
        l12_cents = non_negative_cents(l6_cents - l11_cents);
    }

    let l12_nii_cents = if l12_cents <= 0 || apfd <= 0 {
        l12_cents
    } else {
        let ord_non_qual = non_negative_cents(l2a - l2b);
        let non_pref = l1a + ord_non_qual;
        let capped_apfd = min_i64(apfd, ord_non_qual);
        if non_pref <= 0 || capped_apfd <= 0 {
            l12_cents
        } else {
            let apfd_ratio = clamp_unit_rate(normalize_rate(capped_apfd as i128, non_pref as i128));
            non_negative_cents(l12_cents - mul_rate_dollars_cents(l12_cents, apfd_ratio))
        }
    };

    let l13_cents = params.unearned_threshold_cents;
    let l14_cents = non_negative_cents(l4_cents - l13_cents);
    let l15_cents = if l14_cents >= params.unearned_threshold_cents {
        params.max_tax_per_child_cents
    } else {
        min_i64(
            mul_rate_dollars_cents(l14_cents, params.child_rate),
            params.max_tax_per_child_cents,
        )
    };

    F8814ChildResult {
        l4_cents,
        l5_cents,
        l6_cents,
        l7_ratio,
        l8_ratio,
        l9_cents,
        l10_cents,
        l11_cents,
        l12_cents,
        l12_nii_cents,
        l13_cents,
        l14_cents,
        l15_cents,
        exceeds_gross_ceiling,
        qual_div_exceeds_ord,
    }
}

// ============================================================================
// 5. Form 8283 — Noncash Charitable Contributions
//    (congress.usc26.2026 § 170(e), (f)(8), (f)(11), (f)(12), (f)(16);
//     irs.f8283.2025 pp. 1-2; irs.i8283.2025 pp. 1-12; irs.p526.2025 pp. 11-12, 19-20, 25, 30-34)
// ============================================================================

/// Form 8283 Section A Line 1 column waiver flags for columns (e), (f), and (g)
/// (`irs.i8283.2025 p. 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8283SectionAWaivers {
    pub cols_efg_waived: bool,
    pub col_e_waived: bool,
    pub col_f_waived: bool,
    pub col_g_waived: bool,
}

/// Converts a proleptic Gregorian calendar date `(year, month, day)` to days since `1970-01-01`
/// (Howard Hinnant civil-from-days inverse) for Form 8283 60-day appraisal window checks
/// (`irs.i8283.2025 p. 10; congress.usc26.2026 § 170(f)(11)`).
pub const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let mut y = year as i64;
    let m = month as i64;
    let d = day as i64;
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * m_adj + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Returns `true` if the qualified appraisal signing/valuation date is more than `max_days_before`
/// (60) days before the contribution receipt date (`irs.i8283.2025 p. 10`).
pub const fn is_f8283_appraisal_too_early(
    contrib_year: i32,
    contrib_month: u8,
    contrib_day: u8,
    signed_year: i32,
    signed_month: u8,
    signed_day: u8,
    max_days_before: i64,
) -> bool {
    let days_before = days_from_civil(contrib_year, contrib_month, contrib_day)
        - days_from_civil(signed_year, signed_month, signed_day);
    days_before > max_days_before
}

/// Returns `true` when the month delta between acquisition and contribution strictly exceeds
/// `long_term_holding_months` (12) (`congress.usc26.2026 § 170(e)(1); irs.p526.2025 p. 19`).
pub const fn is_f8283_held_over_months(
    acquired_year: i32,
    acquired_month: i32,
    contrib_year: i32,
    contrib_month: i32,
    long_term_holding_months: i32,
) -> bool {
    let months = (contrib_year - acquired_year) * 12 + (contrib_month - acquired_month);
    months > long_term_holding_months
}

/// Computes noncash property unrealized gain `max(0, max(0, fmv) - max(0, basis))`
/// (`congress.usc26.2026 § 170(e)(1)`).
pub const fn compute_f8283_unrealized_gain(fmv_cents: i64, basis_cents: i64) -> i64 {
    non_negative_cents(non_negative_cents(fmv_cents) - non_negative_cents(basis_cents))
}

/// Returns `true` when a noncash item or similar-item group exceeds the Section B appraisal
/// threshold (`$5,000`) and is neither a publicly traded security nor a gross-proceeds-limited
/// vehicle (`congress.usc26.2026 § 170(f)(11)(C); irs.i8283.2025 pp. 2-3`).
pub const fn requires_f8283_section_b_by_value(
    is_publicly_traded_security: bool,
    vehicle_section_a_exempt: bool,
    group_fmv_cents: i64,
    appraisal_threshold_cents: i64,
) -> bool {
    !is_publicly_traded_security
        && !vehicle_section_a_exempt
        && group_fmv_cents > appraisal_threshold_cents
}

/// Computes Form 8283 Section A effective claimed FMV, capping at donor basis when short-term,
/// `ordinary_first`, or `capital_gain_first` with the 50% basis election (when basis > 0 is given)
/// (`congress.usc26.2026 § 170(e)(1), (b)(1)(C)(iii); irs.i8283.2025 p. 5`).
pub const fn compute_f8283_section_a_effective_fmv(
    raw_fmv_cents: i64,
    basis_cents: i64,
    held_over_12: bool,
    is_ordinary_first: bool,
    is_capital_gain_first: bool,
    elects_50pct_basis: bool,
) -> i64 {
    let raw_fmv = non_negative_cents(raw_fmv_cents);
    let basis = non_negative_cents(basis_cents);
    let basis_pos = crate::penalties_and_intake::is_positive_cents(basis);
    let cap_basis =
        (!held_over_12 || is_ordinary_first || (is_capital_gain_first && elects_50pct_basis))
            && basis_pos;
    if cap_basis && raw_fmv > basis {
        basis
    } else {
        raw_fmv
    }
}

/// Computes Form 8283 Section A column (e)-(g) waiver flags (`irs.i8283.2025 p. 5`).
pub const fn compute_f8283_section_a_waivers(
    group_fmv_cents: i64,
    form8283_threshold_cents: i64,
    is_publicly_traded_security: bool,
    held_over_12: bool,
    elects_50pct_basis: bool,
) -> F8283SectionAWaivers {
    let cols_efg_waived = group_fmv_cents <= form8283_threshold_cents;
    let col_e_waived = cols_efg_waived || (is_publicly_traded_security && !held_over_12);
    let col_f_waived = cols_efg_waived;
    let col_g_waived =
        cols_efg_waived || (is_publicly_traded_security && held_over_12 && !elects_50pct_basis);
    F8283SectionAWaivers {
        cols_efg_waived,
        col_e_waived,
        col_f_waived,
        col_g_waived,
    }
}

/// Computes Form 8283 Section B pre-AGI-limit deductible claim, capping at `min(fmv, basis)`
/// for short-term, ordinary-income, unrelated-use tangible personal property, or 50% basis
/// election (`congress.usc26.2026 § 170(e)(1)(A),(B)(i); irs.p526.2025 pp. 19-20`).
#[allow(clippy::too_many_arguments)]
pub const fn compute_f8283_section_b_deductible_claim(
    appraised_fmv_cents: i64,
    basis_cents: i64,
    held_over_12: bool,
    is_ordinary_first: bool,
    is_capital_gain_first: bool,
    is_tangible_personal_property: bool,
    unrelated_use: bool,
    elects_50pct_basis: bool,
) -> i64 {
    let fmv = non_negative_cents(appraised_fmv_cents);
    let basis = non_negative_cents(basis_cents);
    let cap_to_basis = !held_over_12
        || is_ordinary_first
        || (is_tangible_personal_property && unrelated_use)
        || (is_capital_gain_first && elects_50pct_basis);
    if cap_to_basis {
        min_i64(fmv, basis)
    } else {
        fmv
    }
}

/// Returns `true` when Form 8283 must be attached to the return (`irs.i8283.2025 pp. 1, 12`).
pub const fn is_f8283_required(
    noncash_before_limits_cents: i64,
    raw_over_500_claim_cents: i64,
    threshold_cents: i64,
    section_b_required: bool,
    has_noncash_carryover: bool,
    noncash_carry_cents: i64,
) -> bool {
    noncash_before_limits_cents > threshold_cents
        || raw_over_500_claim_cents > threshold_cents
        || section_b_required
        || has_noncash_carryover
        || noncash_carry_cents > 0
}

// ============================================================================
// 6. Schedule H — Household Employment Taxes
//    (congress.usc26.2026 §§ 3101, 3111, 3121(a)(7), 3301, 3306;
//     irs.dft.f1040sh.2026 pp. 1-2; irs.dft.i1040sh.2026 pp. 1-10;
//     irs.p926.2026 pp. 1-9; irs.p15.2026 p. 2)
// ============================================================================

/// Statutory SS/Medicare and FUTA exemption flags for one household employee
/// (`congress.usc26.2026 §§ 3121(b)(3),(b)(21), 3306(c)(5); irs.p926.2026 pp. 4-5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchHEmployeeExemption {
    pub ss_med_exempt: bool,
    pub futa_exempt: bool,
}

/// Per-employee Schedule H inputs after fringe-benefit adjustment and exemption resolution
/// (`irs.dft.f1040sh.2026 pp. 1-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchHEmployeeInput {
    pub cash_wages_cents: i64,
    pub fit_withheld_cents: i64,
    pub ss_med_exempt: bool,
    pub futa_exempt: bool,
}

/// Schedule H statutory thresholds, wage bases, and tax rates
/// (`irs.dft.f1040sh.2026 pp. 1-2; irs.p926.2026 pp. 1-9; irs.p15.2026 p. 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchHParamsKernel {
    pub cash_wage_threshold_cents: i64,
    pub ss_wage_base_cents: i64,
    pub ss_rate: ExactRate,
    pub medicare_rate: ExactRate,
    pub addl_medicare_threshold_cents: i64,
    pub addl_medicare_rate: ExactRate,
    pub futa_quarterly_threshold_cents: i64,
    pub futa_wage_base_cents: i64,
    pub futa_net_rate: ExactRate,
}

/// Schedule H owner-level gates and lines 1..=8, 15, 16, 25, 26 in cents
/// (`irs.dft.f1040sh.2026 pp. 1-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchHOwnerResult {
    pub line_a: bool,
    pub line_b: bool,
    pub line_c: bool,
    pub l1_cents: i64,
    pub l2_cents: i64,
    pub l3_cents: i64,
    pub l4_cents: i64,
    pub l5_cents: i64,
    pub l6_cents: i64,
    pub l7_cents: i64,
    pub l8_cents: i64,
    pub l15_cents: i64,
    pub l16_cents: i64,
    pub l25_cents: i64,
    pub l26_cents: i64,
}

/// Adjusts household employee cash wages for qualified transit/parking fringe benefit limits
/// (`congress.usc26.2026 § 132(f); irs.p926.2026 p. 6; irs.p15.2026 p. 2`).
pub const fn compute_schh_employee_cash_wages(
    raw_cash_cents: i64,
    months_worked: i64,
    transit_parking_monthly_limit_cents: i64,
    transit_cents: i64,
    parking_cents: i64,
    benefits_included_in_cash_wages: bool,
) -> i64 {
    let raw_cash = non_negative_cents(raw_cash_cents);
    let months = max_i64(months_worked, 1);
    let limit_total = transit_parking_monthly_limit_cents * months;
    let transit = non_negative_cents(transit_cents);
    let parking = non_negative_cents(parking_cents);
    if benefits_included_in_cash_wages {
        let excludable = min_i64(transit, limit_total) + min_i64(parking, limit_total);
        non_negative_cents(raw_cash - excludable)
    } else {
        let taxable_excess =
            non_negative_cents(transit - limit_total) + non_negative_cents(parking - limit_total);
        raw_cash + taxable_excess
    }
}

/// Determines Social Security/Medicare and FUTA exemption flags for a household employee
/// (`congress.usc26.2026 §§ 3121(b)(3),(b)(21), 3306(c)(5); irs.p926.2026 pp. 4-5`).
pub const fn compute_schh_employee_exemptions(
    is_spouse: bool,
    is_child_under_21: bool,
    is_parent: bool,
    parent_exception: bool,
    is_under_18: bool,
    principal_occupation_household: bool,
) -> SchHEmployeeExemption {
    let ss_med_exempt = is_spouse
        || is_child_under_21
        || (is_parent && !parent_exception)
        || (is_under_18 && !principal_occupation_household);
    let futa_exempt = is_spouse || is_child_under_21 || is_parent;
    SchHEmployeeExemption {
        ss_med_exempt,
        futa_exempt,
    }
}

/// Computes Schedule H Social Security, Medicare, Additional Medicare withholding, FIT withheld,
/// FUTA taxable wages, net FUTA tax, and total household employment tax for one employer
/// (`congress.usc26.2026 §§ 3101, 3111, 3121(a)(7), 3301, 3306; irs.dft.f1040sh.2026 pp. 1-2`).
pub fn compute_schh_owner(
    employees: &[SchHEmployeeInput],
    quarterly_futa_wages_cents: &[i64],
    futa_flag_override: bool,
    l10: bool,
    l11: bool,
    l12: bool,
    params: SchHParamsKernel,
) -> SchHOwnerResult {
    let mut line_a = false;
    let mut l1_cents: i64 = 0;
    let mut l3_cents: i64 = 0;
    let mut l5_cents: i64 = 0;
    let mut l7_cents: i64 = 0;
    let mut futa_wages_sum: i64 = 0;

    let mut i: usize = 0;
    while i < employees.len() {
        let e = employees[i];
        l7_cents += e.fit_withheld_cents;
        if !e.ss_med_exempt && e.cash_wages_cents >= params.cash_wage_threshold_cents {
            line_a = true;
            l1_cents += min_i64(e.cash_wages_cents, params.ss_wage_base_cents);
            l3_cents += e.cash_wages_cents;
            l5_cents +=
                non_negative_cents(e.cash_wages_cents - params.addl_medicare_threshold_cents);
        }
        if !e.futa_exempt {
            futa_wages_sum += min_i64(e.cash_wages_cents, params.futa_wage_base_cents);
        }
        i += 1;
    }

    let line_b = l7_cents > 0;

    let mut any_q_threshold = false;
    let mut q: usize = 0;
    while q < quarterly_futa_wages_cents.len() {
        if quarterly_futa_wages_cents[q] >= params.futa_quarterly_threshold_cents {
            any_q_threshold = true;
        }
        q += 1;
    }
    let line_c = any_q_threshold || futa_flag_override;

    let l2_cents = mul_rate_dollars_cents(l1_cents, params.ss_rate);
    let l4_cents = mul_rate_dollars_cents(l3_cents, params.medicare_rate);
    let l6_cents = mul_rate_dollars_cents(l5_cents, params.addl_medicare_rate);
    let l8_cents = l2_cents + l4_cents + l6_cents + l7_cents;

    let l15_cents = if line_c { futa_wages_sum } else { 0 };
    let l16_cents = if line_c && l10 && l11 && l12 {
        mul_rate_dollars_cents(l15_cents, params.futa_net_rate)
    } else {
        0
    };

    let l25_cents = if line_c && !line_a && !line_b {
        0
    } else {
        l8_cents
    };
    let l26_cents = if line_c {
        l25_cents + l16_cents
    } else {
        l25_cents
    };

    SchHOwnerResult {
        line_a,
        line_b,
        line_c,
        l1_cents,
        l2_cents,
        l3_cents,
        l4_cents,
        l5_cents,
        l6_cents,
        l7_cents,
        l8_cents,
        l15_cents,
        l16_cents,
        l25_cents,
        l26_cents,
    }
}

/// Combines taxpayer and spouse Schedule H totals for Schedule 2 line 17a
/// (`irs.dft.f1040s2.2026 Line 17a`).
pub const fn compute_schh_combined_total(
    tp_l9: bool,
    tp_l8_cents: i64,
    tp_l26_cents: i64,
    sp_l9: bool,
    sp_l8_cents: i64,
    sp_l26_cents: i64,
) -> i64 {
    let tp = if tp_l9 { tp_l26_cents } else { tp_l8_cents };
    let sp = if sp_l9 { sp_l26_cents } else { sp_l8_cents };
    tp + sp
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn f2441_limits_dcb_rates_and_monthly_deemed() {
        assert_eq!(compute_f2441_expense_limit(0, d(3_000), d(6_000)), 0);
        assert_eq!(compute_f2441_expense_limit(1, d(3_000), d(6_000)), d(3_000));
        assert_eq!(compute_f2441_expense_limit(2, d(3_000), d(6_000)), d(6_000));
        assert_eq!(
            compute_f2441_deemed_monthly_income(1, d(250), d(500)),
            d(250)
        );
        assert_eq!(
            compute_f2441_deemed_monthly_income(3, d(250), d(500)),
            d(500)
        );

        let dcb = compute_f2441_dcb_part3(
            d(7_500),
            0,
            0,
            d(8_000),
            d(60_000),
            d(40_000),
            false,
            d(3_750),
            d(7_500),
            None,
            0,
            2,
            d(3_000),
            d(6_000),
            d(8_000),
        );
        assert_eq!(dcb.l21_cents, d(7_500));
        assert_eq!(dcb.l25_cents, d(7_500));
        assert_eq!(dcb.l26_cents, 0);
        assert_eq!(dcb.l29_cents, 0);
        assert_eq!(dcb.l31_cents, 0);

        let dcb_mfs = compute_f2441_dcb_part3(
            d(5_000),
            0,
            0,
            d(5_000),
            d(50_000),
            d(50_000),
            true,
            d(3_750),
            d(7_500),
            Some(d(4_000)),
            0,
            2,
            d(3_000),
            d(6_000),
            d(5_000),
        );
        assert_eq!(dcb_mfs.l21_cents, d(3_750));
        assert_eq!(dcb_mfs.l25_cents, d(3_750));
        assert_eq!(dcb_mfs.l26_cents, d(1_250));
        assert_eq!(dcb_mfs.l29_cents, d(2_250));
        assert_eq!(dcb_mfs.l31_cents, d(2_250));

        let tier1 = [
            F2441RateRow {
                has_agi_cap: true,
                agi_up_to_cents: d(15_000),
                rate: normalize_rate(50, 100),
            },
            F2441RateRow {
                has_agi_cap: true,
                agi_up_to_cents: d(45_000),
                rate: normalize_rate(35, 100),
            },
        ];
        let mfj_t2 = [F2441RateRow {
            has_agi_cap: false,
            agi_up_to_cents: 0,
            rate: normalize_rate(20, 100),
        }];
        let oth_t2 = [F2441RateRow {
            has_agi_cap: false,
            agi_up_to_cents: 0,
            rate: normalize_rate(20, 100),
        }];
        let credit = compute_f2441_credit(
            0,
            0,
            0,
            d(6_000),
            d(5_000),
            d(40_000),
            d(40_000),
            false,
            true,
            d(40_000),
            &tier1,
            &mfj_t2,
            &oth_t2,
            0,
            d(1_000),
            d(100),
            0,
        );
        assert_eq!(credit.l3_cents, d(5_000));
        assert_eq!(credit.l6_cents, d(5_000));
        assert_eq!(credit.l8_rate, normalize_rate(35, 100));
        assert_eq!(credit.l9a_cents, d(1_750));
        assert_eq!(credit.l10_cents, d(900));
        assert_eq!(credit.l11_cents, d(900));

        // Tie-breaker: both student/disabled with equal actual earnings -> taxpayer gets deemed
        let mut months = [F2441MonthInput {
            actual_cents: 0,
            is_student_or_disabled: false,
            other_actual_cents: 0,
            other_student_or_disabled: false,
        }; 12];
        months[0] = F2441MonthInput {
            actual_cents: d(100),
            is_student_or_disabled: true,
            other_actual_cents: d(100),
            other_student_or_disabled: true,
        };
        assert_eq!(
            compute_f2441_monthly_earned_income(&months, true, true, d(500)),
            d(500)
        );
        assert_eq!(
            compute_f2441_monthly_earned_income(&months, true, false, d(500)),
            d(100)
        );
        assert_eq!(
            compute_f2441_se_earned_income_adj(d(10_000), 141_296, normalize_rate(1, 2)),
            d(9_294)
        );
        assert_eq!(
            compute_f2441_deemed_total_earned_income(0, d(500), 14),
            d(6_000)
        );
    }

    #[test]
    fn f8863_aotc_llc_and_phaseout() {
        let sp = F8863AotcStudentParams {
            max_expenses_cents: d(4_000),
            full_rate_expenses_cents: d(2_000),
            second_tier_rate: normalize_rate(25, 100),
        };
        let s = compute_f8863_student(d(5_000), true, false, sp);
        assert_eq!(s.l27_cents, d(4_000));
        assert_eq!(s.l28_cents, d(2_000));
        assert_eq!(s.l29_cents, d(500));
        assert_eq!(s.l30_cents, d(2_500));
        assert_eq!(s.l31_cents, 0);

        let s_llc = compute_f8863_student(d(12_000), false, true, sp);
        assert_eq!(s_llc.l30_cents, 0);
        assert_eq!(s_llc.l31_cents, d(12_000));

        let cp = F8863CreditParams {
            magi_ceiling_cents: d(90_000),
            phaseout_range_cents: d(10_000),
            aotc_refundable_rate: normalize_rate(40, 100),
            llc_max_expenses_cents: d(10_000),
            llc_rate: normalize_rate(20, 100),
        };
        let res =
            compute_f8863_credits(d(2_500), d(12_000), d(83_333), true, false, d(2_000), 0, cp);
        assert_eq!(res.l4_headroom_cents, d(6_667));
        assert_eq!(res.l6_ratio, normalize_rate(667, 1_000));
        assert_eq!(res.l7_allowable_aotc_cents, d(1_668));
        assert_eq!(res.l8_refundable_aotc_cents, d(667));
        assert_eq!(res.l9_nonrefundable_aotc_cents, d(1_001));
        assert_eq!(res.l11_capped_llc_expenses_cents, d(10_000));
        assert_eq!(res.l12_tentative_llc_cents, d(2_000));
        assert_eq!(res.l18_allowable_llc_cents, d(1_334));
        assert_eq!(res.l19_nonrefundable_total_cents, d(2_000));

        let restricted =
            compute_f8863_refundable_aotc(d(2_500), true, true, normalize_rate(40, 100));
        assert_eq!(restricted, 0);
    }

    #[test]
    fn f8615_kiddie_tax_and_sibling_proration() {
        let p1 = compute_f8615_part1(d(10_000), false, 0, d(8_650), d(2_700), d(1_350));
        assert_eq!(p1.l2_cents, d(2_700));
        assert_eq!(p1.l3_cents, d(7_300));
        assert_eq!(p1.l5_cents, d(7_300));

        let p1_item = compute_f8615_part1(d(10_000), true, d(2_000), d(8_000), d(2_700), d(1_350));
        assert_eq!(p1_item.l2_cents, d(3_350));
        assert_eq!(p1_item.l3_cents, d(6_650));

        let single = compute_f8615_allocable_tax(d(5_000), 0, d(12_000), d(10_800), d(100), d(600));
        assert_eq!(single.l11_cents, d(1_200));
        assert_eq!(single.l12b_ratio, ExactRate::ONE);
        assert_eq!(single.l13_cents, d(1_200));
        assert_eq!(single.l18_cents, d(1_300));

        let sib =
            compute_f8615_allocable_tax(d(3_000), d(6_000), d(15_000), d(12_000), d(200), d(500));
        assert_eq!(sib.l12a_cents, d(9_000));
        assert_eq!(sib.l12b_ratio, normalize_rate(3333, 10_000));
        assert_eq!(sib.l13_cents, d(1_000));
        assert_eq!(sib.l16_cents, d(1_200));
        assert_eq!(sib.l18_cents, d(1_200));

        assert!(is_f8615_earned_at_most_half_support(d(5_000), d(10_000)));
        assert!(!is_f8615_earned_at_most_half_support(d(5_001), d(10_000)));
    }

    #[test]
    fn f8814_child_allocation_alaska_pfd_and_tax_cap() {
        let params = F8814ParamsKernel {
            unearned_threshold_cents: d(1_350),
            base_amount_cents: d(2_700),
            max_tax_per_child_cents: d(135),
            gross_income_ceiling_cents: d(13_500),
            child_rate: normalize_rate(10, 100),
        };
        let r = compute_f8814_child(
            F8814ChildInput {
                l1a_taxable_interest_cents: d(1_000),
                l2a_ordinary_dividends_cents: d(4_000),
                l2b_qualified_dividends_cents: d(3_000),
                l3_cap_gain_dist_cents: d(2_000),
                alaska_pfd_cents: d(1_000),
            },
            params,
        );
        assert_eq!(r.l4_cents, d(7_000));
        assert!(!r.exceeds_gross_ceiling);
        assert!(!r.qual_div_exceeds_ord);
        assert_eq!(r.l6_cents, d(4_300));
        assert_eq!(r.l7_ratio, normalize_rate(4286, 10_000));
        assert_eq!(r.l8_ratio, normalize_rate(2857, 10_000));
        assert_eq!(r.l9_cents, d(1_843));
        assert_eq!(r.l10_cents, d(1_229));
        assert_eq!(r.l11_cents, d(3_072));
        assert_eq!(r.l12_cents, d(1_228));
        // non_pref = 1000 + (4000 - 3000) = 2000; capped_apfd = min(1000, 1000) = 1000 -> 50% excluded
        assert_eq!(r.l12_nii_cents, d(614));
        assert_eq!(r.l13_cents, d(1_350));
        assert_eq!(r.l14_cents, d(5_650));
        assert_eq!(r.l15_cents, d(135));

        let low = compute_f8814_child(
            F8814ChildInput {
                l1a_taxable_interest_cents: d(2_000),
                l2a_ordinary_dividends_cents: 0,
                l2b_qualified_dividends_cents: 0,
                l3_cap_gain_dist_cents: 0,
                alaska_pfd_cents: 0,
            },
            params,
        );
        assert_eq!(low.l6_cents, 0);
        assert_eq!(low.l14_cents, d(650));
        assert_eq!(low.l15_cents, d(65));

        let over = compute_f8814_child(
            F8814ChildInput {
                l1a_taxable_interest_cents: d(13_500),
                l2a_ordinary_dividends_cents: 0,
                l2b_qualified_dividends_cents: d(1),
                l3_cap_gain_dist_cents: 0,
                alaska_pfd_cents: 0,
            },
            params,
        );
        assert!(over.exceeds_gross_ceiling);
        assert!(over.qual_div_exceeds_ord);
    }

    #[test]
    fn f8283_basis_caps_waivers_and_appraisal_window() {
        assert_eq!(compute_f8283_unrealized_gain(d(5_000), d(1_200)), d(3_800));
        assert_eq!(compute_f8283_unrealized_gain(d(1_000), d(1_200)), 0);

        // Section A keeps raw FMV if basis == 0; caps if basis > 0.
        assert_eq!(
            compute_f8283_section_a_effective_fmv(d(3_000), 0, false, true, false, false),
            d(3_000)
        );
        assert_eq!(
            compute_f8283_section_a_effective_fmv(d(3_000), d(1_000), false, false, true, false),
            d(1_000)
        );
        // Section B caps to basis even when basis == 0.
        assert_eq!(
            compute_f8283_section_b_deductible_claim(
                d(10_000),
                0,
                true,
                false,
                true,
                true,
                true,
                false
            ),
            0
        );
        assert_eq!(
            compute_f8283_section_b_deductible_claim(
                d(10_000),
                d(4_000),
                true,
                false,
                true,
                false,
                false,
                false
            ),
            d(10_000)
        );

        let w = compute_f8283_section_a_waivers(d(10_000), d(500), true, true, false);
        assert!(!w.cols_efg_waived);
        assert!(!w.col_e_waived);
        assert!(w.col_g_waived);

        assert!(!is_f8283_appraisal_too_early(2026, 6, 15, 2026, 4, 16, 60));
        assert!(is_f8283_appraisal_too_early(2026, 6, 15, 2026, 4, 15, 60));
        assert!(!is_f8283_held_over_months(2025, 6, 2026, 6, 12));
        assert!(is_f8283_held_over_months(2025, 5, 2026, 6, 12));
        assert!(requires_f8283_section_b_by_value(
            false,
            false,
            d(5_001),
            d(5_000)
        ));
        assert!(!requires_f8283_section_b_by_value(
            true,
            false,
            d(50_000),
            d(5_000)
        ));
    }

    #[test]
    fn schh_thresholds_fringe_exemptions_and_futa() {
        assert_eq!(
            compute_schh_employee_cash_wages(d(10_000), 10, d(340), d(4_000), d(1_000), false),
            d(10_600)
        );
        assert_eq!(
            compute_schh_employee_cash_wages(d(10_000), 10, d(340), d(4_000), d(1_000), true),
            d(5_600)
        );

        let ex = compute_schh_employee_exemptions(false, false, true, false, false, false);
        assert!(ex.ss_med_exempt);
        assert!(ex.futa_exempt);

        let params = SchHParamsKernel {
            cash_wage_threshold_cents: d(3_000),
            ss_wage_base_cents: d(184_500),
            ss_rate: normalize_rate(124, 1_000),
            medicare_rate: normalize_rate(29, 1_000),
            addl_medicare_threshold_cents: d(200_000),
            addl_medicare_rate: normalize_rate(9, 1_000),
            futa_quarterly_threshold_cents: d(1_000),
            futa_wage_base_cents: d(7_000),
            futa_net_rate: normalize_rate(6, 1_000),
        };
        let emps = [
            SchHEmployeeInput {
                cash_wages_cents: d(210_000),
                fit_withheld_cents: d(1_000),
                ss_med_exempt: false,
                futa_exempt: false,
            },
            SchHEmployeeInput {
                cash_wages_cents: d(2_500),
                fit_withheld_cents: 0,
                ss_med_exempt: false,
                futa_exempt: false,
            },
        ];
        let q = [d(5_000), 0, 0, 0];
        let r = compute_schh_owner(&emps, &q, false, true, true, true, params);
        assert!(r.line_a);
        assert!(r.line_b);
        assert!(r.line_c);
        assert_eq!(r.l1_cents, d(184_500));
        assert_eq!(r.l2_cents, d(22_878));
        assert_eq!(r.l3_cents, d(210_000));
        assert_eq!(r.l4_cents, d(6_090));
        assert_eq!(r.l5_cents, d(10_000));
        assert_eq!(r.l6_cents, d(90));
        assert_eq!(r.l7_cents, d(1_000));
        assert_eq!(r.l8_cents, d(30_058));
        assert_eq!(r.l15_cents, d(9_500));
        assert_eq!(r.l16_cents, d(57));
        assert_eq!(r.l25_cents, d(30_058));
        assert_eq!(r.l26_cents, d(30_115));

        assert_eq!(
            compute_schh_combined_total(true, d(100), d(142), false, d(50), d(50)),
            d(192)
        );
    }
}
