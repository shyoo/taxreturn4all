//! Demo federal rule definitions for testing and verifying the engine.

use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

#[test]
fn demo_rules_remain_available_to_engine_tests() {
    register_federal_demo_rules(&mut Graph::new(), &mut InterviewRegistry::new()).unwrap();
}

/// Registers the demo federal rule set into the fact graph and interview registry.
pub fn register_federal_demo_rules(
    graph: &mut Graph,
    interview: &mut InterviewRegistry,
) -> Result<(), GraphError> {
    // Register inputs
    graph.register_input("us.filing_status", "Filing status");
    graph.register_input("us.taxpayer.dob", "Taxpayer date of birth");
    graph.register_input("us.spouse.dob", "Spouse date of birth");
    graph.register_input("us.demo.other_income", "Other income");
    graph.register_input("us.demo.deduction", "Adjustments to income");

    // Line 1: Total wages = sum of W-2 box 1
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l1",
        "Total wages, salaries, tips",
        "Sum of all W-2 Box 1 wages",
        vec![Citation::new("Demo Form 1040 line 1")],
        vec!["us.w2.*.box1".to_string()],
        |ctx| Value::Money(ctx.sum_money("us.w2.*.box1")),
    ))?;

    // Line 2: Total income = Line 1 + other income
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l2",
        "Total income",
        "line 1 + other income",
        vec![Citation::new("Demo Form 1040 line 2")],
        vec!["us.demo.l1".to_string(), "us.demo.other_income".to_string()],
        |ctx| {
            let l1 = ctx.get_money("us.demo.l1");
            let other = ctx.get_money("us.demo.other_income");
            if other > Money::from_dollars(1_000_000) {
                ctx.emit_warning(
                    "Very high other income requires manual review",
                    vec!["us.demo.other_income".to_string()],
                    Some("Demo Notice 2025-1".to_string()),
                );
            }
            Value::Money(l1 + other)
        },
    ))?;

    // Line 3: AGI = Line 2 - deductions
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l3",
        "Adjusted gross income",
        "line 2 - deduction",
        vec![Citation::new("Demo Form 1040 line 3")],
        vec!["us.demo.l2".to_string(), "us.demo.deduction".to_string()],
        |ctx| {
            let l2 = ctx.get_money("us.demo.l2");
            let ded = ctx.get_money("us.demo.deduction");
            Value::Money((l2 - ded).non_negative())
        },
    ))?;

    // Line 4: Standard deduction based on filing status
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l4",
        "Standard deduction",
        "MFJ: $20,000; Single: $10,000",
        vec![Citation::new("Demo Rev. Proc. 2025-01")],
        vec!["us.filing_status".to_string()],
        |ctx| {
            let status = ctx.get_str("us.filing_status").unwrap_or("single");
            if status == "qss" {
                ctx.emit_unsupported(
                    "Qualifying Surviving Spouse status is unsupported in demo rules",
                    vec!["us.filing_status".to_string()],
                    Some("Demo Scope §2".to_string()),
                );
            }
            let deduction = if status == "mfj" {
                Money::from_dollars(20_000)
            } else {
                Money::from_dollars(10_000)
            };
            Value::Money(deduction)
        },
    ))?;

    // Line 5: Taxable income = max(0, line 3 - line 4)
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l5",
        "Taxable income",
        "max(0, line 3 - line 4)",
        vec![Citation::new("Demo Form 1040 line 5")],
        vec!["us.demo.l3".to_string(), "us.demo.l4".to_string()],
        |ctx| {
            let agi = ctx.get_money("us.demo.l3");
            let ded = ctx.get_money("us.demo.l4");
            Value::Money((agi - ded).non_negative())
        },
    ))?;

    // Line 6: Total tax = 10% of line 5
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l6",
        "Total tax",
        "10% of taxable income (line 5)",
        vec![Citation::new("Demo IRC §1")],
        vec!["us.demo.l5".to_string()],
        |ctx| {
            let taxable = ctx.get_money("us.demo.l5");
            let rate = Rate::percent("10").unwrap_or(Rate::ZERO);
            Value::Money(taxable.mul_rate(rate))
        },
    ))?;

    // Line 7: Total payments = sum of W-2 box 2 (federal withholding)
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l7",
        "Federal income tax withheld",
        "Sum of all W-2 Box 2 withholding",
        vec![Citation::new("Demo Form 1040 line 7")],
        vec!["us.w2.*.box2".to_string()],
        |ctx| Value::Money(ctx.sum_money("us.w2.*.box2")),
    ))?;

    // Line 8: Refund or amount owed = Line 7 - Line 6
    graph.register_derived(DerivedNodeDef::new(
        "us.demo.l8",
        "Refund or amount you owe",
        "line 7 - line 6",
        vec![Citation::new("Demo Form 1040 line 8")],
        vec!["us.demo.l6".to_string(), "us.demo.l7".to_string()],
        |ctx| {
            let tax = ctx.get_money("us.demo.l6");
            let withheld = ctx.get_money("us.demo.l7");
            Value::Money(withheld - tax)
        },
    ))?;

    // Register interview
    interview.add_section("personal", "Personal Information");
    interview.register_question(
        QuestionDef::new(
            "us.filing_status",
            QuestionKind::Choice,
            "personal",
            "What is your filing status?",
        )
        .with_choices(vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married Filing Jointly"),
            Choice::new("mfs", "Married Filing Separately"),
            Choice::new("hoh", "Head of Household"),
            Choice::new("qss", "Qualifying Surviving Spouse"),
        ])
        .with_required(true),
    );

    interview.register_question(QuestionDef::new(
        "us.taxpayer.dob",
        QuestionKind::Date,
        "personal",
        "What is your date of birth?",
    ));

    interview.register_question(
        QuestionDef::new(
            "us.spouse.dob",
            QuestionKind::Date,
            "personal",
            "What is your spouse's date of birth?",
        )
        .with_condition(|g| {
            matches!(
                g.get_value("us.filing_status"),
                Value::Enum(s) if s == "mfj" || s == "mfs"
            )
        }),
    );

    interview.add_section("income", "Income");
    interview.register_question(QuestionDef::new(
        "us.demo.other_income",
        QuestionKind::Money,
        "income",
        "Enter any other taxable income",
    ));

    interview.add_section("deductions", "Deductions");
    interview.register_question(QuestionDef::new(
        "us.demo.deduction",
        QuestionKind::Money,
        "deductions",
        "Enter any adjustments to income",
    ));

    Ok(())
}
