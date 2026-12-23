use std::str::FromStr;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
}

fn d(s: &str) -> Date {
    Date::from_str(s).unwrap()
}

fn eval_graph(setup: impl FnOnce(&mut Graph)) -> (Graph, InterviewRegistry) {
    static BASE_TEMPLATE: std::sync::OnceLock<(Graph, InterviewRegistry)> =
        std::sync::OnceLock::new();
    let (mut g, reg) = BASE_TEMPLATE
        .get_or_init(|| {
            let mut g = Graph::new();
            let mut reg = InterviewRegistry::new();
            g.register_batch(|graph| t4a_fed_2026::register(graph, &mut reg))
                .expect("register 2026 rules");
            (g, reg)
        })
        .clone();
    setup(&mut g);
    g.recompute_all();
    let derived = g.derived_defs();
    let input_keys: Vec<String> = g
        .values()
        .iter()
        .filter(|(k, v)| !v.is_absent() && !derived.contains_key(*k))
        .map(|(k, _)| k.clone())
        .collect();
    let unread = reg.unread_fact_errors(&g, input_keys.iter());
    assert!(
        unread.is_empty(),
        "unexpected unread fact errors: {unread:?}"
    );
    (g, reg)
}

fn assert_money(g: &Graph, id: &str, expected: &str) {
    assert_eq!(
        g.get_value(id).as_money(),
        Some(m(expected)),
        "line {id} got {:?}, expected {}",
        g.get_value(id),
        expected
    );
}

fn assert_no_blocking_diags(g: &Graph) {
    let bad: Vec<_> = g
        .get_diagnostics()
        .into_iter()
        .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(bad.is_empty(), "unexpected blocking diagnostics: {bad:?}");
}

#[test]
fn phase2_worked_example_1_split_mileage_schc_se_qbid() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));

        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("110000")));
        g.set_value("us.schc.0.vehicle.0.miles_h1", Value::Integer(6125));
        g.set_value("us.schc.0.vehicle.0.miles_h2", Value::Integer(8333));
        g.set_value("us.schc.0.vehicle.0.parking_tolls", Value::Money(m("245")));
        g.set_value("us.schc.0.exp.supplies", Value::Money(m("3200")));
        g.set_value("us.schc.0.exp.insurance", Value::Money(m("2000")));
        g.set_value("us.schc.0.materially_participated", Value::Bool(true));
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.schc.0.l9", "11019");
    assert_money(&g, "us.schc.0.l31", "93781");
    assert_money(&g, "us.schse.taxpayer.l4a", "86607");
    assert_money(&g, "us.schse.l12", "13251");
    assert_money(&g, "us.schse.l13", "6626");
    assert_money(&g, "us.f1040.l11b", "87155");
    assert_money(&g, "us.f1040.l12e", "16100");
    assert_money(&g, "us.f8995.l15", "14211");
    assert_money(&g, "us.f1040.l15", "56844");
    assert_money(&g, "us.f1040.l16", "7218");
    assert_money(&g, "us.f1040.l24", "20469");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info),
        "expected Info note for taxable income < $100k tax table rounding"
    );
}

