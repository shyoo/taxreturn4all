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
        Value::Date("1985-04-10".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    if filing_status == "mfj" {
        g.set_value("us.spouse.dob", Value::Date("1986-08-20".parse().unwrap()));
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

fn has_unsupported_mentioning(g: &Graph, needle: &str) -> bool {
    g.get_diagnostics().into_iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && (diag
                .message
                .to_ascii_lowercase()
                .contains(&needle.to_ascii_lowercase())
                || diag.ids.iter().any(|id| id.contains(needle)))
    })
}

fn has_error_mentioning(g: &Graph, needle: &str) -> bool {
    g.get_diagnostics().into_iter().any(|diag| {
        diag.severity == Severity::Error
            && (diag
                .message
                .to_ascii_lowercase()
                .contains(&needle.to_ascii_lowercase())
                || diag.ids.iter().any(|id| id.contains(needle)))
    })
}

// =========================================================================
// Schedule K-1 (Forms 1065, 1120-S, and 1041) — TY2025
// =========================================================================

#[test]
fn k1_1065_active_flows_to_sche_sch1_schb_schd_schse_f8995_and_excludes_niit() {
    let mut g = base_graph("single");
    g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
    g.set_value("us.k1.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(true));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(50_000)));
    g.set_value("us.k1.0.guaranteed_payments", Value::Money(d(12_000)));
    g.set_value("us.k1.0.se_earnings", Value::Money(d(62_000)));
    g.set_value("us.k1.0.interest", Value::Money(d(800)));
    g.set_value("us.k1.0.tax_exempt_interest", Value::Money(d(300)));
    g.set_value("us.k1.0.ordinary_dividends", Value::Money(d(1_500)));
    g.set_value("us.k1.0.qualified_dividends", Value::Money(d(1_000)));
    g.set_value("us.k1.0.st_cap_gain", Value::Money(d(400)));
    g.set_value("us.k1.0.lt_cap_gain", Value::Money(d(2_200)));
    g.set_value("us.k1.0.qbi_income", Value::Money(d(50_000)));
    g.set_value("us.k1.0.qbi_w2_wages", Value::Money(d(20_000)));
    g.set_value("us.k1.0.qbi_ubia", Value::Money(d(40_000)));
    g.set_value("us.k1.0.reit_dividends", Value::Money(d(500)));
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");

    assert_eq!(money(&g, "us.sche.l29a_k"), d(62_000));
    assert_eq!(money(&g, "us.sche.l32"), d(62_000));
    assert_eq!(money(&g, "us.sch1.l5"), d(62_000));
    assert_eq!(money(&g, "us.schb.l2"), d(800));
    assert_eq!(money(&g, "us.schb.l6"), d(1_500));
    assert_eq!(money(&g, "us.f1040.l2a"), d(300));
    assert_eq!(money(&g, "us.f1040.l3a"), d(1_000));
    assert_eq!(money(&g, "us.schd.l5"), d(400));
    assert_eq!(money(&g, "us.schd.l12"), d(2_200));
    assert_eq!(money(&g, "us.schse.taxpayer.l2"), d(62_000));
    // QBI is reduced by the deductible half of SE tax on $62,000 SE earnings ($62,000 * 0.9235 * 0.153 / 2 = $4,380).
    assert_eq!(money(&g, "us.f8995.l2"), d(45_620));
    assert_eq!(money(&g, "us.f8995.l6"), d(500));
    // Active nonpassive trade or business is subtracted from Form 8960 Line 4a via Line 4b.
    assert_eq!(money(&g, "us.k1.nonpassive_trade_or_business"), d(62_000));
    assert_eq!(money(&g, "us.f8960.l4b"), d(-62_000));
}

#[test]
fn k1_high_income_triggers_form_8995a_w2_ubia_limit() {
    let mut g = base_graph("single");
    g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.w2.0.box1", Value::Money(d(300_000)));
    g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(true));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(100_000)));
    g.set_value("us.k1.0.qbi_income", Value::Money(d(100_000)));
    g.set_value("us.k1.0.qbi_w2_wages", Value::Money(d(20_000)));
    g.set_value("us.k1.0.qbi_ubia", Value::Money(d(0)));
    g.set_value("us.k1.0.qbi_is_sstb", Value::Bool(false));
    g.set_value("us.k1.0.reit_dividends", Value::Money(d(1_000)));
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");
    assert_eq!(g.get_value("us.f8995a.active"), &Value::Bool(true));
    // 20% of $100k QBI = $20k, capped at 50% of $20k W-2 wages = $10k, plus 20% of $1k REIT = $200.
    assert_eq!(money(&g, "us.f8995a.l16"), d(10_000));
    assert_eq!(money(&g, "us.f8995a.l31"), d(200));
    assert_eq!(money(&g, "us.f1040.l13a"), d(10_200));
}

