//! Examples read from the hash-pinned IRS Publication 596 (2025), printed pp.5–23.
//! Narrative examples test the stated eligibility conclusion; amounts are asserted only
//! where the publication supplies them. Interview conclusions (e.g. another taxpayer's
//! filing requirement) are supplied as facts, not inferred from that person's return.
use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn amount(g: &mut Graph, id: &str, dollars: i64) {
    g.set_value(id, Value::Money(Money::from_dollars(dollars)));
}
fn flag(g: &mut Graph, id: &str, yes: bool) {
    g.set_value(id, Value::Bool(yes));
}
fn date(g: &mut Graph, id: &str, date: &str) {
    g.set_value(id, Value::Date(date.parse().unwrap()));
}
fn text(g: &mut Graph, id: &str, value: &str) {
    g.set_value(id, Value::Enum(value.into()));
}
fn graph(status: &str, wages: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    text(&mut g, "us.filing_status", status);
    text(
        &mut g,
        "us.taxpayer.marital_status_dec31",
        if status == "single" {
            "never_married"
        } else {
            "married"
        },
    );
    date(&mut g, "us.taxpayer.dob", "1985-06-15");
    date(&mut g, "us.spouse.dob", "1985-06-15");
    for id in [
        "us.taxpayer.ssn_valid_for_eic",
        "us.spouse.ssn_valid_for_eic",
        "us.main_home_in_us_over_half_year",
        "us.taxpayer.ssn_valid_for_employment",
        "us.spouse.ssn_valid_for_employment",
    ] {
        flag(&mut g, id, true);
    }
    text(&mut g, "us.eic.prior_disallowance", "none");
    amount(&mut g, "us.w2.0.box1", wages);
    g
}
fn child(g: &mut Graph, n: usize, relationship: &str, dob: &str) {
    let p = format!("us.person.{n}");
    text(g, &format!("{p}.relationship"), relationship);
    date(g, &format!("{p}.dob"), dob);
    text(g, &format!("{p}.citizenship"), "us_citizen");
    g.set_value(
        format!("{p}.months_lived_with_taxpayer"),
        Value::Integer(12),
    );
    for field in [
        "eic_home_in_us_confirmed",
        "ssn_valid_for_eic",
        "ssn_valid_for_employment",
        "has_valid_tin",
    ] {
        flag(g, &format!("{p}.{field}"), true);
    }
}
fn children(g: &Graph, expected: i64) {
    assert_eq!(g.get_value("us.eic.n_children"), &Value::Integer(expected));
}
fn credit(g: &Graph, expected: i64) {
    assert_eq!(
        g.get_value("us.eic.credit"),
        &Value::Money(Money::from_dollars(expected))
    );
}
fn eligible(g: &Graph, expected: bool) {
    assert_eq!(g.get_value("us.eic.eligible"), &Value::Bool(expected));
}

#[test]
fn pub596_chapter6_jamie_and_greys() {
    // Printed pp.22–23 states AGI $24,400, overlooking taxable Social Security.
    // The SS worksheet gives (24,400 + 7,000/2 - 25,000)/2 = 1,450.
    // Correct AGI is $25,850; the publication's no-EIC conclusion is unchanged.
    let mut g = graph("single", 17_000);
    date(&mut g, "us.taxpayer.dob", "1962-06-15");
    amount(&mut g, "us.ssa-1099.0.box5", 7_000);
    amount(&mut g, "us.pension.taxable", 7_400);
    assert_eq!(
        g.get_value("us.f1040.l11b"),
        &Value::Money(Money::from_dollars(25_850))
    );
    credit(&g, 0);

    let mut g = graph("mfj", 15_000);
    amount(&mut g, "us.w2.1.box1", 18_030);
    text(&mut g, "us.w2.1.person", "spouse");
    amount(&mut g, "us.1099-int.0.box1", 525);
    child(&mut g, 0, "son", "2015-06-15");
    child(&mut g, 1, "daughter", "2017-06-15");
    for (id, expected) in [
        ("us.eic.earned_income", 33_030),
        ("us.f1040.l11b", 33_555),
        ("us.f1040.ws.eic_a.l2", 6_614),
        ("us.f1040.ws.eic_a.l5", 6_498),
        ("us.f1040.ws.eic_a.l6", 6_498),
        ("us.f1040.l27a", 6_498),
    ] {
        assert_eq!(
            g.get_value(id),
            &Value::Money(Money::from_dollars(expected)),
            "{id}"
        );
    }
    credit(&g, 6_498);
}

