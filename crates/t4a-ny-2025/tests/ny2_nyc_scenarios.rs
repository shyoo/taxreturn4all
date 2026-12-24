//! Comprehensive TY2025 Form IT-201 New York City resident return scenarios and tests.
//!
//! Verifies:
//! - All 1,302 rows (3,906 cells) of the official 2025 NYC Tax Table against `research/cache/nys.taxtables-it201.2025.htm`.
//! - Independent scenarios NYC1, NYC2, NYC3, and NYC4 from `research/NY2-NYC-SCENARIOS-2025.md`.
//! - NYC Household Credit Tables 4, 5, and 6.
//! - NYC School Tax Credit fixed amount (Line 69) and rate reduction amount (Line 69a).
//! - Unsupported and Error diagnostic boundaries per `research/specs/2025/ny/nyc-it201.md` §4.

use t4a_graph::{Graph, Severity, Value};
use t4a_money::Money;
use t4a_ny_2025::FilingStatus;
use t4a_ny_2025::NewYork2025;
use t4a_ny_2025::nyc::{
    NycParams, nyc_household_credit, nyc_school_tax_credit_fixed,
    nyc_school_tax_credit_rate_reduction, nyc_tax,
};
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn init_nyc_graph(status: FilingStatus, county: &str) -> Graph {
    let mut g = Graph::new();
    NewYork2025
        .register_rules(&mut g)
        .expect("registered NY rules");

    let status_str = match status {
        FilingStatus::Single => "single",
        FilingStatus::Mfj => "mfj",
        FilingStatus::Mfs => "mfs",
        FilingStatus::Hoh => "hoh",
        FilingStatus::Qss => "qss",
    };

    g.set_value("us.filing_status", Value::Enum(status_str.into()));
    g.set_value("ny.filing_status", Value::Enum(status_str.into()));
    g.set_value("ny.residency", Value::Enum("full_year_resident".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));
    g.set_value("ny.county", Value::Text(county.into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("New York City Public Schools".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("001".into()));
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));
    if status == FilingStatus::Mfj {
        g.set_value("ny.nyc.months_lived_spouse", Value::Integer(12));
    }

    g.set_value("ny.foreign_financial_account", Value::Bool(false));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));
    g.set_value("ny.sales_use_tax", dollars(0));

    g
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out
}

// =============================================================================================
// 1. NYC Tax Table 1,302 Rows (3,906 Cells) Verification
// =============================================================================================

#[test]
fn all_nyc_tax_table_rows_match_official_html() {
    let default_path = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../research/cache/nys.taxtables-it201.2025.htm"
    ));
    let path = if default_path.exists() {
        default_path
    } else if let Ok(cache_dir) = std::env::var("T4A_CACHE_DIR") {
        std::path::PathBuf::from(cache_dir).join("nys.taxtables-it201.2025.htm")
    } else {
        default_path
    };
    if !path.exists() && std::env::var("T4A_REQUIRE_RESEARCH_CACHE").as_deref() != Ok("1") {
        eprintln!(
            "skipping all_nyc_tax_table_rows_match_official_html: missing optional {}",
            path.display()
        );
        return;
    }
    let html = std::fs::read_to_string(&path).expect("read official tax table html");

    let nyc_start = html.find("id=\"nyc\"").expect("found #nyc anchor");
    let stop_idx = html[nyc_start..]
        .find("$65,000 or more")
        .expect("found end of table");
    let slice_html = &html[nyc_start..nyc_start + stop_idx];

    let mut count = 0;
    for tr_part in slice_html.split("<tr>") {
        if !tr_part.contains("</tr>") {
            continue;
        }
        let tr_content = tr_part.split("</tr>").next().unwrap();
        let mut td_vals = Vec::new();
        for td_part in tr_content.split("<td") {
            if !td_part.contains("</td>") {
                continue;
            }
            let td_inner = td_part.split("</td>").next().unwrap();
            let clean = strip_html_tags(&format!("<td{td_inner}"))
                .replace(',', "")
                .trim()
                .to_string();
            if let Ok(val) = clean.parse::<i64>() {
                td_vals.push(val);
            }
        }

        if td_vals.len() == 5 {
            let [low, _hi, exp_single, exp_mfj, exp_hoh] = td_vals[..] else {
                unreachable!()
            };
            let income = Money::from_dollars(low);

            assert_eq!(
                nyc_tax(FilingStatus::Single, income),
                Money::from_dollars(exp_single),
                "NYC Tax Single mismatch at {low}"
            );
            assert_eq!(
                nyc_tax(FilingStatus::Mfs, income),
                Money::from_dollars(exp_single),
                "NYC Tax MFS mismatch at {low}"
            );
            assert_eq!(
                nyc_tax(FilingStatus::Mfj, income),
                Money::from_dollars(exp_mfj),
                "NYC Tax MFJ mismatch at {low}"
            );
            assert_eq!(
                nyc_tax(FilingStatus::Qss, income),
                Money::from_dollars(exp_mfj),
                "NYC Tax QSS mismatch at {low}"
            );
            assert_eq!(
                nyc_tax(FilingStatus::Hoh, income),
                Money::from_dollars(exp_hoh),
                "NYC Tax HOH mismatch at {low}"
            );
            count += 1;
        }
    }

    assert_eq!(
        count, 1302,
        "Expected exactly 1,302 published NYC Tax Table rows"
    );
}

