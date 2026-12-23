//! Integration tests for New York Form IT-201 — TY2026 (`t4a-ny-2026`).
//!
//! Verifies all 5 Worked Examples, Chapter 59 2026 rate reductions, Worksheets 1-16,
//! Info diagnostics, MCTMT $150,000 gate, and every Unsupported boundary in
//! `research/specs/2026/ny/it201-core.md`.

use t4a_graph::{Graph, Severity, Value};
use t4a_model::{InterviewRegistry, ResidencyKind};
use t4a_money::Money;
use t4a_ny_2026::NewYork2026;
use t4a_state::{StateModule, StateTaxRegime};

fn d(dollars: i64) -> Value {
    Value::Money(Money::from_dollars(dollars))
}

fn eval_ny(status: &str, facts: &[(&str, Value)]) -> Graph {
    let mut g = Graph::new();
    NewYork2026.register_rules(&mut g).unwrap();
    g.set_value("us.filing_status", Value::Text(status.into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.deduction_choice", Value::Text("standard".into()));
    g.set_value("ny.sales_use_tax", d(0));
    for (id, v) in facts {
        g.set_value(*id, v.clone());
    }
    g.recompute_all();
    g
}

fn dollars(g: &Graph, id: &str) -> Money {
    g.get_value(id)
        .as_money()
        .unwrap_or_else(|| panic!("expected Money at `{id}`, got {:?}", g.get_value(id)))
}

fn assert_no_blocking_diags(g: &Graph) {
    let blocking: Vec<_> = g
        .get_diagnostics()
        .into_iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(
        blocking.is_empty(),
        "unexpected Error/Unsupported diagnostics: {blocking:?}"
    );
}

#[test]
fn state_module_metadata_summary_cover_and_interview() {
    let m = NewYork2026;
    let meta = m.metadata();
    assert_eq!(meta.code, "ny");
    assert_eq!(meta.display_name, "New York");
    assert_eq!(meta.tax_year, 2026);
    assert_eq!(meta.regime, StateTaxRegime::Progressive);
    assert_eq!(meta.primary_form, "ny.it201");
    assert_eq!(
        meta.supported_residencies,
        vec![
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    );
    let form_ids: Vec<&str> = meta.forms.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        form_ids,
        vec![
            "ny.it201",
            "ny.it196",
            "ny.it225",
            "ny.it213",
            "ny.it215",
            "ny.it112r",
            "ny.it201att",
            "ny.it203",
            "ny.it203b",
            "ny.it203att",
            "ny.it360_1",
            "ny.y203",
        ]
    );

    let summary = m.summary_config();
    assert_eq!(
        summary.total_tax_line.as_deref(),
        Some("ny.summary.total_tax")
    );
    assert_eq!(
        summary.refund_or_owed_line.as_deref(),
        Some("ny.summary.refund_or_owed")
    );
    assert_eq!(summary.agi_line.as_deref(), Some("ny.summary.agi"));

    let g = eval_ny("single", &[("us.f1040.l11b", d(50_000))]);
    assert_eq!(m.form_required("it201", &g), Some(false));
    let cover = m.export_cover(&g).expect("placeholder cover expected");
    assert!(
        cover
            .mailing_address
            .iter()
            .any(|l| l.contains("STATE PROCESSING CENTER"))
    );
    assert!(cover.attachments.iter().any(|l| l.contains("disabled")));

    let mut reg = InterviewRegistry::new();
    m.register_interview(&mut reg);
    assert!(reg.questions().iter().any(|q| q.fact == "ny.residency"));
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ny.nyc.full_year_resident")
    );
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ny.yonkers.full_year_resident")
    );
}

