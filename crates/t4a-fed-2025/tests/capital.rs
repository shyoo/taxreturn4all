use t4a_fed_2025::register;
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
fn money(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(d(n)));
}
fn flag(g: &mut Graph, root: &str, field: &str) {
    g.set_value(format!("{root}.{field}"), Value::Bool(true));
}
fn text(g: &mut Graph, root: &str, field: &str, v: &str) {
    g.set_value(format!("{root}.{field}"), Value::Text(v.into()));
}
fn lot(g: &mut Graph, root: &str, proceeds: i64, basis: i64, term: &str, covered: bool) {
    let broker = root.starts_with("us.1099-b");
    money(
        g,
        &format!("{root}.{}", if broker { "box1d" } else { "proceeds" }),
        proceeds,
    );
    money(
        g,
        &format!("{root}.{}", if broker { "box1e" } else { "basis" }),
        basis,
    );
    text(g, root, if broker { "box2" } else { "term" }, term);
    flag(g, root, "records_complete");
    flag(g, root, "wash_sale_reviewed");
    if covered {
        flag(g, root, "box12");
    }
}
fn expect(g: &mut Graph, id: &str, n: i64) {
    assert_eq!(g.get_value(id), &Value::Money(d(n)), "{id}");
}

#[test]
fn i1040sd_2025_direct_reporting_examples_1_2_3() {
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 6000, 2000, "long", true);
    expect(&mut g, "us.schd.l8a.h", 4000);
    lot(&mut g, "us.1099-b.1", 5000, 3000, "long", true);
    expect(&mut g, "us.schd.l8a.d", 11000);
    expect(&mut g, "us.schd.l8a.e", 5000);
    expect(&mut g, "us.schd.l8a.h", 6000);
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 6000, 2000, "long", false);
    expect(&mut g, "us.schd.l8a.h", 0);
    expect(&mut g, "us.schd.l9.h", 4000);
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 6000, 2000, "long", true);
    money(&mut g, "us.1099-b.0.correct_basis", 3000);
    expect(&mut g, "us.schd.l8a.h", 0);
    expect(&mut g, "us.schd.l8b.g", -1000);
    expect(&mut g, "us.schd.l8b.h", 3000);
}

#[test]
fn document_count_is_not_a_lot() {
    // Documents entered in the app or a scenario also record `us.1099-b.count`.
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 6000, 2000, "long", true);
    g.set_value("us.1099-b.count", Value::Integer(1));
    expect(&mut g, "us.schd.l8a.h", 4000);
    assert_eq!(g.get_diagnostics(), Vec::new());
}

#[test]
fn f1040sd_page2_routes_only_the_active_summary_questions() {
    // Registered official f1040sd (2025) p.2, instructions at lines 16-22.
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 6000, 2000, "long", true);
    for id in ["us.schd.l17.yes", "us.schd.l20.yes"] {
        assert_eq!(g.get_value(id), &Value::Bool(true), "{id}");
    }
    for id in [
        "us.schd.l17.no",
        "us.schd.l20.no",
        "us.schd.l22.yes",
        "us.schd.l22.no",
    ] {
        assert_eq!(g.get_value(id), &Value::Bool(false), "{id}");
    }
    // A supplied Form 4952 prevents taking the line-20 Yes route.
    money(&mut g, "us.f4952.l4g", 1);
    assert_eq!(g.get_value("us.schd.l20.yes"), &Value::Bool(false));
    assert_eq!(g.get_value("us.schd.l20.no"), &Value::Bool(true));
    // A loss bypasses questions 17 and 20, then answers question 22.
    g.set_value("us.f4952.l4g", Value::Absent);
    money(&mut g, "us.1099-b.0.box1e", 8000);
    money(&mut g, "us.1099-div.0.box1a", 300);
    money(&mut g, "us.1099-div.0.box1b", 300);
    for id in [
        "us.schd.l17.yes",
        "us.schd.l17.no",
        "us.schd.l20.yes",
        "us.schd.l20.no",
    ] {
        assert_eq!(g.get_value(id), &Value::Bool(false), "{id}");
    }
    assert_eq!(g.get_value("us.schd.l22.yes"), &Value::Bool(true));
    money(&mut g, "us.1099-div.0.box1b", 0);
    assert_eq!(g.get_value("us.schd.l22.no"), &Value::Bool(true));
}

