use std::str::FromStr;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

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
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(
        bad.is_empty(),
        "unexpected Error/Unsupported diags: {bad:?}"
    );
}

fn has_info_containing(g: &Graph, needle: &str) -> bool {
    g.get_diagnostics()
        .iter()
        .any(|d| d.severity == Severity::Info && d.message.contains(needle))
}

fn has_unsupported_containing(g: &Graph, needle: &str) -> bool {
    g.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && (d.message.contains(needle) || d.ids.iter().any(|id| id.contains(needle)))
    })
}

#[test]
fn single_60k_w2_benchmark_and_info_note() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1990-05-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("60000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.std_deduction.total", "16100");
    assert_money(&g, "us.f1040.l15", "43900");
    assert_money(&g, "us.f1040.l16", "5020");
    assert!(has_info_containing(&g, "$100,000"));
}

#[test]
fn worked_example_1_single_w2_sli_phaseout() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1995-06-15")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("94000")));
        g.set_value("us.w2.0.box2", Value::Money(m("12000")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("1500")));
        g.set_value("us.1098-e.0.box1", Value::Money(m("2400")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l1a", "94000");
    assert_money(&g, "us.f1040.l2b", "1500");
    assert_money(&g, "us.f1040.l9", "95500");
    assert_money(&g, "us.sch1.l21", "720");
    assert_money(&g, "us.f1040.l11b", "94780");
    assert_money(&g, "us.f1040.l12e", "16100");
    assert_money(&g, "us.f1040.charity_non_itemizer", "0");
    assert_money(&g, "us.f1040.l15", "78680");
    assert_money(&g, "us.f1040.l16", "12022");
    assert_money(&g, "us.f1040.l24", "12022");
    assert_money(&g, "us.f1040.l25d", "12000");
    assert_money(&g, "us.f1040.l37", "22");
    assert!(has_info_containing(&g, "$100,000"));
}

#[test]
fn worked_example_2_mfj_family_ctc_charity_overtime_savers() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-03-10")));
        g.set_value("us.spouse.dob", Value::Date(d("1990-09-22")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        // Child A (CTC), Child B exact 2010-01-01 boundary (CTC), Child C 2009-12-31 (ODC)
        for (i, dob) in [(0, "2011-05-01"), (1, "2010-01-01"), (2, "2009-12-31")] {
            g.set_value(
                format!("us.person.{i}.relationship"),
                Value::Enum("son".into()),
            );
            g.set_value(format!("us.person.{i}.dob"), Value::Date(d(dob)));
            g.set_value(
                format!("us.person.{i}.months_lived_with_taxpayer"),
                Value::Integer(12),
            );
            g.set_value(
                format!("us.person.{i}.ssn_valid_for_employment"),
                Value::Bool(true),
            );
            g.set_value(format!("us.person.{i}.has_valid_tin"), Value::Bool(true));
            g.set_value(
                format!("us.person.{i}.citizenship"),
                Value::Enum("us_citizen".into()),
            );
        }
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("76000")));
        g.set_value("us.w2.0.box2", Value::Money(m("3500")));
        g.set_value("us.w2.0.box12a.code", Value::Enum("D".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("2000")));
        g.set_value("us.w2.0.box12b.code", Value::Enum("TT".into()));
        g.set_value("us.w2.0.box12b.amount", Value::Money(m("6000")));
        g.set_value("us.charity.non_itemizer_cash", Value::Money(m("2500")));
    });
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("us.dependents.ctc_count").as_integer(), Some(2));
    assert_eq!(g.get_value("us.dependents.odc_count").as_integer(), Some(1));
    assert_money(&g, "us.f1040.l11b", "76000");
    assert_money(&g, "us.f1040.l12e", "32200");
    assert_money(&g, "us.f1040.charity_non_itemizer", "2000");
    assert_money(&g, "us.sch1a.l21", "6000");
    assert_money(&g, "us.f1040.l14", "40200");
    assert_money(&g, "us.f1040.l15", "35800");
    assert_money(&g, "us.f1040.l16", "3800");
    assert_money(&g, "us.f8880.l12", "200");
    assert_money(&g, "us.sch3.l4", "200");
    assert_money(&g, "us.sch8812.l14", "3600");
    assert_money(&g, "us.sch8812.l27", "1300");
    assert_money(&g, "us.eic.credit", "0");
    assert_money(&g, "us.f1040.l24", "0");
    assert_money(&g, "us.f1040.l33", "4800");
    assert_money(&g, "us.f1040.l34", "4800");
    assert_money(&g, "us.f1040.l35a", "4800");
    assert!(has_info_containing(&g, "$100,000"));
}

