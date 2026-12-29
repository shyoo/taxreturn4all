//! Pure Wave 2C-C kernels: Schedule A, Schedule C, and Schedule E.
//!
//! Primary citations:
//! - Schedule A: `irs.dft.f1040sa.2026`, `congress.pl119-21.2025 §§ 70108, 70111, 70114, 70120, 70425`,
//!   `congress.usc26.2026 §§ 68(a)-(b), 163(h)(3)(E)-(F), 165(d)(1), 170(b)(1)(A)-(I), 170(d)(1)(C), 213(a)`,
//!   `irs.p505.2026`, `irs.p526.2025`, `irs.p936.2025`.
//! - Schedule C: `irs.f1040sc.2026`, `irs.dft.i1040sc.2026`, `irs.rp-13-13.2013 §§ 4.01-4.08`,
//!   `congress.usc26.2026 §§ 274(n), 280A`.
//! - Schedule E: `irs.dft.f1040se.2026`, `irs.dft.f8582.2026`, `irs.p527.2025`, `irs.p925.2025`,
//!   `irs.p946.2025`, `congress.usc26.2026 §§ 168(g), 469(i)`.
//! - Split-year mileage: `irs.n-26-10.2026 §§ 2-6`, `irs.irb-26-29.2026, Ann. 2026-11`,
//!   `congress.usc26.2026 § 170(i)`.

use t4a_money_core::{
    ExactRate, mul_rate_cents, mul_rate_dollars_cents, mul_rates, non_negative_cents,
    normalize_rate, round_dollars_cents, round_rate_places,
};

use crate::carryover::apply_fifo_carryover_slices;
use crate::{max_i64, min_i64};

// ---------------------------------------------------------------------------
// Shared: Split-Year Standard Mileage
// ---------------------------------------------------------------------------

/// Exact rational sum of half-year `(miles, rate_per_mile)` pairs, rounded half away from zero
/// to whole dollars in cents
/// (`irs.n-26-10.2026 §§ 2-6; irs.irb-26-29.2026, Ann. 2026-11; congress.usc26.2026 § 170(i)`).
pub fn compute_split_mileage_dollars(
    miles_h1: i64,
    rate_h1: ExactRate,
    miles_h2: i64,
    rate_h2: ExactRate,
) -> i64 {
    let m1 = max_i64(miles_h1, 0);
    let m2 = max_i64(miles_h2, 0);
    if m1 == 0 && m2 == 0 {
        return 0;
    }
    let r1 = mul_rates(
        rate_h1,
        ExactRate {
            num: m1 as i128,
            den: 1,
        },
    );
    let r2 = mul_rates(
        rate_h2,
        ExactRate {
            num: m2 as i128,
            den: 1,
        },
    );
    let total = normalize_rate(r1.num * r2.den + r2.num * r1.den, r1.den * r2.den);
    mul_rate_dollars_cents(100, total)
}

// ---------------------------------------------------------------------------
// Schedule A: Medical, SALT, Mortgage, MIP, Charity, Gambling, § 68
// ---------------------------------------------------------------------------

/// Computes Schedule A line 3 medical AGI floor: `round(max(0, AGI) * floor_rate)`
/// (`irs.dft.f1040sa.2026, Line 3; congress.usc26.2026 § 213(a)`).
pub fn compute_scha_medical_floor(agi_cents: i64, floor_rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(agi_cents), floor_rate)
}

/// Computes Schedule A line 4 medical deduction: `max(0, max(0, expenses) - floor)`
/// (`irs.dft.f1040sa.2026, Line 4; congress.usc26.2026 § 213(a)`).
pub fn compute_scha_medical_deduction(
    expenses_cents: i64,
    agi_cents: i64,
    floor_rate: ExactRate,
) -> i64 {
    non_negative_cents(
        non_negative_cents(expenses_cents) - compute_scha_medical_floor(agi_cents, floor_rate),
    )
}

/// Parameters for the OBBBA Schedule A SALT deduction worksheet
/// (`congress.pl119-21.2025 § 70120, pp. 99-100; irs.p505.2026, pp. 3, 27`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaltParamsKernel {
    pub cap_cents: i64,
    pub floor_cents: i64,
    pub phase_down_rate: ExactRate,
    pub threshold_cents: i64,
    pub mfs_divisor: i64,
    pub is_mfs: bool,
}

/// Output of the OBBBA Schedule A SALT deduction worksheet in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaltWorksheetOut {
    pub magi_excess_cents: i64,
    pub reduction_cents: i64,
    pub reduced_cap_cents: i64,
    pub floored_cap_cents: i64,
    pub effective_cap_cents: i64,
    pub allowed_salt_cents: i64,
}

/// Computes SALT Worksheet line 7 phase-down reduction: `round(max(0, excess) * 0.30)`
/// (`congress.pl119-21.2025 § 70120; irs.p505.2026, p. 27`).
pub fn compute_scha_salt_reduction(magi_excess_cents: i64, phase_down_rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(magi_excess_cents), phase_down_rate)
}

/// Computes SALT Worksheet line 9 floored cap: `max(reduced_cap, floor)` (`$10,000` floor)
/// (`congress.pl119-21.2025 § 70120; irs.p505.2026, p. 27`).
pub fn compute_scha_salt_floored_cap(reduced_cap_cents: i64, floor_cents: i64) -> i64 {
    max_i64(reduced_cap_cents, floor_cents)
}

/// Computes SALT Worksheet line 10 allowed deduction: `min(salt_paid, floored_cap / divisor)`
/// (`congress.pl119-21.2025 § 70120; irs.dft.f1040sa.2026, Line 5e`).
pub fn compute_scha_salt_allowed(
    salt_paid_cents: i64,
    floored_cap_cents: i64,
    is_mfs: bool,
    mfs_divisor: i64,
) -> i64 {
    let divisor = if is_mfs && mfs_divisor > 0 {
        mfs_divisor
    } else {
        1
    };
    let effective_cap =
        mul_rate_dollars_cents(floored_cap_cents, normalize_rate(1, divisor as i128));
    min_i64(salt_paid_cents, effective_cap)
}

/// Computes the full OBBBA TY2026 SALT cap worksheet (`$40,400` cap, `$505,000` / `$252,500` MFS
/// threshold, 30% phase-down to `$10,000` floor, MFS divisor of 2)
/// (`congress.pl119-21.2025 § 70120, pp. 99-100; irs.p505.2026, pp. 3, 27`).
pub fn compute_scha_salt_worksheet(
    salt_paid_cents: i64,
    magi_cents: i64,
    p: SaltParamsKernel,
) -> SaltWorksheetOut {
    let magi_excess_cents = non_negative_cents(magi_cents - p.threshold_cents);
    let reduction_cents = compute_scha_salt_reduction(magi_excess_cents, p.phase_down_rate);
    let reduced_cap_cents = p.cap_cents - reduction_cents;
    let floored_cap_cents = compute_scha_salt_floored_cap(reduced_cap_cents, p.floor_cents);
    let divisor = if p.is_mfs && p.mfs_divisor > 0 {
        p.mfs_divisor
    } else {
        1
    };
    let effective_cap_cents =
        mul_rate_dollars_cents(floored_cap_cents, normalize_rate(1, divisor as i128));
    let allowed_salt_cents = min_i64(salt_paid_cents, effective_cap_cents);
    SaltWorksheetOut {
        magi_excess_cents,
        reduction_cents,
        reduced_cap_cents,
        floored_cap_cents,
        effective_cap_cents,
        allowed_salt_cents,
    }
}

/// Computes average of first and last mortgage balance: `round((first + last) / 2)`
/// (`irs.p936.2025, pp. 14-16`).
pub fn compute_scha_mortgage_first_last_avg(balance_sum_cents: i64) -> i64 {
    mul_rate_dollars_cents(balance_sum_cents, ExactRate { num: 1, den: 2 })
}

