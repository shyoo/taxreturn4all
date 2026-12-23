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

fn add_cash_gift(g: &mut Graph, category: &str, idx: usize, amount: i64) {
    let base = format!("us.scha.charity.{category}.{idx}");
    g.set_value(format!("{base}.amount"), Value::Money(d(amount)));
    g.set_value(format!("{base}.benefits"), Value::Money(Money::ZERO));
    g.set_value(format!("{base}.is_eligible"), Value::Bool(true));
    g.set_value(format!("{base}.has_acknowledgment"), Value::Bool(true));
}

#[test]
fn scenario_cc1_form_8283_section_a_two_noncash_gifts() {
    // CC1: Single taxpayer (Jordan Lee, age 38), wages/AGI = $115,000, federal withholding = $18,000.
    // SALT = $7,800 state income tax withheld + $7,200 real estate tax = $15,000.
    // Mortgage interest = $9,000.
    // Cash charity = $1,500.
    // Form 8283 Section A: Row 0 ($1,600 furniture) + Row 1 ($800 clothing) = $2,400.
    let mut g = base_single_graph(115_000, 18_000, "1987-04-10");
    g.set_value("us.w2.0.box17", Value::Money(d(7_800)));
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(7_200)));
    g.set_value("us.1098.0.box1", Value::Money(d(9_000)));
    g.set_value(
        "us.scha.mortgage.newer_acquisition_average",
        Value::Money(d(250_000)),
    );
    g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));

    add_cash_gift(&mut g, "cash_first", 0, 1_500);

    // Row 0 (Page 1 Row A): Living room furniture set
    g.set_value(
        "us.f8283.a.l1.0.donee",
        Value::Text("Harbor Community Thrift, 100 Bay St, Tacoma, WA 98402".into()),
    );
    g.set_value("us.f8283.a.l1.0.is_vehicle", Value::Bool(false));
    g.set_value(
        "us.f8283.a.l1.0.description",
        Value::Text("Living room furniture set, good used condition".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_contributed",
        Value::Date("2025-05-14".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_acquired",
        Value::Text("2021-06".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.0.basis", Value::Money(d(4_200)));
    g.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(1_600)));
    g.set_value(
        "us.f8283.a.l1.0.fmv_method",
        Value::Enum("thrift_shop_value".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.category",
        Value::Enum("ordinary_first".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.is_clothing_or_household",
        Value::Bool(true),
    );
    g.set_value("us.f8283.a.l1.0.is_good_used_condition", Value::Bool(true));
    g.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));

    // Row 1 (Page 1 Row B): Professional suits and coats
    g.set_value(
        "us.f8283.a.l1.1.donee",
        Value::Text("Cascade Career Wardrobe, 220 Pine Ave, Tacoma, WA 98403".into()),
    );
    g.set_value("us.f8283.a.l1.1.is_vehicle", Value::Bool(false));
    g.set_value(
        "us.f8283.a.l1.1.description",
        Value::Text("Professional suits and coats, good used condition".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.date_contributed",
        Value::Date("2025-09-20".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.1.date_acquired",
        Value::Text("2023-03".into()),
    );
    g.set_value(
        "us.f8283.a.l1.1.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.1.basis", Value::Money(d(2_500)));
    g.set_value("us.f8283.a.l1.1.fmv", Value::Money(d(800)));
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

    // Form 8283 Section A assertions
    assert_eq!(money(&g, "us.f8283.noncash_before_limits"), d(2_400));
    assert_eq!(g.get_value("us.f8283.required"), &Value::Bool(true));
    assert_eq!(g.get_value("us.f8283.a.row_count"), &Value::Integer(2));
    assert_eq!(
        g.get_value("us.f8283.a.has_overflow_statement"),
        &Value::Bool(false)
    );
    assert_eq!(money(&g, "us.f8283.a.l1_total_claimed"), d(2_400));
    assert_eq!(money(&g, "us.f8283.a.total_claimed"), d(2_400));

    // Both rows > $500, so Columns (e), (f), (g) are required (not waived).
    for (r, exp_basis, exp_fmv) in [(0, 4_200, 1_600), (1, 2_500, 8_00)] {
        assert_eq!(
            g.get_value(&format!("us.f8283.a.l1.{r}.cols_efg_waived")),
            &Value::Bool(false)
        );
        assert_eq!(
            g.get_value(&format!("us.f8283.a.l1.{r}.col_g_waived")),
            &Value::Bool(false)
        );
        assert_eq!(money(&g, &format!("us.f8283.a.l1.{r}.col_g")), d(exp_basis));
        assert_eq!(money(&g, &format!("us.f8283.a.l1.{r}.col_h")), d(exp_fmv));
    }

    // Schedule A & Form 1040 assertions
    assert_eq!(money(&g, "us.scha.l5e"), d(15_000));
    assert_eq!(money(&g, "us.scha.l7"), d(15_000));
    assert_eq!(money(&g, "us.scha.l8a"), d(9_000));
    assert_eq!(money(&g, "us.scha.l10"), d(9_000));
    assert_eq!(money(&g, "us.scha.l11"), d(1_500));
    assert_eq!(money(&g, "us.scha.l12"), d(2_400));
    assert_eq!(money(&g, "us.scha.l13"), Money::ZERO);
    assert_eq!(money(&g, "us.scha.l14"), d(3_900));
    assert_eq!(money(&g, "us.scha.l17"), d(27_900));
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        Money::ZERO
    );
    assert_eq!(money(&g, "us.f1040.l11b"), d(115_000));
    assert_eq!(money(&g, "us.f1040.l12e"), d(27_900));
    assert_eq!(money(&g, "us.f1040.l15"), d(87_100));
    assert_eq!(money(&g, "us.f1040.l16"), d(14_082));
    assert_eq!(money(&g, "us.f1040.l34"), d(3_918));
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
fn scenario_cc2_and_cc2b_multi_year_fifo_carryover_and_2020_expiration() {
    // CC2: Single taxpayer (Morgan Sato, age 44), wages/AGI = $60,000, federal withholding = $3,000.
    // Current 2025 cash_first = $23,000.
    // Prior-year cash_first carryovers: 2020 = $6,000, 2022 = $10,000, 2024 = $5,000.
    let mut g = base_single_graph(60_000, 3_000, "1981-08-22");
    add_cash_gift(&mut g, "cash_first", 0, 23_000);

    for (idx, (year, amount)) in [(2020, 6_000), (2022, 10_000), (2024, 5_000)]
        .into_iter()
        .enumerate()
    {
        g.set_value(
            format!("us.scha.charity.carryover.{idx}.year"),
            Value::Integer(year),
        );
        g.set_value(
            format!("us.scha.charity.carryover.{idx}.category"),
            Value::Enum("cash_first".into()),
        );
        g.set_value(
            format!("us.scha.charity.carryover.{idx}.amount"),
            Value::Money(d(amount)),
        );
    }
    g.recompute_all();

    assert_eq!(g.get_value("us.f8283.required"), &Value::Bool(false));
    assert_eq!(money(&g, "us.scha.ws.charity.l12"), d(36_000));
    assert_eq!(money(&g, "us.scha.l11"), d(23_000));
    assert_eq!(money(&g, "us.scha.l12"), Money::ZERO);
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.cash_first.avail_cap"),
        d(13_000)
    );

    // FIFO opening, absorbed, and remaining per year (2020..=2024)
    for (year, open, abs, rem) in [
        (2020, 6_000, 6_000, 0),
        (2021, 0, 0, 0),
        (2022, 10_000, 7_000, 3_000),
        (2023, 0, 0, 0),
        (2024, 5_000, 0, 5_000),
    ] {
        assert_eq!(
            money(
                &g,
                &format!("us.scha.ws.charity_carryover.cash_first.{year}.opening")
            ),
            d(open),
            "opening {year}"
        );
        assert_eq!(
            money(
                &g,
                &format!("us.scha.ws.charity_carryover.cash_first.{year}.absorbed")
            ),
            d(abs),
            "absorbed {year}"
        );
        assert_eq!(
            money(
                &g,
                &format!("us.scha.ws.charity_carryover.cash_first.{year}.remaining")
            ),
            d(rem),
            "remaining {year}"
        );
        assert_eq!(
            money(&g, &format!("us.scha.ws.charity_carryover.{year}.opening")),
            d(open)
        );
        assert_eq!(
            money(&g, &format!("us.scha.ws.charity_carryover.{year}.absorbed")),
            d(abs)
        );
    }

    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.2020.expired"),
        Money::ZERO
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2021"),
        Money::ZERO
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2022"),
        d(3_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2023"),
        Money::ZERO
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2024"),
        d(5_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2025"),
        Money::ZERO
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(8_000)
    );

    assert_eq!(money(&g, "us.scha.l13"), d(13_000));
    assert_eq!(money(&g, "us.scha.l14"), d(36_000));
    assert_eq!(money(&g, "us.scha.l17"), d(36_000));
    assert_eq!(money(&g, "us.f1040.l15"), d(24_000));
    assert_eq!(money(&g, "us.f1040.l16"), d(2_645));
    assert_eq!(money(&g, "us.f1040.l34"), d(355));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );

    // Sub-case CC2-B: Current 2025 cash_first = $32,000 -> avail_cap = $4,000 -> $2,000 of 2020 expires!
    add_cash_gift(&mut g, "cash_first", 0, 32_000);
    g.recompute_all();

    assert_eq!(money(&g, "us.scha.l11"), d(32_000));
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.cash_first.avail_cap"),
        d(4_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.cash_first.2020.absorbed"),
        d(4_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.cash_first.2020.remaining"),
        d(2_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.cash_first.2020.expired"),
        d(2_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.2020.expired"),
        d(2_000)
    );
    assert_eq!(money(&g, "us.scha.l13"), d(4_000));
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2022"),
        d(10_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2024"),
        d(5_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(15_000)
    );
    assert_eq!(money(&g, "us.scha.l14"), d(36_000));
    assert_eq!(money(&g, "us.f1040.l15"), d(24_000));
    assert_eq!(money(&g, "us.f1040.l16"), d(2_645));
    assert_eq!(money(&g, "us.f1040.l34"), d(355));
}

#[test]
fn scenario_cc3_combined_cash_and_form_8283_30pct_capital_gain_stock() {
    // CC3: Single taxpayer (Avery Patel, age 51), wages/AGI = $40,000, federal withholding = $2,200.
    // SALT = $3,000.
    // Cash gift (cash_first) = $17,000.
    // Noncash Row 0 (capital_gain_first): 15 shares publicly traded stock held > 12 mos,
    // basis = $1,500 (waived on Form 8283 Col (g)), FMV = $4,500.
    let mut g = base_single_graph(40_000, 2_200, "1974-02-18");
    g.set_value("us.scha.taxes.income", Value::Money(d(3_000)));
    add_cash_gift(&mut g, "cash_first", 0, 17_000);

    g.set_value(
        "us.f8283.a.l1.0.donee",
        Value::Text("Puget Sound Science Museum, 500 Cedar St, Seattle, WA 98109".into()),
    );
    g.set_value("us.f8283.a.l1.0.is_vehicle", Value::Bool(false));
    g.set_value(
        "us.f8283.a.l1.0.description",
        Value::Text("15 sh. Northwind Utilities Corp. (NYSE:NWU)".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_contributed",
        Value::Date("2025-08-12".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_acquired",
        Value::Text("2019-04".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.0.basis", Value::Money(d(1_500)));
    g.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(4_500)));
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

    g.recompute_all();

    // Form 8283 Section A assertions
    assert_eq!(money(&g, "us.f8283.noncash_before_limits"), d(4_500));
    assert_eq!(g.get_value("us.f8283.required"), &Value::Bool(true));
    assert_eq!(g.get_value("us.f8283.a.row_count"), &Value::Integer(1));
    assert_eq!(
        g.get_value("us.f8283.a.l1.0.cols_efg_waived"),
        &Value::Bool(false)
    );
    // Col (g) basis is omitted/waived for publicly traded stock held > 12 months without 50% election.
    assert_eq!(
        g.get_value("us.f8283.a.l1.0.col_g_waived"),
        &Value::Bool(true)
    );
    assert_eq!(g.get_value("us.f8283.a.l1.0.col_g"), &Value::Absent);
    assert_eq!(money(&g, "us.f8283.a.l1.0.col_h"), d(4_500));
    assert_eq!(money(&g, "us.f8283.a.l1_total_claimed"), d(4_500));

    // Schedule A & Form 1040 assertions
    assert_eq!(money(&g, "us.scha.l5e"), d(3_000));
    assert_eq!(money(&g, "us.scha.l7"), d(3_000));
    assert_eq!(money(&g, "us.scha.l11"), d(17_000));
    assert_eq!(money(&g, "us.scha.l12"), d(3_000));
    assert_eq!(money(&g, "us.scha.l13"), Money::ZERO);
    assert_eq!(money(&g, "us.scha.l14"), d(20_000));
    assert_eq!(
        money(
            &g,
            "us.scha.ws.charity_carryover.capital_gain_first.carryforward_2026.2025"
        ),
        d(1_500)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.2025"),
        d(1_500)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(1_500)
    );
    assert_eq!(money(&g, "us.scha.l17"), d(23_000));
    assert_eq!(money(&g, "us.f1040.l15"), d(17_000));
    assert_eq!(money(&g, "us.f1040.l16"), d(1_805));
    assert_eq!(money(&g, "us.f1040.l34"), d(395));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_cc4_unsupported_and_disallowance_boundaries() {
    // CC4-A (1): Single non-publicly-traded item > $5,000 ($6,500 vintage concert violin) -> Section B Unsupported
    let mut cc4a = base_single_graph(95_000, 12_000, "1985-06-15");
    cc4a.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(6_500)));
    cc4a.set_value("us.f8283.a.l1.0.basis", Value::Money(d(2_000)));
    cc4a.set_value(
        "us.f8283.a.l1.0.category",
        Value::Enum("capital_gain_first".into()),
    );
    cc4a.set_value(
        "us.f8283.a.l1.0.is_publicly_traded_security",
        Value::Bool(false),
    );
    cc4a.set_value("us.f8283.a.l1.0.is_vehicle", Value::Bool(false));
    cc4a.set_value(
        "us.f8283.a.l1.0.fmv_method",
        Value::Enum("appraisal".into()),
    );
    cc4a.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    cc4a.recompute_all();
    assert_eq!(cc4a.get_value("us.f8283.required"), &Value::Bool(true));
    assert!(
        cc4a.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.contains(&"us.f8283.a.l1.0.fmv".into())
                && diag.message.contains("Section B")
        }),
        "expected Section B Unsupported diagnostic: {:?}",
        cc4a.get_diagnostics()
    );

    // CC4-A (2): Two $3,000 paintings sharing similar_group_id = "art-1" totaling $6,000 > $5,000 -> Section B Unsupported
    let mut cc4a_group = base_single_graph(95_000, 12_000, "1985-06-15");
    for r in [0, 1] {
        cc4a_group.set_value(format!("us.f8283.a.l1.{r}.fmv"), Value::Money(d(3_000)));
        cc4a_group.set_value(format!("us.f8283.a.l1.{r}.basis"), Value::Money(d(1_000)));
        cc4a_group.set_value(
            format!("us.f8283.a.l1.{r}.category"),
            Value::Enum("capital_gain_first".into()),
        );
        cc4a_group.set_value(
            format!("us.f8283.a.l1.{r}.similar_group_id"),
            Value::Text("art-1".into()),
        );
        cc4a_group.set_value(
            format!("us.f8283.a.l1.{r}.acknowledgment"),
            Value::Bool(true),
        );
    }
    cc4a_group.recompute_all();
    assert!(
        cc4a_group.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.contains(&"us.f8283.a.l1.0.fmv".into())
                && diag.message.contains("Section B")
        }),
        "expected similar_group_id > $5,000 Section B Unsupported: {:?}",
        cc4a_group.get_diagnostics()
    );

    // Publicly traded security held > 12 months with FMV > $5,000 IS allowed in Section A
    let mut pub_sec = base_single_graph(95_000, 12_000, "1985-06-15");
    pub_sec.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(6_500)));
    pub_sec.set_value("us.f8283.a.l1.0.basis", Value::Money(d(2_000)));
    pub_sec.set_value(
        "us.f8283.a.l1.0.date_contributed",
        Value::Date("2025-08-12".parse().unwrap()),
    );
    pub_sec.set_value(
        "us.f8283.a.l1.0.date_acquired",
        Value::Text("2020-01".into()),
    );
    pub_sec.set_value(
        "us.f8283.a.l1.0.is_publicly_traded_security",
        Value::Bool(true),
    );
    pub_sec.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    pub_sec.recompute_all();
    assert_eq!(money(&pub_sec, "us.scha.l12"), d(6_500));
    assert!(
        !pub_sec
            .get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
    );

    // CC4-B: Qualified vehicle over $500 ($2,800 2016 Honda Civic) -> Form 1098-C Unsupported
    let mut cc4b = base_single_graph(95_000, 12_000, "1985-06-15");
    cc4b.set_value("us.f8283.a.l1.0.is_vehicle", Value::Bool(true));
    cc4b.set_value(
        "us.f8283.a.l1.0.vin",
        Value::Text("2HGFC2F59GH501234".into()),
    );
    cc4b.set_value(
        "us.f8283.a.l1.0.description",
        Value::Text("2016 Honda Civic LX sedan, good condition, 94,000 miles".into()),
    );
    cc4b.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(2_800)));
    cc4b.set_value("us.f8283.a.l1.0.basis", Value::Money(d(18_500)));
    cc4b.set_value(
        "us.f8283.a.l1.0.fmv_method",
        Value::Enum("comparable_sales".into()),
    );
    cc4b.set_value(
        "us.f8283.a.l1.0.category",
        Value::Enum("ordinary_first".into()),
    );
    cc4b.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    cc4b.recompute_all();
    assert_eq!(cc4b.get_value("us.f8283.required"), &Value::Bool(true));
    assert!(
        cc4b.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.contains(&"us.f8283.a.l1.0.fmv".into())
                && diag.message.contains("Form 1098-C")
        }),
        "expected Form 1098-C Unsupported diagnostic: {:?}",
        cc4b.get_diagnostics()
    );

    // Vehicle <= $500 ($450) with another $200 gift (total $650 > $500) stays in Section A with cols (e)-(g) waived and VIN padded
    let mut veh_small = base_single_graph(95_000, 12_000, "1985-06-15");
    veh_small.set_value("us.f8283.a.l1.0.is_vehicle", Value::Bool(true));
    veh_small.set_value("us.f8283.a.l1.0.vin", Value::Text("123456789012345".into()));
    veh_small.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(450)));
    veh_small.set_value("us.f8283.a.l1.0.basis", Value::Money(d(4_000)));
    veh_small.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    veh_small.set_value("us.f8283.a.l1.1.fmv", Value::Money(d(200)));
    veh_small.recompute_all();
    assert_eq!(veh_small.get_value("us.f8283.required"), &Value::Bool(true));
    assert_eq!(
        veh_small.get_value("us.f8283.a.l1.0.cols_efg_waived"),
        &Value::Bool(true)
    );
    assert_eq!(
        veh_small.get_value("us.f8283.a.l1.0.col_b_vin"),
        &Value::Text("00123456789012345".into())
    );
    assert_eq!(money(&veh_small, "us.scha.l12"), d(650));

    // CC4-C Case 1 (<= $500): Torn sofa claimed at $350 not in good used condition -> Disallowed ($0) + Error
    let mut cc4c_1 = base_single_graph(95_000, 12_000, "1985-06-15");
    cc4c_1.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(350)));
    cc4c_1.set_value(
        "us.f8283.a.l1.0.is_clothing_or_household",
        Value::Bool(true),
    );
    cc4c_1.set_value("us.f8283.a.l1.0.is_good_used_condition", Value::Bool(false));
    cc4c_1.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    cc4c_1.recompute_all();
    assert_eq!(money(&cc4c_1, "us.f8283.a.l1.0.col_h"), Money::ZERO);
    assert_eq!(money(&cc4c_1, "us.scha.l12"), Money::ZERO);
    assert!(
        cc4c_1.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.contains(&"us.f8283.a.l1.0.fmv".into())
                && diag.message.contains("good used condition")
        }),
        "expected blocking Error for <= $500 poor-condition household item: {:?}",
        cc4c_1.get_diagnostics()
    );

    // CC4-C Case 2 (> $500): Damaged antique dining table claimed at $800 not in good used condition -> Unsupported
    let mut cc4c_2 = base_single_graph(95_000, 12_000, "1985-06-15");
    cc4c_2.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(800)));
    cc4c_2.set_value(
        "us.f8283.a.l1.0.is_clothing_or_household",
        Value::Bool(true),
    );
    cc4c_2.set_value("us.f8283.a.l1.0.is_good_used_condition", Value::Bool(false));
    cc4c_2.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));
    cc4c_2.recompute_all();
    assert_eq!(cc4c_2.get_value("us.f8283.required"), &Value::Bool(true));
    assert!(
        cc4c_2.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.contains(&"us.f8283.a.l1.0.fmv".into())
                && diag.message.contains("qualified appraisal")
        }),
        "expected Unsupported for > $500 poor-condition single item: {:?}",
        cc4c_2.get_diagnostics()
    );
}