#[test]
fn worked_example_1_single_outside_nyc_rate_reduction_treasury_529() {
    let g = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(62_000)),
            ("us.f1040.l2b", d(1_200)),
            ("us.f1040.l11b", d(63_200)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(3_000)),
            ("us.1099-int.0.box3", d(500)),
            ("ny.nys_529_contributions", d(3_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        g.get_diagnostics().iter().any(
            |diag| diag.severity == Severity::Info && diag.ids.contains(&"ny.it201.l39".into())
        ),
        "expected Info diagnostic for taxable income < $65,000"
    );

    for (id, expected) in [
        ("ny.it201.l19", 63_200),
        ("ny.it201.l28", 500),
        ("ny.it201.l30", 3_000),
        ("ny.it201.l32", 3_500),
        ("ny.it201.l33", 59_700),
        ("ny.it201.l34", 8_000),
        ("ny.it201.l38", 51_700),
        ("ny.it201.l39", 2_627),
        ("ny.it201.l46", 2_627),
        ("ny.it201.l61", 2_627),
        ("ny.it201.l62", 2_627),
        ("ny.it201.l72", 3_000),
        ("ny.it201.l76", 3_000),
        ("ny.it201.l78b", 373),
        ("ny.summary.agi", 59_700),
        ("ny.summary.total_tax", 2_627),
        ("ny.summary.refund_or_owed", 373),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_2_mfj_retirees_ss_pension_and_ws2_recapture() {
    let g = eval_ny(
        "mfj",
        &[
            ("us.dependents.count", Value::Integer(1)),
            ("us.f1040.l1z", d(175_000)),
            ("us.f1040.l4b", d(15_000)),
            ("us.f1040.l5b", d(30_000)),
            ("us.f1040.l6b", d(25_500)),
            ("us.f1040.l11b", d(245_500)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(9_000)),
            ("ny.pension_exclusion_taxpayer", d(30_000)),
            ("ny.pension_exclusion_spouse", d(15_000)),
        ],
    );
    assert_no_blocking_diags(&g);

    for (id, expected) in [
        ("ny.it201.l19", 245_500),
        ("ny.it201.l27", 25_500),
        ("ny.it201.l29", 35_000),
        ("ny.it201.l32", 60_500),
        ("ny.it201.l33", 185_000),
        ("ny.it201.l34", 16_050),
        ("ny.it201.l35", 168_950),
        ("ny.it201.l36", 1_000),
        ("ny.it201.l38", 167_950),
        ("ny.it201.l39", 9_480),
        ("ny.it201.l62", 9_480),
        ("ny.it201.l72", 9_000),
        ("ny.it201.l80", 480),
        ("ny.summary.refund_or_owed", -480),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_3_low_income_single_muni_bond_and_household_credit() {
    let g = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(24_000)),
            ("us.f1040.l11b", d(24_000)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(500)),
            ("ny.bond_interest_non_ny", d(1_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        g.get_diagnostics().iter().any(
            |diag| diag.severity == Severity::Info && diag.ids.contains(&"ny.it201.l39".into())
        )
    );
    assert!(
        g.get_diagnostics().iter().any(
            |diag| diag.severity == Severity::Info && diag.ids.contains(&"ny.it201.l40".into())
        )
    );

    for (id, expected) in [
        ("ny.it201.l19", 24_000),
        ("ny.it201.l20", 1_000),
        ("ny.it201.l33", 25_000),
        ("ny.it201.l34", 8_000),
        ("ny.it201.l38", 17_000),
        ("ny.it201.l39", 753),
        ("ny.it201.l40", 40),
        ("ny.it201.l44", 713),
        ("ny.it201.l46", 713),
        ("ny.it201.l62", 713),
        ("ny.it201.l72", 500),
        ("ny.it201.l80", 213),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_4_full_year_nyc_mfj_ws1_and_school_tax_credits() {
    let g = eval_ny(
        "mfj",
        &[
            ("ny.nyc.full_year_resident", Value::Bool(true)),
            ("us.dependents.count", Value::Integer(1)),
            ("us.f1040.l1z", d(135_000)),
            ("us.f1040.l4b", d(10_000)),
            ("us.f1040.l11b", d(145_000)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(6_200)),
            ("us.w2.0.box19", d(4_300)),
            ("us.w2.0.box20", Value::Text("NYC".into())),
            ("us.w2.0.box14a.code", Value::Text("414(h)".into())),
            ("us.w2.0.box14a.amount", d(4_000)),
        ],
    );
    assert_no_blocking_diags(&g);

    for (id, expected) in [
        ("ny.it201.l19", 145_000),
        ("ny.it201.l21", 4_000),
        ("ny.it201.l33", 149_000),
        ("ny.it201.l34", 16_050),
        ("ny.it201.l36", 1_000),
        ("ny.it201.l38", 131_950),
        ("ny.it201.l47", 131_950),
        ("ny.it201.l39", 7_068),
        ("ny.it201.l46", 7_068),
        ("ny.it201.l47a", 4_890),
        ("ny.it201.l58", 4_890),
        ("ny.it201.l61", 11_958),
        ("ny.it201.l62", 11_958),
        ("ny.it201.l69", 125),
        ("ny.it201.l69a", 289),
        ("ny.it201.l72", 6_200),
        ("ny.it201.l73", 4_300),
        ("ny.it201.l76", 10_914),
        ("ny.it201.l80", 1_044),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_5_full_year_yonkers_obbba_ignored_surcharge_and_use_tax() {
    let g = eval_ny(
        "single",
        &[
            ("ny.yonkers.full_year_resident", Value::Bool(true)),
            ("us.f1040.l1z", d(95_000)),
            ("us.f1040.l11b", d(95_000)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(4_200)),
            ("us.w2.0.box19", d(750)),
            ("us.w2.0.box20", Value::Text("YONKERS".into())),
            ("us.sch1a.l21", d(5_000)),
            ("us.sch1a.l38", d(5_000)),
            ("us.f1040.charity_non_itemizer", d(1_000)),
            ("us.f1040.l13a", d(400)),
            ("ny.sales_use_tax", d(25)),
        ],
    );
    assert_no_blocking_diags(&g);

    for (id, expected) in [
        ("ny.it201.l19", 95_000),
        ("ny.it201.l33", 95_000),
        ("ny.it201.l34", 8_000),
        ("ny.it201.l38", 87_000),
        ("ny.it201.l39", 4_566),
        ("ny.it201.l46", 4_566),
        ("ny.it201.l55", 765),
        ("ny.it201.l58", 765),
        ("ny.it201.l59", 25),
        ("ny.it201.l61", 5_356),
        ("ny.it201.l62", 5_356),
        ("ny.it201.l72", 4_200),
        ("ny.it201.l74", 750),
        ("ny.it201.l76", 4_950),
        ("ny.it201.l80", 406),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn standard_deduction_variants_and_mctmt_150k_gate() {
    let dep = eval_ny(
        "single",
        &[
            ("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true)),
            ("us.f1040.l11b", d(10_000)),
        ],
    );
    assert_no_blocking_diags(&dep);
    assert_eq!(dollars(&dep, "ny.it201.l34"), Money::from_dollars(3_100));
    assert_eq!(dollars(&dep, "ny.it201.l40"), Money::ZERO);

    let hoh = eval_ny("hoh", &[("us.f1040.l11b", d(50_000))]);
    assert_no_blocking_diags(&hoh);
    assert_eq!(dollars(&hoh, "ny.it201.l34"), Money::from_dollars(11_200));

    // MCTMT <= $150,000 is $0; > $150,000 computes Zone 1 (0.60%) and Zone 2 (0.34%).
    let under_mctmt = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(140_000)),
            ("ny.mctmt.zone1_net_earnings", d(150_000)),
        ],
    );
    assert_no_blocking_diags(&under_mctmt);
    assert_eq!(dollars(&under_mctmt, "ny.it201.l54a"), Money::ZERO);
    assert_eq!(dollars(&under_mctmt, "ny.it201.l54e"), Money::ZERO);

    let over_mctmt = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(200_000)),
            ("ny.mctmt.zone1_net_earnings", d(200_000)),
        ],
    );
    assert_no_blocking_diags(&over_mctmt);
    assert_eq!(
        dollars(&over_mctmt, "ny.it201.l54a"),
        Money::from_dollars(200_000)
    );
    assert_eq!(
        dollars(&over_mctmt, "ny.it201.l54c"),
        Money::from_dollars(1_200)
    );
    assert_eq!(
        dollars(&over_mctmt, "ny.it201.l54e"),
        Money::from_dollars(1_200)
    );
}

#[test]
fn unsupported_boundaries_emit_explicit_diagnostics() {
    let cases: Vec<(&str, Vec<(&str, Value)>)> = vec![
        (
            "single",
            vec![
                ("ny.deduction_choice", Value::Text("itemized".into())),
                ("us.f1040.l11b", d(360_000)),
                ("us.scha.l5b", d(15_000)),
            ],
        ),
        ("single", vec![("ny.it196.l48", d(1_000))]),
        ("single", vec![("ny.it196.home_equity_interest", d(2_000))]),
        ("single", vec![("us.f4562.direct.l14d", d(10_000))]),
        (
            "single",
            vec![("ny.filing_status", Value::Text("mfj".into()))],
        ),
        (
            "mfj",
            vec![(
                "ny.item_a_joint_exception",
                Value::Text("one_spouse_nonresident".into()),
            )],
        ),
        (
            "single",
            vec![("ny.special_condition_code_1", Value::Text("C7".into()))],
        ),
        ("single", vec![("ny.other_additions_it225", d(100))]),
        ("single", vec![("ny.other_subtractions_it225", d(100))]),
        ("single", vec![("ny.child_care_credit_it216", d(200))]),
        ("single", vec![("ny.noncustodial_eic_it209", d(150))]),
        (
            "single",
            vec![("ny.real_property_tax_credit_it214", d(100))],
        ),
        ("single", vec![("ny.college_tuition_credit_it272", d(400))]),
        ("single", vec![("ny.voluntary_contributions_it227", d(20))]),
        ("single", vec![("ny.refund.apply_to_529", d(50))]),
        ("single", vec![("ny.estimated_tax_penalty_it2105_9", d(25))]),
        ("single", vec![("ny.other_penalties_and_interest", d(15))]),
        ("single", vec![("us.w2.0.box17", d(500))]), // missing box15 state code
    ];

    for (idx, (status, facts)) in cases.into_iter().enumerate() {
        let mut all_facts = vec![("us.f1040.l11b", d(50_000))];
        all_facts.extend(facts);
        let g = eval_ny(status, &all_facts);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported),
            "case #{idx} ({status}) should emit Unsupported"
        );
    }
}

#[test]
fn phase2_example_1_it196_salt_addback_and_it225_modifications() {
    let g = eval_ny(
        "mfj",
        &[
            ("us.f1040.l11b", d(150_000)),
            ("ny.deduction_choice", Value::Text("itemized".into())),
            ("us.scha.l5a", d(18_000)),
            ("us.scha.l5b", d(12_000)),
            ("us.scha.l8a", d(16_000)),
            ("us.scha.l11", d(3_000)),
            ("ny.it225.add.0.code", Value::Text("A-201".into())),
            ("ny.it225.add.0.amount", d(4_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.message.contains("IT-196"))
    );
    assert_eq!(dollars(&g, "ny.it201.l23"), Money::from_dollars(4_000));
    assert_eq!(dollars(&g, "ny.it201.l33"), Money::from_dollars(154_000));
    assert_eq!(dollars(&g, "ny.it196.l40"), Money::from_dollars(49_000));
    assert_eq!(dollars(&g, "ny.it196.l41"), Money::from_dollars(18_000));
    assert_eq!(dollars(&g, "ny.it196.l45"), Money::from_dollars(31_000));
    assert_eq!(dollars(&g, "ny.it196.l46"), Money::ZERO);
    assert_eq!(dollars(&g, "ny.it196.l49"), Money::from_dollars(31_000));
    assert_eq!(dollars(&g, "ny.it201.l34"), Money::from_dollars(31_000));

    // IT-225 dedicated-line exclusion A-113 must emit Error
    let g_excl = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(80_000)),
            ("ny.it225.add.0.code", Value::Text("A-113".into())),
            ("ny.it225.add.0.amount", d(1_000)),
        ],
    );
    assert!(
        g_excl
            .get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Error && diag.message.contains("A-113"))
    );
}

#[test]
fn phase2_example_2_millionaire_caps_and_charity_floor_decoupling() {
    // Tier 1: MFJ NYAGI = $2,500,000 -> 50% of charitable contributions ($60,000 * 50% = $30,000)
    // Also tests decoupling from federal 0.5% AGI charity floor ($12,500) without Pease Unsupported
    let g1 = eval_ny(
        "mfj",
        &[
            ("us.f1040.l11b", d(2_500_000)),
            ("ny.deduction_choice", Value::Text("itemized".into())),
            ("us.scha.l5a", d(120_000)),
            ("us.scha.l5b", d(40_000)),
            ("us.scha.l8a", d(25_000)),
            ("us.scha.ws.charity.l13", d(60_000)),
            ("us.scha.ws.charity.floor", d(12_500)),
            ("us.scha.l11", d(47_500)),
        ],
    );
    assert_no_blocking_diags(&g1);
    assert_eq!(dollars(&g1, "ny.it196.l16"), Money::from_dollars(60_000));
    assert_eq!(dollars(&g1, "ny.it196.l47"), Money::from_dollars(30_000));
    assert_eq!(dollars(&g1, "ny.it201.l34"), Money::from_dollars(30_000));
    assert!(
        g1.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.message.contains("0.5%"))
    );

    // Tier 2: Single NYAGI = $12,000,000 (> $10M) -> 25% of charitable contributions ($400k * 25% = $100k)
    let g2 = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(12_000_000)),
            ("ny.deduction_choice", Value::Text("itemized".into())),
            ("us.scha.l5b", d(80_000)),
            ("us.scha.l11", d(400_000)),
        ],
    );
    assert_no_blocking_diags(&g2);
    assert_eq!(dollars(&g2, "ny.it196.l47"), Money::from_dollars(100_000));
    assert_eq!(dollars(&g2, "ny.it201.l34"), Money::from_dollars(100_000));
}