/// Computes average mortgage balance by `interest / annual_rate`, rounded to whole dollars
/// (`irs.p936.2025, pp. 14-16`). Returns `0` when `annual_rate <= 0`.
pub fn compute_scha_mortgage_interest_rate_avg(interest_cents: i64, annual_rate: ExactRate) -> i64 {
    if annual_rate.num <= 0 || annual_rate.den <= 0 {
        return 0;
    }
    mul_rate_dollars_cents(
        interest_cents,
        normalize_rate(annual_rate.den, annual_rate.num),
    )
}

/// Inputs for current-year deductible mortgage points allocation
/// (`irs.p936.2025; congress.usc26.2026 § 163(h)(3)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointsInputKernel {
    pub paid_cents: i64,
    pub previously_deducted_cents: i64,
    pub eligible_immediate_share_cents: i64,
    pub has_ended: bool,
    pub is_same_lender_refinance: bool,
    pub term_months: i64,
    pub payments_this_year: i64,
}

/// Computes current-year deductible mortgage points: remaining unamortized balance upon early
/// termination (non-same-lender refi), or qualified immediate share plus ratable life-of-loan
/// amortization (`irs.p936.2025`).
pub fn compute_scha_points_current(p: PointsInputKernel) -> i64 {
    if p.has_ended && !p.is_same_lender_refinance {
        return non_negative_cents(p.paid_cents - p.previously_deducted_cents);
    }
    let immediate = non_negative_cents(min_i64(p.eligible_immediate_share_cents, p.paid_cents));
    if p.paid_cents > immediate
        && (p.term_months <= 0 || p.payments_this_year < 0 || p.payments_this_year > p.term_months)
    {
        return immediate;
    }
    if p.term_months > 0 {
        immediate
            + mul_rate_dollars_cents(
                p.paid_cents - immediate,
                normalize_rate(p.payments_this_year as i128, p.term_months as i128),
            )
    } else {
        immediate
    }
}

/// Parameters for Pub 936 Table 1 qualified home mortgage acquisition debt limit proration
/// (`irs.p936.2025, pp. 14-16; congress.usc26.2026 § 163(h)(3)(F)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MortgageLimitParamsKernel {
    pub older_cap_cents: i64,
    pub newer_cap_cents: i64,
    pub mfs_divisor: i64,
    pub is_mfs: bool,
}

/// Output of Pub 936 Table 1 mortgage interest limitation worksheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MortgageLimitOut {
    pub l3_older_cap_cents: i64,
    pub l4_cents: i64,
    pub l5_cents: i64,
    pub l6_cents: i64,
    pub l8_newer_cap_cents: i64,
    pub l9_cents: i64,
    pub l10_cents: i64,
    pub l11_qualified_limit_cents: i64,
    pub l12_total_avg_cents: i64,
    pub l14_ratio: ExactRate,
    pub l15_deductible_cents: i64,
    pub l16_nondeductible_cents: i64,
}

/// Computes acquisition debt limit cap divided by `mfs_divisor` when Married Filing Separately
/// (`congress.usc26.2026 § 163(h)(3)(F); irs.p936.2025, Table 1`).
pub fn compute_scha_mortgage_cap(cap_cents: i64, is_mfs: bool, mfs_divisor: i64) -> i64 {
    let div = if is_mfs && mfs_divisor > 0 {
        mfs_divisor
    } else {
        1
    };
    mul_rate_dollars_cents(cap_cents, normalize_rate(1, div as i128))
}

/// Computes Pub 936 Table 1 line 11 with the line 6 shortcut when post-2017 debt is zero or
/// grandfathered/older limit already meets or exceeds the newer cap (`irs.p936.2025, Table 1`).
pub fn compute_scha_mortgage_l11(
    l6_cents: i64,
    l7_cents: i64,
    l8_cents: i64,
    l9_cents: i64,
    l10_cents: i64,
) -> i64 {
    if l7_cents == 0 || l6_cents >= l8_cents {
        l6_cents
    } else {
        min_i64(l9_cents, l10_cents)
    }
}

/// Computes Pub 936 Table 1 line 14 ratio: `min(1, qualified_limit / total_avg)` rounded to 3
/// decimal places (`irs.p936.2025, Table 1`). Returns `0` if `total_avg <= 0`.
pub fn compute_scha_mortgage_ratio(qualified_limit_cents: i64, total_avg_cents: i64) -> ExactRate {
    if total_avg_cents > 0 {
        let num = min_i64(qualified_limit_cents, total_avg_cents);
        round_rate_places(normalize_rate(num as i128, total_avg_cents as i128), 3)
    } else {
        ExactRate::ZERO
    }
}

/// Computes deductible home mortgage interest: `round(interest * ratio)`
/// (`irs.p936.2025, Table 1, Line 15`).
pub fn compute_scha_mortgage_deductible(interest_cents: i64, ratio: ExactRate) -> i64 {
    mul_rate_dollars_cents(interest_cents, ratio)
}

/// Evaluates the full Pub 936 Table 1 qualified loan limit and interest proration worksheet
/// (`irs.dft.f1040sa.2026, Lines 8a-8c; congress.usc26.2026 § 163(h)(3)(F); irs.p936.2025`).
pub fn compute_scha_mortgage_limit_table1(
    grandfathered_avg_cents: i64,
    older_acq_avg_cents: i64,
    newer_acq_avg_cents: i64,
    qualified_interest_cents: i64,
    p: MortgageLimitParamsKernel,
) -> MortgageLimitOut {
    let l1 = grandfathered_avg_cents;
    let l2 = older_acq_avg_cents;
    let l7 = newer_acq_avg_cents;
    let l3 = compute_scha_mortgage_cap(p.older_cap_cents, p.is_mfs, p.mfs_divisor);
    let l4 = max_i64(l1, l3);
    let l5 = l1 + l2;
    let l6 = min_i64(l4, l5);
    let l8 = compute_scha_mortgage_cap(p.newer_cap_cents, p.is_mfs, p.mfs_divisor);
    let l9 = max_i64(l6, l8);
    let l10 = l6 + l7;
    let l11 = compute_scha_mortgage_l11(l6, l7, l8, l9, l10);
    let l12 = l1 + l2 + l7;
    let l14 = compute_scha_mortgage_ratio(l11, l12);
    let l15 = compute_scha_mortgage_deductible(qualified_interest_cents, l14);
    let l16 = non_negative_cents(qualified_interest_cents - l15);
    MortgageLimitOut {
        l3_older_cap_cents: l3,
        l4_cents: l4,
        l5_cents: l5,
        l6_cents: l6,
        l8_newer_cap_cents: l8,
        l9_cents: l9,
        l10_cents: l10,
        l11_qualified_limit_cents: l11,
        l12_total_avg_cents: l12,
        l14_ratio: l14,
        l15_deductible_cents: l15,
        l16_nondeductible_cents: l16,
    }
}

/// Parameters for restored TY2026 qualified mortgage insurance premiums (MIP) phase-out
/// (`congress.pl119-21.2025 § 70108(a)(1)(D); congress.usc26.2026 § 163(h)(3)(E)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MipParamsKernel {
    pub threshold_cents: i64,
    pub step_cents: i64,
}

/// Computes Schedule A line 8d deductible MIP: phased out 10% per `$1,000` (`$500` MFS) or
/// fraction thereof over `$100,000` (`$50,000` MFS) AGI
/// (`congress.pl119-21.2025 § 70108(a)(1)(D); irs.dft.f1040sa.2026, Line 8d`).
pub fn compute_scha_mip_deduction(raw_mip_cents: i64, agi_cents: i64, p: MipParamsKernel) -> i64 {
    let raw = non_negative_cents(raw_mip_cents);
    if raw == 0 {
        return 0;
    }
    let excess = non_negative_cents(non_negative_cents(agi_cents) - p.threshold_cents);
    if excess == 0 || p.step_cents <= 0 {
        return round_dollars_cents(raw);
    }
    let steps = (excess + p.step_cents - 1) / p.step_cents;
    let pct_num = min_i64(steps, 10);
    let disallowed = mul_rate_dollars_cents(raw, normalize_rate(pct_num as i128, 10));
    non_negative_cents(round_dollars_cents(raw) - disallowed)
}

