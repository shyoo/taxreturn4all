use t4a_fed_2025::{FilingStatus, Params, bracket_tax, register, tax_computation::regular_tax};
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}
fn graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    for (id, value) in [
        ("us.filing_status", Value::Enum("single".into())),
        (
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        ),
        (
            "us.taxpayer.dob",
            Value::Date("1980-06-15".parse().unwrap()),
        ),
        ("us.taxpayer.ssn_valid_for_employment", Value::Bool(true)),
        ("us.eic.opt_out", Value::Bool(true)),
    ] {
        g.set_value(id, value);
    }
    g
}

#[test]
fn all_published_tax_table_rows_and_filing_statuses() {
    let mut rows = 0;
    for line in include_str!("data/tax-table-2025.csv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .skip(1)
    {
        let v: Vec<i64> = line.split(',').map(|s| s.parse().unwrap()).collect();
        for (status, col) in [
            (FilingStatus::Single, 2),
            (FilingStatus::Mfj, 3),
            (FilingStatus::Mfs, 4),
            (FilingStatus::Hoh, 5),
            (FilingStatus::Qss, 3),
        ] {
            for income in [d(v[0]), d(v[1]) - Money::from_cents(1)] {
                assert_eq!(
                    regular_tax(status, income),
                    d(v[col]),
                    "{status:?} row {}..{}",
                    v[0],
                    v[1]
                );
            }
        }
        rows += 1;
    }
    assert_eq!(rows, 2062);
}

#[test]
fn ordinary_tax_is_monotone_and_brackets_are_continuous() {
    for status in FilingStatus::ALL {
        let mut previous = Money::ZERO;
        for dollars in 0..=1_000_000 {
            let current = regular_tax(status, d(dollars));
            assert!(
                current >= previous,
                "{status:?} {dollars}: {previous} -> {current}"
            );
            previous = current;
        }
        let brackets = Params::load().tax_brackets.get(status);
        for row in brackets.iter().skip(1) {
            let left = bracket_tax(brackets, row.over - Money::from_cents(1));
            let at = bracket_tax(brackets, row.over);
            let right = bracket_tax(brackets, row.over + Money::from_cents(1));
            assert!((at - left).abs() <= Money::from_cents(1));
            assert!((right - at).abs() <= Money::from_cents(1));
        }
    }
}

#[test]
fn i1040_2025_worked_tax_examples() {
    assert_eq!(regular_tax(FilingStatus::Mfj, d(25_300)), d(2_562));
    assert_eq!(regular_tax(FilingStatus::Single, d(2_530)), d(254));
    assert_eq!(regular_tax(FilingStatus::Mfj, d(150_000)), d(22_828));
    assert_eq!(regular_tax(FilingStatus::Single, d(120_000)), d(21_647));
    let mut g = graph();
    // AGI 75,750 less standard deduction 15,750 = taxable income 60,000.
    g.set_value("us.w2.0.box1", Value::Money(d(65_750)));
    g.set_value("us.1099-div.0.box1a", Value::Money(d(10_000)));
    g.set_value("us.1099-div.0.box1b", Value::Money(d(10_000)));
    assert_eq!(g.get_value("us.f1040.l15"), &Value::Money(d(60_000)));
    assert_eq!(g.get_value("us.f1040.l16"), &Value::Money(d(7_420)));
}

#[test]
fn pub501_dependent_standard_deduction_examples_and_age_blind_chart() {
    for (earnings, old, blind, expected) in [
        (2600, false, false, 3050),
        (0, false, false, 1350),
        (15400, false, false, 15750),
        (700, true, false, 3350),
    ] {
        let mut g = graph();
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(d(earnings)));
        if old {
            g.set_value(
                "us.taxpayer.dob",
                Value::Date("1959-01-01".parse().unwrap()),
            );
        }
        g.set_value("us.taxpayer.is_blind", Value::Bool(blind));
        assert_eq!(
            g.get_value("us.std_deduction.total"),
            &Value::Money(d(expected))
        );
    }
    for (fs, spouse, blind, expected) in [
        ("single", false, false, 17750),
        ("single", false, true, 19750),
        ("mfj", true, false, 34700),
        ("mfj", true, true, 37900),
    ] {
        let mut g = graph();
        g.set_value("us.filing_status", Value::Enum(fs.into()));
        g.set_value(
            "us.taxpayer.dob",
            Value::Date("1959-01-01".parse().unwrap()),
        );
        g.set_value("us.taxpayer.is_blind", Value::Bool(blind));
        if spouse {
            g.set_value("us.spouse.dob", Value::Date("1959-01-01".parse().unwrap()));
            g.set_value("us.spouse.is_blind", Value::Bool(blind));
        }
        assert_eq!(
            g.get_value("us.std_deduction.total"),
            &Value::Money(d(expected))
        );
    }
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    g.set_value("us.spouse.itemizes_separate", Value::Bool(true));
    assert_eq!(
        g.get_value("us.std_deduction.total"),
        &Value::Money(Money::ZERO)
    );
}

