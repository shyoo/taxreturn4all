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

fn assert_rate(g: &Graph, id: &str, expected: &str) {
    assert_eq!(
        g.get_value(id).as_rate(),
        Some(Rate::decimal(expected).unwrap()),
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

fn has_diag_containing(g: &Graph, severity: Severity, needle: &str) -> bool {
    g.get_diagnostics().into_iter().any(|diag| {
        diag.severity == severity
            && (diag.message.contains(needle) || diag.ids.iter().any(|id| id.contains(needle)))
    })
}

#[test]
fn example1_f1116_multi_basket_951a_branch_passive() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-06-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));

        // section_951a (§ 951A(a) NCTI): $30,000 on Sch 1 Line 8o + $4,000 post-6/28/2025 PTEP tax (90% = $3,600)
        g.set_value("us.sch1.l8o", Value::Money(m("30000")));
        g.set_value(
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            Value::Money(m("4000")),
        );

        // branch (Foreign QBU on Sch C): $40,000 gross, $10,000 expenses ($30,000 net), $6,000 tax
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("40000")));
        g.set_value("us.schc.0.total_expenses", Value::Money(m("10000")));
        g.set_value("us.schc.0.statutory_employee", Value::Bool(true));
        g.set_value("us.schc.0.is_qbi_eligible", Value::Bool(false));
        g.set_value(
            "us.f1116.branch.gross_foreign_income",
            Value::Money(m("40000")),
        );
        g.set_value("us.f1116.branch.l2_input", Value::Money(m("10000")));
        g.set_value("us.f1116.branch.tax_paid", Value::Money(m("6000")));

        // passive: $10,000 foreign interest, $1,500 tax paid
        g.set_value("us.1099-int.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("1500")));
        g.set_value(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(m("10000")),
        );
        // Line 3e worldwide gross income includes Schedule C gross ($40k) before $10k direct expenses
        g.set_value("us.f1116.gross_worldwide_income", Value::Money(m("180000")));
    });

    assert_no_blocking_diags(&g);
    assert_eq!(
        g.get_value("us.f1116.direct_election_applied").as_bool(),
        Some(false)
    );
    assert_money(&g, "us.f1040.l11b", "170000");
    assert_money(&g, "us.f1040.l15", "153900");
    assert_money(&g, "us.f1040.l16", "29534");
    assert_money(&g, "us.f1116.total_gross_foreign_income", "80000");
    assert_money(&g, "us.f1116.l18", "153900");
    assert_money(&g, "us.f1116.l20", "29534");

    // section_951a: § 904(b)(5) & § 904(c) & § 960(d)(4)
    assert_money(&g, "us.f1116.section_951a.l1a", "30000");
    assert_money(&g, "us.f1116.section_951a.l3g", "0");
    assert_money(&g, "us.f1116.section_951a.l4a", "0");
    assert_money(&g, "us.f1116.section_951a.l4b", "0");
    assert_money(&g, "us.f1116.section_951a.l7", "30000");
    assert_money(&g, "us.f1116.section_951a.l8", "3600");
    assert_money(&g, "us.f1116.section_951a.l10", "0");
    assert_money(&g, "us.f1116.section_951a.l17", "30000");
    assert_rate(&g, "us.f1116.section_951a.l19", "0.1949");
    assert_money(&g, "us.f1116.section_951a.l21", "5756");
    assert_money(&g, "us.f1116.section_951a.l24", "3600");
    assert_money(&g, "us.f1116.l25", "3600");

    // branch
    assert_money(&g, "us.f1116.branch.l3a", "16100");
    assert_rate(&g, "us.f1116.branch.l3f", "0.2222");
    assert_money(&g, "us.f1116.branch.l3g", "3577");
    assert_money(&g, "us.f1116.branch.l7", "26423");
    assert_rate(&g, "us.f1116.branch.l19", "0.1717");
    assert_money(&g, "us.f1116.branch.l21", "5071");
    assert_money(&g, "us.f1116.branch.l24", "5071");
    assert_money(&g, "us.f1116.l26", "5071");

    // passive
    assert_money(&g, "us.f1116.passive.l3a", "16100");
    assert_rate(&g, "us.f1116.passive.l3f", "0.0556");
    assert_money(&g, "us.f1116.passive.l3g", "895");
    assert_money(&g, "us.f1116.passive.l7", "9105");
    assert_rate(&g, "us.f1116.passive.l19", "0.0592");
    assert_money(&g, "us.f1116.passive.l21", "1748");
    assert_money(&g, "us.f1116.passive.l24", "1500");
    assert_money(&g, "us.f1116.l27", "1500");

    // Part IV summary -> Schedule 3 Line 1
    assert_money(&g, "us.f1116.l32", "10171");
    assert_money(&g, "us.f1116.l35", "10171");
    assert_money(&g, "us.sch3.l1", "10171");

    // Sub-check 1: § 904(j) disabled when branch or section_951a has activity even with <= $300 statement tax
    let (g_j_off, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-06-15")));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("2000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("100")));
        g.set_value(
            "us.f1116.branch.gross_foreign_income",
            Value::Money(m("2000")),
        );
        g.set_value("us.f1116.branch.tax_paid", Value::Money(m("200")));
    });
    assert_eq!(
        g_j_off
            .get_value("us.f1116.direct_election_applied")
            .as_bool(),
        Some(false)
    );

    // Sub-check 2: $5,000 gross foreign income threshold sums across all 4 baskets;
    // branch apportions mortgage interest while section_951a remains $0 under § 904(b)(5)(B).
    let (g_5k, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-06-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.scha.mortgage_interest_1098", Value::Money(m("20000")));
        g.set_value(
            "us.scha.mortgage.newer_acquisition_average",
            Value::Money(m("300000")),
        );
        g.set_value("us.scha.mortgage.is_eligible", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.sch1.l8o", Value::Money(m("4000")));
        g.set_value(
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            Value::Money(m("500")),
        );
        g.set_value(
            "us.f1116.branch.gross_foreign_income",
            Value::Money(m("2000")),
        );
        g.set_value("us.f1116.branch.tax_paid", Value::Money(m("200")));
    });
    assert_no_blocking_diags(&g_5k);
    assert_money(&g_5k, "us.f1116.total_gross_foreign_income", "6000");
    assert_money(&g_5k, "us.f1116.section_951a.l4a", "0");
    assert_money(&g_5k, "us.f1116.section_951a.l4b", "0");
    assert!(g_5k.get_value("us.f1116.branch.l4a").as_money().unwrap() > Money::ZERO);
}

