//! Pure `#![no_std]` Wave 2C-B kernels: QBI (Forms 8995 / 8995-A), Premium Tax Credit
//! (Form 8962), Alternative Minimum Tax (Form 6251), Health Savings Accounts (Form 8889),
//! Saver's Credit (Form 8880), Retirement / Form 8606 pro-rata basis, and Form 5329 additional
//! taxes.
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target:
//! - Zero `std`, zero `alloc`, zero `serde`, zero `Hash`.
//! - Only `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on structs and enums.
//! - Explicit `while` loops, slice indexing, fixed-size arrays, primitive integer arithmetic,
//!   [`t4a_money_core`] helpers, and `crate::{min_i64, max_i64, min_u32}`.

use t4a_money_core::{
    ExactRate, abs_i64, clamp_unit_rate, mul_rate_cents, mul_rate_dollars_cents,
    non_negative_cents, normalize_rate, round_dollars_cents, round_rate_places,
};

use crate::{max_i64, min_i64};

// ============================================================================
// 1. Form 8995 — Simplified Qualified Business Income Deduction
//    (IRC § 199A(a), (i); Rev. Proc. 2025-32 § 4.26; P.L. 119-21 § 70105;
//     irs.i8995.2025)
// ============================================================================

/// Parameters for Form 8995 simplified QBI deduction in cents and exact rational rate
/// (`congress.usc26.2026 § 199A(a),(i); irs.rp-25-32.2025 § 4.26; congress.pl119-21.2025 § 70105`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995Params {
    pub qbi_rate: ExactRate,
    pub active_qbi_min_threshold_cents: i64,
    pub active_qbi_min_deduction_cents: i64,
}

/// Output summary of Form 8995 lines 4, 5, 9, 10, 13, 14, and 15 in cents
/// (`irs.i8995.2025; congress.usc26.2026 § 199A(a),(i)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995Result {
    pub l4_cents: i64,
    pub l5_cents: i64,
    pub l9_cents: i64,
    pub l10_cents: i64,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l15_cents: i64,
}

/// Computes a single Schedule C business's QBI (Form 8995 line 1(c)) in cents:
/// net profit less allocable deductible half of SE tax, allocable SE health insurance deduction,
/// and excluded IRC § 224 qualified tips (`irs.i8995.2025; congress.usc26.2026 § 199A`).
pub fn compute_f8995_business_qbi(
    net_profit_cents: i64,
    person_net_profit_cents: i64,
    person_se_tax_cents: i64,
    total_net_profit_cents: i64,
    total_se_hi_cents: i64,
    excluded_tips_cents: i64,
) -> i64 {
    let se_tax_ded = if net_profit_cents > 0 && person_net_profit_cents > 0 {
        let half_se = round_dollars_cents(mul_rate_cents(
            person_se_tax_cents,
            ExactRate { num: 1, den: 2 },
        ));
        let denom = person_net_profit_cents as i128;
        let numer = (half_se as i128) * (net_profit_cents as i128) + denom / 2;
        round_dollars_cents((numer / denom) as i64)
    } else {
        0
    };
    let se_hi = if net_profit_cents > 0 && total_net_profit_cents > 0 {
        let denom = total_net_profit_cents as i128;
        let numer = (total_se_hi_cents as i128) * (net_profit_cents as i128) + denom / 2;
        round_dollars_cents((numer / denom) as i64)
    } else {
        0
    };
    net_profit_cents - se_tax_ded - se_hi - non_negative_cents(excluded_tips_cents)
}

/// Computes a 20% QBI component rounded to the cent then to whole dollars
/// (`max(0, round(rate * base))`) for Form 8995 lines 5, 9, and 14
/// (`congress.usc26.2026 § 199A(a); irs.i8995.2025`).
pub fn compute_f8995_component(base_cents: i64, qbi_rate: ExactRate) -> i64 {
    round_dollars_cents(mul_rate_cents(non_negative_cents(base_cents), qbi_rate))
}

/// Computes Form 8995 line 9 (20% REIT/PTP component after prior-year REIT/PTP loss carryforward)
/// (`congress.usc26.2026 § 199A(b)(1)(B); irs.i8995.2025`).
pub fn compute_f8995_reit_ptp_component(
    reit_ptp_cents: i64,
    prior_reit_loss_cents: i64,
    qbi_rate: ExactRate,
) -> i64 {
    compute_f8995_component(reit_ptp_cents - abs_i64(prior_reit_loss_cents), qbi_rate)
}

/// Computes Form 8995 line 15: `min(line 10, line 14)`, with the IRC § 199A(i) minimum active
/// deduction override (`$400` when active § 469(h) QBI >= `$1,000`)
/// (`congress.usc26.2026 § 199A(a),(i); congress.pl119-21.2025 § 70105`).
pub fn compute_f8995_deduction(
    l10_cents: i64,
    l14_cents: i64,
    active_qbi_cents: i64,
    params: F8995Params,
) -> i64 {
    let active_min_applies = active_qbi_cents >= params.active_qbi_min_threshold_cents;
    if l10_cents == 0 && !active_min_applies {
        return 0;
    }
    let standard = min_i64(l10_cents, l14_cents);
    if active_min_applies {
        max_i64(standard, params.active_qbi_min_deduction_cents)
    } else {
        standard
    }
}

/// Computes the complete simplified Form 8995 QBI deduction (`l4..l15`) over a slice of
/// business QBI amounts (`congress.usc26.2026 § 199A(a),(i); irs.i8995.2025`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f8995_simplified(
    business_qbis: &[i64],
    prior_qbi_loss_cents: i64,
    reit_ptp_cents: i64,
    prior_reit_loss_cents: i64,
    taxable_before_qbi_cents: i64,
    net_cap_gain_cents: i64,
    active_qbi_cents: i64,
    params: F8995Params,
) -> F8995Result {
    let mut sum_biz: i64 = 0;
    let mut i: usize = 0;
    while i < business_qbis.len() {
        sum_biz += business_qbis[i];
        i += 1;
    }
    let l4_cents = sum_biz - abs_i64(prior_qbi_loss_cents);
    let l5_cents = compute_f8995_component(l4_cents, params.qbi_rate);
    let l9_cents =
        compute_f8995_reit_ptp_component(reit_ptp_cents, prior_reit_loss_cents, params.qbi_rate);
    let l10_cents = l5_cents + l9_cents;
    let l13_cents = non_negative_cents(taxable_before_qbi_cents - net_cap_gain_cents);
    let l14_cents = compute_f8995_component(l13_cents, params.qbi_rate);
    let l15_cents = compute_f8995_deduction(l10_cents, l14_cents, active_qbi_cents, params);
    F8995Result {
        l4_cents,
        l5_cents,
        l9_cents,
        l10_cents,
        l13_cents,
        l14_cents,
        l15_cents,
    }
}

// ============================================================================
// 2. Form 8995-A — W-2 / UBIA Wage Limit & SSTB Phase-In
//    (IRC § 199A; Rev. Proc. 2025-32 § 4.26; P.L. 119-21 § 70105;
//     irs.dft.f8995a.2026; irs.dft.i8995a.2026)
// ============================================================================

/// Filing-status-specific parameters for Form 8995-A in cents and exact rational rates
/// (`congress.usc26.2026 § 199A; irs.rp-25-32.2025 § 4.26; congress.pl119-21.2025 § 70105`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995AParamsKernel {
    pub threshold_cents: i64,
    pub phasein_range_cents: i64,
    pub qbi_rate: ExactRate,
    pub w2_only_rate: ExactRate,
    pub w2_mixed_rate: ExactRate,
    pub ubia_rate: ExactRate,
    pub active_qbi_min_threshold_cents: i64,
    pub active_qbi_min_deduction_cents: i64,
}

/// Per-business raw inputs before Schedule A (SSTB) and Schedule C (loss netting)
/// (`irs.dft.f8995a.2026, Schedules A & C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995ABizInput {
    pub raw_qbi_cents: i64,
    pub raw_w2_wages_cents: i64,
    pub raw_ubia_cents: i64,
    pub is_sstb: bool,
    pub is_active: bool,
}

/// Per-business Form 8995-A Part II & III output lines in cents
/// (`irs.dft.f8995a.2026, Parts II-III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995ABizOutput {
    pub l2_cents: i64,
    pub l3_cents: i64,
    pub l4_cents: i64,
    pub l5_cents: i64,
    pub l6_cents: i64,
    pub l7_cents: i64,
    pub l8_cents: i64,
    pub l9_cents: i64,
    pub l10_cents: i64,
    pub l11_cents: i64,
    pub l12_cents: i64,
    pub l13_cents: i64,
    pub l15_cents: i64,
}

impl F8995ABizOutput {
    pub const ZERO: Self = Self {
        l2_cents: 0,
        l3_cents: 0,
        l4_cents: 0,
        l5_cents: 0,
        l6_cents: 0,
        l7_cents: 0,
        l8_cents: 0,
        l9_cents: 0,
        l10_cents: 0,
        l11_cents: 0,
        l12_cents: 0,
        l13_cents: 0,
        l15_cents: 0,
    };
}

/// Summary output for Form 8995-A Schedule C line 6 and Part IV lines 16, 28..42 in cents
/// (`irs.dft.f8995a.2026, pp. 1-2; irs.dft.i8995a.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8995ASummaryOutput {
    pub phasein_pct: ExactRate,
    pub sstb_applicable_pct: ExactRate,
    pub schc_l6_carryforward_cents: i64,
    pub l16_cents: i64,
    pub l28_cents: i64,
    pub l29_cents: i64,
    pub l30_cents: i64,
    pub l31_cents: i64,
    pub l32_cents: i64,
    pub l33_cents: i64,
    pub l36_cents: i64,
    pub l37_cents: i64,
    pub l39_cents: i64,
    pub l40_cents: i64,
    pub l41_cents: i64,
    pub l42_cents: i64,
}

impl F8995ASummaryOutput {
    pub const ZERO: Self = Self {
        phasein_pct: ExactRate::ZERO,
        sstb_applicable_pct: ExactRate::ZERO,
        schc_l6_carryforward_cents: 0,
        l16_cents: 0,
        l28_cents: 0,
        l29_cents: 0,
        l30_cents: 0,
        l31_cents: 0,
        l32_cents: 0,
        l33_cents: 0,
        l36_cents: 0,
        l37_cents: 0,
        l39_cents: 0,
        l40_cents: 0,
        l41_cents: 0,
        l42_cents: 0,
    };
}