#[test]
fn i1040_2025_death_age_and_direct_capital_gain_distribution_examples() {
    let mut g = graph();
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1960-02-14".parse().unwrap()),
    );
    for (day, expected) in [(13, true), (12, false)] {
        g.set_value(
            "us.taxpayer.date_of_death",
            Value::Date(t4a_graph::Date::new(2025, 2, day)),
        );
        assert_eq!(
            g.get_value("us.std_ded.taxpayer_65_or_older"),
            &Value::Bool(expected)
        );
    }
    g.set_value("us.1099-div.0.box2a", Value::Money(d(1200)));
    assert_eq!(g.get_value("us.f1040.l7a"), &Value::Money(d(1200)));
    assert_eq!(g.get_value("us.f1040.l7b.noschd"), &Value::Bool(true));
}

#[test]
fn i1040_2025_educator_refund_and_student_loan_examples() {
    let mut g = graph();
    g.set_value("us.taxpayer.is_eligible_educator", Value::Bool(true));
    g.set_value("us.taxpayer.educator_expenses", Value::Money(d(350)));
    assert_eq!(g.get_value("us.sch1.l11"), &Value::Money(d(300)));
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.taxpayer.educator_expenses", Value::Money(d(400)));
    g.set_value("us.spouse.is_eligible_educator", Value::Bool(true));
    g.set_value("us.spouse.educator_expenses", Value::Money(d(200)));
    assert_eq!(g.get_value("us.sch1.l11"), &Value::Money(d(500)));
    g.set_value("us.1099-g.0.box2", Value::Money(d(800)));
    assert_eq!(g.get_value("us.sch1.l1"), &Value::Money(Money::ZERO));
    for (magi, interest, expected) in [(80000, 2000, 2000), (92500, 2500, 1250)] {
        let mut g = graph();
        g.set_value("us.w2.0.box1", Value::Money(d(magi)));
        g.set_value("us.1098-e.0.box1", Value::Money(d(interest)));
        assert_eq!(g.get_value("us.sch1.l21"), &Value::Money(d(expected)));
    }
}

#[test]
fn unsupported_boundary_is_not_silent_and_clears_after_removal() {
    let mut g = graph();
    g.set_value("us.schf.l34", Value::Money(d(20_000)));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported)
    );
    g.set_value("us.schf.l34", Value::Absent);
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported)
    );
}

/// Worksheet unit tests seed intermediate lines to isolate the printed arithmetic.
fn seed(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(d(n)));
}

