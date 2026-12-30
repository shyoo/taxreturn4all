//! Pure Wave 2D-D kernels: Form 2210, Schedule AI, filing status, boundaries, and document helpers.
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target under `#![no_std]`:
//! zero `std`, zero `alloc`, zero `serde`, zero `Hash`, only primitive integer math,
//! explicit `while` loops, slice indexing, fixed-size arrays, and
//! `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`.
//!
//! Primary citations:
//! - Form 2210: `irs.dft.f2210.2026, pp. 1-4`; `irs.i2210.2025, pp. 1-8`;
//!   `irs.f1040es.2026, pp. 4-5`; `irs.p505.2026, p. 25`; `congress.usc26.2026 §§ 6621, 6654`.
//! - Schedule AI: `irs.dft.f2210.2026, p. 3`; `irs.p505.2026, pp. 27, 30, 33-43`;
//!   `irs.i2210.2025, pp. 8-10`; `irs.rp-25-32.2025 § 4.01`.
//! - Filing status & dependents: `congress.usc26.2026 §§ 2, 24(c)(1), 32(c)(3), 152, 7703`;
//!   `irs.rp-25-32.2025 §§ 4.05, 4.06, 4.23`; `irs.p501.2025, Table 5`.
//! - Boundaries: `congress.usc26.2026 §§ 31(b), 170(p), 3121(a)`; `irs.f1040s3.2025`.
//! - Documents & field validation: `irs.fw2.2025`; `irs.f1040.2025, p. 1`;
//!   `irs.f1099div.2025`; `irs.i1040sca.2025, p. 3`; `congress.usc26.2026 § 1202`.

use t4a_money_core::{
    ExactRate, mul_rate_cents, mul_rate_dollars_cents, non_negative_cents, normalize_rate,
    round_dollars_cents,
};

use crate::ss_benefits::{SsBenefitsParams, compute_ss_benefits_taxable};
use crate::{max_i64, min_i64};

// ============================================================================
// Section A: Shared Slice & Flag Primitives
// ============================================================================

/// Returns the smaller of two `usize` values without invoking `Ord::min`.
const fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

/// Sums a slice of integer-cent amounts using an explicit index loop
/// (`irs.f1040.2025, p. 1; irs.fw2.2025`).
pub fn sum_document_cents(items: &[i64]) -> i64 {
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < items.len() {
        total += items[i];
        i += 1;
    }
    total
}

/// Sums the non-negative part (`max(0, x)`) of each cent amount in `items`
/// (`irs.fw2.2025, Box 12; irs.i1040sca.2025, p. 3`).
pub fn sum_document_cents_non_negative(items: &[i64]) -> i64 {
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < items.len() {
        total += non_negative_cents(items[i]);
        i += 1;
    }
    total
}

/// Sums `items[i]` where `include[i]` is `true` over the shared slice prefix
/// (`irs.f1040.2025, p. 1; irs.fw2.2025`).
pub fn sum_document_cents_filtered(items: &[i64], include: &[bool]) -> i64 {
    let n = min_usize(items.len(), include.len());
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        if include[i] {
            total += items[i];
        }
        i += 1;
    }
    total
}

/// Sums `max(0, amounts[i])` where `selected[i]` is `true` over the shared slice prefix
/// (`irs.fw2.2025, Box 14; irs.i1040sca.2025, p. 3`).
pub fn sum_non_negative_selected_cents(amounts: &[i64], selected: &[bool]) -> i64 {
    let n = min_usize(amounts.len(), selected.len());
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        if selected[i] {
            total += non_negative_cents(amounts[i]);
        }
        i += 1;
    }
    total
}

/// Counts `true` entries in a boolean flag slice
/// (`congress.usc26.2026 §§ 24(c)(1), 32(c)(3), 152`).
pub fn count_true_flags(flags: &[bool]) -> i64 {
    let mut count: i64 = 0;
    let mut i: usize = 0;
    while i < flags.len() {
        if flags[i] {
            count += 1;
        }
        i += 1;
    }
    count
}

/// Returns `true` if any flag in `flags` is `true`
/// (`irs.n-26-10.2026; congress.usc26.2026 § 170(p)`).
pub fn any_boundary_triggered(flags: &[bool]) -> bool {
    let mut i: usize = 0;
    while i < flags.len() {
        if flags[i] {
            return true;
        }
        i += 1;
    }
    false
}

// ============================================================================
// Section B: Form 2210 — Underpayment of Estimated Tax
// (`irs.dft.f2210.2026, pp. 1-4; irs.i2210.2025, pp. 1-8; irs.p505.2026, p. 25;
//   congress.usc26.2026 §§ 6621, 6654`)
// ============================================================================

/// Converts a proleptic Gregorian calendar date `(year, month, day)` to days since Unix epoch
/// `1970-01-01` using Howard Hinnant's civil-day algorithm (`irs.dft.f2210.2026, p. 4`).
pub const fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = (year as i64) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + (day as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Returns the signed day difference `end_days - start_days` (`irs.dft.f2210.2026, p. 4`).
pub const fn days_between_civil(start_days: i64, end_days: i64) -> i64 {
    end_days - start_days
}

/// Maps a payment civil day to Form 2210 installment column index `0..=3`, or `None` if after
/// the fourth installment due date (`irs.dft.f2210.2026, p. 2, Line 11`).
pub const fn f2210_installment_column_for_day(day: i64, due_days: [i64; 4]) -> Option<usize> {
    if day <= due_days[0] {
        Some(0)
    } else if day <= due_days[1] {
        Some(1)
    } else if day <= due_days[2] {
        Some(2)
    } else if day <= due_days[3] {
        Some(3)
    } else {
        None
    }
}

/// Checks whether a Form 2210 estimated tax payment civil day lies within the valid tax-year
/// payment window `[earliest_day, return_due_day]` (`irs.dft.f2210.2026, p. 2`).
pub const fn f2210_payment_date_in_range(day: i64, earliest_day: i64, return_due_day: i64) -> bool {
    day >= earliest_day && day <= return_due_day
}

/// Inputs for determining Schedule H inclusion on Form 2210 Line 2
/// (`irs.dft.f2210.2026, p. 1, Line 2; irs.i2210.2025, p. 3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210SchHInput {
    pub schh_cents: i64,
    pub l1_cents: i64,
    pub other_l2_cents: i64,
    pub l3_cents: i64,
    pub withholding_l25d_cents: i64,
    pub min_balance_due_cents: i64,
    pub exception1: bool,
}

/// Computes Schedule H employment tax included in Form 2210 Line 2 after the household-employer
/// exception: excluded when `$0` withholding and tax without Schedule H is below `$1,000` (or
/// Exception 1 applies) (`irs.dft.f2210.2026, p. 1; irs.i2210.2025, p. 3`).
pub const fn compute_f2210_schh_included(inp: F2210SchHInput) -> i64 {
    if inp.schh_cents <= 0 {
        return 0;
    }
    let l4_without_schh = non_negative_cents(inp.l1_cents + inp.other_l2_cents + inp.l3_cents);
    let no_wh = inp.withholding_l25d_cents == 0;
    let not_required_without_schh = l4_without_schh < inp.min_balance_due_cents || inp.exception1;
    if no_wh && not_required_without_schh {
        0
    } else {
        inp.schh_cents
    }
}

/// Computes Form 2210 Line 3 refundable credits as a non-positive cent amount:
/// `-max(0, sum(credits))` (`irs.dft.f2210.2026, p. 1, Line 3`).
pub fn compute_f2210_l3_refundable_credits(credits_cents: &[i64]) -> i64 {
    -non_negative_cents(sum_document_cents(credits_cents))
}

/// Computes Form 2210 Line 4 current-year tax: `max(0, Line 1 + Line 2 + Line 3)`
/// (`irs.dft.f2210.2026, p. 1, Line 4`).
pub const fn compute_f2210_l4_current_year_tax(l1_cents: i64, l2_cents: i64, l3_cents: i64) -> i64 {
    non_negative_cents(l1_cents + l2_cents + l3_cents)
}

/// Computes Form 2210 Line 5 current-year required share: `round_dollars(0.90 * Line 4)`
/// (`irs.dft.f2210.2026, p. 1, Line 5; congress.usc26.2026 § 6654(d)(1)(B)(i)`).
pub const fn compute_f2210_l5_current_year_pct(l4_cents: i64, current_year_pct: ExactRate) -> i64 {
    mul_rate_dollars_cents(l4_cents, current_year_pct)
}

/// Computes Form 2210 Line 7 net tax after withholding: `max(0, Line 4 - Line 6)`
/// (`irs.dft.f2210.2026, p. 1, Line 7`).
pub const fn compute_f2210_l7_net_tax_after_wh(l4_cents: i64, l6_cents: i64) -> i64 {
    non_negative_cents(l4_cents - l6_cents)
}

/// Inputs for Form 2210 Line 8 prior-year safe harbor (`100%` or `110%` high-AGI rule)
/// (`irs.dft.f2210.2026, p. 1, Line 8; congress.usc26.2026 § 6654(d)(1)(B)-(C)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210PriorYearInput {
    pub prior_tax_present: bool,
    pub return_filed_12_months: bool,
    pub prior_tax_cents: i64,
    pub prior_agi_cents: i64,
    pub high_agi_threshold_cents: i64,
    pub prior_year_pct: ExactRate,
    pub prior_year_pct_high_agi: ExactRate,
}

/// Computes Form 2210 Line 8 prior-year safe harbor: `100%` (or `110%` if prior AGI exceeds
/// `$150,000` / `$75,000` MFS) of prior-year total tax, or `0` if absent or short tax year
/// (`irs.dft.f2210.2026, p. 1, Line 8; congress.usc26.2026 § 6654(d)(1)(B)-(C)`).
pub const fn compute_f2210_l8_prior_year_safe_harbor(inp: F2210PriorYearInput) -> i64 {
    if !inp.prior_tax_present || !inp.return_filed_12_months {
        return 0;
    }
    let tax = non_negative_cents(inp.prior_tax_cents);
    let rate = if inp.prior_agi_cents > inp.high_agi_threshold_cents {
        inp.prior_year_pct_high_agi
    } else {
        inp.prior_year_pct
    };
    mul_rate_dollars_cents(tax, rate)
}

/// Computes Form 2210 Line 9 required annual payment: `Line 5` if prior-year safe harbor is
/// unavailable, else `min(Line 5, Line 8)`
/// (`irs.dft.f2210.2026, p. 1, Line 9; congress.usc26.2026 § 6654(d)(1)(B)`).
pub const fn compute_f2210_l9_required_annual_payment(
    l5_cents: i64,
    l8_cents: i64,
    prior_tax_present: bool,
    return_filed_12_months: bool,
) -> i64 {
    if !prior_tax_present || !return_filed_12_months {
        l5_cents
    } else {
        min_i64(l5_cents, l8_cents)
    }
}

