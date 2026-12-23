//! Verified TY2025 resident credit and estimated-tax worksheets.
use crate::rules::{money, node, status, sum};
use crate::{FilingStatus, Params};
use std::sync::OnceLock;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

const CARE: &str = "FTB 3506 (2025) Sides 1-2, lines 3-33; FTB 3506 instructions (2025), lines 3-9";
const EITC: &str = "FTB 3514 Booklet (2025) pp.4-10,22-30; FTB 3514 lines 13-39";
const PART_I: &str = "FTB 3514 (2025) Parts I-II lines 1-4; FTB 3514 Booklet (2025) pp.4-5";
const FYTC_PART: &str = "FTB 3514 (2025) Part IX line 34; FTB 3514 Booklet (2025) p.10, Step 10";
const PENALTY: &str =
    "FTB 5805 (2025) Sides 1-2; FTB 5805 instructions (2025), Part II and Short Method";

/// Published inclusive CalEITC income bands, not a reconstructed phase-in formula.
#[derive(Debug)]
struct CreditRow {
    low: Money,
    high: Money,
    credit: [Money; 4],
}

fn table() -> &'static [CreditRow] {
    static TABLE: OnceLock<Vec<CreditRow>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("../tests/data/caleitc-2025.csv")
            .lines()
            .filter(|line| line.starts_with(|c: char| c.is_ascii_digit()))
            .map(|line| {
                let n: Vec<i64> = line.split(',').map(|v| v.parse().unwrap()).collect();
                CreditRow {
                    low: Money::from_dollars(n[0]),
                    high: Money::from_dollars(n[1]),
                    credit: std::array::from_fn(|i| Money::from_dollars(n[i + 2])),
                }
            })
            .collect()
    })
}

/// FTB 3514 Booklet (2025), pp.22-30: inclusive endpoints, three-or-more column.
pub fn caleitc_table(income: Money, children: usize) -> Money {
    let income = income.round_dollars();
    table()
        .iter()
        .find(|row| row.low <= income && income <= row.high)
        .map_or(Money::ZERO, |row| row.credit[children.min(3)])
}

/// FTB 3514 (2025), lines 25-28 / 36-39: truncate both decimal steps; $1 minimum
/// for a positive result below $1. Thresholds and reduction amounts come from Params.
pub fn child_credit(
    income: Money,
    maximum: Money,
    threshold: Money,
    reduction: Money,
    complete_phaseout: Money,
) -> Money {
    if income >= complete_phaseout {
        return Money::ZERO;
    }
    let excess = (income - threshold).non_negative();
    // Line 26: excess dollars / 100, truncated to two decimals. Line 27: multiply
    // that decimal by the dollar reduction, again truncating to two decimals.
    let units_hundredths = excess.cents() / 100;
    let reduction_cents = units_hundredths * reduction.cents() / 100;
    let result = (maximum - Money::from_cents(reduction_cents)).non_negative();
    if result > Money::ZERO && result < Money::from_dollars(1) {
        Money::from_dollars(1)
    } else {
        result.round_dollars()
    }
}

fn unsupported(c: &EvalContext, message: &str, id: &str, citation: &str) {
    c.emit_unsupported(message, vec![id.into()], Some(citation.into()));
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_care(g)?;
    register_earned_credits(g)?;
    register_penalty(g)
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
            c.get_money("ca.f3506.l10")
        },
    )
}

/// FTB3506 Side 2, Part IV, in the confirmed employer-benefits case. Printed
/// lines remain explainable even when a complex input prevents the credit.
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

