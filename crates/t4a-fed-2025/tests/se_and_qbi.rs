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

#[test]
fn test_schedule_c_line_items_mileage_and_simplified_home_office() {
    let mut g = graph();
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    g.set_value("us.schc.0.returns_and_allowances", Value::Money(d(1_000)));
    g.set_value("us.schc.0.cost_of_goods_sold", Value::Money(d(5_000)));
    g.set_value("us.schc.0.other_income", Value::Money(d(2_000)));

    // Line 1: 50,000; Line 2: 1,000; Line 3: 49,000; Line 4: 5,000; Line 5: 44,000; Line 7: 46,000
    assert_eq!(g.get_value("us.schc.0.l3"), &Value::Money(d(49_000)));
    assert_eq!(g.get_value("us.schc.0.l5"), &Value::Money(d(44_000)));
    assert_eq!(g.get_value("us.schc.0.l7"), &Value::Money(d(46_000)));

    // Expenses:
    // Car & truck standard mileage: 1,250 miles * $0.70 = $875
    g.set_value(
        "us.schc.0.car_and_truck_standard_miles",
        Value::Integer(1250),
    );
    assert_eq!(g.get_value("us.schc.0.l9"), &Value::Money(d(875)));

    // Depreciation without 4562
    g.set_value(
        "us.schc.0.depreciation_without_4562",
        Value::Money(d(1_200)),
    );
    assert_eq!(g.get_value("us.schc.0.l13"), &Value::Money(d(1_200)));

    // Meals: $400 * 50% = $200
    g.set_value("us.schc.0.meals_total", Value::Money(d(400)));
    assert_eq!(g.get_value("us.schc.0.l24b"), &Value::Money(d(200)));

    // Other expenses: $2,000
    g.set_value("us.schc.0.other_expenses", Value::Money(d(2_000)));
    assert_eq!(g.get_value("us.schc.0.l27b"), &Value::Money(d(2_000)));

    // Total expenses line 28 = 875 + 1200 + 200 + 2000 = 4,275
    assert_eq!(g.get_value("us.schc.0.l28"), &Value::Money(d(4_275)));
    // Line 29 = 46,000 - 4,275 = 41,725
    assert_eq!(g.get_value("us.schc.0.l29"), &Value::Money(d(41_725)));

    // Simplified home office:
    // Finley example: 125 sqft * $5 = $625
    g.set_value("us.schc.0.home_office_use_simplified", Value::Bool(true));
    g.set_value("us.schc.0.home_office_sqft", Value::Integer(125));
    assert_eq!(g.get_value("us.schc.0.ws.sm.l3"), &Value::Money(d(625)));
    assert_eq!(g.get_value("us.schc.0.l30"), &Value::Money(d(625)));
    // Line 31 net profit = 41,725 - 625 = 41,100
    assert_eq!(g.get_value("us.schc.0.l31"), &Value::Money(d(41_100)));

    // Riley example: 150 sqft * $5 = $750
    g.set_value("us.schc.0.home_office_sqft", Value::Integer(150));
    assert_eq!(g.get_value("us.schc.0.l30"), &Value::Money(d(750)));

    // Carter example: 175 sqft * $5 = $875
    g.set_value("us.schc.0.home_office_sqft", Value::Integer(175));
    assert_eq!(g.get_value("us.schc.0.l30"), &Value::Money(d(875)));

    // Capped at 300 sqft: 400 sqft -> capped to 300 * $5 = $1,500
    g.set_value("us.schc.0.home_office_sqft", Value::Integer(400));
    assert_eq!(g.get_value("us.schc.0.ws.sm.l2"), &Value::Integer(300));
    assert_eq!(g.get_value("us.schc.0.l30"), &Value::Money(d(1_500)));

    // Home office cannot create or increase a loss (limited by line 29)
    g.set_value("us.schc.0.other_expenses", Value::Money(d(45_500)));
    // l28 = 875 + 1200 + 200 + 45500 = 47,775
    // l29 = 46,000 - 47,775 = -1,775 <= 0 -> l30 = 0
    assert_eq!(g.get_value("us.schc.0.l30"), &Value::Money(Money::ZERO));
}