/// Computes charitable AGI percentage ceiling: `round(max(0, AGI) * rate)`
/// (`congress.usc26.2026 § 170(b)(1); irs.p526.2025, pp. 27-34`).
pub fn compute_scha_charity_agi_limit(agi_cents: i64, rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(agi_cents), rate)
}

/// Computes the TY2026 Schedule A 0.5% AGI charitable deduction floor: `round(max(0, AGI) * rate)`
/// (`congress.pl119-21.2025 § 70425(a); congress.usc26.2026 § 170(b)(1)(I)`).
pub fn compute_scha_charity_floor(agi_cents: i64, agi_floor_rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(agi_cents), agi_floor_rate)
}

/// Computes one FIFO carryover vintage absorption step: `min(opening, max(0, avail_cap - prior))`
/// (`irs.p526.2025, pp. 27-34`).
pub fn compute_scha_charity_fifo_step(
    opening_cents: i64,
    avail_cap_cents: i64,
    prior_absorbed_cents: i64,
) -> i64 {
    let rem_cap = non_negative_cents(avail_cap_cents - prior_absorbed_cents);
    min_i64(opening_cents, rem_cap)
}

/// Output of applying the TY2026 0.5% AGI charitable floor across the 5 statutory buckets in order
/// `(D) capital_gain_other -> (C) capital_gain_first -> (B) ordinary_other -> (A) ordinary_first -> (G) cash_first`
/// (`congress.pl119-21.2025 § 70425(a); congress.usc26.2026 §§ 170(b)(1)(I), 170(d)(1)(C)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharityFloorOut {
    pub after_floor_cents: [i64; 5],
    pub absorbed_floor_cents: [i64; 5],
    pub carryforward_2026_cents: [i64; 5],
    pub total_after_floor_cents: i64,
}

/// Applies the TY2026 0.5% AGI charitable floor to the 5 ordered statutory buckets and computes
/// the `§ 170(d)(1)(C)` carryforward addback (floor absorbed in a bucket is carried forward only
/// when that bucket has percentage-limit excess `> 0`)
/// (`congress.pl119-21.2025 § 70425(a); congress.usc26.2026 §§ 170(b)(1)(I), 170(d)(1)(C)`).
pub fn apply_scha_charity_floor(
    floor_cents: i64,
    tentative_allowed: [i64; 5],
    pct_excess: [i64; 5],
) -> CharityFloorOut {
    let mut rem = non_negative_cents(floor_cents);
    let mut after_floor_cents = [0i64; 5];
    let mut absorbed_floor_cents = [0i64; 5];
    let mut carryforward_2026_cents = [0i64; 5];
    let mut total_after_floor_cents: i64 = 0;
    let mut i: usize = 0;
    while i < 5 {
        let allow = non_negative_cents(tentative_allowed[i]);
        let absorbed = min_i64(allow, rem);
        rem -= absorbed;
        let after = non_negative_cents(allow - absorbed);
        let excess = non_negative_cents(pct_excess[i]);
        after_floor_cents[i] = after;
        absorbed_floor_cents[i] = absorbed;
        carryforward_2026_cents[i] = if excess > 0 { excess + absorbed } else { 0 };
        total_after_floor_cents += after;
        i += 1;
    }
    CharityFloorOut {
        after_floor_cents,
        absorbed_floor_cents,
        carryforward_2026_cents,
        total_after_floor_cents,
    }
}

/// Parameters for TY2026 Schedule A charitable contribution percentage limits and 0.5% floor
/// (`congress.pl119-21.2025 § 70425(a); congress.usc26.2026 §§ 170(b)(1)(A)-(I)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharityParamsKernel {
    pub cash_rate: ExactRate,
    pub ordinary_rate: ExactRate,
    pub other_rate: ExactRate,
    pub capital_gain_other_rate: ExactRate,
    pub agi_floor_rate: ExactRate,
}

/// Current-year substantiated charitable contributions by statutory bucket in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharityGiftsKernel {
    pub cash_first_cents: i64,
    pub ordinary_first_cents: i64,
    pub ordinary_other_cents: i64,
    pub capital_gain_first_cents: i64,
    pub capital_gain_other_cents: i64,
}

/// Prior-year charitable carryovers `[2021, 2022, 2023, 2024, 2025]` per bucket in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharityCarryoversKernel {
    pub cash_first: [i64; 5],
    pub ordinary_first: [i64; 5],
    pub ordinary_other: [i64; 5],
    pub capital_gain_first: [i64; 5],
    pub capital_gain_other: [i64; 5],
}

/// Output of the full TY2026 Schedule A charitable deduction worksheet (Lines 13-15, carryovers,
/// and 2021 expirations)
/// (`irs.p505.2026, Worksheet 2-5, p. 36; irs.p526.2025, pp. 27-34`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharityWorksheetOut {
    pub cap60_cents: i64,
    pub cap50_cents: i64,
    pub cap30_cents: i64,
    pub cap20_cents: i64,
    pub floor_cents: i64,
    pub floor_out: CharityFloorOut,
    pub l13_current_year_cents: i64,
    pub l14_carryover_cents: i64,
    pub l15_total_cents: i64,
    pub expired_2021_cents: i64,
    pub carryforward_2027_total_cents: i64,
}

fn sum_slice5(xs: &[i64; 5]) -> i64 {
    let mut acc: i64 = 0;
    let mut i: usize = 0;
    while i < 5 {
        acc += non_negative_cents(xs[i]);
        i += 1;
    }
    acc
}

fn sum_slice5_from1(xs: &[i64; 5]) -> i64 {
    let mut acc: i64 = 0;
    let mut i: usize = 1;
    while i < 5 {
        acc += non_negative_cents(xs[i]);
        i += 1;
    }
    acc
}