/// Computes the Form 8995-A phase-in percentage rounded to 4 decimal places and clamped to `[0, 1]`
/// (`congress.usc26.2026 § 199A(b)(3)(B); irs.dft.i8995a.2026`).
pub fn compute_f8995a_phasein_pct(
    ti_cents: i64,
    threshold_cents: i64,
    phasein_range_cents: i64,
) -> ExactRate {
    let above_thresh = ti_cents > threshold_cents;
    let above_ceiling = ti_cents >= threshold_cents + phasein_range_cents;
    let in_phasein = above_thresh && !above_ceiling;
    if in_phasein {
        if phasein_range_cents == 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate(
                    (ti_cents - threshold_cents) as i128,
                    phasein_range_cents as i128,
                ),
                4,
            ))
        }
    } else if above_ceiling {
        ExactRate::ONE
    } else {
        ExactRate::ZERO
    }
}

/// Computes the Schedule A SSTB applicable percentage (`1 - phasein_pct` inside the phase-in
/// window, `1` below threshold, `0` at or above ceiling)
/// (`congress.usc26.2026 § 199A(d)(3); irs.dft.f8995a.2026, Schedule A`).
pub fn compute_f8995a_sstb_pct(
    above_thresh: bool,
    above_ceiling: bool,
    phasein_pct: ExactRate,
) -> ExactRate {
    if !above_thresh {
        ExactRate::ONE
    } else if above_ceiling {
        ExactRate::ZERO
    } else {
        clamp_unit_rate(normalize_rate(
            phasein_pct.den - phasein_pct.num,
            phasein_pct.den,
        ))
    }
}

/// Scales a signed cent amount by `rate`, rounding directly to whole dollars half away from zero
/// (preserving sign symmetry for negative QBI amounts)
/// (`irs.dft.i8995a.2026, Schedule A`).
pub fn scale_signed_dollars_cents(amount_cents: i64, rate: ExactRate) -> i64 {
    if rate.num == rate.den && rate.den != 0 {
        amount_cents
    } else if rate.num == 0 {
        0
    } else if amount_cents < 0 {
        -mul_rate_dollars_cents(-amount_cents, rate)
    } else {
        mul_rate_dollars_cents(amount_cents, rate)
    }
}

/// Computes Form 8995-A Parts II & III (W-2 wage / UBIA limitation and phase-in reduction)
/// for a single business with positive adjusted QBI
/// (`congress.usc26.2026 § 199A(b)(2)-(3); irs.dft.f8995a.2026, Parts II-III`).
pub fn compute_f8995a_business(
    adj_qbi_cents: i64,
    eff_w2_cents: i64,
    eff_ubia_cents: i64,
    above_thresh: bool,
    in_phasein: bool,
    phasein_pct: ExactRate,
    p: F8995AParamsKernel,
) -> F8995ABizOutput {
    if adj_qbi_cents <= 0 {
        return F8995ABizOutput::ZERO;
    }
    let l3_cents = mul_rate_dollars_cents(adj_qbi_cents, p.qbi_rate);
    if !above_thresh {
        return F8995ABizOutput {
            l2_cents: adj_qbi_cents,
            l3_cents,
            l4_cents: eff_w2_cents,
            l5_cents: 0,
            l6_cents: 0,
            l7_cents: eff_ubia_cents,
            l8_cents: 0,
            l9_cents: 0,
            l10_cents: 0,
            l11_cents: 0,
            l12_cents: 0,
            l13_cents: l3_cents,
            l15_cents: l3_cents,
        };
    }
    let l4_cents = eff_w2_cents;
    let l5_cents = mul_rate_dollars_cents(l4_cents, p.w2_only_rate);
    let l6_cents = mul_rate_dollars_cents(l4_cents, p.w2_mixed_rate);
    let l7_cents = eff_ubia_cents;
    let l8_cents = mul_rate_dollars_cents(l7_cents, p.ubia_rate);
    let l9_cents = l6_cents + l8_cents;
    let l10_cents = max_i64(l5_cents, l9_cents);
    let l11_cents = min_i64(l3_cents, l10_cents);
    let l12_cents = if in_phasein && l10_cents < l3_cents {
        let l19 = l3_cents - l10_cents;
        let l25 = mul_rate_dollars_cents(l19, phasein_pct);
        non_negative_cents(l3_cents - l25)
    } else {
        0
    };
    let l13_cents = max_i64(l11_cents, l12_cents);
    F8995ABizOutput {
        l2_cents: adj_qbi_cents,
        l3_cents,
        l4_cents,
        l5_cents,
        l6_cents,
        l7_cents,
        l8_cents,
        l9_cents,
        l10_cents,
        l11_cents,
        l12_cents,
        l13_cents,
        l15_cents: l13_cents,
    }
}

/// Computes Form 8995-A Schedules A & C, Parts II–III (written into `biz_out`), and Part IV
/// (`l28..l42`) using zero heap allocation
/// (`congress.usc26.2026 § 199A; irs.dft.f8995a.2026, pp. 1-2; irs.dft.i8995a.2026, pp. 2-11`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f8995a(
    ti_cents: i64,
    f8995_l14_cents: i64,
    prior_loss_cents: i64,
    reit_ptp_cents: i64,
    reit_prior_loss_cents: i64,
    businesses: &[F8995ABizInput],
    biz_out: &mut [F8995ABizOutput],
    p: F8995AParamsKernel,
) -> F8995ASummaryOutput {
    let mut j: usize = 0;
    while j < biz_out.len() {
        biz_out[j] = F8995ABizOutput::ZERO;
        j += 1;
    }

    let above_thresh = ti_cents > p.threshold_cents;
    let above_ceiling = ti_cents >= p.threshold_cents + p.phasein_range_cents;
    let in_phasein = above_thresh && !above_ceiling;

    let phasein_pct =
        compute_f8995a_phasein_pct(ti_cents, p.threshold_cents, p.phasein_range_cents);
    let sstb_pct = compute_f8995a_sstb_pct(above_thresh, above_ceiling, phasein_pct);

    // Pass 1: Schedule A SSTB scaling totals for Schedule C loss netting.
    let mut curr_losses: i64 = 0;
    let mut total_pos: i64 = 0;
    let mut i: usize = 0;
    while i < businesses.len() {
        let b = businesses[i];
        let app_pct = if !b.is_sstb { ExactRate::ONE } else { sstb_pct };
        let eff_qbi = scale_signed_dollars_cents(b.raw_qbi_cents, app_pct);
        if eff_qbi < 0 {
            curr_losses += -eff_qbi;
        } else if eff_qbi > 0 {
            total_pos += eff_qbi;
        }
        i += 1;
    }

    let loss_pool = abs_i64(prior_loss_cents) + curr_losses;
    let schc_l6_carryforward_cents = if loss_pool >= total_pos {
        loss_pool - total_pos
    } else {
        0
    };

    // Pass 2: Proportional loss reduction + Parts II–III per business.
    let mut l16_cents: i64 = 0;
    let mut active_qbi_sum: i64 = 0;
    if loss_pool < total_pos {
        i = 0;
        while i < businesses.len() {
            let b = businesses[i];
            let app_pct = if !b.is_sstb { ExactRate::ONE } else { sstb_pct };
            let eff_qbi = scale_signed_dollars_cents(b.raw_qbi_cents, app_pct);
            if eff_qbi > 0 {
                let adj_qbi = if loss_pool > 0 {
                    let share = normalize_rate(eff_qbi as i128, total_pos as i128);
                    let reduction = mul_rate_dollars_cents(loss_pool, share);
                    non_negative_cents(eff_qbi - reduction)
                } else {
                    eff_qbi
                };
                if b.is_active {
                    active_qbi_sum += adj_qbi;
                }
                if adj_qbi > 0 {
                    let eff_w2 =
                        mul_rate_dollars_cents(non_negative_cents(b.raw_w2_wages_cents), app_pct);
                    let eff_ubia =
                        mul_rate_dollars_cents(non_negative_cents(b.raw_ubia_cents), app_pct);
                    let entry = compute_f8995a_business(
                        adj_qbi,
                        eff_w2,
                        eff_ubia,
                        above_thresh,
                        in_phasein,
                        phasein_pct,
                        p,
                    );
                    l16_cents += entry.l15_cents;
                    if i < biz_out.len() {
                        biz_out[i] = entry;
                    }
                }
            }
            i += 1;
        }
    }

    // Part IV (lines 28..42)
    let l28_cents = reit_ptp_cents;
    let l29_cents = -abs_i64(reit_prior_loss_cents);
    let net_reit = l28_cents + l29_cents;
    let l30_cents = non_negative_cents(net_reit);
    let l31_cents = mul_rate_dollars_cents(l30_cents, p.qbi_rate);
    let l32_cents = l16_cents + l31_cents;
    let l33_cents = ti_cents;
    let l36_cents = f8995_l14_cents;
    let l37_cents = min_i64(l32_cents, l36_cents);
    let l39_cents = l37_cents;
    let l40_cents = if active_qbi_sum >= p.active_qbi_min_threshold_cents {
        p.active_qbi_min_deduction_cents
    } else {
        0
    };
    let l41_cents = max_i64(l39_cents, l40_cents);
    let l42_cents = non_negative_cents(-net_reit);

    F8995ASummaryOutput {
        phasein_pct,
        sstb_applicable_pct: sstb_pct,
        schc_l6_carryforward_cents,
        l16_cents,
        l28_cents,
        l29_cents,
        l30_cents,
        l31_cents,
        l32_cents,
        l33_cents,
        l36_cents,
        l37_cents,
        l39_cents,
        l40_cents,
        l41_cents,
        l42_cents,
    }
}

// ============================================================================
// 3. Form 8962 — Premium Tax Credit (PTC) & Excess APTC Repayment
//    (IRC § 36B; Rev. Proc. 2025-25 § 3.01; irs.dft.f8962.2026;
//     irs.dft.i8962.2026)
// ============================================================================

/// One annual (`l11`) or monthly (`l12..l23`) Form 8962 Part II row in cents
/// (`irs.dft.f8962.2026, Part II`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8962RowKernel {
    pub a_cents: i64,
    pub b_cents: i64,
    pub c_cents: i64,
    pub d_cents: i64,
    pub e_cents: i64,
    pub f_cents: i64,
}

impl F8962RowKernel {
    pub const ZERO: Self = Self {
        a_cents: 0,
        b_cents: 0,
        c_cents: 0,
        d_cents: 0,
        e_cents: 0,
        f_cents: 0,
    };
}

/// Output of Form 8962 lines 8a, 8b, 11, 12..23, and 24..27 in cents
/// (`irs.dft.f8962.2026, Parts I-III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8962ReconciliationKernel {
    pub l8a_cents: i64,
    pub l8b_cents: i64,
    pub l11: F8962RowKernel,
    pub months: [F8962RowKernel; 12],
    pub l24_cents: i64,
    pub l25_cents: i64,
    pub l26_cents: i64,
    pub l27_cents: i64,
}