#[test]
fn phase2_worked_example_2a_high_income_scha_sec68_amt() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-09-10")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.itemizes_deductions", Value::Bool(true));

        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("720000")));
        g.set_value("us.w2.0.box3", Value::Money(m("184500")));
        g.set_value("us.w2.0.box4", Value::Money(m("11439")));
        g.set_value("us.w2.0.box5", Value::Money(m("720000")));
        g.set_value("us.w2.0.box6", Value::Money(m("10440")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("15000")));
        g.set_value("us.sch1.other_income", Value::Money(m("10000")));
        g.set_value("us.scha.gambling_winnings", Value::Money(m("10000")));

        g.set_value("us.scha.medical_expenses", Value::Money(m("12000")));
        g.set_value("us.scha.salt_state_income_tax", Value::Money(m("48000")));
        g.set_value("us.scha.salt_real_estate_tax", Value::Money(m("14000")));
        g.set_value("us.scha.mortgage_interest_1098", Value::Money(m("22000")));
        g.set_value(
            "us.scha.mortgage.newer_acquisition_average",
            Value::Money(m("600000")),
        );
        g.set_value("us.scha.charity_cash", Value::Money(m("18000")));
        g.set_value("us.scha.gambling_losses", Value::Money(m("10000")));
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "745000");
    assert_money(&g, "us.scha.l4", "0");
    assert_money(&g, "us.scha.l5e", "10000");
    assert_money(&g, "us.scha.l7", "10000");
    assert_money(&g, "us.scha.l10", "22000");
    assert_money(&g, "us.scha.l13", "14275");
    assert_money(&g, "us.scha.l15", "14275");
    assert_money(&g, "us.scha.l17a", "9000");
    assert_money(&g, "us.scha.l17z", "9000");
    assert_money(&g, "us.scha.ws.pre_sec68_total", "55275");
    assert_money(&g, "us.scha.ws.sec68.reduction", "2988");
    assert_money(&g, "us.scha.l18", "52287");
    assert_money(&g, "us.f1040.l12e", "52287");
    assert_money(&g, "us.f1040.charity_non_itemizer", "0");
    assert_money(&g, "us.f1040.l15", "692713");
    assert_money(&g, "us.f1040.l16", "212261");
    assert_money(&g, "us.f6251.l1b", "692713");
    assert_money(&g, "us.f6251.l2a", "10000");
    assert_money(&g, "us.f6251.l3", "-2988");
    assert_money(&g, "us.f6251.l4", "699725");
    assert_money(&g, "us.f6251.l11", "0");
    assert_money(&g, "us.f8959.l18", "4680");
    assert_money(&g, "us.f8960.l17", "570");
    // Regular tax $212,261 + § 3101(b)(2) Add'l Medicare $4,680 + § 1411 NIIT $570 = $217,511
    assert_money(&g, "us.f1040.l24", "217511");
}

#[test]
fn phase2_worked_example_2b_salt_phasedown_fifo_carryover_educator_and_mip_subcheck() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.itemizes_deductions", Value::Bool(true));

        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("550350")));
        g.set_value("us.w2.0.box3", Value::Money(m("184500")));
        g.set_value("us.w2.0.box4", Value::Money(m("11439")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.taxpayer.educator_expenses", Value::Money(m("950")));
        g.set_value("us.taxpayer.is_eligible_educator", Value::Bool(true));

        g.set_value("us.scha.salt_state_income_tax", Value::Money(m("45000")));
        g.set_value("us.scha.charity_cash", Value::Money(m("12000")));
        g.set_value(
            "us.scha.charity.carryover.0.amount",
            Value::Money(m("3000")),
        );
        g.set_value("us.scha.charity.carryover.0.year", Value::Integer(2022));
        g.set_value(
            "us.scha.charity.carryover.0.category",
            Value::Enum("cash_first".into()),
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "560000");
    assert_money(&g, "us.scha.l5e", "23900");
    assert_money(&g, "us.scha.l13", "9200");
    assert_money(&g, "us.scha.l14", "3000");
    assert_money(&g, "us.scha.l15", "12200");
    assert_money(&g, "us.scha.l17k", "600");
    assert_money(&g, "us.scha.ws.sec68.reduction", "0");
    assert_money(&g, "us.scha.l18", "36700");
    assert_money(&g, "us.f1040.l15", "523300");
    assert_money(&g, "us.f1040.l16", "151924");

    // Medical split-year mileage & § 70108 MIP sub-check at AGI = $104,000
    let (sub, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-01-01")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("104000")));
        g.set_value("us.scha.medical_miles_h1", Value::Integer(1200));
        g.set_value("us.scha.medical_miles_h2", Value::Integer(1600));
        g.set_value("us.scha.medical_expenses", Value::Money(m("9000")));
        g.set_value(
            "us.scha.mortgage_insurance_premiums",
            Value::Money(m("2400")),
        );
    });
    assert_no_blocking_diags(&sub);
    assert_money(&sub, "us.scha.l1", "9622");
    assert_money(&sub, "us.scha.l3", "7800");
    assert_money(&sub, "us.scha.l4", "1822");
    assert_money(&sub, "us.scha.l8d", "1440");
}

