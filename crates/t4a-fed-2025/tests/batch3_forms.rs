use t4a_fed_2025::register;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn base_graph(filing_status: &str) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    let marital = match filing_status {
        "mfj" | "mfs" => "married",
        _ => "never_married",
    };
    g.set_value("us.filing_status", Value::Enum(filing_status.into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum(marital.into()),
    );
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1982-05-12".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    if filing_status == "mfj" {
        g.set_value("us.spouse.dob", Value::Date("1984-09-01".parse().unwrap()));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    }
    g
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn blocking_diags(g: &Graph) -> Vec<(Severity, String, Vec<String>)> {
    g.get_diagnostics()
        .into_iter()
        .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        .map(|diag| (diag.severity, diag.message, diag.ids))
        .collect()
}

fn has_unsupported(g: &Graph, needle: &str) -> bool {
    let low = needle.to_ascii_lowercase();
    g.get_diagnostics().into_iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && (diag.message.to_ascii_lowercase().contains(&low)
                || diag
                    .ids
                    .iter()
                    .any(|id| id.to_ascii_lowercase().contains(&low)))
    })
}

// =========================================================================
// Form 4797 — TY2025 Official Line Numbers (Part I l2..l9, II l10..l18b, III l25a..l32)
// =========================================================================

#[test]
fn f4797_sec1245_sec1250_unrecap_ws_lookback_and_short_term() {
    let mut g = base_graph("single");

    // Sale 0: § 1245 equipment held > 1 yr: gross 15k, cost 12k, depr 5k -> adj basis 7k, gain 8k.
    // Recapture (l25b) = min(8k, 5k) = 5k ordinary -> l31 -> l13; remaining 3k -> l32 -> l6.
    g.set_value(
        "us.f4797.sale.0.property_type",
        Value::Enum("sec1245".into()),
    );
    g.set_value("us.f4797.sale.0.held_over_1_year", Value::Bool(true));
    g.set_value("us.f4797.sale.0.gross_sales_price", Value::Money(d(15_000)));
    g.set_value("us.f4797.sale.0.cost_basis", Value::Money(d(12_000)));
    g.set_value(
        "us.f4797.sale.0.depreciation_allowed",
        Value::Money(d(5_000)),
    );

    // Sale 1: § 1250 residential rental building held > 1 yr: gross 300k, cost 250k, depr 40k (SL, l26a=0).
    // Gain = 90k -> unrecap § 1250 WS l1=40k, l2=0, l3=40k -> l6=40k.
    g.set_value(
        "us.f4797.sale.1.property_type",
        Value::Enum("sec1250".into()),
    );
    g.set_value("us.f4797.sale.1.is_residential_rental", Value::Bool(true));
    g.set_value("us.f4797.sale.1.held_over_1_year", Value::Bool(true));
    g.set_value(
        "us.f4797.sale.1.gross_sales_price",
        Value::Money(d(300_000)),
    );
    g.set_value("us.f4797.sale.1.cost_basis", Value::Money(d(250_000)));
    g.set_value(
        "us.f4797.sale.1.depreciation_allowed",
        Value::Money(d(40_000)),
    );

    // Sale 2: Short-term business equipment held <= 1 yr: loss = -$2,000 -> Part II line 10.
    g.set_value(
        "us.f4797.sale.2.property_type",
        Value::Enum("ordinary".into()),
    );
    g.set_value("us.f4797.sale.2.held_over_1_year", Value::Bool(false));
    g.set_value("us.f4797.sale.2.gross_sales_price", Value::Money(d(3_000)));
    g.set_value("us.f4797.sale.2.cost_basis", Value::Money(d(5_000)));

    // Prior 5-year nonrecaptured § 1231 losses = $10,000 (Line 8).
    g.set_value(
        "us.f4797.nonrecaptured_1231_prior_5yr",
        Value::Money(d(10_000)),
    );
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");

    assert_eq!(money(&g, "us.f4797.l25a"), d(5_000));
    assert_eq!(money(&g, "us.f4797.l25b"), d(5_000));
    assert_eq!(money(&g, "us.f4797.l26g"), d(0));
    assert_eq!(money(&g, "us.f4797.l30"), d(98_000));
    assert_eq!(money(&g, "us.f4797.l31"), d(5_000));
    assert_eq!(money(&g, "us.f4797.l32"), d(93_000));
    assert_eq!(money(&g, "us.f4797.l6"), d(93_000));
    assert_eq!(money(&g, "us.f4797.l7"), d(93_000));
    assert_eq!(money(&g, "us.f4797.l8"), d(10_000));
    assert_eq!(money(&g, "us.f4797.l9"), d(83_000));
    assert_eq!(money(&g, "us.f4797.schd_l11_gain"), d(83_000));
    assert_eq!(money(&g, "us.schd.l11"), d(83_000));

    // Part II: l10 (-2k) + l12 (10k recapture) + l13 (5k §1245) = 13k -> Sch 1 Line 4.
    assert_eq!(money(&g, "us.f4797.l10"), d(-2_000));
    assert_eq!(money(&g, "us.f4797.l12"), d(10_000));
    assert_eq!(money(&g, "us.f4797.l13"), d(5_000));
    assert_eq!(money(&g, "us.f4797.l18b"), d(13_000));
    assert_eq!(money(&g, "us.sch1.l4"), d(13_000));

    // Unrecaptured § 1250 Gain Worksheet: l3=40k, l7=min(40k,93k)=40k, l8=10k, l9=30k.
    assert_eq!(money(&g, "us.schd.ws.unrecaptured1250.l1"), d(40_000));
    assert_eq!(money(&g, "us.schd.ws.unrecaptured1250.l3"), d(40_000));
    assert_eq!(money(&g, "us.schd.ws.unrecaptured1250.l9"), d(30_000));
}