#[test]
fn test_schedule_se_multiple_businesses_pub334_and_wage_base() {
    let mut g = graph();
    // Pub 334 multiple businesses:
    // Business 0: $25,000 profit
    // Business 1: -$500 loss
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(25_000)));
    g.set_value("us.schc.1.other_expenses", Value::Money(d(500)));

    assert_eq!(g.get_value("us.schc.0.l31"), &Value::Money(d(25_000)));
    assert_eq!(g.get_value("us.schc.1.l31"), &Value::Money(d(-500)));
    assert_eq!(g.get_value("us.schc.l31"), &Value::Money(d(24_500)));

    // Schedule SE for taxpayer:
    // Line 2: 24,500
    // Line 4a: 24,500 * 0.9235 = 22,625.75 -> 22,626
    // Line 10 (SS tax): 22,626 * 12.4% = 2,805.62 -> 2,806
    // Line 11 (Med tax): 22,626 * 2.9% = 656.15 -> 656
    // Line 12 (Total SE tax): 2,806 + 656 = 3,462
    // Line 13 (Deduction): 3,462 * 50% = 1,731
    assert_eq!(
        g.get_value("us.schse.taxpayer.l2"),
        &Value::Money(d(24_500))
    );
    assert_eq!(
        g.get_value("us.schse.taxpayer.l4a"),
        &Value::Money(d(22_626))
    );
    assert_eq!(
        g.get_value("us.schse.taxpayer.l10"),
        &Value::Money(d(2_806))
    );
    assert_eq!(g.get_value("us.schse.taxpayer.l11"), &Value::Money(d(656)));
    assert_eq!(
        g.get_value("us.schse.taxpayer.l12"),
        &Value::Money(d(3_462))
    );
    assert_eq!(
        g.get_value("us.schse.taxpayer.l13"),
        &Value::Money(d(1_731))
    );

    // Flow to Schedule 2 line 4 and Schedule 1 line 15:
    assert_eq!(g.get_value("us.sch2.l4"), &Value::Money(d(3_462)));
    assert_eq!(g.get_value("us.sch1.l15"), &Value::Money(d(1_731)));

    // $400 threshold:
    let mut g_small = graph();
    g_small.set_value("us.schc.0.gross_receipts", Value::Money(d(175)));
    // Line 4a: 175 * 0.9235 = 162; Line 4c = 162; Line 6 enforces < $400 -> 0 -> Line 12 = 0
    assert_eq!(
        g_small.get_value("us.schse.taxpayer.l4a"),
        &Value::Money(d(162))
    );
    assert_eq!(
        g_small.get_value("us.schse.taxpayer.l4c"),
        &Value::Money(d(162))
    );
    assert_eq!(
        g_small.get_value("us.schse.taxpayer.l6"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        g_small.get_value("us.schse.taxpayer.l12"),
        &Value::Money(Money::ZERO)
    );

    // SS wage base interaction ($176,100 in 2025):
    // Taxpayer has W-2 wages $150,000 (SS wages) and $50,000 SE profit
    let mut g_w2 = graph();
    g_w2.set_value("us.w2.0.box3", Value::Money(d(150_000)));
    g_w2.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    // Line 4a: 50,000 * 0.9235 = 46,175
    // Line 7: 176,100; Line 8a: 150,000; Line 9: 26,100
    // Line 10 (SS tax): min(46,175, 26,100) * 12.4% = 26,100 * 12.4% = 3,236.40 -> 3,236
    // Line 11 (Med tax): 46,175 * 2.9% = 1,339.08 -> 1,339
    // Line 12 (Total): 3,236 + 1,339 = 4,575
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l4c"),
        &Value::Money(d(46_175))
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l9"),
        &Value::Money(d(26_100))
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l10"),
        &Value::Money(d(3_236))
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l11"),
        &Value::Money(d(1_339))
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l12"),
        &Value::Money(d(4_575))
    );

    // W-2 wages completely exceed wage base:
    g_w2.set_value("us.w2.0.box3", Value::Money(d(180_000)));
    // Line 9 = 0 -> Line 10 = 0; Line 11 remains 1,339; Line 12 = 1,339
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l9"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l10"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        g_w2.get_value("us.schse.taxpayer.l12"),
        &Value::Money(d(1_339))
    );
}