#[test]
fn example2_amt_f1116_full_simplified_904j_and_threshold() {
    let base_setup = |g: &mut Graph| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(m("50000")));

        g.set_value("us.scha.sales_tax_election", Value::Bool(true));
        g.set_value("us.scha.taxes.sales", Value::Money(m("12000")));
        g.set_value("us.scha.salt_real_estate_tax", Value::Money(m("10000")));
        g.set_value("us.scha.charity_cash", Value::Money(m("9000")));
        g.set_value("us.amt.iso_spread", Value::Money(m("120000")));

        g.set_value(
            "us.f1116.general.gross_foreign_income",
            Value::Money(m("50000")),
        );
        g.set_value("us.f1116.general.tax_paid", Value::Money(m("12000")));
    };

    // Main Case: Full AMT Form 1116 (§ 59(a)(1))
    let (g, _) = eval_graph(base_setup);
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l15", "170000");
    assert_money(&g, "us.f1040.l16", "33398");
    assert_money(&g, "us.f1116.general.l3a", "22000");
    assert_money(&g, "us.f1116.general.l3b", "8000");
    assert_money(&g, "us.f1116.general.l3g", "7500");
    assert_money(&g, "us.f1116.general.l17", "42500");
    assert_money(&g, "us.f1116.general.l24", "8350");
    assert_money(&g, "us.sch3.l1", "8350");
    assert_money(&g, "us.f6251.l10", "25048");
    assert_money(&g, "us.f6251.l4", "312000");
    assert_money(&g, "us.f6251.l5", "90100");
    assert_money(&g, "us.f6251.l6", "221900");
    assert_money(&g, "us.f6251.l7", "57694");

    assert_money(&g, "us.f1116.amt.general.l1a", "50000");
    assert_money(&g, "us.f1116.amt.general.l3a", "0");
    assert_money(&g, "us.f1116.amt.general.l3b", "8000");
    assert_money(&g, "us.f1116.amt.general.l3e", "320000");
    assert_rate(&g, "us.f1116.amt.general.l3f", "0.1563");
    assert_money(&g, "us.f1116.amt.general.l3g", "1250");
    assert_money(&g, "us.f1116.amt.general.l17", "48750");
    assert_money(&g, "us.f1116.amt.l18", "312000");
    assert_rate(&g, "us.f1116.amt.general.l19", "0.1563");
    assert_money(&g, "us.f1116.amt.l20", "57694");
    assert_money(&g, "us.f1116.amt.general.l21", "9018");
    assert_money(&g, "us.f1116.amt.l35", "9018");
    assert_money(&g, "us.f1116.amt.total", "9018");
    assert_money(&g, "us.f6251.l8", "9018");
    assert_money(&g, "us.f6251.l9", "48676");
    assert_money(&g, "us.f6251.l11", "23628");
    assert_money(&g, "us.sch2.l2", "23628");

    // Simplified Limitation Election (§ 59(a)(3))
    let (g_simp, _) = eval_graph(|g| {
        base_setup(g);
        g.set_value("us.f6251.amt_ftc_simplified", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_simp);
    assert_money(&g_simp, "us.f1116.amt.general.l17", "42500");
    assert_rate(&g_simp, "us.f1116.amt.general.l19", "0.1362");
    assert_money(&g_simp, "us.f1116.amt.general.l21", "7858");
    assert_money(&g_simp, "us.f6251.l8", "7858");
    assert_money(&g_simp, "us.f6251.l9", "49836");
    assert_money(&g_simp, "us.f6251.l11", "24788");

    // Sub-check: l10 >= l7 skips AMTFTC (f6251.l8 = $0)
    let (g_skip, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-01-15")));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.w2.1.box1", Value::Money(m("40000")));
        g.set_value(
            "us.f1116.general.gross_foreign_income",
            Value::Money(m("40000")),
        );
        g.set_value("us.f1116.general.tax_paid", Value::Money(m("12000")));
    });
    assert_no_blocking_diags(&g_skip);
    assert!(
        g_skip.get_value("us.f6251.l10").as_money().unwrap()
            >= g_skip.get_value("us.f6251.l7").as_money().unwrap()
    );
    assert_money(&g_skip, "us.f6251.l8", "0");
    assert_money(&g_skip, "us.f6251.l11", "0");

    // Sub-check: § 904(j) direct election pass-through when l10 < l7 + explicit override check
    let (g_904j_amt, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1984-01-15")));
        g.set_value("us.w2.0.box1", Value::Money(m("180000")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("3000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("250")));
        g.set_value("us.amt.iso_spread", Value::Money(m("150000")));
    });
    assert_no_blocking_diags(&g_904j_amt);
    assert_eq!(
        g_904j_amt
            .get_value("us.f1116.direct_election_applied")
            .as_bool(),
        Some(true)
    );
    assert_money(&g_904j_amt, "us.sch3.l1", "250");
    assert_money(&g_904j_amt, "us.f6251.l8", "250");

    let (g_ov, _) = eval_graph(|g| {
        base_setup(g);
        g.set_value("us.amt.foreign_tax_credit", Value::Money(m("7777")));
    });
    assert_no_blocking_diags(&g_ov);
    assert_money(&g_ov, "us.f6251.l8", "7777");
}

#[test]
fn example3_f4797_1245_1250_lookback_unrecap_and_loss() {
    let base_sales = |g: &mut Graph| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));

        // sale.0: § 1245 equipment held 3 yrs
        g.set_value(
            "us.f4797.sale.0.description",
            Value::Text("CNC Machine".into()),
        );
        g.set_value("us.f4797.sale.0.held_over_1_year", Value::Bool(true));
        g.set_value(
            "us.f4797.sale.0.property_type",
            Value::Enum("sec1245".into()),
        );
        g.set_value(
            "us.f4797.sale.0.gross_sales_price",
            Value::Money(m("30000")),
        );
        g.set_value("us.f4797.sale.0.cost_basis", Value::Money(m("24000")));
        g.set_value("us.f4797.sale.0.expense_of_sale", Value::Money(m("1000")));
        g.set_value(
            "us.f4797.sale.0.depreciation_allowed",
            Value::Money(m("15000")),
        );

        // sale.1: § 1250 27.5-yr straight-line rental building held 6 yrs
        g.set_value(
            "us.f4797.sale.1.description",
            Value::Text("Rental Building".into()),
        );
        g.set_value("us.f4797.sale.1.held_over_1_year", Value::Bool(true));
        g.set_value(
            "us.f4797.sale.1.property_type",
            Value::Enum("sec1250".into()),
        );
        g.set_value("us.f4797.sale.1.is_1099s_or_1099b", Value::Bool(true));
        g.set_value(
            "us.f4797.sale.1.gross_sales_price",
            Value::Money(m("350000")),
        );
        g.set_value("us.f4797.sale.1.cost_basis", Value::Money(m("265000")));
        g.set_value("us.f4797.sale.1.expense_of_sale", Value::Money(m("15000")));
        g.set_value(
            "us.f4797.sale.1.depreciation_allowed",
            Value::Money(m("40000")),
        );

        // sale.2: short-term business laptop held 8 mos (Part II Line 11)
        g.set_value(
            "us.f4797.sale.2.description",
            Value::Text("Business Laptop".into()),
        );
        g.set_value("us.f4797.sale.2.held_over_1_year", Value::Bool(false));
        g.set_value(
            "us.f4797.sale.2.property_type",
            Value::Enum("sec1245".into()),
        );
        g.set_value("us.f4797.sale.2.gross_sales_price", Value::Money(m("1500")));
        g.set_value("us.f4797.sale.2.cost_basis", Value::Money(m("2500")));
        g.set_value(
            "us.f4797.sale.2.depreciation_allowed",
            Value::Money(m("500")),
        );

        g.set_value(
            "us.f4797.nonrecaptured_1231_prior_5yr",
            Value::Money(m("12000")),
        );
    };

    let (g, _) = eval_graph(base_sales);
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f4797.l1a", "350000");
    assert_money(&g, "us.f4797.l27a", "15000");
    assert_money(&g, "us.f4797.l27b", "15000");
    assert_money(&g, "us.f4797.l28g", "0");
    assert_money(&g, "us.f4797.l32", "130000");
    assert_money(&g, "us.f4797.l33", "15000");
    assert_money(&g, "us.f4797.l34", "115000");

    assert_money(&g, "us.f4797.l6", "115000");
    assert_money(&g, "us.f4797.l8", "115000");
    assert_money(&g, "us.f4797.l9", "12000");
    assert_money(&g, "us.f4797.l10", "103000");
    assert_money(&g, "us.f4797.schd_l11_gain", "103000");
    assert_money(&g, "us.schd.l11", "103000");
    assert_eq!(
        g.get_value("us.capital.schedule_required").as_bool(),
        Some(true)
    );

    assert_money(&g, "us.f4797.l11", "-500");
    assert_money(&g, "us.f4797.l12", "0");
    assert_money(&g, "us.f4797.l13", "12000");
    assert_money(&g, "us.f4797.l14", "15000");
    assert_money(&g, "us.f4797.l19", "26500");
    assert_money(&g, "us.f4797.l20b", "26500");
    assert_money(&g, "us.sch1.l4", "26500");

    assert_money(&g, "us.schd.ws.unrecaptured1250.l1", "40000");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l2", "0");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l3", "40000");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l7", "40000");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l8", "12000");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l9", "28000");
    assert_money(&g, "us.schd.ws.unrecaptured1250.l18", "28000");
    assert_money(&g, "us.schd.l19", "28000");
    assert_eq!(
        g.get_value("us.tax_calc.method").as_str(),
        Some("schd_tax_ws")
    );

    // Loss Sub-Check: add sale.3 (nondepreciable_1231 land held 4 yrs sold at -$130,000 loss)
    let (g_loss, _) = eval_graph(|g| {
        base_sales(g);
        g.set_value(
            "us.f4797.sale.3.description",
            Value::Text("Business Land".into()),
        );
        g.set_value("us.f4797.sale.3.held_over_1_year", Value::Bool(true));
        g.set_value(
            "us.f4797.sale.3.property_type",
            Value::Enum("nondepreciable_1231".into()),
        );
        g.set_value(
            "us.f4797.sale.3.gross_sales_price",
            Value::Money(m("70000")),
        );
        g.set_value("us.f4797.sale.3.cost_basis", Value::Money(m("200000")));
    });
    assert_no_blocking_diags(&g_loss);
    assert_money(&g_loss, "us.f4797.l2", "-130000");
    assert_money(&g_loss, "us.f4797.l8", "-15000");
    assert_money(&g_loss, "us.f4797.l9", "0");
    assert_money(&g_loss, "us.f4797.l10", "0");
    assert_money(&g_loss, "us.f4797.l12", "-15000");
    assert_money(&g_loss, "us.f4797.l13", "0");
    assert_money(&g_loss, "us.f4797.l20b", "-500");
    assert_money(&g_loss, "us.sch1.l4", "-500");
    assert_money(&g_loss, "us.schd.l11", "0");
    assert_money(&g_loss, "us.schd.l19", "0");

    // Date-derived holding period & partial MACRS header sub-check
    let (g_dates, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        // Exactly 1 year (2025-04-10 to 2026-04-10) -> short-term -> Part II l11
        g.set_value(
            "us.f4797.sale.0.date_acquired",
            Value::Date(d("2025-04-10")),
        );
        g.set_value("us.f4797.sale.0.date_sold", Value::Date(d("2026-04-10")));
        g.set_value("us.f4797.sale.0.gross_sales_price", Value::Money(m("5000")));
        g.set_value("us.f4797.sale.0.cost_basis", Value::Money(m("3000")));
        // Inherited property -> long-term under § 1223(9) -> Part I l2
        g.set_value(
            "us.f4797.sale.1.date_acquired",
            Value::Text("INHERITED".into()),
        );
        g.set_value("us.f4797.sale.1.date_sold", Value::Date(d("2026-05-01")));
        g.set_value(
            "us.f4797.sale.1.gross_sales_price",
            Value::Money(m("20000")),
        );
        g.set_value("us.f4797.sale.1.cost_basis", Value::Money(m("15000")));
        g.set_value(
            "us.f4797.sale.1.is_partial_macrs_disposition",
            Value::Bool(true),
        );
    });
    assert_no_blocking_diags(&g_dates);
    assert_money(&g_dates, "us.f4797.l11", "2000");
    assert_money(&g_dates, "us.f4797.l2", "5000");
    assert_money(&g_dates, "us.f4797.l1b", "5000");
    assert_money(&g_dates, "us.schd.l11", "5000");
}