/// Evaluates Form 2210 Part I no-penalty gate including the `$1,000` de minimis exception
/// (`l4 < $1,000 || l7 < $1,000`), Exception 1 (no prior-year liability), and `l6 >= l9`
/// (`irs.dft.f2210.2026, p. 1, Part I; congress.usc26.2026 § 6654(e)(1)-(2)`).
pub const fn compute_f2210_part1_no_penalty(
    l4_cents: i64,
    l6_cents: i64,
    l7_cents: i64,
    l9_cents: i64,
    min_balance_due_cents: i64,
    exception1: bool,
) -> bool {
    l4_cents < min_balance_due_cents
        || l7_cents < min_balance_due_cents
        || exception1
        || l6_cents >= l9_cents
}

/// Inputs for the Form 2210 early-filing full-payment rule (filed & paid by Feb 1)
/// (`congress.usc26.2026 § 6654(h); irs.dft.f2210.2026, p. 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210EarlyReturnInput {
    pub has_filed_date: bool,
    pub filed_day: i64,
    pub early_return_cutoff_day: i64,
    pub l4_cents: i64,
    pub l6_cents: i64,
    pub es_total_cents: i64,
    pub prior_ovp_cents: i64,
    pub bal_paid_cents: i64,
}

/// Returns `true` when the return is filed on or before the statutory early-return cutoff and
/// total payments cover Form 2210 Line 4 (`congress.usc26.2026 § 6654(h)`).
pub const fn compute_f2210_early_return_paid_in_full(inp: F2210EarlyReturnInput) -> bool {
    if !inp.has_filed_date || inp.filed_day > inp.early_return_cutoff_day {
        return false;
    }
    let bal_paid = non_negative_cents(inp.bal_paid_cents);
    inp.l6_cents + inp.es_total_cents + inp.prior_ovp_cents + bal_paid >= inp.l4_cents
}

/// Dated payment event (civil day + cent amount) for Form 2210 Sections A and B
/// (`irs.dft.f2210.2026, pp. 2, 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210PaymentEvent {
    pub day: i64,
    pub amount_cents: i64,
}

/// Computes Form 2210 Line 10 regular quarterly installment: `round_dollars(Line 9 * 1/4)`
/// (`irs.dft.f2210.2026, p. 2, Line 10`).
pub const fn compute_f2210_l10_regular_installment(
    l9_cents: i64,
    installment_fraction: ExactRate,
) -> i64 {
    mul_rate_dollars_cents(l9_cents, installment_fraction)
}

/// Inputs for Form 2210 Line 11 installment payments across columns `(a)-(d)`
/// (`irs.dft.f2210.2026, p. 2, Line 11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210L11Input {
    pub l6_cents: i64,
    pub installment_fraction: ExactRate,
    pub due_days: [i64; 4],
    pub prior_ovp_cents: i64,
    pub prior_ovp_day: i64,
    pub early_return_bal_paid_cents: i64,
}

/// Allocates quarterly withholding (`1/4 * Line 6`), prior-year overpayment, dated estimated
/// payments, and optional early-return balance payment into Form 2210 Line 11 columns `(a)-(d)`,
/// rounded to whole dollars (`irs.dft.f2210.2026, p. 2, Line 11`).
pub fn compute_f2210_l11_columns(
    inp: F2210L11Input,
    dated_es_payments: &[F2210PaymentEvent],
) -> [i64; 4] {
    let wh_q = mul_rate_dollars_cents(inp.l6_cents, inp.installment_fraction);
    let mut cols: [i64; 4] = [wh_q, wh_q, wh_q, wh_q];

    let prior_ovp = non_negative_cents(inp.prior_ovp_cents);
    if prior_ovp > 0
        && let Some(idx) = f2210_installment_column_for_day(inp.prior_ovp_day, inp.due_days)
    {
        cols[idx] += prior_ovp;
    }

    let mut i: usize = 0;
    while i < dated_es_payments.len() {
        let ev = dated_es_payments[i];
        let amt = non_negative_cents(ev.amount_cents);
        if let Some(idx) = f2210_installment_column_for_day(ev.day, inp.due_days) {
            cols[idx] += amt;
        }
        i += 1;
    }

    let bal_paid = non_negative_cents(inp.early_return_bal_paid_cents);
    if bal_paid > 0 {
        cols[3] += bal_paid;
    }

    let mut c_idx: usize = 0;
    while c_idx < 4 {
        cols[c_idx] = round_dollars_cents(cols[c_idx]);
        c_idx += 1;
    }
    cols
}

/// Computes Form 2210 Line 15 net payment available for current column: `max(0, Line 13 - Line 14)`
/// (`irs.dft.f2210.2026, p. 2, Line 15`).
pub const fn compute_f2210_l15_available_payment(l13_cents: i64, l14_cents: i64) -> i64 {
    non_negative_cents(l13_cents - l14_cents)
}

/// Computes Form 2210 Line 16 unabsorbed prior shortfall carried forward
/// (`irs.dft.f2210.2026, p. 2, Line 16`).
pub const fn compute_f2210_l16_unabsorbed_shortfall(
    l13_cents: i64,
    l14_cents: i64,
    l15_cents: i64,
) -> i64 {
    if l15_cents == 0 {
        non_negative_cents(l14_cents - l13_cents)
    } else {
        0
    }
}

/// Computes Form 2210 Line 17 installment underpayment (`irs.dft.f2210.2026, p. 2, Line 17`).
pub const fn compute_f2210_l17_underpayment(
    l10_cents: i64,
    l15_cents: i64,
    part1_no_penalty: bool,
) -> i64 {
    if part1_no_penalty {
        0
    } else {
        non_negative_cents(l10_cents - l15_cents)
    }
}

/// Computes Form 2210 Line 18 installment overpayment (`irs.dft.f2210.2026, p. 2, Line 18`).
pub const fn compute_f2210_l18_overpayment(
    l10_cents: i64,
    l15_cents: i64,
    part1_no_penalty: bool,
) -> i64 {
    if part1_no_penalty {
        0
    } else {
        non_negative_cents(l15_cents - l10_cents)
    }
}

/// Full Form 2210 Part III Section A lines 12–18 across columns `(a)-(d)`
/// (`irs.dft.f2210.2026, p. 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210SectionAOut {
    pub l12: [i64; 4],
    pub l13: [i64; 4],
    pub l14: [i64; 4],
    pub l15: [i64; 4],
    pub l16: [i64; 4],
    pub l17: [i64; 4],
    pub l18: [i64; 4],
}

/// Computes all Form 2210 Part III Section A lines 12–18 across columns `(a)-(d)`
/// (`irs.dft.f2210.2026, p. 2`).
pub fn compute_f2210_section_a(
    l10: [i64; 4],
    l11: [i64; 4],
    part1_no_penalty: bool,
) -> F2210SectionAOut {
    let mut l12: [i64; 4] = [0; 4];
    let mut l13: [i64; 4] = [0; 4];
    let mut l14: [i64; 4] = [0; 4];
    let mut l15: [i64; 4] = [0; 4];
    let mut l16: [i64; 4] = [0; 4];
    let mut l17: [i64; 4] = [0; 4];
    let mut l18: [i64; 4] = [0; 4];

    let mut idx: usize = 0;
    while idx < 4 {
        if idx == 0 {
            l15[0] = l11[0];
        } else {
            l12[idx] = l18[idx - 1];
            l13[idx] = l11[idx] + l12[idx];
            l14[idx] = l16[idx - 1] + l17[idx - 1];
            l15[idx] = compute_f2210_l15_available_payment(l13[idx], l14[idx]);
            l16[idx] = compute_f2210_l16_unabsorbed_shortfall(l13[idx], l14[idx], l15[idx]);
        }
        l17[idx] = compute_f2210_l17_underpayment(l10[idx], l15[idx], part1_no_penalty);
        l18[idx] = compute_f2210_l18_overpayment(l10[idx], l15[idx], part1_no_penalty);
        idx += 1;
    }

    F2210SectionAOut {
        l12,
        l13,
        l14,
        l15,
        l16,
        l17,
        l18,
    }
}

/// One quarterly `IRC § 6621` rate period for Form 2210 Part III Section B Regular Method
/// (`irs.dft.f2210.2026, p. 4; irs.irb-26-08.2026; irs.irb-26-22.2026; irs.rr-26-15.2026; irs.rr-26-25.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210RatePeriodKernel {
    pub start_day: i64,
    pub end_day: i64,
    pub rate_pct: ExactRate,
    pub full_days: [i64; 4],
}

/// Form 2210 Part III Section B Regular Method day counts and exact-cent penalties
/// (`[rate_period][column]`) (`irs.dft.f2210.2026, p. 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F2210SectionBOut {
    pub days: [[i64; 4]; 4],
    pub cents: [[i64; 4]; 4],
}