fn register_earned_credits(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f3514.l13",
        "California withholding wages",
        "Explicit California wages or W-2 box 16",
        EITC,
        &[
            "ca.ftb3514.w2_ca_wages",
            "us.w2.*.box16",
            "us.w2.*.box15",
            "ca.f540nr.required",
        ],
        |c| {
            if c.get_bool("ca.f540nr.required") {
                return Money::ZERO;
            }
            if let Some(wages) = c.get("ca.ftb3514.w2_ca_wages").as_money() {
                return wages;
            }
            c.query("us.w2.*.box16").iter().map(|(id, value)| {
                let state_id = id.strip_suffix("box16").unwrap().to_owned() + "box15";
                match c.get_str(&state_id) {
                    Some(state) if state.eq_ignore_ascii_case("CA") => value.as_money().unwrap_or(Money::ZERO),
                    None => {
                        unsupported(c, "W-2 box 16 requires a box 15 state or explicit normalized California wages", &state_id, EITC);
                        Money::ZERO
                    }
                    _ => Money::ZERO,
                }
            }).sum()
        },
    )?;
    sum(
        g,
        "ca.f3514.l14",
        "Excluded IHSS payments",
        EITC,
        &["ca.ftb3514.ihss_payments_excluded"],
    )?;
    sum(
        g,
        "ca.f3514.l15",
        "Ineligible wage components",
        EITC,
        &["ca.ftb3514.prison_inmate_wages"],
    )?;
    money(
        g,
        "ca.f3514.l16",
        "Net California wages",
        "max(0, line 13 - line 14 - line 15)",
        EITC,
        &["ca.f3514.l13", "ca.f3514.l14", "ca.f3514.l15"],
        |c| {
            (c.get_money("ca.f3514.l13")
                - c.get_money("ca.f3514.l14")
                - c.get_money("ca.f3514.l15"))
            .non_negative()
        },
    )?;
    sum(
        g,
        "ca.f3514.l17",
        "Elected combat pay",
        EITC,
        &["ca.ftb3514.combat_pay"],
    )?;
    sum(
        g,
        "ca.f3514.l18",
        "Worksheet 3 business income",
        EITC,
        &["ca.ftb3514.business_income"],
    )?;
    sum(
        g,
        "ca.f3514.l19",
        "California earned income",
        EITC,
        &["ca.f3514.l16", "ca.f3514.l17", "ca.f3514.l18"],
    )?;
    node(
        g,
        "ca.f3514.eligible",
        "CalEITC qualifying facts",
        "Confirmed FTB3514 Steps 1-4; investment limit; AGI and earned income bounds",
        EITC,
        &[
            "ca.ftb3514.eligibility_confirmed",
            "ca.ftb3514.opt_out",
            "ca.ftb3514.investment_income",
            "ca.f3514.l19",
            "ca.f540.l13",
            "ca.ftb3514.business_income",
            "ca.ftb3514.business_income_confirmed",
            "ca.f540nr.required",
        ],
        |c| {
            if c.get_bool("ca.f540nr.required") {
                return Value::Bool(false);
            }
            let p = &Params::load().caleitc;
            let income = c.get_money("ca.f3514.l19");
            if c.get_bool("ca.ftb3514.eligibility_confirmed")
                && !c.get_bool("ca.ftb3514.opt_out")
                && c.get("ca.ftb3514.investment_income").is_absent()
            {
                unsupported(
                    c,
                    "Claiming FTB3514 credits requires explicit Worksheet 1 investment income, including zero",
                    "ca.ftb3514.investment_income",
                    EITC,
                );
                return Value::Bool(false);
            }
            let within = income > Money::ZERO
                && income <= p.max_earned_income_and_agi
                && c.get_money("ca.f540.l13") <= p.max_earned_income_and_agi
                && c.get_money("ca.ftb3514.investment_income") <= p.investment_income_limit;
            if !c.get_money("ca.ftb3514.business_income").is_zero()
                && !c.get_bool("ca.ftb3514.business_income_confirmed")
            {
                unsupported(
                    c,
                    "Business earned income requires FTB3514 Worksheet 3 including allocable federal SE-tax deduction",
                    "ca.ftb3514.business_income_confirmed",
                    EITC,
                );
                return Value::Bool(false);
            }
            if within
                && !c.get_bool("ca.ftb3514.eligibility_confirmed")
                && !c.get_bool("ca.ftb3514.opt_out")
            {
                unsupported(
                    c,
                    "Confirm FTB3514 Steps 1-4 (valid TINs, qualifying children or no-child age/dependency tests, residence, filing-status exceptions and investment income)",
                    "ca.ftb3514.eligibility_confirmed",
                    EITC,
                );
            }
            Value::Bool(
                within
                    && c.get_bool("ca.ftb3514.eligibility_confirmed")
                    && !c.get_bool("ca.ftb3514.opt_out"),
            )
        },
    )?;
    money(
        g,
        "ca.f3514.l20",
        "California earned income tax credit",
        "Published table; smaller earned-income/AGI credit when worksheet Part II applies",
        EITC,
        &[
            "ca.f3514.eligible",
            "ca.f3514.l19",
            "ca.f540.l13",
            "ca.ftb3514.qualifying_children_count",
        ],
        |c| {
            if !c.get_bool("ca.f3514.eligible") {
                return Money::ZERO;
            }
            let count = c
                .get_integer("ca.ftb3514.qualifying_children_count")
                .clamp(0, 3) as usize;
            let income = c.get_money("ca.f3514.l19");
            let agi = c.get_money("ca.f540.l13");
            let p = &Params::load().caleitc;
            let threshold = match count {
                0 => p.phaseout_start_zero_children,
                1 => p.phaseout_start_one_child,
                _ => p.phaseout_start_two_or_more,
            };
            let earned = caleitc_table(income, count);
            if agi == income || agi < threshold {
                earned
            } else {
                earned.min(caleitc_table(agi, count))
            }
        },
    )?;
    sum(
        g,
        "ca.f3514.l23",
        "YCTC earned income",
        EITC,
        &["ca.f3514.l19"],
    )?;
    money(
        g,
        "ca.f3514.l28",
        "Young child tax credit",
        "Eligible young child; earned-income phaseout; zero/negative earned-income exception",
        EITC,
        &[
            "ca.ftb3514.young_child_qualifies",
            "ca.ftb3514.eligibility_confirmed",
            "ca.ftb3514.opt_out",
            "ca.f3514.l20",
            "ca.f3514.l19",
            "ca.f540.l13",
            "ca.ftb3514.total_net_loss",
            "ca.ftb3514.total_wages",
            "ca.ftb3514.investment_income",
        ],
        |c| {
            let p = &Params::load().yctc;
            let earned = c.get_money("ca.f3514.l19");
            if !c.get_bool("ca.ftb3514.young_child_qualifies")
                || !c.get_bool("ca.ftb3514.eligibility_confirmed")
                || c.get_bool("ca.ftb3514.opt_out")
            {
                return Money::ZERO;
            }
            if c.get("ca.ftb3514.investment_income").is_absent()
                || c.get_money("ca.ftb3514.investment_income")
                    > Params::load().caleitc.investment_income_limit
            {
                return Money::ZERO;
            }
            if earned <= Money::ZERO
                && (c.get("ca.ftb3514.total_net_loss").is_absent()
                    || c.get("ca.ftb3514.total_wages").is_absent())
            {
                unsupported(
                    c,
                    "Zero-income YCTC requires total current-year net losses and total wages under Step 8",
                    "ca.ftb3514.total_net_loss",
                    EITC,
                );
                return Money::ZERO;
            }
            let zero_exception = earned <= Money::ZERO
                && c.get_money("ca.ftb3514.total_net_loss").abs() <= p.zero_income_max_loss
                && c.get_money("ca.ftb3514.total_wages") <= p.zero_income_max_wages
                && c.get_money("ca.f540.l13") <= p.zero_income_max_agi;
            if c.get_money("ca.f3514.l20") <= Money::ZERO && !zero_exception {
                return Money::ZERO;
            }
            child_credit(
                earned,
                p.max_credit,
                p.phaseout_threshold,
                p.reduction_rate_cents,
                p.complete_phaseout,
            )
        },
    )?;
    // FTB 3514 Booklet (2025) p.10, Step 10: complete Part IX only if you meet every FYTC
    // requirement; otherwise its lines stay blank.
    money(
        g,
        "ca.f3514.l34",
        "FYTC earned income",
        "Line 19 when the taxpayer (or joint spouse) qualifies for the FYTC; otherwise blank",
        FYTC_PART,
        &[
            "ca.f3514.l19",
            "ca.ftb3514.fytc.taxpayer_qualifies",
            "ca.ftb3514.fytc.spouse_qualifies",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            if c.get_bool("ca.ftb3514.fytc.taxpayer_qualifies")
                || (status(c) == FilingStatus::Mfj
                    && c.get_bool("ca.ftb3514.fytc.spouse_qualifies"))
            {
                c.get_money("ca.f3514.l19")
            } else {
                Money::ZERO
            }
        },
    )?;
    // FTB 3514 Booklet (2025) p.4, Step 1 h: complete lines 1 to 3; p.5, Step 2: line 4 is
    // investment income. Line 1b (an earlier FTB disallowance) has no input fact yet, so it
    // is left unanswered rather than guessed.
    sum(g, "ca.f3514.l2", "Federal AGI", PART_I, &["us.f1040.l11b"])?;
    sum(g, "ca.f3514.l3", "Federal EIC", PART_I, &["us.f1040.l27a"])?;
    sum(
        g,
        "ca.f3514.l4",
        "Investment income",
        PART_I,
        &["ca.ftb3514.investment_income"],
    )?;
    for (suffix, disallowed) in [("yes", true), ("no", false)] {
        node(
            g,
            &format!("ca.f3514.l1a.{suffix}"),
            "IRS previously disallowed federal EIC",
            "From the federal EIC disallowance status; unanswered when it is absent",
            PART_I,
            &["us.eic.prior_disallowance"],
            move |c| {
                Value::Bool(
                    c.get_str("us.eic.prior_disallowance")
                        .is_some_and(|value| (value != "none") == disallowed),
                )
            },
        )?;
        node(
            g,
            &format!("ca.f3514.l1b.{suffix}"),
            "FTB previously disallowed CalEITC",
            "From California CalEITC disallowance fact; unanswered when it is absent",
            PART_I,
            &["ca.ftb3514.prior_disallowance"],
            move |c| {
                Value::Bool(
                    c.get("ca.ftb3514.prior_disallowance")
                        .as_bool()
                        .is_some_and(|value| value == disallowed),
                )
            },
        )?;
    }
    money(
        g,
        "ca.f3514.l39",
        "Foster youth tax credit",
        "Eligible taxpayer/spouse; one or two credits and earned-income phaseout",
        EITC,
        &[
            "ca.f3514.l20",
            "ca.f3514.l19",
            "ca.ftb3514.fytc.taxpayer_qualifies",
            "ca.ftb3514.fytc.spouse_qualifies",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            if c.get_money("ca.f3514.l20") <= Money::ZERO {
                return Money::ZERO;
            }
            let n = i32::from(c.get_bool("ca.ftb3514.fytc.taxpayer_qualifies"))
                + i32::from(
                    status(c) == FilingStatus::Mfj
                        && c.get_bool("ca.ftb3514.fytc.spouse_qualifies"),
                );
            if n == 0 {
                return Money::ZERO;
            }
            let p = &Params::load().fytc;
            let (maximum, reduction) = if n == 2 {
                (p.max_credit_both, p.reduction_rate_both_cents)
            } else {
                (p.max_credit_single, p.reduction_rate_single_cents)
            };
            child_credit(
                c.get_money("ca.f3514.l19"),
                maximum,
                p.phaseout_threshold,
                reduction,
                p.complete_phaseout,
            )
        },
    )
}