#[test]
fn pub596_rule1_agi_and_rule8_foster_age_joint_return_examples() {
    // p.5 Rule 1: the $53,000 single parent exceeds $50,434; MFJ is below $57,554.
    let mut g = graph("single", 53_000);
    child(&mut g, 0, "son", "2015-06-15");
    credit(&g, 0);
    text(&mut g, "us.filing_status", "mfj");
    eligible(&g, true);
    // p.10 Dean: placement by an authorized agency is the foster_child interview fact.
    let mut g = graph("single", 9_000);
    child(&mut g, 0, "foster_child", "2013-06-15");
    children(&g, 1);
    // pp.10/12 age examples 1–3: Sam 19; Blake 23, student, older than both spouses.
    date(&mut g, "us.person.0.dob", "2006-12-10");
    children(&g, 0);
    flag(&mut g, "us.person.0.is_full_time_student", true);
    children(&g, 1);
    text(&mut g, "us.filing_status", "mfj");
    text(&mut g, "us.person.0.relationship", "brother");
    date(&mut g, "us.person.0.dob", "2002-06-15");
    date(&mut g, "us.taxpayer.dob", "2004-06-15");
    date(&mut g, "us.spouse.dob", "2004-06-15");
    children(&g, 0);
    date(&mut g, "us.spouse.dob", "2000-06-15");
    children(&g, 1);
    // p.13 joint-return examples 1–3: refund of withheld taxes qualifies; AOTC does not.
    let mut g = graph("single", 9_000);
    child(&mut g, 0, "daughter", "2007-06-15");
    flag(&mut g, "us.person.0.is_married", true);
    flag(
        &mut g,
        "us.person.0.married_dependency_exception_confirmed",
        true,
    );
    flag(&mut g, "us.person.0.files_joint_return", true);
    for refund_only in [false, true, false] {
        flag(
            &mut g,
            "us.person.0.joint_return_filed_only_for_refund",
            refund_only,
        );
        children(&g, i64::from(refund_only));
    }
}

#[test]
fn pub596_rule9_parent_grandparent_examples_1_through_7() {
    // pp.14–15: grandparent's claim is allowed only when no parent claims and AGI exceeds parent.
    for (own_agi, parent_agi, parent_claims, expected) in [
        (22_000, 9_000, false, 1),
        (22_000, 25_000, false, 0),
        (22_000, 9_000, true, 0),
        (22_000, 50_500, false, 0),
    ] {
        let mut g = graph("single", own_agi);
        child(&mut g, 0, "grandchild", "2023-06-15");
        for (field, value) in [
            ("has_competing_claim", true),
            ("taxpayer_is_parent", false),
            ("other_claimant_is_parent", true),
            ("other_parent_claims", parent_claims),
            ("parent_can_claim", true),
        ] {
            flag(&mut g, &format!("us.person.0.{field}"), value);
        }
        amount(&mut g, "us.person.0.max_eligible_parent_agi", parent_agi);
        amount(&mut g, "us.person.0.other_claimant_agi", parent_agi);
        children(&g, expected);
    }
    // Examples 1,3,6: parent prevails over competing grandparent even with lower AGI.
    for grandparent_agi in [22_000, 50_000] {
        let mut g = graph("single", 9_000);
        child(&mut g, 0, "son", "2023-06-15");
        flag(&mut g, "us.person.0.has_competing_claim", true);
        flag(&mut g, "us.person.0.taxpayer_is_parent", true);
        flag(&mut g, "us.person.0.other_claimant_is_parent", false);
        amount(&mut g, "us.person.0.other_claimant_agi", grandparent_agi);
        children(&g, 1);
    }
    // Example 4: parent claims one, grandparent the other two; selected people are independent.
    let mut g = graph("single", 22_000);
    for n in 0..2 {
        child(&mut g, n, "grandchild", "2020-06-15");
    }
    children(&g, 2);
    // Example 5: an 18-year-old parent who is another taxpayer's QC cannot claim EIC.
    let mut g = graph("single", 9_000);
    date(&mut g, "us.taxpayer.dob", "2007-06-15");
    child(&mut g, 0, "son", "2023-06-15");
    flag(&mut g, "us.taxpayer.is_qualifying_child_of_another", true);
    credit(&g, 0);
}