/// Evaluates the full TY2026 Schedule A charitable deduction worksheet across the 60%/50%/30%/20%
/// AGI caps, strict FIFO 2021..=2025 carryovers, and 0.5% AGI floor with `§ 170(d)(1)(C)`
/// carryforward addback (`congress.pl119-21.2025 § 70425(a); irs.p505.2026, Ws 2-5`).
pub fn compute_scha_charity_worksheet(
    agi_cents: i64,
    gifts: CharityGiftsKernel,
    carryovers: CharityCarryoversKernel,
    p: CharityParamsKernel,
) -> CharityWorksheetOut {
    let cap60 = compute_scha_charity_agi_limit(agi_cents, p.cash_rate);
    let cap50 = compute_scha_charity_agi_limit(agi_cents, p.ordinary_rate);
    let cap30 = compute_scha_charity_agi_limit(agi_cents, p.other_rate);
    let cap20 = compute_scha_charity_agi_limit(agi_cents, p.capital_gain_other_rate);

    let g_cf = non_negative_cents(gifts.cash_first_cents);
    let g_of = non_negative_cents(gifts.ordinary_first_cents);
    let g_oo = non_negative_cents(gifts.ordinary_other_cents);
    let g_cgf = non_negative_cents(gifts.capital_gain_first_cents);
    let g_cgo = non_negative_cents(gifts.capital_gain_other_cents);

    // Step 1: cash_first (60% AGI limit)
    let l13_cf = min_i64(g_cf, cap60);
    let l14_cf = non_negative_cents(g_cf - l13_cf);
    let mut cf_used = [0i64; 5];
    let mut cf_rem = [0i64; 5];
    apply_fifo_carryover_slices(
        &carryovers.cash_first,
        non_negative_cents(cap60 - l13_cf),
        &mut cf_used,
        &mut cf_rem,
    );
    let cf_abs_total = sum_slice5(&cf_used);

    // Step 2: ordinary_first (50% AGI limit)
    let l16 = non_negative_cents(cap50 - l13_cf - cf_abs_total);
    let l17_of = min_i64(g_of, l16);
    let l18_of = non_negative_cents(g_of - l17_of);
    let mut of_used = [0i64; 5];
    let mut of_rem = [0i64; 5];
    apply_fifo_carryover_slices(
        &carryovers.ordinary_first,
        non_negative_cents(l16 - l17_of),
        &mut of_used,
        &mut of_rem,
    );
    let of_abs_total = sum_slice5(&of_used);

    // Step 3: ordinary_other (30% AGI limit)
    let l20 = g_cgf
        + g_of
        + g_cf
        + sum_slice5(&carryovers.cash_first)
        + sum_slice5(&carryovers.ordinary_first)
        + sum_slice5(&carryovers.capital_gain_first);
    let l21 = non_negative_cents(cap50 - l20);
    let l24_oo = min_i64(min_i64(l21, cap30), g_oo);
    let l25_oo = non_negative_cents(g_oo - l24_oo);
    let mut oo_used = [0i64; 5];
    let mut oo_rem = [0i64; 5];
    apply_fifo_carryover_slices(
        &carryovers.ordinary_other,
        non_negative_cents(min_i64(l21, cap30) - l24_oo),
        &mut oo_used,
        &mut oo_rem,
    );
    let oo_abs_total = sum_slice5(&oo_used);

    // Step 4: capital_gain_first (30% AGI limit)
    let l27 = l13_cf + cf_abs_total + l17_of + of_abs_total + l24_oo + oo_abs_total;
    let l28 = non_negative_cents(cap50 - l27);
    let l30_cgf = min_i64(min_i64(g_cgf, l28), cap30);
    let l31_cgf = non_negative_cents(g_cgf - l30_cgf);
    let mut cgf_used = [0i64; 5];
    let mut cgf_rem = [0i64; 5];
    apply_fifo_carryover_slices(
        &carryovers.capital_gain_first,
        non_negative_cents(min_i64(l28, cap30) - l30_cgf),
        &mut cgf_used,
        &mut cgf_rem,
    );
    let cgf_abs_total = sum_slice5(&cgf_used);

    // Step 5: capital_gain_other (20% AGI limit)
    let l33 = l27 + l30_cgf + cgf_abs_total;
    let l34 = non_negative_cents(cap50 - l33);
    let l36 = non_negative_cents(cap30 - l24_oo - oo_abs_total);
    let l37 = non_negative_cents(cap30 - l30_cgf - cgf_abs_total);
    let cgo_cap = min_i64(min_i64(l34, l36), min_i64(l37, cap20));
    let l40_cgo = min_i64(cgo_cap, g_cgo);
    let l41_cgo = non_negative_cents(g_cgo - l40_cgo);
    let mut cgo_used = [0i64; 5];
    let mut cgo_rem = [0i64; 5];
    apply_fifo_carryover_slices(
        &carryovers.capital_gain_other,
        non_negative_cents(cgo_cap - l40_cgo),
        &mut cgo_used,
        &mut cgo_rem,
    );
    let cgo_abs_total = sum_slice5(&cgo_used);

    let floor_cents = compute_scha_charity_floor(agi_cents, p.agi_floor_rate);
    let floor_out = apply_scha_charity_floor(
        floor_cents,
        [l40_cgo, l30_cgf, l24_oo, l17_of, l13_cf],
        [l41_cgo, l31_cgf, l25_oo, l18_of, l14_cf],
    );

    let l13_current_year_cents = floor_out.total_after_floor_cents;
    let l14_carryover_cents =
        cf_abs_total + of_abs_total + oo_abs_total + cgf_abs_total + cgo_abs_total;
    let l15_total_cents = l13_current_year_cents + l14_carryover_cents;
    let expired_2021_cents = cf_rem[0] + of_rem[0] + oo_rem[0] + cgf_rem[0] + cgo_rem[0];
    let cf_2026_total = sum_slice5(&floor_out.carryforward_2026_cents);
    let carryforward_2027_total_cents = sum_slice5_from1(&cf_rem)
        + sum_slice5_from1(&of_rem)
        + sum_slice5_from1(&oo_rem)
        + sum_slice5_from1(&cgf_rem)
        + sum_slice5_from1(&cgo_rem)
        + cf_2026_total;

    CharityWorksheetOut {
        cap60_cents: cap60,
        cap50_cents: cap50,
        cap30_cents: cap30,
        cap20_cents: cap20,
        floor_cents,
        floor_out,
        l13_current_year_cents,
        l14_carryover_cents,
        l15_total_cents,
        expired_2021_cents,
        carryforward_2027_total_cents,
    }
}

/// Computes Schedule A line 17a gambling loss deduction:
/// `min(round(max(0, losses) * loss_rate), max(0, winnings))`
/// (`congress.pl119-21.2025 § 70114; congress.usc26.2026 § 165(d)(1); irs.dft.f1040sa.2026, Line 17a`).
pub fn compute_scha_gambling_loss(
    losses_cents: i64,
    winnings_cents: i64,
    loss_rate: ExactRate,
) -> i64 {
    let losses = non_negative_cents(losses_cents);
    let winnings = non_negative_cents(winnings_cents);
    min_i64(mul_rate_dollars_cents(losses, loss_rate), winnings)
}

/// Computes the OBBBA TY2026 `IRC § 68` overall itemized deduction reduction (35% top-bracket cap,
/// i.e. `2/37` of `min(pre_sec68_total, max(0, (AGI - l13a - l13b) - threshold))`)
/// (`congress.pl119-21.2025 § 70111, pp. 94-95; congress.usc26.2026 § 68(a),(b); irs.p505.2026, Ws 2-6`).
pub fn compute_scha_sec68_reduction(
    pre_sec68_total_cents: i64,
    agi_cents: i64,
    qbi_deduction_cents: i64,
    additional_deduction_cents: i64,
    threshold_cents: i64,
    reduction_rate: ExactRate,
) -> i64 {
    let pre = non_negative_cents(pre_sec68_total_cents);
    if pre == 0 {
        return 0;
    }
    let ti_plus_item =
        non_negative_cents(agi_cents - qbi_deduction_cents - additional_deduction_cents);
    if ti_plus_item <= threshold_cents {
        return 0;
    }
    let excess = ti_plus_item - threshold_cents;
    mul_rate_dollars_cents(min_i64(pre, excess), reduction_rate)
}

/// Computes Schedule A line 18 total itemized deductions after `§ 68`: `max(0, pre - reduction)`
/// (`irs.dft.f1040sa.2026, Line 18; congress.usc26.2026 § 68`).
pub fn compute_scha_total_after_sec68(pre_sec68_total_cents: i64, reduction_cents: i64) -> i64 {
    non_negative_cents(pre_sec68_total_cents - reduction_cents)
}

// ---------------------------------------------------------------------------
// Schedule C: Gross Profit, Expenses, Tentative/Net Profit, Home Office Limit
// ---------------------------------------------------------------------------

/// Computes Schedule C line 5 gross profit: `gross_receipts - returns_and_allowances - cogs`
/// (`irs.f1040sc.2026, Line 5`).
pub fn compute_schc_gross_profit(
    gross_receipts_cents: i64,
    returns_and_allowances_cents: i64,
    cogs_cents: i64,
) -> i64 {
    (gross_receipts_cents - returns_and_allowances_cents) - cogs_cents
}

/// Computes Schedule C line 7 gross income: `gross_profit + other_income`
/// (`irs.f1040sc.2026, Line 7`).
pub fn compute_schc_gross_income(
    gross_receipts_cents: i64,
    returns_and_allowances_cents: i64,
    cogs_cents: i64,
    other_income_cents: i64,
) -> i64 {
    compute_schc_gross_profit(
        gross_receipts_cents,
        returns_and_allowances_cents,
        cogs_cents,
    ) + other_income_cents
}