fn register_penalty(g: &mut Graph) -> Result<(), GraphError> {
    sum(
        g,
        "ca.f5805.l1",
        "Current tax for estimated-tax penalty",
        PENALTY,
        &[
            "ca.f540.l48",
            "ca.f540.l61",
            "ca.f540.l62",
            "ca.ftb5805.irc453a_interest",
        ],
    )?;
    money(
        g,
        "ca.f5805.l2",
        "Ninety percent of current tax",
        "Line 1 × current-year percentage",
        PENALTY,
        &["ca.f5805.l1"],
        |c| {
            c.get_money("ca.f5805.l1")
                .mul_rate(Params::load().estimated_tax.current_year_pct)
        },
    )?;
    sum(
        g,
        "ca.f5805.l3",
        "California withholding",
        PENALTY,
        &["ca.f540.l71", "ca.f540.l73"],
    )?;
    money(
        g,
        "ca.f5805.penalty",
        "Underpayment penalty",
        "Exemption tests; optional confirmed short method; otherwise FTB figures penalty",
        PENALTY,
        &[
            "ca.f5805.l1",
            "ca.f5805.l2",
            "ca.f5805.l3",
            "ca.f540.l72",
            "ca.f540.l17",
            "ca.filing_status",
            "us.filing_status",
            "ca.prior_year.tax_liability",
            "ca.prior_year.ca_agi",
            "ca.prior_year.full_year_filed",
            "ca.prior_year.withholding",
            "ca.ftb5805.calculate_short_method",
            "ca.ftb5805.short_method_eligible",
            "ca.ftb5805.days_paid_early",
            "ca.ftb5805.complex_method_required",
            "ca.f540nr.required",
        ],
        |c| {
            if c.get_bool("ca.f540nr.required") {
                return Money::ZERO;
            }
            let p = &Params::load().estimated_tax;
            let mfs = status(c) == FilingStatus::Mfs;
            let minimum = if mfs {
                p.min_liability_mfs
            } else {
                p.min_liability
            };
            let current = c.get_money("ca.f5805.l1");
            let withholding = c.get_money("ca.f5805.l3");
            if current - withholding < minimum {
                return Money::ZERO;
            }
            if c.get_bool("ca.ftb5805.complex_method_required") {
                unsupported(
                    c,
                    "Annualized income, waiver, late estimates, or unequal-withholding election require unsupported FTB5805 methods",
                    "ca.ftb5805.complex_method_required",
                    PENALTY,
                );
                return Money::ZERO;
            }
            if !c.get_bool("ca.ftb5805.calculate_short_method") {
                c.emit_info("FTB may figure any underpayment penalty; Form 540 line 113 does not include an estimated penalty", vec!["ca.f5805.penalty".into()], Some(PENALTY.into()));
                return Money::ZERO;
            }
            if !c.get_bool("ca.ftb5805.short_method_eligible") {
                unsupported(
                    c,
                    "Confirm calendar-year short method: no late estimated payments, no actual uneven-withholding election, no annualization or waiver",
                    "ca.ftb5805.short_method_eligible",
                    PENALTY,
                );
                return Money::ZERO;
            }
            let mut required = c.get_money("ca.f5805.l2");
            if c.get("ca.prior_year.full_year_filed").is_absent() {
                unsupported(
                    c,
                    "Confirm whether the prior-year return covered twelve months",
                    "ca.prior_year.full_year_filed",
                    PENALTY,
                );
                return Money::ZERO;
            }
            let prior_full = c.get_bool("ca.prior_year.full_year_filed");
            if prior_full && c.get("ca.prior_year.tax_liability").as_money().is_none() {
                unsupported(
                    c,
                    "Prior-year safe harbor requires prior-year tax liability",
                    "ca.prior_year.tax_liability",
                    PENALTY,
                );
                return Money::ZERO;
            }
            let prior = c.get_money("ca.prior_year.tax_liability");
            if prior_full
                && (prior.is_zero()
                    || (!c.get("ca.prior_year.withholding").is_absent()
                        && prior - c.get_money("ca.prior_year.withholding") < minimum))
            {
                return Money::ZERO;
            }
            let millionaire = if mfs {
                p.millionaire_threshold_mfs
            } else {
                p.millionaire_threshold
            };
            if prior_full && c.get_money("ca.f540.l17") < millionaire {
                if c.get("ca.prior_year.ca_agi").as_money().is_none() {
                    unsupported(
                        c,
                        "Prior-year safe harbor requires prior-year California AGI",
                        "ca.prior_year.ca_agi",
                        PENALTY,
                    );
                    return Money::ZERO;
                }
                let high = if mfs {
                    p.high_agi_threshold_mfs
                } else {
                    p.high_agi_threshold
                };
                let rate = if c.get_money("ca.prior_year.ca_agi") > high {
                    p.prior_year_pct_high_agi
                } else {
                    p.prior_year_pct
                };
                required = required.min(prior.mul_rate(rate).round_dollars());
            }
            let under = (required - withholding - c.get_money("ca.f540.l72")).non_negative();
            // Published FTB5805 Side 2 lines 11-12; exact rational factors.
            let factor = p.short_method_factor;
            let days = c.get_integer("ca.ftb5805.days_paid_early");
            if !(0..=365).contains(&days) {
                unsupported(
                    c,
                    "Early-payment day count must be between zero and 365",
                    "ca.ftb5805.days_paid_early",
                    PENALTY,
                );
                return Money::ZERO;
            }
            (under.mul_rate(factor).round_dollars()
                - under
                    .mul_rate(p.early_payment_daily_factor * Rate::new(i128::from(days), 1))
                    .round_dollars())
            .non_negative()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(v: i64) -> Money {
        Money::from_dollars(v)
    }

    #[test]
    fn all_published_caleitc_cells_and_inclusive_edges() {
        assert_eq!(table().len(), 658);
        for row in table() {
            for children in 0..4 {
                assert_eq!(caleitc_table(row.low, children), row.credit[children]);
                assert_eq!(caleitc_table(row.high, children), row.credit[children]);
            }
        }
        assert_eq!(caleitc_table(d(0), 1), Money::ZERO);
        assert_eq!(caleitc_table(d(32901), 1), Money::ZERO);
        assert_eq!(caleitc_table(d(20000), 1), d(389));
    }

    #[test]
    fn yctc_phaseout_and_minimum_positive_dollar() {
        let p = &Params::load().yctc;
        let credit = |income| {
            child_credit(
                d(income),
                p.max_credit,
                p.phaseout_threshold,
                p.reduction_rate_cents,
                p.complete_phaseout,
            )
        };
        assert_eq!(credit(27425), d(1189));
        assert_eq!(credit(27426), d(1189));
        assert_eq!(credit(30000), d(630));
        assert_eq!(credit(32900), d(1));
        assert_eq!(credit(32901), Money::ZERO);
    }

    #[test]
    fn short_method_published_factor_synthetic_arithmetic() {
        assert_eq!(
            d(2000)
                .mul_rate(Rate::new(5_028_767, 100_000_000))
                .round_dollars(),
            d(101)
        );
    }

    fn graph(facts: &[(&str, Value)]) -> Graph {
        let mut g = Graph::new();
        g.register_batch(register).unwrap();
        g.set_value("us.filing_status", Value::Text("single".into()));
        for (id, value) in facts {
            g.set_value(*id, value.clone());
        }
        g.recompute_all();
        g
    }

    #[test]
    fn care_synthetic_example_and_income_ceiling() {
        let mut g = graph(&[
            ("ca.filing_status", Value::Text("mfj".into())),
            ("ca.f540.l13", Value::Money(d(35000))),
            ("ca.taxpayer.earned_income", Value::Money(d(25000))),
            ("ca.spouse.earned_income", Value::Money(d(20000))),
            ("ca.ftb3506.qualified_expenses", Value::Money(d(3000))),
            ("ca.ftb3506.qualifying_persons_count", Value::Integer(1)),
            ("ca.ftb3506.eligibility_confirmed", Value::Bool(true)),
        ]);
        assert_eq!(g.get_value("ca.f3506.l12").as_money(), Some(d(375)));
        g.set_value("ca.f540.l13", Value::Money(d(100001)));
        assert_eq!(g.get_value("ca.f3506.l12").as_money(), Some(d(0)));
        g.set_value("ca.f540.l13", Value::Money(d(35000)));
        g.set_value("us.w2.0.box10", Value::Money(d(1000)));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.message.contains("Part IV"))
        );
    }

    #[test]
    fn earned_credit_synthetic_example_investment_and_agi_edges() {
        let mut g = graph(&[
            ("ca.f540.l13", Value::Money(d(20000))),
            ("us.w2.0.box16", Value::Money(d(20000))),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("ca.ftb3514.qualifying_children_count", Value::Integer(1)),
            ("ca.ftb3514.eligibility_confirmed", Value::Bool(true)),
            ("ca.ftb3514.young_child_qualifies", Value::Bool(true)),
            ("ca.ftb3514.fytc.taxpayer_qualifies", Value::Bool(true)),
            ("ca.ftb3514.investment_income", Value::Money(d(4814))),
        ]);
        assert_eq!(g.get_value("ca.f3514.l20").as_money(), Some(d(389)));
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(1189)));
        assert_eq!(g.get_value("ca.f3514.l39").as_money(), Some(d(1189)));
        g.set_value("ca.ftb3514.investment_income", Value::Money(d(4815)));
        assert_eq!(g.get_value("ca.f3514.l20").as_money(), Some(d(0)));
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(0)));
        g.set_value("ca.ftb3514.investment_income", Value::Money(d(0)));
        g.set_value("ca.f540.l13", Value::Money(d(32901)));
        assert_eq!(g.get_value("ca.f3514.l20").as_money(), Some(d(0)));
        g.set_value("ca.f540.l13", Value::Money(d(30000)));
        g.set_value("us.w2.0.box16", Value::Money(d(30000)));
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(630)));
    }

    #[test]
    fn care_part_iv_employer_benefits_printed_lines() {
        let mut g = graph(&[
            ("ca.f540.l13", Value::Money(d(35000))),
            ("ca.taxpayer.earned_income", Value::Money(d(35000))),
            ("ca.ftb3506.qualified_expenses", Value::Money(d(6000))),
            ("ca.ftb3506.qualifying_persons_count", Value::Integer(2)),
            ("ca.ftb3506.eligibility_confirmed", Value::Bool(true)),
            (
                "ca.ftb3506.benefits_calculation_confirmed",
                Value::Bool(true),
            ),
            ("us.w2.0.box10", Value::Money(d(2000))),
            ("us.f2441.l31", Value::Money(d(4000))),
        ]);
        for (line, expected) in [
            (13, 2000),
            (14, 0),
            (15, 0),
            (16, 2000),
            (17, 6000),
            (18, 2000),
            (19, 35000),
            (20, 35000),
            (21, 2000),
            (22, 5000),
            (23, 0),
            (24, 2000),
            (25, 0),
            (26, 2000),
            (27, 0),
            (28, 6000),
            (29, 2000),
            (30, 4000),
            (31, 6000),
            (32, 4000),
            (33, 4000),
        ] {
            assert_eq!(
                g.get_value(&format!("ca.f3506.l{line}")).as_money(),
                Some(d(expected)),
                "line {line}"
            );
        }
        assert_eq!(g.get_value("ca.f3506.l12").as_money(), Some(d(500)));
        g.set_value("ca.ftb3506.benefits_carryover", Value::Money(d(100)));
        assert_eq!(g.get_value("ca.f3506.l12").as_money(), Some(d(0)));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.message.contains("Carryover"))
        );
    }

    #[test]
    fn yctc_zero_income_exception_requires_complete_totals() {
        let mut g = graph(&[
            ("ca.f540.l13", Value::Money(d(0))),
            ("ca.ftb3514.investment_income", Value::Money(d(0))),
            ("ca.ftb3514.eligibility_confirmed", Value::Bool(true)),
            ("ca.ftb3514.young_child_qualifies", Value::Bool(true)),
        ]);
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(0)));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.message.contains("Zero-income"))
        );
        g.set_value("ca.ftb3514.total_net_loss", Value::Money(d(35640)));
        g.set_value("ca.ftb3514.total_wages", Value::Money(d(35640)));
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(1189)));
        g.set_value("ca.ftb3514.total_net_loss", Value::Money(d(35641)));
        assert_eq!(g.get_value("ca.f3514.l28").as_money(), Some(d(0)));
    }

    #[test]
    fn penalty_short_method_synthetic_example_and_millionaire_boundary() {
        let mut g = graph(&[
            ("ca.f540.l48", Value::Money(d(20000))),
            ("ca.f540.l17", Value::Money(d(999999))),
            ("ca.f540.l71", Value::Money(d(6000))),
            ("ca.f540.l72", Value::Money(d(2000))),
            ("ca.prior_year.tax_liability", Value::Money(d(10000))),
            ("ca.prior_year.ca_agi", Value::Money(d(100000))),
            ("ca.prior_year.full_year_filed", Value::Bool(true)),
            ("ca.ftb5805.calculate_short_method", Value::Bool(true)),
            ("ca.ftb5805.short_method_eligible", Value::Bool(true)),
        ]);
        assert_eq!(g.get_value("ca.f5805.penalty").as_money(), Some(d(101)));
        // Each printed line rounds independently: line11=101, line12=0.
        g.set_value("ca.ftb5805.days_paid_early", Value::Integer(1));
        assert_eq!(g.get_value("ca.f5805.penalty").as_money(), Some(d(101)));
        g.set_value("ca.ftb5805.days_paid_early", Value::Integer(0));
        g.set_value("ca.f540.l17", Value::Money(d(1000000)));
        // Millionaire must use 90% current tax: 18000-8000=10000; ×factor=503.
        assert_eq!(g.get_value("ca.f5805.penalty").as_money(), Some(d(503)));
        g.set_value("ca.prior_year.tax_liability", Value::Money(d(0)));
        assert_eq!(g.get_value("ca.f5805.penalty").as_money(), Some(d(0)));
        g.set_value("ca.prior_year.tax_liability", Value::Money(d(10000)));
        g.set_value("ca.ftb5805.complex_method_required", Value::Bool(true));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.message.contains("Annualized"))
        );
    }
}