#[test]
fn worked_example_3_working_senior_obbba_hsa_ira_amt() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1961-07-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("self_only".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("4000")));
        g.set_value(
            "us.ira.taxpayer.traditional_contribution",
            Value::Money(m("8600")),
        );
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("89000")));
        g.set_value("us.w2.0.box2", Value::Money(m("8500")));
        g.set_value("us.w2.0.box12a.code", Value::Enum("W".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("1400")));
        g.set_value("us.w2.0.box13.retirement", Value::Bool(true));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f8889.l13", "4000");
    assert_money(&g, "us.sch1.l20", "5160");
    assert_money(&g, "us.f1040.l10", "9160");
    assert_money(&g, "us.f1040.l11b", "79840");
    assert_money(&g, "us.f1040.l12e", "18150");
    assert_money(&g, "us.sch1a.l37", "5710");
    assert_money(&g, "us.f1040.l14", "23860");
    assert_money(&g, "us.f1040.l15", "55980");
    assert_money(&g, "us.f1040.l16", "7028");
    assert_money(&g, "us.f6251.l1a", "18150");
    assert_money(&g, "us.f6251.l1b", "61690");
    assert_money(&g, "us.f6251.l2a", "18150");
    assert_money(&g, "us.f6251.l4", "79840");
    assert_money(&g, "us.f6251.l11", "0");
    assert_money(&g, "us.f1040.l24", "7028");
    assert_money(&g, "us.f1040.l34", "1472");
    assert_money(&g, "us.f1040.l35a", "1472");
}