#[test]
fn test_schedule_se_mfj_spouse_isolation() {
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g.set_value("us.spouse.dob", Value::Date("1982-04-10".parse().unwrap()));
    g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));

    // Taxpayer has W-2 SS wages maxing out the wage base ($176,100)
    g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.w2.0.box3", Value::Money(d(176_100)));

    // Spouse owns Business 0 with $50,000 profit
    g.set_value("us.schc.0.owner", Value::Enum("spouse".into()));
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));

    // Taxpayer SE tax is zero
    assert_eq!(
        g.get_value("us.schse.taxpayer.l12"),
        &Value::Money(Money::ZERO)
    );

    // Spouse's wage base is NOT reduced by Taxpayer's W-2 wages:
    // Spouse Line 7 = 176,100; Line 8a = 0; Line 9 = 176,100
    // Line 4c = 46,175; Line 10 = 46,175 * 12.4% = 5,725.70 -> 5,726
    // Line 11 = 46,175 * 2.9% = 1,339.08 -> 1,339
    // Spouse Line 12 = 5,726 + 1,339 = 7,065
    assert_eq!(g.get_value("us.schse.spouse.l9"), &Value::Money(d(176_100)));
    assert_eq!(g.get_value("us.schse.spouse.l10"), &Value::Money(d(5_726)));
    assert_eq!(g.get_value("us.schse.spouse.l11"), &Value::Money(d(1_339)));
    assert_eq!(g.get_value("us.schse.spouse.l12"), &Value::Money(d(7_065)));
    assert_eq!(g.get_value("us.schse.l12"), &Value::Money(d(7_065)));
}

#[test]
fn test_form_8995_qbi_deduction_and_limitations() {
    let mut g = graph();
    // Sole proprietor: $50,000 gross receipts
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    // Line 31 = $50,000
    // SE tax deduction (Sch 1 line 15): SE tax on $46,175 = 5,726 + 1,339 = 7,065 -> deduction = 3,533
    // QBI net income = 50,000 - 3,533 = 46,467
    // QBI component (line 5): 20% * 46,467 = 9,293.40 -> 9,293
    assert_eq!(g.get_value("us.f8995.l1.0.c"), &Value::Money(d(46_467)));
    assert_eq!(g.get_value("us.f8995.l5"), &Value::Money(d(9_293)));

    // Taxable income before QBI (line 11):
    // Form 1040 line 11a = 50,000 - 3,533 = 46,467
    // Standard deduction (Single 2025) = 15,750
    // Taxable income before QBI = 46,467 - 15,750 = 30,717
    // Limitation (line 14): 20% * 30,717 = 6,143.40 -> 6,143
    // Line 15 deduction: min(9,293, 6,143) = 6,143
    assert_eq!(g.get_value("us.f8995.l11"), &Value::Money(d(30_717)));
    assert_eq!(g.get_value("us.f8995.l14"), &Value::Money(d(6_143)));
    assert_eq!(g.get_value("us.f8995.l15"), &Value::Money(d(6_143)));
    assert_eq!(g.get_value("us.f1040.l13a"), &Value::Money(d(6_143)));

    // Form 8995-A threshold check (TY2025 Form 8995-A implemented):
    // Single threshold $197,300, ceiling $247,300.
    // 1. High-income Single with solo Sch C ($0 W-2 wages, $0 UBIA) -> $0 QBI deduction cleanly.
    let mut g_high = graph();
    g_high.set_value("us.w2.0.box1", Value::Money(d(250_000)));
    g_high.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    assert_eq!(g_high.get_value("us.f8995a.active"), &Value::Bool(true));
    assert!(
        !g_high
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id.contains("qbi") || id.contains("8995"))),
        "unexpected QBI Unsupported diagnostic: {:?}",
        g_high.get_diagnostics()
    );
    assert_eq!(
        g_high.get_value("us.f8995a.l39"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(g_high.get_value("us.f8995.l15"), &Value::Money(Money::ZERO));

    // 2. Same high-income Single + Form 1099-DIV Box 5 REIT dividends ($1,000):
    // REIT dividends are NOT subject to the W-2/UBIA cap -> 20% * $1,000 = $200.
    g_high.set_value("us.1099-div.0.box1a", Value::Money(d(1_000)));
    g_high.set_value("us.1099-div.0.box5", Value::Money(d(1_000)));
    assert_eq!(g_high.get_value("us.f8995a.l28"), &Value::Money(d(1_000)));
    assert_eq!(g_high.get_value("us.f8995a.l39"), &Value::Money(d(200)));
    assert_eq!(g_high.get_value("us.f1040.l13a"), &Value::Money(d(200)));

    // 3. Above ceiling with W-2 wages & UBIA computes Form 8995-A Part II limit cleanly:
    let mut g_w2 = graph();
    g_w2.set_value("us.w2.0.box1", Value::Money(d(300_000)));
    g_w2.set_value("us.schc.0.gross_receipts", Value::Money(d(100_000)));
    g_w2.set_value("us.f8995a.biz.0.w2_wages", Value::Money(d(20_000)));
    g_w2.set_value("us.f8995a.biz.0.ubia", Value::Money(d(200_000)));
    // 50% W-2 = $10,000; 25% W-2 + 2.5% UBIA = $5,000 + $5,000 = $10,000.
    // Deductible QBI = min(20% * (100,000 - SE_ded), $10,000) = $10,000.
    assert_eq!(g_w2.get_value("us.f8995a.l39"), &Value::Money(d(10_000)));
    assert_eq!(g_w2.get_value("us.f1040.l13a"), &Value::Money(d(10_000)));

    // 4. Phase-in range: non-SSTB and SSTB compute cleanly without Unsupported.
    let mut g_phase = graph();
    g_phase.set_value("us.w2.0.box1", Value::Money(d(200_000)));
    g_phase.set_value("us.schc.0.gross_receipts", Value::Money(d(40_000)));
    assert_eq!(g_phase.get_value("us.f8995a.active"), &Value::Bool(true));
    assert!(!g_phase.get_diagnostics().iter().any(|d| {
        d.severity == t4a_graph::Severity::Unsupported
            && d.ids
                .iter()
                .any(|id| id.contains("qbi") || id.contains("8995"))
    }));
    let non_sstb_ded = g_phase.get_value("us.f8995a.l39").as_money().unwrap();
    assert!(non_sstb_ded > Money::ZERO);
    g_phase.set_value("us.f8995a.biz.0.is_sstb", Value::Bool(true));
    let sstb_ded = g_phase.get_value("us.f8995a.l39").as_money().unwrap();
    assert!(sstb_ded < non_sstb_ded);

    // 5. Aggregation (Schedule B) and coop (Schedule D) still emit Unsupported.
    let mut g_agg = graph();
    g_agg.set_value("us.w2.0.box1", Value::Money(d(250_000)));
    g_agg.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    g_agg.set_value("us.f8995a.uses_aggregation", Value::Bool(true));
    assert!(
        g_agg
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported
                && d.ids.iter().any(|id| id == "us.f8995a.uses_aggregation"))
    );
    let mut g_coop = graph();
    g_coop.set_value("us.w2.0.box1", Value::Money(d(250_000)));
    g_coop.set_value("us.schc.0.gross_receipts", Value::Money(d(50_000)));
    g_coop.set_value("us.qbi.coop_patron", Value::Bool(true));
    assert!(
        g_coop
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported
                && d.ids.iter().any(|id| id == "us.qbi.coop_patron"))
    );
}