#[test]
fn k1_1120s_passive_and_royalties_and_1041_part3_stay_in_nii() {
    let mut g = base_graph("single");
    // Passive S-corp with business income + royalties
    g.set_value("us.k1.0.entity_type", Value::Enum("1120s".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(false));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(25_000)));
    g.set_value("us.k1.0.royalties", Value::Money(d(4_000)));
    // Form 1041 trust/estate with nonpassive business income + Box 5 portfolio royalties
    g.set_value("us.k1.1.entity_type", Value::Enum("1041".into()));
    g.set_value("us.k1.1.materially_participated", Value::Bool(true));
    g.set_value("us.k1.1.ordinary_income", Value::Money(d(10_000)));
    g.set_value("us.k1.1.royalties", Value::Money(d(3_000)));
    g.recompute_all();

    let blocks = blocking_diags(&g);
    assert!(blocks.is_empty(), "unexpected blocking diags: {blocks:?}");

    assert_eq!(money(&g, "us.sche.l23b"), d(4_000));
    assert_eq!(money(&g, "us.sche.l26"), d(4_000));
    assert_eq!(money(&g, "us.sche.l29a_h"), d(25_000));
    assert_eq!(money(&g, "us.sche.l32"), d(25_000));
    assert_eq!(money(&g, "us.sche.l34a_f"), d(13_000));
    assert_eq!(money(&g, "us.sche.l37"), d(13_000));
    assert_eq!(money(&g, "us.sch1.l5"), d(42_000));
    // Form 8960 Line 4a includes all Schedule E income ($42,000); Line 4b excludes only
    // the active Form 1041 trade/business ($10,000), keeping passive ($25k) + all royalties ($7k) in NII.
    assert_eq!(money(&g, "us.f8960.l4a"), d(42_000));
    assert_eq!(money(&g, "us.f8960.l4b"), d(-10_000));
    assert_eq!(money(&g, "us.k1.nii"), d(32_000));
}

#[test]
fn k1_validation_and_unsupported_boundaries() {
    // 1. Loss without basis/at-risk confirmation -> Unsupported; clears once confirmed.
    let mut g = base_graph("single");
    g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(true));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(-5_000)));
    g.recompute_all();
    assert!(
        has_unsupported_mentioning(&g, "basis"),
        "expected basis/at-risk unsupported: {:?}",
        blocking_diags(&g)
    );
    g.set_value("us.k1.0.basis_at_risk_confirmed", Value::Bool(true));
    g.recompute_all();
    assert!(
        blocking_diags(&g).is_empty(),
        "expected basis/at-risk unsupported to clear: {:?}",
        blocking_diags(&g)
    );

    // 2. Net passive K-1 loss exceeding passive K-1 income -> Unsupported.
    let mut g = base_graph("single");
    g.set_value("us.k1.0.entity_type", Value::Enum("1120s".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(false));
    g.set_value("us.k1.0.basis_at_risk_confirmed", Value::Bool(true));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(-3_000)));
    g.recompute_all();
    assert!(
        has_unsupported_mentioning(&g, "passive"),
        "expected net passive loss unsupported: {:?}",
        blocking_diags(&g)
    );

    // 3. Specialty boxes (is_ptp, amt_items, sec_179_deduction) -> Unsupported.
    for (field, val, needle) in [
        ("is_ptp", Value::Bool(true), "ptp"),
        ("amt_items", Value::Money(d(500)), "amt"),
        ("sec_179_deduction", Value::Money(d(1_000)), "179"),
    ] {
        let mut g = base_graph("single");
        g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
        g.set_value(format!("us.k1.0.{field}"), val);
        g.recompute_all();
        assert!(
            has_unsupported_mentioning(&g, needle),
            "expected unsupported for {field}: {:?}",
            blocking_diags(&g)
        );
    }

    // 4. 1120-S with guaranteed payments or SE earnings -> Error.
    for field in ["guaranteed_payments", "se_earnings"] {
        let mut g = base_graph("single");
        g.set_value("us.k1.0.entity_type", Value::Enum("1120s".into()));
        g.set_value(format!("us.k1.0.{field}"), Value::Money(d(2_000)));
        g.recompute_all();
        assert!(
            has_error_mentioning(&g, "1065"),
            "expected Error for 1120-S {field}: {:?}",
            blocking_diags(&g)
        );
    }
}