#[test]
fn i8949_and_i1040sd_2025_gain_loss_adjustment_examples() {
    for (basis, expense, result) in [(2000, 0, 4000), (8000, 0, -2000), (2000, 1000, 3000)] {
        let mut g = graph();
        lot(&mut g, "us.capital_sales.0", 6000, basis, "short", false);
        money(&mut g, "us.capital_sales.0.selling_expenses", expense);
        expect(&mut g, "us.f8949.c.l2.h", result);
    }
    // i8949 p.11 Example4: preserve IRS-reported basis and correct through column(g).
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 1000, 900, "short", true);
    money(&mut g, "us.1099-b.0.correct_basis", 100);
    text(&mut g, "us.1099-b.0", "adjustment_codes", "B");
    expect(&mut g, "us.f8949.a.l2.e", 900);
    expect(&mut g, "us.f8949.a.l2.g", 800);
    expect(&mut g, "us.f8949.a.l2.h", 900);
    // p.8 combined code arithmetic; home exclusion itself remains unsupported.
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 320000, 100000, "long", false);
    text(&mut g, "us.capital_sales.0", "adjustment_codes", "EH");
    g.get_value("us.capital.review");
    assert!(!g.get_diagnostics().is_empty());
}

#[test]
fn i8949_2025_digital_examples_5_6() {
    for (proceeds, basis, term, category) in
        [(3000, 1000, "long", "l"), (12000, 10000, "short", "i")]
    {
        let mut g = graph();
        lot(&mut g, "us.capital_sales.0", proceeds, basis, term, false);
        flag(&mut g, "us.capital_sales.0", "digital_asset");
        expect(&mut g, &format!("us.f8949.{category}.l2.h"), 2000);
    }
    // The second example's $10,000 services receipt belongs to Schedule C, separately.
}

#[test]
fn pub550_2025_normalized_basis_and_proceeds_examples() {
    // Pub550 pp.60,62,63,66,68-69,100: correct basis is independently substantiated.
    for (proceeds, basis, expected) in [
        (1300, 1200, 100),
        (2000, 1380, 620),
        (1500, 1050, 450),
        (10100, 10000, 100),
        (9900, 10000, -100),
        (10000, 7000, 3000),
        (3000, 2400, 600),
        (1000, 800, 200),
        (1000, 750, 250),
        (6720, 5000, 1720),
        (6720, 4662, 2058),
    ] {
        let mut g = graph();
        lot(&mut g, "us.capital_sales.0", proceeds, basis, "long", false);
        expect(&mut g, "us.schd.l10.h", expected);
    }
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 2425, 1000, "long", true);
    expect(&mut g, "us.schd.l8a.d", 2425);
    expect(&mut g, "us.schd.l8a.h", 1425);
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 10000, 1000, "long", true);
    money(&mut g, "us.1099-b.0.selling_expenses", 100);
    expect(&mut g, "us.schd.l8b.d", 10000);
    expect(&mut g, "us.schd.l8b.g", -100);
    expect(&mut g, "us.schd.l8b.h", 8900);
}

#[test]
fn pub550_2025_wash_sale_examples_with_verified_manual_basis_allocation() {
    // p.86 Example1, p.87 unequal replacements and four-purchase matching Example2.
    for (proceeds, basis, wash, allowed) in [
        (750, 1000, 250, 0),
        (4000, 5000, 750, -250),
        (4000, 5000, 1000, 0),
    ] {
        let mut g = graph();
        lot(&mut g, "us.1099-b.0", proceeds, basis, "short", true);
        money(&mut g, "us.1099-b.0.wash_disallowed", wash);
        flag(&mut g, "us.1099-b.0", "wash_basis_transferred");
        text(&mut g, "us.1099-b.0", "adjustment_codes", "W");
        expect(&mut g, "us.schd.l1b.g", wash);
        expect(&mut g, "us.schd.l1b.h", allowed);
    }
    // The replacement basis (1050;3250/1375;two500 allocations) is factual input,
    // never an inference from a broker wash-sale box or an automated lot ledger.
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 750, 1000, "short", true);
    money(&mut g, "us.1099-b.0.box1g", 250);
    g.get_value("us.capital.review");
    assert!(!g.get_diagnostics().is_empty());
}