/// Accumulates one FIFO underpayment slice across up to 4 `IRC § 6621` rate periods, preserving
/// exact cents per worksheet line (`irs.dft.f2210.2026, p. 4`).
fn accumulate_f2210_slice(
    out: &mut F2210SectionBOut,
    col: usize,
    amount_cents: i64,
    start_day: i64,
    end_day: i64,
    denominator_days: i64,
    rate_periods: &[F2210RatePeriodKernel],
) {
    if denominator_days <= 0 {
        return;
    }
    let n_rp = min_usize(rate_periods.len(), 4);
    let mut rp_idx: usize = 0;
    while rp_idx < n_rp {
        let rp = rate_periods[rp_idx];
        if rp.full_days[col] != 0 {
            let eff_start = max_i64(start_day, rp.start_day);
            let eff_end = min_i64(end_day, rp.end_day);
            if eff_end > eff_start {
                let days = days_between_civil(eff_start, eff_end);
                let rate = normalize_rate(
                    (days as i128) * rp.rate_pct.num,
                    (denominator_days as i128) * rp.rate_pct.den,
                );
                let pen = mul_rate_cents(amount_cents, rate);
                out.cents[rp_idx][col] += pen;
                out.days[rp_idx][col] = max_i64(out.days[rp_idx][col], days);
            }
        }
        rp_idx += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_f2210_col(
    out: &mut F2210SectionBOut,
    rem_col: &mut i64,
    amt: &mut i64,
    col: usize,
    due_day: i64,
    end_day: i64,
    denominator_days: i64,
    rate_periods: &[F2210RatePeriodKernel],
) {
    if *rem_col > 0 && *amt > 0 {
        let take = min_i64(*rem_col, *amt);
        accumulate_f2210_slice(
            out,
            col,
            take,
            due_day,
            end_day,
            denominator_days,
            rate_periods,
        );
        *rem_col -= take;
        *amt -= take;
    }
}

/// Computes Form 2210 Part III Section B Regular Method underpayment penalty worksheet across
/// 4 installment columns and up to 4 `IRC § 6621` rate periods, given `sorted_pool` sorted by
/// civil day (`irs.dft.f2210.2026, p. 4; congress.usc26.2026 §§ 6621, 6654`).
pub fn compute_f2210_section_b(
    rem_l1a: [i64; 4],
    due_days: [i64; 4],
    return_due_day: i64,
    denominator_days: i64,
    sorted_pool: &[F2210PaymentEvent],
    rate_periods: &[F2210RatePeriodKernel],
) -> F2210SectionBOut {
    let mut out = F2210SectionBOut {
        days: [[0; 4]; 4],
        cents: [[0; 4]; 4],
    };

    let mut rem0 = rem_l1a[0];
    let mut rem1 = rem_l1a[1];
    let mut rem2 = rem_l1a[2];
    let mut rem3 = rem_l1a[3];
    if rem0 <= 0 && rem1 <= 0 && rem2 <= 0 && rem3 <= 0 {
        return out;
    }

    let mut p_idx: usize = 0;
    while p_idx < sorted_pool.len() {
        let t = sorted_pool[p_idx].day;
        let mut amt = sorted_pool[p_idx].amount_cents;
        if amt > 0 {
            let k: usize = if t <= due_days[1] {
                1
            } else if t <= due_days[2] {
                2
            } else if t <= due_days[3] {
                3
            } else {
                4
            };
            let end_day = min_i64(t, return_due_day);
            if k >= 1 {
                apply_f2210_col(
                    &mut out,
                    &mut rem0,
                    &mut amt,
                    0,
                    due_days[0],
                    end_day,
                    denominator_days,
                    rate_periods,
                );
            }
            if k >= 2 {
                apply_f2210_col(
                    &mut out,
                    &mut rem1,
                    &mut amt,
                    1,
                    due_days[1],
                    end_day,
                    denominator_days,
                    rate_periods,
                );
            }
            if k >= 3 {
                apply_f2210_col(
                    &mut out,
                    &mut rem2,
                    &mut amt,
                    2,
                    due_days[2],
                    end_day,
                    denominator_days,
                    rate_periods,
                );
            }
            if k >= 4 {
                apply_f2210_col(
                    &mut out,
                    &mut rem3,
                    &mut amt,
                    3,
                    due_days[3],
                    end_day,
                    denominator_days,
                    rate_periods,
                );
            }
        }
        p_idx += 1;
    }

    if rem0 > 0 {
        accumulate_f2210_slice(
            &mut out,
            0,
            rem0,
            due_days[0],
            return_due_day,
            denominator_days,
            rate_periods,
        );
    }
    if rem1 > 0 {
        accumulate_f2210_slice(
            &mut out,
            1,
            rem1,
            due_days[1],
            return_due_day,
            denominator_days,
            rate_periods,
        );
    }
    if rem2 > 0 {
        accumulate_f2210_slice(
            &mut out,
            2,
            rem2,
            due_days[2],
            return_due_day,
            denominator_days,
            rate_periods,
        );
    }
    if rem3 > 0 {
        accumulate_f2210_slice(
            &mut out,
            3,
            rem3,
            due_days[3],
            return_due_day,
            denominator_days,
            rate_periods,
        );
    }

    out
}

/// Computes Form 2210 Line 19 penalty rounded to whole dollars from Section B Line 14 cents
/// (`irs.dft.f2210.2026, p. 4, Line 19`).
pub const fn compute_f2210_l19_penalty(ws_b_l14_cents: i64) -> i64 {
    round_dollars_cents(ws_b_l14_cents)
}

// ============================================================================
// Section C: Schedule AI (Form 2210) — Annualized Income Installment Method
// (`irs.dft.f2210.2026, p. 3; irs.p505.2026, pp. 27, 30, 33-43; irs.i2210.2025, pp. 8-10`)
// ============================================================================

/// Statutory Schedule AI annualization factors for Jan–Mar (`4`), Jan–May (`2.4 = 12/5`),
/// Jan–Aug (`1.5 = 3/2`), and Jan–Dec (`1`) (`irs.dft.f2210.2026, p. 3, Line 2`).
pub const SCHAI_ANNUALIZATION_FACTORS: [ExactRate; 4] = [
    ExactRate { num: 4, den: 1 },
    ExactRate { num: 12, den: 5 },
    ExactRate { num: 3, den: 2 },
    ExactRate { num: 1, den: 1 },
];

/// Annualizes a cumulative period cent amount by `factor`, rounded to whole dollars
/// (`irs.dft.f2210.2026, p. 3, Line 3`).
pub const fn schai_annualize_cents(period_cents: i64, factor: ExactRate) -> i64 {
    mul_rate_dollars_cents(period_cents, factor)
}

/// De-annualizes an annualized cent amount back to the cumulative period using `1 / factor`,
/// rounded to whole dollars (`irs.dft.f2210.2026, p. 3`).
pub const fn schai_deannualize_cents(annual_cents: i64, factor: ExactRate) -> i64 {
    mul_rate_dollars_cents(annual_cents, normalize_rate(factor.den, factor.num))
}

/// Converts annualized SE tax (Schedule AI Line 15) into the cumulative period deductible half
/// of SE tax using `factor.den / (2 * factor.num)` (`irs.dft.f2210.2026, p. 3`).
pub const fn schai_period_se_deduction_cents(
    annual_se_tax_l15_cents: i64,
    factor: ExactRate,
) -> i64 {
    mul_rate_dollars_cents(
        annual_se_tax_l15_cents,
        normalize_rate(factor.den, 2 * factor.num),
    )
}

/// Computes a discrete step phaseout reduction above `threshold_cents`, with optional ceiling
/// rounding (`ceil` = `true` for "each $1,000 or fraction thereof")
/// (`irs.p505.2026; congress.pl119-21.2025`).
pub const fn compute_schai_step_phaseout(
    magi_cents: i64,
    threshold_cents: i64,
    step_cents: i64,
    reduction_per_step_cents: i64,
    ceil: bool,
) -> i64 {
    let excess = non_negative_cents(magi_cents - threshold_cents);
    if excess <= 0 || step_cents <= 0 {
        return 0;
    }
    let steps = if ceil {
        (excess + step_cents - 1) / step_cents
    } else {
        excess / step_cents
    };
    reduction_per_step_cents * steps
}

/// Computes annualized taxable Social Security benefits via the shared `IRC § 86` kernel
/// (`irs.p505.2026, Worksheet 2-2, p. 33; congress.usc26.2026 § 86`).
pub fn compute_schai_taxable_ss_annualized(
    annual_gross_ss_cents: i64,
    annual_other_income_cents: i64,
    tax_exempt_interest_cents: i64,
    p: SsBenefitsParams,
) -> i64 {
    compute_ss_benefits_taxable(
        annual_gross_ss_cents,
        annual_other_income_cents,
        tax_exempt_interest_cents,
        0,
        p,
    )
}

/// Inputs for one person and period of Schedule AI Part II (`Lines 28–36`)
/// (`irs.dft.f2210.2026, p. 3, Part II`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiPart2Input {
    pub se_net_profit_cents: i64,
    pub ss_wages_cents: i64,
    pub net_earnings_factor: ExactRate,
    pub min_net_earnings_cents: i64,
    pub ss_limit_cents: i64,
    pub se_ss_rate: ExactRate,
    pub se_medicare_rate: ExactRate,
}

/// Outputs for one person and period of Schedule AI Part II (`Lines 28–36`)
/// (`irs.dft.f2210.2026, p. 3, Part II`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiPart2Out {
    pub l28_cents: i64,
    pub l29_cents: i64,
    pub l30_cents: i64,
    pub l31_cents: i64,
    pub l33_cents: i64,
    pub l35_cents: i64,
    pub l36_cents: i64,
}

/// Computes Schedule AI Part II annualized SE tax (`Lines 28–36`) using prorated TY2026 SS wage
/// caps (`$46,125 / $76,875 / $123,000 / $184,500`) (`irs.dft.f2210.2026, p. 3, Part II`).
pub const fn compute_schai_part2_period(inp: SchAiPart2Input) -> SchAiPart2Out {
    let se_profit = non_negative_cents(inp.se_net_profit_cents);
    let raw_ne = mul_rate_dollars_cents(se_profit, inp.net_earnings_factor);
    let l28_cents = if raw_ne < inp.min_net_earnings_cents {
        0
    } else {
        raw_ne
    };
    let l29_cents = inp.ss_limit_cents;
    let l30_cents = non_negative_cents(inp.ss_wages_cents);
    let l31_cents = non_negative_cents(l29_cents - l30_cents);
    let l33_cents = mul_rate_dollars_cents(min_i64(l28_cents, l31_cents), inp.se_ss_rate);
    let l35_cents = mul_rate_dollars_cents(l28_cents, inp.se_medicare_rate);
    let l36_cents = l33_cents + l35_cents;
    SchAiPart2Out {
        l28_cents,
        l29_cents,
        l30_cents,
        l31_cents,
        l33_cents,
        l35_cents,
        l36_cents,
    }
}

/// Inputs for annualized Schedule 1-A deductions on Schedule AI Line 9b
/// (`irs.dft.f2210.2026, p. 3, Line 9b; congress.pl119-21.2025 §§ 70103, 70201-70203`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiSch1aInput {
    pub factor: ExactRate,
    pub annual_magi_cents: i64,
    pub is_mfs: bool,
    pub ssn_ok: bool,
    pub period_tips_cents: i64,
    pub tips_max_cents: i64,
    pub tips_phaseout_cents: i64,
    pub tips_step_cents: i64,
    pub tips_reduction_per_step_cents: i64,
    pub period_ot_cents: i64,
    pub ot_max_cents: i64,
    pub ot_phaseout_cents: i64,
    pub ot_step_cents: i64,
    pub ot_reduction_per_step_cents: i64,
    pub period_car_interest_cents: i64,
    pub car_max_cents: i64,
    pub car_phaseout_cents: i64,
    pub car_step_cents: i64,
    pub car_reduction_per_step_cents: i64,
    pub senior_amount_cents: i64,
    pub senior_phaseout_cents: i64,
    pub senior_phaseout_rate: ExactRate,
    pub tp_senior_eligible: bool,
    pub sp_senior_eligible: bool,
}

