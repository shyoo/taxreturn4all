//! Pure Wave 2C-A kernels: Form 1040, Standard Deduction, Schedules SE/1/1-A/2/3/B,
//! Forms 8960/7206/1040-X.
//!
//! Designed as a **Charon / Aeneas -> Lean 4** extraction target under `#![no_std]`:
//! zero `std`, zero `alloc`, zero `serde`, zero `Hash`, only primitive integer math,
//! explicit `while` loops, slice indexing, and `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`.

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

use crate::{max_i64, min_i64};

/// Sums a slice of integer-cent amounts using an explicit index loop.
pub fn sum_cents(items: &[i64]) -> i64 {
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < items.len() {
        total += items[i];
        i += 1;
    }
    total
}

// ============================================================================
// Form 1040 — U.S. Individual Income Tax Return
// (`irs.f1040.2025, pp. 1-2; irs.f1040es.2026, pp. 10-12; irs.p505.2026, pp. 31-39`)
// ============================================================================

/// Result of applying nonrefundable credits against tax before credits (Form 1040 lines 18, 21, 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F1040CreditCap {
    pub credits_applied_cents: i64,
    pub tax_after_credits_cents: i64,
}

/// Form 1040 settlement lines (`l34`, `l36`, `l35a`, `l37`) enforcing conservation and mutual
/// exclusion (`irs.f1040.2025, p. 2; irs.f1040es.2026, p. 12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct F1040Settlement {
    pub overpaid_cents: i64,
    pub applied_to_estimated_tax_cents: i64,
    pub refund_cents: i64,
    pub amount_owed_cents: i64,
}

/// Computes Form 1040 line 11a Adjusted Gross Income (unfloored): total income minus adjustments
/// (`irs.f1040.2025, p. 1; irs.f1040es.2026, p. 10`).
pub const fn compute_f1040_agi(total_income_cents: i64, adjustments_cents: i64) -> i64 {
    total_income_cents - adjustments_cents
}

/// Computes the TY2026 non-itemizer cash charitable deduction (`congress.pl119-21.2025 §§ 70424,
/// 70425(a)(3), pp. 165-166; congress.usc26.2026 §§ 63(b)(4), 170(p), 170(b)(1)(G)(i)`):
/// `min(cash, filing_status_cap, round_dollars(max(0, AGI) * agi_limit_rate))`.
pub fn compute_f1040_non_itemizer_charity(
    cash_gifts_cents: i64,
    filing_status_cap_cents: i64,
    agi_cents: i64,
    agi_limit_rate: ExactRate,
) -> i64 {
    let cash = non_negative_cents(cash_gifts_cents);
    if cash == 0 {
        return 0;
    }
    let agi_cap = round_dollars_cents(mul_rate_cents(
        non_negative_cents(agi_cents),
        agi_limit_rate,
    ));
    min_i64(
        min_i64(cash, non_negative_cents(filing_status_cap_cents)),
        agi_cap,
    )
}

/// Computes Form 1040 line 15 Taxable Income: `max(0, AGI - total_deductions)`
/// (`irs.f1040.2025, p. 1; irs.f1040es.2026, p. 10`).
pub const fn compute_f1040_taxable_income(agi_cents: i64, total_deductions_cents: i64) -> i64 {
    non_negative_cents(agi_cents - total_deductions_cents)
}

/// Caps nonrefundable credits at tax before credits (`min(credits, tax)`) and computes remaining
/// tax after credits (`max(0, tax - credits)`) (`irs.f1040.2025, p. 2`).
pub const fn compute_f1040_nonrefundable_credit_cap(
    tax_before_credits_cents: i64,
    nonrefundable_credits_cents: i64,
) -> F1040CreditCap {
    let credits_applied_cents = min_i64(
        non_negative_cents(nonrefundable_credits_cents),
        non_negative_cents(tax_before_credits_cents),
    );
    let tax_after_credits_cents =
        non_negative_cents(tax_before_credits_cents - nonrefundable_credits_cents);
    F1040CreditCap {
        credits_applied_cents,
        tax_after_credits_cents,
    }
}

/// Computes Form 1040 line 32 total other payments and refundable credits less Schedule 3-A
/// disallowed federal public benefit (`irs.f1040es.2026, p. 12`).
pub fn compute_f1040_other_payments(
    refundable_credits_cents: &[i64],
    sch3a_disallowed_cents: i64,
) -> i64 {
    non_negative_cents(sum_cents(refundable_credits_cents) - sch3a_disallowed_cents)
}

/// Computes Form 1040 line 33 total payments: withholding + estimated payments + other payments
/// (`irs.f1040.2025, p. 2`).
pub const fn compute_f1040_total_payments(
    withholding_cents: i64,
    estimated_payments_cents: i64,
    other_payments_cents: i64,
) -> i64 {
    withholding_cents + estimated_payments_cents + other_payments_cents
}

/// Computes Form 1040 line 36 overpayment applied to next year's estimated tax:
/// `min(max(0, requested), max(0, overpaid - penalty))` (`irs.f1040.2025, p. 2`).
pub const fn compute_f1040_applied_to_est(
    overpaid_cents: i64,
    penalty_cents: i64,
    requested_apply_est_cents: i64,
) -> i64 {
    let avail = non_negative_cents(overpaid_cents - penalty_cents);
    min_i64(non_negative_cents(requested_apply_est_cents), avail)
}

/// Computes Form 1040 line 35a amount refunded: `max(0, overpaid - penalty - applied_to_est)`
/// (`irs.f1040.2025, p. 2`).
pub const fn compute_f1040_refund(
    overpaid_cents: i64,
    penalty_cents: i64,
    applied_to_est_cents: i64,
) -> i64 {
    non_negative_cents(overpaid_cents - penalty_cents - applied_to_est_cents)
}