#[test]
fn supported_adjustment_codes_and_market_discount_limit() {
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 1200, 1000, "short", true);
    money(&mut g, "us.1099-b.0.box1f", 300);
    text(&mut g, "us.1099-b.0", "adjustment_codes", "D");
    expect(&mut g, "us.capital.market_discount_interest", 200);
    expect(&mut g, "us.schd.l1b.h", 0);
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 2000, 1000, "short", true);
    text(&mut g, "us.1099-b.0", "correct_term", "long");
    text(&mut g, "us.1099-b.0", "adjustment_codes", "T");
    expect(&mut g, "us.schd.l8b.h", 1000);
    expect(&mut g, "us.schd.l1a.h", 0);
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 2000, 1000, "long", true);
    flag(&mut g, "us.1099-b.0", "collectible");
    text(&mut g, "us.1099-b.0", "adjustment_codes", "C");
    expect(&mut g, "us.schd.l18", 1000);
}

#[test]
fn pub550_2025_specialty_examples_require_explicit_diagnostics() {
    // Preserve scope boundaries for examples listed in specs, rather than turn
    // assumed basis/character into an uncertified specialty calculation.
    for specialty in [
        "gift_dual_basis_p60",
        "gift_tax_basis_p61",
        "stock_dividend_p63",
        "nonidentical_dividend_p64",
        "stock_rights_p65",
        "debt_assumption_p67",
        "average_basis_election_p68",
        "related_party_p74",
        "short_held_fund_distribution_p83",
        "exempt_interest_fund_loss_p83",
        "compensation_wash_sale_p86",
        "same_day_prior_year_wash_p87",
        "short_sale_wash_p88",
        "nondividend_basis_ledger_p31",
    ] {
        let mut g = graph();
        lot(&mut g, "us.capital_sales.0", 9500, 10000, "long", false);
        text(&mut g, "us.capital_sales.0", "special_case", specialty);
        g.get_value("us.capital.review");
        assert!(!g.get_diagnostics().is_empty(), "{specialty}");
        expect(&mut g, "us.schd.l10.h", 0);
    }
    for code in ["H", "L", "M", "N", "O", "P", "Q", "R", "S", "X", "Y", "Z"] {
        let mut g = graph();
        lot(&mut g, "us.capital_sales.0", 1000, 500, "long", false);
        text(&mut g, "us.capital_sales.0", "adjustment_codes", code);
        g.get_value("us.capital.review");
        assert!(!g.get_diagnostics().is_empty(), "{code}");
    }
}

#[test]
fn carryover_worksheet_preserves_negative_income_and_short_term_priority() {
    // i1040sd p.10 worksheet, hand-computed synthetic boundary vectors.
    for (income, st, lt, deduction, carry_st, carry_lt) in [
        (26000, -7000, 0, -3000, 4000, 0),
        (26000, -2000, 0, -2000, 0, 0),
        (-4000, -5000, -2000, -3000, 5000, 2000),
        (-1000, -5000, -2000, -3000, 3000, 2000),
        (0, -2000, -5000, -3000, 0, 4000),
        (10000, 2000, -9000, -3000, 0, 4000),
        (10000, -9000, 2000, -3000, 4000, 0),
        (0, 0, 0, 0, 0, 0),
    ] {
        let mut g = graph();
        for (field, value) in [
            ("taxable_income", income),
            ("schd_l7", st),
            ("schd_l15", lt),
            ("schd_l16", st + lt),
            ("schd_l21", deduction),
        ] {
            money(&mut g, &format!("us.capital_loss.prior.{field}"), value);
        }
        expect(&mut g, "us.schd.ws.carryover.l8", carry_st);
        expect(&mut g, "us.schd.ws.carryover.l13", carry_lt);
    }
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    lot(&mut g, "us.capital_sales.0", 1000, 6000, "short", false);
    expect(&mut g, "us.schd.l21", -1500);
}