/// Output of annualized Schedule 1-A computation (`total_cents` and `senior_cents` subset for
/// Form 6251 Line 1a) (`irs.dft.f2210.2026, p. 3, Line 9b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiSch1aOut {
    pub total_cents: i64,
    pub senior_cents: i64,
}

/// Computes annualized Schedule 1-A deductions (Qualified Tips, Overtime, Car Loan Interest,
/// and Enhanced Senior Deduction) (`irs.dft.f2210.2026, p. 3, Line 9b`).
pub const fn compute_schai_annual_sch1a(inp: SchAiSch1aInput) -> SchAiSch1aOut {
    let tips_raw = mul_rate_dollars_cents(non_negative_cents(inp.period_tips_cents), inp.factor);
    let tips_ded = if tips_raw > 0 && !inp.is_mfs && inp.ssn_ok {
        let capped = min_i64(tips_raw, inp.tips_max_cents);
        let red = compute_schai_step_phaseout(
            inp.annual_magi_cents,
            inp.tips_phaseout_cents,
            inp.tips_step_cents,
            inp.tips_reduction_per_step_cents,
            false,
        );
        non_negative_cents(capped - red)
    } else {
        0
    };

    let ot_raw = mul_rate_dollars_cents(non_negative_cents(inp.period_ot_cents), inp.factor);
    let ot_ded = if ot_raw > 0 && !inp.is_mfs && inp.ssn_ok {
        let capped = min_i64(ot_raw, inp.ot_max_cents);
        let red = compute_schai_step_phaseout(
            inp.annual_magi_cents,
            inp.ot_phaseout_cents,
            inp.ot_step_cents,
            inp.ot_reduction_per_step_cents,
            false,
        );
        non_negative_cents(capped - red)
    } else {
        0
    };

    let car_raw = mul_rate_dollars_cents(
        non_negative_cents(inp.period_car_interest_cents),
        inp.factor,
    );
    let car_ded = if car_raw > 0 {
        let capped = min_i64(car_raw, inp.car_max_cents);
        let red = compute_schai_step_phaseout(
            inp.annual_magi_cents,
            inp.car_phaseout_cents,
            inp.car_step_cents,
            inp.car_reduction_per_step_cents,
            true,
        );
        non_negative_cents(capped - red)
    } else {
        0
    };

    let senior_cents = if !inp.is_mfs {
        let red = mul_rate_dollars_cents(
            non_negative_cents(inp.annual_magi_cents - inp.senior_phaseout_cents),
            inp.senior_phaseout_rate,
        );
        let per_person = non_negative_cents(inp.senior_amount_cents - red);
        (if inp.tp_senior_eligible {
            per_person
        } else {
            0
        }) + (if inp.sp_senior_eligible {
            per_person
        } else {
            0
        })
    } else {
        0
    };

    SchAiSch1aOut {
        total_cents: tips_ded + ot_ded + car_ded + senior_cents,
        senior_cents,
    }
}

/// Inputs for Schedule AI itemized deductions across Lines 4–6
/// (`irs.dft.f2210.2026, p. 3, Lines 4-6; irs.p505.2026, p. 27`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiItemizedInput {
    pub factor: ExactRate,
    pub l3_annual_agi_cents: i64,
    pub med_paid_cents: i64,
    pub med_agi_floor_rate: ExactRate,
    pub salt_paid_cents: i64,
    pub is_mfs: bool,
    pub salt_mfs_divisor: i64,
    pub salt_threshold_cents: i64,
    pub salt_phase_down_rate: ExactRate,
    pub salt_cap_cents: i64,
    pub salt_floor_cents: i64,
    pub mort_mip_cents: i64,
    pub ch_cash_cents: i64,
    pub ch_noncash_cents: i64,
    pub charity_agi_floor_rate: ExactRate,
    pub item_other_cents: i64,
}

/// Output of Schedule AI itemized deduction annualization (`l4`, `l6`, and annualized SALT)
/// (`irs.dft.f2210.2026, p. 3, Lines 4-6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiItemizedOut {
    pub l4_cents: i64,
    pub l6_cents: i64,
    pub ann_salt_cents: i64,
}

/// Computes Schedule AI itemized deductions (`Lines 4` and `6`) including annualized medical
/// AGI floor, OBBBA SALT phase-down, and `0.5%` charitable AGI floor
/// (`irs.dft.f2210.2026, p. 3; irs.p505.2026, p. 27`).
pub const fn compute_schai_period_itemized(inp: SchAiItemizedInput) -> SchAiItemizedOut {
    let med_paid = non_negative_cents(inp.med_paid_cents);
    let ann_med = non_negative_cents(
        mul_rate_dollars_cents(med_paid, inp.factor)
            - mul_rate_dollars_cents(
                non_negative_cents(inp.l3_annual_agi_cents),
                inp.med_agi_floor_rate,
            ),
    );
    let per_med = schai_deannualize_cents(ann_med, inp.factor);

    let mfs_div: i128 = if inp.is_mfs {
        inp.salt_mfs_divisor as i128
    } else {
        1
    };
    let div_r = normalize_rate(1, mfs_div);
    let salt_red = mul_rate_dollars_cents(
        non_negative_cents(inp.l3_annual_agi_cents - inp.salt_threshold_cents),
        inp.salt_phase_down_rate,
    );
    let salt_cap = mul_rate_dollars_cents(
        max_i64(inp.salt_cap_cents - salt_red, inp.salt_floor_cents),
        div_r,
    );
    let per_salt_cap = schai_deannualize_cents(salt_cap, inp.factor);
    let per_salt = min_i64(non_negative_cents(inp.salt_paid_cents), per_salt_cap);
    let ann_salt_cents = mul_rate_dollars_cents(per_salt, inp.factor);

    let mort_mip = non_negative_cents(inp.mort_mip_cents);
    let ch_total = non_negative_cents(inp.ch_cash_cents) + non_negative_cents(inp.ch_noncash_cents);
    let ann_ch_total = mul_rate_dollars_cents(ch_total, inp.factor);
    let ann_ch_floor = mul_rate_dollars_cents(
        non_negative_cents(inp.l3_annual_agi_cents),
        inp.charity_agi_floor_rate,
    );
    let per_ch =
        schai_deannualize_cents(non_negative_cents(ann_ch_total - ann_ch_floor), inp.factor);
    let item_other = non_negative_cents(inp.item_other_cents);

    let l4_cents = per_med + per_salt + mort_mip + per_ch + item_other;
    let l6_cents = mul_rate_dollars_cents(l4_cents, inp.factor);
    SchAiItemizedOut {
        l4_cents,
        l6_cents,
        ann_salt_cents,
    }
}

/// Inputs for annualized QBI deduction on Schedule AI Line 9a
/// (`irs.dft.f2210.2026, p. 3, Line 9a; congress.usc26.2026 § 199A`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiQbiInput {
    pub ann_qbi_cents: i64,
    pub qbi_rate: ExactRate,
    pub ti_before_qbi_cents: i64,
    pub ann_pref_total_cents: i64,
    pub is_active_qbi: bool,
    pub active_qbi_min_threshold_cents: i64,
    pub active_qbi_min_deduction_cents: i64,
}

/// Output of annualized QBI calculation (`l9a_cents` and tentative 20% `qbi_20_cents`)
/// (`irs.dft.f2210.2026, p. 3, Line 9a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiQbiOut {
    pub l9a_cents: i64,
    pub qbi_20_cents: i64,
}

/// Computes Schedule AI Line 9a annualized QBI deduction including the active-QBI minimum floor
/// (`irs.dft.f2210.2026, p. 3, Line 9a; congress.usc26.2026 § 199A`).
pub const fn compute_schai_qbi_l9a(inp: SchAiQbiInput) -> SchAiQbiOut {
    let qbi_20_cents = mul_rate_dollars_cents(non_negative_cents(inp.ann_qbi_cents), inp.qbi_rate);
    let ord_ti_before_qbi = non_negative_cents(inp.ti_before_qbi_cents - inp.ann_pref_total_cents);
    let ti_qbi_cap = mul_rate_dollars_cents(ord_ti_before_qbi, inp.qbi_rate);
    let active_min = inp.is_active_qbi && inp.ann_qbi_cents >= inp.active_qbi_min_threshold_cents;
    let l9a_cents = if qbi_20_cents <= 0 && !active_min {
        0
    } else if active_min {
        max_i64(
            min_i64(qbi_20_cents, ti_qbi_cap),
            inp.active_qbi_min_deduction_cents,
        )
    } else {
        min_i64(qbi_20_cents, ti_qbi_cap)
    };
    SchAiQbiOut {
        l9a_cents,
        qbi_20_cents,
    }
}

/// Computes ordinary-rate AMT tentative minimum tax (26% / 28% with breakpoint offset)
/// (`irs.f6251.2026, Line 7; irs.rp-25-32.2025 § 4.02`).
pub const fn compute_schai_amt_ordinary_tax(
    excess_cents: i64,
    breakpoint_cents: i64,
    breakpoint_offset_cents: i64,
    rate_26: ExactRate,
    rate_28: ExactRate,
) -> i64 {
    let x = non_negative_cents(excess_cents);
    if x <= breakpoint_cents {
        mul_rate_dollars_cents(x, rate_26)
    } else {
        round_dollars_cents(mul_rate_cents(x, rate_28) - breakpoint_offset_cents)
    }
}

/// Inputs for Schedule AI annualized Form 6251 Lines 1–6 and ordinary TMT
/// (`irs.f6251.2026; irs.dft.f2210.2026, p. 3, Line 16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiAmtBaseInput {
    pub is_mfs: bool,
    pub l3_annual_agi_cents: i64,
    pub l7_std_cents: i64,
    pub l8_ded_cents: i64,
    pub l9a_qbi_cents: i64,
    pub l9b_sch1a_cents: i64,
    pub l9b_senior_cents: i64,
    pub itemizes: bool,
    pub annual_salt_ded_cents: i64,
    pub annual_amt_prefs_cents: i64,
    pub exemption_cents: i64,
    pub exemption_mfs_cents: i64,
    pub phaseout_start_cents: i64,
    pub phaseout_rate: ExactRate,
    pub mfs_addback_start_cents: i64,
    pub mfs_addback_rate: ExactRate,
    pub breakpoint_cents: i64,
    pub breakpoint_offset_cents: i64,
    pub rate_26: ExactRate,
    pub rate_28: ExactRate,
}

/// Output of Schedule AI annualized Form 6251 base (`l6_cents` and `ord_tmt_cents`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiAmtBaseOut {
    pub l6_cents: i64,
    pub ord_tmt_cents: i64,
}