#[test]
fn i8959_2025_examples_1_through_7_and_withholding_reconciliation() {
    for (fs, wages, se, rrta, expected) in [
        ("single", 0, 130000, 0, 0),
        ("single", 0, 220000, 0, 180),
        ("single", 130000, 145000, 0, 675),
        ("mfs", 200000, 150000, 0, 2025),
        ("mfj", 325000, 0, 0, 675),
        ("mfj", 190000, 0, 150000, 0),
        ("mfj", 0, 160000, 140000, 0),
        ("mfj", 130000, 140000, 0, 180),
    ] {
        let mut g = graph();
        g.set_value("us.filing_status", Value::Enum(fs.into()));
        seed(&mut g, "us.w2.0.box5", wages);
        seed(&mut g, "us.schse.l6", se);
        seed(&mut g, "us.w2.0.box14_rrta_compensation", rrta);
        assert_eq!(
            g.get_value("us.f8959.l18"),
            &Value::Money(d(expected)),
            "{fs} wages={wages} SE={se}"
        );
    }
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    seed(&mut g, "us.w2.0.box5", 230000);
    seed(&mut g, "us.w2.0.box6", 3515);
    assert_eq!(g.get_value("us.f8959.l18"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.f8959.l24"), &Value::Money(d(180)));
    seed(&mut g, "us.w2.0.box12_code_b", 50);
    seed(&mut g, "us.w2.0.box12_code_n", 25);
    assert_eq!(g.get_value("us.f8959.l19"), &Value::Money(d(3590)));
}

#[test]
fn f8960_spec_worked_comparisons() {
    for (fs, magi, nii, expected) in [
        ("single", 240000, 30000, 1140),
        ("mfj", 260000, 50000, 380),
        ("single", 180000, 25000, 0),
    ] {
        let mut g = graph();
        g.set_value("us.filing_status", Value::Enum(fs.into()));
        seed(&mut g, "us.f8960.l12", nii);
        seed(&mut g, "us.f8960.l13", magi);
        assert_eq!(g.get_value("us.f8960.l17"), &Value::Money(d(expected)));
    }
}

#[test]
fn schedule8812_phaseout_credit_limit_and_actc_examples() {
    for (income, rounded, reduction) in [(200425, 1000, 50), (201025, 2000, 100)] {
        let mut g = graph();
        seed(&mut g, "us.sch8812.l3", income);
        assert_eq!(g.get_value("us.sch8812.l10"), &Value::Money(d(rounded)));
        assert_eq!(g.get_value("us.sch8812.l11"), &Value::Money(d(reduction)));
    }
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.dependents.ctc_count", Value::Integer(2));
    seed(&mut g, "us.sch8812.l3", 150000);
    seed(&mut g, "us.f1040.l18", 6000);
    assert_eq!(g.get_value("us.sch8812.l14"), &Value::Money(d(4400)));
    let mut g = graph();
    g.set_value("us.dependents.ctc_count", Value::Integer(1));
    seed(&mut g, "us.f1040.l18", 500);
    seed(&mut g, "us.sch8812.l18a", 12500);
    assert_eq!(g.get_value("us.sch8812.l14"), &Value::Money(d(500)));
    assert_eq!(g.get_value("us.sch8812.l27"), &Value::Money(d(1500)));
}

#[test]
fn f6251_exemption_rates_and_comparison_examples() {
    let mut g = graph();
    seed(&mut g, "us.f6251.l4", 700000);
    assert_eq!(g.get_value("us.f6251.l5"), &Value::Money(d(69687)));
    seed(&mut g, "us.f6251.l4", 1000000);
    assert_eq!(g.get_value("us.f6251.l5"), &Value::Money(Money::ZERO));
    for (taxable, tax) in [(200000, 52000), (300000, 79218)] {
        seed(&mut g, "us.f6251.l6", taxable);
        assert_eq!(g.get_value("us.f6251.l7"), &Value::Money(d(tax)));
    }
    seed(&mut g, "us.f6251.l10", 45000);
    seed(&mut g, "us.f6251.l9", 52000);
    assert_eq!(g.get_value("us.f6251.l11"), &Value::Money(d(7000)));
    seed(&mut g, "us.f6251.l9", 40000);
    seed(&mut g, "us.f6251.l7", 40000);
    assert_eq!(g.get_value("us.f6251.l11"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.f6251.must_file"), &Value::Bool(false));
    seed(&mut g, "us.f3800.l6", 1);
    assert_eq!(g.get_value("us.f6251.must_file"), &Value::Bool(true));
    seed(&mut g, "us.f3800.l6", 0);
    seed(&mut g, "us.sch3.l6b", 1);
    assert_eq!(g.get_value("us.f6251.must_file"), &Value::Bool(true));
}

#[test]
fn schedule1a_tip_overtime_senior_examples_and_phaseout_edges() {
    let mut g = graph();
    g.set_value("us.tips.is_eligible", Value::Bool(true));
    seed(&mut g, "us.w2.0.box7_qualified_tips", 18000);
    seed(&mut g, "us.sch1a.l3", 50000);
    assert_eq!(g.get_value("us.sch1a.l13"), &Value::Money(d(18000)));
    seed(&mut g, "us.w2.0.box7_qualified_tips", 0);
    seed(&mut g, "us.tips.trade_or_business", 7000);
    seed(&mut g, "us.tips.trade_or_business_net_income", 20000);
    assert_eq!(g.get_value("us.sch1a.l13"), &Value::Money(d(7000)));
    g.set_value("us.overtime.is_eligible", Value::Bool(true));
    for premium in [5000, 5000, 1500] {
        seed(&mut g, "us.overtime.w2_box1_qualified", premium);
        assert_eq!(g.get_value("us.sch1a.l21"), &Value::Money(d(premium)));
    }
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1960-02-14".parse().unwrap()),
    );
    for (magi, expected) in [(70000, 6000), (85000, 5400)] {
        seed(&mut g, "us.sch1a.l3", magi);
        assert_eq!(g.get_value("us.sch1a.l37"), &Value::Money(d(expected)));
    }
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.spouse.dob", Value::Date("1960-02-14".parse().unwrap()));
    g.set_value(
        "us.spouse.date_of_death",
        Value::Date("2025-02-13".parse().unwrap()),
    );
    g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    seed(&mut g, "us.sch1a.l3", 100000);
    assert_eq!(g.get_value("us.sch1a.l36b"), &Value::Money(d(6000)));
    // Prescribed step phaseouts are discontinuous; verify each side of the step.
    g.set_value("us.filing_status", Value::Enum("single".into()));
    seed(&mut g, "us.overtime.w2_box1_qualified", 5000);
    for (magi, expected) in [
        (150000, 5000),
        (150999, 5000),
        (151000, 4900),
        (151001, 4900),
    ] {
        seed(&mut g, "us.sch1a.l3", magi);
        assert_eq!(g.get_value("us.sch1a.l21"), &Value::Money(d(expected)));
    }
}

#[test]
fn schedule2_and_schedule3_spec_worked_examples() {
    let mut g = graph();
    g.set_value(
        "us.early_distribution.is_code1_no_exception",
        Value::Bool(true),
    );
    seed(&mut g, "us.early_distribution.taxable", 10000);
    assert_eq!(g.get_value("us.sch2.l8"), &Value::Money(d(1000)));
    assert_eq!(g.get_value("us.sch2.l8.no_5329"), &Value::Bool(true));
    seed(&mut g, "us.f8962.l29", 450);
    assert_eq!(g.get_value("us.sch2.l3"), &Value::Money(d(450)));
    seed(&mut g, "us.sch2.l8", 0);
    seed(&mut g, "us.schse.l12", 3500);
    seed(&mut g, "us.f8959.l18", 200);
    seed(&mut g, "us.f8960.l17", 380);
    assert_eq!(g.get_value("us.sch2.l21"), &Value::Money(d(4080)));
    let mut g = graph();
    seed(&mut g, "us.w2.0.box4", 7000);
    seed(&mut g, "us.w2.1.box4", 5000);
    assert_eq!(g.get_value("us.sch3.l11"), &Value::Money(d(1082)));
    g.set_value("us.w2.1.box4", Value::Absent);
    seed(&mut g, "us.w2.0.box4", 11500);
    assert_eq!(g.get_value("us.sch3.l11"), &Value::Money(Money::ZERO));
    g.set_value("us.filing_status", Value::Enum("single".into()));
    seed(&mut g, "us.w2.0.box1", 30_000);
    seed(&mut g, "us.f2441.l11", 600);
    seed(&mut g, "us.f5695.carryforward_2024", 400);
    assert_eq!(g.get_value("us.sch3.l8"), &Value::Money(d(1000)));
}

#[test]
fn all_synthetic_scenarios_and_incremental_full_recompute_agree() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic/2025");
    let mut tested = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("federal-")
        {
            continue;
        }
        let scenario = t4a_model::Scenario::from_file(&path).unwrap();
        let mut g = graph();
        scenario.populate_graph(&mut g);
        assert!(
            g.get_diagnostics().iter().all(|diag| !matches!(
                diag.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )),
            "{}: {:?}",
            path.display(),
            g.get_diagnostics()
        );
        for (id, value) in &scenario.expected {
            assert_eq!(
                g.get_value(id).to_scenario_string().unwrap(),
                *value,
                "{}: {id}",
                path.display()
            );
        }
        for income in [90000, 110000, 80000] {
            seed(&mut g, "us.w2.0.box1", income);
            let incremental = g.values().clone();
            let diagnostics = g.get_diagnostics();
            g.recompute_all();
            assert_eq!(&incremental, g.values(), "{}", path.display());
            assert_eq!(diagnostics, g.get_diagnostics());
        }
        tested += 1;
    }
    assert!(tested >= 8);
}

fn person(g: &mut Graph, relationship: &str, dob: &str, months: i64, income: i64) {
    for (id, value) in [
        ("relationship", Value::Enum(relationship.into())),
        ("dob", Value::Date(dob.parse().unwrap())),
        ("citizenship", Value::Enum("us_citizen".into())),
        ("months_lived_with_taxpayer", Value::Integer(months)),
        ("gross_income", Value::Money(d(income))),
        ("has_valid_tin", Value::Bool(true)),
        ("ssn_valid_for_employment", Value::Bool(true)),
        ("taxpayer_provided_over_half_support", Value::Bool(true)),
    ] {
        g.set_value(format!("us.person.0.{id}"), value);
    }
}

#[test]
fn pub501_filing_status_and_dependent_examples_in_spec() {
    let mut g = graph();
    person(&mut g, "son", "2007-06-15", 12, 0);
    g.set_value("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
    g.set_value("us.filing_status", Value::Enum("hoh".into()));
    assert_eq!(g.get_value("us.dependents.count"), &Value::Integer(1));
    assert_eq!(g.get_value("us.status.valid"), &Value::Bool(true));
    let mut g = graph();
    person(&mut g, "other_member_of_household", "1980-06-15", 12, 2000);
    g.set_value(
        "us.person.0.household_relationship_is_legal",
        Value::Bool(true),
    );
    g.set_value("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
    g.set_value("us.filing_status", Value::Enum("hoh".into()));
    assert_eq!(g.get_value("us.dependents.count"), &Value::Integer(1));
    assert_eq!(g.get_value("us.status.valid"), &Value::Bool(false));
    let mut g = graph();
    person(&mut g, "parent", "1950-06-15", 0, 0);
    g.set_value(
        "us.person.0.taxpayer_paid_over_half_parent_home",
        Value::Bool(true),
    );
    g.set_value("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
    g.set_value("us.filing_status", Value::Enum("hoh".into()));
    assert_eq!(g.get_value("us.status.valid"), &Value::Bool(true));
    let mut g = graph();
    person(&mut g, "son", "2010-06-15", 12, 0);
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("widowed".into()),
    );
    g.set_value(
        "us.taxpayer.spouse_date_of_death",
        Value::Date("2023-05-01".parse().unwrap()),
    );
    g.set_value("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
    g.set_value("us.taxpayer.qualified_mfj_in_death_year", Value::Bool(true));
    g.set_value("us.filing_status", Value::Enum("qss".into()));
    assert_eq!(g.get_value("us.status.valid"), &Value::Bool(true));
    let mut g = graph();
    person(&mut g, "son", "2003-06-15", 12, 6000);
    g.set_value("us.person.0.is_full_time_student", Value::Bool(true));
    assert_eq!(g.get_value("us.dependents.odc_count"), &Value::Integer(1));
    // Corrected spec: $5,000 wages is below $5,200; nontaxable SSA is excluded.
    let mut g = graph();
    person(&mut g, "parent", "1950-06-15", 0, 5000);
    assert_eq!(g.get_value("us.dependents.count"), &Value::Integer(1));
    seed(&mut g, "us.person.0.gross_income", 5200);
    assert_eq!(g.get_value("us.dependents.count"), &Value::Integer(0));
}

#[test]
fn pub501_2025_actual_dependent_worksheet_examples() {
    // Pub 501 printed p.24's examples differ from the original single-author spec.
    for (fs, wages, blind, loss, expected) in [
        ("single", 150, false, 0, 1350),
        ("mfs", 3800, false, 0, 4250),
        ("single", 2900, true, 0, 5350),
        ("single", 7000, false, -3000, 4450),
    ] {
        let mut g = graph();
        g.set_value("us.filing_status", Value::Enum(fs.into()));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.taxpayer.is_blind", Value::Bool(blind));
        seed(&mut g, "us.w2.0.box1", wages);
        seed(&mut g, "us.schc.l31", loss);
        assert_eq!(
            g.get_value("us.std_deduction.total"),
            &Value::Money(d(expected))
        );
    }
}

#[test]
fn phaseout_and_rate_edges_match_the_printed_worksheets() {
    let mut g = graph();
    for fs in ["single", "mfj", "mfs", "hoh", "qss"] {
        g.set_value("us.filing_status", Value::Enum(fs.into()));
        let status = match fs {
            "mfj" => FilingStatus::Mfj,
            "mfs" => FilingStatus::Mfs,
            "hoh" => FilingStatus::Hoh,
            "qss" => FilingStatus::Qss,
            _ => FilingStatus::Single,
        };
        let threshold = *Params::load().additional_medicare.threshold.get(status);
        let mut previous = Money::ZERO;
        for delta in -2..=200 {
            g.set_value("us.w2.0.box5", Value::Money(threshold + d(delta)));
            let current = g.get_value("us.f8959.l7").as_money().unwrap();
            assert!(current >= previous && current - previous <= d(1));
            previous = current;
        }
        let threshold = *Params::load().niit.threshold.get(status);
        seed(&mut g, "us.f8960.l12", 10000);
        let mut previous = Money::ZERO;
        for delta in -2..=200 {
            g.set_value("us.f8960.l13", Value::Money(threshold + d(delta)));
            let current = g.get_value("us.f8960.l17").as_money().unwrap();
            assert!(current >= previous && current - previous <= d(1));
            previous = current;
        }
    }
    // CTC phaseout has legally prescribed $50 jumps, not mathematical continuity.
    g.set_value("us.filing_status", Value::Enum("single".into()));
    for (income, expected) in [(200000, 0), (200001, 50), (201000, 50), (201001, 100)] {
        seed(&mut g, "us.sch8812.l3", income);
        assert_eq!(g.get_value("us.sch8812.l11"), &Value::Money(d(expected)));
    }
}

/// i8960 (2025) pp.17-18, Line 9b: include the state income tax attributable to NII; pp.16-17
/// illustrate a reasonable allocation by the ratio of line 8 to AGI. Found by the P02 oracle run,
/// where the missing allocation silently became zero and overstated NIIT.
#[test]
fn i8960_2025_line_9b_defaults_to_the_illustrated_nii_to_agi_ratio() {
    let has = |g: &Graph, severity: t4a_graph::Severity| {
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == severity && diag.ids.iter().any(|i| i == "us.f8960.l9b"))
    };
    let p02 = || {
        let mut g = graph();
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        for (id, value) in [
            ("us.scha.l5a", 25_000),
            ("us.scha.l5d", 30_000),
            ("us.scha.l5e", 30_000),
            ("us.f8960.l8", 15_800),
            ("us.f1040.l11a", 345_800),
        ] {
            seed(&mut g, id, value);
        }
        g
    };
    // 25,000 × 15,800 ÷ 345,800 = 1,142.28; the home's real estate tax (line 5b) is not NII's.
    let mut g = p02();
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(d(1142)));
    assert_eq!(g.get_value("us.f8960.l12"), &Value::Money(d(14_658)));
    assert!(has(&g, t4a_graph::Severity::Info));
    // An entered allocation (another reasonable method) wins, even zero.
    seed(&mut g, "us.investment_expenses.state_local_tax_alloc", 0);
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(Money::ZERO));
    assert!(!has(&g, t4a_graph::Severity::Info));
    // Foreign income tax deducted on line 6 is allocated too; the ratio never exceeds 1.
    let mut g = p02();
    seed(&mut g, "us.scha.l6", 1_000);
    seed(&mut g, "us.f8960.l8", 400_000);
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(d(26_000)));
    // Sales taxes aren't deductible in computing NII.
    let mut g = p02();
    g.set_value("us.scha.sales_tax_election", Value::Bool(true));
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(Money::ZERO));
    // A SALT-limited line 5e doesn't say how much is income tax: ask instead of guessing.
    let mut g = p02();
    seed(&mut g, "us.scha.l5e", 20_000);
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(Money::ZERO));
    assert!(has(&g, t4a_graph::Severity::Unsupported));
    seed(&mut g, "us.investment_expenses.state_local_tax_alloc", 900);
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(d(900)));
    assert!(!has(&g, t4a_graph::Severity::Unsupported));
    // No itemized deduction, nothing to allocate.
    let mut g = p02();
    g.set_value("us.itemizes_deductions", Value::Bool(false));
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(Money::ZERO));
}