#[test]
fn special_rate_worksheet_and_amt_transfers() {
    // Single: taxable income304250; ordinary284250; regular CG6000;
    // unrecaptured8000 at25%; collectibles6000 at28%.
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 300000);
    for (field, value) in [("box2a", 20000), ("box2b", 8000), ("box2d", 6000)] {
        money(&mut g, &format!("us.1099-div.0.{field}"), value);
    }
    for (id, value) in [
        ("us.f1040.l15", 304250),
        ("us.schd.l18", 6000),
        ("us.schd.l19", 8000),
        ("us.schd.ws.tax.l13", 6000),
        ("us.schd.ws.tax.l21", 284250),
        ("us.schd.ws.tax.l31", 900),
        ("us.schd.ws.tax.l40", 2000),
        ("us.schd.ws.tax.l43", 1680),
        ("us.schd.ws.tax.l44", 69035),
        ("us.f1040.l16", 73615),
        ("us.f6251.l13", 6000),
        ("us.f6251.l14", 8000),
        ("us.f6251.l15", 14000),
        ("us.f6251.l20", 298250),
        ("us.f6251.l27", 284250),
    ] {
        expect(&mut g, id, value);
    }
}

#[test]
fn capital_updates_match_full_recomputation() {
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 200000);
    lot(&mut g, "us.1099-b.0", 10000, 4000, "long", true);
    for proceeds in [15000, 2000, 4500, 4000, 12000] {
        money(&mut g, "us.1099-b.0.box1d", proceeds);
        let ids = [
            "us.schd.l16",
            "us.f1040.l11b",
            "us.f1040.l16",
            "us.f6251.l7",
            "us.schd.ws.next_carryover.l13",
        ];
        let values: Vec<_> = ids.iter().map(|id| g.get_value(id).clone()).collect();
        g.recompute_all();
        for (id, expected) in ids.iter().zip(values) {
            assert_eq!(g.get_value(id), &expected, "{id}");
        }
    }
}

#[test]
fn special_rate_low_income_and_zero_taxable_income_skip_edges() {
    // i1040sd pp15-16: special gains below the 24% bracket ceiling
    // remain subject to lower ordinary rates, rather than flat25%/28%.
    for (wages, distribution, unrecaptured, collectibles, tax) in [
        (25750, 10000, 0, 10000, 2165),
        (25750, 10000, 10000, 0, 2165),
        (0, 10000, 0, 10000, 0),
        (0, 10000, 10000, 0, 0),
    ] {
        let mut g = graph();
        money(&mut g, "us.w2.0.box1", wages);
        for (field, value) in [
            ("box2a", distribution),
            ("box2b", unrecaptured),
            ("box2d", collectibles),
        ] {
            money(&mut g, &format!("us.1099-div.0.{field}"), value);
        }
        expect(&mut g, "us.f1040.l16", tax);
    }
}

#[test]
fn special_rate_high_income_uses_twenty_percent_band() {
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 800000);
    for (field, value) in [("box2a", 20000), ("box2b", 8000), ("box2d", 6000)] {
        money(&mut g, &format!("us.1099-div.0.{field}"), value);
    }
    // Ordinary taxable income784250 exceeds the single15% ceiling533400.
    // All6000 ordinary LTCG therefore uses20%; special subsets retain25/28%.
    expect(&mut g, "us.schd.ws.tax.l30", 0);
    expect(&mut g, "us.schd.ws.tax.l33", 6000);
    expect(&mut g, "us.schd.ws.tax.l34", 1200);
    expect(&mut g, "us.schd.ws.tax.l40", 2000);
    expect(&mut g, "us.schd.ws.tax.l43", 1680);
}

#[test]
fn market_discount_uses_corrected_economic_basis() {
    // i8949 p11 worksheet expressly uses corrected amounts. Correct basis1100
    // means gain100, although broker basis900 initially suggests gain300.
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 1200, 900, "long", true);
    money(&mut g, "us.1099-b.0.correct_basis", 1100);
    money(&mut g, "us.1099-b.0.box1f", 250);
    text(&mut g, "us.1099-b.0", "adjustment_codes", "BD");
    expect(&mut g, "us.capital.market_discount_interest", 100);
    expect(&mut g, "us.f8949.d.l2.g", -300);
    expect(&mut g, "us.f8949.d.l2.h", 0);
}

