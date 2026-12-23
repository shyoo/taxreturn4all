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
fn example1_form_8829_regular_salt_part3_carryover_and_simplified() {
    // Example 1 Main Case: Regular Form 8829 (SALT > $10k Line 11 WS + Part III)
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("90000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("30000")));
        g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
        g.set_value("us.scha.salt_state_income_tax", Value::Money(m("8000")));

        g.set_value("us.f8829.0.schc_idx", Value::Integer(0));
        g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
        g.set_value("us.f8829.0.business_sqft", Value::Integer(250));
        g.set_value(
            "us.f8829.0.real_estate_taxes_home_total",
            Value::Money(m("6000")),
        );
        g.set_value(
            "us.f8829.0.mortgage_interest_home_total",
            Value::Money(m("16000")),
        );
        g.set_value("us.f8829.0.repairs_a", Value::Money(m("500")));
        g.set_value("us.f8829.0.utilities_b", Value::Money(m("3200")));
        g.set_value("us.f8829.0.insurance_b", Value::Money(m("1600")));
        g.set_value("us.f8829.0.home_adjusted_basis", Value::Money(m("320000")));
        g.set_value(
            "us.f8829.0.land_value_at_first_use",
            Value::Money(m("80000")),
        );
        g.set_value(
            "us.f8829.0.first_business_use_date",
            Value::Date(d("2022-03-01")),
        );
    });
    assert_no_blocking_diags(&g);
    assert_eq!(
        g.get_value("us.f8829.0.l7").as_rate(),
        Some(Rate::new(1, 8))
    );
    assert_money(&g, "us.f8829.0.ws.l6", "750");
    assert_money(&g, "us.f8829.0.ws.l7a", "13250");
    assert_money(&g, "us.f8829.0.ws.l8", "40400");
    assert_money(&g, "us.f8829.0.ws.l9", "27150");
    assert_money(&g, "us.f8829.0.ws.l10", "750");
    assert_money(&g, "us.f8829.0.l11.a", "750");
    assert_money(&g, "us.f8829.0.l17.a", "0");
    assert_money(&g, "us.f8829.0.l17.b", "0");
    assert_money(&g, "us.scha.l5b", "5250");
    assert_money(&g, "us.f8829.0.l10.b", "16000");
    assert_money(&g, "us.scha.l8a", "14000");
    assert_money(&g, "us.f8829.0.l12.a", "750");
    assert_money(&g, "us.f8829.0.l12.b", "16000");
    assert_money(&g, "us.f8829.0.l13", "2000");
    assert_money(&g, "us.f8829.0.l14", "2750");
    assert_money(&g, "us.f8829.0.l15", "27250");
    assert_money(&g, "us.f8829.0.l23.a", "500");
    assert_money(&g, "us.f8829.0.l23.b", "4800");
    assert_money(&g, "us.f8829.0.l24", "600");
    assert_money(&g, "us.f8829.0.l27", "1100");
    assert_money(&g, "us.f8829.0.l28", "26150");
    assert_money(&g, "us.f8829.0.l39", "240000");
    assert_money(&g, "us.f8829.0.l40", "30000");
    assert_money(&g, "us.f8829.0.l42", "769");
    assert_money(&g, "us.f8829.0.l30", "769");
    assert_money(&g, "us.f8829.0.l33", "769");
    assert_money(&g, "us.f8829.0.l34", "4619");
    assert_money(&g, "us.f8829.0.l36", "4619");
    assert_money(&g, "us.schc.0.l30", "4619");
    assert_money(&g, "us.schc.0.l31", "25381");
    assert_money(&g, "us.f8829.0.l43", "0");
    assert_money(&g, "us.f8829.0.l44", "0");

    // Carryover Sub-Check: l8 = $3,000
    let (g_cf, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("90000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("3000")));
        g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
        g.set_value("us.scha.salt_state_income_tax", Value::Money(m("8000")));

        g.set_value("us.f8829.0.schc_idx", Value::Integer(0));
        g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
        g.set_value("us.f8829.0.business_sqft", Value::Integer(250));
        g.set_value(
            "us.f8829.0.real_estate_taxes_home_total",
            Value::Money(m("6000")),
        );
        g.set_value(
            "us.f8829.0.mortgage_interest_home_total",
            Value::Money(m("16000")),
        );
        g.set_value("us.f8829.0.repairs_a", Value::Money(m("500")));
        g.set_value("us.f8829.0.utilities_b", Value::Money(m("3200")));
        g.set_value("us.f8829.0.insurance_b", Value::Money(m("1600")));
        g.set_value("us.f8829.0.home_adjusted_basis", Value::Money(m("320000")));
        g.set_value(
            "us.f8829.0.land_value_at_first_use",
            Value::Money(m("80000")),
        );
        g.set_value(
            "us.f8829.0.first_business_use_date",
            Value::Date(d("2022-03-01")),
        );
    });
    assert_no_blocking_diags(&g_cf);
    assert_money(&g_cf, "us.f8829.0.l14", "2750");
    assert_money(&g_cf, "us.f8829.0.l15", "250");
    assert_money(&g_cf, "us.f8829.0.l27", "250");
    assert_money(&g_cf, "us.f8829.0.l43", "850");
    assert_money(&g_cf, "us.f8829.0.l28", "0");
    assert_money(&g_cf, "us.f8829.0.l33", "0");
    assert_money(&g_cf, "us.f8829.0.l44", "769");
    assert_money(&g_cf, "us.f8829.0.l36", "3000");
    assert_money(&g_cf, "us.schc.0.l31", "0");

    // Simplified Method Sub-Check (i1040sc Riley pattern, 2026)
    let (g_sm, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("10200")));
        g.set_value("us.schc.0.home.method", Value::Enum("simplified".into()));
        g.set_value("us.schc.0.home.total_sqft", Value::Integer(2000));
        // Apr < 15 days -> 0; May-Jul = 100; Aug-Dec = 350 (capped 300)
        for m_idx in 1..=4 {
            g.set_value(
                format!("us.schc.0.home.monthly_sqft.{m_idx}"),
                Value::Integer(0),
            );
        }
        for m_idx in 5..=7 {
            g.set_value(
                format!("us.schc.0.home.monthly_sqft.{m_idx}"),
                Value::Integer(100),
            );
        }
        for m_idx in 8..=12 {
            g.set_value(
                format!("us.schc.0.home.monthly_sqft.{m_idx}"),
                Value::Integer(350),
            );
        }
        g.set_value(
            "us.schc.0.home.prior_operating_carryover",
            Value::Money(m("400")),
        );
        g.set_value(
            "us.schc.0.home.prior_depreciation_carryover",
            Value::Money(m("600")),
        );
    });
    assert_no_blocking_diags(&g_sm);
    assert_eq!(g_sm.get_value("us.schc.0.l30.a").as_integer(), Some(2000));
    assert_eq!(g_sm.get_value("us.schc.0.l30.b").as_integer(), Some(150));
    assert_money(&g_sm, "us.schc.0.ws.sm.l4", "750");
    assert_money(&g_sm, "us.schc.0.ws.sm.l5", "750");
    assert_money(&g_sm, "us.schc.0.ws.sm.l6a", "400");
    assert_money(&g_sm, "us.schc.0.ws.sm.l6b", "600");
    assert_money(&g_sm, "us.schc.0.l30", "750");
    assert_money(&g_sm, "us.schc.0.l31", "9450");
}