#[test]
fn phase2_example_3_nyc_it213_and_it215() {
    let g = eval_ny(
        "mfj",
        &[
            ("us.f1040.l11b", d(28_000)),
            ("ny.nyc.full_year_resident", Value::Bool(true)),
            ("ny.it201.item_h.count", Value::Integer(2)),
            ("ny.it213.child.0.age_dec31", Value::Integer(2)),
            ("ny.it213.child.1.age_dec31", Value::Integer(10)),
            ("us.f1040.l27a", d(5_900)),
        ],
    );
    assert_no_blocking_diags(&g);
    // IT-213: 1 under age 4 ($1,000) + 1 age 4-16 ($500) = $1,500
    assert_eq!(dollars(&g, "ny.it213.l2"), Money::from_dollars(1_000));
    assert_eq!(dollars(&g, "ny.it213.l4"), Money::from_dollars(500));
    assert_eq!(dollars(&g, "ny.it213.l9"), Money::from_dollars(1_500));
    assert_eq!(dollars(&g, "ny.it201.l63"), Money::from_dollars(1_500));

    // IT-215: tentative NYS EIC = 30% * $5,900 = $1,770 minus min(tax l39, household credit l40)
    let l39 = dollars(&g, "ny.it201.l39");
    let l40 = dollars(&g, "ny.it201.l40");
    let expected_nys_eic = Money::from_dollars(1_770) - l39.min(l40);
    assert_eq!(dollars(&g, "ny.it215.l16"), expected_nys_eic);
    assert_eq!(dollars(&g, "ny.it201.l65"), expected_nys_eic);
    // NYC EIC at $28,000 NYAGI -> 15% * $5,900 = $885
    assert_eq!(dollars(&g, "ny.it215.l27"), Money::from_dollars(885));
    assert_eq!(dollars(&g, "ny.it201.l70"), Money::from_dollars(885));
}