#[test]
fn worked_example_4_mfj_se_qbi_qdcgt_medicare_niit() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-04-01")));
        g.set_value("us.spouse.dob", Value::Date(d("1984-05-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("160000")));
        g.set_value("us.w2.0.box2", Value::Money(m("32000")));
        g.set_value("us.w2.0.box3", Value::Money(m("160000")));
        g.set_value("us.w2.0.box5", Value::Money(m("160000")));
        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
        g.set_value("us.w2.1.box1", Value::Money(m("50000")));
        g.set_value("us.w2.1.box2", Value::Money(m("10000")));
        g.set_value("us.w2.1.box3", Value::Money(m("50000")));
        g.set_value("us.w2.1.box5", Value::Money(m("50000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("48000")));
        g.set_value("us.schc.0.materially_participated", Value::Bool(true));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("12000")));
        g.set_value("us.1099-div.0.box1b", Value::Money(m("12000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l8a.d", Value::Money(m("60000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("20000")));
        g.set_value("us.charity.non_itemizer_cash", Value::Money(m("1000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.schse.l4a", "44328");
    assert_money(&g, "us.schse.l12", "4324");
    assert_money(&g, "us.schse.l13", "2162");
    assert_money(&g, "us.f1040.l11b", "307838");
    assert_money(&g, "us.f8995.l11", "274638");
    assert_money(&g, "us.f8995.l15", "9168");
    assert_money(&g, "us.f1040.l15", "265470");
    assert_money(&g, "us.f1040.l16", "44229");
    assert_money(&g, "us.f8959.l18", "39");
    assert_money(&g, "us.f8960.l17", "1976");
    assert_money(&g, "us.sch2.l21", "6339");
    assert_money(&g, "us.f1040.l24", "50568");
    assert_money(&g, "us.f1040.l37", "8568");
}

#[test]
fn worked_example_5_high_income_single_amt_charity_preserved() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("540000")));
        g.set_value("us.w2.0.box2", Value::Money(m("155000")));
        g.set_value("us.w2.0.box3", Value::Money(m("184500")));
        g.set_value("us.w2.0.box5", Value::Money(m("540000")));
        g.set_value("us.amt.iso_spread", Value::Money(m("120000")));
        g.set_value("us.charity.non_itemizer_cash", Value::Money(m("1000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "540000");
    assert_money(&g, "us.f1040.l12e", "16100");
    assert_money(&g, "us.f1040.charity_non_itemizer", "1000");
    assert_money(&g, "us.f1040.l15", "522900");
    assert_money(&g, "us.f1040.l16", "151784");
    assert_money(&g, "us.f6251.l1a", "17100");
    assert_money(&g, "us.f6251.l1b", "522900");
    assert_money(&g, "us.f6251.l2a", "16100");
    assert_money(&g, "us.f6251.l4", "659000");
    assert_money(&g, "us.f6251.l5", "10600");
    assert_money(&g, "us.f6251.l6", "648400");
    assert_money(&g, "us.f6251.l11", "24878");
    assert_money(&g, "us.f8959.l18", "3060");
    assert_money(&g, "us.f1040.l24", "179722");
    assert_money(&g, "us.f1040.l37", "24722");
}

#[test]
fn worked_example_6_gig_economy_400_min_qbi_and_eitc() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1996-08-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.main_home_in_us_over_half_year", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("8500")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("2000")));
        g.set_value("us.schc.0.materially_participated", Value::Bool(true));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("3000")));
        g.set_value("us.1099-div.0.box1b", Value::Money(m("3000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l8a.d", Value::Money(m("8000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("3000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.schse.l12", "283");
    assert_money(&g, "us.schse.l13", "142");
    assert_money(&g, "us.f1040.l11b", "18358");
    assert_money(&g, "us.f8995.l15", "400");
    assert_money(&g, "us.f1040.l15", "1858");
    assert_money(&g, "us.f1040.l16", "0");
    assert_money(&g, "us.eic.credit", "90");
    assert!(has_info_containing(&g, "EITC"));
    assert_money(&g, "us.f1040.l24", "283");
    assert_money(&g, "us.f1040.l37", "193");
}

#[test]
fn day_before_birthday_and_ctc_anniversary_cutoffs() {
    // HSA age 55+: 1972-01-01 qualifies (+$1,000), 1972-01-02 does not.
    let (hsa_yes, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1972-01-01")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("self_only".into()));
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("5400")));
    });
    assert_money(&hsa_yes, "us.f8889.taxpayer.l3", "5400");
    assert_money(&hsa_yes, "us.f8889.l13", "5400");
    assert_no_blocking_diags(&hsa_yes);

    let (hsa_no, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1972-01-02")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("self_only".into()));
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("4400")));
    });
    assert_money(&hsa_no, "us.f8889.taxpayer.l3", "4400");

    // IRA age 50+: 1977-01-01 qualifies ($8,600), 1977-01-02 ($7,500).
    let (ira_yes, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1977-01-01")));
        g.set_value("us.w2.0.box1", Value::Money(m("40000")));
        g.set_value(
            "us.ira.taxpayer.traditional_contribution",
            Value::Money(m("8600")),
        );
    });
    assert_money(&ira_yes, "us.sch1.l20", "8600");
    assert_no_blocking_diags(&ira_yes);

    let (ira_no, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1977-01-02")));
        g.set_value("us.w2.0.box1", Value::Money(m("40000")));
        g.set_value(
            "us.ira.taxpayer.traditional_contribution",
            Value::Money(m("8600")),
        );
    });
    assert!(has_unsupported_containing(&ira_no, "us.ira.taxpayer"));

    // Age 65+: 1962-01-01 gets +$2,050 and $6,000 Senior, 1962-01-02 gets neither.
    let (sen_yes, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1962-01-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
    });
    assert_money(&sen_yes, "us.f1040.l12e", "18150");
    assert_money(&sen_yes, "us.sch1a.l37", "6000");

    let (sen_no, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1962-01-02")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
    });
    assert_money(&sen_no, "us.f1040.l12e", "16100");
    assert_money(&sen_no, "us.sch1a.l37", "0");
}

#[test]
fn non_itemizer_charity_mfs_amt_and_qbi_edge_cases() {
    // § 170(p) MFS allowed $1,000 when spouse does not itemize; Unsupported when spouse itemizes.
    let (mfs_ok, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("us.charity.non_itemizer_cash", Value::Money(m("1500")));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
    });
    assert_no_blocking_diags(&mfs_ok);
    assert_money(&mfs_ok, "us.f1040.charity_non_itemizer", "1000");

    let (mfs_guard, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("us.spouse.itemizes_separate", Value::Bool(true));
        g.set_value("us.charity.non_itemizer_cash", Value::Money(m("500")));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
    });
    assert!(has_unsupported_containing(
        &mfs_guard,
        "charity_non_itemizer"
    ));

    // MFS AMT 50% addback above $640,200 (up to $70,100).
    let (mfs_amt, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("700000")));
        g.set_value("us.amt.iso_spread", Value::Money(m("20000")));
    });
    // AMTI raw = 720,000 -> addback = 50% * (720,000 - 640,200) = 39,900 -> l4 = 759,900; l5 = 0.
    assert_money(&mfs_amt, "us.f6251.l4", "759900");
    assert_money(&mfs_amt, "us.f6251.l5", "0");

    // Passive Schedule C (>= $1,000) does NOT get § 199A(i) $400 min if TI limit is $0.
    let (passive_qbi, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("2000")));
    });
    assert_money(&passive_qbi, "us.f8995.l15", "0");

    // Capital loss carryover t4a-import compatibility: 2025 -> 2026 -> 2027.
    let (cap_co, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.capital_loss.prior.taxable_income",
            Value::Money(m("10000")),
        );
        g.set_value("us.capital_loss.prior.schd_l7", Value::Money(m("-5000")));
        g.set_value("us.capital_loss.prior.schd_l15", Value::Money(m("-2000")));
        g.set_value("us.capital_loss.prior.schd_l16", Value::Money(m("-7000")));
        g.set_value("us.capital_loss.prior.schd_l21", Value::Money(m("-3000")));
        g.set_value("us.w2.0.box1", Value::Money(m("20000")));
    });
    assert_money(&cap_co, "us.schd.l6", "-2000");
    assert_money(&cap_co, "us.schd.l14", "-2000");
    assert_money(&cap_co, "us.f1040.l7a", "-3000");
    // 2026 pre-floor TI = 17,000 - 16,100 = 900 -> next_carryover l8=0, l13=1000
    assert_money(&cap_co, "us.schd.ws.next_carryover.l8", "0");
    assert_money(&cap_co, "us.schd.ws.next_carryover.l13", "1000");
}