/// Computes annualized Form 6251 Line 6 taxable excess and ordinary-rate TMT
/// (`irs.f6251.2026, Lines 1-7; irs.dft.f2210.2026, p. 3, Line 16`).
pub const fn compute_schai_amt_base(inp: SchAiAmtBaseInput) -> SchAiAmtBaseOut {
    let f6251_l1a = inp.l8_ded_cents
        + inp.l9a_qbi_cents
        + non_negative_cents(inp.l9b_sch1a_cents - inp.l9b_senior_cents);
    let f6251_l1b = inp.l3_annual_agi_cents - f6251_l1a;
    let f6251_l2a = if inp.itemizes {
        inp.annual_salt_ded_cents
    } else {
        inp.l7_std_cents
    };
    let l4_raw = f6251_l1b + f6251_l2a + inp.annual_amt_prefs_cents;
    let l4 = if inp.is_mfs && l4_raw > inp.mfs_addback_start_cents {
        let addback = min_i64(
            mul_rate_dollars_cents(l4_raw - inp.mfs_addback_start_cents, inp.mfs_addback_rate),
            inp.exemption_mfs_cents,
        );
        l4_raw + addback
    } else {
        l4_raw
    };
    let red = mul_rate_dollars_cents(
        non_negative_cents(l4_raw - inp.phaseout_start_cents),
        inp.phaseout_rate,
    );
    let l5 = non_negative_cents(inp.exemption_cents - red);
    let l6_cents = non_negative_cents(l4 - l5);
    let ord_tmt_cents = if l6_cents <= 0 {
        0
    } else {
        compute_schai_amt_ordinary_tax(
            l6_cents,
            inp.breakpoint_cents,
            inp.breakpoint_offset_cents,
            inp.rate_26,
            inp.rate_28,
        )
    };
    SchAiAmtBaseOut {
        l6_cents,
        ord_tmt_cents,
    }
}

/// Inputs for Form 6251 Part III preferential capital-gain/dividend AMT TMT computation
/// (`irs.f6251.2026, Part III, Lines 15-38`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiAmtPrefInput {
    pub l6_cents: i64,
    pub ord_tmt_cents: i64,
    pub l10_cap_cents: i64,
    pub l13_cents: i64,
    pub l14_cents: i64,
    pub l20_ord_cents: i64,
    pub l27_ord_cents: i64,
    pub zero_ceil_cents: i64,
    pub fifteen_ceil_cents: i64,
    pub rate_fifteen: ExactRate,
    pub rate_twenty: ExactRate,
    pub rate_1250_max: ExactRate,
    pub breakpoint_cents: i64,
    pub breakpoint_offset_cents: i64,
    pub rate_26: ExactRate,
    pub rate_28: ExactRate,
}

/// Computes Form 6251 Part III TMT using maximum capital-gain rates, capped at ordinary TMT
/// (`irs.f6251.2026, Part III, Lines 15-38`).
pub const fn compute_schai_amt_pref_tmt(inp: SchAiAmtPrefInput) -> i64 {
    let l15 = min_i64(inp.l13_cents + inp.l14_cents, inp.l10_cap_cents);
    let l16 = min_i64(inp.l6_cents, l15);
    let l17 = non_negative_cents(inp.l6_cents - l16);
    let l18 = compute_schai_amt_ordinary_tax(
        l17,
        inp.breakpoint_cents,
        inp.breakpoint_offset_cents,
        inp.rate_26,
        inp.rate_28,
    );
    let l21 = non_negative_cents(inp.zero_ceil_cents - inp.l20_ord_cents);
    let l22 = min_i64(inp.l6_cents, inp.l13_cents);
    let l23 = min_i64(l21, l22);
    let l24 = non_negative_cents(l22 - l23);
    let l26 = min_i64(inp.l6_cents, inp.fifteen_ceil_cents);
    let l29 = inp.l27_ord_cents + l23;
    let l30 = non_negative_cents(l26 - l29);
    let l31 = min_i64(l24, l30);
    let l32 = mul_rate_dollars_cents(l31, inp.rate_fifteen);
    let l33 = l23 + l31;
    let l34 = non_negative_cents(l22 - l33);
    let l35 = mul_rate_dollars_cents(l34, inp.rate_twenty);
    let l38 = if inp.l14_cents > 0 {
        let base_1250 = min_i64(non_negative_cents(inp.l6_cents - l17 - l22), inp.l14_cents);
        mul_rate_dollars_cents(base_1250, inp.rate_1250_max)
    } else {
        0
    };
    min_i64(l18 + l32 + l35 + l38, inp.ord_tmt_cents)
}

/// Computes annualized Net Investment Income Tax (`IRC § 1411`) for Schedule AI Line 16
/// (`irs.dft.f2210.2026, p. 3, Line 16`).
pub const fn compute_schai_niit(
    ann_nii_cents: i64,
    l3_agi_cents: i64,
    niit_threshold_cents: i64,
    niit_rate: ExactRate,
) -> i64 {
    let niit_excess = non_negative_cents(l3_agi_cents - niit_threshold_cents);
    mul_rate_dollars_cents(min_i64(ann_nii_cents, niit_excess), niit_rate)
}

/// Computes annualized Additional Medicare Tax (`IRC § 3101(b)(2)`) for Schedule AI Line 16
/// (`irs.dft.f2210.2026, p. 3, Line 16`).
pub const fn compute_schai_addl_medicare(
    ann_med_wages_cents: i64,
    ann_se_ne_cents: i64,
    addl_threshold_cents: i64,
    addl_rate: ExactRate,
) -> i64 {
    let w_ex = non_negative_cents(ann_med_wages_cents - addl_threshold_cents);
    let rem_thr = non_negative_cents(addl_threshold_cents - ann_med_wages_cents);
    let se_ex = non_negative_cents(ann_se_ne_cents - rem_thr);
    mul_rate_dollars_cents(w_ex + se_ex, addl_rate)
}

/// Inputs for Schedule AI Line 18 annualized credits
/// (`irs.dft.f2210.2026, p. 3, Line 18`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiCreditsInput {
    pub l14_reg_tax_cents: i64,
    pub amt_cents: i64,
    pub tmt_cents: i64,
    pub l3_agi_cents: i64,
    pub tent_ctc_cents: i64,
    pub ctc_threshold_cents: i64,
    pub ctc_step_cents: i64,
    pub ctc_reduction_cents: i64,
    pub f8880_l7_cents: i64,
    pub savers_rate: ExactRate,
    pub other_nonref_cents: i64,
    pub refundable_credits_cents: i64,
}

/// Computes Schedule AI Line 18 annualized credits (CTC/ODC after phaseout, Saver's Credit,
/// other nonrefundable credits, and refundable credits) (`irs.dft.f2210.2026, p. 3, Line 18`).
pub const fn compute_schai_credits_l18(inp: SchAiCreditsInput) -> i64 {
    let tax_cap =
        inp.l14_reg_tax_cents + max_i64(inp.amt_cents, inp.tmt_cents - inp.l14_reg_tax_cents);
    let ctc_red = compute_schai_step_phaseout(
        inp.l3_agi_cents,
        inp.ctc_threshold_cents,
        inp.ctc_step_cents,
        inp.ctc_reduction_cents,
        true,
    );
    let ctc_allowed = min_i64(non_negative_cents(inp.tent_ctc_cents - ctc_red), tax_cap);
    let rem_tax = non_negative_cents(tax_cap - ctc_allowed);
    let savers = min_i64(
        mul_rate_dollars_cents(inp.f8880_l7_cents, inp.savers_rate),
        rem_tax,
    );
    let rem_tax2 = non_negative_cents(rem_tax - savers);
    let other_nonref = min_i64(inp.other_nonref_cents, rem_tax2);
    ctc_allowed + savers + other_nonref + non_negative_cents(inp.refundable_credits_cents)
}

/// Cumulative installment cap outputs for one period of Schedule AI (`Lines 21–27`)
/// (`irs.dft.f2210.2026, p. 3, Lines 21-27`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchAiInstallmentStepOut {
    pub l21_cents: i64,
    pub l22_cents: i64,
    pub l23_cents: i64,
    pub l24_cents: i64,
    pub l25_cents: i64,
    pub l26_cents: i64,
    pub l27_cents: i64,
}

/// Computes one column of Schedule AI cumulative installment tax caps (`Lines 21–27`)
/// (`irs.dft.f2210.2026, p. 3, Lines 21-27`).
pub const fn compute_schai_installment_step(
    l19_cents: i64,
    l20_pct: ExactRate,
    cum_l27_cents: i64,
    l24_reg_cents: i64,
    prev_unabsorbed_cents: i64,
) -> SchAiInstallmentStepOut {
    let l21_cents = mul_rate_dollars_cents(l19_cents, l20_pct);
    let l22_cents = cum_l27_cents;
    let l23_cents = non_negative_cents(l21_cents - l22_cents);
    let l24_cents = l24_reg_cents;
    let l25_cents = non_negative_cents(prev_unabsorbed_cents);
    let l26_cents = l24_cents + l25_cents;
    let l27_cents = min_i64(l23_cents, l26_cents);
    SchAiInstallmentStepOut {
        l21_cents,
        l22_cents,
        l23_cents,
        l24_cents,
        l25_cents,
        l26_cents,
        l27_cents,
    }
}

/// Computes all four columns of Schedule AI cumulative installment tax caps (`Lines 21–27`)
/// (`irs.dft.f2210.2026, p. 3, Lines 21-27`).
pub fn compute_schai_all_installment_caps(
    l19_cents: [i64; 4],
    applicable_pcts: [ExactRate; 4],
    l9_required_annual_cents: i64,
    regular_installment_pct: ExactRate,
) -> [SchAiInstallmentStepOut; 4] {
    let l24_reg = mul_rate_dollars_cents(l9_required_annual_cents, regular_installment_pct);
    let zero_step = SchAiInstallmentStepOut {
        l21_cents: 0,
        l22_cents: 0,
        l23_cents: 0,
        l24_cents: 0,
        l25_cents: 0,
        l26_cents: 0,
        l27_cents: 0,
    };
    let mut out: [SchAiInstallmentStepOut; 4] = [zero_step; 4];
    let mut cum_l27: i64 = 0;
    let mut prev_unabsorbed: i64 = 0;
    let mut idx: usize = 0;
    while idx < 4 {
        let step = compute_schai_installment_step(
            l19_cents[idx],
            applicable_pcts[idx],
            cum_l27,
            l24_reg,
            prev_unabsorbed,
        );
        cum_l27 += step.l27_cents;
        prev_unabsorbed = non_negative_cents(step.l26_cents - step.l27_cents);
        out[idx] = step;
        idx += 1;
    }
    out
}

// ============================================================================
// Section D: Filing Status & Dependent Eligibility
// (`congress.usc26.2026 §§ 2, 24(c)(1), 32(c)(3), 152, 7703;
//   irs.rp-25-32.2025 §§ 4.05, 4.06, 4.23; irs.p501.2025, Table 5`)
// ============================================================================