/// Computes the Federal Poverty Line amount (Form 8962 line 4) from a Table 1-1 / 1-2 / 1-3 array
/// (`base[0..8]` for family sizes 1–8 plus per-additional-person increment)
/// (`irs.dft.i8962.2026, Tables 1-1..1-3; congress.usc26.2026 § 36B(d)(3)`).
pub fn compute_f8962_fpl(
    base: &[i64; 8],
    additional_per_person_cents: i64,
    family_size: i64,
) -> i64 {
    if family_size <= 0 {
        return 0;
    }
    if family_size <= 8 {
        return base[(family_size - 1) as usize];
    }
    let extra = family_size - 8;
    base[7] + additional_per_person_cents * extra
}

/// Computes Form 8962 line 5 household income as a truncated whole percentage of FPL
/// (returning `ineligible_cliff_pct` when `fpl <= 0` or `household_income > 400% FPL`)
/// (`irs.dft.i8962.2026, Worksheet 2; congress.usc26.2026 § 36B(c)(1)(A)`).
pub fn compute_f8962_fpl_pct(
    household_income_cents: i64,
    fpl_cents: i64,
    ineligible_cliff_pct: i64,
) -> i64 {
    if fpl_cents <= 0 || (household_income_cents as i128) > (fpl_cents as i128) * 4 {
        ineligible_cliff_pct
    } else {
        (((household_income_cents as i128) * 100) / (fpl_cents as i128)) as i64
    }
}

/// Looks up the Form 8962 line 7 applicable figure from Table 2
/// (`irs.rp-25-25.2025 § 3.01; irs.dft.i8962.2026, Table 2`).
pub fn lookup_f8962_applicable_figure(
    fpl_pct: i64,
    table2_start_pct: i64,
    max_fpl_pct: i64,
    below_133_figure: ExactRate,
    ceiling_figure: ExactRate,
    table2_figures: &[ExactRate],
) -> ExactRate {
    if fpl_pct > max_fpl_pct {
        return ExactRate::ZERO;
    }
    if fpl_pct < table2_start_pct {
        return below_133_figure;
    }
    let idx = (fpl_pct - table2_start_pct) as usize;
    if idx < table2_figures.len() {
        table2_figures[idx]
    } else {
        ceiling_figure
    }
}

/// Computes Form 8962 line 2a (taxpayer MAGI) and line 3 (household income), each rounded to whole
/// dollars (`congress.usc26.2026 § 36B(d)(2); irs.dft.i8962.2026, Lines 2a-3`).
pub fn compute_f8962_household_income(
    agi_cents: i64,
    tax_exempt_interest_cents: i64,
    f2555_excluded_cents: i64,
    ss_gross_cents: i64,
    ss_taxable_cents: i64,
    dependents_magi_cents: i64,
) -> (i64, i64) {
    let nontaxable_ss = non_negative_cents(ss_gross_cents - ss_taxable_cents);
    let l2a_cents = round_dollars_cents(
        agi_cents + tax_exempt_interest_cents + f2555_excluded_cents + nontaxable_ss,
    );
    let l3_cents = round_dollars_cents(non_negative_cents(l2a_cents + dependents_magi_cents));
    (l2a_cents, l3_cents)
}

/// Computes a single Form 8962 annual or monthly calculation row (`a..f`)
/// (`irs.dft.f8962.2026, Part II; congress.usc26.2026 § 36B(b)(2)`).
pub fn compute_f8962_row(
    raw_a_cents: i64,
    raw_b_cents: i64,
    raw_f_cents: i64,
    contrib_cents: i64,
    eligible: bool,
) -> F8962RowKernel {
    let a = round_dollars_cents(raw_a_cents);
    let b = round_dollars_cents(raw_b_cents);
    let f = round_dollars_cents(raw_f_cents);
    let f_pos = crate::penalties_and_intake::is_positive_cents(f);
    let active = a > 0 || b > 0 || f_pos;
    let (c, d, e) = if active && eligible {
        let col_c = if a == 0 && b == 0 { 0 } else { contrib_cents };
        let col_d = non_negative_cents(b - col_c);
        let col_e = min_i64(a, col_d);
        (col_c, col_d, col_e)
    } else {
        (0, 0, 0)
    };
    F8962RowKernel {
        a_cents: a,
        b_cents: b,
        c_cents: c,
        d_cents: d,
        e_cents: e,
        f_cents: f,
    }
}

/// Computes Form 8962 lines 8a, 8b, annual row 11 or monthly rows 12..23, total PTC (line 24),
/// total APTC (line 25), net PTC (line 26), and excess APTC repayment (line 27 — uncapped in
/// TY2026) (`congress.usc26.2026 § 36B(b),(f); irs.dft.f8962.2026, Parts I-III`).
#[allow(clippy::too_many_arguments)]
pub fn compute_f8962_reconciliation(
    l3_cents: i64,
    applicable_figure: ExactRate,
    eligible: bool,
    has_monthly: bool,
    ann_a_cents: i64,
    ann_b_cents: i64,
    ann_c_cents: i64,
    mon_a_cents: &[i64; 12],
    mon_b_cents: &[i64; 12],
    mon_c_cents: &[i64; 12],
) -> F8962ReconciliationKernel {
    let l8a_cents = if eligible {
        mul_rate_dollars_cents(l3_cents, applicable_figure)
    } else {
        0
    };
    let l8b_cents = if eligible {
        mul_rate_dollars_cents(l8a_cents, ExactRate { num: 1, den: 12 })
    } else {
        0
    };

    let mut l11 = F8962RowKernel::ZERO;
    let mut months = [F8962RowKernel::ZERO; 12];
    let mut l24_cents: i64 = 0;
    let l25_cents: i64;

    if has_monthly {
        let mut aptc_sum: i64 = 0;
        let mut m: usize = 0;
        while m < 12 {
            let row = compute_f8962_row(
                mon_a_cents[m],
                mon_b_cents[m],
                mon_c_cents[m],
                l8b_cents,
                eligible,
            );
            months[m] = row;
            l24_cents += row.e_cents;
            aptc_sum += row.f_cents;
            m += 1;
        }
        l25_cents = aptc_sum;
    } else {
        l11 = compute_f8962_row(ann_a_cents, ann_b_cents, ann_c_cents, l8a_cents, eligible);
        l24_cents = l11.e_cents;
        l25_cents = l11.f_cents;
    }

    if !eligible {
        l24_cents = 0;
    }

    let l26_cents = non_negative_cents(l24_cents - l25_cents);
    let l27_cents = non_negative_cents(l25_cents - l24_cents);

    F8962ReconciliationKernel {
        l8a_cents,
        l8b_cents,
        l11,
        months,
        l24_cents,
        l25_cents,
        l26_cents,
        l27_cents,
    }
}

// ============================================================================
// 4. Form 6251 — Alternative Minimum Tax (AMT)
//    (IRC §§ 55, 56(b)(1)(D); Rev. Proc. 2025-32 §§ 4.10-4.11;
//     P.L. 119-21 § 70107; irs.i6251.2025)
// ============================================================================

/// Filing-status-specific AMT two-tier ordinary bracket parameters (26% / 28%)
/// (`congress.usc26.2026 § 55(b)(1)(A); irs.rp-25-32.2025 § 4.10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmtBracketParams {
    pub breakpoint_cents: i64,
    pub breakpoint_offset_cents: i64,
    pub rate_26: ExactRate,
    pub rate_28: ExactRate,
}

/// Parameters for Form 6251 Part III tentative minimum tax with preferential capital gains
/// (`congress.usc26.2026 § 55(b)(3); irs.f6251.2025, Part III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmtTmtParams {
    pub brackets: AmtBracketParams,
    pub zero_ceiling_cents: i64,
    pub fifteen_ceiling_cents: i64,
    pub rate_fifteen: ExactRate,
    pub rate_twenty: ExactRate,
    pub rate_unrecaptured_1250: ExactRate,
}

/// Inputs for Form 6251 line 7 / Part III tentative minimum tax computation
/// (`irs.f6251.2025, Line 7 & Part III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmtTmtInput {
    pub amt_taxable_excess_cents: i64,
    pub has_preferential_income: bool,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l10_cap_cents: i64,
    pub l20_ord_cents: i64,
    pub l27_ord_cents: i64,
}

/// Output of Form 6251 line 7 / Part III tentative minimum tax before AMTFTC
/// (`irs.dft.f6251.2026, Line 7; irs.dft.i6251.2026, Part III`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmtTmtOutput {
    pub tmt_before_ftc_cents: i64,
    pub l17_ordinary_excess_cents: i64,
    pub part3_reduced: bool,
}

/// Computes Form 6251 line 4 AMTI including the IRC § 55(d)(2) MFS 50% addback
/// (capped at the MFS exemption) (`congress.usc26.2026 § 55(d)(2); irs.rp-25-32.2025 § 4.11`).
pub fn compute_amt_amti_with_mfs_addback(
    l4_raw_cents: i64,
    is_mfs: bool,
    mfs_addback_start_cents: i64,
    mfs_addback_rate: ExactRate,
    exemption_mfs_cents: i64,
) -> i64 {
    if is_mfs && l4_raw_cents > mfs_addback_start_cents {
        let addback = min_i64(
            round_dollars_cents(mul_rate_cents(
                l4_raw_cents - mfs_addback_start_cents,
                mfs_addback_rate,
            )),
            exemption_mfs_cents,
        );
        l4_raw_cents + addback
    } else {
        l4_raw_cents
    }
}

/// Computes Form 6251 line 5 AMT exemption after phase-out
/// (`congress.usc26.2026 § 55(d)(2); congress.pl119-21.2025 § 70107`).
pub fn compute_amt_exemption(
    l4_raw_cents: i64,
    exemption_cents: i64,
    phaseout_start_cents: i64,
    phaseout_rate: ExactRate,
) -> i64 {
    let excess = non_negative_cents(l4_raw_cents - phaseout_start_cents);
    let red = round_dollars_cents(mul_rate_cents(excess, phaseout_rate));
    non_negative_cents(exemption_cents - red)
}

/// Computes the two-tier 26%/28% AMT ordinary tax on `amt_taxable_excess_cents`
/// (`congress.usc26.2026 § 55(b)(1)(A); irs.rp-25-32.2025 § 4.10`).
pub fn compute_amt_ordinary_tax(amt_taxable_excess_cents: i64, p: AmtBracketParams) -> i64 {
    let x = non_negative_cents(amt_taxable_excess_cents);
    if x <= p.breakpoint_cents {
        round_dollars_cents(mul_rate_cents(x, p.rate_26))
    } else {
        round_dollars_cents(mul_rate_cents(x, p.rate_28) - p.breakpoint_offset_cents)
    }
}

