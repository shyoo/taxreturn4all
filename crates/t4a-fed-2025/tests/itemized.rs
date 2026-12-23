use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}
fn graph(agi: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1980-06-15".parse().unwrap()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    put(&mut g, "us.w2.0.box1", agi);
    g
}
fn put(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(d(n)));
}
fn value(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap()
}
fn gift(g: &mut Graph, category: &str, n: i64, benefits: i64) {
    let base = format!("us.scha.charity.{category}.0");
    put(g, &format!("{base}.amount"), n);
    put(g, &format!("{base}.benefits"), benefits);
    g.set_value(format!("{base}.is_eligible"), Value::Bool(true));
    g.set_value(format!("{base}.has_acknowledgment"), Value::Bool(true));
}

#[test]
fn salt_phase_down_edges_and_mfs_halving_after_floor() {
    for (status, agi, expected) in [
        ("single", 499_999, 40_000),
        ("single", 500_000, 40_000),
        ("single", 500_010, 39_997),
        ("single", 550_000, 25_000),
        ("single", 600_000, 10_000),
        ("single", 650_000, 10_000),
        ("mfs", 250_000, 20_000),
        ("mfs", 300_000, 12_500),
        ("mfs", 350_000, 5_000),
    ] {
        let mut g = graph(agi);
        g.set_value("us.filing_status", Value::Enum(status.into()));
        put(&mut g, "us.scha.taxes.income", 60_000);
        g.recompute_all();
        assert_eq!(value(&g, "us.scha.l5e"), d(expected), "{status} {agi}");
        put(&mut g, "us.scha.taxes.income", 4_000);
        g.recompute_all();
        assert_eq!(value(&g, "us.scha.l5e"), d(4_000));
    }
}