#[test]
fn all_explicit_unsupported_boundaries_emit_unsupported() {
    type BoundaryCase = (&'static str, fn(&mut Graph));
    let cases: &[BoundaryCase] = &[
        ("Schedule A noncash > $500 (Form 8283)", |g| {
            g.set_value("us.itemizes_deductions", Value::Bool(true));
            g.set_value("us.scha.charity_noncash", Value::Money(m("600")));
        }),
        ("Schedule A casualty loss (Form 4684)", |g| {
            g.set_value("us.scha.casualty_loss", Value::Money(m("2000")));
        }),
        ("Form 2441 Worksheet A prior-year expenses", |g| {
            g.set_value(
                "us.f2441.prior_year_expenses_paid_2026",
                Value::Money(m("500")),
            );
        }),
        ("Form 8863 recapture", |g| {
            g.set_value("us.f8863.has_recapture", Value::Bool(true));
        }),
        ("Undated standard mileage", |g| {
            g.set_value(
                "us.schc.0.exp.car_and_truck_standard_miles",
                Value::Money(m("500")),
            );
        }),
        ("Form 4562 § 168(n) Qualified Production Property", |g| {
            g.set_value("us.f4562.schc.0.gds.l19k.amount", Value::Money(m("2500")));
        }),
        ("Schedule E personal use days > 0", |g| {
            g.set_value("us.rental.property.0.property_type", Value::Integer(1));
            g.set_value("us.rental.property.0.personal_use_days", Value::Integer(10));
        }),
        ("Form 2210 / l38", |g| {
            g.set_value("us.f1040.l38_input", Value::Money(m("75")));
        }),
        ("Form 8283", |g| {
            g.set_value("us.f8283.l1", Value::Money(m("1000")));
        }),
        ("Form 8995-A Schedule B aggregation", |g| {
            g.set_value("us.f8995a.uses_aggregation", Value::Bool(true));
        }),
        ("Kiddie Tax Form 8615 missing parent info", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("2012-05-01")));
            g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
            g.set_value("us.1099-int.0.box1", Value::Money(m("4000")));
        }),
        ("Form 2555 combined with QDCG FEITW", |g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("150000")));
            g.set_value("us.f2555.l19", Value::Money(m("100000")));
            g.set_value("us.1099-div.0.box1a", Value::Money(m("1000")));
            g.set_value("us.1099-div.0.box1b", Value::Money(m("1000")));
        }),
        ("Schedule J", |g| {
            g.set_value("us.schj.filed", Value::Bool(true));
        }),
        ("Form 4972", |g| {
            g.set_value("us.f4972.tax", Value::Money(m("500")));
        }),
        ("Clean energy § 25D", |g| {
            g.set_value("us.f5695.residential_clean_energy", Value::Money(m("3000")));
        }),
        ("Clean energy § 30D", |g| {
            g.set_value("us.f8936.clean_vehicle_credit", Value::Money(m("7500")));
        }),
        ("Clean energy § 30C", |g| {
            g.set_value(
                "us.f8911.alternative_fuel_refueling",
                Value::Money(m("1000")),
            );
        }),
    ];

    for (name, setup) in cases {
        let (g, _) = eval_graph(setup);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported diagnostic for boundary: {name}, got {:?}",
            g.get_diagnostics()
        );
    }

    // Verify interview catalog includes Phase-2 forms and omits still-unsupported Form 8283
    let (_, reg) = eval_graph(|_| {});
    for required_prefix in [
        "us.charity.non_itemizer_cash",
        "us.scha.medical_miles_h1",
        "us.dcare.expenses_paid_2026",
        "us.edu.student.0.qee_paid_2026",
        "us.rental.property.0.l13a",
        "us.schc.0.vehicle.0.miles_h1",
    ] {
        assert!(
            reg.questions().iter().any(|q| q.fact == required_prefix),
            "expected question {required_prefix} in 2026 interview catalog"
        );
    }
    assert!(
        !reg.questions()
            .iter()
            .any(|q| q.fact.starts_with("us.f8283.")),
        "unexpected unsupported form question prefix us.f8283. in 2026 interview"
    );
}