/// Computes Form 6251 line 7 tentative minimum tax before AMTFTC, including Part III preferential
/// capital-gain / qualified-dividend / unrecaptured § 1250 rates
/// (`congress.usc26.2026 § 55(b)(3); irs.f6251.2025, Part III`).
pub fn compute_amt_tentative_minimum_tax(input: AmtTmtInput, p: AmtTmtParams) -> AmtTmtOutput {
    let l12 = non_negative_cents(input.amt_taxable_excess_cents);
    if l12 == 0 {
        return AmtTmtOutput {
            tmt_before_ftc_cents: 0,
            l17_ordinary_excess_cents: 0,
            part3_reduced: false,
        };
    }
    let ord_tmt = compute_amt_ordinary_tax(l12, p.brackets);
    if !input.has_preferential_income {
        return AmtTmtOutput {
            tmt_before_ftc_cents: ord_tmt,
            l17_ordinary_excess_cents: l12,
            part3_reduced: false,
        };
    }

    let l15 = min_i64(input.l13_cents + input.l14_cents, input.l10_cap_cents);
    let l16 = min_i64(l12, l15);
    let l17 = non_negative_cents(l12 - l16);
    let l18 = compute_amt_ordinary_tax(l17, p.brackets);

    let l21 = non_negative_cents(p.zero_ceiling_cents - input.l20_ord_cents);
    let l22 = min_i64(l12, input.l13_cents);
    let l23 = min_i64(l21, l22);
    let l24 = non_negative_cents(l22 - l23);
    let l26 = min_i64(l12, p.fifteen_ceiling_cents);
    let l29 = input.l27_ord_cents + l23;
    let l30 = non_negative_cents(l26 - l29);
    let l31 = min_i64(l24, l30);
    let l32 = round_dollars_cents(mul_rate_cents(l31, p.rate_fifteen));
    let l33 = l23 + l31;
    let l34 = non_negative_cents(l22 - l33);
    let l35 = round_dollars_cents(mul_rate_cents(l34, p.rate_twenty));
    let l38 = if input.l14_cents > 0 {
        let rem_25 = min_i64(non_negative_cents(l12 - l17 - l22), input.l14_cents);
        round_dollars_cents(mul_rate_cents(rem_25, p.rate_unrecaptured_1250))
    } else {
        0
    };
    let pref_tmt = l18 + l32 + l35 + l38;
    AmtTmtOutput {
        tmt_before_ftc_cents: min_i64(pref_tmt, ord_tmt),
        l17_ordinary_excess_cents: l17,
        part3_reduced: pref_tmt < ord_tmt,
    }
}

/// Computes Form 6251 line 9 (tentative minimum tax after AMTFTC) and line 11 (AMT)
/// (`congress.usc26.2026 § 55(a); irs.dft.f6251.2026, Lines 9 & 11`).
pub fn compute_amt_final(
    tmt_before_ftc_cents: i64,
    amt_ftc_cents: i64,
    regular_tax_cents: i64,
) -> (i64, i64) {
    let l9 = non_negative_cents(tmt_before_ftc_cents - amt_ftc_cents);
    let l11 = non_negative_cents(l9 - regular_tax_cents);
    (l9, l11)
}

// ============================================================================
// 5. Form 8889 — Health Savings Accounts (HSA)
//    (IRC § 223(b)(3), (b)(5); Rev. Proc. 2025-19 §§ 2.01-2.02;
//     irs.i8889.2025 pp. 4-7)
// ============================================================================

/// Monthly HDHP coverage status for Form 8889 line 3 proration
/// (`congress.usc26.2026 § 223(b); irs.i8889.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HsaCoverageKind {
    None,
    SelfOnly,
    Family,
}

/// Effective eligible self-only and family month counts for one individual
/// (`congress.usc26.2026 § 223(b)(5); irs.i8889.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HsaMonthCounts {
    pub self_only_months: i64,
    pub family_months: i64,
}

/// Annual statutory HSA contribution limit parameters in cents
/// (`irs.rp-25-19.2025 §§ 2.01-2.02; congress.usc26.2026 § 223(b)(3)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HsaLimitParams {
    pub self_only_cents: i64,
    pub family_cents: i64,
    pub catch_up_55_plus_cents: i64,
}

/// Form 8889 remaining limit (line 12), deduction (line 13), and excess contributions in cents
/// (`congress.usc26.2026 § 223(a),(b); irs.i8889.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HsaContributionSummary {
    pub l12_remaining_limit_cents: i64,
    pub l13_deduction_cents: i64,
    pub excess_contributions_cents: i64,
}

/// Computes effective self-only and family eligible months across 12 months, applying the
/// IRC § 223(b)(5) rule that married individuals are treated as having family coverage whenever
/// either spouse has family coverage (`congress.usc26.2026 § 223(b)(5); irs.i8889.2025`).
pub fn compute_hsa_effective_months(
    own: &[HsaCoverageKind; 12],
    other: &[HsaCoverageKind; 12],
    is_married: bool,
) -> HsaMonthCounts {
    let mut self_only_months: i64 = 0;
    let mut family_months: i64 = 0;
    let mut idx: usize = 0;
    while idx < 12 {
        let cov = own[idx];
        if cov != HsaCoverageKind::None {
            if cov == HsaCoverageKind::Family
                || (is_married && other[idx] == HsaCoverageKind::Family)
            {
                family_months += 1;
            } else {
                self_only_months += 1;
            }
        }
        idx += 1;
    }
    HsaMonthCounts {
        self_only_months,
        family_months,
    }
}

/// Counts months where both spouses are HSA-eligible and at least one carries family HDHP coverage
/// (`congress.usc26.2026 § 223(b)(5); irs.i8889.2025, p. 7`).
pub fn compute_hsa_shared_family_months(
    tp: &[HsaCoverageKind; 12],
    sp: &[HsaCoverageKind; 12],
    is_married: bool,
) -> i64 {
    if !is_married {
        return 0;
    }
    let mut count: i64 = 0;
    let mut idx: usize = 0;
    while idx < 12 {
        let tp_elig = tp[idx] != HsaCoverageKind::None;
        let sp_elig = sp[idx] != HsaCoverageKind::None;
        if tp_elig
            && sp_elig
            && (tp[idx] == HsaCoverageKind::Family || sp[idx] == HsaCoverageKind::Family)
        {
            count += 1;
        }
        idx += 1;
    }
    count
}

/// Computes the prorated shared family HSA contribution pool rounded to whole dollars
/// (`congress.usc26.2026 § 223(b)(5); irs.rp-25-19.2025`).
pub fn compute_hsa_shared_family_pool(shared_months: i64, family_limit_cents: i64) -> i64 {
    if shared_months <= 0 {
        return 0;
    }
    let prorated = ((family_limit_cents as i128) * (shared_months as i128)) / 12;
    round_dollars_cents(prorated as i64)
}

/// Computes Form 8889 line 3 annual limitation prorated by eligible months plus age 55+ catch-up
/// (for married taxpayers, family-month catch-up is reported on line 7 per Form 8889 instructions)
/// (`irs.i8889.2025 pp. 4-7; congress.usc26.2026 § 223(b)(3)`).
pub fn compute_hsa_line3_limit(
    self_only_months: i64,
    family_months: i64,
    is_married: bool,
    age_55_plus: bool,
    p: HsaLimitParams,
) -> i64 {
    let total_months = min_i64(self_only_months + family_months, 12);
    if total_months <= 0 {
        return 0;
    }
    let base_cents = (((p.self_only_cents as i128) * (self_only_months as i128)
        + (p.family_cents as i128) * (family_months as i128))
        / 12) as i64;
    let catch_up_months = if is_married {
        self_only_months
    } else {
        total_months
    };
    let catch_up_cents = if age_55_plus {
        (((p.catch_up_55_plus_cents as i128) * (catch_up_months as i128)) / 12) as i64
    } else {
        0
    };
    round_dollars_cents(base_cents + catch_up_cents)
}

/// Computes Form 8889 line 7 additional age-55+ contribution for married family-coverage months
/// (`irs.i8889.2025 pp. 4-7; congress.usc26.2026 § 223(b)(3)`).
pub fn compute_hsa_line7_catchup(
    family_months: i64,
    is_married: bool,
    age_55_plus: bool,
    catch_up_55_plus_cents: i64,
) -> i64 {
    if !is_married || !age_55_plus {
        return 0;
    }
    round_dollars_cents((((catch_up_55_plus_cents as i128) * (family_months as i128)) / 12) as i64)
}

/// Computes Form 8889 line 6 allocated family HSA limit (default 50/50 split, 100% to sole active
/// HSA when neither spouse sets an override, or explicit agreed override)
/// (`congress.usc26.2026 § 223(b)(5); irs.i8889.2025 p. 7`).
#[allow(clippy::too_many_arguments)]
pub fn compute_hsa_line6_allocated_limit(
    own_l3_cents: i64,
    shared_pool_cents: i64,
    is_married: bool,
    own_override_set: bool,
    own_override_cents: i64,
    other_override_set: bool,
    own_active: bool,
    other_active: bool,
) -> i64 {
    if !is_married || shared_pool_cents == 0 {
        return own_l3_cents;
    }
    let allocation = if own_override_set {
        own_override_cents
    } else if !other_override_set {
        if own_active && !other_active {
            shared_pool_cents
        } else if !own_active && other_active {
            0
        } else {
            mul_rate_cents(shared_pool_cents, ExactRate { num: 1, den: 2 })
        }
    } else {
        mul_rate_cents(shared_pool_cents, ExactRate { num: 1, den: 2 })
    };
    non_negative_cents(own_l3_cents - shared_pool_cents) + allocation
}

/// Computes Form 8889 line 12 (remaining limitation), line 13 (deduction), and excess
/// contributions, conserving `l13 + employer + excess == personal + employer` when
/// `timely_withdrawn == 0` and `employer <= l8_limit`
/// (`congress.usc26.2026 §§ 223(a), 4973(g); irs.i8889.2025`).
pub fn compute_hsa_contribution_summary(
    l8_limit_cents: i64,
    personal_contrib_cents: i64,
    employer_contrib_cents: i64,
    timely_withdrawn_cents: i64,
) -> HsaContributionSummary {
    let direct = non_negative_cents(personal_contrib_cents);
    let emp = non_negative_cents(employer_contrib_cents);
    let limit = non_negative_cents(l8_limit_cents);
    let timely = non_negative_cents(timely_withdrawn_cents);
    let l12_remaining_limit_cents = non_negative_cents(l8_limit_cents - employer_contrib_cents);
    let l13_deduction_cents = min_i64(direct, l12_remaining_limit_cents);
    let excess_contributions_cents = non_negative_cents(direct + emp - limit - timely);
    HsaContributionSummary {
        l12_remaining_limit_cents,
        l13_deduction_cents,
        excess_contributions_cents,
    }
}

