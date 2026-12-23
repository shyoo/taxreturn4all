//! California Form FTB 3506 — Child and Dependent Care Expenses Credit (2026).
//!
//! Uses unindexed statutory R&TC § 17052.6 AGI thresholds ($100,000 cap, expense limits $3,000/$6,000,
//! and Line 7 / Line 9 percentage tables). FTB 3514 (CalEITC/YCTC/FYTC) and FTB 5805 remain
//! Unsupported in `rules.rs` pending late-December 2026 indexed tables.
use crate::rules::{money, status, sum};
use crate::{FilingStatus, Params};
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CARE: &str =
    "ftb.f3506.2025; R&TC § 17052.6 (statutory unindexed dependent care limits and tables)";

fn unsupported(c: &EvalContext, message: &str, id: &str, citation: &str) {
    c.emit_unsupported(message, vec![id.into()], Some(citation.into()));
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_care(g)
}

fn register_care(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f3506.l4",
        "Taxpayer earned income",
        "Explicit taxpayer earned income, including zero",
        CARE,
        &["ca.taxpayer.earned_income", "ca.ftb3506.qualified_expenses"],
        |c| {
            if c.get_money("ca.ftb3506.qualified_expenses") > Money::ZERO
                && c.get("ca.taxpayer.earned_income").is_absent()
            {
                unsupported(
                    c,
                    "Care credit requires explicit taxpayer earned income, including zero",
                    "ca.taxpayer.earned_income",
                    CARE,
                );
            }
            c.get_money("ca.taxpayer.earned_income")
        },
    )?;
    money(
        g,
        "ca.f3506.l5",
        "Spouse earned income",
        "Joint spouse income; otherwise line 4",
        CARE,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.earned_income",
            "ca.f3506.l4",
            "ca.ftb3506.qualified_expenses",
        ],
        |c| {
            if status(c) == FilingStatus::Mfj {
                if c.get_money("ca.ftb3506.qualified_expenses") > Money::ZERO
                    && c.get("ca.spouse.earned_income").is_absent()
                {
                    unsupported(
                        c,
                        "Joint care credit requires explicit spouse earned income, including zero",
                        "ca.spouse.earned_income",
                        CARE,
                    );
                }
                c.get_money("ca.spouse.earned_income")
            } else {
                c.get_money("ca.f3506.l4")
            }
        },
    )?;
    register_care_benefits(g)?;
    money(
        g,
        "ca.f3506.l3",
        "Eligible care expenses",
        "Expense limit; dependent benefits require Part IV line 33",
        CARE,
        &[
            "ca.ftb3506.qualifying_persons_count",
            "ca.ftb3506.qualified_expenses",
            "ca.ftb3506.dependent_care_benefits",
            "us.w2.*.box10",
            "ca.ftb3506.benefits_calculation_confirmed",
            "us.f2441.l31",
            "ca.f3506.l4",
            "ca.f3506.l5",
            "ca.f3506.l33",
            "ca.f3506.l13",
        ],
        |c| {
            let n = c.get_integer("ca.ftb3506.qualifying_persons_count");
            if c.get_money("ca.ftb3506.qualified_expenses") > Money::ZERO
                && c.get("ca.ftb3506.qualifying_persons_count").is_absent()
            {
                unsupported(
                    c,
                    "Care credit requires explicit qualifying-person count",
                    "ca.ftb3506.qualifying_persons_count",
                    CARE,
                );
            }
            if n <= 0 {
                return Money::ZERO;
            }
            let p = &Params::load().dependent_care;
            let limit = if n == 1 {
                p.expense_limit_one
            } else {
                p.expense_limit_two_or_more
            };
            let expenses = c.get_money("ca.ftb3506.qualified_expenses").non_negative();
            let benefits = c.get_money("ca.f3506.l13");
            if benefits.is_zero() {
                return expenses.min(limit);
            }
            if !c.get_bool("ca.ftb3506.benefits_calculation_confirmed") {
                unsupported(
                    c,
                    "Dependent care benefits need Part IV exclusion/plan/carryover confirmation",
                    "ca.ftb3506.dependent_care_benefits",
                    CARE,
                );
                return Money::ZERO;
            }
            c.get_money("ca.f3506.l33")
        },
    )?;
    money(
        g,
        "ca.f3506.l6",
        "Care expense earned-income limit",
        "Smallest of lines 3, 4, 5",
        CARE,
        &["ca.f3506.l3", "ca.f3506.l4", "ca.f3506.l5"],
        |c| {
            c.get_money("ca.f3506.l3")
                .min(c.get_money("ca.f3506.l4"))
                .min(c.get_money("ca.f3506.l5"))
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.f3506.l8",
        "Federal percentage of care expense",
        "Line 6 × line 7 AGI-table rate",
        CARE,
        &["ca.f3506.l6", "ca.f540.l13"],
        |c| {
            let p = &Params::load().dependent_care;
            c.get_money("ca.f3506.l6").mul_rate(
                p.line7_rate(c.get_money("ca.f540.l13"))
                    .unwrap_or(Rate::ZERO),
            )
        },
    )?;
    money(
        g,
        "ca.f3506.l10",
        "California care credit",
        "Line 8 × line 9 AGI-table rate; eligibility confirmed",
        CARE,
        &[
            "ca.f3506.l8",
            "ca.f540.l13",
            "ca.ftb3506.eligibility_confirmed",
            "ca.ftb3506.qualified_expenses",
        ],
        |c| {
            if !c.get_bool("ca.ftb3506.eligibility_confirmed") {
                if c.get_money("ca.ftb3506.qualified_expenses") > Money::ZERO {
                    unsupported(
                        c,
                        "Confirm FTB 3506 qualifying person, work-related California care, provider and filing-status requirements",
                        "ca.ftb3506.eligibility_confirmed",
                        CARE,
                    );
                }
                return Money::ZERO;
            }
            c.get_money("ca.f3506.l8").mul_rate(
                Params::load()
                    .dependent_care
                    .line9_rate(c.get_money("ca.f540.l13"))
                    .unwrap_or(Rate::ZERO),
            )
        },
    )?;
    money(
        g,
        "ca.f3506.l12",
        "Child and dependent care credit",
        "Line 10; prior-year expenses unsupported",
        CARE,
        &["ca.f3506.l10", "ca.ftb3506.prior_year_expenses"],
        |c| {
            if c.get_money("ca.ftb3506.prior_year_expenses") != Money::ZERO {
                unsupported(
                    c,
                    "Prior-year dependent care expenses require the prior-year worksheet",
                    "ca.ftb3506.prior_year_expenses",
                    CARE,
                );
            }
            let credit = c.get_money("ca.f3506.l10");
            if credit > Money::ZERO {
                c.emit_info(
                    "Form FTB 3506 uses statutory R&TC § 17052.6 rates and line mapping from 2025 FTB 3506 pending 2026 FTB 3506 release.",
                    vec!["ca.f3506.l12".into()],
                    Some(CARE.into()),
                );
            }
            credit
        },
    )
}