#[test]
fn phase5_unsupported_and_error_boundaries() {
    // 1. Form 1116 § 951A statutory blocking Errors (§ 904(c) carryover, § 904(b)(5)(B) interest)
    let (g_err_904c, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.sch1.l8o", Value::Money(m("20000")));
        g.set_value(
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            Value::Money(m("1000")),
        );
        g.set_value("us.f1116.section_951a.l10_input", Value::Money(m("500")));
    });
    assert!(has_diag_containing(
        &g_err_904c,
        Severity::Error,
        "us.f1116.section_951a.l10_input"
    ));
    assert_money(&g_err_904c, "us.f1116.section_951a.l10", "0");

    let (g_err_int, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.sch1.l8o", Value::Money(m("20000")));
        g.set_value("us.f1116.section_951a.l4b_input", Value::Money(m("300")));
    });
    assert!(has_diag_containing(
        &g_err_int,
        Severity::Error,
        "us.f1116.section_951a.l4b_input"
    ));
    assert_money(&g_err_int, "us.f1116.section_951a.l4b", "0");

    // 2. AMT FTC Unsupported gates: QDCG differential, track_unused_amtftc, adjustment2c, other_adjustments
    let (g_amt_qdcg, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.amt.iso_spread", Value::Money(m("150000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l8a.d", Value::Money(m("60000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("20000")));
        g.set_value(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(m("25000")),
        );
        g.set_value(
            "us.f1116.passive.foreign_capital_gain_net",
            Value::Money(m("25000")),
        );
        g.set_value("us.f1116.passive.tax_paid", Value::Money(m("4000")));
    });
    assert!(has_diag_containing(
        &g_amt_qdcg,
        Severity::Unsupported,
        "us.f6251.l8"
    ));

    let (g_amt_track, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.amt.track_unused_amtftc", Value::Bool(true));
    });
    assert!(has_diag_containing(
        &g_amt_track,
        Severity::Unsupported,
        "us.amt.track_unused_amtftc"
    ));

    let (g_amt_other, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.amt.other_adjustments", Value::Money(m("120000")));
        g.set_value(
            "us.f1116.general.gross_foreign_income",
            Value::Money(m("20000")),
        );
        g.set_value("us.f1116.general.tax_paid", Value::Money(m("4000")));
    });
    assert!(has_diag_containing(
        &g_amt_other,
        Severity::Unsupported,
        "us.amt.other_adjustments"
    ));

    // 3. Form 1116 § 962 / § 250 / non-core baskets
    for (key, val) in [
        ("us.f1116.section_951a.elects_sec962", Value::Bool(true)),
        (
            "us.f1116.section_951a.sec250_deduction",
            Value::Money(m("5000")),
        ),
        ("us.f1116.treaty.tax_paid", Value::Money(m("200"))),
        ("us.f1116.lump_sum.tax_paid", Value::Money(m("200"))),
    ] {
        let (g_u, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("100000")));
            g.set_value("us.sch1.l8o", Value::Money(m("10000")));
            g.set_value(key, val);
        });
        assert!(
            g_u.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for {key}"
        );
    }

    // 4. Form 4797 Unsupported & Error boundaries
    type Setup = fn(&mut Graph);
    let f4797_unsupported: Vec<(&str, Setup)> = vec![
        ("§ 1252", |g| {
            g.set_value(
                "us.f4797.sale.0.property_type",
                Value::Enum("sec1252".into()),
            );
            g.set_value(
                "us.f4797.sale.0.gross_sales_price",
                Value::Money(m("10000")),
            );
        }),
        ("§ 1254", |g| {
            g.set_value(
                "us.f4797.sale.0.property_type",
                Value::Enum("sec1254".into()),
            );
            g.set_value(
                "us.f4797.sale.0.gross_sales_price",
                Value::Money(m("10000")),
            );
        }),
        ("§ 1255", |g| {
            g.set_value(
                "us.f4797.sale.0.property_type",
                Value::Enum("sec1255".into()),
            );
            g.set_value(
                "us.f4797.sale.0.gross_sales_price",
                Value::Money(m("10000")),
            );
        }),
        ("QPP Line 27 checkbox", |g| {
            g.set_value("us.f4797.sale.0.is_qpp_change_in_use", Value::Bool(true));
            g.set_value(
                "us.f4797.sale.0.gross_sales_price",
                Value::Money(m("50000")),
            );
        }),
        ("Part IV §§ 179/280F", |g| {
            g.set_value("us.f4797.part4.l35", Value::Money(m("3000")));
        }),
        ("Form 4684 l3", |g| {
            g.set_value("us.f4797.l3_input", Value::Money(m("2000")));
        }),
        ("Form 6252 l4", |g| {
            g.set_value("us.f4797.l4_input", Value::Money(m("2000")));
        }),
        ("Form 8824 l5", |g| {
            g.set_value("us.f4797.l5_input", Value::Money(m("2000")));
        }),
        ("Livestock l7", |g| {
            g.set_value("us.f4797.l7_input", Value::Money(m("2000")));
        }),
        ("Livestock l18", |g| {
            g.set_value("us.f4797.l18_input", Value::Money(m("2000")));
        }),
        ("Form 4684 l20a", |g| {
            g.set_value("us.f4797.l20a_input", Value::Money(m("2000")));
        }),
        ("K-1 § 1231", |g| {
            g.set_value("us.f4797.has_k1_1231_or_179", Value::Bool(true));
        }),
        ("§ 475(f) MTM", |g| {
            g.set_value("us.f4797.has_mtm_475f", Value::Bool(true));
        }),
        ("Home business § 121", |g| {
            g.set_value("us.f4797.sale.0.is_home_business_part", Value::Bool(true));
        }),
        ("Passive disposition loss", |g| {
            g.set_value(
                "us.f4797.sale.0.is_passive_activity_loss",
                Value::Bool(true),
            );
        }),
        ("QOF deferral", |g| {
            g.set_value("us.f4797.sale.0.is_qof_deferred", Value::Bool(true));
        }),
        ("Sch D l11_input", |g| {
            g.set_value("us.schd.l11_input", Value::Money(m("1000")));
        }),
    ];
    for (label, setup) in f4797_unsupported {
        let (g_b, _) = eval_graph(setup);
        assert!(
            g_b.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for Form 4797 boundary {label}"
        );
    }

    let (g_neg_l9, _) = eval_graph(|g| {
        g.set_value(
            "us.f4797.nonrecaptured_1231_prior_5yr",
            Value::Money(m("-100")),
        );
    });
    assert!(has_diag_containing(
        &g_neg_l9,
        Severity::Error,
        "us.f4797.nonrecaptured_1231_prior_5yr"
    ));
}

