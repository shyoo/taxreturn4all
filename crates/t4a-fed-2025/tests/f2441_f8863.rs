use t4a_fed_2025::register;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};

trait GraphExt {
    fn get_money(&self, id: &str) -> Money;
    fn get_bool(&self, id: &str) -> bool;
    fn get_rate(&self, id: &str) -> Option<Rate>;
}

impl GraphExt for Graph {
    fn get_money(&self, id: &str) -> Money {
        self.get_value(id).as_money().unwrap_or(Money::ZERO)
    }
    fn get_bool(&self, id: &str) -> bool {
        self.get_value(id).as_bool().unwrap_or(false)
    }
    fn get_rate(&self, id: &str) -> Option<Rate> {
        self.get_value(id).as_rate()
    }
}

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn pct(s: &str) -> Rate {
    Rate::percent(s).unwrap()
}

fn errors_for(g: &Graph, id: &str) -> usize {
    g.get_diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error && d.ids.iter().any(|i| i == id))
        .count()
}

fn confirm_education(g: &mut Graph) {
    for id in [
        "us.edu.filer_not_claimed_confirmed",
        "us.edu.residency_confirmed",
        "us.edu.filer_tin_confirmed",
        "us.edu.student.0.eligible_person_confirmed",
        "us.edu.student.0.tin_by_due_date_confirmed",
        "us.edu.student.0.institution_eligible_confirmed",
        "us.edu.student.0.form_1098t_requirement_confirmed",
        "us.edu.student.0.aotc_ein_confirmed",
    ] {
        g.set_value(id, Value::Bool(true));
    }
}

/// One student who passes Form 8863 lines 23-26.
fn aotc_student(g: &mut Graph, qee: i64) {
    confirm_education(g);
    g.set_value("us.edu.student.0.qee_paid_2025", Value::Money(d(qee)));
    g.set_value("us.edu.student.0.aotc_prior_years", Value::Integer(0));
    g.set_value("us.edu.student.0.half_time_degree", Value::Bool(true));
    g.set_value(
        "us.edu.student.0.completed_4_years_before_2025",
        Value::Bool(false),
    );
    g.set_value("us.edu.student.0.felony_drug", Value::Bool(false));
}

fn llc_student(g: &mut Graph, qee: i64) {
    confirm_education(g);
    g.set_value("us.edu.student.0.qee_paid_2025", Value::Money(d(qee)));
    g.set_value("us.edu.student.0.credit_choice", Value::Enum("llc".into()));
}

fn graph_single(wages: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value("us.taxpayer.dob", Value::Date(Date::new(1990, 6, 15)));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("us.actc.opt_out", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(wages)));
    g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g
}

fn graph_mfj(tp_wages: i64, sp_wages: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g.set_value("us.taxpayer.dob", Value::Date(Date::new(1985, 4, 12)));
    g.set_value("us.spouse.dob", Value::Date(Date::new(1987, 8, 20)));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("us.actc.opt_out", Value::Bool(true));
    if tp_wages > 0 {
        g.set_value("us.w2.0.box1", Value::Money(d(tp_wages)));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    }
    if sp_wages > 0 {
        g.set_value("us.w2.1.box1", Value::Money(d(sp_wages)));
        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
    }
    g
}

// =============================================================================
// Form 2441 Tests
// =============================================================================