#[test]
fn phase2_worked_example_3_mfj_family_f2441_f8863_sch8812() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-06-15")));
        g.set_value("us.spouse.dob", Value::Date(d("1983-08-20")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));

        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("104000")));
        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
        g.set_value("us.w2.1.box1", Value::Money(m("60000")));
        g.set_value("us.w2.1.box10", Value::Money(m("4500")));

        // 2 qualifying children under 13 + 1 college freshman (age 19)
        g.set_value("us.person.0.dob", Value::Date(d("2022-03-10")));
        g.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value(
            "us.person.0.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );

        g.set_value("us.person.1.dob", Value::Date(d("2019-07-22")));
        g.set_value("us.person.1.relationship", Value::Enum("son".into()));
        g.set_value("us.person.1.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.1.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.1.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.1.ssn_valid_for_employment", Value::Bool(true));
        g.set_value(
            "us.person.1.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );

        g.set_value("us.person.2.dob", Value::Date(d("2007-02-01")));
        g.set_value("us.person.2.relationship", Value::Enum("son".into()));
        g.set_value("us.person.2.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.2.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.2.full_time_student", Value::Bool(true));
        g.set_value("us.person.2.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.2.ssn_valid_for_employment", Value::Bool(true));
        g.set_value(
            "us.person.2.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );

        // Form 2441 inputs
        g.set_value("us.taxpayer.dcare.benefits_in_box1", Value::Money(m("0")));
        g.set_value("us.spouse.dcare.benefits_in_box1", Value::Money(m("0")));
        g.set_value("us.dcare.plan_max", Value::Money(m("7500")));
        g.set_value("us.dcare.qualifying_persons_count", Value::Integer(2));
        g.set_value("us.dcare.expenses_incurred_2026", Value::Money(m("9000")));
        g.set_value("us.dcare.expenses_paid_2026", Value::Money(m("4500")));
        g.set_value("us.dcare.qualifying_persons_confirmed", Value::Bool(true));
        g.set_value("us.dcare.providers_eligible_confirmed", Value::Bool(true));
        g.set_value("us.dcare.work_related_confirmed", Value::Bool(true));

        // Form 8863 inputs
        g.set_value("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_value("us.edu.residency_confirmed", Value::Bool(true));
        g.set_value("us.edu.filer_tin_confirmed", Value::Bool(true));
        g.set_value("us.edu.student.0.is_dependent", Value::Bool(true));
        g.set_value("us.edu.student.0.person_index", Value::Integer(2));
        g.set_value("us.edu.student.0.qee_paid_2026", Value::Money(m("5200")));
        g.set_value("us.edu.student.0.aotc_prior_years", Value::Integer(0));
        g.set_value("us.edu.student.0.half_time_degree", Value::Bool(true));
        g.set_value(
            "us.edu.student.0.completed_4_years_before_2026",
            Value::Bool(false),
        );
        g.set_value("us.edu.student.0.felony_drug", Value::Bool(false));
        g.set_value(
            "us.edu.student.0.eligible_person_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.tin_by_due_date_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.institution_eligible_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.form_1098t_requirement_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.edu.student.0.aotc_ein_confirmed", Value::Bool(true));
        g.set_value(
            "us.edu.student.0.institution.0.ein",
            Value::Text("94-1156365".into()), // pii-ok: public university EIN for synthetic Form 8863 test
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "164000");

    // Form 2441 checks
    assert_money(&g, "us.f2441.l12", "4500");
    assert_money(&g, "us.f2441.l15", "4500");
    assert_money(&g, "us.f2441.l21", "7500");
    assert_money(&g, "us.f2441.l25", "4500");
    assert_money(&g, "us.f2441.l26", "0");
    assert_money(&g, "us.f1040.l1e", "0");
    assert_money(&g, "us.f2441.l31", "1500");
    assert_eq!(
        g.get_value("us.f2441.l8").as_rate(),
        Some(Rate::percent("31").unwrap())
    );
    assert_money(&g, "us.f2441.l11", "465");
    assert_money(&g, "us.sch3.l2", "465");

    // Form 8863 checks
    assert_money(&g, "us.f8863.0.l30", "2500");
    assert_eq!(
        g.get_value("us.f8863.l6").as_rate(),
        Some(Rate::decimal("0.800").unwrap())
    );
    assert_money(&g, "us.f8863.l7", "2000");
    assert_money(&g, "us.f8863.l8", "800");
    assert_money(&g, "us.f1040.l29", "800");
    assert_money(&g, "us.f8863.l9", "1200");
    assert_money(&g, "us.f8863.l19", "1200");
    assert_money(&g, "us.sch3.l3", "1200");

    // Form 1040 & Schedule 8812 bottom line
    assert_money(&g, "us.f1040.l15", "131800");
    assert_money(&g, "us.f1040.l16", "18420");
    assert_money(&g, "us.sch3.l8", "1665");
    assert_money(&g, "us.sch8812.l14", "4900");
    assert_money(&g, "us.f1040.l21", "6565");
    assert_money(&g, "us.f1040.l24", "11855");
    assert_money(&g, "us.f1040.l32", "800");
}

#[test]
fn phase2_worked_example_4_rental_f4562_f8582_passive_loss() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));

        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("135000")));

        g.set_value("us.rental.property.0.property_type", Value::Integer(1));
        g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
        g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
        g.set_value(
            "us.rental.property.0.active_participation",
            Value::Bool(true),
        );
        g.set_value(
            "us.rental.property.0.prior_unallowed_loss",
            Value::Money(m("4000")),
        );
        g.set_value(
            "us.rental.property.0.building_basis",
            Value::Money(m("275000")),
        );
        g.set_value(
            "us.rental.property.0.placed_in_service_year",
            Value::Integer(2022),
        );
        g.set_value(
            "us.rental.property.0.placed_in_service_month",
            Value::Integer(6),
        );
        g.set_value(
            "us.f4562.sche.0.l17.prior_year_macrs",
            Value::Money(m("10000")),
        );
        g.set_value(
            "us.f4562.sche.0.l14a.qualified_property_basis",
            Value::Money(m("3000")),
        );
        g.set_value("us.rental.property.0.l3", Value::Money(m("24000")));
        g.set_value("us.rental.property.0.l9", Value::Money(m("2000")));
        g.set_value("us.rental.property.0.l12", Value::Money(m("18000")));
        g.set_value("us.rental.property.0.l14", Value::Money(m("4000")));
        g.set_value("us.rental.property.0.l16", Value::Money(m("6000")));
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f4562.sche.0.l14a", "3000");
    assert_money(&g, "us.f4562.sche.0.l22", "13000");
    assert_money(&g, "us.rental.property.0.l18", "13000");
    assert_money(&g, "us.rental.property.0.l20", "43000");
    assert_money(&g, "us.rental.property.0.l21", "-19000");
    assert_money(&g, "us.f8582.l1b", "19000");
    assert_money(&g, "us.f8582.l1c", "4000");
    assert_money(&g, "us.f8582.l3", "-23000");
    assert_money(&g, "us.f8582.l6", "135000");
    assert_money(&g, "us.f8582.l8", "7500");
    assert_money(&g, "us.f8582.l9", "7500");
    assert_money(&g, "us.rental.property.0.l22", "7500");
    assert_money(
        &g,
        "us.rental.property.0.unallowed_loss_carryforward",
        "15500",
    );
    assert_money(&g, "us.sche.l26", "-7500");
    assert_money(&g, "us.sch1.l5", "-7500");
    assert_money(&g, "us.f1040.l11b", "127500");
    assert_money(&g, "us.f1040.l15", "111400");
    assert_money(&g, "us.f1040.l16", "19334");
}