#[test]
fn pub526_carryover_example_2_and_overflow_statement_and_field_map() {
    // Pub 526 Carryover Example 2 (irs.p526.2025 pp. 28-29):
    // AGI = $24,000, current 2025 cash_first = $6,000, current 2025 ordinary_other = $3,000,
    // 2024 capital_gain_first carryover = $5,000.
    // 50%-limit org claims (current $6,000 + carryover $5,000 = $11,000) reduce the 50% cap ($12,000)
    // to $1,000 before current-year 30% ordinary_other ($3,000) is deducted.
    let mut g = base_single_graph(24_000, 1_500, "1980-06-15");
    add_cash_gift(&mut g, "cash_first", 0, 6_000);
    add_cash_gift(&mut g, "ordinary_other", 0, 3_000);
    g.set_value("us.scha.charity.carryover.0.year", Value::Integer(2024));
    g.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("capital_gain_first".into()),
    );
    g.set_value("us.scha.charity.carryover.0.amount", Value::Money(d(5_000)));
    g.set_value("us.f8283.l0.prior_8283_copies_attached", Value::Bool(true));
    g.recompute_all();

    assert_eq!(money(&g, "us.scha.ws.charity.l13"), d(6_000));
    assert_eq!(money(&g, "us.scha.ws.charity.l20"), d(11_000));
    assert_eq!(money(&g, "us.scha.ws.charity.l24"), d(1_000));
    assert_eq!(money(&g, "us.scha.l11"), d(7_000));
    assert_eq!(money(&g, "us.scha.l12"), Money::ZERO);
    assert_eq!(
        money(
            &g,
            "us.scha.ws.charity_carryover.capital_gain_first.2024.absorbed"
        ),
        d(5_000)
    );
    assert_eq!(money(&g, "us.scha.l13"), d(5_000));
    assert_eq!(money(&g, "us.scha.l14"), d(12_000));
    assert_eq!(
        money(
            &g,
            "us.scha.ws.charity_carryover.ordinary_other.carryforward_2026.2025"
        ),
        d(2_000)
    );
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(2_000)
    );

    // 5th row (r == 4) continuation statement boundary
    let mut row5 = base_single_graph(95_000, 12_000, "1985-06-15");
    for r in 0..5 {
        row5.set_value(format!("us.f8283.a.l1.{r}.fmv"), Value::Money(d(200)));
    }
    row5.recompute_all();
    assert_eq!(
        row5.get_value("us.f8283.a.has_overflow_statement"),
        &Value::Bool(true)
    );
    assert!(row5.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported && diag.ids.contains(&"us.f8283.a.l1.4.fmv".into())
    }));

    // Validate forms/2025/f8283.fields.toml structure and mapped Section A widgets
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let map_str = std::fs::read_to_string(root.join("forms/2025/f8283.fields.toml")).unwrap();
    let map: toml::Value = toml::from_str(&map_str).unwrap();
    assert_eq!(map["form"].as_str(), Some("f8283"));
    assert_eq!(map["jurisdiction"].as_str(), Some("us"));
    assert_eq!(map["year"].as_integer(), Some(2025));
    assert_eq!(map["source"].as_str(), Some("irs.f8283.2025"));
    assert_eq!(map["sequence"].as_str(), Some("36"));
    let fields = map["fields"].as_array().unwrap();
    assert!(fields.len() > 45);
    assert_eq!(
        fields
            .iter()
            .filter(|f| {
                let id = f["id"].as_str().unwrap_or("");
                id.starts_with("us.f8283.a.")
                    || matches!(
                        id,
                        "id.taxpayer.name"
                            | "id.taxpayer.ssn"
                            | "us.f8283.l0.entity_name"
                            | "us.f8283.l0.entity_tin"
                            | "us.f8283.l0.family_passthrough"
                    )
            })
            .count(),
        45
    );
    for r in 0..4 {
        for col in [
            "donee",
            "is_vehicle",
            "vin",
            "description",
            "date_contributed",
            "date_acquired",
            "acquisition_manner",
            "basis",
            "fmv",
            "fmv_method",
        ] {
            let expected_id = format!("us.f8283.a.l1.{r}.{col}");
            assert!(
                fields
                    .iter()
                    .any(|f| f["id"].as_str() == Some(&expected_id)),
                "missing field {expected_id} in f8283.fields.toml"
            );
        }
    }
}