#[test]
fn f4797_unsupported_guards_fire() {
    let mut g = base_graph("single");
    g.set_value("us.f4797.has_k1_1231_or_179", Value::Bool(true));
    g.set_value(
        "us.f4797.sale.0.property_type",
        Value::Enum("sec1252".into()),
    );
    g.set_value("us.f4797.sale.0.gross_sales_price", Value::Money(d(1_000)));
    g.set_value("us.f4797.l3_input", Value::Money(d(500)));
    g.recompute_all();
    assert!(has_unsupported(&g, "has_k1_1231_or_179"));
    assert!(has_unsupported(&g, "property_type"));
    assert!(has_unsupported(&g, "l3_input"));
}

// =========================================================================
// Form 8829 — TY2025 (NO 2026 MIP, $40k/$20k SALT cap, Table A-7a 2025)
// =========================================================================

#[test]
fn f8829_actual_expenses_carryover_macrs_and_scha_non_duplication() {
    let mut g = base_graph("single");
    g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(5_000)));
    g.set_value("us.schc.0.home.method", Value::Enum("form8829".into()));

    // 200 / 2000 sq ft = 10%
    g.set_value("us.f8829.0.schc_idx", Value::Integer(0));
    g.set_value("us.f8829.0.business_sqft", Value::Integer(200));
    g.set_value("us.f8829.0.total_sqft", Value::Integer(2000));
    g.set_value("us.f8829.0.utilities_b", Value::Money(d(4_000))); // 10% = $400
    g.set_value("us.f8829.0.repairs_a", Value::Money(d(1_000))); // direct = $1,000
    g.set_value("us.f8829.0.home_adjusted_basis", Value::Money(d(400_000)));
    g.set_value(
        "us.f8829.0.land_value_at_first_use",
        Value::Money(d(100_000)),
    );
    // Prior-year (before 2025) uses 2.564%: 300k * 10% = 30k * 0.02564 = $769
    g.set_value(
        "us.f8829.0.first_business_use_date",
        Value::Date("2020-03-01".parse().unwrap()),
    );
    // Home RE tax = $10,000 (not included in Sch A) + personal income tax = $35,000
    // Itemizes election true -> SALT cap $40,000 -> personal non-home = $35,000 + $9,000 = $44,000
    g.set_value("us.scha.itemize_election", Value::Bool(true));
    g.set_value("us.scha.taxes.income", Value::Money(d(35_000)));
    g.set_value(
        "us.f8829.0.real_estate_taxes_home_total",
        Value::Money(d(10_000)),
    );
    g.set_value(
        "us.f8829.0.mortgage_interest_home_total",
        Value::Money(d(20_000)),
    );
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");

    assert_eq!(g.get_value("us.f8829.0.l7"), &Value::Rate(Rate::new(1, 10)));
    // Pre-2025 39-year MACRS = 2.564% -> $30,000 * 0.02564 = $769
    assert_eq!(money(&g, "us.f8829.0.l42"), d(769));
    // Schedule A receives ONLY personal 90% portions (non-duplication)
    assert_eq!(money(&g, "us.f8829.scha_re_tax_adjustment"), d(9_000));
    assert_eq!(money(&g, "us.scha.l5b"), d(9_000));
    assert_eq!(money(&g, "us.f8829.scha_mortgage_adjustment"), d(18_000));
    assert_eq!(money(&g, "us.scha.l8a"), d(18_000));
    // Line 11 WS: total = $45k, ws_l6 = $1k, ws_l7a = $44k, cap = $40k -> l11a = $0, l17a = $1k
    assert_eq!(money(&g, "us.f8829.0.l11.a"), d(0));
    assert_eq!(money(&g, "us.f8829.0.l17.a"), d(1_000));
    // Schedule C Line 30 receives Form 8829 Line 36
    assert_eq!(money(&g, "us.schc.0.l30"), money(&g, "us.f8829.0.l36"));
    // Tentative profit $5,000 >= Tier 1 ($2,000) + Tier 2 ($2,400) + Tier 3 ($769) = $5,169 -> $169 dep carryover
    assert_eq!(money(&g, "us.f8829.0.l36"), d(5_000));
    assert_eq!(money(&g, "us.f8829.0.l44"), d(169));

    // Switch to 2025 placed-in-service (January -> Table A-7a 2.461%) and verify MIP emits Unsupported on TY2025.
    g.set_value(
        "us.f8829.0.first_business_use_date",
        Value::Date("2025-01-15".parse().unwrap()),
    );
    g.set_value("us.f8829.0.mip_home_total", Value::Money(d(1_200)));
    g.recompute_all();
    assert_eq!(
        g.get_value("us.f8829.0.l41"),
        &Value::Rate(Rate::decimal("0.02461").unwrap())
    );
    assert!(has_unsupported(&g, "mip"));
}