// =============================================================================================
// 2. Scenario NYC1: Single, W-2 ($48,000) + Interest ($250), NYC Tax Table Lookup ($1,441),
//                   NYC School Tax Credit Fixed ($63) and Rate Reduction ($85)
// =============================================================================================

#[test]
fn scenario_nyc1_single_standard_tax_table_refund() {
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");

    // Income
    g.set_value("us.f1040.l1z", dollars(48_000));
    g.set_value("us.f1040.l2b", dollars(250));
    g.set_value("us.f1040.l11b", dollars(48_250));

    // W-2
    g.set_value("us.w2.0.box1", dollars(48_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(48_000));
    g.set_value("us.w2.0.box17", dollars(2_100));
    g.set_value("us.w2.0.box18", dollars(48_000));
    g.set_value("us.w2.0.box19", dollars(1_400));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    g.recompute_all();

    // Diagnostics check: no error, no unsupported
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NYC1 should pass cleanly without errors or unsupported diagnostics: {:?}",
        g.get_diagnostics()
    );

    // Page 1 Items
    assert_eq!(g.get_value("ny.it201.item_a.single"), &Value::Bool(true));
    assert_eq!(g.get_value("ny.it201.item_e_1.yes"), &Value::Bool(false));
    assert_eq!(g.get_value("ny.it201.item_e_1.no"), &Value::Bool(false));
    assert_eq!(g.get_value("ny.it201.item_e_2"), &Value::Absent);
    assert_eq!(g.get_value("ny.it201.item_f_1"), &Value::Integer(12));
    assert_eq!(g.get_value("ny.it201.item_f_2"), &Value::Absent);

    // Page 2 Income & Deductions
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(48_000));
    assert_eq!(money(&g, "ny.it201.l2"), Money::from_dollars(250));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(48_250));
    assert_eq!(money(&g, "ny.it201.l18"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(48_250));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(48_250));
    assert_eq!(money(&g, "ny.it201.l32"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(48_250));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(40_250));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(40_250));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(40_250));

    // Page 3 NYS Tax
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(2_051));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(2_051));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(2_051));

    // Page 3 NYC Tax & Surcharges
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(40_250));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(1_441));
    assert_eq!(money(&g, "ny.it201.l48"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(1_441));
    assert_eq!(money(&g, "ny.it201.l50"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l51"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(1_441));
    assert_eq!(money(&g, "ny.it201.l53"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(1_441));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(1_441));
    assert_eq!(money(&g, "ny.it201.l59"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l60"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(3_492));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_492));

    // Page 4 Credits & Payments
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(85));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_100));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(1_400));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_648));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(156));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(156));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
}