#[test]
fn test_form_7206_se_health_insurance_and_ltc_limits() {
    let mut g = graph();
    // Business 0: $40,000 profit
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(40_000)));
    // Health insurance premiums: $4,000
    g.set_value("us.f7206.0.health_premiums", Value::Money(d(4_000)));
    // LTC premiums: $1,200 for 45-year old taxpayer
    // Taxpayer born 1980, so age at end of 2025 is 45.
    // LTC limit for age 41-50 is $900.
    g.set_value("us.f7206.0.ltc_premiums", Value::Money(d(1_200)));

    // Line 1: 4,000; Line 2: 900 (capped from 1,200); Line 3: 4,900
    assert_eq!(g.get_value("us.f7206.0.l1"), &Value::Money(d(4_000)));
    assert_eq!(g.get_value("us.f7206.0.l2"), &Value::Money(d(900)));
    assert_eq!(g.get_value("us.f7206.0.l3"), &Value::Money(d(4_900)));

    // Form 7206 line 14 deduction flows to Schedule 1 line 17
    assert_eq!(g.get_value("us.f7206.0.l14"), &Value::Money(d(4_900)));
    assert_eq!(g.get_value("us.sch1.l17"), &Value::Money(d(4_900)));

    // Profit limitation: if net profit minus SE tax deduction is less than premiums
    let mut g_cap = graph();
    g_cap.set_value("us.schc.0.gross_receipts", Value::Money(d(3_000)));
    g_cap.set_value("us.f7206.0.health_premiums", Value::Money(d(5_000)));
    // Net profit $3,000 - SE tax share $212 = $2,788 limit
    assert_eq!(g_cap.get_value("us.f7206.0.l14"), &Value::Money(d(2_788)));
    assert_eq!(g_cap.get_value("us.sch1.l17"), &Value::Money(d(2_788)));
}