/// Computes Form 8889 line 16 (taxable HSA distributions) and line 17b (20% additional tax)
/// (`congress.usc26.2026 § 223(f)(4); irs.i8889.2025`).
pub fn compute_hsa_nonqualified_distribution_tax(
    gross_dist_cents: i64,
    qualified_medical_cents: i64,
    penalty_rate: ExactRate,
) -> (i64, i64) {
    let l16 = non_negative_cents(gross_dist_cents - qualified_medical_cents);
    let l17b = round_dollars_cents(mul_rate_cents(l16, penalty_rate));
    (l16, l17b)
}

// ============================================================================
// 6. Form 8880 — Saver's Credit
//    (IRC § 25B; Notice 2025-67; P.L. 119-21 § 70116; irs.f8880.2025)
// ============================================================================

/// One AGI tier for Form 8880 Saver's Credit (50% / 20% / 10%)
/// (`irs.n-25-67.2025, pp. 3-4; congress.usc26.2026 § 25B(b)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaversTierKernel {
    pub max_agi_cents: i64,
    pub rate: ExactRate,
}

/// Output of Form 8880 lines 7, 10, 11, and 12 in cents
/// (`congress.usc26.2026 § 25B; irs.f8880.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8880Result {
    pub l7_total_contrib_cents: i64,
    pub rate: ExactRate,
    pub l10_tentative_cents: i64,
    pub l11_tax_limit_cents: i64,
    pub l12_credit_cents: i64,
}

/// Looks up the Saver's Credit percentage tier (50%, 20%, 10%, or 0%) for `agi_cents`
/// (`irs.n-25-67.2025, pp. 3-4; congress.usc26.2026 § 25B(b)`).
pub fn lookup_savers_credit_rate(agi_cents: i64, tiers: &[SaversTierKernel]) -> ExactRate {
    let mut i: usize = 0;
    while i < tiers.len() {
        if agi_cents <= tiers[i].max_agi_cents {
            return tiers[i].rate;
        }
        i += 1;
    }
    ExactRate::ZERO
}

/// Computes Form 8880 line 6 qualifying contributions for one person (capped at `$2,000`)
/// (`congress.usc26.2026 § 25B(a),(d); irs.f8880.2025`).
pub fn compute_f8880_person_contributions(
    eligible: bool,
    ira_able_cents: i64,
    plan_deferral_cents: i64,
    testing_distributions_cents: i64,
    max_per_person_cents: i64,
) -> i64 {
    if !eligible {
        return 0;
    }
    let net = non_negative_cents(
        ira_able_cents + plan_deferral_cents - non_negative_cents(testing_distributions_cents),
    );
    min_i64(net, max_per_person_cents)
}

/// Computes Form 8880 lines 7, 10, 11, and 12 (Saver's Credit capped at tax liability less FTC)
/// (`congress.usc26.2026 § 25B; irs.f8880.2025`).
pub fn compute_f8880_credit(
    l6a_cents: i64,
    l6b_cents: i64,
    agi_cents: i64,
    tax_before_credits_cents: i64,
    foreign_tax_credit_cents: i64,
    tiers: &[SaversTierKernel],
) -> F8880Result {
    let l7_total_contrib_cents = l6a_cents + l6b_cents;
    let rate = lookup_savers_credit_rate(agi_cents, tiers);
    let l10_tentative_cents = round_dollars_cents(mul_rate_cents(l7_total_contrib_cents, rate));
    let l11_tax_limit_cents =
        non_negative_cents(tax_before_credits_cents - foreign_tax_credit_cents);
    let l12_credit_cents = min_i64(l10_tentative_cents, l11_tax_limit_cents);
    F8880Result {
        l7_total_contrib_cents,
        rate,
        l10_tentative_cents,
        l11_tax_limit_cents,
        l12_credit_cents,
    }
}

// ============================================================================
// 7. Retirement — IRA/Roth MAGI Phase-Out, QCD Reduction & Form 8606 Pro-Rata
//    (IRC §§ 219(b)(5)(B), 408(d)(8), 408A; Notice 2025-67;
//     Pub 590-A Worksheet 1-2; irs.i8606.2025)
// ============================================================================

/// Result of applying the annual QCD limit to one Form 1099-R IRA distribution
/// (`congress.usc26.2026 § 408(d)(8); irs.n-25-67.2025, p. 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QcdStepResult {
    pub allowed_qcd_cents: i64,
    pub taxable_after_qcd_cents: i64,
    pub new_qcd_used_cents: i64,
}

/// Output of Form 8606 Part I pro-rata nontaxable basis allocation
/// (`irs.i8606.2025, Part I Lines 3-18; congress.usc26.2026 § 408(d)(2)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F8606ProRataResult {
    pub l3_total_basis_cents: i64,
    pub l5_available_basis_cents: i64,
    pub l9_total_value_cents: i64,
    pub l10_basis_ratio: ExactRate,
    pub l11_nontaxable_conversion_cents: i64,
    pub l12_nontaxable_distribution_cents: i64,
    pub l13_total_nontaxable_cents: i64,
    pub l14_remaining_basis_cents: i64,
    pub l15a_taxable_distribution_cents: i64,
    pub l18_taxable_conversion_cents: i64,
}

/// Computes `ceil(amount / step)` for positive `amount` and `step` (returns `0` otherwise)
/// (`irs.p590a.2025`).
pub fn ceil_steps_cents(amount_cents: i64, step_cents: i64) -> i64 {
    if amount_cents <= 0 || step_cents <= 0 {
        return 0;
    }
    (((amount_cents as i128) + (step_cents as i128) - 1) / (step_cents as i128)) as i64
}

/// Computes the combined Traditional/Roth IRA contribution limit:
/// `min(base_limit + (catch_up if age_50_plus else 0), max(0, compensation))`
/// (`congress.usc26.2026 § 219(b)(1),(5); irs.n-25-67.2025, pp. 1, 4`).
pub fn compute_ira_contribution_limit(
    base_limit_cents: i64,
    catch_up_cents: i64,
    age_50_plus: bool,
    compensation_cents: i64,
) -> i64 {
    let cap = if age_50_plus {
        base_limit_cents + catch_up_cents
    } else {
        base_limit_cents
    };
    min_i64(cap, non_negative_cents(compensation_cents))
}

/// Computes IRS Pub 590-A Worksheet 1-2 phased Traditional IRA deduction limit:
/// rounds UP to the next `$10` multiple, applies the `$200` floor when strictly below `high`,
/// and caps at `contrib_cents` (`irs.p590a.2025, Worksheet 1-2; congress.usc26.2026 § 219(g)`).
pub fn compute_ira_worksheet_1_2_deductible(
    limit_cents: i64,
    contrib_cents: i64,
    magi_cents: i64,
    low_cents: i64,
    high_cents: i64,
) -> i64 {
    if contrib_cents == 0 || magi_cents >= high_cents {
        return 0;
    }
    if magi_cents <= low_cents {
        return min_i64(contrib_cents, limit_cents);
    }
    let span_dollars = ((high_cents - low_cents) / 100) as i128;
    let rem_dollars = ((high_cents - magi_cents) / 100) as i128;
    let limit_dollars = (limit_cents / 100) as i128;
    if span_dollars <= 0 || rem_dollars <= 0 {
        return 0;
    }
    let num = rem_dollars * limit_dollars;
    let raw_dollars = num / span_dollars;
    let exact_rem = num % span_dollars;
    let rounded_up_10 = if raw_dollars % 10 == 0 && exact_rem == 0 {
        raw_dollars
    } else {
        ((raw_dollars / 10) + 1) * 10
    };
    let floor_200 = max_i64(rounded_up_10 as i64, 200);
    min_i64(contrib_cents, floor_200 * 100)
}

/// Computes the MAGI-phased Roth IRA contribution cap reduced by Traditional IRA contributions
/// (`congress.usc26.2026 § 408A(c)(3); irs.n-25-67.2025, p. 4; irs.p590a.2025`).
#[allow(clippy::too_many_arguments)]
pub fn compute_roth_ira_contribution_cap(
    contrib_limit_cents: i64,
    trad_contrib_cents: i64,
    magi_cents: i64,
    low_cents: i64,
    high_cents: i64,
    ratio_places: u32,
    round_step_cents: i64,
    minimum_cents: i64,
) -> i64 {
    let reduced = if magi_cents >= high_cents {
        0
    } else if magi_cents <= low_cents {
        contrib_limit_cents
    } else {
        let span = high_cents - low_cents;
        let fraction = if span == 0 {
            ExactRate::ZERO
        } else {
            clamp_unit_rate(round_rate_places(
                normalize_rate((magi_cents - low_cents) as i128, span as i128),
                ratio_places,
            ))
        };
        let raw = contrib_limit_cents - mul_rate_cents(contrib_limit_cents, fraction);
        let steps = ceil_steps_cents(raw, round_step_cents);
        min_i64(
            max_i64(round_step_cents * steps, minimum_cents),
            contrib_limit_cents,
        )
    };
    min_i64(
        reduced,
        non_negative_cents(contrib_limit_cents - trad_contrib_cents),
    )
}

/// Applies a Qualified Charitable Distribution (QCD) exclusion to a taxable IRA distribution,
/// respecting the remaining annual statutory cap (`$111,000` in TY2026)
/// (`congress.usc26.2026 § 408(d)(8); irs.n-25-67.2025, p. 5`).
pub fn compute_qcd_reduction(
    raw_taxable_cents: i64,
    requested_qcd_cents: i64,
    qcd_limit_cents: i64,
    qcd_used_so_far_cents: i64,
) -> QcdStepResult {
    let raw = non_negative_cents(raw_taxable_cents);
    let requested = non_negative_cents(requested_qcd_cents);
    let room = non_negative_cents(qcd_limit_cents - qcd_used_so_far_cents);
    let allowed_qcd_cents = min_i64(min_i64(requested, raw), room);
    QcdStepResult {
        allowed_qcd_cents,
        taxable_after_qcd_cents: non_negative_cents(raw - allowed_qcd_cents),
        new_qcd_used_cents: qcd_used_so_far_cents + allowed_qcd_cents,
    }
}