#[test]
fn form_8829_iteration_mip_2026_macrs_and_legacy_home_office() {
    // Line 11 Worksheet Iteration + 2026 placed-in-service 39-yr MACRS + MIP (§ 70108)
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("495000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("40000")));
        g.set_value("us.schc.0.is_qbi_eligible", Value::Bool(false));
        g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
        g.set_value("us.scha.salt_state_income_tax", Value::Money(m("25000")));

        g.set_value("us.f8829.0.schc_idx", Value::Integer(0));
        g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
        g.set_value("us.f8829.0.business_sqft", Value::Integer(500)); // 25%
        g.set_value(
            "us.f8829.0.real_estate_taxes_home_total",
            Value::Money(m("12000")),
        );
        g.set_value("us.f8829.0.mip_home_total", Value::Money(m("2000"))); // Phased out at > $110k -> l10.b = 0, l16.b = 2000
        g.set_value("us.f8829.0.utilities_b", Value::Money(m("4000")));
        g.set_value("us.f8829.0.home_adjusted_basis", Value::Money(m("400000")));
        g.set_value(
            "us.f8829.0.land_value_at_first_use",
            Value::Money(m("100000")),
        );
        g.set_value(
            "us.f8829.0.first_business_use_date",
            Value::Date(d("2026-06-15")),
        ); // June 2026: 1.391%
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f8829.0.l10.b", "0");
    assert_money(&g, "us.f8829.0.l16.b", "2000");
    assert_money(&g, "us.f8829.0.l40", "75000");
    // 75,000 * 0.01391 = 1043.25 -> 1043
    assert_money(&g, "us.f8829.0.l42", "1043");
    assert_money(&g, "us.f8829.0.ws.l6", "3000");
    // SALT MAGI ~ 495k + (40k - l36) - SE ded > $505k -> ws.l8 phased below $40,400, >= $10,000
    let ws_l8 = g.get_value("us.f8829.0.ws.l8").as_money().unwrap();
    assert!(ws_l8 > m("10000") && ws_l8 < m("40400"));

    // Backward compatibility: legacy exp.home_office when home.method is unset
    let (g_leg, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("20000")));
        g.set_value("us.schc.0.exp.home_office", Value::Money(m("1200")));
    });
    assert_no_blocking_diags(&g_leg);
    assert_money(&g_leg, "us.schc.0.l29", "20000");
    assert_money(&g_leg, "us.schc.0.l30", "1200");
    assert_money(&g_leg, "us.schc.0.l31", "18800");
}