// =========================================================================
// Form 8962 / Form 1095-A (Premium Tax Credit) — TY2025 Exact
// =========================================================================

#[test]
fn f8962_net_ptc_contiguous_alaska_and_hawaii_annual_and_monthly() {
    // Contiguous Single, W-2 = $30,120 (exact 200% of $15,060 FPL -> Table 2 = 2.00%).
    // Annual contribution = round(30120 * 0.02) = $602.
    // SLCSP = $7,200, Enrollment = $8,000, APTC = $5,000 -> max PTC = $6,598, allowed = $6,598, net PTC = $1,598.
    let mut g = base_graph("single");
    g.set_value("us.f8962.state", Value::Text("CA".into()));
    g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.w2.0.box1", Value::Money(d(30_120)));
    g.set_value("us.1095a.0.annual.a", Value::Money(d(8_000)));
    g.set_value("us.1095a.0.annual.b", Value::Money(d(7_200)));
    g.set_value("us.1095a.0.annual.c", Value::Money(d(5_000)));
    g.recompute_all();

    assert!(blocking_diags(&g).is_empty(), "{:?}", blocking_diags(&g));
    assert_eq!(g.get_value("us.f8962.l4"), &Value::Money(d(15_060)));
    assert_eq!(g.get_value("us.f8962.l5"), &Value::Integer(200));
    assert_eq!(g.get_value("us.f8962.l6"), &Value::Bool(false));
    assert_eq!(
        g.get_value("us.f8962.l7"),
        &Value::Rate(Rate::new(200, 10_000))
    );
    assert_eq!(money(&g, "us.f8962.l8a"), d(602));
    assert_eq!(money(&g, "us.f8962.l24"), d(6_598));
    assert_eq!(money(&g, "us.f8962.l25"), d(5_000));
    assert_eq!(money(&g, "us.f8962.l26"), d(1_598));
    assert_eq!(money(&g, "us.sch3.l9"), d(1_598));
    assert_eq!(money(&g, "us.f1040.l31"), d(1_598));

    // Dependents' MAGI (us.f8962.l2b) stays an input (Absent when unset) and adds into Line 3.
    let blank = base_graph("single");
    assert_eq!(blank.get_value("us.f8962.l2b"), &Value::Absent);
    g.set_value("us.f8962.l2b", Value::Money(d(2_000)));
    g.recompute_all();
    assert_eq!(money(&g, "us.f8962.l3"), d(32_120));

    // Alaska FPL Table 1-2 (family size 1 = $18,810).
    let mut g_ak = base_graph("single");
    g_ak.set_value("us.f8962.state", Value::Text("AK".into()));
    g_ak.set_value("us.w2.0.box1", Value::Money(d(28_215))); // exactly 150% -> 0.00%
    g_ak.set_value("us.1095a.0.annual.a", Value::Money(d(9_000)));
    g_ak.set_value("us.1095a.0.annual.b", Value::Money(d(9_000)));
    g_ak.set_value("us.1095a.0.annual.c", Value::Money(d(8_000)));
    g_ak.recompute_all();
    assert_eq!(money(&g_ak, "us.f8962.l4"), d(18_810));
    assert_eq!(g_ak.get_value("us.f8962.l5"), &Value::Integer(150));
    assert_eq!(g_ak.get_value("us.f8962.l7"), &Value::Rate(Rate::ZERO));
    assert_eq!(money(&g_ak, "us.f8962.l26"), d(1_000));

    // Hawaii FPL Table 1-3 (family size 1 = $17,310) using monthly rows (3 months).
    let mut g_hi = base_graph("single");
    g_hi.set_value("us.f8962.state", Value::Text("HI".into()));
    g_hi.set_value("us.w2.0.box1", Value::Money(d(25_965))); // exactly 150% -> 0.00%
    for m_key in ["m01", "m02", "m03"] {
        g_hi.set_value(format!("us.1095a.0.{m_key}.a"), Value::Money(d(700)));
        g_hi.set_value(format!("us.1095a.0.{m_key}.b"), Value::Money(d(600)));
        g_hi.set_value(format!("us.1095a.0.{m_key}.c"), Value::Money(d(450)));
    }
    g_hi.recompute_all();
    assert_eq!(money(&g_hi, "us.f8962.l4"), d(17_310));
    assert_eq!(money(&g_hi, "us.f8962.l24"), d(1_800));
    assert_eq!(money(&g_hi, "us.f8962.l25"), d(1_350));
    assert_eq!(money(&g_hi, "us.f8962.l26"), d(450));
    assert_eq!(money(&g_hi, "us.sch3.l9"), d(450));
}