/// Computes Form 1040 lines 34, 36, 35a, and 37 enforcing refund/owed conservation and mutual
/// exclusion (`irs.f1040.2025, p. 2; irs.f1040es.2026, p. 12`).
pub const fn compute_f1040_settlement(
    total_tax_cents: i64,
    penalty_cents: i64,
    total_payments_cents: i64,
    requested_apply_est_cents: i64,
) -> F1040Settlement {
    let overpaid_cents = non_negative_cents(total_payments_cents - total_tax_cents);
    let applied_to_estimated_tax_cents =
        compute_f1040_applied_to_est(overpaid_cents, penalty_cents, requested_apply_est_cents);
    let refund_cents = compute_f1040_refund(
        overpaid_cents,
        penalty_cents,
        applied_to_estimated_tax_cents,
    );
    let amount_owed_cents =
        non_negative_cents(total_tax_cents + penalty_cents - total_payments_cents);
    F1040Settlement {
        overpaid_cents,
        applied_to_estimated_tax_cents,
        refund_cents,
        amount_owed_cents,
    }
}

// ============================================================================
// Standard Deduction
// (`irs.rp-25-32.2025 § 4.14, p. 18; irs.p505.2026, Worksheet 2-4, p. 35;
//   congress.pl119-21.2025 § 70102; congress.usc26.2026 § 63(c), (f)`)
// ============================================================================

/// Statutory parameters for the standard deduction in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandardDeductionParams {
    pub basic_cents: i64,
    pub additional_per_condition_cents: i64,
    pub dependent_min_cents: i64,
    pub dependent_earned_add_cents: i64,
}

/// Counts checked age 65+ and blindness boxes on Form 1040 line 12d (`irs.p505.2026, Worksheet 2-4`).
pub const fn count_additional_std_ded_conditions(
    taxpayer_65_plus: bool,
    taxpayer_blind: bool,
    include_spouse: bool,
    spouse_65_plus: bool,
    spouse_blind: bool,
) -> i64 {
    let mut count: i64 = 0;
    if taxpayer_65_plus {
        count += 1;
    }
    if taxpayer_blind {
        count += 1;
    }
    if include_spouse {
        if spouse_65_plus {
            count += 1;
        }
        if spouse_blind {
            count += 1;
        }
    }
    count
}

/// Computes total additional standard deduction for age 65+ and blindness
/// (`irs.rp-25-32.2025 § 4.14; congress.usc26.2026 § 63(f)`).
pub const fn compute_additional_standard_deduction(
    per_condition_cents: i64,
    condition_count: i64,
) -> i64 {
    per_condition_cents * max_i64(0, condition_count)
}

/// Computes total standard deduction including age/blind additions, dependent limitation
/// (`congress.usc26.2026 § 63(c)(5)`), and § 63(c)(6) ineligibility zeroing
/// (`irs.rp-25-32.2025 § 4.14; irs.p505.2026, Worksheet 2-4`).
pub const fn compute_standard_deduction(
    ineligible: bool,
    is_dependent: bool,
    additional_cents: i64,
    earned_income_cents: i64,
    p: StandardDeductionParams,
) -> i64 {
    if ineligible {
        return 0;
    }
    if is_dependent {
        let earned = non_negative_cents(earned_income_cents);
        let floor_or_earned = max_i64(p.dependent_min_cents, earned + p.dependent_earned_add_cents);
        min_i64(floor_or_earned, p.basic_cents) + additional_cents
    } else {
        p.basic_cents + additional_cents
    }
}

// ============================================================================
// Schedule SE — Self-Employment Tax
// (`irs.f1040es.2026, pp. 2, 9; irs.p505.2026, pp. 2, 23-24; irs.f1040sse.2025;
//   congress.usc26.2026 §§ 1401, 1402, 164(f)`)
// ============================================================================

/// Statutory parameters for Schedule SE tax computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeTaxParams {
    pub net_earnings_factor: ExactRate,
    pub min_net_earnings_cents: i64,
    pub ss_wage_base_cents: i64,
    pub ss_rate: ExactRate,
    pub medicare_rate: ExactRate,
    pub deductible_fraction: ExactRate,
}

/// Per-person Schedule SE lines (`l4a`, `l10`, `l11`, `l12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SePersonTax {
    pub net_earnings_l4a_cents: i64,
    pub ss_tax_l10_cents: i64,
    pub medicare_tax_l11_cents: i64,
    pub total_se_tax_l12_cents: i64,
}

/// Computes Schedule SE line 4a net earnings from self-employment (92.35% factor, $0 if below
/// $400 threshold) (`irs.f1040sse.2025; congress.usc26.2026 § 1402(a)(12), (b)(2)`).
pub fn compute_schse_net_earnings(gross_se_cents: i64, p: SeTaxParams) -> i64 {
    let np = non_negative_cents(gross_se_cents);
    let ne = round_dollars_cents(mul_rate_cents(np, p.net_earnings_factor));
    if ne < p.min_net_earnings_cents { 0 } else { ne }
}

/// Computes Schedule SE line 10 Social Security tax (12.4% up to remaining SS wage base after
/// W-2 SS wages) (`irs.f1040es.2026, p. 2; congress.usc26.2026 § 1401(a)`).
pub fn compute_schse_ss_tax(
    net_earnings_cents: i64,
    w2_ss_wages_cents: i64,
    p: SeTaxParams,
) -> i64 {
    if net_earnings_cents <= 0 {
        return 0;
    }
    let room = non_negative_cents(p.ss_wage_base_cents - w2_ss_wages_cents);
    let taxable = min_i64(net_earnings_cents, room);
    round_dollars_cents(mul_rate_cents(taxable, p.ss_rate))
}