/// Computes Schedule C line 28 total expenses before business use of home, applying the 50%
/// deductible meals rule (`congress.usc26.2026 § 274(n)`) rounded half away from zero to the cent
/// (`irs.f1040sc.2026, Line 28`).
pub fn compute_schc_total_expenses(
    direct_total_cents: i64,
    car_and_truck_cents: i64,
    depreciation_cents: i64,
    other_expenses_cents: i64,
    part_ii_expenses_cents: &[i64],
    meals_cents: i64,
) -> i64 {
    let mut total =
        direct_total_cents + car_and_truck_cents + depreciation_cents + other_expenses_cents;
    let mut i: usize = 0;
    while i < part_ii_expenses_cents.len() {
        total += part_ii_expenses_cents[i];
        i += 1;
    }
    total + mul_rate_cents(meals_cents, ExactRate { num: 1, den: 2 })
}

/// Computes Schedule C line 29 tentative profit or (loss): `gross_income - total_expenses`
/// (`irs.f1040sc.2026, Line 29`).
pub fn compute_schc_tentative_profit(gross_income_cents: i64, total_expenses_cents: i64) -> i64 {
    gross_income_cents - total_expenses_cents
}

/// Computes Schedule C home-office gross income limitation:
/// `max(0, min(max(0, tentative_profit), round(tentative_home_office)))`
/// (`irs.rp-13-13.2013 § 4.04; congress.usc26.2026 § 280A(c)(5)`).
pub fn compute_schc_home_office_income_limit(
    tentative_profit_cents: i64,
    tentative_home_office_cents: i64,
) -> i64 {
    let l1 = non_negative_cents(tentative_profit_cents);
    non_negative_cents(min_i64(
        l1,
        round_dollars_cents(tentative_home_office_cents),
    ))
}

/// Parameters for Schedule C line 30 simplified home office safe harbor
/// (`irs.rp-13-13.2013 §§ 4.01-4.08; irs.f1040sc.2026, Line 30`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimplifiedHomeParamsKernel {
    pub rate_per_sqft_cents: i64,
    pub max_sqft: i64,
    pub months_per_year: i64,
}

/// Output of the Schedule C Simplified Method Worksheet in cents and exact rational sq ft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimplifiedHomeOut {
    pub l1_cents: i64,
    pub l2_rate: ExactRate,
    pub l2_floor: i64,
    pub l3c_cents: i64,
    pub l4_cents: i64,
    pub l5_cents: i64,
}

/// Evaluates the Schedule C Simplified Method Worksheet with multi-business 300 sq ft cap sharing,
/// monthly average calculation, optional non-exclusive daycare factor, and gross income limit
/// (`irs.rp-13-13.2013 §§ 4.01-4.08; irs.f1040sc.2026, Lines 29-31`).
pub fn compute_schc_simplified_home_office(
    tentative_profit_cents: i64,
    area_sqft: i64,
    monthly_sqft_present: &[i64],
    prior_sqft_allocated: i64,
    daycare_rate: ExactRate,
    p: SimplifiedHomeParamsKernel,
) -> SimplifiedHomeOut {
    let l1_cents = non_negative_cents(tentative_profit_cents);
    let remaining_cap = max_i64(0, p.max_sqft - prior_sqft_allocated);
    let l2_rate = if !monthly_sqft_present.is_empty() {
        let mut monthly_sum: i64 = 0;
        let mut i: usize = 0;
        while i < monthly_sqft_present.len() {
            let m_sqft = min_i64(max_i64(0, monthly_sqft_present[i]), p.max_sqft);
            monthly_sum += m_sqft;
            i += 1;
        }
        let capped_sum = min_i64(monthly_sum, remaining_cap * p.months_per_year);
        normalize_rate(capped_sum as i128, p.months_per_year as i128)
    } else {
        let area = min_i64(max_i64(0, area_sqft), remaining_cap);
        ExactRate {
            num: area as i128,
            den: 1,
        }
    };
    let l2_floor = (l2_rate.num / l2_rate.den) as i64;
    let l3c_cents = mul_rate_cents(p.rate_per_sqft_cents, daycare_rate);
    let l4_cents = mul_rate_cents(l3c_cents, l2_rate);
    let l5_cents = compute_schc_home_office_income_limit(tentative_profit_cents, l4_cents);
    SimplifiedHomeOut {
        l1_cents,
        l2_rate,
        l2_floor,
        l3c_cents,
        l4_cents,
        l5_cents,
    }
}

/// Computes Schedule C line 31 net profit or (loss): `tentative_profit - home_office_deduction`
/// (`irs.f1040sc.2026, Line 31`).
pub fn compute_schc_net_profit(
    tentative_profit_cents: i64,
    home_office_deduction_cents: i64,
) -> i64 {
    tentative_profit_cents - home_office_deduction_cents
}

// ---------------------------------------------------------------------------
// Schedule E: Rental Net, Depreciation, Part Totals, § 469(i) $25k Allowance
// ---------------------------------------------------------------------------

/// Computes TY2026 domestic residential rental 27.5-year GDS straight-line depreciation
/// (`irs.p527.2025, p. 14; irs.p946.2025`). Returns `None` for out-of-range service years/months.
#[allow(clippy::manual_range_contains)]
pub fn compute_sche_domestic_gds_2026(
    basis_cents: i64,
    placed_in_service_year: i64,
    placed_in_service_month: i64,
) -> Option<i64> {
    if placed_in_service_year >= 1998 && placed_in_service_year <= 2025 {
        Some(round_dollars_cents(mul_rate_cents(
            basis_cents,
            ExactRate { num: 2, den: 55 },
        )))
    } else if placed_in_service_year == 2026
        && placed_in_service_month >= 1
        && placed_in_service_month <= 12
    {
        let half_months = 2 * (12 - (placed_in_service_month as i128)) + 1;
        Some(round_dollars_cents(mul_rate_cents(
            basis_cents,
            normalize_rate(half_months, 660),
        )))
    } else {
        None
    }
}

/// Computes TY2026 foreign residential straight-line ADS depreciation (30-yr 2018+ or 40-yr
/// 1987-2017) (`congress.usc26.2026 § 168(g); irs.p946.2025, pp. 33, 40-41; irs.p527.2025, p. 14`).
pub fn compute_sche_foreign_ads_2026(
    basis_cents: i64,
    prior_depreciation_cents: i64,
    placed_in_service_year: i64,
    placed_in_service_month: i64,
    recovery_years: i64,
) -> i64 {
    let first_year_half_months = 2 * (12 - (placed_in_service_month as i128)) + 1;
    let recovery_half_months = (recovery_years as i128) * 24;
    if recovery_half_months <= 0 {
        return 0;
    }
    let rate = if placed_in_service_year == 2026 {
        normalize_rate(first_year_half_months, recovery_half_months)
    } else {
        let elapsed = first_year_half_months + 24 * ((2026 - placed_in_service_year - 1) as i128);
        let remaining = recovery_half_months - elapsed;
        if remaining <= 0 {
            return 0;
        }
        normalize_rate(24, remaining)
    };
    let opening = basis_cents - prior_depreciation_cents;
    round_dollars_cents(min_i64(mul_rate_cents(opening, rate), opening))
}

/// Sums Schedule E property expense lines (`l5..=l19`) into line 20 total expenses
/// (`irs.dft.f1040se.2026, Line 20`).
pub fn compute_sche_rental_total_expenses(expenses_cents: &[i64]) -> i64 {
    let mut sum: i64 = 0;
    let mut i: usize = 0;
    while i < expenses_cents.len() {
        sum += expenses_cents[i];
        i += 1;
    }
    sum
}