/// Outcome of validating filing status against December 31 marital status
/// (`congress.usc26.2026 § 7703; irs.p501.2025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaritalStatusValidation {
    Valid,
    MarriedStatusRequiresMarriedDec31,
    MarriedCannotFileSingle,
}

/// Validates filing-status consistency with December 31 marital status and `IRC § 7703(b)`
/// considered-unmarried exception (`congress.usc26.2026 § 7703; irs.p501.2025`).
pub const fn validate_marital_status_consistency(
    is_married_filing_status: bool,
    is_single_filing_status: bool,
    married_dec31: bool,
    considered_unmarried_7703b: bool,
) -> MaritalStatusValidation {
    if is_married_filing_status && !married_dec31 {
        MaritalStatusValidation::MarriedStatusRequiresMarriedDec31
    } else if is_single_filing_status && married_dec31 && !considered_unmarried_7703b {
        MaritalStatusValidation::MarriedCannotFileSingle
    } else {
        MaritalStatusValidation::Valid
    }
}

/// Resolves the effective spouse death year across primary and legacy fact keys
/// (`congress.usc26.2026 § 2(a)`).
pub const fn effective_qss_death_year(qss_year: i64, legacy_year: i64) -> i64 {
    max_i64(qss_year, legacy_year)
}

/// Returns `true` iff `spouse_died_year` falls in the 2-year Qualifying Surviving Spouse window
/// (`tax_year - 2` or `tax_year - 1`, i.e., `2024` or `2025` for TY2026)
/// (`congress.usc26.2026 § 2(a)(1)(A)`).
pub const fn is_qss_death_year_in_window(spouse_died_year: i64, tax_year: i64) -> bool {
    spouse_died_year == tax_year - 2 || spouse_died_year == tax_year - 1
}

/// Returns `true` iff QSS spouse death year is unset (`0`) or within the statutory 2-year window
/// (`congress.usc26.2026 § 2(a)(1)(A)`).
pub const fn is_qss_death_year_valid(spouse_died_year: i64, tax_year: i64) -> bool {
    spouse_died_year == 0 || is_qss_death_year_in_window(spouse_died_year, tax_year)
}

/// Evaluates the qualifying-child residency test (> 6 months, or born/died during tax year and
/// lived with taxpayer while alive) (`congress.usc26.2026 § 152(c)(1)(B); irs.p501.2025`).
pub const fn lived_with_taxpayer_over_half_year(
    lived_over_half_flag: bool,
    lived_all_year_flag: bool,
    months_lived: i64,
    born_in_tax_year: bool,
    died_in_tax_year: bool,
) -> bool {
    lived_over_half_flag
        || lived_all_year_flag
        || months_lived > 6
        || ((born_in_tax_year || died_in_tax_year) && months_lived > 0)
}

/// Returns `true` when a dependent fails the joint-return test (filed a joint return other than
/// solely to claim a refund of withheld/estimated tax) (`congress.usc26.2026 § 152(b)(2)`).
pub const fn fails_dependent_joint_return_test(
    files_joint_return: bool,
    only_for_refund: bool,
) -> bool {
    files_joint_return && !only_for_refund
}

/// Evaluates the qualifying-child age test (`< 19`, `< 24` full-time student, or permanently and
/// totally disabled) (`congress.usc26.2026 § 152(c)(3)`).
pub const fn qualifying_child_age_eligible(
    age: i32,
    is_permanently_disabled: bool,
    is_full_time_student: bool,
    child_age_limit: i32,
    student_age_limit: i32,
) -> bool {
    is_permanently_disabled
        || age < child_age_limit
        || (is_full_time_student && age < student_age_limit)
}

/// Inputs for the core `IRC § 152(c)` qualifying child eligibility check
/// (`congress.usc26.2026 § 152(c); irs.p501.2025, Table 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualifyingChildInput {
    pub relationship_ok: bool,
    pub files_joint_return: bool,
    pub joint_return_only_for_refund: bool,
    pub provided_over_half_own_support: bool,
    pub lived_over_half_year: bool,
    pub age: i32,
    pub is_permanently_disabled: bool,
    pub is_full_time_student: bool,
    pub child_age_limit: i32,
    pub student_age_limit: i32,
}

/// Evaluates whether a person meets the core `IRC § 152(c)` qualifying child tests (excluding
/// citizenship/TIN) (`congress.usc26.2026 § 152(c); irs.p501.2025, Table 5`).
pub const fn is_qualifying_child_eligible(inp: QualifyingChildInput) -> bool {
    inp.relationship_ok
        && !fails_dependent_joint_return_test(
            inp.files_joint_return,
            inp.joint_return_only_for_refund,
        )
        && !inp.provided_over_half_own_support
        && inp.lived_over_half_year
        && qualifying_child_age_eligible(
            inp.age,
            inp.is_permanently_disabled,
            inp.is_full_time_student,
            inp.child_age_limit,
            inp.student_age_limit,
        )
}

/// Inputs for the `IRC § 152(d)` qualifying relative eligibility check
/// (`congress.usc26.2026 § 152(d); irs.rp-25-32.2025 § 4.23`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualifyingRelativeInput {
    pub is_qualifying_child: bool,
    pub files_joint_return: bool,
    pub joint_return_only_for_refund: bool,
    pub citizenship_ok_with_can_mex: bool,
    pub gross_income_cents: i64,
    pub gross_income_limit_cents: i64,
    pub taxpayer_provided_over_half_support: bool,
}

/// Evaluates whether a person is a qualifying relative under `IRC § 152(d)`
/// (`congress.usc26.2026 § 152(d); irs.rp-25-32.2025 § 4.23`).
pub const fn is_qualifying_relative_eligible(inp: QualifyingRelativeInput) -> bool {
    !inp.is_qualifying_child
        && !fails_dependent_joint_return_test(
            inp.files_joint_return,
            inp.joint_return_only_for_refund,
        )
        && inp.citizenship_ok_with_can_mex
        && inp.gross_income_cents < inp.gross_income_limit_cents
        && inp.taxpayer_provided_over_half_support
}

/// Evaluates Child Tax Credit qualifying-child eligibility (`age < 17`, strict U.S.
/// citizen/resident, employment SSN) (`congress.usc26.2026 § 24(c)(1)`).
pub const fn is_ctc_qualifying_child(
    care_or_hoh_only: bool,
    is_qc_core: bool,
    age: i32,
    ctc_under_age: i32,
    us_citizen_or_resident_strict: bool,
    ssn_valid_for_employment: bool,
) -> bool {
    !care_or_hoh_only
        && is_qc_core
        && age < ctc_under_age
        && us_citizen_or_resident_strict
        && ssn_valid_for_employment
}

/// Evaluates Credit for Other Dependents eligibility (`congress.usc26.2026 § 24(h)(4)`).
pub const fn is_odc_dependent(
    care_or_hoh_only: bool,
    is_qc_core: bool,
    is_ctc_ok: bool,
    us_citizen_or_can_mex: bool,
    is_qr: bool,
    has_valid_tin: bool,
) -> bool {
    if care_or_hoh_only {
        return false;
    }
    if is_qc_core {
        !is_ctc_ok && us_citizen_or_can_mex && has_valid_tin
    } else {
        is_qr && has_valid_tin
    }
}

/// Evaluates whether a person counts as a claimed dependent on Form 1040
/// (`congress.usc26.2026 § 152`).
pub const fn is_claimed_dependent(
    care_or_hoh_only: bool,
    is_qc_core: bool,
    us_citizen_or_can_mex: bool,
    is_qr: bool,
) -> bool {
    !care_or_hoh_only && ((is_qc_core && us_citizen_or_can_mex) || is_qr)
}

/// Evaluates EITC qualifying-child eligibility (`congress.usc26.2026 § 32(c)(3)`).
pub const fn is_eic_qualifying_child(
    is_qc_core: bool,
    ssn_valid_for_eic: bool,
    ssn_valid_for_employment: bool,
    home_in_us_ok: bool,
) -> bool {
    is_qc_core && (ssn_valid_for_eic || ssn_valid_for_employment) && home_in_us_ok
}

/// Returns `true` iff a taxpayer has a recorded date of death in `tax_year`
/// (`irs.f1040.2025, p. 1`).
pub const fn is_decedent_in_tax_year(has_death_date: bool, death_year: i32, tax_year: i32) -> bool {
    has_death_date && death_year == tax_year
}

// ============================================================================
// Section E: Numeric Boundary & Threshold Guards
// (`congress.usc26.2026 §§ 31(b), 170(p), 3121(a); irs.f1040s3.2025`)
// ============================================================================

/// Scalar representation of a graph value for unsupported-scope boundary guards
/// (`research/specs/2026/us/phase2-forms.md, Section 6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryScalar {
    Flag(bool),
    MoneyCents(i64),
    Integer(i64),
    NonEmptyText(bool),
    Ignored,
}

/// Returns `true` iff `cents != 0`.
pub const fn is_nonzero_cents(cents: i64) -> bool {
    cents != 0
}

/// Returns `true` iff `n != 0`.
pub const fn is_nonzero_int(n: i64) -> bool {
    n != 0
}

/// Returns `true` iff `cents > 0`.
pub const fn is_positive_cents(cents: i64) -> bool {
    cents > 0
}

/// Returns `true` iff `cents < 0`.
pub const fn is_negative_cents(cents: i64) -> bool {
    cents < 0
}

/// Returns `true` when a boundary guard input holds a non-default / active value
/// (`research/specs/2026/us/phase2-forms.md, Section 6`).
pub const fn is_boundary_scalar_triggered(val: BoundaryScalar) -> bool {
    match val {
        BoundaryScalar::Flag(b) => b,
        BoundaryScalar::MoneyCents(c) => is_nonzero_cents(c),
        BoundaryScalar::Integer(n) => is_nonzero_int(n),
        BoundaryScalar::NonEmptyText(non_empty) => non_empty,
        BoundaryScalar::Ignored => false,
    }
}

/// Returns `true` iff `amount_cents > threshold_cents`.
pub const fn exceeds_threshold_cents(amount_cents: i64, threshold_cents: i64) -> bool {
    amount_cents > threshold_cents
}

/// Clamps `amount_cents` into `[0, max(0, cap_cents)]`.
pub const fn clamp_cents_to_cap(amount_cents: i64, cap_cents: i64) -> i64 {
    min_i64(
        non_negative_cents(amount_cents),
        non_negative_cents(cap_cents),
    )
}