/// Computes Form 8606 line 1 nondeductible Traditional IRA contributions
/// (`max(0, trad_contrib - deductible)`) (`irs.i8606.2025, Line 1`).
pub fn compute_f8606_nondeductible(trad_contrib_cents: i64, deductible_cents: i64) -> i64 {
    non_negative_cents(non_negative_cents(trad_contrib_cents) - deductible_cents)
}

/// Computes the Form 8606 Part I pro-rata nontaxable basis fraction (rounded to 3 decimal places,
/// clamped to `[0, 1]`) and allocates basis between distributions (line 7) and Roth conversions
/// (line 8), conserving `l13 + l14 == l3`
/// (`congress.usc26.2026 § 408(d)(2); irs.i8606.2025, Lines 3-18`).
pub fn compute_f8606_pro_rata(
    l1_nondeductible_cents: i64,
    l2_prior_basis_cents: i64,
    l4_next_year_contrib_cents: i64,
    l6_year_end_fmv_cents: i64,
    l7_distributions_cents: i64,
    l8_conversions_cents: i64,
) -> F8606ProRataResult {
    let l1 = non_negative_cents(l1_nondeductible_cents);
    let l2 = non_negative_cents(l2_prior_basis_cents);
    let l4 = non_negative_cents(l4_next_year_contrib_cents);
    let l6 = non_negative_cents(l6_year_end_fmv_cents);
    let l7 = non_negative_cents(l7_distributions_cents);
    let l8 = non_negative_cents(l8_conversions_cents);

    let l3_total_basis_cents = l1 + l2;
    let l5_available_basis_cents = non_negative_cents(l3_total_basis_cents - l4);
    let l9_total_value_cents = l6 + l7 + l8;
    let l10_basis_ratio = if l9_total_value_cents <= 0 {
        ExactRate::ZERO
    } else {
        clamp_unit_rate(round_rate_places(
            normalize_rate(
                l5_available_basis_cents as i128,
                l9_total_value_cents as i128,
            ),
            3,
        ))
    };
    let l11_nontaxable_conversion_cents = round_dollars_cents(mul_rate_cents(l8, l10_basis_ratio));
    let l12_nontaxable_distribution_cents =
        round_dollars_cents(mul_rate_cents(l7, l10_basis_ratio));
    let l13_total_nontaxable_cents = min_i64(
        l11_nontaxable_conversion_cents + l12_nontaxable_distribution_cents,
        l3_total_basis_cents,
    );
    let l14_remaining_basis_cents =
        non_negative_cents(l3_total_basis_cents - l13_total_nontaxable_cents);
    let l15a_taxable_distribution_cents =
        non_negative_cents(l7 - l12_nontaxable_distribution_cents);
    let l18_taxable_conversion_cents = non_negative_cents(l8 - l11_nontaxable_conversion_cents);

    F8606ProRataResult {
        l3_total_basis_cents,
        l5_available_basis_cents,
        l9_total_value_cents,
        l10_basis_ratio,
        l11_nontaxable_conversion_cents,
        l12_nontaxable_distribution_cents,
        l13_total_nontaxable_cents,
        l14_remaining_basis_cents,
        l15a_taxable_distribution_cents,
        l18_taxable_conversion_cents,
    }
}

// ============================================================================
// 8. Form 5329 — Additional Taxes on Qualified Plans & Tax-Favored Accounts
//    (IRC §§ 72(t), 4973, 4974; irs.f5329.2026; irs.dft.i5329.2026)
// ============================================================================

/// Excess contribution roll-forward result for Form 5329 Parts III, IV, and VII
/// (`irs.f5329.2026, Lines 14/16, 22/24, 46/48`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F5329ExcessRollforward {
    pub remaining_prior_cents: i64,
    pub total_excess_cents: i64,
}

/// Computes Form 5329 Part I line 4 additional tax on early distributions:
/// `round_dollars(early_rate * ord_rem) + round_dollars(simple_early_rate * simple_rem)`
/// (10% ordinary / 25% SIMPLE first-2-year distributions)
/// (`congress.usc26.2026 § 72(t); irs.f5329.2026, Part I Line 4`).
pub fn compute_f5329_early_distribution_tax(
    ord_base_cents: i64,
    simple_base_cents: i64,
    total_exception_cents: i64,
    explicit_ord_exc_cents: i64,
    explicit_simple_exc_cents: i64,
    early_rate: ExactRate,
    simple_early_rate: ExactRate,
) -> i64 {
    let ord = non_negative_cents(ord_base_cents);
    let simple = non_negative_cents(simple_base_cents);
    let total_exc = non_negative_cents(total_exception_cents);
    let exp_ord = non_negative_cents(explicit_ord_exc_cents);
    let exp_simple = non_negative_cents(explicit_simple_exc_cents);

    let (ord_rem, simple_rem) = if exp_ord > 0 || exp_simple > 0 {
        (
            non_negative_cents(ord - min_i64(exp_ord, total_exc)),
            non_negative_cents(simple - min_i64(exp_simple, total_exc)),
        )
    } else {
        let ord_used = min_i64(total_exc, ord);
        let rem_exc = non_negative_cents(total_exc - ord_used);
        (
            non_negative_cents(ord - ord_used),
            non_negative_cents(simple - rem_exc),
        )
    };
    mul_rate_dollars_cents(ord_rem, early_rate)
        + mul_rate_dollars_cents(simple_rem, simple_early_rate)
}

/// Computes a flat-rate Form 5329 additional tax rounded directly to whole dollars
/// (e.g., Part II 10% Coverdell/QTP/ABLE nonqualified distribution tax)
/// (`irs.f5329.2026, Part II Line 8`).
pub fn compute_f5329_flat_rate_tax(base_cents: i64, rate: ExactRate) -> i64 {
    mul_rate_dollars_cents(non_negative_cents(base_cents), rate)
}

/// Computes the 6% excise tax on excess Traditional IRA, Roth IRA, HSA, or ABLE contributions,
/// capped at the Dec 31 account fair market value
/// (`congress.usc26.2026 § 4973; irs.f5329.2026, Lines 17, 25, 49, 51`).
pub fn compute_f5329_excess_contribution_tax(
    excess_cents: i64,
    year_end_fmv_cents: i64,
    excess_rate: ExactRate,
) -> i64 {
    let base = min_i64(
        non_negative_cents(excess_cents),
        non_negative_cents(year_end_fmv_cents),
    );
    mul_rate_dollars_cents(base, excess_rate)
}

/// Computes remaining prior-year excess and total current-year excess contributions for
/// Form 5329 Parts III, IV, and VII (`irs.f5329.2026, Parts III, IV, VII`).
pub fn compute_f5329_excess_rollforward(
    prior_excess_cents: i64,
    offsets_cents: i64,
    new_excess_cents: i64,
) -> F5329ExcessRollforward {
    let remaining_prior_cents = non_negative_cents(
        non_negative_cents(prior_excess_cents) - non_negative_cents(offsets_cents),
    );
    let total_excess_cents = remaining_prior_cents + non_negative_cents(new_excess_cents);
    F5329ExcessRollforward {
        remaining_prior_cents,
        total_excess_cents,
    }
}