#[test]
fn tips_car_loan_excess_ss_ftc_and_schd_special_rates() {
    // Schedule 1-A TP tips ($10,000), car loan interest ($3,000), 2 jobs excess SS (> $11,439), direct FTC ($250), and Sch D 28%/25% gains.
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-05")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("110000")));
        g.set_value("us.w2.0.box3", Value::Money(m("110000")));
        g.set_value("us.w2.0.box4", Value::Money(m("6820")));
        g.set_value("us.w2.0.box12a.code", Value::Enum("TP".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("10000")));
        g.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(m("90000")));
        g.set_value("us.w2.1.box3", Value::Money(m("90000")));
        g.set_value("us.w2.1.box4", Value::Money(m("5580")));
        g.set_value("us.car_loan.vin", Value::Text("1HGCM82633A004352".into()));
        g.set_value("us.car_loan.us_final_assembly", Value::Bool(true));
        g.set_value("us.car_loan.originated_after_2024", Value::Bool(true));
        g.set_value("us.car_loan.first_personal_use", Value::Bool(true));
        g.set_value("us.car_loan.under_14000_lbs", Value::Bool(true));
        g.set_value("us.car_loan.interest_paid", Value::Money(m("3000")));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("5000")));
        g.set_value("us.1099-div.0.box2a", Value::Money(m("4000")));
        g.set_value("us.1099-div.0.box2b", Value::Money(m("1000")));
        g.set_value("us.1099-div.0.box2d", Value::Money(m("1000")));
        g.set_value("us.1099-div.0.box7", Value::Money(m("250")));
    });
    assert_no_blocking_diags(&g);
    // AGI = 200k + 5k div + 4k CGD = 209,000.
    assert_money(&g, "us.f1040.l11b", "209000");
    // Tips: excess over 150k = 59k -> 59 steps * $100 = $5,900 -> 10,000 - 5,900 = $4,100.
    assert_money(&g, "us.sch1a.l13", "4100");
    // Car loan: excess over 100k = 109k -> 109 steps * $200 = $21,800 -> $0.
    assert_money(&g, "us.sch1a.l30", "0");
    // Excess SS: 6,820 + 5,580 = 12,400 - 11,439 = 961.
    assert_money(&g, "us.sch3.l11", "961");
    // Direct FTC <= $300 = $250.
    assert_money(&g, "us.sch3.l1", "250");
    // Special-rate Schedule D Tax Worksheet used because box2b/box2d > 0.
    assert_eq!(
        g.get_value("us.tax_calc.method").as_str(),
        Some("schd_tax_ws")
    );
}