/// Computes Schedule SE line 11 Medicare tax (2.9% on all net earnings from self-employment)
/// (`irs.f1040es.2026, p. 2; congress.usc26.2026 § 1401(b)(1)`).
pub fn compute_schse_medicare_tax(net_earnings_cents: i64, p: SeTaxParams) -> i64 {
    round_dollars_cents(mul_rate_cents(net_earnings_cents, p.medicare_rate))
}

/// Computes all per-person Schedule SE lines (`l4a`, `l10`, `l11`, `l12`)
/// (`irs.f1040sse.2025; irs.p505.2026, pp. 23-24`).
pub fn compute_schse_person(
    gross_se_cents: i64,
    w2_ss_wages_cents: i64,
    p: SeTaxParams,
) -> SePersonTax {
    let net_earnings_l4a_cents = compute_schse_net_earnings(gross_se_cents, p);
    let ss_tax_l10_cents = compute_schse_ss_tax(net_earnings_l4a_cents, w2_ss_wages_cents, p);
    let medicare_tax_l11_cents = compute_schse_medicare_tax(net_earnings_l4a_cents, p);
    SePersonTax {
        net_earnings_l4a_cents,
        ss_tax_l10_cents,
        medicare_tax_l11_cents,
        total_se_tax_l12_cents: ss_tax_l10_cents + medicare_tax_l11_cents,
    }
}

/// Computes Schedule SE line 13 deductible half of self-employment tax rounded to whole dollars
/// (`irs.f1040sse.2025; congress.usc26.2026 § 164(f)`).
pub fn compute_schse_deductible_half(
    total_se_tax_cents: i64,
    deductible_fraction: ExactRate,
) -> i64 {
    round_dollars_cents(mul_rate_cents(total_se_tax_cents, deductible_fraction))
}

// ============================================================================
// Form 8960 — Net Investment Income Tax
// (`irs.p505.2026, p. 34; irs.f8960.2025; irs.i8960.2025; congress.usc26.2026 § 1411`)
// ============================================================================

/// Computes Form 8960 line 12 Net Investment Income less properly allocable expenses, floored at $0
/// (`irs.f8960.2025; congress.usc26.2026 § 1411(c)`).
pub fn compute_f8960_nii(components_cents: &[i64], investment_expenses_cents: i64) -> i64 {
    non_negative_cents(sum_cents(components_cents) - non_negative_cents(investment_expenses_cents))
}

/// Computes Form 8960 line 17 Net Investment Income Tax:
/// `niit_rate * min(NII, max(0, MAGI - threshold))`, rounded to whole dollars
/// (`irs.p505.2026, p. 34; congress.usc26.2026 § 1411(a)(1)`).
pub fn compute_f8960_niit(
    nii_cents: i64,
    magi_cents: i64,
    threshold_cents: i64,
    niit_rate: ExactRate,
) -> i64 {
    if nii_cents <= 0 {
        return 0;
    }
    let magi_excess = non_negative_cents(magi_cents - threshold_cents);
    let base = min_i64(nii_cents, magi_excess);
    round_dollars_cents(mul_rate_cents(base, niit_rate))
}

// ============================================================================
// Schedule 1 — Additional Income and Adjustments to Income
// (`irs.f1040s1.2025, pp. 1-2; irs.rp-25-32.2025 §§ 4.12, 4.29; irs.p970.2025;
//   congress.usc26.2026 §§ 62(a)(2)(D), 221`)
// ============================================================================

/// Statutory parameters for the student loan interest deduction (`Rev. Proc. 2025-32 § 4.29`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudentLoanInterestParams {
    pub max_deduction_cents: i64,
    pub phaseout_low_cents: i64,
    pub phaseout_high_cents: i64,
}

/// Computes Schedule 1 Part I line 10 total additional income (`irs.f1040s1.2025, p. 1`).
pub fn compute_sch1_additional_income(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

/// Computes Schedule 1 Part II line 26 total adjustments to income (`irs.f1040s1.2025, p. 2`).
pub fn compute_sch1_total_adjustments(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

/// Computes Schedule 1 line 11 educator expenses deduction capped per eligible educator
/// (`irs.rp-25-32.2025 § 4.12; congress.usc26.2026 § 62(a)(2)(D)`).
pub const fn compute_sch1_educator_expenses(
    tp_expenses_cents: i64,
    tp_eligible: bool,
    is_mfj: bool,
    sp_expenses_cents: i64,
    sp_eligible: bool,
    cap_per_educator_cents: i64,
) -> i64 {
    let cap = non_negative_cents(cap_per_educator_cents);
    let tp = if tp_eligible {
        min_i64(non_negative_cents(tp_expenses_cents), cap)
    } else {
        0
    };
    let sp = if is_mfj && sp_eligible {
        min_i64(non_negative_cents(sp_expenses_cents), cap)
    } else {
        0
    };
    tp + sp
}

/// Computes Schedule 1 line 21 student loan interest deduction with MAGI phaseout
/// (`irs.rp-25-32.2025 § 4.29; irs.p970.2025, pp. 30-33; congress.usc26.2026 § 221`).
pub const fn compute_sch1_student_loan_interest(
    is_mfs: bool,
    interest_paid_cents: i64,
    magi_cents: i64,
    p: StudentLoanInterestParams,
) -> i64 {
    if is_mfs {
        return 0;
    }
    let paid = non_negative_cents(interest_paid_cents);
    if paid == 0 {
        return 0;
    }
    let capped = min_i64(paid, non_negative_cents(p.max_deduction_cents));
    let magi = non_negative_cents(magi_cents);
    if magi <= p.phaseout_low_cents {
        return capped;
    }
    if magi >= p.phaseout_high_cents {
        return 0;
    }
    let span = p.phaseout_high_cents - p.phaseout_low_cents;
    if span <= 0 {
        return 0;
    }
    let excess = magi - p.phaseout_low_cents;
    let disallowed_raw =
        (((capped as i128) * (excess as i128) + (span as i128) / 2) / (span as i128)) as i64;
    let disallowed = round_dollars_cents(disallowed_raw);
    non_negative_cents(capped - disallowed)
}

// ============================================================================
// Schedule 1-A — Additional Deductions (P.L. 119-21 §§ 70103, 70201-70203)
// (`irs.f1040s1a.2025; irs.f1040es.2026, pp. 3-4; congress.usc26.2026 §§ 224, 225, 163(h)(4)`)
// ============================================================================

/// Parameters for Schedule 1-A step-based MAGI phaseouts (Parts II, III, IV).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepPhaseoutParams {
    pub max_deduction_cents: i64,
    pub phaseout_threshold_cents: i64,
    pub step_cents: i64,
    pub reduction_per_step_cents: i64,
    pub round_up_fraction: bool,
}

/// Parameters for Schedule 1-A Part V enhanced senior deduction (`P.L. 119-21 § 70103`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeniorBonusParams {
    pub amount_cents: i64,
    pub phaseout_threshold_cents: i64,
    pub phaseout_rate: ExactRate,
}