// =========================================================================
// Form 461 — TY2025 ($313,000 / $626,000 MFJ / $156,500 single-line trigger)
// =========================================================================

#[test]
fn f461_ty2025_thresholds_and_capital_gain_stripping() {
    // Single with $400,000 Schedule C loss + $20,000 non-business capital gain (stripped in Part II)
    let mut g = base_graph("single");
    g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.schc.0.exp.l27a", Value::Money(d(400_000)));
    g.set_value("us.1099-div.0.box2a", Value::Money(d(20_000)));
    g.recompute_all();

    assert_eq!(money(&g, "us.f461.l15"), d(313_000));
    // Non-business capital gain is stripped (l10 = $20k, l13 = -$20k), so net business loss = -$400k
    assert_eq!(money(&g, "us.f461.l14"), d(-400_000));
    assert_eq!(money(&g, "us.f461.excess_business_loss"), d(87_000));
    assert_eq!(money(&g, "us.sch1.l8p"), d(87_000));
    assert_eq!(g.get_value("us.f461.required"), &Value::Bool(true));

    // MFJ threshold = $626,000 -> -$400k loss is fully allowed (EBL = $0), yet still required (> $156,500 single line!)
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g.set_value("us.spouse.dob", Value::Date("1984-09-01".parse().unwrap()));
    g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    g.recompute_all();
    assert_eq!(money(&g, "us.f461.l15"), d(626_000));
    assert_eq!(money(&g, "us.f461.excess_business_loss"), d(0));
    assert_eq!(money(&g, "us.sch1.l8p"), d(0));
    assert_eq!(g.get_value("us.f461.required"), &Value::Bool(true));
}

// =========================================================================
// Schedule H — TY2025 ($2,800 threshold, $176,100 SS cap, $325/mo, CA/VI guard)
// =========================================================================

