//! Form 2441: Child and Dependent Care Expenses — TY2026
//!
//! Citations: `congress.pl119-21.2025 § 70404-70405`, `congress.usc26.2026 §§ 21, 129`,
//! `irs.dft.f2441.2026` pp.1-2, `irs.dft.i2441.2026` pp.1-7, `irs.p503.2025` pp.1-13.

use super::*;
use crate::{DependentCareRateRow, Params, Phase2Params};
use t4a_money::ExactRate;
use t4a_tax_kernel::family_education::{
    F2441MonthInput, F2441RateRow, compute_f2441_allowable_expenses,
    compute_f2441_credit_after_limit, compute_f2441_dcb_deductible, compute_f2441_dcb_earned_limit,
    compute_f2441_dcb_employee_benefits, compute_f2441_dcb_excluded,
    compute_f2441_dcb_statutory_limit, compute_f2441_dcb_taxable,
    compute_f2441_deemed_monthly_income, compute_f2441_deemed_total_earned_income,
    compute_f2441_earned_income_limit, compute_f2441_expense_limit, compute_f2441_liability_limit,
    compute_f2441_monthly_earned_income, compute_f2441_net_benefits, compute_f2441_net_w2_benefits,
    compute_f2441_part3_credit_expenses, compute_f2441_rate, compute_f2441_remaining_expense_limit,
    compute_f2441_se_earned_income_adj, compute_f2441_tentative_credit,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn to_rate_row(r: &DependentCareRateRow) -> F2441RateRow {
    F2441RateRow {
        has_agi_cap: r.agi_up_to.is_some(),
        agi_up_to_cents: r.agi_up_to.map_or(0, Money::cents),
        rate: to_exact(r.rate),
    }
}

const C: &str = "congress.pl119-21.2025 §§ 70404-70405; irs.dft.f2441.2026 pp.1-2; irs.dft.i2441.2026 pp.1-7; irs.p503.2025 pp.1-13";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_inputs(g);
    register_checks(g)?;

    // --- Box A & Box B ---
    node(
        g,
        "us.f2441.box_a",
        "Box A: Married filing separately considered unmarried",
        "Checked if MFS taxpayer meets living apart, home of QP, and cost of home requirements",
        C,
        &[
            "us.filing_status",
            "us.mfs.lived_apart_last_6_months",
            "us.mfs.home_of_qp_over_half_year",
            "us.mfs.paid_over_half_home_cost",
        ],
        |c| {
            Value::Bool(
                status(c) == FilingStatus::Mfs
                    && c.get_bool("us.mfs.lived_apart_last_6_months")
                    && c.get_bool("us.mfs.home_of_qp_over_half_year")
                    && c.get_bool("us.mfs.paid_over_half_home_cost"),
            )
        },
    )?;

    node(
        g,
        "us.f2441.box_b",
        "Box B: Student or disabled deemed income used",
        "Checked if deemed income of $250 or $500/month entered on line 4 or 5",
        C,
        &[
            "us.taxpayer.dcare.student_disabled_months",
            "us.spouse.dcare.student_disabled_months",
            "us.taxpayer.dcare.month.*.student_or_disabled",
            "us.spouse.dcare.month.*.student_or_disabled",
        ],
        |c| {
            let tp_sd_months = months(c, "taxpayer");
            let sp_sd_months = months(c, "spouse");
            let tp_has_monthly_sd = (1..=12)
                .any(|m| c.get_bool(&format!("us.taxpayer.dcare.month.{m}.student_or_disabled")));
            let sp_has_monthly_sd = (1..=12)
                .any(|m| c.get_bool(&format!("us.spouse.dcare.month.{m}.student_or_disabled")));
            Value::Bool(
                tp_sd_months > 0 || sp_sd_months > 0 || tp_has_monthly_sd || sp_has_monthly_sd,
            )
        },
    )?;

    // --- Provider household employee notification ---
    node(
        g,
        "us.f2441.household_employee_check",
        "Household employee provider notification",
        "Emits warning note if any provider is a household employee",
        C,
        &["us.dcare.provider.*.household_employee"],
        |c| {
            let any_he = c
                .query("us.dcare.provider.*.household_employee")
                .iter()
                .any(|(_, v)| v.as_bool().unwrap_or(false));
            if any_he {
                c.emit_warning(
                    "A care provider was reported as a household employee; you may owe employment taxes on Schedule H (Form 1040)",
                    vec!["us.dcare.provider.*.household_employee".into()],
                    Some(C.into()),
                );
            }
            Value::Bool(any_he)
        },
    )?;

    // Qualifying persons count
    node(
        g,
        "us.f2441.qualifying_persons_count",
        "Form 2441 qualifying persons count",
        "Count of qualifying persons for child and dependent care credit",
        C,
        &[
            "us.dcare.qualifying_persons_count",
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.w2.*.box10",
        ],
        |c| Value::Integer(qualifying_person_count(c)),
    )?;

    // --- Part III — Dependent Care Benefits ---

    // Line 12: Total dependent care benefits received
    money(
        g,
        "us.f2441.l12",
        "Total dependent care benefits received",
        "W-2 box 10 less benefits already included in box 1, plus self-employed benefits",
        C,
        &[
            "us.w2.*.box10",
            "us.w2.*.owner",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.dcare.self_employed_benefits",
        ],
        |c| {
            net_benefits(c, "taxpayer")
                + net_benefits(c, "spouse")
                + c.get_money("us.dcare.self_employed_benefits")
        },
    )?;

    // Line 13: Carried over from 2025 and used in 2026 during grace period
    money(
        g,
        "us.f2441.l13",
        "Benefits carried over from 2025 used in grace period",
        "Grace period carryover used",
        C,
        &["us.dcare.grace_period_used"],
        |c| c.get_money("us.dcare.grace_period_used"),
    )?;

    // Line 14: Forfeited or carried forward to 2027
    money(
        g,
        "us.f2441.l14",
        "Benefits forfeited or carried forward to 2027",
        "Forfeited or carried forward amount",
        C,
        &["us.dcare.forfeited_or_carried"],
        |c| c.get_money("us.dcare.forfeited_or_carried"),
    )?;

    // Line 15: Combine lines 12 through 14
    money(
        g,
        "us.f2441.l15",
        "Net dependent care benefits",
        "line 12 + line 13 - line 14",
        C,
        &["us.f2441.l12", "us.f2441.l13", "us.f2441.l14"],
        |c| {
            Money::from_cents(compute_f2441_net_benefits(
                c.get_money("us.f2441.l12").cents(),
                c.get_money("us.f2441.l13").cents(),
                c.get_money("us.f2441.l14").cents(),
            ))
        },
    )?;

    // Line 16: Qualified expenses incurred in 2026 for qualifying persons
    money(
        g,
        "us.f2441.l16",
        "Qualified expenses incurred in 2026",
        "Expenses incurred in 2026 for qualifying persons, whenever paid",
        C,
        &["us.dcare.expenses_incurred_2026", "us.f2441.l15"],
        |c| match c.get("us.dcare.expenses_incurred_2026").as_money() {
            Some(m) => m,
            None => {
                if !c.get_money("us.f2441.l15").is_zero() {
                    c.emit_error(
                        "Enter the qualified care expenses you incurred in 2026, whenever paid, to figure how much of your dependent care benefits is tax-free",
                        vec!["us.dcare.expenses_incurred_2026".into()],
                        Some(C.into()),
                    );
                }
                Money::ZERO
            }
        },
    )?;

    // Line 17: Smaller of line 15 or line 16
    money(
        g,
        "us.f2441.l17",
        "Smaller of line 15 or 16",
        "min(line 15, line 16)",
        C,
        &["us.f2441.l15", "us.f2441.l16"],
        |c| c.get_money("us.f2441.l15").min(c.get_money("us.f2441.l16")),
    )?;

    // Line 18: Taxpayer earned income (excluding line 12 benefits)
    money(
        g,
        "us.f2441.l18",
        "Taxpayer earned income (excluding benefits)",
        "W-2 wages (excl. box 10), SE net profit less 1/2 SE tax, deemed income",
        C,
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.dcare.grace_period_used",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.spouse.dcare.student_disabled_months",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schc.taxpayer.net_profit",
            "us.schse.taxpayer.l12",
            "us.taxpayer.dcare.student_disabled_months",
            "us.f2441.qualifying_persons_count",
            "us.taxpayer.dcare.month.*.earned_income",
            "us.taxpayer.dcare.month.*.student_or_disabled",
            "us.spouse.dcare.month.*.earned_income",
            "us.spouse.dcare.month.*.student_or_disabled",
        ],
        |c| compute_earned_income(c, "taxpayer", true),
    )?;

    // Line 19: Spouse earned income / MFS rule / all others line 18
    money(
        g,
        "us.f2441.l19",
        "Spouse earned income (excluding benefits)",
        "MFJ: spouse earned income; MFS considered unmarried: line 18; else spouse earned income input; others: line 18",
        C,
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.dcare.grace_period_used",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.filing_status",
            "us.f2441.l18",
            "us.f2441.l15",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schc.spouse.net_profit",
            "us.schse.spouse.l12",
            "us.spouse.dcare.earned_income",
            "us.spouse.dcare.student_disabled_months",
            "us.taxpayer.dcare.student_disabled_months",
            "us.f2441.qualifying_persons_count",
            "us.mfs.lived_apart_last_6_months",
            "us.mfs.home_of_qp_over_half_year",
            "us.mfs.paid_over_half_home_cost",
            "us.f2441.box_a",
            "us.taxpayer.dcare.month.*.earned_income",
            "us.taxpayer.dcare.month.*.student_or_disabled",
            "us.spouse.dcare.month.*.earned_income",
            "us.spouse.dcare.month.*.student_or_disabled",
        ],
        |c| match status(c) {
            FilingStatus::Mfj => compute_earned_income(c, "spouse", true),
            FilingStatus::Mfs if !is_considered_unmarried(c) => {
                match c.get("us.spouse.dcare.earned_income").as_money() {
                    Some(m) => m,
                    None => {
                        if !c.get_money("us.f2441.l15").is_zero() {
                            c.emit_error(
                                "Enter your spouse's 2026 earned income to figure the dependent care benefit exclusion",
                                vec!["us.spouse.dcare.earned_income".into()],
                                Some(C.into()),
                            );
                        }
                        Money::ZERO
                    }
                }
            }
            _ => c.get_money("us.f2441.l18"),
        },
    )?;

    // Line 20: Smallest of line 17, 18, or 19
    money(
        g,
        "us.f2441.l20",
        "Smallest of line 17, 18, 19",
        "min(line 17, line 18, line 19)",
        C,
        &["us.f2441.l17", "us.f2441.l18", "us.f2441.l19"],
        |c| {
            Money::from_cents(compute_f2441_dcb_earned_limit(
                c.get_money("us.f2441.l17").cents(),
                c.get_money("us.f2441.l18").cents(),
                c.get_money("us.f2441.l19").cents(),
            ))
        },
    )?;

    // Line 21: $7,500 ($3,750 MFS if required to enter spouse earned income on line 19), capped at plan max
    money(
        g,
        "us.f2441.l21",
        "Statutory plan limit (§ 129)",
        "$7,500 ($3,750 MFS unless considered unmarried), capped at plan maximum",
        C,
        &[
            "us.filing_status",
            "us.f2441.box_a",
            "us.mfs.lived_apart_last_6_months",
            "us.mfs.home_of_qp_over_half_year",
            "us.mfs.paid_over_half_home_cost",
            "us.dcare.plan_max",
        ],
        |c| {
            let p = &Phase2Params::load().dependent_care;
            let plan_max = c.get("us.dcare.plan_max").as_money().map(Money::cents);
            Money::from_cents(compute_f2441_dcb_statutory_limit(
                status(c) == FilingStatus::Mfs && !is_considered_unmarried(c),
                p.benefit_exclusion_mfs.cents(),
                p.benefit_exclusion_other.cents(),
                plan_max,
            ))
        },
    )?;

    // Line 22: Amount on line 12 or 13 from sole proprietorship or partnership
    money(
        g,
        "us.f2441.l22",
        "Self-employed dependent care benefits",
        "Benefits from sole proprietorship or partnership (unsupported if > 0)",
        C,
        &["us.dcare.self_employed_benefits"],
        |c| {
            let m = c.get_money("us.dcare.self_employed_benefits");
            if m > Money::ZERO {
                unsupported(c, "us.dcare.self_employed_benefits", C);
            }
            m
        },
    )?;

    // Line 23: Subtract line 22 from line 15
    money(
        g,
        "us.f2441.l23",
        "Employee benefits received",
        "line 15 - line 22",
        C,
        &["us.f2441.l15", "us.f2441.l22"],
        |c| {
            Money::from_cents(compute_f2441_dcb_employee_benefits(
                c.get_money("us.f2441.l15").cents(),
                c.get_money("us.f2441.l22").cents(),
            ))
        },
    )?;

    // Line 24: Deductible benefits
    money(
        g,
        "us.f2441.l24",
        "Deductible benefits",
        "min(line 20, line 21, line 22)",
        C,
        &["us.f2441.l20", "us.f2441.l21", "us.f2441.l22"],
        |c| {
            Money::from_cents(compute_f2441_dcb_deductible(
                c.get_money("us.f2441.l20").cents(),
                c.get_money("us.f2441.l21").cents(),
                c.get_money("us.f2441.l22").cents(),
            ))
        },
    )?;

    // Line 25: Excluded benefits
    money(
        g,
        "us.f2441.l25",
        "Excluded dependent care benefits",
        "If line 22 is 0: min(line 20, line 21); else max(0, min(line 20, line 21) - line 24)",
        C,
        &[
            "us.f2441.l20",
            "us.f2441.l21",
            "us.f2441.l22",
            "us.f2441.l24",
        ],
        |c| {
            Money::from_cents(compute_f2441_dcb_excluded(
                c.get_money("us.f2441.l20").cents(),
                c.get_money("us.f2441.l21").cents(),
                c.get_money("us.f2441.l22").cents(),
                c.get_money("us.f2441.l24").cents(),
            ))
        },
    )?;

    // Line 26: Taxable dependent care benefits (feeds Form 1040 line 1e)
    money(
        g,
        "us.f2441.l26",
        "Taxable dependent care benefits",
        "max(0, line 23 - line 25)",
        C,
        &["us.f2441.l23", "us.f2441.l25"],
        |c| {
            Money::from_cents(compute_f2441_dcb_taxable(
                c.get_money("us.f2441.l23").cents(),
                c.get_money("us.f2441.l25").cents(),
            ))
        },
    )?;

    // Line 27: Dollar limit based on qualifying persons count ($3,000 or $6,000)
    money(
        g,
        "us.f2441.l27",
        "Statutory expense limit",
        "$3,000 for one qualifying person, $6,000 for two or more",
        C,
        &["us.f2441.qualifying_persons_count"],
        |c| {
            let p = &Phase2Params::load().dependent_care;
            let count = c.get_integer("us.f2441.qualifying_persons_count");
            Money::from_cents(compute_f2441_expense_limit(
                count,
                p.expense_limit_one.cents(),
                p.expense_limit_two_or_more.cents(),
            ))
        },
    )?;

    // Line 28: Add lines 24 and 25
    sum(
        g,
        "us.f2441.l28",
        "Deducted and excluded benefits",
        "Line 24 + line 25",
        C,
        &["us.f2441.l24", "us.f2441.l25"],
    )?;

    // Line 29: Line 27 - line 28
    money(
        g,
        "us.f2441.l29",
        "Remaining dollar limit",
        "max(0, line 27 - line 28)",
        C,
        &["us.f2441.l27", "us.f2441.l28"],
        |c| {
            Money::from_cents(compute_f2441_remaining_expense_limit(
                c.get_money("us.f2441.l27").cents(),
                c.get_money("us.f2441.l28").cents(),
            ))
        },
    )?;

    // Line 30: Qualifying care expenses incurred and paid in 2026 (net of line 28 benefits)
    money(
        g,
        "us.f2441.l30",
        "Qualified expenses paid in 2026 (net of benefits)",
        "Sum of line 2(d) qualifying expenses excluding line 28 benefits",
        C,
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
        ],
        expenses_paid_total,
    )?;

    // Line 31: Smaller of line 29 or line 30
    money(
        g,
        "us.f2441.l31",
        "Benefits-adjusted allowable expenses",
        "Smaller of line 29 or line 30; 0 if line 27 <= line 28",
        C,
        &[
            "us.f2441.l27",
            "us.f2441.l28",
            "us.f2441.l29",
            "us.f2441.l30",
        ],
        |c| {
            Money::from_cents(compute_f2441_part3_credit_expenses(
                c.get_money("us.f2441.l27").cents(),
                c.get_money("us.f2441.l28").cents(),
                c.get_money("us.f2441.l29").cents(),
                c.get_money("us.f2441.l30").cents(),
            ))
        },
    )?;

    // --- Part II — Credit ---

    // Line 3: Line 2(d) total, max $3,000 / $6,000; or line 31 if Part III completed
    money(
        g,
        "us.f2441.l3",
        "Allowable qualifying expenses",
        "If Part III completed: line 31; otherwise min(line 30, line 27)",
        C,
        &[
            "us.f2441.l12",
            "us.f2441.l13",
            "us.f2441.l31",
            "us.f2441.l27",
            "us.f2441.l30",
        ],
        |c| {
            Money::from_cents(compute_f2441_allowable_expenses(
                c.get_money("us.f2441.l12").cents(),
                c.get_money("us.f2441.l13").cents(),
                c.get_money("us.f2441.l31").cents(),
                c.get_money("us.f2441.l27").cents(),
                c.get_money("us.f2441.l30").cents(),
            ))
        },
    )?;

    // Line 4: Your earned income (including taxable benefits from line 26)
    money(
        g,
        "us.f2441.l4",
        "Taxpayer earned income",
        "W-2 wages (incl. line 1e taxable benefits), SE net profit, deemed income",
        C,
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.dcare.grace_period_used",
            "us.spouse.dcare.student_disabled_months",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.f2441.l13",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.f2441.l26",
            "us.schc.taxpayer.net_profit",
            "us.schse.taxpayer.l12",
            "us.taxpayer.dcare.student_disabled_months",
            "us.f2441.qualifying_persons_count",
            "us.taxpayer.dcare.month.*.earned_income",
            "us.taxpayer.dcare.month.*.student_or_disabled",
            "us.spouse.dcare.month.*.earned_income",
            "us.spouse.dcare.month.*.student_or_disabled",
            "us.taxpayer.dcare.taxable_benefits",
            "us.spouse.dcare.taxable_benefits",
        ],
        |c| compute_earned_income(c, "taxpayer", false),
    )?;

    // Line 5: Spouse's earned income (MFJ); others line 4
    money(
        g,
        "us.f2441.l5",
        "Spouse earned income",
        "MFJ: spouse earned income; all others: line 4",
        C,
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.dcare.grace_period_used",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.f2441.l13",
            "us.f2441.l26",
            "us.filing_status",
            "us.f2441.l4",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schc.spouse.net_profit",
            "us.schse.spouse.l12",
            "us.spouse.dcare.earned_income",
            "us.spouse.dcare.student_disabled_months",
            "us.taxpayer.dcare.student_disabled_months",
            "us.f2441.qualifying_persons_count",
            "us.taxpayer.dcare.month.*.earned_income",
            "us.taxpayer.dcare.month.*.student_or_disabled",
            "us.spouse.dcare.month.*.earned_income",
            "us.spouse.dcare.month.*.student_or_disabled",
            "us.taxpayer.dcare.taxable_benefits",
            "us.spouse.dcare.taxable_benefits",
        ],
        |c| {
            if status(c) == FilingStatus::Mfj {
                compute_earned_income(c, "spouse", false)
            } else {
                c.get_money("us.f2441.l4")
            }
        },
    )?;

    // Line 6: Smallest of line 3, 4, or 5
    money(
        g,
        "us.f2441.l6",
        "Smallest of lines 3, 4, 5",
        "min(line 3, line 4, line 5); 0 if MFS and not considered unmarried",
        C,
        &[
            "us.filing_status",
            "us.f2441.l3",
            "us.f2441.l4",
            "us.f2441.l5",
            "us.f2441.box_a",
            "us.mfs.lived_apart_last_6_months",
            "us.mfs.home_of_qp_over_half_year",
            "us.mfs.paid_over_half_home_cost",
        ],
        |c| {
            Money::from_cents(compute_f2441_earned_income_limit(
                status(c) == FilingStatus::Mfs && !is_considered_unmarried(c),
                c.get_money("us.f2441.l3").cents(),
                c.get_money("us.f2441.l4").cents(),
                c.get_money("us.f2441.l5").cents(),
            ))
        },
    )?;

    // Line 7: Form 1040 line 11a (AGI)
    copy(g, "us.f2441.l7", "us.f1040.l11a", C)?;

    // Line 8: Decimal amount from TY2026 two-tier rate table based on filing status and line 7 AGI
    node(
        g,
        "us.f2441.l8",
        "Credit decimal rate",
        "TY2026 two-tier rate table lookup by filing status and Form 1040 line 11a AGI",
        C,
        &["us.filing_status", "us.f2441.l7"],
        |c| {
            let p = &Phase2Params::load().dependent_care;
            let tier1: Vec<F2441RateRow> = p.tier1_table.iter().map(to_rate_row).collect();
            let mfj_tier2: Vec<F2441RateRow> = p.mfj_tier2_table.iter().map(to_rate_row).collect();
            let other_tier2: Vec<F2441RateRow> =
                p.other_tier2_table.iter().map(to_rate_row).collect();
            let er = compute_f2441_rate(
                c.get_money("us.f2441.l7").cents(),
                status(c) == FilingStatus::Mfj,
                &tier1,
                &mfj_tier2,
                &other_tier2,
            );
            Value::Rate(Rate::new(er.num, er.den))
        },
    )?;

    // Line 9a: Multiply line 6 by decimal amount on line 8
    money(
        g,
        "us.f2441.l9a",
        "Tentative credit",
        "line 6 * line 8 (rounded to whole dollars)",
        C,
        &["us.f2441.l6", "us.f2441.l8"],
        |c| {
            let l6 = c.get_money("us.f2441.l6");
            let l8 = c.get("us.f2441.l8").as_rate().unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f2441_tentative_credit(l6.cents(), to_exact(l8)))
        },
    )?;

    // Line 9b: Worksheet A (prior year expenses paid in 2026; unsupported if > 0)
    money(
        g,
        "us.f2441.l9b",
        "Worksheet A: prior year expenses paid in 2026",
        "Worksheet A credit (unsupported if reported)",
        C,
        &["us.f2441.prior_year_expenses_paid_2026"],
        |c| {
            let m = c.get_money("us.f2441.prior_year_expenses_paid_2026");
            if m > Money::ZERO {
                unsupported(c, "us.f2441.prior_year_expenses_paid_2026", C);
            }
            m
        },
    )?;

    // Line 9c: Add lines 9a and 9b
    sum(
        g,
        "us.f2441.l9c",
        "Total tentative credit",
        "Line 9a + line 9b",
        C,
        &["us.f2441.l9a", "us.f2441.l9b"],
    )?;

    // Line 10: Credit Limit Worksheet = max(0, Form 1040 line 18 - (Sch 3 lines 1 + 6l))
    money(
        g,
        "us.f2441.l10",
        "Credit liability limit",
        "Credit Limit Worksheet: max(0, Form 1040 line 18 - Sch 3 lines 1 and 6l)",
        C,
        &["us.f1040.l18", "us.sch3.l1", "us.sch3.l6l"],
        |c| {
            Money::from_cents(compute_f2441_liability_limit(
                c.get_money("us.f1040.l18").cents(),
                c.get_money("us.sch3.l1").cents(),
                c.get_money("us.sch3.l6l").cents(),
            ))
        },
    )?;

    // Line 11: Credit for child and dependent care expenses (feeds Schedule 3 line 2)
    money(
        g,
        "us.f2441.l11",
        "Credit for child and dependent care expenses",
        "min(line 9c, line 10)",
        C,
        &["us.f2441.l9c", "us.f2441.l10"],
        |c| {
            Money::from_cents(compute_f2441_credit_after_limit(
                c.get_money("us.f2441.l9c").cents(),
                c.get_money("us.f2441.l10").cents(),
            ))
        },
    )?;

    Ok(())
}