#[test]
fn f2441_pub503_ex1_george() {
    // Pub 503 (2025) p.12, Reduced Dollar Limit Ex. 1 (George)
    // Single/HOH, 1 QP, earned income = AGI 24,000; paid 2,900; employer paid 1,000 directly under plan (box 10).
    // Expected: l12 1,000; l25 1,000; l26 0; l29 2,000; l31 = l3 = 2,000; l6 2,000; l8 0.30; l9a 600.
    let mut g = graph_single(24_000);
    g.set_value("us.w2.0.box10", Value::Money(d(1_000)));
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(2_900)));
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(3_900)));

    assert_eq!(g.get_money("us.f2441.l12"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l15"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l17"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l20"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l21"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l25"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l26"), d(0));
    assert_eq!(g.get_money("us.f2441.l27"), d(3_000));
    assert_eq!(g.get_money("us.f2441.l28"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l29"), d(2_000));
    assert_eq!(g.get_money("us.f2441.l31"), d(2_000));
    assert_eq!(g.get_money("us.f2441.l3"), d(2_000));
    assert_eq!(g.get_money("us.f2441.l6"), d(2_000));
    assert_eq!(g.get_rate("us.f2441.l8").unwrap(), pct("30"));
    assert_eq!(g.get_money("us.f2441.l9a"), d(600));
    assert_eq!(g.get_money("us.f2441.l11"), d(600));
}

#[test]
fn f2441_pub503_ex2_randall() {
    // Pub 503 (2025) p.12-13, Ex. 2 (Randall)
    // MFJ, 2 QPs, each spouse earned > 6,000; expenses 6,000 incl. 5,000 FSA (box 10).
    // Expected: l25 5,000; l29 1,000; l31 = l3 = 1,000.
    let mut g = graph_mfj(20_000, 20_000);
    g.set_value("us.w2.0.box10", Value::Money(d(5_000)));
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(2));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(1_000))); // 6,000 total - 5,000 benefits
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(6_000)));

    assert_eq!(g.get_money("us.f2441.l12"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l21"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l25"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l26"), d(0));
    assert_eq!(g.get_money("us.f2441.l27"), d(6_000));
    assert_eq!(g.get_money("us.f2441.l28"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l29"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l31"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l3"), d(1_000));
}

#[test]
fn f2441_pub503_paris() {
    // Pub 503 (2025) p.13, Line 2 Example (Paris)
    // MFJ, 2 QPs (one 15 and disabled); benefits 1,000; expenses 19,500 (net out of pocket 18,500).
    // Expected: l25 1,000; l27 6,000; l29 5,000; l30 18,500; l31 = l3 = 5,000.
    let mut g = graph_mfj(50_000, 50_000);
    g.set_value("us.w2.0.box10", Value::Money(d(1_000)));
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(2));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(18_500)));
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(19_500)));

    assert_eq!(g.get_money("us.f2441.l25"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l27"), d(6_000));
    assert_eq!(g.get_money("us.f2441.l28"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l29"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l30"), d(18_500));
    assert_eq!(g.get_money("us.f2441.l31"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l3"), d(5_000));
}

#[test]
fn f2441_pub503_earned_income_student_disabled() {
    // Pub 503 (2025) p.12, Earned Income Ex. 1 (Jim and Sharon)
    // MFJ; Sharon disabled 11 months (1 QP); Jim earned 29,000 = AGI; expenses 3,300.
    // Expected: l5 = 2,750 (11 × 250); l6 = 2,750; l8 0.28 (AGI 27,000 - 29,000); l9a = 770.
    let mut g = graph_mfj(29_000, 0);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(3_300)));
    g.set_value(
        "us.spouse.dcare.student_disabled_months",
        Value::Integer(11),
    );

    assert_eq!(g.get_money("us.f2441.l3"), d(3_000));
    assert_eq!(g.get_money("us.f2441.l4"), d(29_000));
    assert_eq!(g.get_money("us.f2441.l5"), d(2_750));
    assert_eq!(g.get_money("us.f2441.l6"), d(2_750));
    assert_eq!(g.get_rate("us.f2441.l8").unwrap(), pct("28"));
    assert_eq!(g.get_money("us.f2441.l9a"), d(770));
    assert!(g.get_bool("us.f2441.box_b"));
}

#[test]
fn f2441_pub503_both_students_disabled_conflict() {
    // Pub 503 (2025) p.12, Ex. 2 (Karen and Mark)
    // MFJ; Karen student all year, Mark disabled all year; no earned income; expenses 5,000.
    // Only one spouse deemed per month -> other is 0 -> l6 = 0 -> credit 0.
    let mut g = graph_mfj(0, 0);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(5_000)));
    g.set_value(
        "us.taxpayer.dcare.student_disabled_months",
        Value::Integer(12),
    );
    g.set_value(
        "us.spouse.dcare.student_disabled_months",
        Value::Integer(12),
    );

    assert_eq!(g.get_money("us.f2441.l4"), d(3_000)); // 12 * 250
    assert_eq!(g.get_money("us.f2441.l5"), d(0)); // Only one spouse deemed
    assert_eq!(g.get_money("us.f2441.l6"), d(0));
    assert_eq!(g.get_money("us.f2441.l9a"), d(0));
}