#[test]
fn w2_overflow_box12_items_compute_in_ty2026_without_double_counting() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("85000")));
        g.set_value("us.w2.0.box12a.code", Value::Enum("C".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("200")));
        g.set_value("us.w2.0.box12b.code", Value::Enum("D".into()));
        g.set_value("us.w2.0.box12b.amount", Value::Money(m("2000")));
        g.set_value("us.w2.0.box12c.code", Value::Enum("DD".into()));
        g.set_value("us.w2.0.box12c.amount", Value::Money(m("11000")));
        g.set_value("us.w2.0.box12d.code", Value::Enum("Q".into()));
        g.set_value("us.w2.0.box12d.amount", Value::Money(m("1500")));
        // Overflow items 5..8 using dynamic us.w2.0.box12.<n>.* paths
        g.set_value("us.w2.0.box12.4.code", Value::Enum("TP".into()));
        g.set_value("us.w2.0.box12.4.amount", Value::Money(m("4000")));
        g.set_value("us.w2.0.box12.5.code", Value::Enum("TT".into()));
        g.set_value("us.w2.0.box12.5.amount", Value::Money(m("2500")));
        g.set_value("us.w2.0.box12.6.code", Value::Enum("W".into()));
        g.set_value("us.w2.0.box12.6.amount", Value::Money(m("3300")));
        g.set_value("us.w2.0.box12.7.code", Value::Enum("AA".into()));
        g.set_value("us.w2.0.box12.7.amount", Value::Money(m("1000")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("self_only".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.documents.elective_deferrals", "3000");
    assert_money(&g, "us.documents.w2_qualified_tips", "4000");
    assert_money(&g, "us.documents.w2_qualified_overtime", "2500");
    assert_money(&g, "us.f8889.taxpayer.l9", "3300");
    assert_money(&g, "us.sch1a.l13", "4000");
    assert_money(&g, "us.sch1a.l21", "2500");
}

#[test]
fn div_1099_box2c_zero_is_clean_and_positive_is_unsupported_in_ty2026() {
    // Explicit $0.00 in 1099-DIV box 2c (common on brokerage consolidated statements) must NOT
    // trigger an Unsupported diagnostic or force Schedule D.
    let (g_zero, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.1099-div.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("4000")));
        g.set_value("us.1099-div.0.box1b", Value::Money(m("3000")));
        g.set_value("us.1099-div.0.box2a", Value::Money(m("0")));
        g.set_value("us.1099-div.0.box2b", Value::Money(m("0")));
        g.set_value("us.1099-div.0.box2c", Value::Money(m("0")));
        g.set_value("us.1099-div.0.box2d", Value::Money(m("0")));
    });
    assert_no_blocking_diags(&g_zero);
    assert_eq!(
        g_zero.get_value("us.capital.schedule_required").as_bool(),
        Some(false)
    );
    assert_eq!(
        g_zero.get_value("us.capital.distribution_review").as_bool(),
        Some(true)
    );

    // Positive Section 1202 gain in box 2c requires Schedule D and emits Unsupported on box2c.
    let (g_pos, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.1099-div.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("4000")));
        g.set_value("us.1099-div.0.box2a", Value::Money(m("500")));
        g.set_value("us.1099-div.0.box2c", Value::Money(m("250")));
    });
    assert_eq!(
        g_pos.get_value("us.capital.schedule_required").as_bool(),
        Some(true)
    );
    assert_eq!(
        g_pos.get_value("us.capital.distribution_review").as_bool(),
        Some(false)
    );
    assert!(g_pos.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && diag.ids.iter().any(|id| id == "us.1099-div.0.box2c")
    }));

    // Negative box 2c emits a blocking diagnostic.
    let (g_neg, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.1099-div.0.box2a", Value::Money(m("100")));
        g.set_value("us.1099-div.0.box2c", Value::Money(m("-10")));
    });
    assert!(
        g_neg
            .get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Unsupported | Severity::Error))
    );
}

#[test]
fn ty2026_w2_code_v_and_5498sa_hsa_pass_while_archer_and_ma_msa_emit_unsupported() {
    let (g_ok, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.w2.0.box2", Value::Money(m("15000")));
        g.set_value("us.w2.0.box12a.code", Value::Enum("V".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("2500")));
        g.set_value("us.5498-sa.0.box2", Value::Money(m("4300")));
        g.set_value("us.5498-sa.0.box5", Value::Money(m("12500")));
        g.set_value("us.5498-sa.0.box6.hsa", Value::Bool(true));
    });
    assert!(
        !g_ok
            .get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Unsupported | Severity::Error)),
        "expected clean TY2026 return with W-2 Code V and 5498-SA HSA: {:?}",
        g_ok.get_diagnostics()
    );

    for box6_field in ["us.5498-sa.0.box6.archer_msa", "us.5498-sa.0.box6.ma_msa"] {
        let (g_bad, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1988-04-12")));
            g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
            g.set_value("us.eic.opt_out", Value::Bool(true));
            g.set_value("us.5498-sa.0.box2", Value::Money(m("500")));
            g.set_value(box6_field, Value::Bool(true));
        });
        assert!(
            g_bad.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == box6_field)
            }),
            "expected Unsupported for {box6_field}: {:?}",
            g_bad.get_diagnostics()
        );
    }
}
