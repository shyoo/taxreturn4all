//! TY2025 Category B Batch 4 integration tests:
//! Form 5695 (§§ 25C/25D), Form 8839 (§§ 23/137), Form 8814 (§ 1(g)(7)),
//! Form 8615 (§ 1(g)), and Form 2555 (§ 911).

use t4a_fed_2025::register;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn graph() -> Graph {
    let mut g = Graph::new();
    let mut r = InterviewRegistry::new();
    register(&mut g, &mut r).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.recompute_all();
    g
}

fn d(dollars: i64) -> Money {
    Money::from_cents(dollars * 100)
}

fn money_val(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn has_severity(g: &Graph, sev: Severity, needle: &str) -> bool {
    g.get_diagnostics().iter().any(|diag| {
        diag.severity == sev
            && (diag.message.contains(needle) || diag.ids.iter().any(|n| n.contains(needle)))
    })
}

// ---------------------------------------------------------------------------
// Form 5695 — Residential Energy Credits (§ 25D Part I + § 25C Part II)
// ---------------------------------------------------------------------------

#[test]
fn f5695_part1_solar_fuel_cell_and_carryforward() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(30_000)));
    g.set_value("us.f5695.solar_electric", Value::Money(d(20_000)));
    g.set_value("us.f5695.fuel_cell", Value::Money(d(5_000)));
    g.set_value("us.f5695.fuel_cell_half_kw", Value::Integer(2)); // 2 * $500 = $1,000 cap
    g.recompute_all();

    // Solar 30% = $6,000; fuel cell min(30% of $5,000 = $1,500, $1,000) = $1,000 -> total $7,000.
    assert_eq!(money_val(&g, "us.f5695.l13"), d(7_000));
    let tax = money_val(&g, "us.f1040.l18");
    assert!(tax > Money::ZERO && tax < d(7_000));
    assert_eq!(money_val(&g, "us.f5695.l15"), tax);
    assert_eq!(money_val(&g, "us.sch3.l5a"), tax);
    assert_eq!(money_val(&g, "us.f5695.l16"), d(7_000) - tax);
}

#[test]
fn f5695_part2_sec25c_caps_and_no_carryforward() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(20_000)));
    // Section A: insulation 30% of $3,000 = $900; doors 2 * $250 = $500;
    // windows min(30% of $3,000, $600) = $600; audit min(30% of $1,000, $150) = $150.
    // Section A sum = $2,150 -> capped at $1,200.
    g.set_value("us.f5695.insulation", Value::Money(d(3_000)));
    g.set_value("us.f5695.doors.0.cost", Value::Money(d(1_500)));
    g.set_value("us.f5695.doors.1.cost", Value::Money(d(1_500)));
    g.set_value("us.f5695.windows", Value::Money(d(3_000)));
    g.set_value("us.f5695.home_energy_audit", Value::Money(d(1_000)));
    // Section B: heat pump 30% of $10,000 = $3,000 -> capped at $2,000.
    g.set_value("us.f5695.heat_pump", Value::Money(d(10_000)));
    g.recompute_all();

    assert_eq!(money_val(&g, "us.f5695.l19c"), d(500));
    assert_eq!(money_val(&g, "us.f5695.l20b"), d(600));
    assert_eq!(money_val(&g, "us.f5695.l26b"), d(150));
    assert_eq!(money_val(&g, "us.f5695.l28"), d(1_200));
    assert_eq!(money_val(&g, "us.f5695.l29e"), d(2_000));
    assert_eq!(money_val(&g, "us.f5695.l30"), d(3_200));
    let tax = money_val(&g, "us.f1040.l18");
    assert_eq!(money_val(&g, "us.f5695.l32"), d(3_200).min(tax));
    assert_eq!(money_val(&g, "us.sch3.l5b"), money_val(&g, "us.f5695.l32"));
}

#[test]
fn f5695_legacy_input_guard_emits_unsupported() {
    let mut g = graph();
    g.set_value("us.f5695.input.solar", Value::Money(d(5_000)));
    g.recompute_all();
    assert!(has_severity(&g, Severity::Unsupported, "us.f5695"));
}