#[test]
fn phase2_examples_4a_4b_it215_investment_cap_and_it225_obbba() {
    // 4A: $12,000 investment income <= TY2026 $12,200 cap -> eligible
    let g4a = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(15_000)),
            ("us.eic.investment_income", d(12_000)),
            ("us.f1040.l27a", d(400)),
        ],
    );
    assert_no_blocking_diags(&g4a);
    assert_eq!(g4a.get_value("ny.it215.l2"), &Value::Bool(false));
    assert!(dollars(&g4a, "ny.it215.l16") > Money::ZERO);

    // 4B: $12,250 investment income > TY2026 $12,200 cap -> $0 + Info
    let g4b = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(15_000)),
            ("us.eic.investment_income", d(12_250)),
            ("us.f1040.l27a", d(400)),
        ],
    );
    assert_no_blocking_diags(&g4b);
    assert_eq!(g4b.get_value("ny.it215.l2"), &Value::Bool(true));
    assert_eq!(dollars(&g4b, "ny.it215.l16"), Money::ZERO);
    assert_eq!(dollars(&g4b, "ny.it215.l27"), Money::ZERO);
    assert!(
        g4b.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.message.contains("12,200"))
    );

    // IT-225 OBBBA N-26-1 codes: A-209 satisfies us.f4562.direct.l14d § 168(n), plus A-225/S-213/S-221/S-222
    let g_obbba = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(200_000)),
            ("us.f4562.direct.l14d", d(50_000)),
            ("ny.it225.add.0.code", Value::Text("A-209".into())),
            ("ny.it225.add.0.amount", d(50_000)),
            ("ny.it225.add.1.code", Value::Text("A-225".into())),
            ("ny.it225.add.1.amount", d(12_000)),
            ("ny.it225.sub.0.code", Value::Text("S-213".into())),
            ("ny.it225.sub.0.amount", d(4_000)),
            ("ny.it225.sub.1.code", Value::Text("S-221".into())),
            ("ny.it225.sub.1.amount", d(2_000)),
            ("ny.it225.sub.2.code", Value::Text("S-222".into())),
            ("ny.it225.sub.2.amount", d(1_500)),
        ],
    );
    assert_no_blocking_diags(&g_obbba);
    assert_eq!(
        dollars(&g_obbba, "ny.it201.l23"),
        Money::from_dollars(62_000)
    );
    assert_eq!(
        dollars(&g_obbba, "ny.it201.l31"),
        Money::from_dollars(7_500)
    );
    assert_eq!(
        dollars(&g_obbba, "ny.it201.l33"),
        Money::from_dollars(254_500)
    );
}

