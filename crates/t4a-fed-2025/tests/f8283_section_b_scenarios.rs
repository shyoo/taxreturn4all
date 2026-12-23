use std::path::Path;
use t4a_fed_2025::register;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or_default()
}

fn base_single_graph(wages: i64, withheld: i64, dob: &str) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value("us.taxpayer.dob", Value::Date(dob.parse().unwrap()));
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(wages)));
    g.set_value("us.w2.0.box2", Value::Money(d(withheld)));
    g
}

fn populate_cb1_part4_and_part5(g: &mut Graph) {
    g.set_value(
        "us.f8283.b.p4.appraiser_name",
        Value::Text("Evelyn Brooks, ISA".into()),
    );
    g.set_value(
        "us.f8283.b.p4.title",
        Value::Text("Senior Personal Property Appraiser".into()),
    );
    g.set_value(
        "us.f8283.b.p4.identifying_number",
        Value::Text("00-0001234".into()), // pii-ok: synthetic test EIN
    );
    g.set_value(
        "us.f8283.b.p4.business_address",
        Value::Text("400 Market St, Suite 210".into()),
    );
    g.set_value(
        "us.f8283.b.p4.city_state_zip",
        Value::Text("Portland, OR 97201".into()),
    );
    g.set_value("us.f8283.b.p4.signed", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p4.date_signed",
        Value::Date("2025-07-02".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.b.p4.appraisal_received_on_time",
        Value::Bool(true),
    );
    g.set_value("us.f8283.b.p4.fee_not_percentage", Value::Bool(true));

    g.set_value(
        "us.f8283.b.p5.donee_name",
        Value::Text("Willamette Decorative Arts Museum".into()),
    );
    g.set_value("us.f8283.b.p5.donee_ein", Value::Text("93-0001234".into())); // pii-ok: synthetic test EIN
    g.set_value(
        "us.f8283.b.p5.donee_address",
        Value::Text("810 Park Ave".into()),
    );
    g.set_value(
        "us.f8283.b.p5.donee_city_state_zip",
        Value::Text("Portland, OR 97205".into()),
    );
    g.set_value(
        "us.f8283.b.p5.date_received",
        Value::Date("2025-07-10".parse().unwrap()),
    );
    g.set_value("us.f8283.b.p5.unrelated_use", Value::Bool(false));
    g.set_value(
        "us.f8283.b.p5.authorized_title",
        Value::Text("Director of Finance".into()),
    );
    g.set_value("us.f8283.b.p5.signed", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p5.date_signed",
        Value::Date("2025-07-18".parse().unwrap()),
    );
}

fn populate_cb1_section_b_row(g: &mut Graph) {
    g.set_value("us.f8283.b.l2.property_type", Value::Enum("c".into()));
    g.set_value(
        "us.f8283.b.l3.0.description",
        Value::Text(
            "Antique 19th-century 5-piece sterling silver tea service, hallmark Sheffield 1885"
                .into(),
        ),
    );
    g.set_value(
        "us.f8283.b.l3.0.condition",
        Value::Text("Very good (minor surface tarnish, no dents)".into()),
    );
    g.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(d(12_000)));
    g.set_value(
        "us.f8283.b.l3.0.date_acquired",
        Value::Text("2016-08".into()),
    );
    g.set_value(
        "us.f8283.b.l3.0.acquisition_manner",
        Value::Enum("inheritance".into()),
    );
    g.set_value("us.f8283.b.l3.0.basis", Value::Money(d(3_500)));
    g.set_value(
        "us.f8283.b.l3.0.bargain_sale_received",
        Value::Money(Money::ZERO),
    );
    g.set_value(
        "us.f8283.b.l3.0.category",
        Value::Enum("capital_gain_first".into()),
    );
    g.set_value("us.f8283.b.l3.0.held_over_12_months", Value::Bool(true));
    g.set_value(
        "us.f8283.b.l3.0.is_tangible_personal_property",
        Value::Bool(true),
    );
    g.set_value("us.f8283.b.l3.0.acknowledgment", Value::Bool(true));
    populate_cb1_part4_and_part5(g);
}