#[test]
fn example2_schedule_h_ty2026_and_form2210_household_exception() {
    // Example 2: TX household employer with Nanny ($40k, $500 FIT) + Babysitter ($2,500)
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("120000")));
        g.set_value("us.w2.0.box2", Value::Money(m("20000")));

        g.set_value(
            "us.schh.taxpayer.employees.0.cash_wages",
            Value::Money(m("40000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.0.fit_withheld",
            Value::Money(m("500")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.1.cash_wages",
            Value::Money(m("2500")),
        );
        g.set_value(
            "us.schh.taxpayer.q1_2026_futa_wages",
            Value::Money(m("10000")),
        );
        g.set_value("us.schh.taxpayer.suta_state", Value::Enum("TX".into()));
        g.set_value("us.schh.taxpayer.suta_paid", Value::Money(m("250")));
    });
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("us.schh.taxpayer.line_a").as_bool(), Some(true));
    assert_eq!(g.get_value("us.schh.taxpayer.line_b").as_bool(), Some(true));
    assert_eq!(g.get_value("us.schh.taxpayer.line_c").as_bool(), Some(true));
    assert_money(&g, "us.schh.taxpayer.l1", "40000");
    assert_money(&g, "us.schh.taxpayer.l2", "4960");
    assert_money(&g, "us.schh.taxpayer.l3", "40000");
    assert_money(&g, "us.schh.taxpayer.l4", "1160");
    assert_money(&g, "us.schh.taxpayer.l5", "0");
    assert_money(&g, "us.schh.taxpayer.l6", "0");
    assert_money(&g, "us.schh.taxpayer.l7", "500");
    assert_money(&g, "us.schh.taxpayer.l8", "6620");
    assert_money(&g, "us.schh.taxpayer.l15", "9500");
    assert_money(&g, "us.schh.taxpayer.l16", "57");
    assert_money(&g, "us.schh.taxpayer.l25", "6620");
    assert_money(&g, "us.schh.taxpayer.l26", "6677");
    assert_money(&g, "us.sch2.l17a", "6677");
    // Withholding > 0 -> Schedule H IS included in Form 2210 Line 2
    assert_money(&g, "us.f2210.schh_included", "6677");
    assert_money(&g, "us.f2210.l2", "6677");

    // SS cap ($184,500) + Add'l Medicare (> $200k) + Exemptions + Transit/Parking + Household Exception
    let (g_ex, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        // $0 withholding and income tax < $1,000 -> household exception excludes Sch H from f2210.l2
        g.set_value("us.1099-int.0.box1", Value::Money(m("5000")));

        // Employee 0: $210,000 cash + $400/mo parking for 10 mos -> $600 excess over $340/mo -> $210,600
        g.set_value(
            "us.schh.taxpayer.employees.0.cash_wages",
            Value::Money(m("210000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.0.parking_benefits",
            Value::Money(m("4000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.0.months_worked",
            Value::Integer(10),
        );
        // Employee 1: Spouse ($10,000) -> exempt from SS/Med/FUTA
        g.set_value(
            "us.schh.taxpayer.employees.1.cash_wages",
            Value::Money(m("10000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.1.relationship",
            Value::Enum("spouse".into()),
        );
        // Employee 2: Parent ($5,000) -> exempt from SS/Med/FUTA
        g.set_value(
            "us.schh.taxpayer.employees.2.cash_wages",
            Value::Money(m("5000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.2.relationship",
            Value::Enum("parent".into()),
        );
        // Employee 3: Minor under 18 student ($4,000) -> exempt from SS/Med, subject to FUTA!
        g.set_value(
            "us.schh.taxpayer.employees.3.cash_wages",
            Value::Money(m("4000")),
        );
        g.set_value(
            "us.schh.taxpayer.employees.3.dob",
            Value::Date(d("2010-06-01")),
        );
        g.set_value(
            "us.schh.taxpayer.q1_2026_futa_wages",
            Value::Money(m("50000")),
        );
        g.set_value("us.schh.taxpayer.suta_state", Value::Enum("TX".into()));
    });
    assert_no_blocking_diags(&g_ex);
    assert_money(&g_ex, "us.schh.taxpayer.l1", "184500");
    assert_money(&g_ex, "us.schh.taxpayer.l2", "22878");
    assert_money(&g_ex, "us.schh.taxpayer.l3", "210600");
    assert_money(&g_ex, "us.schh.taxpayer.l4", "6107"); // round(210600 * 0.029) = 6107.40
    assert_money(&g_ex, "us.schh.taxpayer.l5", "10600");
    assert_money(&g_ex, "us.schh.taxpayer.l6", "95"); // round(10600 * 0.009) = 95.40
    assert_money(&g_ex, "us.schh.taxpayer.l15", "11000"); // $7,000 + $4,000 minor student
    assert_money(&g_ex, "us.schh.taxpayer.l16", "66");
    assert_money(&g_ex, "us.f2210.schh_included", "0");
    assert_money(&g_ex, "us.f2210.l2", "0");
}

#[test]
fn example3_form_5695_carryforward_only_and_noncycle_sch8812() {
    // Example 3: 2025 carryforward = $4,500; l18 = $6,000; sch3.l1 = $400; sch3.l3 = $2,000;
    // f1040.l19 = $1,500 (3 ODCs, ctc_count = 0)
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-10")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));

        // 3 ODC dependents (age 20 non-students) => $1,500 ODC, ctc_count = 0
        for i in 0..3 {
            g.set_value(
                format!("us.person.{i}.relationship"),
                Value::Text("child".into()),
            );
            g.set_value(format!("us.person.{i}.dob"), Value::Date(d("2005-01-15")));
            g.set_value(format!("us.person.{i}.has_valid_tin"), Value::Bool(true));
            g.set_value(format!("us.person.{i}.gross_income"), Value::Money(m("0")));
            g.set_value(
                format!("us.person.{i}.taxpayer_provided_over_half_support"),
                Value::Bool(true),
            );
        }
        // Single taxable income $50,818 -> regular tax = $6,000 (std ded $16,100 => W-2 $66,918)
        // Tax($50,818) = $1,240 + 0.12*(38,000) + 0.22*(418) = $1,240 + $4,560 + $91.96 -> let's use $68,409 => TI=$52,309 -> $1,240+$4,560+0.22*1909=$6,220, or exact:
        // $1,240 + $4,560 = $5,800; need $200 / 0.22 = $909.09 -> TI = $50,400 + $909 = $51,309 => tax = $5,800 + $199.98 = $6,000!
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("67409")));
        // Direct FTC $400? Direct § 904(j) cap is $300 Single, so use MFJ/Form 1116 or $300 + Sch 3 l3 $2,100? Wait: let's set passive f1116 or use MFJ?
        // In Single, Form 1116 passive foreign income = $10,000, foreign tax paid = $400 (not eligible for direct, uses Form 1116)!
        // Let's check: $67,409 W-2 + $10,000 foreign int -> instead keep $67,409 total income with $57,409 W-2 + $10,000 foreign int!
        g.set_value("us.w2.0.box1", Value::Money(m("57409")));
        g.set_value("us.1099-int.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("400")));
        g.set_value(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(m("10000")),
        );
        g.set_value("us.f1116.passive.tax_paid", Value::Money(m("400")));

        // Form 8863 LLC $10,000 QEE => $2,000 on us.sch3.l3
        g.set_value("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_value("us.edu.residency_confirmed", Value::Bool(true));
        g.set_value("us.edu.filer_tin_confirmed", Value::Bool(true));
        g.set_value("us.edu.student.0.qee_paid_2026", Value::Money(m("10000")));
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

        g.set_value("us.f5695.carryforward_2025", Value::Money(m("4500")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l18", "6000");
    assert_money(&g, "us.sch3.l1", "400");
    assert_money(&g, "us.sch3.l3", "2000");
    assert_money(&g, "us.f1040.l19", "1500");
    assert_money(&g, "us.f5695.l1", "4500");
    assert_money(&g, "us.f5695.ws.limit.l2", "3900");
    assert_money(&g, "us.f5695.ws.limit.l3", "2100");
    assert_money(&g, "us.f5695.l2", "2100");
    assert_money(&g, "us.f5695.l3", "2100");
    assert_money(&g, "us.sch3.l5a", "2100");
    assert_money(&g, "us.f5695.l4", "2400");
    assert_money(&g, "us.sch3.l8", "4500");
    assert_money(&g, "us.f1040.l22", "0");
}

#[test]
fn example4_form_2210_schedule_ai_and_subchecks() {
    // Example 4 Main Case: Seasonal SE, Single, under 65, $0 W-2
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("100000")));
        g.set_value("us.f2210.boxC", Value::Bool(true));
        g.set_value(
            "us.f2210.sch_ai.period.a.se_net_profit",
            Value::Money(m("10000")),
        );
        g.set_value(
            "us.f2210.sch_ai.period.b.se_net_profit",
            Value::Money(m("15000")),
        );
        g.set_value(
            "us.f2210.sch_ai.period.c.se_net_profit",
            Value::Money(m("24000")),
        );
        g.set_value(
            "us.f2210.sch_ai.period.d.se_net_profit",
            Value::Money(m("100000")),
        );
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f2210.l9", "20128");

    // Period (a)
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l28.a", "9235");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l33.a", "4581");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l35.a", "1071");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l36.a", "5652");
    assert_money(&g, "us.f2210.sch_ai.l1.a", "9293");
    assert_money(&g, "us.f2210.sch_ai.l3.a", "37172");
    assert_money(&g, "us.f2210.sch_ai.l8.a", "16100");
    assert_money(&g, "us.f2210.sch_ai.l9a.a", "4214");
    assert_money(&g, "us.f2210.sch_ai.l13.a", "16858");
    assert_money(&g, "us.f2210.sch_ai.l14.a", "1775");
    assert_money(&g, "us.f2210.sch_ai.l15.a", "5652");
    assert_money(&g, "us.f2210.sch_ai.l17.a", "7427");
    assert_money(&g, "us.f2210.sch_ai.l21.a", "1671");

    // Period (b)
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l28.b", "13853");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l33.b", "4123");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l35.b", "964");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l36.b", "5087");
    assert_money(&g, "us.f2210.sch_ai.l1.b", "13940");
    assert_money(&g, "us.f2210.sch_ai.l3.b", "33456");
    assert_money(&g, "us.f2210.sch_ai.l9a.b", "3471");
    assert_money(&g, "us.f2210.sch_ai.l13.b", "13885");
    assert_money(&g, "us.f2210.sch_ai.l14.b", "1418");
    assert_money(&g, "us.f2210.sch_ai.l15.b", "5087");
    assert_money(&g, "us.f2210.sch_ai.l17.b", "6505");
    assert_money(&g, "us.f2210.sch_ai.l21.b", "2927");

    // Period (c)
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l28.c", "22164");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l33.c", "4123");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l35.c", "964");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l36.c", "5087");
    assert_money(&g, "us.f2210.sch_ai.l1.c", "22304");
    assert_money(&g, "us.f2210.sch_ai.l3.c", "33456");
    assert_money(&g, "us.f2210.sch_ai.l9a.c", "3471");
    assert_money(&g, "us.f2210.sch_ai.l13.c", "13885");
    assert_money(&g, "us.f2210.sch_ai.l14.c", "1418");
    assert_money(&g, "us.f2210.sch_ai.l15.c", "5087");
    assert_money(&g, "us.f2210.sch_ai.l17.c", "6505");
    assert_money(&g, "us.f2210.sch_ai.l21.c", "4391");

    // Period (d)
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l28.d", "92350");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l33.d", "11451");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l35.d", "2678");
    assert_money(&g, "us.f2210.sch_ai.taxpayer.l36.d", "14129");
    assert_money(&g, "us.f2210.sch_ai.l1.d", "92935");
    assert_money(&g, "us.f2210.sch_ai.l3.d", "92935");
    assert_money(&g, "us.f2210.sch_ai.l9a.d", "15367");
    assert_money(&g, "us.f2210.sch_ai.l13.d", "61468");
    assert_money(&g, "us.f2210.sch_ai.l14.d", "8235");
    assert_money(&g, "us.f2210.sch_ai.l15.d", "14129");
    assert_money(&g, "us.f2210.sch_ai.l17.d", "22364");
    assert_money(&g, "us.f2210.sch_ai.l21.d", "20128");

    // Required installments (l27 -> us.f2210.l10)
    assert_money(&g, "us.f2210.sch_ai.l27.a", "1671");
    assert_money(&g, "us.f2210.sch_ai.l27.b", "1256");
    assert_money(&g, "us.f2210.sch_ai.l27.c", "1464");
    assert_money(&g, "us.f2210.sch_ai.l27.d", "15737");
    assert_money(&g, "us.f2210.l10.a", "1671");
    assert_money(&g, "us.f2210.l10.b", "1256");
    assert_money(&g, "us.f2210.l10.c", "1464");
    assert_money(&g, "us.f2210.l10.d", "15737");

    // Sub-Check 1: SS Cap ($46,125) on Period (a)
    let (g_ss, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("30000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("30000")));
        g.set_value("us.schc.0.is_qbi_eligible", Value::Bool(false));
        g.set_value("us.f2210.boxC", Value::Bool(true));
        g.set_value("us.f2210.sch_ai.period.a.wages", Value::Money(m("30000")));
        g.set_value(
            "us.f2210.sch_ai.period.a.ss_wages",
            Value::Money(m("30000")),
        );
        g.set_value(
            "us.f2210.sch_ai.period.a.se_net_profit",
            Value::Money(m("30000")),
        );
        g.set_value("us.f2210.sch_ai.period.b.wages", Value::Money(m("30000")));
        g.set_value("us.f2210.sch_ai.period.c.wages", Value::Money(m("30000")));
        g.set_value("us.f2210.sch_ai.period.d.wages", Value::Money(m("30000")));
    });
    assert_no_blocking_diags(&g_ss);
    assert_money(&g_ss, "us.f2210.sch_ai.taxpayer.l28.a", "27705");
    assert_money(&g_ss, "us.f2210.sch_ai.taxpayer.l31.a", "16125");
    assert_money(&g_ss, "us.f2210.sch_ai.taxpayer.l33.a", "7998");
    assert_money(&g_ss, "us.f2210.sch_ai.taxpayer.l35.a", "3214");
    assert_money(&g_ss, "us.f2210.sch_ai.taxpayer.l36.a", "11212");

    // Sub-Check 2: Schedule 1-A Senior (l9b)
    let (g_sr, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1960-05-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("10000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("15000")));
        g.set_value("us.f2210.boxC", Value::Bool(true));
        g.set_value("us.f2210.sch_ai.period.a.wages", Value::Money(m("10000")));
        g.set_value(
            "us.f2210.sch_ai.period.a.se_net_profit",
            Value::Money(m("15000")),
        );
        g.set_value("us.f2210.sch_ai.period.b.wages", Value::Money(m("10000")));
        g.set_value("us.f2210.sch_ai.period.c.wages", Value::Money(m("10000")));
        g.set_value("us.f2210.sch_ai.period.d.wages", Value::Money(m("10000")));
    });
    assert_no_blocking_diags(&g_sr);
    assert_money(&g_sr, "us.f2210.sch_ai.taxpayer.l36.a", "8478");
    assert_money(&g_sr, "us.f2210.sch_ai.l1.a", "23940");
    assert_money(&g_sr, "us.f2210.sch_ai.l3.a", "95760");
    assert_money(&g_sr, "us.f2210.sch_ai.l9b.a", "4754");
}