/// Computes Form 5329 Part IX excess accumulation (missed RMD) excise tax
/// (10% timely corrected or 25% uncorrected)
/// (`congress.usc26.2026 § 4974; irs.f5329.2026, Lines 54a & 54b`).
pub fn compute_f5329_rmd_shortfall_tax(rmd_cents: i64, dist_cents: i64, rate: ExactRate) -> i64 {
    let shortfall =
        non_negative_cents(non_negative_cents(rmd_cents) - non_negative_cents(dist_cents));
    mul_rate_dollars_cents(shortfall, rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    fn qbi_params() -> F8995Params {
        F8995Params {
            qbi_rate: normalize_rate(20, 100),
            active_qbi_min_threshold_cents: d(1_000),
            active_qbi_min_deduction_cents: d(400),
        }
    }

    fn f8995a_params() -> F8995AParamsKernel {
        F8995AParamsKernel {
            threshold_cents: d(200_000),
            phasein_range_cents: d(75_000),
            qbi_rate: normalize_rate(20, 100),
            w2_only_rate: normalize_rate(50, 100),
            w2_mixed_rate: normalize_rate(25, 100),
            ubia_rate: normalize_rate(25, 1000),
            active_qbi_min_threshold_cents: d(1_000),
            active_qbi_min_deduction_cents: d(400),
        }
    }

    // --- Form 8995 tests ---
    #[test]
    fn f8995_business_qbi_components_cap_and_active_min() {
        // Business QBI: $100k net, half of $14,130 SE tax = $7,065, SE HI = $2,000, tips = $1,000
        let biz = compute_f8995_business_qbi(
            d(100_000),
            d(100_000),
            d(14_130),
            d(100_000),
            d(2_000),
            d(1_000),
        );
        assert_eq!(biz, d(89_935));
        // Negative net profit bypasses SE allocations
        assert_eq!(
            compute_f8995_business_qbi(d(-5_000), d(0), d(0), d(0), d(0), d(200)),
            d(-5_200)
        );

        let p = qbi_params();
        let res = compute_f8995_simplified(
            &[d(50_000), d(10_000)],
            d(5_000),
            d(6_000),
            d(1_000),
            d(80_000),
            d(20_000),
            d(50_000),
            p,
        );
        assert_eq!(res.l4_cents, d(55_000));
        assert_eq!(res.l5_cents, d(11_000));
        assert_eq!(res.l9_cents, d(1_000));
        assert_eq!(res.l10_cents, d(12_000));
        assert_eq!(res.l13_cents, d(60_000));
        assert_eq!(res.l14_cents, d(12_000));
        assert_eq!(res.l15_cents, d(12_000));

        // Taxable income cap binds
        let capped = compute_f8995_simplified(&[d(50_000)], 0, 0, 0, d(30_000), d(5_000), 0, p);
        assert_eq!(capped.l10_cents, d(10_000));
        assert_eq!(capped.l14_cents, d(5_000));
        assert_eq!(capped.l15_cents, d(5_000));

        // § 199A(i) $400 active minimum when active QBI >= $1,000
        assert_eq!(compute_f8995_deduction(d(200), d(100), d(1_000), p), d(400));
        assert_eq!(compute_f8995_deduction(0, 0, d(1_000), p), d(400));
        assert_eq!(compute_f8995_deduction(0, 0, d(999), p), 0);
    }

    // --- Form 8995-A tests ---
    #[test]
    fn f8995a_w2_ubia_sstb_phasein_and_loss_netting() {
        let p = f8995a_params();

        // Below threshold: no W-2/UBIA limit, SSTB 100%
        let biz_in = [F8995ABizInput {
            raw_qbi_cents: d(100_000),
            raw_w2_wages_cents: 0,
            raw_ubia_cents: 0,
            is_sstb: true,
            is_active: true,
        }];
        let mut biz_out = [F8995ABizOutput::ZERO; 1];
        let s = compute_f8995a(d(150_000), d(30_000), 0, 0, 0, &biz_in, &mut biz_out, p);
        assert_eq!(s.phasein_pct, ExactRate::ZERO);
        assert_eq!(s.sstb_applicable_pct, ExactRate::ONE);
        assert_eq!(biz_out[0].l15_cents, d(20_000));
        assert_eq!(s.l41_cents, d(20_000));

        // Mid phase-in (50%): SSTB scaled by 50%, W-2 = 0 -> l12 keeps 50% of l3
        let s_mid = compute_f8995a(d(237_500), d(47_500), 0, 0, 0, &biz_in, &mut biz_out, p);
        assert_eq!(s_mid.phasein_pct, normalize_rate(5, 10));
        assert_eq!(s_mid.sstb_applicable_pct, normalize_rate(5, 10));
        assert_eq!(biz_out[0].l2_cents, d(50_000));
        assert_eq!(biz_out[0].l3_cents, d(10_000));
        assert_eq!(biz_out[0].l12_cents, d(5_000));
        assert_eq!(s_mid.l41_cents, d(5_000));

        // Above ceiling: SSTB is zeroed, non-SSTB uses max(50% W-2, 25% W-2 + 2.5% UBIA)
        let mixed = [
            F8995ABizInput {
                raw_qbi_cents: d(100_000),
                raw_w2_wages_cents: d(50_000),
                raw_ubia_cents: d(100_000),
                is_sstb: true,
                is_active: false,
            },
            F8995ABizInput {
                raw_qbi_cents: d(200_000),
                raw_w2_wages_cents: d(20_000),
                raw_ubia_cents: d(400_000),
                is_sstb: false,
                is_active: false,
            },
        ];
        let mut mixed_out = [F8995ABizOutput::ZERO; 2];
        let s_hi = compute_f8995a(
            d(350_000),
            d(70_000),
            0,
            d(5_000),
            d(1_000),
            &mixed,
            &mut mixed_out,
            p,
        );
        assert_eq!(mixed_out[0].l15_cents, 0);
        // 50% W-2 = $10,000; 25% W-2 + 2.5% UBIA = $5,000 + $10,000 = $15,000
        assert_eq!(mixed_out[1].l5_cents, d(10_000));
        assert_eq!(mixed_out[1].l9_cents, d(15_000));
        assert_eq!(mixed_out[1].l10_cents, d(15_000));
        assert_eq!(mixed_out[1].l15_cents, d(15_000));
        // REIT = 20% * ($5,000 - $1,000) = $800
        assert_eq!(s_hi.l31_cents, d(800));
        assert_eq!(s_hi.l41_cents, d(15_800));

        // Schedule C loss netting exceeds positive QBI -> carryforward
        let loss_biz = [
            F8995ABizInput {
                raw_qbi_cents: d(20_000),
                raw_w2_wages_cents: d(20_000),
                raw_ubia_cents: 0,
                is_sstb: false,
                is_active: false,
            },
            F8995ABizInput {
                raw_qbi_cents: d(-35_000),
                raw_w2_wages_cents: 0,
                raw_ubia_cents: 0,
                is_sstb: false,
                is_active: false,
            },
        ];
        let mut loss_out = [F8995ABizOutput::ZERO; 2];
        let s_loss = compute_f8995a(
            d(150_000),
            d(30_000),
            d(5_000),
            d(-2_000),
            0,
            &loss_biz,
            &mut loss_out,
            p,
        );
        assert_eq!(s_loss.schc_l6_carryforward_cents, d(20_000));
        assert_eq!(s_loss.l16_cents, 0);
        assert_eq!(s_loss.l42_cents, d(2_000));

        // Proportional loss netting reduces positive business QBI
        let prop_biz = [
            F8995ABizInput {
                raw_qbi_cents: d(60_000),
                raw_w2_wages_cents: 0,
                raw_ubia_cents: 0,
                is_sstb: false,
                is_active: false,
            },
            F8995ABizInput {
                raw_qbi_cents: d(40_000),
                raw_w2_wages_cents: 0,
                raw_ubia_cents: 0,
                is_sstb: false,
                is_active: false,
            },
        ];
        let mut prop_out = [F8995ABizOutput::ZERO; 2];
        let s_prop = compute_f8995a(
            d(150_000),
            d(30_000),
            d(20_000),
            0,
            0,
            &prop_biz,
            &mut prop_out,
            p,
        );
        assert_eq!(prop_out[0].l2_cents, d(48_000));
        assert_eq!(prop_out[1].l2_cents, d(32_000));
        assert_eq!(s_prop.schc_l6_carryforward_cents, 0);
        assert_eq!(s_prop.l16_cents, d(16_000));
    }

    // --- Form 8962 tests ---
    #[test]
    fn f8962_fpl_applicable_figure_monthly_annual_and_repayment() {
        let base = [
            d(15_650),
            d(21_150),
            d(26_650),
            d(32_150),
            d(37_650),
            d(43_150),
            d(48_650),
            d(54_150),
        ];
        assert_eq!(compute_f8962_fpl(&base, d(5_500), 0), 0);
        assert_eq!(compute_f8962_fpl(&base, d(5_500), 1), d(15_650));
        assert_eq!(compute_f8962_fpl(&base, d(5_500), 9), d(59_650));

        assert_eq!(compute_f8962_fpl_pct(d(31_300), d(15_650), 401), 200);
        // Truncates toward zero
        assert_eq!(compute_f8962_fpl_pct(d(31_450), d(15_650), 401), 200);
        // > 400% cliff
        assert_eq!(compute_f8962_fpl_pct(d(62_601), d(15_650), 401), 401);

        let table2 = [normalize_rate(325, 10_000), normalize_rate(332, 10_000)];
        let below = normalize_rate(210, 10_000);
        let ceil = normalize_rate(996, 10_000);
        assert_eq!(
            lookup_f8962_applicable_figure(120, 133, 400, below, ceil, &table2),
            below
        );
        assert_eq!(
            lookup_f8962_applicable_figure(134, 133, 400, below, ceil, &table2),
            normalize_rate(332, 10_000)
        );
        assert_eq!(
            lookup_f8962_applicable_figure(350, 133, 400, below, ceil, &table2),
            ceil
        );
        assert_eq!(
            lookup_f8962_applicable_figure(401, 133, 400, below, ceil, &table2),
            ExactRate::ZERO
        );

        let (l2a, l3) = compute_f8962_household_income(
            d(30_000),
            d(500),
            d(1_000),
            d(10_000),
            d(8_500),
            d(500),
        );
        assert_eq!(l2a, d(33_000));
        assert_eq!(l3, d(33_500));

        // Annual net PTC (l26)
        let ann = compute_f8962_reconciliation(
            d(40_000),
            normalize_rate(5, 100),
            true,
            false,
            d(10_000),
            d(9_000),
            d(5_000),
            &[0; 12],
            &[0; 12],
            &[0; 12],
        );
        assert_eq!(ann.l8a_cents, d(2_000));
        assert_eq!(ann.l11.d_cents, d(7_000));
        assert_eq!(ann.l24_cents, d(7_000));
        assert_eq!(ann.l25_cents, d(5_000));
        assert_eq!(ann.l26_cents, d(2_000));
        assert_eq!(ann.l27_cents, 0);

        // Monthly excess APTC repayment (ineligible -> l24 = 0, full repayment)
        let mut ma = [0i64; 12];
        let mut mb = [0i64; 12];
        let mut mc = [0i64; 12];
        ma[0] = d(800);
        mb[0] = d(900);
        mc[0] = d(600);
        let mon_inelig = compute_f8962_reconciliation(
            d(80_000),
            ExactRate::ZERO,
            false,
            true,
            0,
            0,
            0,
            &ma,
            &mb,
            &mc,
        );
        assert_eq!(mon_inelig.l24_cents, 0);
        assert_eq!(mon_inelig.l25_cents, d(600));
        assert_eq!(mon_inelig.l26_cents, 0);
        assert_eq!(mon_inelig.l27_cents, d(600));
    }

    // --- Form 6251 tests ---
    #[test]
    fn f6251_addback_phaseout_brackets_and_part3() {
        let half = normalize_rate(1, 2);
        // MFS addback capped at MFS exemption ($70,100)
        assert_eq!(
            compute_amt_amti_with_mfs_addback(d(640_200), true, d(640_200), half, d(70_100)),
            d(640_200)
        );
        assert_eq!(
            compute_amt_amti_with_mfs_addback(d(700_200), true, d(640_200), half, d(70_100)),
            d(730_200)
        );
        assert_eq!(
            compute_amt_amti_with_mfs_addback(d(900_200), true, d(640_200), half, d(70_100)),
            d(970_300)
        );

        // 50% exemption phaseout
        assert_eq!(
            compute_amt_exemption(d(500_000), d(90_100), d(500_000), half),
            d(90_100)
        );
        assert_eq!(
            compute_amt_exemption(d(540_200), d(90_100), d(500_000), half),
            d(70_000)
        );
        assert_eq!(
            compute_amt_exemption(d(900_000), d(90_100), d(500_000), half),
            0
        );

        let bp = AmtBracketParams {
            breakpoint_cents: d(244_500),
            breakpoint_offset_cents: d(4_890),
            rate_26: normalize_rate(26, 100),
            rate_28: normalize_rate(28, 100),
        };
        assert_eq!(compute_amt_ordinary_tax(d(100_000), bp), d(26_000));
        assert_eq!(compute_amt_ordinary_tax(d(244_500), bp), d(63_570));
        assert_eq!(compute_amt_ordinary_tax(d(300_000), bp), d(79_110));

        // Part III reduces TMT via 15% preferential rate
        let tmt_p = AmtTmtParams {
            brackets: bp,
            zero_ceiling_cents: d(49_450),
            fifteen_ceiling_cents: d(545_500),
            rate_fifteen: normalize_rate(15, 100),
            rate_twenty: normalize_rate(20, 100),
            rate_unrecaptured_1250: normalize_rate(25, 100),
        };
        let out = compute_amt_tentative_minimum_tax(
            AmtTmtInput {
                amt_taxable_excess_cents: d(200_000),
                has_preferential_income: true,
                l13_cents: d(100_000),
                l14_cents: 0,
                l10_cap_cents: d(100_000),
                l20_ord_cents: d(100_000),
                l27_ord_cents: d(100_000),
            },
            tmt_p,
        );
        // $100k ordinary @ 26% = $26,000 + $100k cap gain @ 15% = $15,000 -> $41,000
        assert!(out.part3_reduced);
        assert_eq!(out.l17_ordinary_excess_cents, d(100_000));
        assert_eq!(out.tmt_before_ftc_cents, d(41_000));

        let (l9, l11) = compute_amt_final(out.tmt_before_ftc_cents, d(1_000), d(35_000));
        assert_eq!(l9, d(40_000));
        assert_eq!(l11, d(5_000));
    }

    // --- Form 8889 tests ---
    #[test]
    fn f8889_proration_split_catchup_and_conservation() {
        let self_only = [HsaCoverageKind::SelfOnly; 12];
        let mut mixed_fam = [HsaCoverageKind::SelfOnly; 12];
        mixed_fam[6] = HsaCoverageKind::Family;
        mixed_fam[7] = HsaCoverageKind::Family;
        let counts = compute_hsa_effective_months(&self_only, &mixed_fam, true);
        assert_eq!(counts.self_only_months, 10);
        assert_eq!(counts.family_months, 2);
        assert_eq!(
            compute_hsa_shared_family_months(&self_only, &mixed_fam, true),
            2
        );

        let p = HsaLimitParams {
            self_only_cents: d(4_400),
            family_cents: d(8_750),
            catch_up_55_plus_cents: d(1_000),
        };
        let pool = compute_hsa_shared_family_pool(12, p.family_cents);
        assert_eq!(pool, d(8_750));

        // Unmarried age 55+ full year self-only: $4,400 + $1,000 = $5,400 on line 3
        assert_eq!(compute_hsa_line3_limit(12, 0, false, true, p), d(5_400));
        // Married age 55+ full year family: $8,750 on line 3, $1,000 on line 7
        assert_eq!(compute_hsa_line3_limit(0, 12, true, true, p), d(8_750));
        assert_eq!(
            compute_hsa_line7_catchup(12, true, true, p.catch_up_55_plus_cents),
            d(1_000)
        );

        // Split allocation: 50/50 default, sole active 100%, explicit override
        assert_eq!(
            compute_hsa_line6_allocated_limit(
                d(8_750),
                d(8_750),
                true,
                false,
                0,
                false,
                true,
                true
            ),
            d(4_375)
        );
        assert_eq!(
            compute_hsa_line6_allocated_limit(
                d(8_750),
                d(8_750),
                true,
                false,
                0,
                false,
                true,
                false
            ),
            d(8_750)
        );
        assert_eq!(
            compute_hsa_line6_allocated_limit(
                d(8_750),
                d(8_750),
                true,
                true,
                d(6_000),
                true,
                true,
                true
            ),
            d(6_000)
        );

        // Deduction & excess contribution conservation
        let sum = compute_hsa_contribution_summary(d(4_400), d(3_500), d(1_500), 0);
        assert_eq!(sum.l12_remaining_limit_cents, d(2_900));
        assert_eq!(sum.l13_deduction_cents, d(2_900));
        assert_eq!(sum.excess_contributions_cents, d(600));
        assert_eq!(
            sum.l13_deduction_cents + d(1_500) + sum.excess_contributions_cents,
            d(5_000)
        );

        // 20% nonqualified distribution penalty
        let (l16, l17b) =
            compute_hsa_nonqualified_distribution_tax(d(2_500), d(500), normalize_rate(20, 100));
        assert_eq!(l16, d(2_000));
        assert_eq!(l17b, d(400));
    }

    // --- Form 8880 tests ---
    #[test]
    fn f8880_tiers_cap_and_tax_limit() {
        let tiers = [
            SaversTierKernel {
                max_agi_cents: d(24_250),
                rate: normalize_rate(50, 100),
            },
            SaversTierKernel {
                max_agi_cents: d(26_250),
                rate: normalize_rate(20, 100),
            },
            SaversTierKernel {
                max_agi_cents: d(40_250),
                rate: normalize_rate(10, 100),
            },
        ];
        let l6a = compute_f8880_person_contributions(true, d(1_500), d(1_500), d(200), d(2_000));
        assert_eq!(l6a, d(2_000));
        assert_eq!(
            compute_f8880_person_contributions(false, d(2_000), 0, 0, d(2_000)),
            0
        );

        let r50 = compute_f8880_credit(l6a, d(1_000), d(24_000), d(2_000), d(200), &tiers);
        assert_eq!(r50.rate, normalize_rate(50, 100));
        assert_eq!(r50.l10_tentative_cents, d(1_500));
        assert_eq!(r50.l12_credit_cents, d(1_500));

        let r20 = compute_f8880_credit(d(2_000), 0, d(26_000), d(300), 0, &tiers);
        assert_eq!(r20.l10_tentative_cents, d(400));
        assert_eq!(r20.l12_credit_cents, d(300));

        let r10 = compute_f8880_credit(d(2_000), 0, d(40_000), d(1_000), 0, &tiers);
        assert_eq!(r10.l10_tentative_cents, d(200));

        let r0 = compute_f8880_credit(d(2_000), 0, d(50_000), d(1_000), 0, &tiers);
        assert_eq!(r0.l10_tentative_cents, 0);
        assert_eq!(r0.l12_credit_cents, 0);
    }

    // --- Retirement & Form 8606 tests ---
    #[test]
    fn retirement_phaseouts_qcd_and_f8606_prorata() {
        assert_eq!(
            compute_ira_contribution_limit(d(7_500), d(1_100), true, d(50_000)),
            d(8_600)
        );
        assert_eq!(
            compute_ira_contribution_limit(d(7_500), d(1_100), false, d(5_000)),
            d(5_000)
        );

        // Worksheet 1-2: below low, mid (rounds up to $10), $200 floor, above high
        assert_eq!(
            compute_ira_worksheet_1_2_deductible(
                d(7_500),
                d(7_500),
                d(80_000),
                d(81_000),
                d(91_000)
            ),
            d(7_500)
        );
        assert_eq!(
            compute_ira_worksheet_1_2_deductible(
                d(7_500),
                d(7_500),
                d(86_000),
                d(81_000),
                d(91_000)
            ),
            d(3_750)
        );
        assert_eq!(
            compute_ira_worksheet_1_2_deductible(
                d(7_500),
                d(7_500),
                d(90_900),
                d(81_000),
                d(91_000)
            ),
            d(200)
        );
        assert_eq!(
            compute_ira_worksheet_1_2_deductible(
                d(7_500),
                d(7_500),
                d(91_000),
                d(81_000),
                d(91_000)
            ),
            0
        );

        // Roth IRA MAGI phase-out + combined cap
        assert_eq!(
            compute_roth_ira_contribution_cap(
                d(7_500),
                d(2_000),
                d(150_000),
                d(153_000),
                d(168_000),
                3,
                d(10),
                d(200)
            ),
            d(5_500)
        );
        assert_eq!(
            compute_roth_ira_contribution_cap(
                d(7_500),
                0,
                d(160_500),
                d(153_000),
                d(168_000),
                3,
                d(10),
                d(200)
            ),
            d(3_750)
        );
        assert_eq!(
            compute_roth_ira_contribution_cap(
                d(7_500),
                0,
                d(170_000),
                d(153_000),
                d(168_000),
                3,
                d(10),
                d(200)
            ),
            0
        );

        // QCD cap conservation across two 1099-R forms
        let q1 = compute_qcd_reduction(d(80_000), d(80_000), d(111_000), 0);
        let q2 = compute_qcd_reduction(d(50_000), d(50_000), d(111_000), q1.new_qcd_used_cents);
        assert_eq!(q1.allowed_qcd_cents + q2.allowed_qcd_cents, d(111_000));
        assert_eq!(q1.taxable_after_qcd_cents, 0);
        assert_eq!(q2.taxable_after_qcd_cents, d(19_000));

        // Form 8606 pro-rata: basis $10k, year-end FMV $20k, conversion $10k -> 10/30 = 0.333
        assert_eq!(compute_f8606_nondeductible(d(7_500), d(2_000)), d(5_500));
        let p = compute_f8606_pro_rata(d(6_000), d(4_000), 0, d(20_000), 0, d(10_000));
        assert_eq!(p.l3_total_basis_cents, d(10_000));
        assert_eq!(p.l9_total_value_cents, d(30_000));
        assert_eq!(p.l10_basis_ratio, normalize_rate(333, 1_000));
        assert_eq!(p.l11_nontaxable_conversion_cents, d(3_330));
        assert_eq!(p.l18_taxable_conversion_cents, d(6_670));
        assert_eq!(
            p.l13_total_nontaxable_cents + p.l14_remaining_basis_cents,
            p.l3_total_basis_cents
        );

        // Zero denominator safe
        let z = compute_f8606_pro_rata(d(5_000), 0, 0, 0, 0, 0);
        assert_eq!(z.l10_basis_ratio, ExactRate::ZERO);
        assert_eq!(z.l14_remaining_basis_cents, d(5_000));
    }

    // --- Form 5329 tests ---
    #[test]
    fn f5329_early_excess_and_rmd_penalties() {
        let r10 = normalize_rate(10, 100);
        let r25 = normalize_rate(25, 100);
        let r6 = normalize_rate(6, 100);

        // Ordinary + SIMPLE early distributions with general exception
        assert_eq!(
            compute_f5329_early_distribution_tax(d(10_000), d(4_000), d(12_000), 0, 0, r10, r25),
            d(500)
        );
        // Explicit bucket exceptions
        assert_eq!(
            compute_f5329_early_distribution_tax(
                d(10_000),
                d(4_000),
                d(6_000),
                d(4_000),
                d(2_000),
                r10,
                r25
            ),
            d(1_100)
        );

        assert_eq!(compute_f5329_flat_rate_tax(d(3_000), r10), d(300));

        // 6% excess capped at Dec 31 FMV
        assert_eq!(
            compute_f5329_excess_contribution_tax(d(2_000), d(5_000), r6),
            d(120)
        );
        assert_eq!(
            compute_f5329_excess_contribution_tax(d(2_000), d(1_000), r6),
            d(60)
        );

        let rf = compute_f5329_excess_rollforward(d(3_000), d(1_200), d(500));
        assert_eq!(rf.remaining_prior_cents, d(1_800));
        assert_eq!(rf.total_excess_cents, d(2_300));

        // Missed RMD 10% corrected / 25% uncorrected
        assert_eq!(
            compute_f5329_rmd_shortfall_tax(d(10_000), d(6_000), r10),
            d(400)
        );
        assert_eq!(
            compute_f5329_rmd_shortfall_tax(d(10_000), d(6_000), r25),
            d(1_000)
        );
        assert_eq!(compute_f5329_rmd_shortfall_tax(d(5_000), d(6_000), r25), 0);
    }
}