#[test]
fn scenario_cb1_form_8283_section_b_art_and_30pct_capital_gain_limit() {
    let mut g = base_single_graph(30_000, 1_500, "1985-05-01");
    g.set_value("us.w2.0.box17", Value::Money(d(1_200)));
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(3_800)));
    g.set_value("us.1098.0.box1", Value::Money(d(5_000)));
    g.set_value(
        "us.scha.mortgage.newer_acquisition_average",
        Value::Money(d(100_000)),
    );
    g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));
    populate_cb1_section_b_row(&mut g);

    g.recompute_all();

    assert_eq!(g.get_value("us.f8283.required"), &Value::Bool(true));
    assert_eq!(g.get_value("us.f8283.b.required"), &Value::Bool(true));
    assert_eq!(g.get_value("us.f8283.b.row_count"), &Value::Integer(1));
    assert_eq!(
        g.get_value("us.f8283.b.has_overflow_statement"),
        &Value::Bool(false)
    );
    assert_eq!(
        g.get_value("us.f8283.b.l2.box_checked"),
        &Value::Enum("c".into())
    );
    assert_eq!(g.get_value("us.f8283.b.l2.c"), &Value::Bool(true));
    assert_eq!(g.get_value("us.f8283.b.p3.required"), &Value::Bool(false));
    assert_eq!(money(&g, "us.f8283.b.l3.0.deductible_claim"), d(12_000));
    assert_eq!(money(&g, "us.f8283.b.l3_total_claimed"), d(12_000));
    assert_eq!(money(&g, "us.f8283.noncash_before_limits"), d(12_000));

    assert_eq!(money(&g, "us.scha.l12"), d(9_000));
    assert_eq!(money(&g, "us.scha.l14"), d(9_000));
    assert_eq!(
        money(
            &g,
            "us.scha.ws.charity_carryover.capital_gain_first.carryforward_2026.2025"
        ),
        d(3_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(3_000)
    );
    assert_eq!(money(&g, "us.scha.l17"), d(19_000));
    assert_eq!(money(&g, "us.f1040.l15"), d(11_000));
    assert_eq!(money(&g, "us.f1040.l16"), d(1_103));
    assert_eq!(money(&g, "us.f1040.l34"), d(397));

    assert!(
        !g.get_diagnostics().iter().any(|diag| {
            matches!(diag.severity, Severity::Error | Severity::Unsupported)
                && diag.ids.as_slice() != ["us.1098.0.box1"]
        }),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_cb2_similar_item_group_part_iii_and_section_a_coexistence() {
    let mut g = base_single_graph(100_000, 11_000, "1980-03-20");
    g.set_value("us.w2.0.box17", Value::Money(d(7_000)));
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(5_000)));
    g.set_value("us.1098.0.box1", Value::Money(d(8_000)));
    g.set_value(
        "us.scha.mortgage.newer_acquisition_average",
        Value::Money(d(200_000)),
    );
    g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));

    // Section B: Rare-books similar-item group ($3,800 + $2,400 + $400 = $6,600)
    g.set_value("us.f8283.b.l2.property_type", Value::Enum("g".into()));
    for (r, desc, cond, acq, basis, fmv) in [
        (
            0,
            "First-edition maritime atlas (1842)",
            "Very good",
            "2015-03",
            1_200,
            3_800,
        ),
        (
            1,
            "Illustrated botanical folio set (1890)",
            "Good",
            "2018-11",
            900,
            2_400,
        ),
        (
            2,
            "Victorian coastal field guide (1875)",
            "Fair",
            "2020-02",
            150,
            400,
        ),
    ] {
        g.set_value(
            format!("us.f8283.b.l3.{r}.description"),
            Value::Text(desc.into()),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.condition"),
            Value::Text(cond.into()),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.appraised_fmv"),
            Value::Money(d(fmv)),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.date_acquired"),
            Value::Text(acq.into()),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.acquisition_manner"),
            Value::Enum("purchase".into()),
        );
        g.set_value(format!("us.f8283.b.l3.{r}.basis"), Value::Money(d(basis)));
        g.set_value(
            format!("us.f8283.b.l3.{r}.category"),
            Value::Enum("capital_gain_first".into()),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.held_over_12_months"),
            Value::Bool(true),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.similar_group_id"),
            Value::Text("rare_books_2025".into()),
        );
        g.set_value(
            format!("us.f8283.b.l3.{r}.acknowledgment"),
            Value::Bool(true),
        );
    }
    g.set_value("us.f8283.b.p3.donor_signed", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p3.date_signed",
        Value::Date("2025-06-15".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.b.p4.appraiser_name",
        Value::Text("Arthur Pendelton, ASA".into()),
    );
    g.set_value(
        "us.f8283.b.p4.title",
        Value::Text("Rare Book Appraiser".into()),
    );
    g.set_value(
        "us.f8283.b.p4.identifying_number",
        Value::Text("00-0005678".into()), // pii-ok: synthetic test EIN
    );
    g.set_value(
        "us.f8283.b.p4.business_address",
        Value::Text("150 Market St".into()),
    );
    g.set_value(
        "us.f8283.b.p4.city_state_zip",
        Value::Text("San Francisco, CA 94105".into()),
    );
    g.set_value("us.f8283.b.p4.signed", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p4.date_signed",
        Value::Date("2025-06-10".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.b.p4.appraisal_received_on_time",
        Value::Bool(true),
    );
    g.set_value("us.f8283.b.p4.fee_not_percentage", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p5.donee_name",
        Value::Text("Bayview Public Library Foundation".into()),
    );
    g.set_value("us.f8283.b.p5.donee_ein", Value::Text("94-0000123".into())); // pii-ok: synthetic test EIN
    g.set_value(
        "us.f8283.b.p5.donee_address",
        Value::Text("200 Civic Center".into()),
    );
    g.set_value(
        "us.f8283.b.p5.donee_city_state_zip",
        Value::Text("San Francisco, CA 94102".into()),
    );
    g.set_value(
        "us.f8283.b.p5.date_received",
        Value::Date("2025-06-15".parse().unwrap()),
    );
    g.set_value("us.f8283.b.p5.unrelated_use", Value::Bool(false));
    g.set_value(
        "us.f8283.b.p5.authorized_title",
        Value::Text("Chief Librarian".into()),
    );
    g.set_value("us.f8283.b.p5.signed", Value::Bool(true));
    g.set_value(
        "us.f8283.b.p5.date_signed",
        Value::Date("2025-06-20".parse().unwrap()),
    );

    // Section A Row 0: Publicly traded stock ($7,500 > $5,000 stays on Section A)
    g.set_value(
        "us.f8283.a.l1.0.donee",
        Value::Text("Bayview Public Library Foundation".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.description",
        Value::Text("20 sh. Pacific Grid Corp. (NYSE:PGR)".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_contributed",
        Value::Date("2025-08-05".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_acquired",
        Value::Text("2019-06".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.0.basis", Value::Money(d(2_100)));
    g.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(7_500)));
    g.set_value(
        "us.f8283.a.l1.0.fmv_method",
        Value::Enum("public_exchange_quote".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.category",
        Value::Enum("capital_gain_first".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.is_publicly_traded_security",
        Value::Bool(true),
    );
    g.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));

    // Section A Row 1: Office desk ($450 <= $500)
    g.set_value(
        "us.f8283.a.l1.1.donee",
        Value::Text("Harbor Community Thrift".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.description",
        Value::Text("Solid oak office desk, good used condition".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.date_contributed",
        Value::Date("2025-10-01".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.1.date_acquired",
        Value::Text("2022-04".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.1.basis", Value::Money(d(1_100)));
    g.set_value("us.f8283.a.l1.1.fmv", Value::Money(d(450)));
    g.set_value(
        "us.f8283.a.l1.1.fmv_method",
        Value::Enum("thrift_shop_value".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.category",
        Value::Enum("ordinary_first".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.is_clothing_or_household",
        Value::Bool(true),
    );
    g.set_value("us.f8283.a.l1.1.is_good_used_condition", Value::Bool(true));
    g.set_value("us.f8283.a.l1.1.acknowledgment", Value::Bool(true));

    g.recompute_all();

    assert_eq!(
        g.get_value("us.f8283.a.l1.0.col_g_waived"),
        &Value::Bool(true)
    );
    assert_eq!(g.get_value("us.f8283.a.l1.0.col_g"), &Value::Absent);
    assert_eq!(
        g.get_value("us.f8283.a.l1.1.cols_efg_waived"),
        &Value::Bool(true)
    );
    assert_eq!(money(&g, "us.f8283.a.l1_total_claimed"), d(7_950));

    assert_eq!(g.get_value("us.f8283.b.row_count"), &Value::Integer(3));
    assert_eq!(money(&g, "us.f8283.b.l3_total_claimed"), d(6_600));
    assert_eq!(g.get_value("us.f8283.b.p3.required"), &Value::Bool(true));
    assert_eq!(
        g.get_value("us.f8283.b.p3.items"),
        &Value::Text("Property C: Victorian coastal field guide (1875)".into())
    );
    assert_eq!(money(&g, "us.f8283.noncash_before_limits"), d(14_550));

    assert_eq!(money(&g, "us.scha.l12"), d(14_550));
    assert_eq!(money(&g, "us.scha.l14"), d(14_550));
    assert_eq!(money(&g, "us.scha.l17"), d(34_550));
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        Money::ZERO
    );
    assert_eq!(money(&g, "us.f1040.l15"), d(65_450));
    assert_eq!(money(&g, "us.f1040.l16"), d(9_319));
    assert_eq!(money(&g, "us.f1040.l34"), d(1_681));

    assert!(
        !g.get_diagnostics().iter().any(|diag| {
            matches!(diag.severity, Severity::Error | Severity::Unsupported)
                && diag.ids.as_slice() != ["us.1098.0.box1"]
        }),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_cb4_and_section_b_boundaries_and_special_rules() {
    // CB4-A (1): Missing Part IV appraiser signature -> Blocking Error, $0 claimed
    let mut cb4a_p4 = base_single_graph(90_000, 10_000, "1985-05-01");
    populate_cb1_section_b_row(&mut cb4a_p4);
    cb4a_p4.set_value("us.f8283.b.p4.signed", Value::Bool(false));
    cb4a_p4.recompute_all();
    assert_eq!(
        money(&cb4a_p4, "us.f8283.b.l3.0.deductible_claim"),
        Money::ZERO
    );
    assert_eq!(money(&cb4a_p4, "us.scha.l12"), Money::ZERO);
    assert!(cb4a_p4.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error && d.ids.contains(&"us.f8283.b.p4.signed".into())
    }));

    // CB4-A (2): Missing Part V donee signature -> Blocking Error, $0 claimed
    let mut cb4a_p5 = base_single_graph(90_000, 10_000, "1985-05-01");
    populate_cb1_section_b_row(&mut cb4a_p5);
    cb4a_p5.set_value("us.f8283.b.p5.signed", Value::Bool(false));
    cb4a_p5.recompute_all();
    assert_eq!(
        money(&cb4a_p5, "us.f8283.b.l3.0.deductible_claim"),
        Money::ZERO
    );
    assert!(cb4a_p5.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error && d.ids.contains(&"us.f8283.b.p5.signed".into())
    }));

    // CB4-B: Vehicle > $500 without Form 1098-C (explicit false -> Error; absent -> Unsupported)
    let mut cb4b = base_single_graph(90_000, 10_000, "1985-05-01");
    cb4b.set_value("us.f8283.b.l2.property_type", Value::Enum("i".into()));
    cb4b.set_value(
        "us.f8283.b.l3.0.description",
        Value::Text("2019 SUV".into()),
    );
    cb4b.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(d(6_500)));
    cb4b.set_value("us.f8283.b.l3.0.basis", Value::Money(d(20_000)));
    cb4b.set_value("us.f8283.b.l3.0.is_vehicle", Value::Bool(true));
    cb4b.set_value("us.f8283.b.l3.0.acknowledgment", Value::Bool(true));
    populate_cb1_part4_and_part5(&mut cb4b);
    cb4b.recompute_all();
    assert!(cb4b.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && d.ids.contains(&"us.f8283.b.vehicle_1098c_attached".into())
    }));

    cb4b.set_value("us.f8283.b.vehicle_1098c_attached", Value::Bool(false));
    cb4b.recompute_all();
    assert_eq!(
        money(&cb4b, "us.f8283.b.l3.0.deductible_claim"),
        Money::ZERO
    );
    assert!(cb4b.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error && d.ids.contains(&"us.f8283.b.vehicle_1098c_attached".into())
    }));

    cb4b.set_value("us.f8283.b.vehicle_1098c_attached", Value::Bool(true));
    cb4b.set_value("us.f8283.b.vehicle_exception_applies", Value::Bool(true));
    cb4b.recompute_all();
    assert_eq!(money(&cb4b, "us.f8283.b.l3.0.deductible_claim"), d(6_500));

    // CB4-C: Conservation easement -> Unsupported
    let mut cb4c = base_single_graph(100_000, 12_000, "1985-05-01");
    cb4c.set_value("us.f8283.b.l2.property_type", Value::Enum("b".into()));
    cb4c.set_value(
        "us.f8283.b.l3.0.description",
        Value::Text("Perpetual land conservation easement".into()),
    );
    cb4c.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(d(45_000)));
    cb4c.recompute_all();
    assert!(cb4c.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported && d.ids.contains(&"us.f8283.b.l2.property_type".into())
    }));

    // CB4-D: Art >= $20,000 without attached appraisal -> Unsupported; attached -> allowed
    let mut cb4d = base_single_graph(150_000, 20_000, "1985-05-01");
    cb4d.set_value("us.f8283.b.l2.property_type", Value::Enum("a".into()));
    cb4d.set_value(
        "us.f8283.b.l3.0.description",
        Value::Text("Oil painting".into()),
    );
    cb4d.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(d(25_000)));
    cb4d.set_value("us.f8283.b.l3.0.basis", Value::Money(d(5_000)));
    cb4d.set_value("us.f8283.b.l3.0.acknowledgment", Value::Bool(true));
    cb4d.set_value("us.f8283.b.p4.signed", Value::Bool(true));
    cb4d.set_value("us.f8283.b.p5.signed", Value::Bool(true));
    cb4d.set_value("us.f8283.b.p4.appraisal_attached", Value::Bool(false));
    cb4d.recompute_all();
    assert!(
        !cb4d
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error)
    );
    assert!(cb4d.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && d.ids.contains(&"us.f8283.b.p4.appraisal_attached".into())
    }));
    cb4d.set_value("us.f8283.b.p4.appraisal_attached", Value::Bool(true));
    cb4d.recompute_all();
    assert_eq!(money(&cb4d, "us.f8283.b.l3.0.deductible_claim"), d(25_000));

    // Unrelated use on tangible personal property caps deduction to donor basis ($3,500)
    let mut unrel = base_single_graph(100_000, 12_000, "1985-05-01");
    populate_cb1_section_b_row(&mut unrel);
    unrel.set_value("us.f8283.b.p5.unrelated_use", Value::Bool(true));
    unrel.recompute_all();
    assert_eq!(money(&unrel, "us.f8283.b.l3.0.deductible_claim"), d(3_500));
    assert_eq!(money(&unrel, "us.scha.l12"), d(3_500));

    // 60-day appraisal timing rule & percentage fee rule
    let mut bad_date = base_single_graph(100_000, 12_000, "1985-05-01");
    populate_cb1_section_b_row(&mut bad_date);
    bad_date.set_value(
        "us.f8283.b.p4.date_signed",
        Value::Date("2025-04-01".parse().unwrap()),
    );
    bad_date.set_value("us.f8283.b.p4.fee_not_percentage", Value::Bool(false));
    bad_date.recompute_all();
    assert!(bad_date.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error && d.ids.contains(&"us.f8283.b.p4.date_signed".into())
    }));
    assert!(bad_date.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error && d.ids.contains(&"us.f8283.b.p4.fee_not_percentage".into())
    }));

    // Part II partial interest / restricted use -> Unsupported, and 4th vs 5th row overflow
    let mut part2 = base_single_graph(100_000, 12_000, "1985-05-01");
    populate_cb1_section_b_row(&mut part2);
    part2.set_value("us.f8283.b.l5a", Value::Bool(true));
    part2.set_value("us.f8283.b.l3.3.appraised_fmv", Value::Money(d(1_000)));
    part2.set_value("us.f8283.b.l3.4.appraised_fmv", Value::Money(d(500)));
    part2.recompute_all();
    assert_eq!(
        part2.get_value("us.f8283.b.has_overflow_statement"),
        &Value::Bool(true)
    );
    assert!(part2.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported && d.ids.contains(&"us.f8283.b.l5a".into())
    }));
    assert!(part2.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && d.ids.contains(&"us.f8283.b.l3.4.appraised_fmv".into())
    }));
}