#[test]
fn phase2_it196_mortgage_mfs_mandatory_and_line46_adjustment() {
    // MFS with spouse itemizing forces NY itemized even when ny.deduction_choice = "standard" and < $8,000
    // Also exercises MFS $500k/$50k home-equity proration, 2% misc floor, 100% wagering, and Line 46 phase-in
    let g = eval_ny(
        "mfs",
        &[
            ("us.f1040.l11b", d(125_000)),
            ("ny.deduction_choice", Value::Text("standard".into())),
            ("ny.mfs_spouse_itemizes", Value::Bool(true)),
            ("us.scha.ws.mortgage.l2", d(450_000)),
            ("us.scha.ws.mortgage.l13", d(18_000)),
            ("ny.it196.home_equity_average", d(60_000)),
            ("ny.it196.home_equity_interest", d(3_000)),
            ("us.scha.gambling_winnings", d(1_000)),
            ("us.scha.gambling_losses", d(1_000)),
            ("us.scha.l17a", d(900)),
            ("ny.it196.l21", d(5_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    // MFS limits: ($450k + $50k) / ($450k + $60k) = 500/510 = 0.980 * $21,000 = $20,580
    assert_eq!(dollars(&g, "ny.it196.l10"), Money::from_dollars(20_580));
    // 2% floor on $125,000 = $2,500 -> $5,000 - $2,500 = $2,500
    assert_eq!(dollars(&g, "ny.it196.l28"), Money::from_dollars(2_500));
    // Wagering 100% = $1,000
    assert_eq!(dollars(&g, "ny.it196.l29"), Money::from_dollars(1_000));
    // Line 45 = $20,580 + $2,500 + $1,000 = $24,080
    assert_eq!(dollars(&g, "ny.it196.l45"), Money::from_dollars(24_080));
    // Line 46 at $125,000 MFS (base $100k, window $50k => factor 0.5 * 25% = 12.5%):
    // round_dollars($24,080 * 25%) = $6,020; round_dollars($6,020 * 0.5) = $3,010
    assert_eq!(dollars(&g, "ny.it196.l46"), Money::from_dollars(3_010));
    assert_eq!(dollars(&g, "ny.it196.l49"), Money::from_dollars(21_070));
    assert_eq!(dollars(&g, "ny.it201.l34"), Money::from_dollars(21_070));
}

#[test]
fn phase3_it112r_resident_credit_and_it112c_unsupported() {
    let g = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(100_000)),
            ("us.f1040.l11b", d(100_000)),
            ("ny.it112r.required", Value::Bool(true)),
            ("ny.it112r.other_state", Value::Text("CA".into())),
            ("ny.it112r.col_b.l1", d(40_000)),
            ("ny.it112r.tax_paid_taxpayer", d(2_500)),
        ],
    );
    assert_no_blocking_diags(&g);
    let credit = dollars(&g, "ny.it112r.l34");
    assert!(credit > Money::ZERO);
    assert_eq!(dollars(&g, "ny.it201.l41"), credit);
    assert_eq!(
        dollars(&g, "ny.it201.l44"),
        (dollars(&g, "ny.it201.l39") - credit).non_negative()
    );
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info
                && diag.ids.contains(&"ny.it112r.l34".into()))
    );

    let g_can = eval_ny(
        "single",
        &[
            ("us.f1040.l11b", d(100_000)),
            ("ny.it112c.claimed", Value::Bool(true)),
        ],
    );
    assert!(
        g_can
            .get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported)
    );
}