#[test]
fn malformed_and_unsupported_capital_inputs_cannot_silently_pass() {
    for (field, value) in [
        ("box3", Value::Text("qof".into())),
        ("special_case", Value::Bool(true)),
        ("correct_basis", Value::Text("unknown".into())),
        ("correct_basis", Value::Money(d(-1))),
        ("box1f", Value::Money(d(-1))),
        ("box1g", Value::Text("unknown".into())),
        ("box5", Value::Text("yes".into())),
        ("records_complete", Value::Text("true".into())),
        ("adjustment_codes", Value::Bool(true)),
    ] {
        let mut g = graph();
        lot(&mut g, "us.1099-b.0", 1000, 2000, "long", true);
        g.set_value(format!("us.1099-b.0.{field}"), value);
        g.get_value("us.capital.review");
        assert!(!g.get_diagnostics().is_empty(), "{field}");
        expect(&mut g, "us.schd.l8a.h", 0);
    }
    for id in ["us.schd.unsupported_gain", "us.f8949.short.l1.0.g"] {
        let mut g = graph();
        money(&mut g, id, 0);
        g.get_value("us.capital.unimplemented_form_inputs");
        assert!(!g.get_diagnostics().is_empty(), "{id}");
    }
}

#[test]
fn lowered_broker_wash_loss_requires_unsupported_explanatory_statement() {
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 750, 1000, "short", true);
    money(&mut g, "us.1099-b.0.box1g", 250);
    money(&mut g, "us.1099-b.0.wash_disallowed", 0);
    flag(&mut g, "us.1099-b.0", "wash_basis_transferred");
    g.get_value("us.capital.review");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("explanatory statement"))
    );
}

#[test]
fn orphaned_negative_or_malformed_distribution_subsets_are_rejected() {
    for (total, subset) in [
        (None, Value::Money(d(100))),
        (Some(100), Value::Money(d(101))),
        (Some(100), Value::Money(d(-1))),
        (Some(100), Value::Text("unknown".into())),
    ] {
        let mut g = graph();
        if let Some(total) = total {
            money(&mut g, "us.1099-div.0.box2a", total);
        }
        g.set_value("us.1099-div.0.box2b", subset);
        g.get_value("us.capital.distribution_review");
        assert!(!g.get_diagnostics().is_empty());
    }
    let mut g = graph();
    money(&mut g, "us.1099-div.0.box2a", 100);
    money(&mut g, "us.1099-div.0.box2b", 60);
    money(&mut g, "us.1099-div.0.box2d", 50);
    g.get_value("us.capital.distribution_review");
    assert!(!g.get_diagnostics().is_empty());
}

#[test]
fn inconsistent_prior_capital_return_and_unsupported_attributes_are_rejected() {
    for (field, value) in [
        ("schd_l16", 5000),
        ("schd_l21", -9000),
        ("canceled_debt_reduction", 0),
    ] {
        let mut g = graph();
        for (field, value) in [
            ("taxable_income", 26000),
            ("schd_l7", -5000),
            ("schd_l15", -2000),
            ("schd_l21", -3000),
        ] {
            money(&mut g, &format!("us.capital_loss.prior.{field}"), value);
        }
        money(&mut g, &format!("us.capital_loss.prior.{field}"), value);
        g.get_value("us.schd.ws.carryover.l1");
        assert!(!g.get_diagnostics().is_empty(), "{field}");
    }
}

#[test]
fn market_discount_transfers_once_to_1040_interest() {
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 1200, 1000, "long", true);
    money(&mut g, "us.1099-b.0.box1f", 300);
    expect(&mut g, "us.capital.market_discount_interest", 200);
    expect(&mut g, "us.f1040.l2b", 200);
    expect(&mut g, "us.schd.l16", 0);
}

#[test]
fn collectible_code_c_alone_selects_special_rate_worksheet() {
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 300000);
    lot(&mut g, "us.1099-b.0", 7000, 1000, "long", true);
    text(&mut g, "us.1099-b.0", "adjustment_codes", "C");
    expect(&mut g, "us.schd.l18", 6000);
    expect(&mut g, "us.schd.l8a.h", 0);
    expect(&mut g, "us.schd.ws.tax.l43", 1680);
}

#[test]
fn noncovered_missing_reported_basis_uses_substantiated_correct_basis() {
    let mut g = graph();
    lot(&mut g, "us.1099-b.0", 1500, 1000, "long", false);
    g.set_value("us.1099-b.0.box1e", Value::Absent);
    money(&mut g, "us.1099-b.0.correct_basis", 1100);
    flag(&mut g, "us.1099-b.0", "box5");
    expect(&mut g, "us.schd.l9.e", 1100);
    expect(&mut g, "us.schd.l9.h", 400);
    g.get_value("us.capital.review");
    assert!(g.get_diagnostics().is_empty());
}