#[test]
fn f2441_rate_table_bracket_edges() {
    let mut g = graph_single(15_000);
    let mut check_bracket = |agi: i64, expected_rate: &str| {
        g.set_value("us.w2.0.box1", Value::Money(d(agi)));
        assert_eq!(
            g.get_rate("us.f2441.l8").unwrap(),
            pct(expected_rate),
            "AGI {agi}"
        );
    };

    check_bracket(15_000, "35");
    check_bracket(15_001, "34");
    check_bracket(17_000, "34");
    check_bracket(17_001, "33");
    check_bracket(19_000, "33");
    check_bracket(19_001, "32");
    check_bracket(21_000, "32");
    check_bracket(21_001, "31");
    check_bracket(23_000, "31");
    check_bracket(23_001, "30");
    check_bracket(25_000, "30");
    check_bracket(25_001, "29");
    check_bracket(27_000, "29");
    check_bracket(27_001, "28");
    check_bracket(29_000, "28");
    check_bracket(29_001, "27");
    check_bracket(31_000, "27");
    check_bracket(31_001, "26");
    check_bracket(33_000, "26");
    check_bracket(33_001, "25");
    check_bracket(35_000, "25");
    check_bracket(35_001, "24");
    check_bracket(37_000, "24");
    check_bracket(37_001, "23");
    check_bracket(39_000, "23");
    check_bracket(39_001, "22");
    check_bracket(41_000, "22");
    check_bracket(41_001, "21");
    check_bracket(43_000, "21");
    check_bracket(43_001, "20");
    check_bracket(100_000, "20");
}

#[test]
fn f2441_benefits_already_in_wages_are_not_taxed_twice() {
    // i2441 (2025) p.5, Line 12: $2,500 of box 10 is already in box 1.
    let mut g = graph_single(50_000);
    g.set_value("us.w2.0.box10", Value::Money(d(7_500)));
    g.set_value("us.taxpayer.dcare.benefits_in_box1", Value::Money(d(2_500)));
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(8_000)));
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(8_000)));

    assert_eq!(g.get_money("us.f2441.l12"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l21"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l25"), d(5_000));
    assert_eq!(g.get_money("us.f2441.l26"), d(0));
    assert_eq!(g.get_money("us.f1040.l1e"), d(0));
    // The excess is already in wages; line 1e adds nothing.
    assert_eq!(g.get_money("us.f1040.l1z"), d(50_000));
}