#[test]
fn medical_floor_sales_tax_election_and_itemize_choice() {
    let mut g = graph(100_000);
    put(&mut g, "us.scha.medical.0.paid", 10_000);
    g.set_value("us.scha.medical.0.is_eligible", Value::Bool(true));
    put(&mut g, "us.w2.0.box17", 20_000);
    put(&mut g, "us.scha.taxes.income", 1_000);
    put(&mut g, "us.scha.taxes.real_estate", 10_000);
    put(&mut g, "us.scha.taxes.sales", 5_000);
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l3"), d(7_500));
    assert_eq!(value(&g, "us.scha.l4"), d(2_500));
    assert_eq!(value(&g, "us.f1040.l12e"), d(33_500));
    g.set_value("us.scha.sales_tax_election", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l5a"), d(5_000));
    assert_eq!(value(&g, "us.f1040.l12e"), d(17_500));
}

#[test]
fn official_charitable_benefit_examples() {
    // i1040sca p.9; Pub526 pp.4-5 and p.17 coat's established FMV.
    for (amount, benefits, expected) in [
        (70, 40, 30),
        (65, 25, 40),
        (600, 600, 0),
        (40, 8, 32),
        (50, 0, 50),
    ] {
        let mut g = graph(50_000);
        gift(&mut g, "cash_first", amount, benefits);
        g.recompute_all();
        assert_eq!(value(&g, "us.scha.l11"), d(expected));
    }
}

#[test]
fn pub526_worked_percentage_examples_and_cash_carryover() {
    // Independent 30% ceilings in Worksheet 2 lines 36 and 37 (spec correction).
    let mut ceiling = graph(100_000);
    gift(&mut ceiling, "ordinary_other", 10_000, 0);
    gift(&mut ceiling, "capital_gain_first", 20_000, 0);
    gift(&mut ceiling, "capital_gain_other", 20_000, 0);
    ceiling.recompute_all();
    assert_eq!(value(&ceiling, "us.scha.ws.charity.l37"), d(10_000));
    assert_eq!(value(&ceiling, "us.scha.ws.charity.l40"), d(10_000));
    // Pub526 p.24: two distinct 30% limits; p.26 mixed gifts and basis election.
    for (cash, noncash, capital, other, total, land_carry, other_carry) in [
        (0, 0, 15_000, 10_000, 25_000, 0, 0),
        (2_000, 0, 28_000, 5_000, 17_000, 13_000, 5_000),
        (2_000, 22_000, 0, 5_000, 25_000, 0, 4_000),
    ] {
        let mut g = graph(50_000);
        for (category, amount) in [
            ("cash_first", cash),
            ("ordinary_first", noncash),
            ("capital_gain_first", capital),
            ("ordinary_other", other),
        ] {
            gift(&mut g, category, amount, 0);
        }
        g.recompute_all();
        assert_eq!(value(&g, "us.scha.l14"), d(total));
        assert_eq!(value(&g, "us.scha.ws.charity.l31"), d(land_carry));
        assert_eq!(value(&g, "us.scha.ws.charity.l25"), d(other_carry));
    }
    // Pub526 pp.28-29 Example 1.
    let mut g = graph(20_000);
    gift(&mut g, "cash_first", 9_500, 0);
    put(&mut g, "us.scha.charity.carryover.0.amount", 1_000);
    g.set_value("us.scha.charity.carryover.0.year", Value::Integer(2024));
    g.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l14"), d(10_500));
}

#[test]
fn pub936_reported_interest_limits_and_points_examples() {
    let mut g = graph(200_000);
    put(
        &mut g,
        "us.scha.mortgage.newer_acquisition_average",
        1_000_000,
    );
    put(&mut g, "us.1098.0.box1", 40_000);
    g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l8a"), d(30_000));
    // Pub936 pp.8-9: ratable example; refinance examples1/2; limited own funds;
    // seller points; early termination. The qualified immediate portion is evidence input.
    for (paid, immediate, term, payments, ended, prior, expected) in [
        (4_800, 0, 240, 3, false, 0, 60),
        (4_800, 0, 240, 12, false, 0, 240),
        (2_000, 0, 180, 6, false, 0, 67),
        (2_000, 500, 180, 6, false, 0, 550),
        (1_000, 750, 180, 0, false, 0, 750),
        (2_000, 1_750, 180, 0, false, 0, 1_750),
        (3_000, 0, 180, 0, true, 2_200, 800),
    ] {
        let mut g = graph(100_000);
        let b = "us.scha.mortgage.points.0";
        put(&mut g, &format!("{b}.paid"), paid);
        put(&mut g, &format!("{b}.eligible_immediate_share"), immediate);
        put(&mut g, &format!("{b}.previously_deducted"), prior);
        g.set_value(format!("{b}.term_months"), Value::Integer(term));
        g.set_value(format!("{b}.payments_this_year"), Value::Integer(payments));
        g.set_value(format!("{b}.has_ended"), Value::Bool(ended));
        g.set_value(format!("{b}.is_eligible"), Value::Bool(true));
        g.recompute_all();
        assert_eq!(
            value(&g, "us.scha.mortgage.points_unreported.current"),
            d(expected)
        );
    }
}

#[test]
fn unsupported_evidence_and_attachment_boundaries_are_explicit() {
    let mut g = graph(50_000);
    gift(&mut g, "ordinary_first", 501, 0);
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id == "us.scha.l12"))
    );
    // Form 8283 threshold precedes AGI limits: gross eligible noncash601, ceiling400.
    let mut low_agi = graph(800);
    gift(&mut low_agi, "ordinary_first", 601, 0);
    low_agi.recompute_all();
    assert_eq!(value(&low_agi, "us.scha.l12"), d(400));
    assert!(
        low_agi
            .get_diagnostics()
            .iter()
            .any(|diag| diag.ids.contains(&"us.scha.l12".into()))
    );
    for id in [
        "us.scha.medical.0.paid",
        "us.scha.taxes.income",
        "us.scha.charity.cash_first.0.benefits",
        "us.scha.mortgage.newer_acquisition_average",
    ] {
        let mut invalid = graph(100_000);
        put(&mut invalid, id, -1);
        invalid.recompute_all();
        assert!(
            invalid
                .get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&id.into()) && diag.message.contains("nonnegative"))
        );
    }
}