/// Computes Schedule E line 21 net rental income or (loss): `rents_received - total_expenses`
/// (`irs.dft.f1040se.2026, Line 21`).
pub fn compute_sche_rental_net(rents_received_cents: i64, total_expenses_cents: i64) -> i64 {
    rents_received_cents - total_expenses_cents
}

/// Computes Schedule E line 22 deductible rental real estate loss magnitude
/// (`irs.dft.f1040se.2026, Line 22; congress.usc26.2026 § 469`).
pub fn compute_sche_deductible_loss(
    net_rental_cents: i64,
    f8582_required: bool,
    f8582_allowed_loss_cents: i64,
) -> i64 {
    if net_rental_cents >= 0 {
        0
    } else if !f8582_required {
        -net_rental_cents
    } else {
        f8582_allowed_loss_cents
    }
}

/// Computes unallowed passive rental loss carryforward to the following tax year
/// (`irs.dft.f8582.2026, Part VII col c; congress.usc26.2026 § 469(b)`).
pub fn compute_sche_unallowed_carryforward(
    net_rental_cents: i64,
    f8582_required: bool,
    f8582_unallowed_loss_cents: i64,
) -> i64 {
    if net_rental_cents >= 0 || !f8582_required {
        0
    } else {
        f8582_unallowed_loss_cents
    }
}

/// Computes Schedule E line 24: sum of positive property line 21 net incomes plus positive
/// royalties (`irs.dft.f1040se.2026, Line 24`).
pub fn compute_sche_l24_rental_and_royalty_income(
    property_nets_cents: &[i64],
    royalties_cents: i64,
) -> i64 {
    let mut gains: i64 = 0;
    let mut i: usize = 0;
    while i < property_nets_cents.len() {
        gains += non_negative_cents(property_nets_cents[i]);
        i += 1;
    }
    gains + non_negative_cents(royalties_cents)
}

/// Computes a Schedule E part net (`l26 = l24 - l25`, `l32 = l30 - l31`, `l37 = l35 - l36`)
/// (`irs.dft.f1040se.2026, Lines 26, 32, 37`).
pub fn compute_sche_part_net(income_cents: i64, loss_cents: i64) -> i64 {
    income_cents - loss_cents
}

/// Computes Schedule E line 41 total supplemental income or (loss): `part1 + part2 + part3`
/// (`irs.dft.f1040se.2026, Line 41`).
pub fn compute_sche_total_income(part1_cents: i64, part2_cents: i64, part3_cents: i64) -> i64 {
    part1_cents + part2_cents + part3_cents
}

/// Parameters for the IRC § 469(i) `$25,000` active-participation rental real estate special
/// allowance and `$100,000–$150,000` 50% MAGI phase-out
/// (`congress.usc26.2026 § 469(i); irs.dft.f8582.2026, Part II`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RentalSpecialAllowanceParams {
    pub max_allowance_cents: i64,
    pub phaseout_ceiling_cents: i64,
    pub phaseout_rate: ExactRate,
}

/// Output of the IRC § 469(i) special allowance calculation in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RentalSpecialAllowanceOut {
    pub ceiling_excess_cents: i64,
    pub phased_cap_cents: i64,
    pub special_allowance_cents: i64,
    pub unallowed_loss_cents: i64,
}