// =============================================================================================
// 3. Scenario NYC2: Single, W-2 ($11,500), NYS Household Credit Table 1 ($45) +
//                   NYC Household Credit Table 4 ($10), School Tax Credit Fixed ($63) + Rate ($6)
// =============================================================================================

#[test]
fn scenario_nyc2_single_household_credits_and_table_lookup() {
    let mut g = init_nyc_graph(FilingStatus::Single, "Kings");

    // Income
    g.set_value("us.f1040.l1z", dollars(11_500));
    g.set_value("us.f1040.l11b", dollars(11_500));

    // W-2
    g.set_value("us.w2.0.box1", dollars(11_500));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(11_500));
    g.set_value("us.w2.0.box17", dollars(100));
    g.set_value("us.w2.0.box18", dollars(11_500));
    g.set_value("us.w2.0.box19", dollars(120));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    g.recompute_all();

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NYC2 should pass cleanly: {:?}",
        g.get_diagnostics()
    );

    // Page 2 Income & Deductions
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(11_500));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(11_500));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(11_500));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(3_500));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(3_500));

    // Page 3 NYS Tax & Household Credit
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(141));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(45));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(96));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(96));

    // Page 3 NYC Tax & Household Credit
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(3_500));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(108));
    assert_eq!(money(&g, "ny.it201.l48"), Money::from_dollars(10));
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(98));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(98));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(98));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(98));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(194));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(194));

    // Page 4 Credits & Payments
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(6));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(100));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(120));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(289));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(95));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(95));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
}

// =============================================================================================
// 4. Scenario NYC3: MFJ, 2 Dependents, W-2 ($102,000), Taxable Income $83,950 >= $65,000
//                   NYC Tax Rate Schedule ($3,033), MFJ School Tax Credit ($125 + $179)
// =============================================================================================

#[test]
fn scenario_nyc3_mfj_rate_schedule_and_school_tax_credits() {
    let mut g = init_nyc_graph(FilingStatus::Mfj, "Queens");

    // Dependents
    g.set_value("us.dependents.count", Value::Integer(2));
    g.set_value("ny.dependents.count", Value::Integer(2));

    // Income
    g.set_value("us.f1040.l1z", dollars(102_000));
    g.set_value("us.f1040.l11b", dollars(102_000));

    // W-2 #0
    g.set_value("us.w2.0.box1", dollars(62_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(62_000));
    g.set_value("us.w2.0.box17", dollars(2_600));
    g.set_value("us.w2.0.box18", dollars(62_000));
    g.set_value("us.w2.0.box19", dollars(1_900));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // W-2 #1
    g.set_value("us.w2.1.box1", dollars(40_000));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(40_000));
    g.set_value("us.w2.1.box17", dollars(1_700));
    g.set_value("us.w2.1.box18", dollars(40_000));
    g.set_value("us.w2.1.box19", dollars(1_200));
    g.set_value("us.w2.1.box20", Value::Text("NYC".into()));

    g.recompute_all();

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NYC3 should pass cleanly: {:?}",
        g.get_diagnostics()
    );

    // Page 1 Items
    assert_eq!(g.get_value("ny.it201.item_a.mfj"), &Value::Bool(true));
    assert_eq!(g.get_value("ny.it201.item_f_1"), &Value::Integer(12));
    assert_eq!(g.get_value("ny.it201.item_f_2"), &Value::Integer(12));
    assert_eq!(g.get_value("ny.it201.item_h.count"), &Value::Integer(2));

    // Page 2 Income & Deductions
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(85_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(83_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(83_950));

    // Page 3 NYS Tax
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(4_285));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(4_285));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(4_285));

    // Page 3 NYC Tax & Surcharges (Rate Schedule)
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(83_950));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(3_033));
    assert_eq!(money(&g, "ny.it201.l48"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(3_033));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(3_033));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(3_033));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(3_033));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(7_318));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(7_318));

    // Page 4 Credits & Payments
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(125));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(179));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(4_300));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(3_100));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(7_704));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(386));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(386));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
}