#[test]
fn f8962_ty2025_over_400_fpl_remains_eligible_and_has_uncapped_repayment() {
    // Household income = $80,000 (~531% FPL for Single, > 400%).
    // TY2025 has NO 400% FPL cliff: l5 = 401, l6 = false, l7 = 0.0850, l8a = $6,800.
    // Case A: SLCSP = $10,000 (> $6,800) -> positive net PTC = $3,200 - $2,000 APTC = $1,200.
    let mut g = base_graph("single");
    g.set_value("us.f8962.state", Value::Text("CA".into()));
    g.set_value("us.w2.0.box1", Value::Money(d(80_000)));
    g.set_value("us.1095a.0.annual.a", Value::Money(d(12_000)));
    g.set_value("us.1095a.0.annual.b", Value::Money(d(10_000)));
    g.set_value("us.1095a.0.annual.c", Value::Money(d(2_000)));
    g.recompute_all();

    assert!(blocking_diags(&g).is_empty(), "{:?}", blocking_diags(&g));
    assert_eq!(g.get_value("us.f8962.l5"), &Value::Integer(401));
    assert_eq!(g.get_value("us.f8962.l6"), &Value::Bool(false));
    assert_eq!(g.get_value("us.f8962.eligible"), &Value::Bool(true));
    assert_eq!(
        g.get_value("us.f8962.l7"),
        &Value::Rate(Rate::new(850, 10_000))
    );
    assert_eq!(money(&g, "us.f8962.l8a"), d(6_800));
    assert_eq!(money(&g, "us.f8962.l24"), d(3_200));
    assert_eq!(money(&g, "us.f8962.l26"), d(1_200));
    assert_eq!(money(&g, "us.sch3.l9"), d(1_200));

    // Case B: Excess APTC at >= 400% FPL -> NO Table 5 cap (l28 = $0, l29 = l27).
    g.set_value("us.1095a.0.annual.c", Value::Money(d(8_000)));
    g.recompute_all();
    assert_eq!(money(&g, "us.f8962.l27"), d(4_800));
    assert_eq!(money(&g, "us.f8962.l28"), d(0));
    assert_eq!(money(&g, "us.f8962.l29"), d(4_800));
    assert_eq!(money(&g, "us.sch2.l1a"), d(4_800));
}

#[test]
fn f8962_ty2025_table5_repayment_caps() {
    // Contiguous FPL: Single (size 1) = $15,060; MFJ (size 2) = $20,440.
    let cases = [
        ("single", 25_000, 375),   // ~166% (<200%)
        ("mfj", 35_000, 750),      // ~171% (<200%)
        ("single", 37_000, 975),   // ~245% (200-299%)
        ("mfj", 50_000, 1_950),    // ~244% (200-299%)
        ("single", 52_000, 1_625), // ~345% (300-399%)
        ("mfj", 70_000, 3_250),    // ~342% (300-399%)
    ];
    for (fs, wages, expected_cap) in cases {
        let mut g = base_graph(fs);
        g.set_value("us.f8962.state", Value::Text("CA".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(wages)));
        g.set_value("us.1095a.0.annual.a", Value::Money(d(6_000)));
        g.set_value("us.1095a.0.annual.b", Value::Money(d(6_000)));
        g.set_value("us.1095a.0.annual.c", Value::Money(d(10_000)));
        g.recompute_all();

        assert!(
            blocking_diags(&g).is_empty(),
            "{fs} {wages}: {:?}",
            blocking_diags(&g)
        );
        assert!(money(&g, "us.f8962.l27") > d(expected_cap));
        assert_eq!(money(&g, "us.f8962.l28"), d(expected_cap), "{fs} {wages}");
        assert_eq!(money(&g, "us.f8962.l29"), d(expected_cap), "{fs} {wages}");
        assert_eq!(money(&g, "us.sch2.l1a"), d(expected_cap), "{fs} {wages}");
    }
}