#[test]
fn phase4_unsupported_and_error_boundaries() {
    type CaseSetup = fn(&mut Graph);
    let unsupported_cases: Vec<(&str, CaseSetup)> = vec![
        ("Form 8829 casualty loss", |g| {
            g.set_value("us.schc.0.gross_receipts", Value::Money(m("20000")));
            g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
            g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
            g.set_value("us.f8829.0.business_sqft", Value::Integer(200));
            g.set_value("us.f8829.0.casualty_loss_a", Value::Money(m("1000")));
        }),
        ("Form 8829 § 168(n) QPP", |g| {
            g.set_value("us.schc.0.gross_receipts", Value::Money(m("20000")));
            g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
            g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
            g.set_value("us.f8829.0.business_sqft", Value::Integer(200));
            g.set_value("us.f8829.0.home_adjusted_basis", Value::Money(m("200000")));
            g.set_value("us.f8829.0.is_qpp_sec168n", Value::Bool(true));
        }),
        ("Form 8829 mixed daycare", |g| {
            g.set_value("us.schc.0.gross_receipts", Value::Money(m("20000")));
            g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
            g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
            g.set_value("us.f8829.0.business_sqft", Value::Integer(200));
            g.set_value("us.f8829.0.has_mixed_daycare", Value::Bool(true));
        }),
        ("Simplified multi-home", |g| {
            g.set_value("us.schc.0.gross_receipts", Value::Money(m("10000")));
            g.set_value("us.schc.0.home.method", Value::Enum("simplified".into()));
            g.set_value("us.schc.0.home.home_id", Value::Text("homeA".into()));
            g.set_value("us.schc.0.home.area_sqft", Value::Integer(150));
            g.set_value("us.schc.1.gross_receipts", Value::Money(m("10000")));
            g.set_value("us.schc.1.home.method", Value::Enum("simplified".into()));
            g.set_value("us.schc.1.home.home_id", Value::Text("homeB".into()));
            g.set_value("us.schc.1.home.area_sqft", Value::Integer(150));
        }),
        ("Schedule H CA credit-reduction state", |g| {
            g.set_value(
                "us.schh.taxpayer.employees.0.cash_wages",
                Value::Money(m("10000")),
            );
            g.set_value(
                "us.schh.taxpayer.q1_2026_futa_wages",
                Value::Money(m("2500")),
            );
            g.set_value("us.schh.taxpayer.suta_state", Value::Enum("CA".into()));
        }),
        ("Schedule H late SUTA", |g| {
            g.set_value(
                "us.schh.taxpayer.employees.0.cash_wages",
                Value::Money(m("10000")),
            );
            g.set_value(
                "us.schh.taxpayer.q1_2026_futa_wages",
                Value::Money(m("2500")),
            );
            g.set_value("us.schh.taxpayer.suta_state", Value::Enum("TX".into()));
            g.set_value(
                "us.schh.taxpayer.suta_paid_date",
                Value::Date(d("2027-05-01")),
            );
        }),
        ("Form 5695 Worksheet B with CTC", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
            g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
            g.set_value("us.w2.0.box1", Value::Money(m("80000")));
            g.set_value("us.person.0.relationship", Value::Text("son".into()));
            g.set_value("us.person.0.dob", Value::Date(d("2015-05-01")));
            g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
            g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
            g.set_value("us.f5695.carryforward_2025", Value::Money(m("3000")));
        }),
        ("Form 5695 terminated 2026 § 25D", |g| {
            g.set_value("us.f5695.sec25d_expenditures_2026", Value::Money(m("5000")));
        }),
        ("Schedule AI § 170(p) non-itemizer charity", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("60000")));
            g.set_value("us.charity.non_itemizer_cash", Value::Money(m("500")));
            g.set_value("us.f2210.annualized_income", Value::Bool(true));
            g.set_value("us.f2210.sch_ai.period.a.wages", Value::Money(m("10000")));
        }),
        ("Schedule AI § 68 itemized threshold", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.itemizes_deductions", Value::Bool(true));
            g.set_value("us.scha.charity_cash", Value::Money(m("50000")));
            g.set_value("us.w2.0.box1", Value::Money(m("800000")));
            g.set_value("us.f2210.boxC", Value::Bool(true));
            g.set_value("us.f2210.sch_ai.period.a.wages", Value::Money(m("200000")));
            g.set_value(
                "us.f2210.sch_ai.period.a.itemized_deductions",
                Value::Money(m("10000")),
            );
        }),
        ("Schedule AI Form 4137 / 8919", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.f2210.boxC", Value::Bool(true));
            g.set_value(
                "us.f2210.sch_ai.taxpayer.period.a.f4137_8919_wages",
                Value::Money(m("1000")),
            );
        }),
    ];

    for (name, setup) in unsupported_cases {
        let (g, _) = eval_graph(setup);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported diagnostic for {name}, got {:?}",
            g.get_diagnostics()
        );
    }

    // Error boundaries: Form 8829 l2 <= 0 & negative Form 5695 carryforward
    let (g_err1, _) = eval_graph(|g| {
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("10000")));
        g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));
        g.set_value("us.f8829.0.business_sqft", Value::Integer(200));
        g.set_value("us.f8829.0.total_sqft", Value::Integer(0));
    });
    assert!(
        g_err1
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "expected Error for Form 8829 total_sqft <= 0"
    );

    let (g_err2, _) = eval_graph(|g| {
        g.set_value("us.f5695.carryforward_2025", Value::Money(m("-100")));
    });
    assert!(
        g_err2
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "expected Error for negative Form 5695 carryforward_2025"
    );
}