// ---------------------------------------------------------------------------
// Form 8839 — Adoption Credit & Exclusion (§§ 23 / 137)
// ---------------------------------------------------------------------------

#[test]
fn f8839_refundable_nonrefundable_and_credit_ordering_with_f5695() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
    // Adoption expenses above $17,280 max -> capped at $17,280; $5,000 refundable, $12,280 nonrefundable.
    g.set_value(
        "us.f8839.child.0.qualified_expenses",
        Value::Money(d(20_000)),
    );
    g.set_value("us.f8839.child.0.final_in_2025", Value::Bool(true));
    // Form 5695 Part II ($1,200) runs BEFORE Form 8839 Part II, which runs BEFORE Form 5695 Part I.
    g.set_value("us.f5695.insulation", Value::Money(d(4_000)));
    g.set_value("us.f5695.solar_electric", Value::Money(d(10_000))); // $3,000
    g.recompute_all();

    assert_eq!(money_val(&g, "us.f8839.l13"), d(5_000));
    assert_eq!(money_val(&g, "us.f1040.l30"), d(5_000));
    assert_eq!(money_val(&g, "us.f8839.l14"), d(12_280));
    assert_eq!(money_val(&g, "us.f5695.l32"), d(1_200));
    let tax = money_val(&g, "us.f1040.l18");
    let expected_8839_l18a = d(12_280).min(tax - d(1_200));
    assert_eq!(money_val(&g, "us.f8839.l18a"), expected_8839_l18a);
    assert_eq!(money_val(&g, "us.sch3.l6c"), expected_8839_l18a);
    let expected_5695_l15 = d(3_000).min(tax - d(1_200) - expected_8839_l18a);
    assert_eq!(money_val(&g, "us.f5695.l15"), expected_5695_l15);
    assert_eq!(money_val(&g, "us.f5695.l16"), d(3_000) - expected_5695_l15);
}

#[test]
fn f8839_fifo_carryforward_expires_2020_bucket_and_magi_phaseout() {
    let mut g = graph();
    // Keep tax small so only $1,000 of cf_2020 ($1,500) is consumed; $500 of cf_2020 expires.
    g.set_value("us.w2.0.box1", Value::Money(d(25_750)));
    g.set_value("us.f8839.cf_2020", Value::Money(d(1_500)));
    g.set_value("us.f8839.cf_2024", Value::Money(d(2_000)));
    g.recompute_all();

    let l15 = money_val(&g, "us.f8839.l15");
    assert_eq!(l15, d(3_500));
    let used = money_val(&g, "us.f8839.l18a");
    assert!(used > Money::ZERO && used < d(1_500));
    // Unused portion of 2020 bucket expires, leaving only 2024 carryforward ($2,000).
    assert_eq!(money_val(&g, "us.f8839.l18b"), d(2_000));

    // MAGI phaseout midpoint: $259,190 + $20,000 = $279,190 -> 50% reduction.
    let mut g2 = graph();
    g2.set_value("us.w2.0.box1", Value::Money(d(279_190)));
    g2.set_value(
        "us.f8839.child.0.qualified_expenses",
        Value::Money(d(10_000)),
    );
    g2.set_value("us.f8839.child.0.final_in_2025", Value::Bool(true));
    g2.recompute_all();
    assert_eq!(money_val(&g2, "us.f8839.l12"), d(5_000));
    assert_eq!(money_val(&g2, "us.f8839.l13"), d(5_000));
}