#[test]
fn pub596_rule9_separated_unmarried_and_nonparent_examples_8_through_12() {
    // p.15 examples 8–9: separated August 1, no written separation agreement: MFS barred.
    for nights in [273, 304] {
        let mut g = graph("mfs", 12_000);
        child(&mut g, 0, "son", "2015-06-15");
        flag(&mut g, "us.mfs.separated_spouse_rule", false);
        g.set_value("us.person.0.nights_with_taxpayer", Value::Integer(nights));
        credit(&g, 0);
    }
    // Examples 10–11: unmarried parents agree lower-AGI parent claims; if both claim,
    // equal nights resolve to the higher-AGI parent and the loser may use self-only EIC.
    let mut g = graph("single", 12_000);
    child(&mut g, 0, "son", "2020-06-15");
    children(&g, 1);
    flag(&mut g, "us.person.0.has_competing_claim", true);
    flag(&mut g, "us.person.0.taxpayer_is_parent", true);
    flag(&mut g, "us.person.0.other_claimant_is_parent", true);
    flag(&mut g, "us.person.0.other_parent_claims", true);
    g.set_value("us.person.0.nights_with_taxpayer", Value::Integer(365));
    g.set_value("us.person.0.nights_with_other_parent", Value::Integer(365));
    amount(&mut g, "us.person.0.other_claimant_agi", 14_000);
    children(&g, 0);
    eligible(&g, true);
    // Example 12: competing nonparents, Morgan lives with neither parent; $15,000 > $9,300.
    let mut g = graph("single", 9_300);
    child(&mut g, 0, "niece", "2015-06-15");
    flag(&mut g, "us.person.0.has_competing_claim", true);
    flag(&mut g, "us.person.0.taxpayer_is_parent", false);
    flag(&mut g, "us.person.0.other_claimant_is_parent", false);
    flag(&mut g, "us.person.0.parent_can_claim", false);
    amount(&mut g, "us.person.0.other_claimant_agi", 15_000);
    children(&g, 0);
}

#[test]
fn pub596_rules10_and13_other_taxpayer_return_examples() {
    // pp.16–17 Rule 10: 22-year-old student with child, wages $5,700.
    // pp.18–19 Rule 13: disabled taxpayer 26/$5,000 or 27/$13,000.
    // No return required / refund-only return => not another taxpayer's QC;
    // claiming EIC on parent's return removes that exception (example 3 in both rules).
    for (dob, wages, has_child) in [
        ("2003-06-15", 5_700, true),
        ("1999-06-15", 5_000, false),
        ("1998-06-15", 13_000, false),
    ] {
        let mut g = graph("single", wages);
        date(&mut g, "us.taxpayer.dob", dob);
        if has_child {
            child(&mut g, 0, "son", "2023-06-15");
        }
        for other_qc in [true, false, false, true] {
            flag(
                &mut g,
                "us.taxpayer.is_qualifying_child_of_another",
                other_qc,
            );
            eligible(&g, !other_qc);
        }
    }
}

#[test]
fn pub596_rule11_age_and_deceased_spouse_examples() {
    let mut g = graph("single", 7_500);
    date(&mut g, "us.taxpayer.dob", "1997-06-15"); // age 28 example
    eligible(&g, true);
    text(&mut g, "us.filing_status", "mfj");
    date(&mut g, "us.taxpayer.dob", "2002-06-15");
    date(&mut g, "us.spouse.dob", "1998-06-15"); // 23 and 27
    eligible(&g, true);
    date(&mut g, "us.taxpayer.dob", "1958-06-15"); // 67
    date(&mut g, "us.spouse.dob", "1960-11-15");
    date(&mut g, "us.spouse.date_of_death", "2025-08-15");
    eligible(&g, true); // spouse died before 65th birthday
    date(&mut g, "us.spouse.dob", "2000-02-14");
    date(&mut g, "us.spouse.date_of_death", "2025-02-13");
    eligible(&g, true); // age 25 day before birthday
    date(&mut g, "us.spouse.date_of_death", "2025-02-12");
    eligible(&g, false);
}

