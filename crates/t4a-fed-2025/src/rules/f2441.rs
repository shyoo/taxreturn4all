//! Form 2441: Child and Dependent Care Expenses — TY2025
//!
//! Citations: Form 2441 (2025) pp.1-2; i2441 (2025) pp.1-7; Pub 503 (2025) pp.1-13
use super::*;

const C: &str = "Form 2441 (2025) pp.1-2; i2441 (2025) pp.1-7; Pub 503 (2025) pp.1-13";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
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
        "Emits informational note if any provider is household employee",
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
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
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

    // Line 13: Carried over from 2024 and used in 2025 during grace period
    money(
        g,
        "us.f2441.l13",
        "Benefits carried over from 2024 used in grace period",
        "Grace period carryover used",
        C,
        &["us.dcare.grace_period_used"],
        |c| c.get_money("us.dcare.grace_period_used"),
    )?;

    // Line 14: Forfeited or carried forward to 2026
    money(
        g,
        "us.f2441.l14",
        "Benefits forfeited or carried forward to 2026",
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
            (c.get_money("us.f2441.l12") + c.get_money("us.f2441.l13")
                - c.get_money("us.f2441.l14"))
            .non_negative()
        },
    )?;

    // Line 16: Qualified expenses incurred in 2025 for qualifying persons
    money(
        g,
        "us.f2441.l16",
        "Qualified expenses incurred in 2025",
        "Expenses incurred in 2025 for qualifying persons, whenever paid",
        C,
        &["us.dcare.expenses_incurred_2025", "us.f2441.l15"],
        |c| match c.get("us.dcare.expenses_incurred_2025").as_money() {
            Some(m) => m,
            None => {
                if !c.get_money("us.f2441.l15").is_zero() {
                    c.emit_error(
                        "Enter the qualified care expenses you incurred in 2025, whenever paid, to figure how much of your dependent care benefits is tax-free",
                        vec!["us.dcare.expenses_incurred_2025".into()],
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
        "W-2 wages (excl. box 10), SE net profit, deemed income",
        C,
        &[
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
            "us.dcare.grace_period_used",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.spouse.dcare.student_disabled_months",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schse.taxpayer.l3",
            "us.schse.taxpayer.l13",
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
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
            "us.dcare.grace_period_used",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.filing_status",
            "us.f2441.l18",
            "us.f2441.l15",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.schse.spouse.l3",
            "us.schse.spouse.l13",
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
            // i2441 (2025) p.5, line 19: a spouse not on this return reports their own
            // earned income, which this return cannot see.
            FilingStatus::Mfs if !is_considered_unmarried(c) => {
                match c.get("us.spouse.dcare.earned_income").as_money() {
                    Some(m) => m,
                    None => {
                        if !c.get_money("us.f2441.l15").is_zero() {
                            c.emit_error(
                                "Enter your spouse's 2025 earned income to figure the dependent care benefit exclusion",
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
            c.get_money("us.f2441.l17")
                .min(c.get_money("us.f2441.l18"))
                .min(c.get_money("us.f2441.l19"))
                .non_negative()
        },
    )?;

    // Line 21: $5,000 ($2,500 MFS if required to enter spouse earned income on line 19), capped at plan max
    money(
        g,
        "us.f2441.l21",
        "Statutory plan limit",
        "$5,000 ($2,500 MFS unless considered unmarried), capped at plan maximum",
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
            let p = Params::load();
            let limit = if status(c) == FilingStatus::Mfs && !is_considered_unmarried(c) {
                *p.dependent_care.benefit_exclusion.get(FilingStatus::Mfs)
            } else {
                *p.dependent_care.benefit_exclusion.get(FilingStatus::Single)
            };
            if let Some(plan_max) = c.get("us.dcare.plan_max").as_money() {
                limit.min(plan_max)
            } else {
                limit
            }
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
        |c| (c.get_money("us.f2441.l15") - c.get_money("us.f2441.l22")).non_negative(),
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
            c.get_money("us.f2441.l20")
                .min(c.get_money("us.f2441.l21"))
                .min(c.get_money("us.f2441.l22"))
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
            let min_20_21 = c.get_money("us.f2441.l20").min(c.get_money("us.f2441.l21"));
            if c.get_money("us.f2441.l22").is_zero() {
                min_20_21
            } else {
                (min_20_21 - c.get_money("us.f2441.l24")).non_negative()
            }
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
        |c| (c.get_money("us.f2441.l23") - c.get_money("us.f2441.l25")).non_negative(),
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
            let p = Params::load();
            let count = c.get_integer("us.f2441.qualifying_persons_count");
            if count >= 2 {
                p.dependent_care.expense_limit_two_or_more
            } else if count == 1 {
                p.dependent_care.expense_limit_one
            } else {
                Money::ZERO
            }
        },
    )?;

    // Line 28: Add lines 24 and 25
    sum(
        g,
        "us.f2441.l28",
        "Deducted and excluded benefits",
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
        |c| (c.get_money("us.f2441.l27") - c.get_money("us.f2441.l28")).non_negative(),
    )?;

    // Line 30: Qualifying care expenses incurred and paid in 2025 (net of line 28 benefits)
    money(
        g,
        "us.f2441.l30",
        "Qualified expenses paid in 2025 (net of benefits)",
        "Sum of line 2(d) qualifying expenses excluding line 28 benefits",
        C,
        &["us.dcare.expenses_paid_2025"],
        |c| c.get_money("us.dcare.expenses_paid_2025"),
    )?;

    // Line 31: Smaller of line 29 or line 30 (feeds Part II line 3 and CA FTB 3506 line 32)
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
            if c.get_money("us.f2441.l27") <= c.get_money("us.f2441.l28") {
                Money::ZERO
            } else {
                c.get_money("us.f2441.l29").min(c.get_money("us.f2441.l30"))
            }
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
            if c.get_money("us.f2441.l12") > Money::ZERO
                || c.get_money("us.f2441.l13") > Money::ZERO
            {
                c.get_money("us.f2441.l31")
            } else {
                c.get_money("us.f2441.l30").min(c.get_money("us.f2441.l27"))
            }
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
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
            "us.dcare.grace_period_used",
            "us.spouse.dcare.student_disabled_months",
            "us.w2.*.box10",
            "us.taxpayer.dcare.benefits_in_box1",
            "us.spouse.dcare.benefits_in_box1",
            "us.f2441.l13",
            "us.w2.*.box1",
            "us.w2.*.owner",
            "us.f2441.l26",
            "us.schse.taxpayer.l3",
            "us.schse.taxpayer.l13",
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
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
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
            "us.schse.spouse.l3",
            "us.schse.spouse.l13",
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
            if status(c) == FilingStatus::Mfs && !is_considered_unmarried(c) {
                return Money::ZERO;
            }
            c.get_money("us.f2441.l3")
                .min(c.get_money("us.f2441.l4"))
                .min(c.get_money("us.f2441.l5"))
                .non_negative()
        },
    )?;

    // Line 7: Form 1040 line 11a (AGI)
    sum(
        g,
        "us.f2441.l7",
        "Adjusted gross income",
        C,
        &["us.f1040.l11a"],
    )?;

    // Line 8: Decimal amount from rate table based on line 7 AGI
    node(
        g,
        "us.f2441.l8",
        "Credit decimal rate",
        "Rate table lookup by Form 1040 line 11a AGI",
        C,
        &["us.f2441.l7"],
        |c| {
            let agi = c.get_money("us.f2441.l7");
            let p = Params::load();
            let rate = p.dependent_care.rate_for(agi);
            Value::Rate(rate)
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
            l6.mul_rate_dollars(l8)
        },
    )?;

    // Line 9b: Worksheet A (prior year expenses paid in 2025; unsupported if > 0)
    money(
        g,
        "us.f2441.l9b",
        "Worksheet A: prior year expenses paid in 2025",
        "Worksheet A credit (unsupported if reported)",
        C,
        &["us.f2441.prior_year_expenses_paid_2025"],
        |c| {
            let m = c.get_money("us.f2441.prior_year_expenses_paid_2025");
            if m > Money::ZERO {
                unsupported(c, "us.f2441.prior_year_expenses_paid_2025", C);
            }
            m
        },
    )?;

    // Line 9c: Add lines 9a and 9b
    sum(
        g,
        "us.f2441.l9c",
        "Total tentative credit",
        C,
        &["us.f2441.l9a", "us.f2441.l9b"],
    )?;

    // Line 10: Credit Limit Worksheet
    // Line 1: Form 1040 line 18
    // Line 2: Schedule 3 lines 1 and 6l
    // Line 3: Line 1 - line 2
    money(
        g,
        "us.f2441.l10",
        "Credit liability limit",
        "Credit Limit Worksheet: max(0, Form 1040 line 18 - Sch 3 lines 1 and 6l)",
        C,
        &["us.f1040.l18", "us.sch3.l1", "us.sch3.l6l"],
        |c| {
            let tax = c.get_money("us.f1040.l18");
            let prior_credits = c.get_money("us.sch3.l1") + c.get_money("us.sch3.l6l");
            (tax - prior_credits).non_negative()
        },
    )?;

    // Line 11: Credit for child and dependent care expenses (smaller of line 9c or line 10)
    // Feeds Schedule 3 line 2
    money(
        g,
        "us.f2441.l11",
        "Credit for child and dependent care expenses",
        "min(line 9c, line 10)",
        C,
        &["us.f2441.l9c", "us.f2441.l10"],
        |c| c.get_money("us.f2441.l9c").min(c.get_money("us.f2441.l10")),
    )?;

    Ok(())
}

fn is_considered_unmarried(c: &EvalContext) -> bool {
    c.get_bool("us.f2441.box_a")
}

/// Form 2441 line 2 lists each qualifying person; the count sets the $3,000/$6,000 limit
/// (i2441 (2025) p.3) and the $250/$500 deemed income. It is asked whenever there is
/// anything to claim, never assumed.
fn qualifying_person_count(c: &EvalContext) -> i64 {
    if let Some(n) = c.get("us.dcare.qualifying_persons_count").as_integer() {
        return n;
    }
    let claimed = !c.get_money("us.dcare.expenses_paid_2025").is_zero()
        || !c.get_money("us.dcare.expenses_incurred_2025").is_zero()
        || !c.sum_money("us.w2.*.box10").is_zero();
    if claimed {
        c.emit_error(
            "Enter how many qualifying persons you paid care for in 2025",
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
    let mut total = Money::ZERO;

    for m in 1..=12 {
        let actual = c.get_money(&format!("us.{person}.dcare.month.{m}.earned_income"));
        let is_sd = c.get_bool(&format!("us.{person}.dcare.month.{m}.student_or_disabled"));

        if !is_sd {
            total += actual;
        } else {
            let other_sd =
                is_mfj && c.get_bool(&format!("us.{other}.dcare.month.{m}.student_or_disabled"));
            let qualifies_for_deemed = if other_sd {
                let other_actual =
                    c.get_money(&format!("us.{other}.dcare.month.{m}.earned_income"));
                // i2441 (2025) p.4: if both spouses are student/disabled in the same month,
                // deemed income applies to only one spouse for that month.
                // Apply deemed income to the spouse with lower actual earnings; if equal, taxpayer.
                if actual < other_actual {
                    true
                } else if actual > other_actual {
                    false
                } else {
                    person == "taxpayer"
                }
            } else {
                true
            };

            if qualifies_for_deemed {
                total += actual.max(deemed_monthly);
            } else {
                total += actual;
            }
        }
    }
    total
}

/// i2441 (2025) pp.3-5, lines 4-5 and 18-19: wages plus Schedule SE line 3 less that
/// person's Schedule 1 line 15 deduction, at least the deemed $250/$500 a month for a
/// student or disabled person.
fn compute_earned_income(c: &EvalContext, person: &str, exclude_benefits: bool) -> Money {
    let mut taxable_benefit = Money::ZERO;
    // Line 26 taxable benefits are part of Form 1040 line 1z for lines 4/5, not 18/19.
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
            // i2441 pp.4-5: use each recipient's wages. Combined plans or a
            // carryover with no identifiable recipient require allocation we do not collect.
            if (tp > Money::ZERO && sp > Money::ZERO) || !c.get_money("us.f2441.l13").is_zero() {
                unsupported(c, "us.dcare.taxable_benefit_allocation", C);
            } else if (person == "spouse" && sp > Money::ZERO)
                || (person == "taxpayer" && tp > Money::ZERO)
            {
                taxable_benefit = l26;
            }
        }
    }

    let p = Params::load();
    let deemed_per_month = if c.get_integer("us.f2441.qualifying_persons_count") >= 2 {
        p.dependent_care.deemed_monthly_income_two_or_more
    } else {
        p.dependent_care.deemed_monthly_income_one
    };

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

    // i2441 (2025) p.4: a self-employment loss reduces wages for this limit.
    has_actual_earnings |= !c.get_money(&format!("us.schse.{person}.l3")).is_zero();
    total += c.get_money(&format!("us.schse.{person}.l3"))
        - c.get_money(&format!("us.schse.{person}.l13"));

    let person_months = months(c, person);
    let active = !c.get_money("us.dcare.expenses_paid_2025").is_zero()
        || !c.get_money("us.dcare.expenses_incurred_2025").is_zero()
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
        // Pub 503 (2025) p.12 Example 2 is fully determined: both spouses
        // qualify all year and have no actual earnings, so only one gets deemed income.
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
            // A count cannot establish actual earnings or overlap month by month.
            unsupported(
                c,
                "us.dcare.monthly_earned_income",
                "i2441 (2025) p.4, If You or Your Spouse Was a Student or Disabled",
            );
        }
        total = total.max(times(deemed_per_month, person_months.clamp(0, 12)));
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
                c.emit_error("Enter dependent care benefits already included in this recipient's W-2 box 1 (zero if none)", vec![id.clone()], Some("i2441 (2025) p.5, Line 12".into()));
            }
            Money::ZERO
        }
    };
    if included < Money::ZERO || included > gross {
        c.emit_error(
            "Benefits already in wages must be between zero and this recipient's box 10 total",
            vec![id],
            Some("i2441 (2025) p.5, Line 12".into()),
        );
    }
    (gross - included).non_negative()
}

fn register_checks(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.f2441.eligibility_check",
        "Dependent care eligibility",
        "Confirm qualifying persons, eligible providers and work-related care",
        "i2441 (2025) pp.1-4",
        &[
            "us.dcare.expenses_paid_2025",
            "us.dcare.expenses_incurred_2025",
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
            let active = !c.get_money("us.dcare.expenses_paid_2025").is_zero()
                || !c.get_money("us.dcare.expenses_incurred_2025").is_zero();
            if active {
                for id in [
                    "us.dcare.qualifying_persons_confirmed",
                    "us.dcare.providers_eligible_confirmed",
                    "us.dcare.work_related_confirmed",
                ] {
                    require_credit_confirmation(c, id, "i2441 (2025) pp.1-4");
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
                            "i2441 (2025) pp.4-5, Lines 4/5 and 18/19",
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
                format!("us.dcare.qp.{i}.expenses_paid_2025"),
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
                "i2441 (2025) p.3, Lines 1 and 2",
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
                "i2441 (2025) p.3",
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
            "Form 2441 (2025) line 22",
            &["us.f2441.l22"],
            move |c| Value::Bool((c.get_money("us.f2441.l22") > Money::ZERO) != invert),
        )?;
    }
    node(
        g,
        "us.f2441.provider_count",
        "Number of care providers",
        "Number of provider rows to print",
        "i2441 (2025) p.3, Line 1",
        &["us.dcare.provider_count"],
        |c| c.get("us.dcare.provider_count").clone(),
    )?;
    Ok(())
}