#[test]
fn f2441_mfs_considered_unmarried_vs_not() {
    // MFS considered unmarried -> credit allowed, $5,000 exclusion limit
    let mut g1 = Graph::new();
    register(&mut g1, &mut InterviewRegistry::new()).unwrap();
    g1.set_value("us.filing_status", Value::Enum("mfs".into()));
    g1.set_value("us.w2.0.box1", Value::Money(d(40_000)));
    g1.set_value("us.w2.0.box10", Value::Money(d(4_000)));
    g1.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g1.set_value("us.dcare.expenses_paid_2025", Value::Money(d(2_000)));
    g1.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(6_000)));
    g1.set_value("us.mfs.lived_apart_last_6_months", Value::Bool(true));
    g1.set_value("us.mfs.home_of_qp_over_half_year", Value::Bool(true));
    g1.set_value("us.mfs.paid_over_half_home_cost", Value::Bool(true));
    g1.set_value("us.eic.opt_out", Value::Bool(true));

    assert!(g1.get_bool("us.f2441.box_a"));
    assert_eq!(g1.get_money("us.f2441.l21"), d(5_000));
    assert_eq!(g1.get_money("us.f2441.l25"), d(4_000));

    // MFS NOT considered unmarried -> no credit (l6 = 0), $2,500 exclusion limit
    let mut g2 = Graph::new();
    register(&mut g2, &mut InterviewRegistry::new()).unwrap();
    g2.set_value("us.filing_status", Value::Enum("mfs".into()));
    g2.set_value("us.w2.0.box1", Value::Money(d(40_000)));
    g2.set_value("us.w2.0.box10", Value::Money(d(4_000)));
    g2.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g2.set_value("us.dcare.expenses_paid_2025", Value::Money(d(2_000)));
    g2.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(6_000)));
    g2.set_value("us.mfs.lived_apart_last_6_months", Value::Bool(false));
    g2.set_value("us.spouse.dcare.earned_income", Value::Money(d(40_000)));
    g2.set_value("us.eic.opt_out", Value::Bool(true));

    assert!(!g2.get_bool("us.f2441.box_a"));
    assert_eq!(g2.get_money("us.f2441.l21"), d(2_500));
    assert_eq!(g2.get_money("us.f2441.l25"), d(2_500));
    assert_eq!(g2.get_money("us.f2441.l26"), d(1_500)); // 4,000 - 2,500
    assert_eq!(g2.get_money("us.f2441.l6"), d(0));
    assert_eq!(g2.get_money("us.f2441.l11"), d(0));
}

#[test]
fn f2441_missing_answers_are_asked_not_assumed() {
    // A missing qualifying-person count used to default to one person ($3,000 limit).
    let mut g = graph_single(40_000);
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(4_000)));
    assert_eq!(g.get_money("us.f2441.l27"), d(0));
    assert_eq!(errors_for(&g, "us.dcare.qualifying_persons_count"), 1);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    assert_eq!(g.get_money("us.f2441.l27"), d(3_000));
    assert_eq!(errors_for(&g, "us.dcare.qualifying_persons_count"), 0);

    // Line 16 used to be invented as line 30 + line 15 when benefits were reported.
    g.set_value("us.w2.0.box10", Value::Money(d(2_000)));
    assert_eq!(errors_for(&g, "us.dcare.expenses_incurred_2025"), 1);
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(900)));
    assert_eq!(errors_for(&g, "us.dcare.expenses_incurred_2025"), 0);
    // i2441 (2025) p.5, line 16 example: $2,000 of benefits but only $900 incurred.
    assert_eq!(g.get_money("us.f2441.l17"), d(900));
}

#[test]
fn f2441_self_employment_losses_reduce_each_spouses_earned_income() {
    // i2441 (2025) p.4, Lines 4 and 5; p.5, Line 18. Each spouse's loss
    // reduces that spouse's wages before the credit and benefit exclusion limits.
    let mut g = graph_mfj(4_000, 3_000);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(2));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(6_000)));
    g.set_value("us.schc.0.exp.l18", Value::Money(d(2_000)));
    g.set_value("us.schc.1.owner", Value::Enum("spouse".into()));
    g.set_value("us.schc.1.exp.l18", Value::Money(d(2_500)));
    assert_eq!(g.get_money("us.f2441.l4"), d(2_000));
    assert_eq!(g.get_money("us.f2441.l5"), d(500));
    assert_eq!(g.get_money("us.f2441.l18"), d(2_000));
    assert_eq!(g.get_money("us.f2441.l19"), d(500));
    assert_eq!(g.get_money("us.f2441.l6"), d(500));

    g.set_value("us.schc.1.exp.l18", Value::Money(d(4_000)));
    assert_eq!(g.get_money("us.f2441.l5"), d(-1_000));
    assert_eq!(g.get_money("us.f2441.l6"), Money::ZERO);
}