#[test]
fn published_narrative_and_excluded_examples_have_explicit_boundaries() {
    // Each row records the published tentative value (zero when prohibited/no dollar amount
    // supplied). These are scope/diagnostic tests, not claims to calculate valuation or legal
    // classification from the narrative. Nonzero amounts must not make a return fileable.
    let cases = [
        ("Pub936 p4 unsecured wraparound 90000", "mortgage", 90_000),
        (
            "Pub936 p12 cash purchase175000 financed150000 within90 days",
            "mortgage",
            150_000,
        ),
        (
            "Pub936 p12 construction45000 financed36000 within90 days",
            "mortgage",
            36_000,
        ),
        (
            "Pub936 p13 balloon refinance200000 thirty years",
            "mortgage",
            200_000,
        ),
        (
            "Pub936 p16 mixed use180000/car20000 less10000 principal",
            "mortgage",
            150_000,
        ),
        (
            "Pub936 p16 future2026 average2157000/12",
            "mortgage",
            179_750,
        ),
        (
            "Pub936 p17 business allocation min15000,16500",
            "mortgage",
            15_000,
        ),
        (
            "Pub526 p3 police reward fund qualified public purpose",
            "charity",
            0,
        ),
        (
            "Pub526 p3 unearmarked Social Security trust gift",
            "charity",
            0,
        ),
        ("Pub526 p5 state credit1000 less700", "charity", 300),
        (
            "Pub526 p5 painting100000 10percent credit exception",
            "charity",
            100_000,
        ),
        (
            "Pub526 p5 state deduction1000 leaves gift1000",
            "charity",
            1_000,
        ),
        (
            "Pub526 p8 foster child adoption expenses prohibited",
            "charity",
            0,
        ),
        (
            "Pub526 p8 travel1 troop leader substantial duty",
            "charity",
            0,
        ),
        (
            "Pub526 p8 travel2 eight-hour marine-life project",
            "charity",
            0,
        ),
        (
            "Pub526 p8 travel3 archaeological dig plus recreation prohibited",
            "charity",
            0,
        ),
        (
            "Pub526 p8 travel4 meeting deductible theater excluded",
            "charity",
            0,
        ),
        (
            "Pub526 p9 relief to charity versus earmarked individual",
            "charity",
            0,
        ),
        (
            "Pub526 p9 missionary child's expenses prohibited",
            "charity",
            0,
        ),
        (
            "Pub526 p10 split-dollar family insurance prohibited",
            "charity",
            0,
        ),
        ("Pub526 p12 car9000 FMV6000 sold2900", "charity", 2_900),
        (
            "Pub526 p13 rent-free office partial use prohibited",
            "charity",
            0,
        ),
        (
            "Pub526 p13 auctioned vacation-home week prohibited",
            "charity",
            0,
        ),
        ("Pub526 p13 lifetime home remainder valuation", "charity", 0),
        (
            "Pub526 p13 voting stock retained vote prohibited",
            "charity",
            0,
        ),
        (
            "Pub526 p13 fractional painting quarter interest",
            "charity",
            0,
        ),
        (
            "Pub526 p16 antique car possession retained prohibited",
            "charity",
            0,
        ),
        ("Pub526 p18 car dealer1600 private750", "charity", 750),
        (
            "Pub526 p18 books500 cost1000 asserted retail3000",
            "charity",
            1_000,
        ),
        ("Pub526 p19 five-month stock1000 basis800", "charity", 800),
        (
            "Pub526 p20 painting educational related use versus sale",
            "charity",
            0,
        ),
        (
            "Pub526 p20 installment note10000 basis7000 gain3000",
            "charity",
            10_000,
        ),
        (
            "Pub526 p21 bargain sale10000 basis4000 sold2000",
            "charity",
            3_200,
        ),
        ("Pub526 p22 refundable conditional gym gift", "charity", 0),
        (
            "Pub526 p22 land public park negligible reversion",
            "charity",
            0,
        ),
        (
            "Pub526 p29 mixed carryover6000 plus1000 plus5000",
            "charity",
            12_000,
        ),
        (
            "Pub526 p29 basis election current24000 refigured5000",
            "charity",
            29_000,
        ),
        (
            "i1040sca p5 state table500x243/365=333 plus400x122/365=134",
            "taxes",
            467,
        ),
        (
            "i1040sca p5 local table100x243/365=67 plus150x122/365=50",
            "taxes",
            117,
        ),
        (
            "i1040sca p5 local rate change273days1percent plus92days1.75percent=1.189",
            "taxes",
            0,
        ),
        (
            "i1040sca p6 split-locality rate1x243/365=.666 and1.75x122/365=.585",
            "taxes",
            0,
        ),
    ];
    for (label, area, tentative) in cases {
        let mut g = graph(200_000);
        let flag = format!("us.scha.has_unsupported_{area}");
        g.set_value(&flag, Value::Bool(true));
        if area == "charity" {
            gift(&mut g, "ordinary_first", tentative, 0);
        }
        g.recompute_all();
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&flag)),
            "{label}"
        );
    }
}