#[test]
fn corrected_niit_deductions_multiple_tip_sources_and_fourth_amt_attachment_test() {
    let mut g = graph();
    seed(&mut g, "us.investment_expenses.state_local_tax_alloc", 1000);
    seed(&mut g, "us.investment_expenses.miscellaneous", 500);
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.f8960.l9c"), &Value::Money(Money::ZERO));
    g.set_value("us.itemizes_deductions", Value::Bool(true));
    assert_eq!(g.get_value("us.f8960.l9b"), &Value::Money(d(1000)));
    let mut g = graph();
    g.set_value("us.tips.is_eligible", Value::Bool(true));
    for (id, value) in [
        ("us.tips.employee.0.reported", 1000),
        ("us.tips.employee.0.unreported", 1500),
        ("us.tips.employee.1.reported", 2000),
        ("us.tips.employee.1.unreported", 500),
    ] {
        seed(&mut g, id, value);
    }
    assert_eq!(g.get_value("us.sch1a.l4a"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.sch1a.l4b"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.sch1a.l4c"), &Value::Money(d(3500)));
    for (id, value) in [
        ("us.tips.business.0.qualified_tips", 500),
        ("us.tips.business.0.net_profit", 4500),
        ("us.tips.business.1.qualified_tips", 1800),
        ("us.tips.business.1.net_profit", 1000),
    ] {
        seed(&mut g, id, value);
    }
    assert_eq!(g.get_value("us.sch1a.l5"), &Value::Money(d(1500)));
    let mut g = graph();
    seed(&mut g, "us.w2.0.box1", 300000);
    seed(&mut g, "us.amt.adjustment2c", -20000);
    seed(&mut g, "us.f6251.l10", 53000);
    assert!(g.get_value("us.f6251.l7").as_money().unwrap() < d(53000));
    assert_eq!(g.get_value("us.f6251.must_file"), &Value::Bool(true));
    seed(&mut g, "us.f6251.l10", 60000);
    assert_eq!(g.get_value("us.f6251.must_file"), &Value::Bool(false));
}