/// Schedule 1-A Part V senior deduction lines (`l33..l37`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeniorBonusResult {
    pub excess_magi_l33_cents: i64,
    pub phaseout_l34_cents: i64,
    pub per_person_l35_cents: i64,
    pub taxpayer_l36a_cents: i64,
    pub spouse_l36b_cents: i64,
    pub total_l37_cents: i64,
}

/// Computes a step-based MAGI phaseout reduction (floor steps for tips/overtime, ceil steps for
/// car loan interest) (`congress.pl119-21.2025 §§ 70201-70203; irs.f1040s1a.2025`).
pub const fn compute_step_phaseout(
    magi_cents: i64,
    threshold_cents: i64,
    step_cents: i64,
    reduction_per_step_cents: i64,
    round_up_fraction: bool,
) -> i64 {
    let excess = non_negative_cents(magi_cents - threshold_cents);
    if excess <= 0 || step_cents <= 0 {
        return 0;
    }
    let steps = if round_up_fraction {
        (excess + step_cents - 1) / step_cents
    } else {
        excess / step_cents
    };
    reduction_per_step_cents * steps
}

/// Caps an eligible amount at `p.max_deduction_cents` and subtracts the step phaseout reduction,
/// floored at $0 (`irs.f1040s1a.2025`).
pub const fn compute_sch1a_step_deduction(
    eligible_amount_cents: i64,
    magi_cents: i64,
    p: StepPhaseoutParams,
) -> i64 {
    let capped = min_i64(
        non_negative_cents(eligible_amount_cents),
        non_negative_cents(p.max_deduction_cents),
    );
    let reduction = compute_step_phaseout(
        magi_cents,
        p.phaseout_threshold_cents,
        p.step_cents,
        p.reduction_per_step_cents,
        p.round_up_fraction,
    );
    non_negative_cents(capped - reduction)
}

/// Combines employee qualified tips with trade/business tips capped by net income when provided
/// (`congress.usc26.2026 § 224; irs.f1040s1a.2025`).
pub const fn compute_sch1a_tips_total(
    employee_tips_cents: i64,
    trade_business_tips_cents: i64,
    has_net_income_cap: bool,
    trade_business_net_income_cents: i64,
) -> i64 {
    let emp = non_negative_cents(employee_tips_cents);
    let tb_raw = non_negative_cents(trade_business_tips_cents);
    let tb = if has_net_income_cap {
        min_i64(tb_raw, non_negative_cents(trade_business_net_income_cents))
    } else {
        tb_raw
    };
    emp + tb
}

/// Computes Schedule 1-A line 13 qualified tips deduction (`congress.usc26.2026 § 224`).
pub const fn compute_sch1a_qualified_tips(
    total_tips_cents: i64,
    magi_cents: i64,
    is_mfs: bool,
    has_valid_ssn: bool,
    p: StepPhaseoutParams,
) -> i64 {
    if total_tips_cents <= 0 || is_mfs || !has_valid_ssn {
        return 0;
    }
    compute_sch1a_step_deduction(total_tips_cents, magi_cents, p)
}

/// Computes Schedule 1-A line 21 qualified overtime compensation deduction
/// (`congress.usc26.2026 § 225`).
pub const fn compute_sch1a_qualified_overtime(
    total_overtime_cents: i64,
    magi_cents: i64,
    is_mfs: bool,
    has_valid_ssn: bool,
    p: StepPhaseoutParams,
) -> i64 {
    if total_overtime_cents <= 0 || is_mfs || !has_valid_ssn {
        return 0;
    }
    compute_sch1a_step_deduction(total_overtime_cents, magi_cents, p)
}

/// Computes Schedule 1-A line 30 qualified passenger vehicle loan interest deduction
/// (`congress.usc26.2026 § 163(h)(4)`).
pub const fn compute_sch1a_car_loan_interest(
    interest_paid_cents: i64,
    magi_cents: i64,
    p: StepPhaseoutParams,
) -> i64 {
    if interest_paid_cents <= 0 {
        return 0;
    }
    compute_sch1a_step_deduction(interest_paid_cents, magi_cents, p)
}

/// Computes Schedule 1-A line 33 excess MAGI over the senior bonus threshold (`P.L. 119-21 § 70103`).
pub const fn compute_sch1a_senior_excess_magi(magi_cents: i64, threshold_cents: i64) -> i64 {
    non_negative_cents(magi_cents - threshold_cents)
}

/// Computes Schedule 1-A line 34 senior bonus phaseout (6% of line 33, rounded to whole dollars)
/// (`P.L. 119-21 § 70103`).
pub fn compute_sch1a_senior_phaseout(excess_magi_cents: i64, phaseout_rate: ExactRate) -> i64 {
    round_dollars_cents(mul_rate_cents(
        non_negative_cents(excess_magi_cents),
        phaseout_rate,
    ))
}