#[test]
fn test_form_2210_safe_harbor_and_underpayment() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
    g.set_value("us.w2.0.box2", Value::Money(d(12_000)));

    // Prior year tax safe harbor ($11,000)
    g.set_value("us.prior.tax_2024", Value::Money(d(11_000)));
    g.set_value("us.prior.agi_2024", Value::Money(d(90_000)));

    // Safe harbor checks
    assert_eq!(g.get_value("us.f2210.l8"), &Value::Money(d(11_000)));
    // Line 9 = min(90% current year, safe harbor)
    assert!(matches!(g.get_value("us.f2210.l9"), Value::Money(_)));

    // Balance due < $1,000 produces no penalty requirement
    let mut g_small_due = graph();
    g_small_due.set_value("us.w2.0.box1", Value::Money(d(50_000)));
    g_small_due.set_value("us.w2.0.box2", Value::Money(d(4_000)));
    assert_eq!(
        g_small_due.get_value("us.f2210.l7"),
        &Value::Money(Money::ZERO)
    );

    // Phase-1 Form 2210 leaves penalty line 38 blank / zero
    assert_eq!(g.get_value("us.f2210.penalty"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("us.f1040.l38"), &Value::Money(Money::ZERO));
}

#[test]
fn test_form_1040_es_2026_worksheet_and_vouchers() {
    let mut g = graph();
    g.set_value("us.es2026.expected_agi", Value::Money(d(120_000)));
    g.set_value("us.es2026.expected_withholding", Value::Money(d(10_000)));
    g.set_value("us.prior.tax_2024", Value::Money(d(12_000)));

    // 2026 standard deduction for Single is $16,100
    assert_eq!(
        g.get_value("us.f1040es.ws.est.l2a"),
        &Value::Money(d(16_100))
    );
    // Taxable income = 120,000 - 16,100 = 103,900
    assert_eq!(
        g.get_value("us.f1040es.ws.est.l3"),
        &Value::Money(d(103_900))
    );
    // 2026 tax on 103,900 Single:
    // Bracket 3 (over 50,400 at 22%): 1,240 + 4,560 + 22% * (103,900 - 50,400 = 53,500) = 17,570
    assert_eq!(
        g.get_value("us.f1040es.ws.est.l4"),
        &Value::Money(d(17_570))
    );

    // Vouchers 1-4 divide required payment
    assert!(matches!(
        g.get_value("us.f1040es.voucher.1.amount"),
        Value::Money(_)
    ));
    assert!(matches!(
        g.get_value("us.f1040es.voucher.2.amount"),
        Value::Money(_)
    ));
    assert!(matches!(
        g.get_value("us.f1040es.voucher.3.amount"),
        Value::Money(_)
    ));
    assert!(matches!(
        g.get_value("us.f1040es.voucher.4.amount"),
        Value::Money(_)
    ));
}

#[test]
fn form_1040_es_2026_defaults_and_safe_harbor_read_2025_agi() {
    // 2026 Form 1040-ES worksheet: line 1 defaults to 2025 AGI (Form 1040 line 11a), and
    // line 12b uses 110% of 2025 tax when 2025 AGI exceeds $150,000.
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(200_000)));
    assert_eq!(g.get_value("us.f1040.l11a"), &Value::Money(d(200_000)));
    assert_eq!(
        g.get_value("us.f1040es.ws.est.l1"),
        &Value::Money(d(200_000))
    );
    let tax = g.get_value("us.f1040.l24").as_money().unwrap();
    assert_eq!(
        g.get_value("us.f1040es.ws.est.l12b"),
        &Value::Money(
            tax.mul_rate(t4a_money::Rate::percent("110").unwrap())
                .round_dollars()
        )
    );
}