#[test]
fn qsbs_distribution_is_unsupported_even_without_total_box() {
    let mut g = graph();
    money(&mut g, "us.1099-div.0.box2c", 100);
    g.get_value("us.capital.distribution_review");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id.ends_with("box2c")))
    );
}

#[test]
fn next_year_capital_loss_carryovers_under_positive_and_negative_taxable_income() {
    // Vector 1: Standard short-term loss exceeding $3,000 limit with positive taxable income.
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 50000);
    lot(&mut g, "us.capital_sales.0", 0, 10000, "short", false);
    expect(&mut g, "us.schd.l7", -10000);
    expect(&mut g, "us.schd.l16", -10000);
    expect(&mut g, "us.schd.l21", -3000);
    expect(&mut g, "us.f1040.l7a", -3000);
    expect(&mut g, "us.f1040.l11b", 47000);
    expect(&mut g, "us.f1040.l14", 15750);
    expect(&mut g, "us.f1040.l15", 31250);
    // Next-year carryover worksheet lines 1-13
    expect(&mut g, "us.schd.ws.next_carryover.l1", 31250);
    expect(&mut g, "us.schd.ws.next_carryover.l2", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l3", 34250);
    expect(&mut g, "us.schd.ws.next_carryover.l4", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l5", 10000);
    expect(&mut g, "us.schd.ws.next_carryover.l6", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l7", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l8", 7000);
    expect(&mut g, "us.schd.ws.next_carryover.l9", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l13", 0);

    // Vector 2: Negative taxable income before zero floor preserves full carryovers without loss absorption.
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 10000);
    lot(&mut g, "us.capital_sales.0", 0, 5000, "short", false);
    lot(&mut g, "us.capital_sales.1", 0, 2000, "long", false);
    expect(&mut g, "us.schd.l7", -5000);
    expect(&mut g, "us.schd.l15", -2000);
    expect(&mut g, "us.schd.l16", -7000);
    expect(&mut g, "us.schd.l21", -3000);
    expect(&mut g, "us.f1040.l7a", -3000);
    expect(&mut g, "us.f1040.l11b", 7000);
    expect(&mut g, "us.f1040.l14", 15750);
    expect(&mut g, "us.f1040.l15", 0); // Floored at zero on Form 1040 line 15
    // Carryover worksheet line 1 retains the signed negative taxable income (-$8,750)
    expect(&mut g, "us.schd.ws.next_carryover.l1", -8750);
    expect(&mut g, "us.schd.ws.next_carryover.l2", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l3", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l4", 0); // Zero deduction absorbed
    expect(&mut g, "us.schd.ws.next_carryover.l5", 5000);
    expect(&mut g, "us.schd.ws.next_carryover.l7", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l8", 5000); // Full $5,000 ST carried to 2026
    expect(&mut g, "us.schd.ws.next_carryover.l9", 2000);
    expect(&mut g, "us.schd.ws.next_carryover.l11", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l12", 0);
    expect(&mut g, "us.schd.ws.next_carryover.l13", 2000); // Full $2,000 LT carried to 2026

    // Vector 3: Priority ordering: short-term loss absorbed first, remainder absorbs long-term loss.
    let mut g = graph();
    money(&mut g, "us.w2.0.box1", 60000);
    lot(&mut g, "us.capital_sales.0", 0, 1000, "short", false);
    lot(&mut g, "us.capital_sales.1", 0, 5000, "long", false);
    expect(&mut g, "us.schd.l7", -1000);
    expect(&mut g, "us.schd.l15", -5000);
    expect(&mut g, "us.schd.l16", -6000);
    expect(&mut g, "us.schd.l21", -3000);
    expect(&mut g, "us.schd.ws.next_carryover.l4", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l5", 1000);
    expect(&mut g, "us.schd.ws.next_carryover.l7", 3000);
    expect(&mut g, "us.schd.ws.next_carryover.l8", 0); // $1,000 ST completely absorbed -> $0 carryover
    expect(&mut g, "us.schd.ws.next_carryover.l9", 5000);
    expect(&mut g, "us.schd.ws.next_carryover.l11", 2000); // $3,000 - $1,000 = $2,000 deduction left for LT
    expect(&mut g, "us.schd.ws.next_carryover.l12", 2000);
    expect(&mut g, "us.schd.ws.next_carryover.l13", 3000); // $5,000 - $2,000 = $3,000 LT carried over
}

#[test]
fn worthless_and_forfeited_stock_ordinary_loss_and_unsupported_scope() {
    // 1. Supported representation: substantiated lot with $0 proceeds and complete records.
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 0, 4500, "long", false);
    expect(&mut g, "us.schd.l10.d", 0);
    expect(&mut g, "us.schd.l10.e", 4500);
    expect(&mut g, "us.schd.l10.h", -4500);
    expect(&mut g, "us.schd.l15", -4500);
    expect(&mut g, "us.schd.l16", -4500);
    expect(&mut g, "us.schd.l21", -3000);
    g.get_value("us.capital.review");
    assert!(g.get_diagnostics().is_empty());

    // 2. Unsupported IRC § 1244 ordinary loss classification.
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 0, 4500, "long", false);
    text(
        &mut g,
        "us.capital_sales.0",
        "special_case",
        "sec1244_ordinary_loss",
    );
    g.get_value("us.capital.review");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("Specialty capital transaction"))
    );
    expect(&mut g, "us.schd.l10.h", 0);

    // 3. Unsupported abandoned property / non-capital forfeiture.
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 0, 4500, "long", false);
    text(
        &mut g,
        "us.capital_sales.0",
        "special_case",
        "abandoned_partnership_interest",
    );
    g.get_value("us.capital.review");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("Specialty capital transaction"))
    );

    // 4. Missing substantiated basis is rejected (absent basis is never zero basis).
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 0, 4500, "long", false);
    g.set_value("us.capital_sales.0.basis", Value::Absent);
    g.get_value("us.capital.review");
    assert!(g.get_diagnostics().iter().any(|d| {
        d.message
            .contains("Missing proceeds or substantiated basis")
    }));

    // 5. Missing records confirmation is rejected.
    let mut g = graph();
    lot(&mut g, "us.capital_sales.0", 0, 4500, "long", false);
    g.set_value("us.capital_sales.0.records_complete", Value::Bool(false));
    g.get_value("us.capital.review");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("Complete lot basis/term records"))
    );
}