// =============================================================================================
// 5. Scenario NYC4: Single, W-2 ($300,000), Taxable Income $292,000, NYS WS 8 ($20,002),
//                   NYC Rate Schedule ($11,193), Line 69 Ceiling Exceeded ($0), Line 69a ($659)
// =============================================================================================

#[test]
fn scenario_nyc4_single_high_income_rate_schedule_and_school_tax_ceilings() {
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");

    // Income
    g.set_value("us.f1040.l1z", dollars(300_000));
    g.set_value("us.f1040.l11b", dollars(300_000));

    // W-2
    g.set_value("us.w2.0.box1", dollars(300_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(300_000));
    g.set_value("us.w2.0.box17", dollars(20_500));
    g.set_value("us.w2.0.box18", dollars(300_000));
    g.set_value("us.w2.0.box19", dollars(11_500));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    g.recompute_all();

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NYC4 should pass cleanly: {:?}",
        g.get_diagnostics()
    );

    // Page 2 Income & Deductions
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(300_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(300_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(300_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(292_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(292_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(292_000));

    // Page 3 NYS Tax (Worksheet 8)
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(20_002));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(20_002));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(20_002));

    // Page 3 NYC Tax & Surcharges (Single Rate Schedule over $50,000)
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(292_000));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(11_193));
    assert_eq!(money(&g, "ny.it201.l48"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(11_193));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(11_193));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(11_193));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(11_193));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(31_195));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(31_195));

    // Page 4 Credits & Payments: Line 69 $0 (exceeds $250k), Line 69a $659 (<= $500k)
    assert_eq!(money(&g, "ny.it201.l69"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(659));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(20_500));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(11_500));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(32_659));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(1_464));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(1_464));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
}

// =============================================================================================
// 6. NYC Household Credit Table 6 (MFS) and Unit Checks
// =============================================================================================

#[test]
fn household_credit_table_6_mfs_and_parameters() {
    let params = NycParams::load();
    assert_eq!(
        params.tax_table.taxable_income_limit,
        Money::from_dollars(65_000)
    );
    assert!(params.household_credit.source.contains("IT-201-I"));
    assert!(params.tax_brackets.source.contains("IT-201-I"));
    assert!(params.school_tax_credit_fixed.source.contains("IT-201-I"));
    assert!(
        params
            .school_tax_credit_rate_reduction
            .source
            .contains("IT-201-I")
    );

    // Table 6: MFS combined income $14,000, 1 dependent on return + 1 on spouse return + 2 = 4 individuals -> $60
    assert_eq!(
        nyc_household_credit(
            FilingStatus::Mfs,
            Money::from_dollars(10_000),
            1,
            false,
            Some(Money::from_dollars(4_000)),
            Some(1)
        ),
        Money::from_dollars(60)
    );

    // Table 6: MFS combined income $18,000, 8 dependents + 2 = 10 individuals -> base_7 ($53) + 3 * $8 = $77
    assert_eq!(
        nyc_household_credit(
            FilingStatus::Mfs,
            Money::from_dollars(10_000),
            5,
            false,
            Some(Money::from_dollars(8_000)),
            Some(3)
        ),
        Money::from_dollars(77)
    );

    // Table 6: Exceeding $22,500 ceiling -> $0
    assert_eq!(
        nyc_household_credit(
            FilingStatus::Mfs,
            Money::from_dollars(20_000),
            1,
            false,
            Some(Money::from_dollars(5_000)),
            Some(0)
        ),
        Money::ZERO
    );

    // Dependent claimed on another return -> $0
    assert_eq!(
        nyc_household_credit(
            FilingStatus::Mfs,
            Money::from_dollars(5_000),
            0,
            true,
            None,
            None
        ),
        Money::ZERO
    );

    // School tax credit fixed: MFS income $100k -> $63; income $260k -> $0
    assert_eq!(
        nyc_school_tax_credit_fixed(FilingStatus::Mfs, Money::from_dollars(100_000), false, true),
        Money::from_dollars(63)
    );
    assert_eq!(
        nyc_school_tax_credit_fixed(FilingStatus::Mfs, Money::from_dollars(260_000), false, true),
        Money::ZERO
    );

    // School tax credit rate reduction: Single $3,500 -> $6; MFJ $83,950 -> $179
    assert_eq!(
        nyc_school_tax_credit_rate_reduction(FilingStatus::Single, Money::from_dollars(3_500)),
        Money::from_dollars(6)
    );
    assert_eq!(
        nyc_school_tax_credit_rate_reduction(FilingStatus::Mfj, Money::from_dollars(83_950)),
        Money::from_dollars(179)
    );
}