#[test]
fn schh_ty2025_thresholds_exemptions_futa_and_guards() {
    let mut g = base_graph("single");

    // Employee 0: $2,799 (< $2,800 TY2025 threshold) -> $0 SS/Medicare.
    g.set_value(
        "us.schh.taxpayer.employees.0.cash_wages",
        Value::Money(d(2_799)),
    );
    g.recompute_all();
    assert_eq!(g.get_value("us.schh.taxpayer.line_a"), &Value::Bool(false));
    assert_eq!(money(&g, "us.schh.l26"), d(0));

    // Employee 0: $210,000 non-exempt -> SS capped at $176,100 (12.4% = $21,836), Medicare 2.9% ($6,090),
    // Addl Medicare 0.9% on $10,000 ($90), plus FUTA on $7,000 (0.6% = $42) with Q1 2025 >= $1,000.
    // Total = $21,836 + $6,090 + $90 + $42 = $28,058.
    g.set_value(
        "us.schh.taxpayer.employees.0.cash_wages",
        Value::Money(d(210_000)),
    );
    g.set_value(
        "us.schh.taxpayer.q1_2025_futa_wages",
        Value::Money(d(2_000)),
    );
    g.set_value("us.schh.taxpayer.suta_state", Value::Text("TX".into()));

    // Employee 1: spouse (exempt from SS/Medicare & FUTA)
    g.set_value(
        "us.schh.taxpayer.employees.1.cash_wages",
        Value::Money(d(10_000)),
    );
    g.set_value(
        "us.schh.taxpayer.employees.1.relationship",
        Value::Enum("spouse".into()),
    );
    // Employee 2: child under 21 (exempt from SS/Medicare & FUTA)
    g.set_value(
        "us.schh.taxpayer.employees.2.cash_wages",
        Value::Money(d(5_000)),
    );
    g.set_value(
        "us.schh.taxpayer.employees.2.relationship",
        Value::Enum("child".into()),
    );
    g.set_value(
        "us.schh.taxpayer.employees.2.dob",
        Value::Date("2008-03-10".parse().unwrap()),
    );
    // Employee 3: $2,500 base + $400/mo transit for 10 mos -> excess ($4,000 - $3,250 = $750) -> $3,250 (>= $2,800!)
    g.set_value(
        "us.schh.taxpayer.employees.3.cash_wages",
        Value::Money(d(2_500)),
    );
    g.set_value(
        "us.schh.taxpayer.employees.3.months_worked",
        Value::Integer(10),
    );
    g.set_value(
        "us.schh.taxpayer.employees.3.transit_benefits",
        Value::Money(d(4_000)),
    );
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");

    assert_eq!(money(&g, "us.schh.taxpayer.l1"), d(176_100 + 3_250));
    assert_eq!(money(&g, "us.schh.taxpayer.l2"), d(22_239)); // 179350 * 0.124 = 22239.4 -> 22239
    assert_eq!(money(&g, "us.schh.taxpayer.l3"), d(213_250));
    assert_eq!(money(&g, "us.schh.taxpayer.l4"), d(6_184)); // 213250 * 0.029 = 6184.25 -> 6184
    assert_eq!(money(&g, "us.schh.taxpayer.l5"), d(10_000));
    assert_eq!(money(&g, "us.schh.taxpayer.l6"), d(90));
    assert_eq!(money(&g, "us.schh.taxpayer.l15"), d(7_000 + 3_250));
    assert_eq!(money(&g, "us.schh.taxpayer.l16"), d(62)); // 10250 * 0.006 = 61.5 -> 62
    assert_eq!(money(&g, "us.schh.l26"), d(28_575));
    assert_eq!(money(&g, "us.sch2.l9"), d(28_575));

    // Credit-reduction state (CA / VI) and late SUTA (> 2026-04-15) emit Unsupported.
    g.set_value("us.schh.taxpayer.suta_state", Value::Text("CA".into()));
    g.set_value(
        "us.schh.taxpayer.suta_paid_date",
        Value::Date("2026-05-01".parse().unwrap()),
    );
    g.recompute_all();
    assert!(has_unsupported(&g, "credit-reduction"));
    assert!(has_unsupported(&g, "2026-04-15"));
}