#[test]
fn phase3_it203_nonresident_allocation_and_summary_switching() {
    let g = eval_ny(
        "single",
        &[
            ("ny.residency", Value::Text("nonresident".into())),
            ("ny.it203b.required", Value::Bool(true)),
            ("us.f1040.l1z", d(100_000)),
            ("us.f1040.l11b", d(100_000)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box17", d(3_000)),
            ("ny.it203b.sch_a.1.l1a", Value::Integer(365)),
            ("ny.it203b.sch_a.1.l1b", Value::Integer(104)),
            ("ny.it203b.sch_a.1.l1c", Value::Integer(10)),
            ("ny.it203b.sch_a.1.l1e", Value::Integer(11)),
            ("ny.it203b.sch_a.1.l1i", Value::Integer(96)),
            ("ny.it203b.sch_a.1.l1o", d(100_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("ny.it203.active"), &Value::Bool(true));
    assert_eq!(
        dollars(&g, "ny.it203b.sch_a.1.l1p"),
        Money::from_dollars(60_000)
    );
    assert_eq!(dollars(&g, "ny.it203.l1.nys"), Money::from_dollars(60_000));
    assert_eq!(dollars(&g, "ny.it203.l31.nys"), Money::from_dollars(60_000));
    assert_eq!(dollars(&g, "ny.summary.agi"), Money::from_dollars(60_000));
    assert_eq!(
        dollars(&g, "ny.summary.total_tax"),
        dollars(&g, "ny.it203.l58")
    );
    assert_eq!(
        dollars(&g, "ny.summary.refund_or_owed"),
        dollars(&g, "ny.it203.refund_or_owed")
    );
    assert!(dollars(&g, "ny.it203.l46") > Money::ZERO);
    assert!(g.get_diagnostics().iter().any(
        |diag| diag.severity == Severity::Info && diag.ids.contains(&"ny.it203.active".into())
    ));
}

#[test]
fn phase3_it360_1_part_year_nyc_and_yonkers() {
    let g_nyc = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(120_000)),
            ("us.f1040.l11b", d(120_000)),
            ("ny.nyc_resident", Value::Text("part_year".into())),
            ("ny.nyc.months_lived_taxpayer", Value::Integer(6)),
            ("ny.it360_1.required", Value::Bool(true)),
            ("ny.it360_1.nyc_months", Value::Integer(6)),
            ("ny.it360_1.l1.col_b", d(60_000)),
        ],
    );
    assert_no_blocking_diags(&g_nyc);
    let l55 = dollars(&g_nyc, "ny.it360_1.l55");
    assert!(l55 > Money::ZERO);
    assert_eq!(dollars(&g_nyc, "ny.it201.l50"), l55);

    let g_ynk = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(120_000)),
            ("us.f1040.l11b", d(120_000)),
            ("ny.yonkers.part_year", Value::Bool(true)),
            ("ny.yonkers.months_lived_taxpayer", Value::Integer(6)),
            ("ny.it360_1.required", Value::Bool(true)),
            ("ny.it360_1.yonkers_months", Value::Integer(6)),
            ("ny.it360_1.l1.col_c", d(60_000)),
        ],
    );
    assert_no_blocking_diags(&g_ynk);
    let l77 = dollars(&g_ynk, "ny.it360_1.l77");
    assert!(l77 > Money::ZERO);
    assert_eq!(dollars(&g_ynk, "ny.it201.l57"), l77);
}