#[test]
fn form_8995_line_12_includes_capital_gain_distributions() {
    // Form 8995 line 12: qualified dividends plus net capital gain, here a capital gain
    // distribution reported on Form 1040 line 7a.
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
    g.set_value("us.1099-div.0.box1a", Value::Money(d(1_000)));
    g.set_value("us.1099-div.0.box1b", Value::Money(d(300)));
    g.set_value("us.1099-div.0.box2a", Value::Money(d(500)));
    assert_eq!(g.get_value("us.f1040.l7a"), &Value::Money(d(500)));
    assert_eq!(g.get_value("us.f8995.l12"), &Value::Money(d(800)));
}

#[test]
fn test_educator_expenses_and_student_loan_interest_irs_examples() {
    // Educator expenses: Single $300 cap, reductions
    let mut g_ed = graph();
    g_ed.set_value("us.taxpayer.is_eligible_educator", Value::Bool(true));
    g_ed.set_value("us.taxpayer.educator_expenses", Value::Money(d(500)));
    g_ed.set_value("us.taxpayer.educator.reductions", Value::Money(d(50)));
    // Expenses net of reductions: 500 - 50 = 450; capped at $300
    assert_eq!(g_ed.get_value("us.sch1.l11"), &Value::Money(d(300)));

    // Ineligible educator -> 0
    g_ed.set_value("us.taxpayer.is_eligible_educator", Value::Bool(false));
    assert_eq!(g_ed.get_value("us.sch1.l11"), &Value::Money(Money::ZERO));

    // Student loan interest Pub 970 examples:
    // Ex 1: $600 paid, MAGI below phaseout -> $600
    let mut g_sl1 = graph();
    g_sl1.set_value("us.w2.0.box1", Value::Money(d(50_000)));
    g_sl1.set_value("us.1098-e.0.box1", Value::Money(d(600)));
    assert_eq!(g_sl1.get_value("us.sch1.l21"), &Value::Money(d(600)));

    // Ex 2: dependent -> $0
    g_sl1.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
    assert_eq!(g_sl1.get_value("us.sch1.l21"), &Value::Money(Money::ZERO));

    // Phaseout Ex 1 (Single): MAGI $88,000, interest $2,000
    // Phaseout range $85,000 to $100,000 ($15,000 span)
    // Excess = 88,000 - 85,000 = 3,000; ratio = 3,000 / 15,000 = 0.200
    // Reduction = $2,000 * 0.200 = $400; deduction = $2,000 - $400 = $1,600
    let mut g_sl2 = graph();
    g_sl2.set_value("us.w2.0.box1", Value::Money(d(88_000)));
    g_sl2.set_value("us.1098-e.0.box1", Value::Money(d(2_000)));
    assert_eq!(g_sl2.get_value("us.sch1.l21"), &Value::Money(d(1_600)));

    // Phaseout Ex 2 (MFJ): MAGI $185,000, interest $2,500
    // Phaseout range $170,000 to $200,000 ($30,000 span)
    // Excess = 185,000 - 170,000 = 15,000; ratio = 15,000 / 30,000 = 0.500
    // Reduction = $2,500 * 0.500 = $1,250; deduction = $2,500 - $1,250 = $1,250
    let mut g_sl3 = graph();
    g_sl3.set_value("us.filing_status", Value::Enum("mfj".into()));
    g_sl3.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g_sl3.set_value("us.spouse.dob", Value::Date("1982-04-10".parse().unwrap()));
    g_sl3.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    g_sl3.set_value("us.w2.0.box1", Value::Money(d(185_000)));
    g_sl3.set_value("us.1098-e.0.box1", Value::Money(d(2_500)));
    assert_eq!(g_sl3.get_value("us.sch1.l21"), &Value::Money(d(1_250)));
}
#[test]
fn form7206_line5_counts_profitable_businesses_without_netting_losses() {
    // irs.f7206.2025 line 5: total net profits from all businesses under which
    // insurance is established; do not include a business showing a net loss.
    let mut g = graph();
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(20_000)));
    g.set_value("us.schc.1.gross_receipts", Value::Money(d(1_000)));
    g.set_value("us.schc.1.other_expenses", Value::Money(d(6_000)));
    g.set_value("us.schc.2.gross_receipts", Value::Money(d(3_000)));
    // 20,000 + 3,000 = 23,000; the 5,000 loss does not reduce line 5.
    for n in 0..5 {
        assert_eq!(
            g.get_value(&format!("us.f7206.{n}.l5")),
            &Value::Money(d(23_000))
        );
    }
}