#[test]
fn f2441_carryover_only_benefits_reduce_the_credit_limit() {
    // f2441 (2025) lines 13, 28-31: Part III applies to grace-period benefits
    // even when no new benefits were reported in W-2 box 10.
    let mut g = graph_single(40_000);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.grace_period_used", Value::Money(d(1_000)));
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(4_000)));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(3_000)));
    assert_eq!(g.get_money("us.f2441.l25"), d(1_000));
    assert_eq!(g.get_money("us.f2441.l3"), d(2_000));
}

// =============================================================================
// Form 8863 Tests
// =============================================================================

#[test]
fn f8863_pub970_jack_and_kay() {
    // Pub 970 (2025) p.19, Jack and Kay
    // MFJ, MAGI 70,000; dependent junior; QEE 4,300.
    // Expected: l27 4,000; l30 2,500; l6 1.000; l7 2,500; l8 1,000; l9 1,500.
    let mut g = graph_mfj(35_000, 35_000);
    aotc_student(&mut g, 4_300);

    assert_eq!(g.get_money("us.f8863.0.aqee"), d(4_300));
    assert_eq!(g.get_money("us.f8863.0.l27"), d(4_000));
    assert_eq!(g.get_money("us.f8863.0.l28"), d(2_000));
    assert_eq!(g.get_money("us.f8863.0.l29"), d(500));
    assert_eq!(g.get_money("us.f8863.0.l30"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l1"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l2"), d(180_000));
    assert_eq!(g.get_money("us.f8863.l3"), d(70_000));
    assert_eq!(g.get_money("us.f8863.l4"), d(110_000));
    assert_eq!(g.get_rate("us.f8863.l6").unwrap(), Rate::ONE);
    assert_eq!(g.get_money("us.f8863.l7"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l8"), d(1_000));
    assert_eq!(g.get_money("us.f8863.l9"), d(1_500));
    assert_eq!(g.get_money("us.f1040.l29"), d(1_000));
}

#[test]
fn f8863_pub970_aotc_phaseout() {
    // Pub 970 (2025) p.20, phaseout
    // MFJ, MAGI 165,000; QEE 5,000 (AOTC).
    // Expected: tentative 2,500; l4 15,000; l6 0.750; l7 1,875; l8 750; l9 1,125.
    let mut g = graph_mfj(82_500, 82_500);
    aotc_student(&mut g, 5_000);

    assert_eq!(g.get_money("us.f8863.0.l30"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l1"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l4"), d(15_000));
    assert_eq!(g.get_rate("us.f8863.l6").unwrap(), pct("75"));
    assert_eq!(g.get_money("us.f8863.l7"), d(1_875));
    assert_eq!(g.get_money("us.f8863.l8"), d(750));
    assert_eq!(g.get_money("us.f8863.l9"), d(1_125));
}

#[test]
fn f8863_pub970_bruce_and_toni_llc() {
    // Pub 970 (2025) p.28, Bruce and Toni
    // MFJ, MAGI 75,000; Toni (has bachelor's) QEE 5,000 -> LLC.
    // Expected: l12 1,000; l18 1,000.
    let mut g = graph_mfj(37_500, 37_500);
    llc_student(&mut g, 5_000);

    assert_eq!(g.get_money("us.f8863.0.l30"), d(0));
    assert_eq!(g.get_money("us.f8863.0.l31"), d(5_000));
    assert_eq!(g.get_money("us.f8863.l10"), d(5_000));
    assert_eq!(g.get_money("us.f8863.l11"), d(5_000));
    assert_eq!(g.get_money("us.f8863.l12"), d(1_000));
    assert_eq!(g.get_money("us.f8863.l18"), d(1_000));
}

#[test]
fn f8863_pub970_llc_phaseout() {
    // Pub 970 (2025) p.29, LLC phaseout
    // MFJ, MAGI 161,000; QEE 6,600 (LLC).
    // Expected: l12 1,320; l17 0.950; l18 1,254.
    let mut g = graph_mfj(80_500, 80_500);
    llc_student(&mut g, 6_600);

    assert_eq!(g.get_money("us.f8863.l11"), d(6_600));
    assert_eq!(g.get_money("us.f8863.l12"), d(1_320));
    assert_eq!(g.get_rate("us.f8863.l17").unwrap(), pct("95"));
    assert_eq!(g.get_money("us.f8863.l18"), d(1_254));
}

#[test]
fn f8863_under_24_restriction() {
    // Single, age 20 (born 2005), student, earned income < 1/2 support, parent alive.
    // Refundable AOTC (line 8) must be 0; full line 7 shifts to line 9 (nonrefundable).
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("us.taxpayer.dob", Value::Date(Date::new(2005, 5, 10)));
    g.set_value("us.taxpayer.is_full_time_student", Value::Bool(true));
    g.set_value(
        "us.taxpayer.earned_income_under_half_support",
        Value::Bool(true),
    );
    g.set_value("us.taxpayer.parent_alive", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(15_000)));
    aotc_student(&mut g, 4_000);
    g.set_value("us.eic.opt_out", Value::Bool(true));

    assert!(g.get_bool("us.f8863.under_24_restricted"));
    assert_eq!(g.get_money("us.f8863.l7"), d(2_500));
    assert_eq!(g.get_money("us.f8863.l8"), d(0));
    assert_eq!(g.get_money("us.f8863.l9"), d(2_500));
}

#[test]
fn f8863_disqualifications_route_to_llc() {
    // 4 prior years of AOTC -> forces LLC
    let mut g1 = graph_single(40_000);
    aotc_student(&mut g1, 4_000);
    g1.set_value("us.edu.student.0.aotc_prior_years", Value::Integer(4));

    assert_eq!(g1.get_money("us.f8863.0.l30"), d(0));
    assert_eq!(g1.get_money("us.f8863.0.l31"), d(4_000));
    assert_eq!(g1.get_money("us.f8863.l1"), d(0));
    assert_eq!(g1.get_money("us.f8863.l12"), d(800)); // 20% of 4,000

    // Less than half-time enrollment -> forces LLC
    let mut g2 = graph_single(40_000);
    aotc_student(&mut g2, 4_000);
    g2.set_value("us.edu.student.0.half_time_degree", Value::Bool(false));

    assert_eq!(g2.get_money("us.f8863.0.l30"), d(0));
    assert_eq!(g2.get_money("us.f8863.0.l31"), d(4_000));

    // Completed 4 years before 2025 -> forces LLC
    let mut g3 = graph_single(40_000);
    aotc_student(&mut g3, 4_000);
    g3.set_value(
        "us.edu.student.0.completed_4_years_before_2025",
        Value::Bool(true),
    );

    assert_eq!(g3.get_money("us.f8863.0.l30"), d(0));
    assert_eq!(g3.get_money("us.f8863.0.l31"), d(4_000));
}

#[test]
fn f8863_phaseout_edges() {
    let mut g = graph_single(80_000);
    aotc_student(&mut g, 4_000);
    let mut check = |wages: i64, expected_ratio: &str| {
        g.set_value("us.w2.0.box1", Value::Money(d(wages)));
        assert_eq!(
            g.get_rate("us.f8863.l6").unwrap(),
            pct(expected_ratio),
            "wages {wages}"
        );
    };

    check(80_000, "100");
    check(85_000, "50");
    check(87_500, "25");
    check(90_000, "0");
    check(95_000, "0");
}

#[test]
fn f8863_unanswered_eligibility_is_asked_not_assumed() {
    // A missing half-time answer used to count as eligible for the AOTC.
    let mut g = graph_single(40_000);
    aotc_student(&mut g, 4_000);
    g.set_value("us.edu.student.0.half_time_degree", Value::Absent);
    assert_eq!(errors_for(&g, "us.edu.student.0.half_time_degree"), 1);
    assert_eq!(g.get_money("us.f8863.0.l30"), d(0));
    assert_eq!(g.get_money("us.f8863.0.l31"), d(0));

    // Choosing the lifetime learning credit makes the AOTC questions moot.
    g.set_value("us.edu.student.0.credit_choice", Value::Enum("llc".into()));
    assert_eq!(errors_for(&g, "us.edu.student.0.half_time_degree"), 0);
    assert_eq!(g.get_money("us.f8863.0.l31"), d(4_000));
}

#[test]
fn f8863_under_24_questions_are_asked() {
    // Age 20, single: whether the AOTC is refundable depends on questions 2-7.
    let mut g = graph_single(15_000);
    g.set_value("us.taxpayer.dob", Value::Date(Date::new(2005, 5, 10)));
    aotc_student(&mut g, 4_000);
    assert_eq!(errors_for(&g, "us.taxpayer.is_full_time_student"), 1);
    // Until answered, the credit stays nonrefundable, the smaller result.
    assert_eq!(g.get_money("us.f8863.l8"), d(0));
    g.set_value("us.taxpayer.is_full_time_student", Value::Bool(false));
    assert_eq!(errors_for(&g, "us.taxpayer.is_full_time_student"), 0);
    assert!(!g.get_bool("us.f8863.under_24_restricted"));
    assert_eq!(g.get_money("us.f8863.l8"), d(1_000));
}

#[test]
fn f2441_spouse_taxable_benefits_and_allocation_boundaries() {
    // i2441 pp.4-5: spouse-owned taxable benefits belong to spouse's line 5,
    // while lines 18/19 exclude the benefits not already in W-2 wages.
    let mut g = graph_mfj(10_000, 1_000);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_incurred_2025", Value::Money(d(500)));
    g.set_value("us.w2.1.box10", Value::Money(d(5_000)));
    assert!(errors_for(&g, "us.spouse.dcare.benefits_in_box1") > 0);
    g.set_value(
        "us.spouse.dcare.benefits_in_box1",
        Value::Money(Money::ZERO),
    );
    assert_eq!(errors_for(&g, "us.spouse.dcare.benefits_in_box1"), 0);
    assert_eq!(g.get_money("us.f2441.l26"), d(4_500));
    assert_eq!(g.get_money("us.f2441.l4"), d(10_000));
    assert_eq!(g.get_money("us.f2441.l5"), d(5_500));
    assert_eq!(g.get_money("us.f2441.l19"), d(1_000));
    g.set_value("us.w2.0.box10", Value::Money(d(200)));
    g.set_value(
        "us.taxpayer.dcare.benefits_in_box1",
        Value::Money(Money::ZERO),
    );
    assert!(g.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && d.ids
                .contains(&"us.dcare.taxable_benefit_allocation".into())
    }));
    g.set_value("us.w2.0.box10", Value::Money(Money::ZERO));
    assert!(!g.get_diagnostics().iter().any(|d| {
        d.ids
            .contains(&"us.dcare.taxable_benefit_allocation".into())
    }));
}