/// Computes Schedule 1-A line 35 senior deduction per eligible individual (`P.L. 119-21 § 70103`).
pub const fn compute_sch1a_senior_per_person(base_amount_cents: i64, phaseout_cents: i64) -> i64 {
    non_negative_cents(base_amount_cents - phaseout_cents)
}

/// Computes Schedule 1-A line 36a/36b individual enhanced senior deduction (`P.L. 119-21 § 70103`).
pub const fn compute_sch1a_senior_individual(
    per_person_cents: i64,
    is_mfs: bool,
    person_allowed: bool,
    is_65_plus: bool,
    has_valid_ssn: bool,
) -> i64 {
    if !is_mfs && person_allowed && is_65_plus && has_valid_ssn {
        per_person_cents
    } else {
        0
    }
}

/// Computes all Schedule 1-A Part V enhanced senior deduction lines (`l33..l37`)
/// (`congress.pl119-21.2025 § 70103; irs.f1040s1a.2025`).
pub fn compute_sch1a_senior_bonus(
    magi_cents: i64,
    is_mfs: bool,
    is_mfj: bool,
    tp_eligible: bool,
    sp_eligible: bool,
    p: SeniorBonusParams,
) -> SeniorBonusResult {
    let excess_magi_l33_cents =
        compute_sch1a_senior_excess_magi(magi_cents, p.phaseout_threshold_cents);
    let phaseout_l34_cents = compute_sch1a_senior_phaseout(excess_magi_l33_cents, p.phaseout_rate);
    let per_person_l35_cents = compute_sch1a_senior_per_person(p.amount_cents, phaseout_l34_cents);
    let taxpayer_l36a_cents =
        compute_sch1a_senior_individual(per_person_l35_cents, is_mfs, true, tp_eligible, true);
    let spouse_l36b_cents =
        compute_sch1a_senior_individual(per_person_l35_cents, is_mfs, is_mfj, sp_eligible, true);
    SeniorBonusResult {
        excess_magi_l33_cents,
        phaseout_l34_cents,
        per_person_l35_cents,
        taxpayer_l36a_cents,
        spouse_l36b_cents,
        total_l37_cents: taxpayer_l36a_cents + spouse_l36b_cents,
    }
}

/// Computes Schedule 1-A line 38 total additional deductions (`irs.f1040s1a.2025`).
pub const fn compute_sch1a_total(
    tips_l13_cents: i64,
    overtime_l21_cents: i64,
    car_loan_l30_cents: i64,
    senior_l37_cents: i64,
) -> i64 {
    tips_l13_cents + overtime_l21_cents + car_loan_l30_cents + senior_l37_cents
}

// ============================================================================
// Schedule 2 — Additional Taxes
// (`irs.dft.f1040s2.2026, pp. 1-3; irs.dft.f1040.2026, p. 2`)
// ============================================================================

/// Computes Schedule 2 Part I line 3 total additional taxes (`l1z + l2 -> Form 1040 line 17`)
/// (`irs.dft.f1040s2.2026, p. 1`).
pub const fn compute_sch2_part1_total(l1z_cents: i64, l2_amt_cents: i64) -> i64 {
    l1z_cents + l2_amt_cents
}