// =============================================================================================
// 7. NYC Unsupported Diagnostics Boundary Tests
// =============================================================================================

#[test]
fn nyc_unsupported_diagnostics_boundaries() {
    // 1. Part-year NYC resident
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc_resident", Value::Enum("part_year".into()));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("Part-year NYC residency")),
        "should emit Unsupported for part-year NYC residency"
    );

    // 2. Part-year NYC tax from IT-360.1
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.part_year_tax_it360_1", dollars(150));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("Part-year NYC residency")),
        "should emit Unsupported for IT-360.1 tax"
    );

    // 3. Other NYC taxes (IT-201-ATT line 34)
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.other_taxes_it201att", dollars(50));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("other NYC taxes")),
        "should emit Unsupported for other NYC taxes"
    );

    // 4. NYC UBT credit (IT-219)
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.ubt_credit_it219", dollars(100));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("unincorporated business tax")),
        "should emit Unsupported for NYC UBT credit"
    );

    // 5. NYC EIC
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.eic", dollars(100));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("NYC earned income credit")),
        "should emit Unsupported for NYC EIC"
    );

    // 6. NYC tax elimination credit (IT-270)
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.tax_elimination_credit_it270", dollars(50));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("NYC income tax elimination credit")),
        "should emit Unsupported for NYC tax elimination credit"
    );

    // 7. Joint mixed residency
    let mut g = init_nyc_graph(FilingStatus::Mfj, "Queens");
    g.set_value("ny.nyc.joint_mixed_residency", Value::Bool(true));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("only one spouse was a full-year")),
        "should emit Unsupported for joint mixed NYC residency"
    );

    // 8. Non-NYC local withholding on W-2 (e.g. Buffalo)
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("us.w2.0.box19", dollars(300));
    g.set_value("us.w2.0.box20", Value::Text("BUFFALO".into()));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("outside New York City")),
        "should emit Unsupported for Buffalo withholding on full-year NYC return"
    );

    // 9. Local withholding with missing box 20 locality
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("us.w2.0.box19", dollars(300));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("requires box 20")),
        "should emit Unsupported for missing W-2 box 20"
    );

    // 10. Multi-document local withholding: 1099-R with NYC withholding
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("us.1099-r.0.box17", dollars(500));
    g.set_value("us.1099-r.0.box18", Value::Text("NYC".into()));
    g.recompute_all();
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(500));
}

// =============================================================================================
// 8. NYC Error Diagnostics Boundary Tests
// =============================================================================================

#[test]
fn nyc_error_diagnostics_boundaries() {
    // 1. Item E completed by full-year NYC resident
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.living_quarters", Value::Bool(true));
    g.recompute_all();
    assert!(
        g.get_diagnostics().iter().any(|d| d.severity
            == Severity::Error
            && d.message.contains("must leave Item E blank")),
        "should emit Error for Item E completed by full-year NYC resident"
    );

    // 2. Item F months not equal to 12
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(10));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error && d.message.contains("must equal 12")),
        "should emit Error for Item F months != 12"
    );

    // 3. Item F months missing
    let mut g = init_nyc_graph(FilingStatus::Single, "New York");
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Absent);
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains("mandatory for NYC residents")),
        "should emit Error for missing Item F months"
    );

    // 4. NYC resident permanent home county outside NYC boroughs
    let mut g = init_nyc_graph(FilingStatus::Single, "Westchester");
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message
                    .contains("must be Bronx, Kings, New York, Queens, or Richmond")),
        "should emit Error for county mismatch"
    );
}