/// FTB 3506 Side 2, Part IV, in the confirmed employer-benefits case.
fn register_care_benefits(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f3506.l13",
        "Employer dependent care benefits",
        "Normalized excluded benefits or W-2 box 10",
        CARE,
        &["ca.ftb3506.dependent_care_benefits", "us.w2.*.box10"],
        |c| {
            c.get("ca.ftb3506.dependent_care_benefits")
                .as_money()
                .unwrap_or_else(|| c.sum_money("us.w2.*.box10"))
        },
    )?;
    for (line, input, label) in [
        (
            14,
            "ca.ftb3506.benefits_carryover",
            "Benefits carried from prior year",
        ),
        (
            15,
            "ca.ftb3506.benefits_forfeited",
            "Benefits forfeited or carried forward",
        ),
        (
            23,
            "ca.ftb3506.self_employed_benefits",
            "Self-employed dependent care benefits",
        ),
    ] {
        money(
            g,
            &format!("ca.f3506.l{line}"),
            label,
            "Unsupported complex benefit input",
            CARE,
            &[input],
            move |c| {
                if !c.get_money(input).is_zero() {
                    unsupported(
                        c,
                        "Carryover, forfeiture, and self-employed benefits require unsupported Part IV treatment",
                        input,
                        CARE,
                    );
                }
                Money::ZERO
            },
        )?;
    }
    sum(
        g,
        "ca.f3506.l16",
        "Benefits available",
        CARE,
        &["ca.f3506.l13", "ca.f3506.l14"],
    )?;
    sum(
        g,
        "ca.f3506.l17",
        "Qualified expenses incurred",
        CARE,
        &["ca.ftb3506.qualified_expenses"],
    )?;
    money(
        g,
        "ca.f3506.l18",
        "Expenses capped by benefits",
        "Smaller of lines 16 and 17",
        CARE,
        &["ca.f3506.l16", "ca.f3506.l17"],
        |c| c.get_money("ca.f3506.l16").min(c.get_money("ca.f3506.l17")),
    )?;
    sum(
        g,
        "ca.f3506.l19",
        "Taxpayer earned income for benefits",
        CARE,
        &["ca.f3506.l4"],
    )?;
    sum(
        g,
        "ca.f3506.l20",
        "Spouse earned income for benefits",
        CARE,
        &["ca.f3506.l5"],
    )?;
    money(
        g,
        "ca.f3506.l21",
        "Earned-income benefit limit",
        "Smallest of lines 18, 19, 20",
        CARE,
        &["ca.f3506.l18", "ca.f3506.l19", "ca.f3506.l20"],
        |c| {
            c.get_money("ca.f3506.l18")
                .min(c.get_money("ca.f3506.l19"))
                .min(c.get_money("ca.f3506.l20"))
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.f3506.l22",
        "Dependent care plan exclusion limit",
        "Statutory employer-plan limit; reduced-plan/MFS cases unsupported",
        CARE,
        &[
            "ca.f3506.l13",
            "ca.ftb3506.reduced_plan_limit",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            if c.get_money("ca.f3506.l13") > Money::ZERO
                && (status(c) == FilingStatus::Mfs || c.get_bool("ca.ftb3506.reduced_plan_limit"))
            {
                unsupported(
                    c,
                    "MFS or reduced-plan exclusion requires unsupported Part IV limit calculation",
                    "ca.f3506.l22",
                    CARE,
                );
                return Money::ZERO;
            }
            Params::load().dependent_care.benefit_exclusion_limit
        },
    )?;
    sum(
        g,
        "ca.f3506.l24",
        "Employer benefits before exclusion",
        CARE,
        &["ca.f3506.l16"],
    )?;
    money(
        g,
        "ca.f3506.l25",
        "Deductible self-employed benefits",
        "Zero in supported employer-benefit case",
        CARE,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "ca.f3506.l26",
        "Excluded employer benefits",
        "Smaller of lines 21 and 22; deductible benefits zero",
        CARE,
        &["ca.f3506.l21", "ca.f3506.l22"],
        |c| {
            c.get_money("ca.f3506.l21")
                .min(c.get_money("ca.f3506.l22"))
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.f3506.l27",
        "Taxable benefits",
        "max(0, line 24 - line 26)",
        CARE,
        &["ca.f3506.l24", "ca.f3506.l26"],
        |c| (c.get_money("ca.f3506.l24") - c.get_money("ca.f3506.l26")).non_negative(),
    )?;
    money(
        g,
        "ca.f3506.l28",
        "Qualified-person expense limit",
        "One-person or two-or-more-person limit",
        CARE,
        &["ca.ftb3506.qualifying_persons_count"],
        |c| {
            let p = &Params::load().dependent_care;
            match c.get_integer("ca.ftb3506.qualifying_persons_count") {
                n if n <= 0 => Money::ZERO,
                1 => p.expense_limit_one,
                _ => p.expense_limit_two_or_more,
            }
        },
    )?;
    sum(
        g,
        "ca.f3506.l29",
        "Deducted and excluded benefits",
        CARE,
        &["ca.f3506.l25", "ca.f3506.l26"],
    )?;
    money(
        g,
        "ca.f3506.l30",
        "Remaining expense limit",
        "max(0, line 28 - line 29)",
        CARE,
        &["ca.f3506.l28", "ca.f3506.l29"],
        |c| (c.get_money("ca.f3506.l28") - c.get_money("ca.f3506.l29")).non_negative(),
    )?;
    sum(
        g,
        "ca.f3506.l31",
        "Qualified California expenses paid",
        CARE,
        &["ca.ftb3506.qualified_expenses"],
    )?;
    money(
        g,
        "ca.f3506.l32",
        "Federal benefit-adjusted expenses",
        "Federal Form 2441 Part III line 31",
        CARE,
        &[
            "us.f2441.l31",
            "ca.f3506.l13",
            "ca.f3506.l30",
            "ca.ftb3506.benefits_calculation_confirmed",
        ],
        |c| {
            if c.get_money("ca.f3506.l13") > Money::ZERO
                && c.get_money("ca.f3506.l30") > Money::ZERO
                && c.get_bool("ca.ftb3506.benefits_calculation_confirmed")
                && c.get("us.f2441.l31").is_absent()
            {
                unsupported(
                    c,
                    "Dependent care benefits require federal Form 2441 Part III line 31",
                    "us.f2441.l31",
                    CARE,
                );
            }
            c.get_money("us.f2441.l31")
        },
    )?;
    money(
        g,
        "ca.f3506.l33",
        "Benefits-adjusted California care expenses",
        "Smallest of lines 30, 31, 32; unsupported complex inputs excluded",
        CARE,
        &[
            "ca.f3506.l30",
            "ca.f3506.l31",
            "ca.f3506.l32",
            "ca.ftb3506.benefits_carryover",
            "ca.ftb3506.benefits_forfeited",
            "ca.ftb3506.self_employed_benefits",
            "ca.ftb3506.reduced_plan_limit",
        ],
        |c| {
            if [
                "ca.ftb3506.benefits_carryover",
                "ca.ftb3506.benefits_forfeited",
                "ca.ftb3506.self_employed_benefits",
            ]
            .iter()
            .any(|id| !c.get_money(id).is_zero())
                || c.get_bool("ca.ftb3506.reduced_plan_limit")
            {
                return Money::ZERO;
            }
            c.get_money("ca.f3506.l30")
                .min(c.get_money("ca.f3506.l31"))
                .min(c.get_money("ca.f3506.l32"))
                .non_negative()
        },
    )
}

/// Registers FTB 3506 Child and Dependent Care Expenses Credit interview questions.
pub fn interview(registry: &mut InterviewRegistry) {
    for (id, kind, label) in [
        (
            "ca.ftb3506.qualifying_persons_count",
            QuestionKind::Count,
            "FTB 3506: number of qualifying persons for dependent care",
        ),
        (
            "ca.ftb3506.qualified_expenses",
            QuestionKind::Money,
            "FTB 3506: qualified California child/dependent care expenses paid",
        ),
        (
            "ca.taxpayer.earned_income",
            QuestionKind::Money,
            "FTB 3506 line 4: taxpayer California earned income",
        ),
        (
            "ca.spouse.earned_income",
            QuestionKind::Money,
            "FTB 3506 line 5: spouse California earned income (MFJ)",
        ),
        (
            "ca.ftb3506.eligibility_confirmed",
            QuestionKind::Bool,
            "Confirm FTB 3506 qualifying person, work-related California care, and provider requirements",
        ),
        (
            "ca.ftb3506.dependent_care_benefits",
            QuestionKind::Money,
            "FTB 3506 Part IV: employer dependent care benefits (optional override of W-2 Box 10)",
        ),
        (
            "ca.ftb3506.benefits_calculation_confirmed",
            QuestionKind::Bool,
            "Confirm FTB 3506 Part IV dependent care benefits exclusion and limits",
        ),
    ] {
        registry
            .register_question(QuestionDef::new(id, kind, "california", label).with_citation(CARE));
    }
}