#[test]
fn f8839_part3_box12_code_t_exclusion_and_tribal_special_needs() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(80_000)));
    g.set_value("us.w2.0.box12a.code", Value::Enum("T".into()));
    g.set_value("us.w2.0.box12a.amount", Value::Money(d(10_000)));
    g.set_value("us.f8839.employer_has_qualified_plan", Value::Bool(true));
    g.set_value("us.f8839.child.0.l22", Value::Money(d(10_000)));
    g.set_value("us.f8839.child.0.special_needs", Value::Bool(true));
    g.set_value("us.f8839.child.0.final_in_2025", Value::Bool(true));
    g.recompute_all();

    assert_eq!(money_val(&g, "us.documents.adoption_benefits"), d(10_000));
    // Special-needs final adoption under a qualified § 137 plan excludes the full $17,280.
    assert_eq!(money_val(&g, "us.f8839.l30"), d(17_280));
    assert_eq!(money_val(&g, "us.f8839.l31"), d(-7_280));
    assert_eq!(money_val(&g, "us.f1040.l1f"), d(-7_280));
    // Special needs child with final adoption gets full $17,280 credit capacity.
    assert_eq!(money_val(&g, "us.f8839.child.0.l6"), d(17_280));
}

// ---------------------------------------------------------------------------
// Form 8814 — Child's Interest and Dividends (§ 1(g)(7))
// ---------------------------------------------------------------------------

#[test]
fn f8814_apportionment_tax_and_ceiling() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
    g.set_value("us.f8814.parent_qualifies", Value::Bool(true));
    g.set_value("us.f8814.child.0.elected", Value::Bool(true));
    g.set_value("us.f8814.child.0.age_eligible", Value::Bool(true));
    g.set_value("us.f8814.child.0.not_joint_return", Value::Bool(true));
    g.set_value(
        "us.f8814.child.0.no_withholding_or_est_tax",
        Value::Bool(true),
    );
    // Gross = $2,000 (l1a) + $4,000 (l2a, $2,000 qual) + $4,000 (l3) = $10,000.
    // Excess over $2,700 base = $7,300. Ratios: 0.2000 qual div, 0.4000 cap gain.
    g.set_value("us.f8814.child.0.l1a", Value::Money(d(2_000)));
    g.set_value("us.f8814.child.0.l2a", Value::Money(d(4_000)));
    g.set_value("us.f8814.child.0.l2b", Value::Money(d(2_000)));
    g.set_value("us.f8814.child.0.l3", Value::Money(d(4_000)));
    g.recompute_all();

    assert_eq!(money_val(&g, "us.f8814.child.0.l4"), d(10_000));
    assert_eq!(money_val(&g, "us.f8814.child.0.l6"), d(7_300));
    assert_eq!(money_val(&g, "us.f8814.total_l9"), d(1_460));
    assert_eq!(money_val(&g, "us.f8814.total_l10"), d(2_920));
    assert_eq!(money_val(&g, "us.f8814.total_l12"), d(2_920));
    assert_eq!(money_val(&g, "us.f8814.total_l15"), d(135));
    assert_eq!(money_val(&g, "us.f1040.l3a"), d(1_460));
    assert_eq!(money_val(&g, "us.schb.l6"), d(1_460));
    assert_eq!(money_val(&g, "us.schd.l13"), d(2_920));
    assert_eq!(money_val(&g, "us.sch1.l8z"), d(2_920));

    // At $13,500 ceiling, Form 8814 must emit an Error and zero transfers.
    g.set_value("us.f8814.child.0.l1a", Value::Money(d(5_500)));
    g.recompute_all();
    assert!(has_severity(&g, Severity::Error, "$13,500"));
    assert_eq!(money_val(&g, "us.f8814.total_l15"), Money::ZERO);
}

// ---------------------------------------------------------------------------
// Form 8615 — Kiddie Tax (§ 1(g))
// ---------------------------------------------------------------------------