#[test]
fn section_b_field_map_contains_page1_and_page2_widgets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let map_str = std::fs::read_to_string(root.join("forms/2025/f8283.fields.toml")).unwrap();
    let map: toml::Value = toml::from_str(&map_str).unwrap();
    let fields = map["fields"].as_array().unwrap();

    for expected in [
        "us.f8283.b.l2.a",
        "us.f8283.b.l2.b",
        "us.f8283.b.l2.b1",
        "us.f8283.b.l2.nps_number",
        "us.f8283.b.l2.c",
        "us.f8283.b.l2.k",
        "us.f8283.b.l2.l",
        "us.f8283.b.l3.0.description",
        "us.f8283.b.l3.0.appraised_fmv",
        "us.f8283.b.l3.2.amount_claimed",
        "id.taxpayer.name.page2",
        "id.taxpayer.ssn.page2",
        "us.f8283.b.l4a",
        "us.f8283.b.l5a.yes",
        "us.f8283.b.l5c.no",
        "us.f8283.b.p3.l0.items",
        "us.f8283.b.p4.l0.appraiser_name",
        "us.f8283.b.p4.l0.identifying_number",
        "us.f8283.b.p5.l0.date_received",
        "us.f8283.b.p5.l0.unrelated_use.yes",
        "us.f8283.b.p5.l0.unrelated_use.no",
        "us.f8283.b.p5.l0.donee_ein",
        "us.f8283.b.p5.l0.authorized_title",
    ] {
        assert!(
            fields.iter().any(|f| f["id"].as_str() == Some(expected)),
            "missing Section B widget {expected} in f8283.fields.toml"
        );
    }
}