/// Computes Schedule 2 Part II line 15 subtotal (`lines 4-11 + 14`) (`irs.dft.f1040s2.2026, p. 2`).
pub fn compute_sch2_part2_subtotal_l15(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

/// Computes Schedule 2 Part II line 17d subtotal (`lines 17a + 17b + 17c`)
/// (`irs.dft.f1040s2.2026, p. 2`).
pub const fn compute_sch2_part2_subtotal_l17d(
    l17a_cents: i64,
    l17b_cents: i64,
    l17c_cents: i64,
) -> i64 {
    l17a_cents + l17b_cents + l17c_cents
}

/// Computes Schedule 2 Part II line 20 subtotal (`lines 16c + 17d + 18 + 19c`)
/// (`irs.dft.f1040s2.2026, p. 3`).
pub fn compute_sch2_part2_subtotal_l20(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

/// Computes Schedule 2 Part II line 21 total other taxes (`l15 + l20 -> Form 1040 line 23`)
/// (`irs.dft.f1040s2.2026, p. 3`).
pub const fn compute_sch2_part2_total(l15_cents: i64, l20_cents: i64) -> i64 {
    l15_cents + l20_cents
}

// ============================================================================
// Schedule 3 — Additional Credits and Payments
// (`irs.f1040s3.2025, pp. 1-2; congress.pl119-21.2025 §§ 70501-70506;
//   congress.usc26.2026 §§ 3101(a), 6413(c)`)
// ============================================================================

/// Computes Schedule 3 Part I line 8 total nonrefundable credits (`-> Form 1040 line 20`)
/// (`irs.f1040s3.2025, p. 1`).
pub fn compute_sch3_part1_total(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

/// Computes Schedule 3 line 11 per-person excess Social Security / tier 1 RRTA tax withheld
/// (`congress.usc26.2026 §§ 3101(a), 6413(c); irs.f1040s3.2025, p. 2`).
pub const fn compute_sch3_excess_ss_withheld(
    tp_ss_tax_cents: i64,
    sp_ss_tax_cents: i64,
    max_employee_ss_tax_cents: i64,
) -> i64 {
    let tp = non_negative_cents(tp_ss_tax_cents - max_employee_ss_tax_cents);
    let sp = non_negative_cents(sp_ss_tax_cents - max_employee_ss_tax_cents);
    tp + sp
}

/// Computes Schedule 3 Part II line 15 total other payments and refundable credits
/// (`-> Form 1040 line 31`) (`irs.f1040s3.2025, p. 2`).
pub fn compute_sch3_part2_total(lines_cents: &[i64]) -> i64 {
    sum_cents(lines_cents)
}

// ============================================================================
// Schedule B — Interest and Ordinary Dividends
// (`irs.i1040sb.2025, pp. 1-3; irs.f1040.2025, p. 1`)
// ============================================================================

/// Computes Schedule B line 2 total taxable interest (`irs.i1040sb.2025, p. 1`).
pub fn compute_schb_interest_total(items_cents: &[i64]) -> i64 {
    sum_cents(items_cents)
}

/// Computes Schedule B line 5 total ordinary dividends (`irs.i1040sb.2025, p. 2`).
pub fn compute_schb_dividend_total(items_cents: &[i64]) -> i64 {
    sum_cents(items_cents)
}

/// Determines whether Schedule B is required (interest or ordinary dividends > $1,500, or
/// Part III foreign account/trust applies) (`irs.i1040sb.2025, pp. 1-3`).
pub const fn compute_schb_required(
    taxable_interest_cents: i64,
    ordinary_dividends_cents: i64,
    threshold_cents: i64,
    has_foreign_account: bool,
    has_foreign_trust: bool,
) -> bool {
    taxable_interest_cents > threshold_cents
        || ordinary_dividends_cents > threshold_cents
        || has_foreign_account
        || has_foreign_trust
}

// ============================================================================
// Form 7206 — Self-Employed Health Insurance Deduction
// (`irs.i7206.2025; irs.rp-25-32.2025 § 4.27, p. 22; congress.usc26.2026 §§ 162(l), 213(d)(10)`)
// ============================================================================

/// Computes Form 7206 line 2 age-graded qualified LTC premium deduction cap for taxpayer and spouse
/// (`irs.rp-25-32.2025 § 4.27; congress.usc26.2026 § 213(d)(10)`).
pub const fn compute_f7206_ltc_deductible(
    tp_ltc_premiums_cents: i64,
    tp_ltc_cap_cents: i64,
    sp_ltc_premiums_cents: i64,
    sp_ltc_cap_cents: i64,
) -> i64 {
    let tp = min_i64(
        non_negative_cents(tp_ltc_premiums_cents),
        non_negative_cents(tp_ltc_cap_cents),
    );
    let sp = min_i64(
        non_negative_cents(sp_ltc_premiums_cents),
        non_negative_cents(sp_ltc_cap_cents),
    );
    tp + sp
}

/// Computes Form 7206 line 14 self-employed health insurance deduction capped by net SE profit
/// less deductible half of SE tax (`irs.i7206.2025; congress.usc26.2026 § 162(l)`).
pub const fn compute_f7206_sehi_deduction(
    eligible_for_employer_plan: bool,
    health_premiums_cents: i64,
    ltc_deductible_cents: i64,
    se_net_profit_cents: i64,
    deductible_se_tax_cents: i64,
) -> i64 {
    if eligible_for_employer_plan {
        return 0;
    }
    let total_prem = non_negative_cents(health_premiums_cents) + ltc_deductible_cents;
    if total_prem <= 0 {
        return 0;
    }
    let net_earned = non_negative_cents(se_net_profit_cents - deductible_se_tax_cents);
    min_i64(total_prem, net_earned)
}

// ============================================================================
// Form 1040-X — Amended U.S. Individual Income Tax Return
// (`irs.f1040x.2025, pp. 1-2; irs.i1040x.2025, pp. 7-10; irs.dft.f1040x.2026, pp. 2-3`)
// ============================================================================

/// Form 1040-X settlement lines (`19..23`) enforcing balance/overpayment mutual exclusion
/// (`irs.f1040x.2025, p. 1; irs.i1040x.2025, p. 10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmendSettlement {
    pub line19_available_cents: i64,
    pub amount_you_owe_cents: i64,
    pub overpayment_cents: i64,
    pub refund_cents: i64,
    pub applied_to_estimated_tax_cents: i64,
}

/// Computes Form 1040-X Column B net change: `col_c - col_a` (`irs.f1040x.2025, p. 1`).
pub const fn compute_amendment_line(col_a_cents: i64, col_c_cents: i64) -> i64 {
    col_c_cents - col_a_cents
}

/// Computes Form 1040-X lines 19 through 23 reconciling amended total tax (Line 11C) against
/// available payments (total payments minus prior overpayment on Line 18)
/// (`irs.f1040x.2025, p. 1; irs.i1040x.2025, p. 10`).
pub const fn compute_amendment_settlement(
    total_tax_c_cents: i64,
    total_payments_cents: i64,
    prior_overpayment_l18_cents: i64,
    requested_apply_est_cents: i64,
) -> AmendSettlement {
    let line19_available_cents = total_payments_cents - prior_overpayment_l18_cents;
    let amount_you_owe_cents = non_negative_cents(total_tax_c_cents - line19_available_cents);
    let overpayment_cents = non_negative_cents(line19_available_cents - total_tax_c_cents);
    let applied_to_estimated_tax_cents = min_i64(
        non_negative_cents(requested_apply_est_cents),
        overpayment_cents,
    );
    let refund_cents = non_negative_cents(overpayment_cents - applied_to_estimated_tax_cents);
    AmendSettlement {
        line19_available_cents,
        amount_you_owe_cents,
        overpayment_cents,
        refund_cents,
        applied_to_estimated_tax_cents,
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
    fn f1040_core_and_settlement_conservation() {
        assert_eq!(compute_f1040_agi(d(100_000), d(10_000)), d(90_000));
        assert_eq!(compute_f1040_agi(d(1_000), d(3_000)), d(-2_000));

        let agi_rate = normalize_rate(60, 100);
        assert_eq!(
            compute_f1040_non_itemizer_charity(0, d(1_000), d(50_000), agi_rate),
            0
        );
        assert_eq!(
            compute_f1040_non_itemizer_charity(d(1_500), d(1_000), d(50_000), agi_rate),
            d(1_000)
        );
        assert_eq!(
            compute_f1040_non_itemizer_charity(d(1_000), d(1_000), d(1_000), agi_rate),
            d(600)
        );

        assert_eq!(compute_f1040_taxable_income(d(10_000), d(16_100)), 0);
        assert_eq!(
            compute_f1040_taxable_income(d(50_000), d(16_100)),
            d(33_900)
        );

        let cap = compute_f1040_nonrefundable_credit_cap(d(1_200), d(2_000));
        assert_eq!(cap.credits_applied_cents, d(1_200));
        assert_eq!(cap.tax_after_credits_cents, 0);

        let cap2 = compute_f1040_nonrefundable_credit_cap(d(3_000), d(1_200));
        assert_eq!(cap2.credits_applied_cents, d(1_200));
        assert_eq!(cap2.tax_after_credits_cents, d(1_800));

        assert_eq!(
            compute_f1040_other_payments(&[d(500), d(1_000)], d(300)),
            d(1_200)
        );
        assert_eq!(compute_f1040_other_payments(&[d(200)], d(500)), 0);
        assert_eq!(
            compute_f1040_total_payments(d(5_000), d(1_000), d(500)),
            d(6_500)
        );

        // Overpaid with penalty and est tax application
        let s1 = compute_f1040_settlement(d(10_000), d(100), d(11_500), d(600));
        assert_eq!(s1.overpaid_cents, d(1_500));
        assert_eq!(s1.applied_to_estimated_tax_cents, d(600));
        assert_eq!(s1.refund_cents, d(800));
        assert_eq!(s1.amount_owed_cents, 0);
        assert_eq!(
            s1.refund_cents + s1.applied_to_estimated_tax_cents + d(100),
            s1.overpaid_cents
        );

        // Underpaid -> mutual exclusion
        let s2 = compute_f1040_settlement(d(10_000), d(150), d(9_200), d(500));
        assert_eq!(s2.overpaid_cents, 0);
        assert_eq!(s2.applied_to_estimated_tax_cents, 0);
        assert_eq!(s2.refund_cents, 0);
        assert_eq!(s2.amount_owed_cents, d(950));
    }

    #[test]
    fn standard_deduction_variants() {
        let p = StandardDeductionParams {
            basic_cents: d(16_100),
            additional_per_condition_cents: d(2_050),
            dependent_min_cents: d(1_350),
            dependent_earned_add_cents: d(450),
        };
        assert_eq!(
            count_additional_std_ded_conditions(true, false, true, true, true),
            3
        );
        assert_eq!(
            count_additional_std_ded_conditions(true, true, false, true, true),
            2
        );
        assert_eq!(compute_additional_standard_deduction(d(2_050), 2), d(4_100));
        assert_eq!(
            compute_standard_deduction(true, false, d(2_050), d(50_000), p),
            0
        );
        assert_eq!(
            compute_standard_deduction(false, false, d(2_050), 0, p),
            d(18_150)
        );
        assert_eq!(
            compute_standard_deduction(false, true, 0, d(500), p),
            d(1_350)
        );
        assert_eq!(
            compute_standard_deduction(false, true, 0, d(5_000), p),
            d(5_450)
        );
        assert_eq!(
            compute_standard_deduction(false, true, d(2_050), d(30_000), p),
            d(18_150)
        );
    }

    #[test]
    fn schse_net_earnings_cap_and_half() {
        let p = SeTaxParams {
            net_earnings_factor: normalize_rate(9235, 10_000),
            min_net_earnings_cents: d(400),
            ss_wage_base_cents: d(184_500),
            ss_rate: normalize_rate(124, 1000),
            medicare_rate: normalize_rate(29, 1000),
            deductible_fraction: normalize_rate(1, 2),
        };
        assert_eq!(compute_schse_net_earnings(d(400), p), 0);
        let person = compute_schse_person(d(100_000), d(150_000), p);
        assert_eq!(person.net_earnings_l4a_cents, d(92_350));
        // SS wage base remaining = $34,500 -> 12.4% = $4,278
        assert_eq!(person.ss_tax_l10_cents, d(4_278));
        // Medicare = 2.9% of $92,350 = $2,678.15 -> $2,678
        assert_eq!(person.medicare_tax_l11_cents, d(2_678));
        assert_eq!(person.total_se_tax_l12_cents, d(6_956));
        assert_eq!(
            compute_schse_deductible_half(person.total_se_tax_l12_cents, p.deductible_fraction),
            d(3_478)
        );
    }

    #[test]
    fn f8960_niit_and_sch1() {
        let niit_rate = normalize_rate(38, 1000);
        let nii = compute_f8960_nii(&[d(20_000), d(30_000)], d(5_000));
        assert_eq!(nii, d(45_000));
        assert_eq!(compute_f8960_niit(0, d(300_000), d(200_000), niit_rate), 0);
        assert_eq!(
            compute_f8960_niit(nii, d(220_000), d(200_000), niit_rate),
            d(760)
        );
        assert_eq!(
            compute_f8960_niit(nii, d(300_000), d(200_000), niit_rate),
            d(1_710)
        );

        assert_eq!(
            compute_sch1_additional_income(&[d(100), d(-50), d(250)]),
            d(300)
        );
        assert_eq!(
            compute_sch1_total_adjustments(&[d(350), d(1_000)]),
            d(1_350)
        );
        assert_eq!(
            compute_sch1_educator_expenses(d(500), true, true, d(200), true, d(350)),
            d(550)
        );
        assert_eq!(
            compute_sch1_educator_expenses(d(500), true, false, d(200), true, d(350)),
            d(350)
        );

        let sli = StudentLoanInterestParams {
            max_deduction_cents: d(2_500),
            phaseout_low_cents: d(85_000),
            phaseout_high_cents: d(100_000),
        };
        assert_eq!(
            compute_sch1_student_loan_interest(true, d(2_500), d(50_000), sli),
            0
        );
        assert_eq!(
            compute_sch1_student_loan_interest(false, d(3_000), d(85_000), sli),
            d(2_500)
        );
        assert_eq!(
            compute_sch1_student_loan_interest(false, d(2_500), d(92_500), sli),
            d(1_250)
        );
        assert_eq!(
            compute_sch1_student_loan_interest(false, d(2_500), d(100_000), sli),
            0
        );
    }

    #[test]
    fn sch1a_obbba_deductions_and_phaseouts() {
        let tips_p = StepPhaseoutParams {
            max_deduction_cents: d(25_000),
            phaseout_threshold_cents: d(150_000),
            step_cents: d(1_000),
            reduction_per_step_cents: d(100),
            round_up_fraction: false,
        };
        assert_eq!(
            compute_sch1a_tips_total(d(5_000), d(10_000), true, d(4_000)),
            d(9_000)
        );
        assert_eq!(
            compute_sch1a_qualified_tips(d(20_000), d(151_500), false, true, tips_p),
            d(19_900)
        );
        assert_eq!(
            compute_sch1a_qualified_tips(d(20_000), d(100_000), true, true, tips_p),
            0
        );

        let ot_p = StepPhaseoutParams {
            max_deduction_cents: d(12_500),
            phaseout_threshold_cents: d(150_000),
            step_cents: d(1_000),
            reduction_per_step_cents: d(100),
            round_up_fraction: false,
        };
        assert_eq!(
            compute_sch1a_qualified_overtime(d(15_000), d(152_000), false, true, ot_p),
            d(12_300)
        );

        let car_p = StepPhaseoutParams {
            max_deduction_cents: d(10_000),
            phaseout_threshold_cents: d(100_000),
            step_cents: d(1_000),
            reduction_per_step_cents: d(200),
            round_up_fraction: true,
        };
        // +$1 over $100k rounds up to 1 full $1,000 step -> -$200
        assert_eq!(
            compute_sch1a_car_loan_interest(d(4_000), 10_000_100, car_p),
            d(3_800)
        );

        let sr_p = SeniorBonusParams {
            amount_cents: d(6_000),
            phaseout_threshold_cents: d(150_000),
            phaseout_rate: normalize_rate(6, 100),
        };
        let sr = compute_sch1a_senior_bonus(d(160_000), false, true, true, true, sr_p);
        assert_eq!(sr.excess_magi_l33_cents, d(10_000));
        assert_eq!(sr.phaseout_l34_cents, d(600));
        assert_eq!(sr.per_person_l35_cents, d(5_400));
        assert_eq!(sr.total_l37_cents, d(10_800));
        assert_eq!(
            compute_sch1a_total(d(1_000), d(2_000), d(3_000), sr.total_l37_cents),
            d(16_800)
        );
    }

    #[test]
    fn sch2_sch3_schb_f7206_and_amend() {
        assert_eq!(compute_sch2_part1_total(d(100), d(200)), d(300));
        let l15 = compute_sch2_part2_subtotal_l15(&[d(500), d(100), d(50)]);
        let l17d = compute_sch2_part2_subtotal_l17d(d(100), 0, 0);
        let l20 = compute_sch2_part2_subtotal_l20(&[0, l17d, d(25), 0]);
        assert_eq!(compute_sch2_part2_total(l15, l20), d(775));

        assert_eq!(compute_sch3_part1_total(&[d(200), d(300)]), d(500));
        assert_eq!(
            compute_sch3_excess_ss_withheld(d(12_000), d(11_439), d(11_439)),
            d(561)
        );
        assert_eq!(compute_sch3_part2_total(&[d(100), d(561)]), d(661));

        assert_eq!(compute_schb_interest_total(&[d(800), d(800)]), d(1_600));
        assert_eq!(compute_schb_dividend_total(&[d(100), d(200)]), d(300));
        assert!(compute_schb_required(d(1_600), 0, d(1_500), false, false));
        assert!(!compute_schb_required(
            d(1_500),
            d(1_500),
            d(1_500),
            false,
            false
        ));
        assert!(compute_schb_required(0, 0, d(1_500), true, false));

        let ltc = compute_f7206_ltc_deductible(d(2_500), d(1_860), d(500), d(930));
        assert_eq!(ltc, d(2_360));
        assert_eq!(
            compute_f7206_sehi_deduction(true, d(5_000), ltc, d(50_000), d(3_000)),
            0
        );
        assert_eq!(
            compute_f7206_sehi_deduction(false, d(10_000), ltc, d(10_000), d(1_000)),
            d(9_000)
        );

        let col_b = compute_amendment_line(d(50_000), d(55_000));
        assert_eq!(col_b, d(5_000));
        assert_eq!(d(50_000) + col_b, d(55_000));
        assert_eq!(compute_amendment_line(d(5_000), d(3_000)), d(-2_000));

        let over = compute_amendment_settlement(d(8_000), d(10_500), d(500), d(700));
        assert_eq!(over.line19_available_cents, d(10_000));
        assert_eq!(over.amount_you_owe_cents, 0);
        assert_eq!(over.overpayment_cents, d(2_000));
        assert_eq!(over.applied_to_estimated_tax_cents, d(700));
        assert_eq!(over.refund_cents, d(1_300));
        assert_eq!(
            over.overpayment_cents - over.amount_you_owe_cents,
            over.line19_available_cents - d(8_000)
        );

        let owe = compute_amendment_settlement(d(12_000), d(10_500), d(500), d(500));
        assert_eq!(owe.line19_available_cents, d(10_000));
        assert_eq!(owe.amount_you_owe_cents, d(2_000));
        assert_eq!(owe.overpayment_cents, 0);
        assert_eq!(owe.applied_to_estimated_tax_cents, 0);
        assert_eq!(owe.refund_cents, 0);
    }
}