/// Returns the non-negative excess `max(0, amount_cents - cap_cents)`.
pub const fn compute_excess_above_cap_cents(amount_cents: i64, cap_cents: i64) -> i64 {
    non_negative_cents(amount_cents - cap_cents)
}

/// Computes excess Social Security tax withheld credit (Schedule 3 Line 11) when multiple
/// employers withheld above the annual maximum (`congress.usc26.2026 §§ 31(b), 3121(a);
/// irs.f1040s3.2025, Line 11`).
pub const fn compute_excess_ss_tax_cents(
    ss_tax_withheld_cents: i64,
    max_ss_tax_cents: i64,
    multiple_employers: bool,
) -> i64 {
    if multiple_employers {
        compute_excess_above_cap_cents(ss_tax_withheld_cents, max_ss_tax_cents)
    } else {
        0
    }
}

// ============================================================================
// Section F: Document Aggregation & Document Field Validation
// (`irs.fw2.2025; irs.f1040.2025, p. 1; irs.f1099div.2025; irs.i1040sca.2025, p. 3;
//   congress.usc26.2026 § 1202`)
// ============================================================================

/// Sums W-2 Box 3 Social Security wages and Box 7 Social Security tips (`irs.fw2.2025`).
pub fn aggregate_w2_ss_wages_cents(box3_cents: &[i64], box7_cents: &[i64]) -> i64 {
    sum_document_cents(box3_cents) + sum_document_cents(box7_cents)
}

/// Sums federal income tax withheld across Forms 1099 and SSA-1099
/// (`irs.f1040.2025, p. 2, Line 25b`).
pub fn aggregate_other_withholding_cents(sources_cents: &[i64]) -> i64 {
    sum_document_cents(sources_cents)
}

/// Sums taxable interest across Forms 1099-INT and 1099-OID (`irs.f1040.2025, p. 1, Line 2b`).
pub fn aggregate_taxable_interest_cents(sources_cents: &[i64]) -> i64 {
    sum_document_cents(sources_cents)
}

/// Sums tax-exempt interest across Forms 1099-INT, 1099-OID, and 1099-DIV
/// (`irs.f1040.2025, p. 1, Line 2a`).
pub fn aggregate_tax_exempt_interest_cents(sources_cents: &[i64]) -> i64 {
    sum_document_cents(sources_cents)
}

/// Sums qualified tips across W-2 / 1099 tip sources (`irs.f1040es.2026, p. 3`).
pub fn aggregate_qualified_tips_cents(sources_cents: &[i64]) -> i64 {
    sum_document_cents(sources_cents)
}

/// Sums qualified overtime compensation across W-2 / 1099 overtime sources
/// (`irs.f1040es.2026, p. 3`).
pub fn aggregate_qualified_overtime_cents(sources_cents: &[i64]) -> i64 {
    sum_document_cents(sources_cents)
}

/// Sums gross Social Security benefits from SSA-1099 Box 5 entries plus direct input
/// (`irs.f1040.2025, p. 1, Line 6a`).
pub fn aggregate_ssa_benefits_cents(ssa_box5_cents: &[i64], direct_benefits_cents: i64) -> i64 {
    sum_document_cents(ssa_box5_cents) + direct_benefits_cents
}

/// Validation result for a W-2 Box 14 monetary amount (`irs.fw2.2025, p. 9`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Box14AmountValidation {
    Valid,
    NegativeAmount,
    NotMoney,
}

/// Returns `true` iff `amount_cents >= 0`.
pub const fn validate_non_negative_cents(amount_cents: i64) -> bool {
    amount_cents >= 0
}

/// Normalizes a document field amount to be non-negative (`max(0, amount_cents)`).
pub const fn normalize_non_negative_field_cents(amount_cents: i64) -> i64 {
    non_negative_cents(amount_cents)
}

/// Returns `true` when an unsupported W-2 Box 12 code has a positive dollar amount
/// (`irs.fw2.2025, Box 12 codes`).
pub const fn is_w2_box12_unsupported_triggered(amount_cents: i64) -> bool {
    is_positive_cents(amount_cents)
}

/// Returns `true` when a raw W-2 Box 14 money entry is nonzero (`irs.fw2.2025, p. 9`).
pub const fn is_w2_box14_raw_nonzero(amount_cents: i64) -> bool {
    is_nonzero_cents(amount_cents)
}

/// Validates a structured W-2 Box 14 amount slot (`irs.fw2.2025, p. 9`).
pub const fn validate_w2_box14_amount(
    is_absent: bool,
    is_money: bool,
    amount_cents: i64,
) -> Box14AmountValidation {
    if is_money {
        if is_negative_cents(amount_cents) {
            Box14AmountValidation::NegativeAmount
        } else {
            Box14AmountValidation::Valid
        }
    } else if !is_absent {
        Box14AmountValidation::NotMoney
    } else {
        Box14AmountValidation::Valid
    }
}

/// Returns `true` when an unclassified W-2 Box 14 entry requires manual review
/// (`irs.fw2.2025, p. 9; irs.i1040sca.2025, p. 3`).
pub const fn is_w2_box14_unclassified_triggered(
    is_unclassified: bool,
    is_absent: bool,
    is_money: bool,
    amount_cents: i64,
) -> bool {
    is_unclassified && (is_absent || (is_money && is_positive_cents(amount_cents)))
}

/// Returns `true` if a W-2 establishes active retirement-plan participation via Box 13 checkbox
/// or positive Box 12 elective deferrals (`irs.fw2.2025, Box 12/13; congress.usc26.2026 § 219(g)`).
pub const fn is_w2_active_retirement_participant(
    has_box13_retirement: bool,
    elective_deferral_cents: i64,
) -> bool {
    has_box13_retirement || is_positive_cents(elective_deferral_cents)
}