fn register_inputs(g: &mut Graph) {
    let inputs = [
        (
            "us.dcare.qualifying_persons_count",
            "Number of qualifying persons",
        ),
        (
            "us.dcare.expenses_paid_2026",
            "Qualifying care expenses paid in 2026",
        ),
        (
            "us.dcare.expenses_incurred_2026",
            "Qualifying care expenses incurred in 2026",
        ),
        ("us.dcare.provider_count", "Number of care providers"),
        (
            "us.dcare.grace_period_used",
            "2025 FSA grace-period carryover used in 2026",
        ),
        (
            "us.dcare.forfeited_or_carried",
            "Dependent care benefits forfeited or carried to 2027",
        ),
        (
            "us.dcare.self_employed_benefits",
            "Self-employed dependent care benefits",
        ),
        ("us.dcare.plan_max", "Employer dependent care plan maximum"),
        (
            "us.taxpayer.dcare.benefits_in_box1",
            "Taxpayer W-2 box 10 benefits already in box 1",
        ),
        (
            "us.spouse.dcare.benefits_in_box1",
            "Spouse W-2 box 10 benefits already in box 1",
        ),
        (
            "us.spouse.dcare.earned_income",
            "Spouse earned income for MFS Form 2441",
        ),
        (
            "us.taxpayer.dcare.taxable_benefits",
            "Taxpayer share of Form 2441 line 26 taxable benefits",
        ),
        (
            "us.spouse.dcare.taxable_benefits",
            "Spouse share of Form 2441 line 26 taxable benefits",
        ),
        (
            "us.taxpayer.dcare.student_disabled_months",
            "Months taxpayer was full-time student or disabled",
        ),
        (
            "us.spouse.dcare.student_disabled_months",
            "Months spouse was full-time student or disabled",
        ),
        (
            "us.mfs.lived_apart_last_6_months",
            "MFS: lived apart from spouse during last 6 months",
        ),
        (
            "us.mfs.home_of_qp_over_half_year",
            "MFS: home was qualifying person's main home over half of year",
        ),
        (
            "us.mfs.paid_over_half_home_cost",
            "MFS: paid over half the cost of keeping up the home",
        ),
        (
            "us.dcare.qualifying_persons_confirmed",
            "Confirm qualifying persons meet Form 2441 rules",
        ),
        (
            "us.dcare.providers_eligible_confirmed",
            "Confirm care providers meet Form 2441 rules",
        ),
        (
            "us.dcare.work_related_confirmed",
            "Confirm expenses were work-related",
        ),
        (
            "us.f2441.prior_year_expenses_paid_2026",
            "2025 care expenses paid in 2026 (Worksheet A)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }
    for i in 0..3 {
        g.register_input(
            format!("us.dcare.qp.{i}.expenses_paid_2026"),
            "Qualifying person 2026 care expenses paid",
        );
        g.register_input(
            format!("us.dcare.qp.{i}.over12_disabled"),
            "Qualifying person age 13+ permanently disabled",
        );
        g.register_input(
            format!("us.dcare.provider.{i}.amount_paid"),
            "Amount paid to care provider",
        );
        g.register_input(
            format!("us.dcare.provider.{i}.household_employee"),
            "Provider was a household employee",
        );
    }
    for person in ["taxpayer", "spouse"] {
        for m in 1..=12 {
            g.register_input(
                format!("us.{person}.dcare.month.{m}.earned_income"),
                "Monthly earned income for Form 2441",
            );
            g.register_input(
                format!("us.{person}.dcare.month.{m}.student_or_disabled"),
                "Student or disabled during month",
            );
        }
    }
}

fn is_considered_unmarried(c: &EvalContext) -> bool {
    c.get_bool("us.f2441.box_a")
}

fn expenses_paid_total(c: &EvalContext) -> Money {
    if let Some(m) = c.get("us.dcare.expenses_paid_2026").as_money() {
        return m;
    }
    (0..3)
        .map(|i| c.get_money(&format!("us.dcare.qp.{i}.expenses_paid_2026")))
        .sum()
}

fn qualifying_person_count(c: &EvalContext) -> i64 {
    if let Some(n) = c.get("us.dcare.qualifying_persons_count").as_integer() {
        return n;
    }
    let claimed = !expenses_paid_total(c).is_zero()
        || !c.get_money("us.dcare.expenses_incurred_2026").is_zero()
        || !c.sum_money("us.w2.*.box10").is_zero();
    if claimed {
        c.emit_error(
            "Enter how many qualifying persons you paid care for in 2026",
            vec!["us.dcare.qualifying_persons_count".into()],
            Some(C.into()),
        );
    }
    0
}

fn months(c: &EvalContext, person: &str) -> i64 {
    c.get_integer(&format!("us.{person}.dcare.student_disabled_months"))
}

fn has_monthly_data(c: &EvalContext, person: &str) -> bool {
    (1..=12).any(|m| {
        !c.get(&format!("us.{person}.dcare.month.{m}.earned_income"))
            .is_absent()
            || c.get_bool(&format!("us.{person}.dcare.month.{m}.student_or_disabled"))
    })
}

fn monthly_earned_income(c: &EvalContext, person: &str, deemed_monthly: Money) -> Money {
    let other = if person == "taxpayer" {
        "spouse"
    } else {
        "taxpayer"
    };
    let is_mfj = status(c) == FilingStatus::Mfj;
    let mut months = [F2441MonthInput {
        actual_cents: 0,
        is_student_or_disabled: false,
        other_actual_cents: 0,
        other_student_or_disabled: false,
    }; 12];

    for (idx, slot) in months.iter_mut().enumerate() {
        let m = idx + 1;
        *slot = F2441MonthInput {
            actual_cents: c
                .get_money(&format!("us.{person}.dcare.month.{m}.earned_income"))
                .cents(),
            is_student_or_disabled: c
                .get_bool(&format!("us.{person}.dcare.month.{m}.student_or_disabled")),
            other_actual_cents: c
                .get_money(&format!("us.{other}.dcare.month.{m}.earned_income"))
                .cents(),
            other_student_or_disabled: c
                .get_bool(&format!("us.{other}.dcare.month.{m}.student_or_disabled")),
        };
    }

    Money::from_cents(compute_f2441_monthly_earned_income(
        &months,
        is_mfj,
        person == "taxpayer",
        deemed_monthly.cents(),
    ))
}

fn compute_earned_income(c: &EvalContext, person: &str, exclude_benefits: bool) -> Money {
    let mut taxable_benefit = Money::ZERO;
    if !exclude_benefits && !c.get_money("us.f2441.l26").is_zero() {
        let l26 = c.get_money("us.f2441.l26");
        let tp_alloc = c.get("us.taxpayer.dcare.taxable_benefits").as_money();
        let sp_alloc = c.get("us.spouse.dcare.taxable_benefits").as_money();
        if tp_alloc.is_some() || sp_alloc.is_some() {
            let tp_val = tp_alloc.unwrap_or(Money::ZERO);
            let sp_val = sp_alloc.unwrap_or(Money::ZERO);
            if tp_val < Money::ZERO || sp_val < Money::ZERO || (tp_val + sp_val != l26) {
                c.emit_error(
                    format!(
                        "The sum of taxpayer ({tp_val}) and spouse ({sp_val}) taxable benefits must equal Form 2441 line 26 ({l26})"
                    ),
                    vec![
                        "us.taxpayer.dcare.taxable_benefits".into(),
                        "us.spouse.dcare.taxable_benefits".into(),
                    ],
                    Some(C.into()),
                );
            }
            taxable_benefit = if person == "taxpayer" { tp_val } else { sp_val };
        } else {
            let tp = net_benefits(c, "taxpayer");
            let sp = net_benefits(c, "spouse");
            if (tp > Money::ZERO && sp > Money::ZERO) || !c.get_money("us.f2441.l13").is_zero() {
                unsupported(c, "us.dcare.taxable_benefit_allocation", C);
            } else if (person == "spouse" && sp > Money::ZERO)
                || (person == "taxpayer" && tp > Money::ZERO)
            {
                taxable_benefit = l26;
            }
        }
    }

    let p = &Phase2Params::load().dependent_care;
    let deemed_per_month = Money::from_cents(compute_f2441_deemed_monthly_income(
        c.get_integer("us.f2441.qualifying_persons_count"),
        p.deemed_monthly_income_one.cents(),
        p.deemed_monthly_income_two_or_more.cents(),
    ));

    if has_monthly_data(c, person) {
        let monthly = monthly_earned_income(c, person, deemed_per_month);
        return monthly + taxable_benefit;
    }

    let mut total = Money::ZERO;
    let mut has_actual_earnings = false;
    for (id, val) in c.query("us.w2.*.box1") {
        let prefix = id.trim_end_matches("box1");
        let owner = c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer");
        if owner == person {
            let wages = val.as_money().unwrap_or(Money::ZERO);
            has_actual_earnings |= !wages.is_zero();
            total += wages;
        }
    }

    if !taxable_benefit.is_zero() {
        total += taxable_benefit;
        has_actual_earnings = true;
    }

    let se_profit = c.get_money(&format!("us.schc.{person}.net_profit"));
    let se_tax = c.get_money(&format!("us.schse.{person}.l12"));
    has_actual_earnings |= !se_profit.is_zero();
    total += Money::from_cents(compute_f2441_se_earned_income_adj(
        se_profit.cents(),
        se_tax.cents(),
        to_exact(Params::load().se_tax.deductible_fraction),
    ));

    let person_months = months(c, person);
    let active = !expenses_paid_total(c).is_zero()
        || !c.get_money("us.dcare.expenses_incurred_2026").is_zero()
        || !c.sum_money("us.w2.*.box10").is_zero()
        || !c.get_money("us.dcare.grace_period_used").is_zero();
    if !active {
        return total;
    }
    if !(0..=12).contains(&person_months) {
        c.emit_error(
            "Enter a month count from 0 through 12",
            vec![format!("us.{person}.dcare.student_disabled_months")],
            Some(C.into()),
        );
    }
    if person_months > 0 {
        let both_all_year_no_earnings = months(c, "taxpayer") == 12
            && months(c, "spouse") == 12
            && !has_actual_earnings
            && c.sum_money("us.w2.*.box1").is_zero();
        if both_all_year_no_earnings && person == "spouse" {
            return Money::ZERO;
        }
        if has_actual_earnings
            || (months(c, "taxpayer") > 0 && months(c, "spouse") > 0 && !both_all_year_no_earnings)
        {
            unsupported(
                c,
                "us.dcare.monthly_earned_income",
                "irs.dft.i2441.2026 p.4, If You or Your Spouse Was a Student or Disabled",
            );
        }
        total = Money::from_cents(compute_f2441_deemed_total_earned_income(
            total.cents(),
            deemed_per_month.cents(),
            person_months,
        ));
    }
    total
}

fn net_benefits(c: &EvalContext, person: &str) -> Money {
    let gross: Money = c
        .query("us.w2.*.box10")
        .into_iter()
        .filter(|(id, _)| {
            let prefix = id.trim_end_matches("box10");
            c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer") == person
        })
        .map(|(_, v)| v.as_money().unwrap_or(Money::ZERO))
        .sum();
    let id = format!("us.{person}.dcare.benefits_in_box1");
    let included = match c.get(&id).as_money() {
        Some(m) => m,
        None => {
            if gross > Money::ZERO {
                c.emit_error(
                    "Enter dependent care benefits already included in this recipient's W-2 box 1 (zero if none)",
                    vec![id.clone()],
                    Some("irs.dft.i2441.2026 p.5, Line 12".into()),
                );
            }
            Money::ZERO
        }
    };
    if included < Money::ZERO || included > gross {
        c.emit_error(
            "Benefits already in wages must be between zero and this recipient's box 10 total",
            vec![id],
            Some("irs.dft.i2441.2026 p.5, Line 12".into()),
        );
    }
    Money::from_cents(compute_f2441_net_w2_benefits(
        gross.cents(),
        included.cents(),
    ))
}

fn register_checks(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.f2441.eligibility_check",
        "Dependent care eligibility",
        "Confirm qualifying persons, eligible providers and work-related care",
        "irs.dft.i2441.2026 pp.1-4",
        &[
            "us.dcare.expenses_paid_2026",
            "us.dcare.expenses_incurred_2026",
            "us.dcare.qp.0.expenses_paid_2026",
            "us.dcare.qp.1.expenses_paid_2026",
            "us.dcare.qp.2.expenses_paid_2026",
            "us.dcare.qualifying_persons_confirmed",
            "us.dcare.providers_eligible_confirmed",
            "us.dcare.work_related_confirmed",
            "us.f1040.l1b",
            "us.f1040.l1c",
            "us.f1040.l1d",
            "us.f1040.l1f",
            "us.f1040.l1g",
            "us.f1040.l1h",
            "us.w2.*.box10",
            "us.dcare.grace_period_used",
        ],
        |c| {
            let active = !expenses_paid_total(c).is_zero()
                || !c.get_money("us.dcare.expenses_incurred_2026").is_zero();
            if active {
                for id in [
                    "us.dcare.qualifying_persons_confirmed",
                    "us.dcare.providers_eligible_confirmed",
                    "us.dcare.work_related_confirmed",
                ] {
                    require_credit_confirmation(c, id, "irs.dft.i2441.2026 pp.1-4");
                }
            }
            if active
                || !c.sum_money("us.w2.*.box10").is_zero()
                || !c.get_money("us.dcare.grace_period_used").is_zero()
            {
                for line in ["1b", "1c", "1d", "1f", "1g", "1h"] {
                    if !c.get_money(&format!("us.f1040.l{line}")).is_zero() {
                        unsupported(
                            c,
                            "us.dcare.other_earned_income",
                            "irs.dft.i2441.2026 pp.4-5, Lines 4/5 and 18/19",
                        );
                        break;
                    }
                }
            }
            Value::Bool(true)
        },
    )?;
    for i in 0..3 {
        for (suffix, input, label) in [
            (
                format!("l2.{i}.expense"),
                format!("us.dcare.qp.{i}.expenses_paid_2026"),
                "Qualifying person's care expenses",
            ),
            (
                format!("l1.{i}.amount"),
                format!("us.dcare.provider.{i}.amount_paid"),
                "Care provider amount paid",
            ),
        ] {
            let dep = input.clone();
            money(
                g,
                &format!("us.f2441.{suffix}"),
                label,
                "Amount entered for this form row",
                "irs.dft.i2441.2026 p.3, Lines 1 and 2",
                &[&dep],
                move |c| c.get_money(&input),
            )?;
        }
        for (suffix, input, invert) in [
            (
                format!("l2.{i}.disabled"),
                format!("us.dcare.qp.{i}.over12_disabled"),
                false,
            ),
            (
                format!("l1.{i}.household.yes"),
                format!("us.dcare.provider.{i}.household_employee"),
                false,
            ),
            (
                format!("l1.{i}.household.no"),
                format!("us.dcare.provider.{i}.household_employee"),
                true,
            ),
        ] {
            let dep = input.clone();
            node(
                g,
                &format!("us.f2441.{suffix}"),
                "Care row checkbox",
                "The row's answer",
                "irs.dft.i2441.2026 p.3",
                &[&dep],
                move |c| match c.get(&input).as_bool() {
                    Some(v) => Value::Bool(v != invert),
                    None => Value::Absent,
                },
            )?;
        }
    }
    for (suffix, invert) in [("yes", false), ("no", true)] {
        node(
            g,
            &format!("us.f2441.l22.{suffix}"),
            "Self-employed benefits checkbox",
            "Whether line 22 is positive",
            "irs.dft.f2441.2026 line 22",
            &["us.f2441.l22"],
            move |c| Value::Bool((c.get_money("us.f2441.l22") > Money::ZERO) != invert),
        )?;
    }
    node(
        g,
        "us.f2441.provider_count",
        "Number of care providers",
        "Number of provider rows to print",
        "irs.dft.i2441.2026 p.3, Line 1",
        &["us.dcare.provider_count"],
        |c| c.get("us.dcare.provider_count").clone(),
    )?;
    Ok(())
}