#[test]
fn pub596_rule12_dependency_and_joint_return_examples() {
    let mut g = graph("single", 7_500);
    date(&mut g, "us.taxpayer.dob", "2000-06-15");
    eligible(&g, true);
    amount(&mut g, "us.w2.0.box1", 2_000);
    flag(&mut g, "us.taxpayer.can_be_claimed_as_dependent", true);
    credit(&g, 0); // parents could claim even if they choose not to
    // p.18 joint-return examples: refund-only means dependent; claiming EIC does not.
    let mut g = graph("mfj", 800);
    date(&mut g, "us.taxpayer.dob", "1999-06-15");
    flag(&mut g, "us.taxpayer.can_be_claimed_as_dependent", true);
    flag(&mut g, "us.eic.opt_out", true); // joint return claims withholding refund only
    credit(&g, 0);
    flag(&mut g, "us.taxpayer.can_be_claimed_as_dependent", false);
    flag(&mut g, "us.eic.opt_out", false); // claiming EIC removes the dependency exception
    credit(&g, 63);
}

#[test]
fn pub596_chapter5_disallowance_examples() {
    // pp.21–22 examples 1–5. The interview classifies the year to which a final
    // determination applies; future-year bans do not prevent the 2025 claim.
    for state in [
        "none",
        "8862_required",
        "none",
        "banned_2yr",
        "none",
        "banned_10yr",
    ] {
        let mut g = graph("single", 9_000);
        child(&mut g, 0, "son", "2020-06-15");
        text(&mut g, "us.eic.prior_disallowance", state);
        if state == "none" {
            eligible(&g, true);
        } else {
            credit(&g, 0);
            if state == "8862_required" {
                g.recompute_all();
                assert!(g.get_diagnostics().iter().any(
                    |d| d.message.contains("8862") || d.message.contains("prior_disallowance")
                ));
            }
        }
    }
}

fn line(g: &Graph, id: &str, expected: i64) {
    assert_eq!(
        g.get_value(id),
        &Value::Money(Money::from_dollars(expected)),
        "{id}"
    );
}
fn unsupported(g: &mut Graph, id: &str) -> bool {
    g.recompute_all();
    g.get_diagnostics()
        .iter()
        .any(|d| d.severity == t4a_graph::Severity::Unsupported && d.ids.iter().any(|i| i == id))
}

#[test]
fn phase_in_plateau_and_phase_out_edges() {
    // i1040gi (2025) Step 1, Worksheet A lines 2-6 and the EIC Table, single, one child.
    for (wages, expected) in [
        (12_650, 4_310), // last phase-in row 12,650-12,700
        (12_700, 4_328), // plateau: maximum credit
        (23_349, 4_328), // AGI below 23,350: Worksheet A line 5 stays blank
        (23_350, 4_324), // first phase-out row
        (50_433, 3),     // p.57 footnote band 50,400-50,434
        (50_434, 0),     // Step 1: AGI not less than 50,434
    ] {
        let mut g = graph("single", wages);
        child(&mut g, 0, "son", "2015-06-15");
        credit(&g, expected);
        eligible(&g, wages < 50_434);
    }
    let mut g = graph("single", 23_349);
    child(&mut g, 0, "son", "2015-06-15");
    assert_eq!(g.get_value("us.f1040.ws.eic_a.l5"), &Value::Absent);
}