#[test]
fn prior_year_capital_loss_records_and_consistency_checks() {
    // 1. Missing mandatory deduction line 21 emits records diagnostic.
    let mut g = graph();
    money(&mut g, "us.capital_loss.prior.taxable_income", 25000);
    money(&mut g, "us.capital_loss.prior.schd_l7", -4000);
    money(&mut g, "us.capital_loss.prior.schd_l15", 0);
    g.get_value("us.schd.ws.carryover.l1");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id.ends_with("records")))
    );

    // 2. Positive deduction amount is rejected.
    let mut g = graph();
    money(&mut g, "us.capital_loss.prior.taxable_income", 25000);
    money(&mut g, "us.capital_loss.prior.schd_l7", -4000);
    money(&mut g, "us.capital_loss.prior.schd_l15", 0);
    money(&mut g, "us.capital_loss.prior.schd_l21", 3000);
    g.get_value("us.schd.ws.carryover.l1");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id.ends_with("inconsistent_return")))
    );

    // 3. Deduction present when prior return had net capital gain is rejected.
    let mut g = graph();
    money(&mut g, "us.capital_loss.prior.taxable_income", 25000);
    money(&mut g, "us.capital_loss.prior.schd_l7", 2000);
    money(&mut g, "us.capital_loss.prior.schd_l15", 1000);
    money(&mut g, "us.capital_loss.prior.schd_l21", -3000);
    g.get_value("us.schd.ws.carryover.l1");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id.ends_with("inconsistent_return")))
    );

    // 4. Deduction magnitude exceeding net loss is rejected.
    let mut g = graph();
    money(&mut g, "us.capital_loss.prior.taxable_income", 25000);
    money(&mut g, "us.capital_loss.prior.schd_l7", -1000);
    money(&mut g, "us.capital_loss.prior.schd_l15", 0);
    money(&mut g, "us.capital_loss.prior.schd_l21", -3000);
    g.get_value("us.schd.ws.carryover.l1");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.ids.iter().any(|id| id.ends_with("inconsistent_return")))
    );
}