#[test]
fn phase5_graph_is_acyclic_and_complete() {
    let mut g = Graph::new();
    let mut reg = InterviewRegistry::new();
    g.register_batch(|graph| t4a_fed_2026::register(graph, &mut reg))
        .expect("register 2026 rules");
    g.rebuild_topo_order()
        .expect("full TY2026 graph including Phase 5 must remain a cycle-free DAG");

    // Combined end-to-end smoke check: Form 4797 + Form 1116 multi-basket + AMT FTC
    let (g_all, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-05-01")));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.sch1.l8o", Value::Money(m("25000")));
        g.set_value(
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            Value::Money(m("2000")),
        );
        g.set_value("us.amt.iso_spread", Value::Money(m("100000")));
        g.set_value("us.f4797.sale.0.held_over_1_year", Value::Bool(true));
        g.set_value(
            "us.f4797.sale.0.property_type",
            Value::Enum("sec1245".into()),
        );
        g.set_value(
            "us.f4797.sale.0.gross_sales_price",
            Value::Money(m("20000")),
        );
        g.set_value("us.f4797.sale.0.cost_basis", Value::Money(m("15000")));
        g.set_value(
            "us.f4797.sale.0.depreciation_allowed",
            Value::Money(m("10000")),
        );
    });
    assert_no_blocking_diags(&g_all);
    assert_money(&g_all, "us.sch1.l4", "10000");
    assert_money(&g_all, "us.schd.l11", "5000");
    assert!(g_all.get_value("us.sch3.l1").as_money().unwrap() > Money::ZERO);
    assert!(g_all.get_value("us.f6251.l8").as_money().unwrap() > Money::ZERO);
}