#[test]
fn investment_income_limit_edge_and_form_4797_path() {
    // i1040gi (2025) p.40 Step 2: more than $11,950 stops unless Form 4797 (Worksheet 1).
    let mut g = graph("single", 20_000);
    child(&mut g, 0, "son", "2015-06-15");
    amount(&mut g, "us.1099-int.0.box1", 11_950);
    line(&g, "us.eic.investment_income", 11_950);
    line(&g, "us.f1040.ws.eic_a.l2", 4_328);
    line(&g, "us.f1040.ws.eic_a.l5", 2_950); // AGI 31,950
    credit(&g, 2_950);
    amount(&mut g, "us.1099-int.0.box1", 11_951);
    credit(&g, 0);
    assert!(!unsupported(&mut g, "us.f4797.l7"));
    g.set_value(
        "us.f4797.sale.0.property_type",
        Value::Enum("nondepreciable_1231".into()),
    );
    g.set_value("us.f4797.sale.0.held_over_1_year", Value::Bool(true));
    amount(&mut g, "us.f4797.sale.0.gross_sales_price", 1_500);
    amount(&mut g, "us.f4797.sale.0.cost_basis", 1_000);
    line(&g, "us.f4797.l7", 500);
    assert!(unsupported(&mut g, "us.f4797.l7"));
    amount(&mut g, "us.1099-int.0.box1", 100);
    assert!(!unsupported(&mut g, "us.f4797.l7"));
    // Step 2 q.4: Schedule E / Form 8814 / passive income need Pub 596 Worksheet 1.
    flag(&mut g, "us.eic.worksheet1_required", true);
    credit(&g, 0);
    assert!(unsupported(&mut g, "us.eic.worksheet1_required"));
}

#[test]
fn worksheet_b_profit_and_loss() {
    // Worksheet B Part 1: single, one child, Schedule C profit 20,000.
    // Sch SE: 18,470 net earnings; SE tax 2,290 + 536 = 2,826; line 13 = 1,413.
    let mut g = graph("single", 0);
    g.set_value("us.w2.0.box1", Value::Absent);
    child(&mut g, 0, "son", "2015-06-15");
    amount(&mut g, "us.schc.0.gross_receipts", 20_000);
    for (id, expected) in [
        ("us.f1040.ws.eic_b.l1a", 20_000),
        ("us.f1040.ws.eic_b.l1d", 1_413),
        ("us.f1040.ws.eic_b.l1e", 18_587),
        ("us.f1040.ws.eic_b.l4b", 18_587),
        ("us.f1040.l11b", 18_587),
        ("us.f1040.ws.eic_b.l7", 4_328), // row 18,550-18,600
        ("us.f1040.ws.eic_b.l11", 4_328),
        ("us.f1040.l27a", 4_328),
    ] {
        line(&g, id, expected);
    }
    // Part 2: MFJ, no child; spouse's Schedule C loss (no Schedule SE) reduces earned income.
    let mut g = graph("mfj", 9_000);
    text(&mut g, "us.schc.0.owner", "spouse");
    amount(&mut g, "us.schc.0.other_expenses", 2_000);
    line(&g, "us.f1040.ws.eic_b.l1a", 0);
    line(&g, "us.f1040.ws.eic_b.l2b", -2_000);
    line(&g, "us.f1040.ws.eic_b.l4b", 7_000);
    credit(&g, 537); // MFJ / 0 children row 7,000-7,050
    // Earned income of zero or less: no credit.
    amount(&mut g, "us.schc.0.other_expenses", 9_000);
    credit(&g, 0);
}

#[test]
fn separated_spouse_rule_uses_the_single_column() {
    // i1040gi (2025) p.41 Step 3 q.3-5, p.44 special rule; table ★ note: MFS uses this column.
    let mut g = graph("mfs", 30_000);
    child(&mut g, 0, "son", "2015-06-15");
    flag(&mut g, "us.mfs.separated_spouse_rule", true);
    credit(&g, 3_261); // MFJ column would be 4,328
    flag(&mut g, "us.mfs.separated_spouse_rule", false);
    credit(&g, 0);
    // Step 4 q.1: a married person filing separately without a qualifying child stops.
    let mut g = graph("mfs", 9_000);
    flag(&mut g, "us.mfs.separated_spouse_rule", true);
    credit(&g, 0);
}

#[test]
fn step5_combat_pay_and_medicaid_waiver_elections() {
    // i1040gi (2025) p.42 Step 5 lines 2 and 4; Pub 596 (2025) p.20.
    let mut g = graph("single", 5_000);
    child(&mut g, 0, "son", "2015-06-15");
    amount(&mut g, "us.nontaxable_combat_pay", 5_000);
    credit(&g, 1_709); // earned income 5,000
    flag(&mut g, "us.eic.include_combat_pay_election", true);
    line(&g, "us.f1040.ws.eic_step5.l4", 5_000);
    credit(&g, 3_409); // earned income 10,000; AGI 5,000 leaves line 5 blank

    let mut g = graph("single", 10_000);
    child(&mut g, 0, "son", "2015-06-15");
    amount(&mut g, "us.medicaid_waiver_exclusion", 4_000);
    line(&g, "us.f1040.l11b", 6_000);
    line(&g, "us.f1040.ws.eic_step5.l2", 4_000);
    credit(&g, 2_049); // earned income 6,000
    flag(&mut g, "us.eic.include_medicaid_election", true);
    credit(&g, 3_409); // earned income 10,000
}