#[test]
fn f8615_stacking_sibling_proration_and_missing_parent_guard() {
    let mut g = graph();
    g.set_value("us.taxpayer.dob", Value::Date(Date::new(2012, 6, 15)));
    g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
    g.set_value("us.1099-int.0.box1", Value::Money(d(10_000)));
    g.set_value("us.f8615.parent_taxable_income", Value::Money(d(150_000)));
    g.set_value("us.f8615.parent_filing_status", Value::Enum("mfj".into()));
    g.set_value("us.f8615.sibling_line5_total", Value::Money(d(7_300)));
    g.recompute_all();

    assert_eq!(g.get_value("us.f8615.required"), &Value::Bool(true));
    assert_eq!(money_val(&g, "us.f8615.l1"), d(10_000));
    assert_eq!(money_val(&g, "us.f8615.l2"), d(2_700));
    assert_eq!(money_val(&g, "us.f8615.l3"), d(7_300));
    // Dependent std deduction = $1,350 -> l4 = $8,650 -> l5 = min($7,300, $8,650) = $7,300.
    // Equal sibling line 5 ($7,300 vs $7,300) -> 0.5000 allocation ratio.
    assert_eq!(money_val(&g, "us.f8615.l5"), d(7_300));
    assert_eq!(money_val(&g, "us.f8615.l12a"), d(14_600));
    let l11 = money_val(&g, "us.f8615.l11");
    let l13 = money_val(&g, "us.f8615.l13");
    assert_eq!(l13, l11.mul_rate_dollars(t4a_money::Rate::new(1, 2)));
    assert_eq!(money_val(&g, "us.f1040.l16"), money_val(&g, "us.f8615.l18"));

    // Missing parent info emits Unsupported.
    g.set_value("us.f8615.parent_taxable_income", Value::Absent);
    g.recompute_all();
    assert!(has_severity(
        &g,
        Severity::Unsupported,
        "parent_taxable_income"
    ));
}

// ---------------------------------------------------------------------------
// Form 2555 — Foreign Earned Income Exclusion & Housing (§ 911)
// ---------------------------------------------------------------------------

#[test]
fn f2555_full_year_housing_proration_and_feitw() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(180_000)));
    g.set_value("us.f2555.elected", Value::Bool(true));
    g.set_value("us.f2555.qualifies_test", Value::Bool(true));
    g.set_value("us.f2555.qualifying_days", Value::Integer(365));
    g.set_value("us.f2555.l19", Value::Money(d(180_000)));
    g.set_value("us.f2555.l28", Value::Money(d(45_000))); // capped at $39,000 limit
    g.recompute_all();

    assert_eq!(money_val(&g, "us.f2555.l29b"), d(39_000));
    assert_eq!(money_val(&g, "us.f2555.l32"), d(20_800));
    assert_eq!(money_val(&g, "us.f2555.l33"), d(18_200));
    assert_eq!(money_val(&g, "us.f2555.l36"), d(18_200));
    assert_eq!(money_val(&g, "us.f2555.l42"), d(130_000));
    assert_eq!(money_val(&g, "us.f2555.l45"), d(148_200));
    assert_eq!(money_val(&g, "us.sch1.l8d"), d(-148_200));
    // FEITW stacks remaining taxable income on top of excluded income.
    let l15 = money_val(&g, "us.f1040.l15");
    let feiw = money_val(&g, "us.f2555.feiw_tax");
    assert_eq!(money_val(&g, "us.f1040.l16"), feiw);
    assert!(
        feiw > t4a_fed_2025::tax_computation::regular_tax(t4a_fed_2025::FilingStatus::Single, l15)
    );

    // Self-employed housing deduction (l50 -> Schedule 1 line 24j).
    let mut g2 = graph();
    g2.set_value("us.f2555.elected", Value::Bool(true));
    g2.set_value("us.f2555.qualifies_test", Value::Bool(true));
    g2.set_value("us.f2555.qualifying_days", Value::Integer(183));
    g2.set_value("us.f2555.l20a", Value::Money(d(160_000)));
    g2.set_value("us.f2555.l28", Value::Money(d(25_000)));
    g2.recompute_all();
    assert!(money_val(&g2, "us.f2555.l40") < d(130_000));
    assert!(money_val(&g2, "us.f2555.l50") > Money::ZERO);
    assert_eq!(
        money_val(&g2, "us.sch1.l24j"),
        money_val(&g2, "us.f2555.l50")
    );
}