#[test]
fn f2441_monthly_income_and_other_wage_boundaries_clear_after_correction() {
    // i2441 p.4 requires a monthly maximum, not a maximum of annual totals.
    let mut g = graph_mfj(30_000, 1_000);
    g.set_value("us.dcare.qualifying_persons_count", Value::Integer(1));
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(d(3_000)));
    g.set_value("us.spouse.dcare.student_disabled_months", Value::Integer(5));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.ids.contains(&"us.dcare.monthly_earned_income".into()))
    );
    g.set_value("us.w2.1.box1", Value::Money(Money::ZERO));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.monthly_earned_income".into()))
    );
    assert_eq!(g.get_money("us.f2441.l5"), d(1_250));
    // Zero net annual earnings still need monthly data if wages and an SE loss cancel.
    g.set_value("us.w2.1.box1", Value::Money(d(1_000)));
    g.set_value("us.schc.0.owner", Value::Enum("spouse".into()));
    g.set_value("us.schc.0.exp.l18", Value::Money(d(1_000)));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.monthly_earned_income".into()))
    );
    g.set_value("us.w2.1.box1", Value::Money(Money::ZERO));
    g.set_value("us.schc.0.exp.l18", Value::Money(Money::ZERO));
    g.set_value("us.household_employee_wages", Value::Money(d(400)));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.other_earned_income".into()))
    );
    g.set_value("us.household_employee_wages", Value::Money(Money::ZERO));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.other_earned_income".into()))
    );
    g.set_value("us.w2.1.box1", Value::Money(d(1_000)));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.monthly_earned_income".into()))
    );
    g.set_value("us.dcare.expenses_paid_2025", Value::Money(Money::ZERO));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.dcare.monthly_earned_income".into()))
    );
}