#[test]
fn every_input_question_has_help_citation_kind_and_relevance() {
    let mut g = Graph::new();
    let mut interview = InterviewRegistry::new();
    register(&mut g, &mut interview).unwrap();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    let page = interview.get_page(Some("federal"), &g).unwrap();
    assert!(
        page.questions
            .iter()
            .all(|q| q.help.as_ref().is_some_and(|s| !s.is_empty())
                && q.citation.as_ref().is_some_and(|s| !s.is_empty()))
    );
    assert_eq!(
        page.questions
            .iter()
            .find(|q| q.fact == "us.taxpayer.ssn_valid_for_employment")
            .unwrap()
            .kind,
        t4a_model::QuestionKind::Bool
    );
    assert_eq!(
        page.questions
            .iter()
            .find(|q| q.fact == "us.person.*.provided_over_half_own_support")
            .unwrap()
            .kind,
        t4a_model::QuestionKind::Bool
    );
    assert!(page.questions.iter().any(|q| q.fact == "us.spouse.dob"));
    g.set_value("us.filing_status", Value::Enum("single".into()));
    assert!(
        !interview
            .get_page(Some("federal"), &g)
            .unwrap()
            .questions
            .iter()
            .any(|q| q.fact == "us.spouse.dob")
    );
}

#[test]
fn guided_interview_catalog_curates_personal_steps_and_skips_document_wildcards() {
    let mut g = Graph::new();
    let mut interview = InterviewRegistry::new();
    register(&mut g, &mut interview).unwrap();

    let single_page = interview.get_page(Some("federal"), &g).unwrap();
    assert!(
        !single_page
            .questions
            .iter()
            .any(|q| t4a_model::interview::is_document_wildcard(&q.fact)),
        "document wildcards must not appear in federal interview page"
    );

    let about_you: Vec<_> = single_page
        .questions
        .iter()
        .filter(|q| {
            q.stage.as_deref() == Some("personal")
                && q.topic.as_deref() == Some("about_you")
                && !q.advanced
        })
        .collect();
    assert!(
        (8..=15).contains(&about_you.len()),
        "expected concise 8..=15 non-advanced personal/about_you questions, got {}: {:?}",
        about_you.len(),
        about_you.iter().map(|q| &q.fact).collect::<Vec<_>>()
    );
    assert!(
        about_you
            .iter()
            .all(|q| !q.label.contains("us.") && !q.label.to_ascii_lowercase().contains("dec31")),
        "about_you labels must be plain English"
    );
    assert_eq!(
        about_you
            .iter()
            .find(|q| q.fact == "us.taxpayer.dob")
            .unwrap()
            .label,
        "Your date of birth"
    );
    assert!(
        !single_page
            .questions
            .iter()
            .any(|q| q.fact == "us.spouse.dob")
    );

    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    let mfj_page = interview.get_page(Some("federal"), &g).unwrap();
    assert!(mfj_page.questions.iter().any(|q| q.fact == "us.spouse.dob"));
    assert!(
        mfj_page
            .questions
            .iter()
            .any(|q| q.fact == "id.spouse.name.first")
    );
}

#[test]
#[ignore = "performance measurement: run with --release --ignored --nocapture"]
fn incremental_recompute_latency() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(90_000)));
    let start = std::time::Instant::now();
    for n in 0..1000 {
        g.set_value("us.w2.0.box1", Value::Money(d(90_000 + n % 2)));
    }
    let average = start.elapsed() / 1000;
    eprintln!(
        "{} nodes; one wage change: {average:?} average",
        g.derived_defs().len()
    );
    assert!(average < std::time::Duration::from_millis(1));
}