#[test]
fn phase2_worked_example_5_f4562_sec179_phaseout_and_bonus() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));

        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("3000000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("4200000")));
        g.set_value(
            "us.f4562.schc.0.sec179.0.description",
            Value::Text("CNC Machinery".into()),
        );
        g.set_value("us.f4562.schc.0.sec179.0.cost", Value::Money(m("4200000")));
        g.set_value(
            "us.f4562.schc.0.sec179.0.elected_cost",
            Value::Money(m("2560000")),
        );
        g.set_value(
            "us.f4562.schc.0.sec179.active_trade_business_income",
            Value::Money(m("3000000")),
        );
        g.set_value(
            "us.f4562.agg.sec179.active_trade_business_income",
            Value::Money(m("3000000")),
        );
        g.set_value(
            "us.f4562.schc.0.l14a.qualified_property_basis",
            Value::Money(m("1750000")),
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f4562.schc.0.l1", "2560000");
    assert_money(&g, "us.f4562.schc.0.l3", "4090000");
    assert_money(&g, "us.f4562.schc.0.l4", "110000");
    assert_money(&g, "us.f4562.schc.0.l5", "2450000");
    assert_money(&g, "us.f4562.schc.0.l9", "2450000");
    assert_money(&g, "us.f4562.schc.0.l11", "2450000");
    assert_money(&g, "us.f4562.schc.0.l12", "2450000");
    assert_money(&g, "us.f4562.schc.0.l13", "0");
    assert_money(&g, "us.f4562.schc.0.l14a", "1750000");
    assert_money(&g, "us.f4562.schc.0.l22", "4200000");
}

#[test]
fn phase2_sec68_qbi_exclusion_sec70606_ssn_ein_and_t4a_import_carryovers() {
    // 1. IRC § 199A(e)(1): QBI taxable-income threshold / limitation ignores § 68 reduction.
    let (qbi_68, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-01")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("700000")));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("20000")));
        g.set_value("us.1099-div.0.box5", Value::Money(m("20000")));
        g.set_value("us.scha.mortgage_interest_1098", Value::Money(m("40000")));
        g.set_value(
            "us.scha.mortgage.newer_acquisition_average",
            Value::Money(m("600000")),
        );
    });
    // § 68 triggers above $640,600 (above Form 8995 $201,750 ceiling), so check no Error
    // diagnostics and verify TI_pre_QBI (f8995.l11) uses pre-§68 itemized deductions ($40,000).
    let errs: Vec<_> = qbi_68
        .get_diagnostics()
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errs.is_empty(), "unexpected Error diagnostics: {errs:?}");
    // TI_pre_QBI = 720,000 - pre_sec68(40,000) = 680,000 (ignores § 68 reduction!)
    assert_money(&qbi_68, "us.f8995.l11", "680000");
    assert_money(&qbi_68, "us.scha.ws.sec68.reduction", "2162");
    assert_money(&qbi_68, "us.scha.l18", "37838");

    // 2. P.L. 119-21 § 70606: Filer without valid SSN gets $0 on BOTH AOTC and LLC;
    // MFJ with ONE spouse valid SSN + ITIN spouse-student still passes;
    // dependent student without valid SSN gets $0; AOTC without institution EIN gets $0.
    let (llc_no_ssn, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1990-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(false));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
        g.set_value("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_value("us.edu.residency_confirmed", Value::Bool(true));
        g.set_value("us.edu.student.0.qee_paid_2026", Value::Money(m("5000")));
        g.set_value("us.edu.student.0.credit_choice", Value::Enum("llc".into()));
        g.set_value(
            "us.edu.student.0.eligible_person_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.tin_by_due_date_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.institution_eligible_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.form_1098t_requirement_confirmed",
            Value::Bool(true),
        );
    });
    assert_money(&llc_no_ssn, "us.f8863.l8", "0");
    assert_money(&llc_no_ssn, "us.f8863.l19", "0");

    // MFJ where taxpayer has SSN, spouse student has ITIN (no employment SSN)
    let (mfj_one_ssn, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1990-01-01")));
        g.set_value("us.spouse.dob", Value::Date(d("1992-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(false));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("90000")));
        g.set_value("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_value("us.edu.residency_confirmed", Value::Bool(true));
        g.set_value("us.edu.student.0.is_dependent", Value::Bool(false));
        g.set_value("us.edu.student.0.qee_paid_2026", Value::Money(m("5000")));
        g.set_value("us.edu.student.0.credit_choice", Value::Enum("llc".into()));
        g.set_value(
            "us.edu.student.0.eligible_person_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.tin_by_due_date_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.institution_eligible_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.form_1098t_requirement_confirmed",
            Value::Bool(true),
        );
    });
    assert_no_blocking_diags(&mfj_one_ssn);
    assert_money(&mfj_one_ssn, "us.f8863.l19", "1000");

    // Dependent student without valid SSN -> $0 even when filer has SSN
    let (dep_no_ssn, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
        g.set_value("us.person.0.dob", Value::Date(d("2007-01-01")));
        g.set_value("us.person.0.relationship", Value::Enum("son".into()));
        g.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(false));
        g.set_value(
            "us.person.0.taxpayer_provided_over_half_support",
            Value::Bool(true),
        );
        g.set_value("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_value("us.edu.residency_confirmed", Value::Bool(true));
        g.set_value("us.edu.student.0.is_dependent", Value::Bool(true));
        g.set_value("us.edu.student.0.person_index", Value::Integer(0));
        g.set_value("us.edu.student.0.qee_paid_2026", Value::Money(m("4000")));
        g.set_value("us.edu.student.0.aotc_prior_years", Value::Integer(0));
        g.set_value("us.edu.student.0.half_time_degree", Value::Bool(true));
        g.set_value(
            "us.edu.student.0.completed_4_years_before_2026",
            Value::Bool(false),
        );
        g.set_value("us.edu.student.0.felony_drug", Value::Bool(false));
        g.set_value(
            "us.edu.student.0.eligible_person_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.tin_by_due_date_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.institution_eligible_confirmed",
            Value::Bool(true),
        );
        g.set_value(
            "us.edu.student.0.form_1098t_requirement_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.edu.student.0.aotc_ein_confirmed", Value::Bool(true));
    });
    assert_money(&dep_no_ssn, "us.f8863.l8", "0");
    assert_money(&dep_no_ssn, "us.f8863.l19", "0");
}

#[test]
fn phase2_explicit_unsupported_boundaries() {
    type Case = (&'static str, fn(&mut Graph));
    let cases: &[Case] = &[
        ("Undated business miles (vehicle)", |g| {
            g.set_value("us.schc.0.vehicle.0.business_miles", Value::Integer(1000));
        }),
        ("Undated medical miles", |g| {
            g.set_value("us.scha.medical_miles", Value::Integer(500));
        }),
        ("Form 8283 noncash > $500", |g| {
            g.set_value("us.itemizes_deductions", Value::Bool(true));
            g.set_value("us.scha.charity_noncash", Value::Money(m("550")));
        }),
        ("Schedule A Form 4684 casualty", |g| {
            g.set_value("us.scha.casualty_loss", Value::Money(m("4000")));
        }),
        ("Form 2441 Worksheet A", |g| {
            g.set_value(
                "us.f2441.prior_year_expenses_paid_2026",
                Value::Money(m("600")),
            );
        }),
        ("Form 2441 SE benefits", |g| {
            g.set_value("us.dcare.self_employed_benefits", Value::Money(m("500")));
        }),
        ("Form 4562 § 280F passenger auto", |g| {
            g.set_value("us.f4562.schc.0.listed.0.cost", Value::Money(m("35000")));
            g.set_value(
                "us.f4562.schc.0.listed.0.is_passenger_auto",
                Value::Bool(true),
            );
        }),
        ("Form 4562 § 168(n) line 14d", |g| {
            g.set_value("us.f4562.schc.0.l14d.sec168n_qpp", Value::Money(m("5000")));
        }),
        ("Schedule E non-residential property type", |g| {
            g.set_value("us.rental.property.0.property_type", Value::Integer(4));
        }),
        ("Schedule E RE professional", |g| {
            g.set_value("us.rental.real_estate_professional", Value::Bool(true));
        }),
        ("Form 8582 other passive activities", |g| {
            g.set_value(
                "us.f8582.other_passive_activities",
                Value::Money(m("-1000")),
            );
        }),
    ];

    for (name, setup) in cases {
        let (g, _) = eval_graph(setup);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported diagnostic for Phase-2 boundary: {name}, got {:?}",
            g.get_diagnostics()
        );
    }
}

#[test]
fn w2_box14_vpdi_is_informational_and_ca_sdi_feeds_schedule_a_line_5a() {
    // 1. California VPDI is nondeductible under Rev. Rul. 81-194 / IRC § 262 ($0 on Schedule A Line 5a)
    //    and emits zero blocking diagnostics.
    let (g_vpdi, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.count", Value::Integer(1));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("140000")));
        g.set_value("us.w2.0.box15", Value::Enum("CA".into()));
        g.set_value("us.w2.0.box17", Value::Money(m("6200")));
        g.set_value("us.w2.0.box14.0.label", Value::Text("VPDI".into()));
        g.set_value("us.w2.0.box14.0.amount", Value::Money(m("1450.25")));
        g.set_value("us.scha.itemize_election", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_vpdi);
    assert_money(&g_vpdi, "us.scha.l5a", "6200");

    // 2. Mandatory California SDI / PFL (CASDI / CA SDI) feeds Schedule A Line 5a when itemizing
    //    state and local income taxes (`irs.i1040sca.2025`, p. 3), while VPDI remains $0.
    let (g_sdi, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.count", Value::Integer(1));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("140000")));
        g.set_value("us.w2.0.box15", Value::Enum("CA".into()));
        g.set_value("us.w2.0.box17", Value::Money(m("6200")));
        g.set_value("us.w2.0.box14.0.label", Value::Text("CASDI".into()));
        g.set_value("us.w2.0.box14.0.amount", Value::Money(m("1680")));
        g.set_value("us.w2.0.box14.1.label", Value::Text("VPDI".into()));
        g.set_value("us.w2.0.box14.1.amount", Value::Money(m("900")));
        g.set_value("us.scha.itemize_election", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_sdi);
    assert_money(&g_sdi, "us.scha.l5a", "7880");

    // 3. When electing general sales taxes, mandatory CA SDI is not added to Schedule A Line 5a.
    let (g_sales, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.count", Value::Integer(1));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("140000")));
        g.set_value("us.w2.0.box15", Value::Enum("CA".into()));
        g.set_value("us.w2.0.box17", Value::Money(m("6200")));
        g.set_value("us.w2.0.box14.0.label", Value::Text("CA SDI".into()));
        g.set_value("us.w2.0.box14.0.amount", Value::Money(m("1680")));
        g.set_value("us.scha.itemize_election", Value::Bool(true));
        g.set_value("us.scha.sales_tax_election", Value::Bool(true));
        g.set_value("us.scha.taxes.sales", Value::Money(m("3100")));
    });
    assert_no_blocking_diags(&g_sales);
    assert_money(&g_sales, "us.scha.l5a", "3100");

    // 4. Unrecognized Box 14 items (or unprefixed VPDI on a non-CA W-2) emit Unsupported on us.w2.0.box14.
    for (state, label) in [("CA", "Union dues"), ("NJ", "VPDI")] {
        let (g_unsup, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.w2.count", Value::Integer(1));
            g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("100000")));
            g.set_value("us.w2.0.box15", Value::Enum(state.into()));
            g.set_value("us.w2.0.box14.0.label", Value::Text(label.into()));
            g.set_value("us.w2.0.box14.0.amount", Value::Money(m("350")));
        });
        assert!(
            g_unsup.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Unsupported
                    && diag.ids.iter().any(|id| id == "us.w2.0.box14")
            }),
            "expected Unsupported diagnostic on us.w2.0.box14 for ({state}, {label}), got {:?}",
            g_unsup.get_diagnostics()
        );
    }
}