#[test]
fn phase3_it203_l56_clears_incrementally_when_sales_use_tax_removed() {
    let mut g = eval_ny("single", &[("ny.sales_use_tax", d(25))]);
    assert_eq!(dollars(&g, "ny.it203.l56"), Money::from_dollars(25));

    g.set_value("ny.sales_use_tax", Value::Absent);
    assert_eq!(dollars(&g, "ny.it203.l56"), Money::ZERO);
}

#[test]
fn y203_nonresident_and_mctmt_per_individual_2026() {
    // Form Y-203 wage exclusion tier 2 ($15,000 -> $2,000 exclusion -> $13,000 * 0.50% = $65)
    let y203_tier2 = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(50_000)),
            ("us.f1040.l11b", d(50_000)),
            ("ny.yonkers.worked_in_yonkers", Value::Bool(true)),
            ("ny.y203.wages", d(15_000)),
        ],
    );
    assert_no_blocking_diags(&y203_tier2);
    assert_eq!(
        dollars(&y203_tier2, "ny.y203.l4"),
        Money::from_dollars(2_000)
    );
    assert_eq!(
        dollars(&y203_tier2, "ny.y203.l5"),
        Money::from_dollars(13_000)
    );
    assert_eq!(dollars(&y203_tier2, "ny.y203.l6"), Money::from_dollars(65));
    assert_eq!(
        dollars(&y203_tier2, "ny.it201.l56"),
        Money::from_dollars(65)
    );

    // Form Y-203 Schedule A day allocation & Schedule C self-employment allocation ($100,000 -> $0 exclusion -> $500)
    let y203_sched = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(100_000)),
            ("us.f1040.l11b", d(100_000)),
            ("ny.yonkers.worked_in_yonkers", Value::Bool(true)),
            ("ny.y203.use_sch_a", Value::Bool(true)),
            ("ny.y203.sch_a.sundays", Value::Integer(52)),
            ("ny.y203.sch_a.saturdays", Value::Integer(52)),
            ("ny.y203.sch_a.holidays", Value::Integer(11)),
            ("ny.y203.sch_a.days_worked_outside", Value::Integer(125)),
            ("ny.y203.sch_a.wages_to_allocate", d(125_000)),
            ("ny.y203.sch_c.gross_income_col1", d(40_000)),
            ("ny.y203.sch_c.gross_income_col2", d(100_000)),
            ("ny.y203.sch_c.earnings_to_allocate", d(100_000)),
        ],
    );
    assert_no_blocking_diags(&y203_sched);
    // 365 - 115 = 250 worked; (250 - 125)/250 = 0.5000 -> $62,500 wages + 0.4000 * $100k = $40,000 SE
    assert_eq!(
        dollars(&y203_sched, "ny.y203.l1"),
        Money::from_dollars(62_500)
    );
    assert_eq!(
        dollars(&y203_sched, "ny.y203.l2"),
        Money::from_dollars(40_000)
    );
    assert_eq!(
        dollars(&y203_sched, "ny.y203.l3"),
        Money::from_dollars(102_500)
    );
    assert_eq!(dollars(&y203_sched, "ny.y203.l4"), Money::ZERO);
    assert_eq!(dollars(&y203_sched, "ny.y203.l6"), Money::from_dollars(513));
    assert_eq!(
        dollars(&y203_sched, "ny.it201.l56"),
        Money::from_dollars(513)
    );

    // MFJ MCTMT: taxpayer $160k Zone 1 (> $150k), spouse $140k Zone 1 (<= $150k); Zone 2 $200k (> $150k)
    let mfj_mctmt = eval_ny(
        "mfj",
        &[
            ("us.f1040.l11b", d(500_000)),
            ("ny.mctmt.zone1.taxpayer_earnings", d(160_000)),
            ("ny.mctmt.zone1.spouse_earnings", d(140_000)),
            ("ny.mctmt.zone2.taxpayer_earnings", d(200_000)),
        ],
    );
    assert_no_blocking_diags(&mfj_mctmt);
    assert_eq!(
        dollars(&mfj_mctmt, "ny.it201.l54a"),
        Money::from_dollars(160_000)
    );
    assert_eq!(
        dollars(&mfj_mctmt, "ny.it201.l54b"),
        Money::from_dollars(200_000)
    );
    assert_eq!(
        dollars(&mfj_mctmt, "ny.it201.l54c"),
        Money::from_dollars(960)
    );
    assert_eq!(
        dollars(&mfj_mctmt, "ny.it201.l54d"),
        Money::from_dollars(680)
    );
    assert_eq!(
        dollars(&mfj_mctmt, "ny.it201.l54e"),
        Money::from_dollars(1_640)
    );

    // IT-203 nonresident with MCTMT l52b_override + Y-203 l53 + incremental clear on l52b_override
    let mut it203_mctmt = eval_ny(
        "single",
        &[
            ("ny.residency", Value::Text("nonresident".into())),
            ("us.f1040.l1z", d(100_000)),
            ("us.f1040.l11b", d(100_000)),
            ("ny.it203.l52b_override", d(200_000)),
            ("ny.y203.wages", d(100_000)),
        ],
    );
    assert_no_blocking_diags(&it203_mctmt);
    assert_eq!(
        dollars(&it203_mctmt, "ny.it203.l52b"),
        Money::from_dollars(200_000)
    );
    assert_eq!(
        dollars(&it203_mctmt, "ny.it203.l52d"),
        Money::from_dollars(1_200)
    );
    assert_eq!(
        dollars(&it203_mctmt, "ny.it203.l52f"),
        Money::from_dollars(1_200)
    );
    assert_eq!(
        dollars(&it203_mctmt, "ny.it203.l53"),
        Money::from_dollars(500)
    );
    assert_eq!(
        dollars(&it203_mctmt, "ny.it203.l55"),
        Money::from_dollars(1_700)
    );

    it203_mctmt.set_value("ny.it203.l52b_override", Value::Absent);
    assert_eq!(dollars(&it203_mctmt, "ny.it203.l52b"), Money::ZERO);
    assert_eq!(dollars(&it203_mctmt, "ny.it203.l52f"), Money::ZERO);

    // UI-entered W-2 Box 14 `14.0.label = "414(h)"` also populates NY IT-201 Line 21.
    let ny_box14_label = eval_ny(
        "single",
        &[
            ("us.f1040.l1z", d(90_000)),
            ("us.f1040.l11b", d(90_000)),
            ("us.w2.0.box15", Value::Text("NY".into())),
            ("us.w2.0.box14.0.label", Value::Text("414(h)".into())),
            ("us.w2.0.box14.0.amount", d(3_250)),
        ],
    );
    assert_no_blocking_diags(&ny_box14_label);
    assert_eq!(
        dollars(&ny_box14_label, "ny.it201.l21"),
        Money::from_dollars(3_250)
    );
}