/// Returns `true` when Form 1099-DIV Box 2c (Section 1202 gain) carries a positive amount
/// (`irs.f1099div.2025, Box 2c; congress.usc26.2026 § 1202`).
pub const fn is_section_1202_box2c_present(box2c_cents: i64) -> bool {
    is_positive_cents(box2c_cents)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn f2210_dates_safe_harbor_and_de_minimis() {
        let apr15_26 = days_from_civil(2026, 4, 15);
        let jun15_26 = days_from_civil(2026, 6, 15);
        let sep15_26 = days_from_civil(2026, 9, 15);
        let jan15_27 = days_from_civil(2027, 1, 15);
        let apr15_27 = days_from_civil(2027, 4, 15);
        let due = [apr15_26, jun15_26, sep15_26, jan15_27];

        assert_eq!(days_between_civil(apr15_26, apr15_27), 365);
        // Leap day check: 2024-02-28 -> 2024-03-01 is 2 days.
        assert_eq!(
            days_between_civil(days_from_civil(2024, 2, 28), days_from_civil(2024, 3, 1)),
            2
        );
        assert_eq!(f2210_installment_column_for_day(apr15_26, due), Some(0));
        assert_eq!(f2210_installment_column_for_day(jun15_26, due), Some(1));
        assert_eq!(f2210_installment_column_for_day(sep15_26, due), Some(2));
        assert_eq!(f2210_installment_column_for_day(jan15_27, due), Some(3));
        assert_eq!(f2210_installment_column_for_day(apr15_27, due), None);
        assert!(f2210_payment_date_in_range(
            apr15_26,
            days_from_civil(2026, 1, 1),
            apr15_27
        ));
        assert!(!f2210_payment_date_in_range(
            days_from_civil(2025, 12, 31),
            days_from_civil(2026, 1, 1),
            apr15_27
        ));

        // Schedule H exception
        assert_eq!(
            compute_f2210_schh_included(F2210SchHInput {
                schh_cents: d(2_000),
                l1_cents: d(800),
                other_l2_cents: 0,
                l3_cents: 0,
                withholding_l25d_cents: 0,
                min_balance_due_cents: d(1_000),
                exception1: false,
            }),
            0
        );
        assert_eq!(
            compute_f2210_schh_included(F2210SchHInput {
                schh_cents: d(2_000),
                l1_cents: d(800),
                other_l2_cents: 0,
                l3_cents: 0,
                withholding_l25d_cents: d(1),
                min_balance_due_cents: d(1_000),
                exception1: false,
            }),
            d(2_000)
        );

        // 90% current vs 100% / 110% prior
        assert_eq!(
            compute_f2210_l5_current_year_pct(d(10_000), normalize_rate(9, 10)),
            d(9_000)
        );
        let l8_100 = compute_f2210_l8_prior_year_safe_harbor(F2210PriorYearInput {
            prior_tax_present: true,
            return_filed_12_months: true,
            prior_tax_cents: d(8_000),
            prior_agi_cents: d(150_000),
            high_agi_threshold_cents: d(150_000),
            prior_year_pct: ExactRate::ONE,
            prior_year_pct_high_agi: normalize_rate(11, 10),
        });
        assert_eq!(l8_100, d(8_000));
        let l8_110 = compute_f2210_l8_prior_year_safe_harbor(F2210PriorYearInput {
            prior_tax_present: true,
            return_filed_12_months: true,
            prior_tax_cents: d(8_000),
            prior_agi_cents: d(150_001),
            high_agi_threshold_cents: d(150_000),
            prior_year_pct: ExactRate::ONE,
            prior_year_pct_high_agi: normalize_rate(11, 10),
        });
        assert_eq!(l8_110, d(8_800));
        assert_eq!(
            compute_f2210_l9_required_annual_payment(d(9_000), l8_110, true, true),
            d(8_800)
        );
        assert_eq!(
            compute_f2210_l9_required_annual_payment(d(9_000), l8_110, false, true),
            d(9_000)
        );

        // $1,000 de minimis exception
        assert!(compute_f2210_part1_no_penalty(
            d(999),
            0,
            d(999),
            d(899),
            d(1_000),
            false
        ));
        assert!(compute_f2210_part1_no_penalty(
            d(5_000),
            d(4_001),
            d(999),
            d(4_500),
            d(1_000),
            false
        ));
        assert!(!compute_f2210_part1_no_penalty(
            d(5_000),
            d(4_000),
            d(1_000),
            d(4_500),
            d(1_000),
            false
        ));
        assert!(compute_f2210_early_return_paid_in_full(
            F2210EarlyReturnInput {
                has_filed_date: true,
                filed_day: days_from_civil(2027, 2, 1),
                early_return_cutoff_day: days_from_civil(2027, 2, 1),
                l4_cents: d(5_000),
                l6_cents: d(2_000),
                es_total_cents: d(2_000),
                prior_ovp_cents: d(500),
                bal_paid_cents: d(500),
            }
        ));
    }

    #[test]
    fn f2210_section_a_and_section_b_proration() {
        let apr15_26 = days_from_civil(2026, 4, 15);
        let jun15_26 = days_from_civil(2026, 6, 15);
        let jun30_26 = days_from_civil(2026, 6, 30);
        let sep15_26 = days_from_civil(2026, 9, 15);
        let sep30_26 = days_from_civil(2026, 9, 30);
        let dec31_26 = days_from_civil(2026, 12, 31);
        let jan15_27 = days_from_civil(2027, 1, 15);
        let apr15_27 = days_from_civil(2027, 4, 15);
        let due = [apr15_26, jun15_26, sep15_26, jan15_27];

        let l11 = compute_f2210_l11_columns(
            F2210L11Input {
                l6_cents: d(4_000),
                installment_fraction: normalize_rate(1, 4),
                due_days: due,
                prior_ovp_cents: d(500),
                prior_ovp_day: apr15_26,
                early_return_bal_paid_cents: 0,
            },
            &[F2210PaymentEvent {
                day: jun15_26,
                amount_cents: d(1_000),
            }],
        );
        assert_eq!(l11, [d(1_500), d(2_000), d(1_000), d(1_000)]);

        let sa = compute_f2210_section_a([d(2_500); 4], l11, false);
        assert_eq!(sa.l16, [0, 0, d(500), d(2_000)]);
        assert_eq!(sa.l17, [d(1_000), d(1_500), d(2_500), d(2_500)]);
        assert_eq!(sa.l18, [0, 0, 0, 0]);

        let rate_periods = [
            F2210RatePeriodKernel {
                start_day: apr15_26,
                end_day: jun30_26,
                rate_pct: normalize_rate(6, 100),
                full_days: [76, 15, 0, 0],
            },
            F2210RatePeriodKernel {
                start_day: jun30_26,
                end_day: sep30_26,
                rate_pct: normalize_rate(7, 100),
                full_days: [92, 92, 15, 0],
            },
            F2210RatePeriodKernel {
                start_day: sep30_26,
                end_day: dec31_26,
                rate_pct: normalize_rate(7, 100),
                full_days: [92, 92, 92, 0],
            },
            F2210RatePeriodKernel {
                start_day: dec31_26,
                end_day: apr15_27,
                rate_pct: normalize_rate(8, 100),
                full_days: [105, 105, 105, 90],
            },
        ];
        // $10,000 unpaid in col 0 for full 365 days across 6%/7%/7%/8%
        let sb =
            compute_f2210_section_b([d(10_000), 0, 0, 0], due, apr15_27, 365, &[], &rate_periods);
        assert_eq!(sb.days[0][0], 76);
        assert_eq!(sb.days[1][0], 92);
        assert_eq!(sb.days[2][0], 92);
        assert_eq!(sb.days[3][0], 105);
        // 10000 * 76 * 0.06 / 365 = 124.93
        assert_eq!(sb.cents[0][0], 12_493);
        let total = sb.cents[0][0] + sb.cents[1][0] + sb.cents[2][0] + sb.cents[3][0];
        assert_eq!(compute_f2210_l19_penalty(total), round_dollars_cents(total));
    }

    #[test]
    fn schai_factors_part2_and_installment_caps() {
        assert_eq!(
            schai_annualize_cents(d(10_000), SCHAI_ANNUALIZATION_FACTORS[0]),
            d(40_000)
        );
        assert_eq!(
            schai_annualize_cents(d(10_000), SCHAI_ANNUALIZATION_FACTORS[1]),
            d(24_000)
        );
        assert_eq!(
            schai_annualize_cents(d(10_000), SCHAI_ANNUALIZATION_FACTORS[2]),
            d(15_000)
        );
        assert_eq!(
            schai_annualize_cents(d(10_000), SCHAI_ANNUALIZATION_FACTORS[3]),
            d(10_000)
        );
        assert_eq!(
            schai_deannualize_cents(d(24_000), SCHAI_ANNUALIZATION_FACTORS[1]),
            d(10_000)
        );
        assert_eq!(
            schai_period_se_deduction_cents(d(4_000), SCHAI_ANNUALIZATION_FACTORS[0]),
            d(500)
        );

        assert_eq!(
            compute_schai_step_phaseout(d(151_500), d(150_000), d(1_000), d(100), false),
            d(100)
        );
        assert_eq!(
            compute_schai_step_phaseout(d(151_500), d(150_000), d(1_000), d(100), true),
            d(200)
        );

        let p2 = compute_schai_part2_period(SchAiPart2Input {
            se_net_profit_cents: d(10_000),
            ss_wages_cents: d(5_000),
            net_earnings_factor: normalize_rate(9235, 10_000),
            min_net_earnings_cents: d(400),
            ss_limit_cents: d(46_125),
            se_ss_rate: normalize_rate(496, 1_000),
            se_medicare_rate: normalize_rate(116, 1_000),
        });
        assert_eq!(p2.l28_cents, d(9_235));
        assert_eq!(p2.l31_cents, d(41_125));
        assert_eq!(p2.l36_cents, p2.l33_cents + p2.l35_cents);

        let caps = compute_schai_all_installment_caps(
            [d(4_000), d(10_000), d(16_000), d(20_000)],
            [
                normalize_rate(225, 1_000),
                normalize_rate(450, 1_000),
                normalize_rate(675, 1_000),
                normalize_rate(900, 1_000),
            ],
            d(16_000),
            normalize_rate(1, 4),
        );
        assert_eq!(caps[0].l21_cents, d(900));
        assert_eq!(caps[0].l27_cents, d(900));
        assert_eq!(caps[1].l25_cents, d(3_100));
        assert_eq!(caps[1].l26_cents, d(7_100));
        assert_eq!(caps[1].l27_cents, d(3_600));
        assert_eq!(caps[2].l27_cents, d(6_300));
        assert_eq!(caps[3].l26_cents, d(5_200));
        assert_eq!(caps[3].l27_cents, d(5_200));

        assert_eq!(
            compute_schai_niit(d(20_000), d(210_000), d(200_000), normalize_rate(38, 1_000)),
            d(380)
        );
        assert_eq!(
            compute_schai_addl_medicare(
                d(180_000),
                d(50_000),
                d(200_000),
                normalize_rate(9, 1_000)
            ),
            d(270)
        );
    }

    #[test]
    fn filing_status_boundaries_and_documents() {
        assert_eq!(
            validate_marital_status_consistency(true, false, false, false),
            MaritalStatusValidation::MarriedStatusRequiresMarriedDec31
        );
        assert_eq!(
            validate_marital_status_consistency(false, true, true, false),
            MaritalStatusValidation::MarriedCannotFileSingle
        );
        assert_eq!(
            validate_marital_status_consistency(false, true, true, true),
            MaritalStatusValidation::Valid
        );
        assert!(is_qss_death_year_valid(0, 2026));
        assert!(is_qss_death_year_valid(2024, 2026));
        assert!(is_qss_death_year_valid(2025, 2026));
        assert!(!is_qss_death_year_valid(2023, 2026));
        assert!(!is_qss_death_year_valid(2026, 2026));
        assert_eq!(effective_qss_death_year(0, 2025), 2025);

        assert!(lived_with_taxpayer_over_half_year(
            false, false, 7, false, false
        ));
        assert!(lived_with_taxpayer_over_half_year(
            false, false, 1, true, false
        ));
        assert!(!lived_with_taxpayer_over_half_year(
            false, false, 6, false, false
        ));
        assert!(is_qualifying_child_eligible(QualifyingChildInput {
            relationship_ok: true,
            files_joint_return: false,
            joint_return_only_for_refund: false,
            provided_over_half_own_support: false,
            lived_over_half_year: true,
            age: 22,
            is_permanently_disabled: false,
            is_full_time_student: true,
            child_age_limit: 19,
            student_age_limit: 24,
        }));
        assert!(is_ctc_qualifying_child(false, true, 16, 17, true, true));
        assert!(!is_ctc_qualifying_child(false, true, 17, 17, true, true));
        assert!(is_odc_dependent(false, true, false, true, false, true));
        assert!(is_qualifying_relative_eligible(QualifyingRelativeInput {
            is_qualifying_child: false,
            files_joint_return: false,
            joint_return_only_for_refund: false,
            citizenship_ok_with_can_mex: true,
            gross_income_cents: d(5_299),
            gross_income_limit_cents: d(5_300),
            taxpayer_provided_over_half_support: true,
        }));
        assert_eq!(count_true_flags(&[true, false, true, true]), 3);
        assert!(is_decedent_in_tax_year(true, 2026, 2026));

        assert!(is_boundary_scalar_triggered(BoundaryScalar::Flag(true)));
        assert!(!is_boundary_scalar_triggered(BoundaryScalar::Flag(false)));
        assert!(is_boundary_scalar_triggered(BoundaryScalar::MoneyCents(-1)));
        assert!(!is_boundary_scalar_triggered(BoundaryScalar::MoneyCents(0)));
        assert!(is_boundary_scalar_triggered(BoundaryScalar::NonEmptyText(
            true
        )));
        assert!(!is_boundary_scalar_triggered(BoundaryScalar::Ignored));
        assert!(any_boundary_triggered(&[false, true]));
        assert_eq!(
            compute_excess_ss_tax_cents(d(12_000), d(11_439), true),
            d(561)
        );
        assert_eq!(compute_excess_ss_tax_cents(d(12_000), d(11_439), false), 0);
        assert_eq!(clamp_cents_to_cap(d(500), d(300)), d(300));

        assert_eq!(
            aggregate_w2_ss_wages_cents(&[d(50_000), d(10_000)], &[d(2_000)]),
            d(62_000)
        );
        assert_eq!(
            sum_document_cents_filtered(&[d(100), d(200), d(300)], &[true, false, true]),
            d(400)
        );
        assert_eq!(
            sum_non_negative_selected_cents(&[d(-50), d(150), d(250)], &[true, true, false]),
            d(150)
        );
        assert_eq!(
            aggregate_ssa_benefits_cents(&[d(12_000)], d(3_000)),
            d(15_000)
        );
        assert_eq!(
            validate_w2_box14_amount(false, true, d(-1)),
            Box14AmountValidation::NegativeAmount
        );
        assert_eq!(
            validate_w2_box14_amount(false, false, 0),
            Box14AmountValidation::NotMoney
        );
        assert_eq!(
            validate_w2_box14_amount(false, true, d(50)),
            Box14AmountValidation::Valid
        );
        assert!(is_w2_box14_unclassified_triggered(true, false, true, d(10)));
        assert!(is_w2_box12_unsupported_triggered(d(1)));
        assert!(is_w2_box14_raw_nonzero(d(-1)));
        assert!(is_w2_active_retirement_participant(false, d(100)));
        assert!(is_section_1202_box2c_present(d(500)));
    }
}