#[test]
fn pub936_average_and_sale_examples_and_pub526_category_examples() {
    let mut g = graph(100_000);
    put(&mut g, "us.scha.mortgage.current_year_interest", 2_500);
    put(&mut g, "us.scha.mortgage.annual_rate_percent", 9);
    g.set_value(
        "us.scha.mortgage.average_method",
        Value::Enum("interest_rate".into()),
    );
    g.set_value(
        "us.scha.mortgage.average_vintage",
        Value::Enum("newer".into()),
    );
    g.set_value("us.scha.mortgage.average_is_eligible", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.ws.interestbalance.l3"), d(27_778));
    assert_eq!(value(&g, "us.scha.ws.mortgage.l7"), d(27_778));
    // Pub936 p5 sale interest: lender payments1220 plus settlement50.
    put(&mut g, "us.1098.0.box1", 1_220);
    put(&mut g, "us.scha.mortgage.interest_not_reported", 50);
    g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l8e"), d(1_270));
    // Pub526 p24 classification: temple cash200 and synagogue clothing200.
    gift(&mut g, "cash_first", 200, 0);
    gift(&mut g, "ordinary_first", 200, 0);
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l11"), d(200));
    assert_eq!(value(&g, "us.scha.l12"), d(200));
    // Pub526 p17 coat: established thrift-store FMV50 despite historical cost300.
    gift(&mut g, "ordinary_first", 50, 0);
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l12"), d(50));
    // i1040sca p2 parent with5200 wages is still an eligible medical-expense person
    // when over-half-support and other conditions hold (eligibility evidence input).
    put(&mut g, "us.scha.medical.parent.paid", 10_000);
    g.set_value("us.scha.medical.parent.is_eligible", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.scha.l1"), d(10_000));
}

#[test]
fn charitable_substantiation_carryover_and_boundary_rules() {
    // 1. $250 acknowledgment threshold (irs.p526.2025 pp.30-31)
    // Gift >= $250 without written acknowledgment emits unsupported diagnostic.
    let mut no_ack = graph(50_000);
    put(&mut no_ack, "us.scha.charity.cash_first.0.amount", 250);
    no_ack.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    no_ack.set_value(
        "us.scha.charity.cash_first.0.has_acknowledgment",
        Value::Bool(false),
    );
    no_ack.recompute_all();
    assert!(no_ack.get_diagnostics().iter().any(|d| {
        d.ids.contains(&"us.scha.charity.cash_first.0".into())
            && d.citation
                .as_deref()
                .unwrap_or("")
                .contains("contributions of $250 or more")
    }));

    // Gift < $250 does not require written acknowledgment.
    let mut small_no_ack = graph(50_000);
    put(
        &mut small_no_ack,
        "us.scha.charity.cash_first.0.amount",
        249,
    );
    small_no_ack.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    small_no_ack.recompute_all();
    assert_eq!(value(&small_no_ack, "us.scha.l11"), d(249));
    assert!(
        !small_no_ack
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.cash_first.0".into()))
    );

    // Gift >= $250 with written acknowledgment is allowed without diagnostic.
    let mut ack = graph(50_000);
    gift(&mut ack, "cash_first", 250, 0);
    ack.recompute_all();
    assert_eq!(value(&ack, "us.scha.l11"), d(250));
    assert!(
        !ack.get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.cash_first.0".into()))
    );

    // 2. Substantiation confirmation (is_eligible)
    // Amount > 0 without is_eligible emits unsupported diagnostic.
    let mut ineligible = graph(50_000);
    put(&mut ineligible, "us.scha.charity.cash_first.0.amount", 100);
    ineligible.recompute_all();
    assert!(ineligible.get_diagnostics().iter().any(|d| {
        d.ids.contains(&"us.scha.charity.cash_first.0".into())
            && d.message
                .contains("Confirm eligibility, allocation, payment and substantiation")
    }));

    // 3. Form 8283 boundary ($500 exact threshold and multi-category aggregation)
    // Exactly $500 noncash does not trigger Form 8283 unsupported.
    let mut exact_500 = graph(50_000);
    gift(&mut exact_500, "ordinary_first", 500, 0);
    exact_500.recompute_all();
    assert_eq!(value(&exact_500, "us.scha.l12"), d(500));
    assert!(
        !exact_500
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.l12".into()))
    );

    // Noncash aggregated across categories: 300 ordinary_first + 250 capital_gain_first = 550 > 500.
    let mut multi_noncash = graph(50_000);
    gift(&mut multi_noncash, "ordinary_first", 300, 0);
    gift(&mut multi_noncash, "capital_gain_first", 250, 0);
    multi_noncash.recompute_all();
    assert!(
        multi_noncash
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.l12".into())
                && d.citation.as_deref().unwrap_or("").contains("Form 8283"))
    );

    // 4. Appraisal info advisory (> $5,000 noncash before limits)
    let mut appraisal_info = graph(50_000);
    gift(&mut appraisal_info, "ordinary_first", 5_001, 0);
    appraisal_info.recompute_all();
    assert!(appraisal_info.get_diagnostics().iter().any(|d| {
        d.ids.contains(&"us.scha.l12".into())
            && d.severity == t4a_graph::Severity::Info
            && d.message
                .contains("Review similar-item aggregation and appraisal exceptions")
    }));

    // 5. ordinary_other with is_noncash = true is unsupported
    let mut other_noncash = graph(50_000);
    gift(&mut other_noncash, "ordinary_other", 100, 0);
    other_noncash.set_value(
        "us.scha.charity.ordinary_other.0.is_noncash",
        Value::Bool(true),
    );
    other_noncash.recompute_all();
    assert!(other_noncash.get_diagnostics().iter().any(|d| {
        d.ids.contains(&"us.scha.charity.ordinary_other.0".into())
            && d.citation
                .as_deref()
                .unwrap_or("")
                .contains("noncash allocation to other organizations")
    }));

    // 6. Cash carryover source-year boundaries (2020..2025 valid)
    // 2020 (oldest valid year = 2025 - 5) is accepted.
    let mut carry_2020 = graph(20_000);
    put(&mut carry_2020, "us.scha.charity.carryover.0.amount", 1_000);
    carry_2020.set_value("us.scha.charity.carryover.0.year", Value::Integer(2020));
    carry_2020.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    carry_2020.recompute_all();
    assert_eq!(value(&carry_2020, "us.scha.l13"), d(1_000));
    assert!(
        !carry_2020
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.carryover.0.amount".into()))
    );

    // 2019 (6 years old, expired) emits unsupported.
    let mut carry_expired = graph(20_000);
    put(
        &mut carry_expired,
        "us.scha.charity.carryover.0.amount",
        1_000,
    );
    carry_expired.set_value("us.scha.charity.carryover.0.year", Value::Integer(2019));
    carry_expired.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    carry_expired.recompute_all();
    assert!(
        carry_expired
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.carryover.0.amount".into()))
    );

    // 2025 (current year, invalid origin) emits unsupported.
    let mut carry_current_year = graph(20_000);
    put(
        &mut carry_current_year,
        "us.scha.charity.carryover.0.amount",
        1_000,
    );
    carry_current_year.set_value("us.scha.charity.carryover.0.year", Value::Integer(2025));
    carry_current_year.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    carry_current_year.recompute_all();
    assert!(
        carry_current_year
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.carryover.0.amount".into()))
    );

    // 7. Carryover category constraint
    // Invalid carryover category emits unsupported; valid noncash carryover (ordinary_first) is absorbed.
    let mut carry_invalid_cat = graph(20_000);
    put(
        &mut carry_invalid_cat,
        "us.scha.charity.carryover.0.amount",
        1_000,
    );
    carry_invalid_cat.set_value("us.scha.charity.carryover.0.year", Value::Integer(2024));
    carry_invalid_cat.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("invalid_category".into()),
    );
    carry_invalid_cat.recompute_all();
    assert!(
        carry_invalid_cat
            .get_diagnostics()
            .iter()
            .any(|d| d.ids.contains(&"us.scha.charity.carryover.0.amount".into()))
    );

    let mut carry_noncash = graph(20_000);
    put(
        &mut carry_noncash,
        "us.scha.charity.carryover.0.amount",
        1_000,
    );
    carry_noncash.set_value("us.scha.charity.carryover.0.year", Value::Integer(2024));
    carry_noncash.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("ordinary_first".into()),
    );
    carry_noncash.recompute_all();
    assert_eq!(value(&carry_noncash, "us.scha.l13"), d(1_000));

    // 8. Compatibility of carryovers with current noncash or other-category gifts under Pub 526 Worksheet 2
    for other_category in [
        "ordinary_first",
        "ordinary_other",
        "capital_gain_first",
        "capital_gain_other",
    ] {
        let mut mixed = graph(20_000);
        gift(&mut mixed, other_category, 100, 0);
        put(&mut mixed, "us.scha.charity.carryover.0.amount", 1_000);
        mixed.set_value("us.scha.charity.carryover.0.year", Value::Integer(2024));
        mixed.set_value(
            "us.scha.charity.carryover.0.category",
            Value::Enum("cash_first".into()),
        );
        mixed.recompute_all();
        assert_eq!(
            value(&mixed, "us.scha.l13"),
            d(1_000),
            "mixed with {other_category}"
        );
        assert_eq!(
            value(&mixed, "us.scha.l14"),
            d(1_100),
            "mixed with {other_category}"
        );
    }

    // 9. Multiple valid cash carryovers aggregate and respect remaining 60% ceiling
    // AGI = $20,000 -> 60% ceiling = $12,000. Current cash = $5,000 -> remaining limit = $7,000.
    // Carryover 0 (2021) = $3,000, Carryover 1 (2023) = $2,500. Total carryover = $5,500 <= $7,000.
    let mut multi_carry = graph(20_000);
    gift(&mut multi_carry, "cash_first", 5_000, 0);
    put(
        &mut multi_carry,
        "us.scha.charity.carryover.0.amount",
        3_000,
    );
    multi_carry.set_value("us.scha.charity.carryover.0.year", Value::Integer(2021));
    multi_carry.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    put(
        &mut multi_carry,
        "us.scha.charity.carryover.1.amount",
        2_500,
    );
    multi_carry.set_value("us.scha.charity.carryover.1.year", Value::Integer(2023));
    multi_carry.set_value(
        "us.scha.charity.carryover.1.category",
        Value::Enum("cash_first".into()),
    );
    multi_carry.recompute_all();
    assert_eq!(value(&multi_carry, "us.scha.l11"), d(5_000));
    assert_eq!(value(&multi_carry, "us.scha.l13"), d(5_500));
    assert_eq!(value(&multi_carry, "us.scha.l14"), d(10_500));

    // Over-ceiling carryover: carryover 0 = $4,000, carryover 1 = $4,000 -> total $8,000 capped at $7,000.
    let mut over_carry = graph(20_000);
    gift(&mut over_carry, "cash_first", 5_000, 0);
    put(&mut over_carry, "us.scha.charity.carryover.0.amount", 4_000);
    over_carry.set_value("us.scha.charity.carryover.0.year", Value::Integer(2021));
    over_carry.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    put(&mut over_carry, "us.scha.charity.carryover.1.amount", 4_000);
    over_carry.set_value("us.scha.charity.carryover.1.year", Value::Integer(2023));
    over_carry.set_value(
        "us.scha.charity.carryover.1.category",
        Value::Enum("cash_first".into()),
    );
    over_carry.recompute_all();
    assert_eq!(value(&over_carry, "us.scha.l13"), d(7_000));
    assert_eq!(value(&over_carry, "us.scha.l14"), d(12_000));

    // 10. Benefits exceeding gift amount floor net gift at zero
    let mut excess_benefit = graph(50_000);
    gift(&mut excess_benefit, "cash_first", 100, 150);
    excess_benefit.recompute_all();
    assert_eq!(value(&excess_benefit, "us.scha.l11"), Money::ZERO);

    // 11. Unsupported conservation and for-use categories
    for category_num in [1, 2, 4, 5] {
        let mut unsupp = graph(50_000);
        put(
            &mut unsupp,
            &format!("us.scha.charity.unsupported_category{category_num}"),
            1_000,
        );
        unsupp.recompute_all();
        assert!(
            unsupp
                .get_diagnostics()
                .iter()
                .any(|d| d.ids.contains(&format!(
                    "us.scha.charity.unsupported_category{category_num}"
                ))),
            "unsupported category {category_num}"
        );
    }
}