#[test]
fn f8863_requires_all_common_and_aotc_eligibility_evidence() {
    // i8863 pp.1-4. Removing any confirmation blocks both final transfers;
    // a failed AOTC-only requirement does not silently select LLC instead.
    let mut g = graph_single(50_000);
    aotc_student(&mut g, 4_000);
    for id in [
        "us.edu.filer_not_claimed_confirmed",
        "us.edu.residency_confirmed",
        "us.edu.filer_tin_confirmed",
        "us.edu.student.0.eligible_person_confirmed",
        "us.edu.student.0.tin_by_due_date_confirmed",
        "us.edu.student.0.institution_eligible_confirmed",
        "us.edu.student.0.form_1098t_requirement_confirmed",
        "us.edu.student.0.aotc_ein_confirmed",
    ] {
        g.set_value(id, Value::Absent);
        assert!(errors_for(&g, id) > 0, "{id}");
        assert_eq!(g.get_money("us.f8863.l8"), Money::ZERO);
        assert_eq!(g.get_money("us.f8863.l19"), Money::ZERO);
        g.set_value(id, Value::Bool(false));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported && d.ids.iter().any(|v| v == id)),
            "{id}"
        );
        g.set_value(id, Value::Bool(true));
        assert_eq!(g.get_money("us.f8863.l8"), d(1_000));
    }
    g.set_value("us.edu.student.0.credit_choice", Value::Enum("llc".into()));
    g.set_value("us.edu.student.0.aotc_ein_confirmed", Value::Absent);
    assert_eq!(errors_for(&g, "us.edu.student.0.aotc_ein_confirmed"), 0);
    assert_eq!(g.get_money("us.f8863.l19"), d(800));
}

#[test]
fn credit_interview_uses_typed_questions_and_detailed_evidence_help() {
    use t4a_model::QuestionKind;
    let mut g = Graph::new();
    let mut interview = InterviewRegistry::new();
    register(&mut g, &mut interview).unwrap();
    for (id, kind) in [
        ("us.dcare.qualifying_persons_count", QuestionKind::Count),
        (
            "us.spouse.dcare.student_disabled_months",
            QuestionKind::Count,
        ),
        ("us.edu.student.0.half_time_degree", QuestionKind::Bool),
        ("us.edu.student.0.credit_choice", QuestionKind::Choice),
        (
            "us.edu.student.0.tin_by_due_date_confirmed",
            QuestionKind::Bool,
        ),
    ] {
        let q = interview.questions().iter().find(|q| q.fact == id).unwrap();
        assert_eq!(q.kind, kind, "{id}");
    }
    let q = interview
        .questions()
        .iter()
        .find(|q| q.fact == "us.edu.student.0.form_1098t_requirement_confirmed")
        .unwrap();
    assert!(q.help.as_deref().unwrap().contains("January 31, 2026"));
}