#[test]
fn boundaries_are_explicit_unsupported_diagnostics() {
    let mut g = graph("single", 9_000);
    child(&mut g, 0, "son", "2015-06-15");
    flag(&mut g, "us.w2.0.box13.statutory", true);
    credit(&g, 0);
    assert!(unsupported(&mut g, "us.w2.*.box13.statutory"));
    // A qualifying child without a valid SSN: self-only EIC is not implemented.
    let mut g = graph("single", 9_000);
    child(&mut g, 0, "son", "2015-06-15");
    flag(&mut g, "us.person.0.ssn_valid_for_eic", false);
    children(&g, 0);
    credit(&g, 0);
    assert!(unsupported(&mut g, "us.person.*.ssn_valid_for_eic"));
    // Born and died in 2025 without an SSN still counts (Pub 596 (2025) p.13).
    flag(
        &mut g,
        "us.person.0.eic_born_died_without_ssn_confirmed",
        true,
    );
    children(&g, 1);
}

#[test]
fn schedule_eic_child_lines() {
    // f1040sei (2025) lines 3-6.
    let mut g = graph("mfj", 20_000);
    child(&mut g, 0, "son", "2016-06-15");
    child(&mut g, 1, "daughter", "2004-02-01");
    flag(&mut g, "us.person.1.is_full_time_student", true);
    g.set_value("us.person.1.months_lived_with_taxpayer", Value::Integer(6));
    assert_eq!(g.get_value("us.scheic.l3.0"), &Value::Integer(2016));
    assert_eq!(g.get_value("us.scheic.l4a.0"), &Value::Absent);
    assert_eq!(g.get_value("us.scheic.l5.0"), &Value::Enum("son".into()));
    assert_eq!(g.get_value("us.scheic.l6.0"), &Value::Integer(12));
    assert_eq!(g.get_value("us.scheic.l3.1"), &Value::Integer(2004));
    assert_eq!(g.get_value("us.scheic.l4a.1"), &Value::Bool(true));
    assert_eq!(g.get_value("us.scheic.l6.1"), &Value::Integer(7));
    assert_eq!(g.get_value("us.scheic.l3.2"), &Value::Absent);
}

#[test]
fn unanswered_child_questions_are_asked_not_treated_as_no_child() {
    // A child who meets the relationship and age tests but whose U.S.-home and SSN
    // questions are unanswered used to drop out silently, leaving EIC at $0.
    let mut g = graph("single", 20_000);
    child(&mut g, 0, "son", "2015-03-01");
    for field in ["eic_home_in_us_confirmed", "ssn_valid_for_eic"] {
        g.set_value(format!("us.person.0.{field}"), Value::Absent);
    }
    let asked = |g: &Graph| {
        g.get_diagnostics()
            .iter()
            .filter(|d| d.severity == t4a_graph::Severity::Error)
            .flat_map(|d| d.ids.clone())
            .collect::<Vec<_>>()
    };
    eligible(&g, false);
    assert_eq!(asked(&g), vec!["us.person.0.eic_home_in_us_confirmed"]);

    flag(&mut g, "us.person.0.eic_home_in_us_confirmed", true);
    eligible(&g, false);
    assert_eq!(asked(&g), vec!["us.person.0.ssn_valid_for_eic"]);

    flag(&mut g, "us.person.0.ssn_valid_for_eic", true);
    assert!(asked(&g).is_empty());
    eligible(&g, true);
    children(&g, 1);

    // Electing out of EIC makes the questions moot.
    let mut g = graph("single", 20_000);
    child(&mut g, 0, "son", "2015-03-01");
    g.set_value("us.person.0.eic_home_in_us_confirmed", Value::Absent);
    flag(&mut g, "us.eic.opt_out", true);
    assert!(asked(&g).is_empty());
}