/// Computes the IRC § 469(i) `$25,000` special allowance (`$12,500` MFS lived apart, `$0` MFS
/// lived together) with 50% MAGI phase-out from `$100,000` to `$150,000` (`$50,000–$75,000` MFS
/// lived apart) (`congress.usc26.2026 § 469(i); irs.dft.f8582.2026, Lines 4-9`).
pub fn compute_sche_special_allowance(
    net_rental_loss_magnitude_cents: i64,
    magi_cents: i64,
    p: RentalSpecialAllowanceParams,
) -> RentalSpecialAllowanceOut {
    let loss = non_negative_cents(net_rental_loss_magnitude_cents);
    let magi = non_negative_cents(magi_cents);
    let ceiling_excess_cents = non_negative_cents(p.phaseout_ceiling_cents - magi);
    let half = round_dollars_cents(mul_rate_cents(ceiling_excess_cents, p.phaseout_rate));
    let phased_cap_cents = min_i64(non_negative_cents(p.max_allowance_cents), half);
    let special_allowance_cents = min_i64(loss, phased_cap_cents);
    let unallowed_loss_cents = non_negative_cents(loss - special_allowance_cents);
    RentalSpecialAllowanceOut {
        ceiling_excess_cents,
        phased_cap_cents,
        special_allowance_cents,
        unallowed_loss_cents,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn split_mileage_rounds_combined_exact_sum() {
        let h1 = normalize_rate(725, 1000);
        let h2 = normalize_rate(76, 100);
        assert_eq!(compute_split_mileage_dollars(0, h1, 0, h2), 0);
        // 1000 * 0.725 + 1000 * 0.76 = 725 + 760 = 1485
        assert_eq!(compute_split_mileage_dollars(1000, h1, 1000, h2), d(1_485));
        // 1 * 0.725 + 1 * 0.76 = 1.485 -> $1
        assert_eq!(compute_split_mileage_dollars(1, h1, 1, h2), d(1));
        // 2 * 0.725 + 1 * 0.76 = 2.21 -> $2; 1 * 0.725 + 2 * 0.76 = 2.245 -> $2
        // 1 * 0.205 + 2 * 0.235 = 0.675 -> $1
        let mh1 = normalize_rate(205, 1000);
        let mh2 = normalize_rate(235, 1000);
        assert_eq!(compute_split_mileage_dollars(1, mh1, 2, mh2), d(1));
        assert_eq!(compute_split_mileage_dollars(-50, mh1, 0, mh2), 0);
    }

    #[test]
    fn scha_medical_salt_gambling_and_sec68() {
        let med_rate = normalize_rate(75, 1000);
        assert_eq!(compute_scha_medical_floor(d(100_000), med_rate), d(7_500));
        assert_eq!(compute_scha_medical_floor(d(-10_000), med_rate), 0);
        assert_eq!(
            compute_scha_medical_deduction(d(10_000), d(100_000), med_rate),
            d(2_500)
        );
        assert_eq!(
            compute_scha_medical_deduction(d(5_000), d(100_000), med_rate),
            0
        );

        let salt_other = SaltParamsKernel {
            cap_cents: d(40_400),
            floor_cents: d(10_000),
            phase_down_rate: normalize_rate(30, 100),
            threshold_cents: d(505_000),
            mfs_divisor: 2,
            is_mfs: false,
        };
        // Below phase-down: full $40,400 cap
        let s1 = compute_scha_salt_worksheet(d(50_000), d(505_000), salt_other);
        assert_eq!(s1.allowed_salt_cents, d(40_400));
        // $55,000 excess -> 30% = $16,500 reduction -> $23,900 cap
        let s2 = compute_scha_salt_worksheet(d(50_000), d(560_000), salt_other);
        assert_eq!(s2.reduction_cents, d(16_500));
        assert_eq!(s2.floored_cap_cents, d(23_900));
        assert_eq!(s2.allowed_salt_cents, d(23_900));
        // High MAGI hits $10,000 floor
        let s3 = compute_scha_salt_worksheet(d(50_000), d(700_000), salt_other);
        assert_eq!(s3.floored_cap_cents, d(10_000));
        assert_eq!(s3.allowed_salt_cents, d(10_000));
        // MFS halves: threshold $252,500, cap $20,200 below threshold, floor $5,000 above
        let salt_mfs = SaltParamsKernel {
            threshold_cents: d(252_500),
            is_mfs: true,
            ..salt_other
        };
        let sm1 = compute_scha_salt_worksheet(d(30_000), d(200_000), salt_mfs);
        assert_eq!(sm1.effective_cap_cents, d(20_200));
        assert_eq!(sm1.allowed_salt_cents, d(20_200));
        let sm2 = compute_scha_salt_worksheet(d(30_000), d(400_000), salt_mfs);
        assert_eq!(sm2.effective_cap_cents, d(5_000));
        assert_eq!(sm2.allowed_salt_cents, d(5_000));

        // Gambling 90% cap
        let gamb_rate = normalize_rate(90, 100);
        assert_eq!(
            compute_scha_gambling_loss(d(10_000), d(12_000), gamb_rate),
            d(9_000)
        );
        assert_eq!(
            compute_scha_gambling_loss(d(10_000), d(7_000), gamb_rate),
            d(7_000)
        );
        assert_eq!(compute_scha_gambling_loss(d(-100), d(5_000), gamb_rate), 0);

        // OBBBA § 68 (2/37 reduction)
        let r_sec68 = normalize_rate(2, 37);
        assert_eq!(
            compute_scha_sec68_reduction(d(50_000), d(640_600), 0, 0, d(640_600), r_sec68),
            0
        );
        // Excess $37,000 < pre $50,000 -> 2/37 * $37,000 = $2,000
        assert_eq!(
            compute_scha_sec68_reduction(d(50_000), d(677_600), 0, 0, d(640_600), r_sec68),
            d(2_000)
        );
        // Pre $37,000 < excess $100,000 -> 2/37 * $37,000 = $2,000
        assert_eq!(
            compute_scha_sec68_reduction(d(37_000), d(740_600), 0, 0, d(640_600), r_sec68),
            d(2_000)
        );
        assert_eq!(
            compute_scha_total_after_sec68(d(50_000), d(2_000)),
            d(48_000)
        );
        assert_eq!(compute_scha_total_after_sec68(d(1_000), d(2_000)), 0);
    }

    #[test]
    fn scha_mortgage_points_and_mip() {
        let mp = MortgageLimitParamsKernel {
            older_cap_cents: d(1_000_000),
            newer_cap_cents: d(750_000),
            mfs_divisor: 2,
            is_mfs: false,
        };
        // Newer-only loan of $1,000,000 -> $750k / $1M = 0.750
        let m1 = compute_scha_mortgage_limit_table1(0, 0, d(1_000_000), d(60_000), mp);
        assert_eq!(m1.l11_qualified_limit_cents, d(750_000));
        assert_eq!(m1.l14_ratio, normalize_rate(750, 1000));
        assert_eq!(m1.l15_deductible_cents, d(45_000));
        assert_eq!(m1.l16_nondeductible_cents, d(15_000));

        // Older $800k + newer $200k under MFJ -> shortcut l11 = l6 = $800k, ratio = 0.800
        let m2 = compute_scha_mortgage_limit_table1(0, d(800_000), d(200_000), d(50_000), mp);
        assert_eq!(m2.l6_cents, d(800_000));
        assert_eq!(m2.l11_qualified_limit_cents, d(800_000));
        assert_eq!(m2.l14_ratio, normalize_rate(800, 1000));
        assert_eq!(m2.l15_deductible_cents, d(40_000));

        // MFS halves caps ($500k older, $375k newer)
        let mp_mfs = MortgageLimitParamsKernel { is_mfs: true, ..mp };
        let m3 = compute_scha_mortgage_limit_table1(0, 0, d(500_000), d(20_000), mp_mfs);
        assert_eq!(m3.l8_newer_cap_cents, d(375_000));
        assert_eq!(m3.l14_ratio, normalize_rate(750, 1000));
        assert_eq!(m3.l15_deductible_cents, d(15_000));

        // Zero average balance
        let m0 = compute_scha_mortgage_limit_table1(0, 0, 0, 0, mp);
        assert_eq!(m0.l14_ratio, ExactRate::ZERO);

        // Balance averages
        assert_eq!(compute_scha_mortgage_first_last_avg(d(900_000)), d(450_000));
        assert_eq!(
            compute_scha_mortgage_interest_rate_avg(d(20_000), normalize_rate(5, 100)),
            d(400_000)
        );
        assert_eq!(
            compute_scha_mortgage_interest_rate_avg(d(20_000), ExactRate::ZERO),
            0
        );

        // Points: ratable amortization vs early payoff
        assert_eq!(
            compute_scha_points_current(PointsInputKernel {
                paid_cents: d(3_600),
                previously_deducted_cents: d(600),
                eligible_immediate_share_cents: d(0),
                has_ended: true,
                is_same_lender_refinance: false,
                term_months: 360,
                payments_this_year: 6,
            }),
            d(3_000)
        );
        assert_eq!(
            compute_scha_points_current(PointsInputKernel {
                paid_cents: d(3_600),
                previously_deducted_cents: 0,
                eligible_immediate_share_cents: 0,
                has_ended: false,
                is_same_lender_refinance: false,
                term_months: 360,
                payments_this_year: 12,
            }),
            d(120)
        );

        // Restored TY2026 MIP phase-out
        let mip_other = MipParamsKernel {
            threshold_cents: d(100_000),
            step_cents: d(1_000),
        };
        assert_eq!(
            compute_scha_mip_deduction(d(2_000), d(100_000), mip_other),
            d(2_000)
        );
        // $100,001 -> 1 step (10% disallowed) -> $1,800
        assert_eq!(
            compute_scha_mip_deduction(d(2_000), 10_000_100, mip_other),
            d(1_800)
        );
        // $115,000 -> capped at 10 steps (100% disallowed) -> $0
        assert_eq!(
            compute_scha_mip_deduction(d(2_000), d(115_000), mip_other),
            0
        );
        // MFS: $50k threshold, $500 step -> $50,600 is 2 steps (20% disallowed)
        let mip_mfs = MipParamsKernel {
            threshold_cents: d(50_000),
            step_cents: d(500),
        };
        assert_eq!(
            compute_scha_mip_deduction(d(1_000), d(50_600), mip_mfs),
            d(800)
        );
    }

    #[test]
    fn scha_charity_caps_fifo_and_floor() {
        let cp = CharityParamsKernel {
            cash_rate: normalize_rate(60, 100),
            ordinary_rate: normalize_rate(50, 100),
            other_rate: normalize_rate(30, 100),
            capital_gain_other_rate: normalize_rate(20, 100),
            agi_floor_rate: normalize_rate(5, 1000),
        };
        let gifts = CharityGiftsKernel {
            cash_first_cents: d(50_000),
            ordinary_first_cents: d(20_000),
            ordinary_other_cents: 0,
            capital_gain_first_cents: 0,
            capital_gain_other_cents: d(5_000),
        };
        let carryovers = CharityCarryoversKernel {
            cash_first: [d(3_000), d(2_000), 0, 0, 0],
            ordinary_first: [0; 5],
            ordinary_other: [0; 5],
            capital_gain_first: [0; 5],
            capital_gain_other: [0; 5],
        };
        // AGI $100k: cap60=$60k, cap50=$50k, cap30=$30k, cap20=$20k, floor=$500
        // cash_first: $50k allowed, $10k avail for carryover -> $3k (2021) + $2k (2022) absorbed = $5k
        // ordinary_first: l16 = max(0, $50k - $50k - $5k) = $0 -> $20k excess
        // capital_gain_other: l34 = $0 -> $5k excess
        // floor $500 absorbed by cash_first (G) (no excess on cash_first -> not carried forward)
        let out = compute_scha_charity_worksheet(d(100_000), gifts, carryovers, cp);
        assert_eq!(out.floor_cents, d(500));
        assert_eq!(out.floor_out.after_floor_cents[4], d(49_500));
        assert_eq!(out.floor_out.carryforward_2026_cents[4], 0);
        assert_eq!(out.l13_current_year_cents, d(49_500));
        assert_eq!(out.l14_carryover_cents, d(5_000));
        assert_eq!(out.l15_total_cents, d(54_500));
        assert_eq!(out.expired_2021_cents, 0);
        assert_eq!(out.carryforward_2027_total_cents, d(25_000));

        // Direct floor ordering test: (D) -> (C) -> (B) -> (A) -> (G) with § 170(d)(1)(C) addback
        let f = apply_scha_charity_floor(
            d(1_000),
            [d(400), d(1_000), 0, 0, d(5_000)],
            [d(200), 0, 0, 0, 0],
        );
        assert_eq!(f.absorbed_floor_cents, [d(400), d(600), 0, 0, 0]);
        assert_eq!(f.after_floor_cents, [0, d(400), 0, 0, d(5_000)]);
        // (D) had pct_excess > 0 so $400 floor is added back ($600); (C) had pct_excess == 0 so $0
        assert_eq!(f.carryforward_2026_cents, [d(600), 0, 0, 0, 0]);
        assert_eq!(f.total_after_floor_cents, d(5_400));
    }

    #[test]
    fn schc_profit_expenses_and_simplified_home_office() {
        assert_eq!(
            compute_schc_gross_profit(d(120_000), d(5_000), d(35_000)),
            d(80_000)
        );
        assert_eq!(
            compute_schc_gross_income(d(120_000), d(5_000), d(35_000), d(2_000)),
            d(82_000)
        );
        // Meals 50% rounded to the cent: $100.01 * 1/2 = $50.005 -> $50.01
        let part_ii = [d(1_000), d(2_500)];
        assert_eq!(
            compute_schc_total_expenses(d(500), d(1_200), d(300), d(200), &part_ii, 10_001),
            d(5_700) + 5_001
        );
        assert_eq!(
            compute_schc_tentative_profit(d(50_000), d(30_000)),
            d(20_000)
        );
        assert_eq!(compute_schc_net_profit(d(20_000), d(1_500)), d(18_500));

        let sp = SimplifiedHomeParamsKernel {
            rate_per_sqft_cents: d(5),
            max_sqft: 300,
            months_per_year: 12,
        };
        // Annual 350 sq ft capped at 300 -> $1,500; profit $1,000 limits to $1,000
        let h1 = compute_schc_simplified_home_office(d(1_000), 350, &[], 0, ExactRate::ONE, sp);
        assert_eq!(h1.l2_floor, 300);
        assert_eq!(h1.l4_cents, d(1_500));
        assert_eq!(h1.l5_cents, d(1_000));
        // Negative tentative profit -> $0
        let h_neg = compute_schc_simplified_home_office(d(-500), 200, &[], 0, ExactRate::ONE, sp);
        assert_eq!(h_neg.l5_cents, 0);
        // Prior business used 200 sq ft -> remaining cap 100 sq ft -> $500
        let h2 = compute_schc_simplified_home_office(d(5_000), 250, &[], 200, ExactRate::ONE, sp);
        assert_eq!(h2.l2_floor, 100);
        assert_eq!(h2.l5_cents, d(500));
        // Monthly average with 6 months at 200 sq ft = 100 sq ft average -> $500
        let months = [200, 200, 200, 200, 200, 200];
        let h3 = compute_schc_simplified_home_office(d(5_000), 0, &months, 0, ExactRate::ONE, sp);
        assert_eq!(h3.l2_floor, 100);
        assert_eq!(h3.l5_cents, d(500));
        // Non-exclusive daycare 50%: $5.00 * 0.50 = $2.50 * 200 = $500
        let h4 =
            compute_schc_simplified_home_office(d(5_000), 200, &[], 0, normalize_rate(1, 2), sp);
        assert_eq!(h4.l3c_cents, 250);
        assert_eq!(h4.l5_cents, d(500));
    }

    #[test]
    fn sche_depreciation_net_and_special_allowance() {
        // Domestic 27.5-yr GDS: prior year full 2/55; 2026 Jan mid-month 23/660
        assert_eq!(
            compute_sche_domestic_gds_2026(d(275_000), 2020, 6),
            Some(d(10_000))
        );
        assert_eq!(
            compute_sche_domestic_gds_2026(d(660_000), 2026, 1),
            Some(d(23_000))
        );
        assert_eq!(compute_sche_domestic_gds_2026(d(275_000), 1995, 1), None);

        // Foreign ADS 40-yr (Aug 2016)
        assert_eq!(
            compute_sche_foreign_ads_2026(d(480_000), d(112_500), 2016, 8, 40),
            d(12_000)
        );
        // Foreign ADS 30-yr (placed in service Jul 2026: 11/720)
        assert_eq!(
            compute_sche_foreign_ads_2026(d(720_000), 0, 2026, 7, 30),
            d(11_000)
        );

        let exp = [d(1_000), d(5_000), d(2_000)];
        assert_eq!(compute_sche_rental_total_expenses(&exp), d(8_000));
        assert_eq!(compute_sche_rental_net(d(20_000), d(8_000)), d(12_000));
        assert_eq!(compute_sche_deductible_loss(d(5_000), true, d(5_000)), 0);
        assert_eq!(
            compute_sche_deductible_loss(d(-10_000), false, 0),
            d(10_000)
        );
        assert_eq!(
            compute_sche_deductible_loss(d(-10_000), true, d(6_000)),
            d(6_000)
        );
        assert_eq!(
            compute_sche_unallowed_carryforward(d(5_000), true, d(4_000)),
            0
        );
        assert_eq!(
            compute_sche_unallowed_carryforward(d(-10_000), false, d(4_000)),
            0
        );
        assert_eq!(
            compute_sche_unallowed_carryforward(d(-10_000), true, d(4_000)),
            d(4_000)
        );
        assert_eq!(
            compute_sche_l24_rental_and_royalty_income(&[d(5_000), d(-3_000), d(2_000)], d(1_000)),
            d(8_000)
        );
        assert_eq!(compute_sche_part_net(d(15_000), d(4_000)), d(11_000));
        assert_eq!(
            compute_sche_total_income(d(1_000), d(2_000), d(-500)),
            d(2_500)
        );

        // IRC § 469(i) $25,000 special allowance & $100k-$150k 50% phase-out
        let rp = RentalSpecialAllowanceParams {
            max_allowance_cents: d(25_000),
            phaseout_ceiling_cents: d(150_000),
            phaseout_rate: normalize_rate(50, 100),
        };
        let a1 = compute_sche_special_allowance(d(30_000), d(100_000), rp);
        assert_eq!(a1.special_allowance_cents, d(25_000));
        assert_eq!(a1.unallowed_loss_cents, d(5_000));
        let a2 = compute_sche_special_allowance(d(30_000), d(125_000), rp);
        assert_eq!(a2.special_allowance_cents, d(12_500));
        assert_eq!(a2.unallowed_loss_cents, d(17_500));
        let a3 = compute_sche_special_allowance(d(30_000), d(150_000), rp);
        assert_eq!(a3.special_allowance_cents, 0);
        assert_eq!(a3.unallowed_loss_cents, d(30_000));
        // Loss smaller than allowance
        let a4 = compute_sche_special_allowance(d(8_000), d(100_000), rp);
        assert_eq!(a4.special_allowance_cents, d(8_000));
        assert_eq!(a4.unallowed_loss_cents, 0);
        // MFS lived apart ($12,500, $50k-$75k)
        let rp_mfs_apart = RentalSpecialAllowanceParams {
            max_allowance_cents: d(12_500),
            phaseout_ceiling_cents: d(75_000),
            phaseout_rate: normalize_rate(50, 100),
        };
        assert_eq!(
            compute_sche_special_allowance(d(20_000), d(62_500), rp_mfs_apart)
                .special_allowance_cents,
            d(6_250)
        );
        // MFS lived together ($0)
        let rp_mfs_together = RentalSpecialAllowanceParams {
            max_allowance_cents: 0,
            phaseout_ceiling_cents: 0,
            phaseout_rate: normalize_rate(50, 100),
        };
        assert_eq!(
            compute_sche_special_allowance(d(20_000), d(40_000), rp_mfs_together)
                .special_allowance_cents,
            0
        );
    }
}