#[test]
fn f8962_eligibility_exclusions_and_exceptions() {
    // 1. Claimable as dependent -> ineligible (l24 = 0, full APTC repaid).
    let mut g = base_graph("single");
    g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(25_000)));
    g.set_value("us.1095a.0.annual.a", Value::Money(d(5_000)));
    g.set_value("us.1095a.0.annual.b", Value::Money(d(5_000)));
    g.set_value("us.1095a.0.annual.c", Value::Money(d(2_000)));
    g.recompute_all();
    assert_eq!(g.get_value("us.f8962.eligible"), &Value::Bool(false));
    assert_eq!(money(&g, "us.f8962.l24"), d(0));

    // 2. MFS without exception -> ineligible; with mfs_exception -> eligible.
    let mut g_mfs = base_graph("mfs");
    g_mfs.set_value("us.w2.0.box1", Value::Money(d(25_000)));
    g_mfs.set_value("us.1095a.0.annual.a", Value::Money(d(5_000)));
    g_mfs.set_value("us.1095a.0.annual.b", Value::Money(d(5_000)));
    g_mfs.set_value("us.1095a.0.annual.c", Value::Money(d(2_000)));
    g_mfs.recompute_all();
    assert_eq!(g_mfs.get_value("us.f8962.eligible"), &Value::Bool(false));
    g_mfs.set_value("us.f8962.mfs_exception", Value::Bool(true));
    g_mfs.recompute_all();
    assert_eq!(g_mfs.get_value("us.f8962.eligible"), &Value::Bool(true));

    // 3. Below 100% FPL without exception -> ineligible; with exception & APTC > 0 -> eligible.
    let mut g_low = base_graph("single");
    g_low.set_value("us.f8962.state", Value::Text("CA".into()));
    g_low.set_value("us.w2.0.box1", Value::Money(d(10_000))); // ~66% FPL
    g_low.set_value("us.1095a.0.annual.a", Value::Money(d(5_000)));
    g_low.set_value("us.1095a.0.annual.b", Value::Money(d(5_000)));
    g_low.set_value("us.1095a.0.annual.c", Value::Money(d(3_000)));
    g_low.recompute_all();
    assert_eq!(g_low.get_value("us.f8962.eligible"), &Value::Bool(false));
    g_low.set_value("us.f8962.estimated_100_fpl_exception", Value::Bool(true));
    g_low.recompute_all();
    assert_eq!(g_low.get_value("us.f8962.eligible"), &Value::Bool(true));
    assert_eq!(money(&g_low, "us.f8962.l26"), d(2_000));
}

#[test]
fn f8962_all_six_unsupported_guards_fire() {
    let setup = || {
        let mut g = base_graph("single");
        g.set_value("us.w2.0.box1", Value::Money(d(30_000)));
        g.set_value("us.1095a.0.annual.a", Value::Money(d(6_000)));
        g.set_value("us.1095a.0.annual.b", Value::Money(d(6_000)));
        g.set_value("us.1095a.0.annual.c", Value::Money(d(4_000)));
        g
    };

    for (fact, val, needle) in [
        (
            "us.f8962.shared_policy_allocation",
            Value::Bool(true),
            "part iv",
        ),
        ("us.f8962.marriage_alt_calc", Value::Bool(true), "part v"),
        (
            "us.f8962.non_lawfully_present_enrollee",
            Value::Bool(true),
            "non-lawfully-present",
        ),
        (
            "us.f8962.employer_mec_offer",
            Value::Bool(true),
            "employer-sponsored",
        ),
    ] {
        let mut g = setup();
        g.set_value(fact, val);
        g.recompute_all();
        assert!(
            has_unsupported_mentioning(&g, needle),
            "expected unsupported for {fact}: {:?}",
            blocking_diags(&g)
        );
    }

    // SEHI (us.sch1.l17 > 0 derived from Schedule C + Form 7206)
    let mut g_sehi = setup();
    g_sehi.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
    g_sehi.set_value("us.schc.0.gross_receipts", Value::Money(d(40_000)));
    g_sehi.set_value("us.schc.0.sehi.premiums", Value::Money(d(3_000)));
    g_sehi.recompute_all();
    assert!(
        money(&g_sehi, "us.sch1.l17") > Money::ZERO,
        "expected derived us.sch1.l17 > 0, got {:?}",
        g_sehi.get_value("us.sch1.l17")
    );
    assert!(
        has_unsupported_mentioning(&g_sehi, "self-employed health insurance"),
        "expected SEHI unsupported: {:?}",
        blocking_diags(&g_sehi)
    );

    // QSEHRA (W-2 Box 12 code FF)
    let mut g_qsehra = setup();
    g_qsehra.set_value("us.w2.0.box12a.code", Value::Enum("FF".into()));
    g_qsehra.set_value("us.w2.0.box12a.amount", Value::Money(d(4_000)));
    g_qsehra.recompute_all();
    assert!(
        has_unsupported_mentioning(&g_qsehra, "qsehra"),
        "expected QSEHRA unsupported: {:?}",
        blocking_diags(&g_qsehra)
    );
}
