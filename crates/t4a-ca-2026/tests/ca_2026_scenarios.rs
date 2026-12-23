//! Integration tests for California Form 540 & Schedule CA (540) — TY2026 (`t4a-ca-2026`).
//!
//! Verifies all 4 Worked Examples, OBBBA nonconformity, Info diagnostics, and every Unsupported
//! boundary in `research/specs/2026/ca/f540-core.md`.

use t4a_ca_2026::California2026;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::{InterviewRegistry, ResidencyKind};
use t4a_money::Money;
use t4a_state::{StateModule, StateTaxRegime};

fn d(dollars: i64) -> Value {
    Value::Money(Money::from_dollars(dollars))
}

fn eval_ca(status: &str, fagi: i64, facts: &[(&str, Value)]) -> Graph {
    let mut g = Graph::new();
    California2026.register_rules(&mut g).unwrap();
    g.set_value("us.filing_status", Value::Text(status.into()));
    g.set_value("us.f1040.l11b", d(fagi));
    g.set_value("ca.residency", Value::Text("full_year_resident".into()));
    g.set_value("ca.health_coverage.full_year", Value::Bool(true));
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
    let m = California2026;
    let meta = m.metadata();
    assert_eq!(meta.code, "ca");
    assert_eq!(meta.display_name, "California");
    assert_eq!(meta.tax_year, 2026);
    assert_eq!(meta.regime, StateTaxRegime::Progressive);
    assert_eq!(meta.primary_form, "ca.f540");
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
            "ca.f540",
            "ca.f540nr",
            "ca.schca",
            "ca.schcanr",
            "ca.schd",
            "ca.f3532",
            "ca.f3506",
            "ca.f3801",
            "ca.f3885a",
            "ca.schp",
        ]
    );

    let summary = m.summary_config();
    assert_eq!(
        summary.total_tax_line.as_deref(),
        Some("ca.summary.total_tax")
    );
    assert_eq!(
        summary.refund_or_owed_line.as_deref(),
        Some("ca.summary.refund_or_owed")
    );
    assert_eq!(summary.agi_line.as_deref(), Some("ca.summary.agi"));

    let g = eval_ca("single", 50_000, &[]);
    assert_eq!(m.form_required("f540", &g), Some(false));
    assert_eq!(m.form_required("schca", &g), Some(false));
    let cover = m.export_cover(&g).expect("placeholder cover expected");
    assert!(
        cover
            .mailing_address
            .iter()
            .any(|l| l.contains("Franchise Tax Board"))
    );
    assert!(cover.attachments.iter().any(|l| l.contains("disabled")));

    let mut reg = InterviewRegistry::new();
    m.register_interview(&mut reg);
    assert!(reg.questions().iter().any(|q| q.fact == "ca.residency"));
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ca.health_coverage.full_year")
    );
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ca.renters.paid_rent_half_year")
    );
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ca.hsa.capital_gain")
    );
    assert!(
        reg.questions()
            .iter()
            .any(|q| q.fact == "ca.capital_loss.same_as_federal")
    );
}

#[test]
fn worked_example_1_single_w2_hsa_treasury_and_renters_credit() {
    let g = eval_ca(
        "single",
        47_900,
        &[
            ("us.w2.0.box16", d(48_000)),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box17", d(1_200)),
            ("us.w2.0.box12a.code", Value::Text("W".into())),
            ("us.w2.0.box12a.amount", d(3_500)),
            ("us.1099-int.0.box1", d(900)),
            ("us.1099-int.0.box3", d(400)),
            ("us.sch1.l13", d(1_000)),
            ("ca.hsa.interest", d(150)),
            ("us.f1040.charity_non_itemizer", d(500)),
            ("ca.renters.paid_rent_half_year", Value::Bool(true)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.ids.contains(&"ca.f540.l31".into())),
        "expected Info diagnostic for taxable income <= $100,000"
    );

    for (id, expected) in [
        ("ca.f540.l13", 47_900),
        ("ca.schca.l1h.c", 3_500),
        ("ca.schca.l2b.b", 400),
        ("ca.schca.l2b.c", 150),
        ("ca.schca.s1.l13.b", 1_000),
        ("ca.schca.s1.l27.b", -600),
        ("ca.schca.s1.l27.c", 3_650),
        ("ca.f540.l14", 0),
        ("ca.f540.l16", 4_250),
        ("ca.f540.l17", 52_150),
        ("ca.f540.l18", 5_900),
        ("ca.f540.l19", 46_250),
        ("ca.f540.l31", 1_260),
        ("ca.f540.l7", 158),
        ("ca.f540.l11", 158),
        ("ca.f540.l32", 158),
        ("ca.f540.l33", 1_102),
        ("ca.f540.l46", 60),
        ("ca.f540.l48", 1_042),
        ("ca.f540.l64", 1_042),
        ("ca.f540.l71", 1_200),
        ("ca.f540.l78", 1_200),
        ("ca.f540.l115", 158),
        ("ca.summary.agi", 52_150),
        ("ca.summary.total_tax", 1_042),
        ("ca.summary.refund_or_owed", 158),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_2_mfj_seniors_dependents_obbba_nonconformity_and_ss() {
    let g = eval_ca(
        "mfj",
        160_400,
        &[
            ("us.taxpayer.dob", Value::Date(Date::new(1960, 4, 1))),
            ("us.spouse.dob", Value::Date(Date::new(1960, 4, 1))),
            ("ca.dependents.count", Value::Integer(2)),
            ("us.w2.0.box16", d(140_000)),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box17", d(6_500)),
            ("us.w2.1.box15", Value::Text("NV".into())),
            ("us.w2.1.box17", d(800)),
            ("us.f1040.l6b", d(20_400)),
            ("ca.interest.other_state_municipal", d(1_200)),
            ("us.sch1a.l21", d(10_000)),
            ("us.sch1a.l37", d(10_776)),
            ("us.sch1a.l38", d(20_776)),
            ("us.f1040.charity_non_itemizer", d(2_000)),
            ("us.f1040.l13a", d(400)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info),
        "no <= $100k or blind Info expected here"
    );

    for (id, expected) in [
        ("ca.f540.l13", 160_400),
        ("ca.schca.l6b.b", 20_400),
        ("ca.schca.l2b.c", 1_200),
        ("ca.f540.l14", 20_400),
        ("ca.f540.l16", 1_200),
        ("ca.f540.l17", 141_200),
        ("ca.f540.l18", 11_800),
        ("ca.f540.l19", 129_400),
        ("ca.f540.l31", 4_942),
        ("ca.f540.l7", 316),
        ("ca.f540.l9", 316),
        ("ca.f540.l10", 982),
        ("ca.f540.l11", 1_614),
        ("ca.f540.l32", 1_614),
        ("ca.f540.l33", 3_328),
        ("ca.f540.l48", 3_328),
        ("ca.f540.l64", 3_328),
        ("ca.f540.l71", 6_500),
        ("ca.f540.l115", 3_172),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_3_hoh_unemployment_refund_educator_and_renters_cap() {
    let g = eval_ca(
        "hoh",
        120_250,
        &[
            ("ca.ftb3532.confirmed", Value::Bool(true)),
            ("ca.dependents.count", Value::Integer(1)),
            ("ca.renters.paid_rent_half_year", Value::Bool(true)),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(115_000)),
            ("us.w2.0.box17", d(3_800)),
            ("us.sch1.l7", d(4_500)),
            ("us.sch1.l1", d(1_100)),
            ("us.sch1.l11", d(350)),
        ],
    );
    assert_no_blocking_diags(&g);

    for (id, expected) in [
        ("ca.f540.l13", 120_250),
        ("ca.schca.s1.l1.b", 1_100),
        ("ca.schca.s1.l7.b", 4_500),
        ("ca.schca.s1.l11.b", 350),
        ("ca.schca.s1.l27.b", 5_250),
        ("ca.f540.l14", 5_250),
        ("ca.f540.l17", 115_000),
        ("ca.f540.l18", 11_800),
        ("ca.f540.l19", 103_200),
        ("ca.f540.l31", 3_818),
        ("ca.f540.l7", 158),
        ("ca.f540.l10", 491),
        ("ca.f540.l32", 649),
        ("ca.f540.l46", 0),
        ("ca.f540.l64", 3_169),
        ("ca.f540.l71", 3_800),
        ("ca.f540.l115", 631),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn worked_example_4_high_income_behavioral_health_tax_and_phaseout_boundary() {
    let g = eval_ca(
        "single",
        1_250_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(1_250_000)),
            ("us.w2.0.box17", d(140_000)),
        ],
    );
    assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(1_250_000));
    assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(5_900));
    assert_eq!(dollars(&g, "ca.f540.l19"), Money::from_dollars(1_244_100));
    assert_eq!(dollars(&g, "ca.f540.l31"), Money::from_dollars(133_209));
    assert_eq!(dollars(&g, "ca.f540.l62"), Money::from_dollars(2_441));
    assert_eq!(dollars(&g, "ca.f540.l64"), Money::from_dollars(135_650));

    assert!(
        g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.contains(&"ca.f540.l32".into())
        }),
        "expected Unsupported on ca.f540.l32 when federal AGI > $252,203 TY2025 floor"
    );
}

#[test]
fn renters_credit_caps_and_senior_blind_boundaries() {
    // Inclusive 2026 AGI caps: $55,830 (Single/MFS), $111,660 (MFJ/HOH/QSS)
    for (status, agi, expected) in [
        ("single", 55_830, 60),
        ("single", 55_831, 0),
        ("mfs", 55_830, 60),
        ("mfj", 111_660, 120),
        ("mfj", 111_661, 0),
        ("hoh", 111_660, 120),
        ("qss", 111_660, 120),
    ] {
        let mut facts = vec![("ca.renters.paid_rent_half_year", Value::Bool(true))];
        if status == "hoh" {
            facts.push(("ca.ftb3532.confirmed", Value::Bool(true)));
        }
        let g = eval_ca(status, agi, &facts);
        assert_no_blocking_diags(&g);
        assert_eq!(
            dollars(&g, "ca.f540.l46"),
            Money::from_dollars(expected),
            "{status} at {agi}"
        );
    }

    // Senior dob cutoff: 1962-01-01 is 65+ in TY2026; 1962-01-02 is not.
    let senior = eval_ca(
        "single",
        50_000,
        &[("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)))],
    );
    assert_eq!(dollars(&senior, "ca.f540.l9"), Money::from_dollars(158));

    let not_senior = eval_ca(
        "single",
        50_000,
        &[("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 2)))],
    );
    assert_eq!(dollars(&not_senior, "ca.f540.l9"), Money::ZERO);

    // Blind exemption emits $158 + non-blocking Info diagnostic.
    let blind = eval_ca(
        "single",
        50_000,
        &[("ca.taxpayer.is_blind", Value::Bool(true))],
    );
    assert_no_blocking_diags(&blind);
    assert_eq!(dollars(&blind, "ca.f540.l8"), Money::from_dollars(158));
    assert!(
        blind
            .get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.ids.contains(&"ca.f540.l8".into()))
    );
}

#[test]
fn ca_only_itemized_charity_ignores_obbba_floor_and_phases_at_floor() {
    // CA-only itemizing when us.f1040.itemizes = false; $20,000 property tax + $500 cash charity
    // on $100,000 FAGI (no 0.5% federal floor applied).
    let g = eval_ca(
        "single",
        100_000,
        &[
            ("us.f1040.itemizes", Value::Bool(false)),
            ("ca.itemized.property_taxes", d(20_000)),
            ("ca.itemized.charity", d(500)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(dollars(&g, "ca.schca.s2.l14"), Money::from_dollars(500));
    assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(20_500));

    // Above TY2025 itemized phaseout floor ($252,203 single) triggers Unsupported on s2.l29.
    let over_floor = eval_ca(
        "single",
        260_000,
        &[("ca.itemized.property_taxes", d(20_000))],
    );
    assert!(over_floor.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported && diag.ids.contains(&"ca.schca.s2.l29".into())
    }));
}

#[test]
fn unsupported_boundaries_emit_explicit_diagnostics() {
    type BoundaryCase<'a> = (&'a str, i64, Vec<(&'a str, Value)>);
    let cases: Vec<BoundaryCase<'_>> = vec![
        (
            "single",
            50_000,
            vec![("ca.residency", Value::Text("unknown_residency".into()))],
        ),
        (
            "single",
            50_000,
            vec![("ca.filing_status", Value::Text("mfj".into()))],
        ),
        (
            "mfj",
            50_000,
            vec![("ca.is_registered_domestic_partner", Value::Bool(true))],
        ),
        (
            "single",
            50_000,
            vec![("ca.health_coverage.full_year", Value::Bool(false))],
        ),
        (
            "single",
            15_000,
            vec![("ca.taxpayer.can_be_claimed_as_dependent", Value::Bool(true))],
        ),
        (
            "single",
            300_000,
            vec![
                ("us.f1040.itemizes", Value::Bool(true)),
                ("us.scha.l5b", d(10_000)),
            ],
        ),
        (
            "single",
            100_000,
            vec![
                ("us.f1040.itemizes", Value::Bool(true)),
                ("us.scha.l16", d(2_000)),
            ],
        ),
        (
            "single",
            100_000,
            vec![
                ("us.f1040.itemizes", Value::Bool(true)),
                ("us.scha.l14", d(3_000)),
            ],
        ),
        (
            "single",
            100_000,
            vec![
                ("us.f1040.itemizes", Value::Bool(true)),
                ("ca.itemized.home_equity_interest", d(2_000)),
            ],
        ),
        ("hoh", 60_000, vec![]), // missing FTB 3532 confirmation
        (
            "single",
            60_000,
            vec![("ca.use_tax.method", Value::Text("lookup_table".into()))],
        ),
        (
            "single",
            25_000,
            vec![("ca.ftb3514.eligible", Value::Bool(true))],
        ),
        ("single", 25_000, vec![("ca.f3514.l20", d(300))]),
        (
            "single",
            40_000,
            vec![
                ("ca.ftb3506.qualifying_persons_count", Value::Integer(1)),
                ("ca.ftb3506.qualified_expenses", d(2_000)),
                ("ca.taxpayer.earned_income", d(40_000)),
                ("ca.ftb3506.prior_year_expenses", d(100)),
            ],
        ),
        ("single", 150_000, vec![("ca.amt.tax", d(500))]),
        (
            "single",
            50_000,
            vec![("ca.additional_tax.g1_5870a", d(100))],
        ),
        ("single", 50_000, vec![("ca.f5805.penalty", d(25))]),
        ("single", 50_000, vec![("us.w2.0.box17", d(500))]), // missing box15 state code
    ];

    for (idx, (status, agi, facts)) in cases.into_iter().enumerate() {
        let g = eval_ca(status, agi, &facts);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported),
            "case #{idx} ({status}, {agi}, {facts:?}) should emit Unsupported"
        );
    }
}

#[test]
fn phase2_example_1_federal_itemized_salt_charity_and_wagering() {
    let g = eval_ca(
        "single",
        100_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("us.scha.l5a", d(6_000)),
            ("us.scha.l5b", d(8_000)),
            ("us.scha.l5e", d(14_000)),
            ("us.scha.ws.charity.cash_first.after_floor", d(2_000)),
            ("us.scha.ws.charity.l10", d(2_500)),
            ("us.scha.ws.charity.l13", d(2_500)),
            ("us.scha.l11", d(2_000)),
            ("us.scha.l15", d(2_000)),
            ("us.scha.gambling_winnings", d(1_000)),
            ("us.scha.gambling_losses", d(1_000)),
            ("us.scha.l17a", d(900)),
            ("us.scha.l18", d(16_900)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Info && diag.message.contains("Schedule CA")),
        "expected pending-2026-form Schedule CA Part II Info diagnostic"
    );
    assert_eq!(dollars(&g, "ca.schca.s2.l5a.b"), Money::from_dollars(6_000));
    assert_eq!(dollars(&g, "ca.schca.s2.l7"), Money::from_dollars(8_000));
    assert_eq!(dollars(&g, "ca.schca.s2.l11.c"), Money::from_dollars(500));
    assert_eq!(dollars(&g, "ca.schca.s2.l14"), Money::from_dollars(2_500));
    assert_eq!(dollars(&g, "ca.schca.s2.l16"), Money::from_dollars(1_000));
    assert_eq!(dollars(&g, "ca.schca.s2.l18"), Money::from_dollars(11_500));
    assert_eq!(dollars(&g, "ca.schca.s2.l30"), Money::from_dollars(11_500));
    assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(11_500));
    assert_eq!(dollars(&g, "ca.f540.l19"), Money::from_dollars(88_500));
}

#[test]
fn phase2_example_2_mortgage_mip_medical_sdi_salt_cap_and_misc() {
    let g = eval_ca(
        "mfj",
        200_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("us.scha.l1", d(18_000)),
            ("us.scha.l4", d(3_000)),
            ("ca.hsa.medical_expenses", d(2_000)),
            ("us.scha.l5a", d(12_000)),
            ("us.scha.l5b", d(40_000)),
            ("us.scha.l5e", d(40_400)),
            ("us.scha.l8a", d(28_000)),
            ("us.scha.l8d", d(2_400)),
            ("us.scha.ws.mortgage.l2", d(900_000)),
            ("us.scha.ws.mortgage.l13", d(28_000)),
            ("ca.itemized.home_equity_average", d(120_000)),
            ("ca.itemized.home_equity_interest", d(6_000)),
            ("us.scha.l17k", d(500)),
            ("us.scha.l18", d(76_300)),
        ],
    );
    assert_no_blocking_diags(&g);
    // Medical: 18k + 2k - 7.5%*200k (15k) = 5,000
    assert_eq!(dollars(&g, "ca.schca.s2.l4.c"), Money::from_dollars(2_000));
    assert_eq!(dollars(&g, "ca.schca.s2.l4"), Money::from_dollars(5_000));
    // SALT: $12k state income removed, $11.6k federal-capped portion restored -> $40k property tax
    assert_eq!(
        dollars(&g, "ca.schca.s2.l5a.b"),
        Money::from_dollars(12_000)
    );
    assert_eq!(
        dollars(&g, "ca.schca.s2.l5e.c"),
        Money::from_dollars(11_600)
    );
    assert_eq!(dollars(&g, "ca.schca.s2.l7"), Money::from_dollars(40_000));
    // MIP disallowed; mortgage limit ($900k acq + $100k HE) / ($900k + $120k) = 0.980 * $34,000 = $33,320
    assert_eq!(dollars(&g, "ca.schca.s2.l8d.b"), Money::from_dollars(2_400));
    assert_eq!(dollars(&g, "ca.schca.s2.l8e"), Money::from_dollars(33_320));
    // Misc 2%: us.scha.l17k ($500) < 2% AGI ($4,000) -> $0 allowed
    assert_eq!(dollars(&g, "ca.schca.s2.l19"), Money::from_dollars(500));
    assert_eq!(dollars(&g, "ca.schca.s2.l24"), Money::from_dollars(4_000));
    assert_eq!(dollars(&g, "ca.schca.s2.l25"), Money::ZERO);
    // Total: 5,000 + 40,000 + 33,320 = 78,320
    assert_eq!(dollars(&g, "ca.schca.s2.l28"), Money::from_dollars(78_320));
    assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(78_320));
    assert_eq!(dollars(&g, "ca.f540.l19"), Money::from_dollars(121_680));
}

#[test]
fn phase2_mortgage_higher_ca_limit_and_lottery_and_mfs_override() {
    // 1) Federal $750k cap vs CA $1M cap on $1.2M acquisition loan + CA lottery loss subtraction
    let g = eval_ca(
        "single",
        150_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("us.scha.ws.mortgage.l7", d(1_200_000)),
            ("us.scha.ws.mortgage.l13", d(60_000)),
            ("us.scha.l8a", d(37_500)),
            ("us.scha.gambling_winnings", d(1_200)),
            ("us.scha.gambling_losses", d(1_200)),
            ("us.scha.l17a", d(1_080)),
            ("ca.itemized.ca_lottery_losses", d(400)),
        ],
    );
    assert_no_blocking_diags(&g);
    // $1,000,000 / $1,200,000 = 0.833 -> 0.833 * $60,000 = $49,980
    assert_eq!(dollars(&g, "ca.schca.s2.l8e"), Money::from_dollars(49_980));
    assert_eq!(
        dollars(&g, "ca.schca.s2.l8e.c"),
        Money::from_dollars(12_480)
    );
    // Wagering: $1,200 federal wagering - $400 CA Lottery loss = $800
    assert_eq!(dollars(&g, "ca.schca.s2.l16"), Money::from_dollars(800));

    // 2) MFS spouse itemizes forces itemized deduction even when below standard deduction ($5,900)
    let g_mfs = eval_ca(
        "mfs",
        60_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("ca.spouse.itemizes", Value::Bool(true)),
            ("us.scha.l5b", d(3_000)),
            ("us.scha.l5e", d(3_000)),
        ],
    );
    assert_no_blocking_diags(&g_mfs);
    assert_eq!(
        dollars(&g_mfs, "ca.schca.s2.l30"),
        Money::from_dollars(3_000)
    );
    assert_eq!(dollars(&g_mfs, "ca.f540.l18"), Money::from_dollars(3_000));
}

#[test]
fn phase2_examples_3a_3b_charity_fifo_carryover_and_section_68_removal() {
    // Ex 3A: Single, $200k AGI; $40k cash gift + $10k CA 2021 carryover + $5k 2022 carryover
    // 50% CA cash limit = $100k -> all $55k ($40k + $10k + $5k) deductible, 2021 absorbed before expiration
    let g3a = eval_ca(
        "single",
        200_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("us.scha.ws.charity.cash_first.after_floor", d(39_000)),
            ("us.scha.ws.charity.l10", d(40_000)),
            ("us.scha.ws.charity.l13", d(40_000)),
            ("us.scha.l11", d(39_000)),
            ("us.scha.l14", d(5_000)),
            ("us.scha.l15", d(44_000)),
            ("ca.charity.carryover.cash_first.2021", d(10_000)),
            ("ca.charity.carryover.cash_first.2022", d(5_000)),
            // Simulate federal § 68 2/37 cap reduction reflected on us.scha.l18
            ("us.scha.l18", d(42_500)),
        ],
    );
    assert_no_blocking_diags(&g3a);
    assert_eq!(
        dollars(&g3a, "ca.schca.s2.l11.a"),
        Money::from_dollars(39_000)
    );
    assert_eq!(
        dollars(&g3a, "ca.schca.s2.l11.c"),
        Money::from_dollars(1_000)
    );
    assert_eq!(
        dollars(&g3a, "ca.schca.s2.l13.ca"),
        Money::from_dollars(15_000)
    );
    assert_eq!(
        dollars(&g3a, "ca.schca.s2.l14"),
        Money::from_dollars(55_000)
    );
    assert_eq!(
        dollars(
            &g3a,
            "ca.schca.ws.charity_carryover.cash_first.2021.expired"
        ),
        Money::ZERO
    );
    assert_eq!(
        dollars(
            &g3a,
            "ca.schca.ws.charity_carryover.carryforward_2027.total"
        ),
        Money::ZERO
    );
    // CA restores full $55,000 regardless of federal § 68 reduction on us.scha.l18
    assert_eq!(dollars(&g3a, "ca.f540.l18"), Money::from_dollars(55_000));

    // Ex 3B: Single, $100k AGI (50% cap = $50k); $60k current cash + $10k CA 2021 carryover
    // Current-year gifts consume $50k cap first -> $10k of 2026 gift carries to 2027, and 2021 expires!
    let g3b = eval_ca(
        "single",
        100_000,
        &[
            ("us.f1040.itemizes", Value::Bool(true)),
            ("us.scha.ws.charity.cash_first.after_floor", d(49_500)),
            ("us.scha.ws.charity.l10", d(60_000)),
            ("us.scha.ws.charity.l13", d(50_000)),
            ("us.scha.l11", d(49_500)),
            ("us.scha.l15", d(49_500)),
            ("ca.charity.carryover.cash_first.2021", d(10_000)),
        ],
    );
    assert_no_blocking_diags(&g3b);
    assert_eq!(
        dollars(&g3b, "ca.schca.s2.l14"),
        Money::from_dollars(50_000)
    );
    assert_eq!(
        dollars(
            &g3b,
            "ca.schca.ws.charity_carryover.cash_first.2021.expired"
        ),
        Money::from_dollars(10_000)
    );
    assert_eq!(
        dollars(
            &g3b,
            "ca.schca.ws.charity_carryover.carryforward_2027.total"
        ),
        Money::from_dollars(10_000)
    );
}

#[test]
fn schd_example_1_multi_year_carryover_transactions_and_2027_carryover() {
    let g = eval_ca(
        "single",
        87_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(90_000)),
            ("us.w2.0.box17", d(3_500)),
            ("us.capital_sales.0.term", Value::Text("short".into())),
            ("us.capital_sales.0.proceeds", d(8_000)),
            ("us.capital_sales.0.basis", d(6_000)),
            ("us.capital_sales.1.term", Value::Text("long".into())),
            ("us.capital_sales.1.proceeds", d(10_000)),
            ("us.capital_sales.1.basis", d(15_000)),
            ("us.documents.capital_gain_distributions", d(1_000)),
            ("us.schd.ws.carryover.l8", d(0)),
            ("us.schd.ws.carryover.l13", d(2_000)),
            ("us.f1040.l7a", d(-3_000)),
            ("ca.capital_loss.prior.agi", d(20_000)),
            ("ca.capital_loss.prior.deduction", d(5_706)),
            ("ca.capital_loss.prior.schd_l8", d(-11_000)),
            ("ca.capital_loss.prior.schd_l11", d(-3_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("ca.schd.required"), &Value::Bool(true));
    assert!(g.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Info && diag.ids.contains(&"ca.schd.required".into())
    }));
    assert!(g.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Info && diag.ids.contains(&"ca.f540.l31".into())
    }));

    for (id, expected) in [
        ("ca.schd.ws.carryover.l1", 3_000),
        ("ca.schd.ws.carryover.l2", 20_000),
        ("ca.schd.ws.carryover.l3", 5_706),
        ("ca.schd.ws.carryover.l4", 14_294),
        ("ca.schd.ws.carryover.l5", 17_294),
        ("ca.schd.ws.carryover.l6", 11_000),
        ("ca.schd.ws.carryover.l7", 3_000),
        ("ca.schd.ws.carryover.l8", 8_000),
        ("ca.schd.l1.d", 5_000),
        ("ca.schd.l1.e", 2_000),
        ("ca.schd.l3", 1_000),
        ("ca.schd.l4", 3_000),
        ("ca.schd.l5", 5_000),
        ("ca.schd.l6", 8_000),
        ("ca.schd.l7", 13_000),
        ("ca.schd.l8", -10_000),
        ("ca.schd.l9", -3_000),
        ("ca.schd.l10", -3_000),
        ("ca.schd.l11", -3_000),
        ("ca.schd.l12a", 0),
        ("ca.schd.l12b", 0),
        ("ca.schca.l7a.b", 0),
        ("ca.schca.l7a.c", 0),
        ("ca.f540.l17", 87_000),
        ("ca.f540.l18", 5_900),
        ("ca.f540.l19", 81_100),
        ("ca.f540.l31", 3_860),
        ("ca.schd.ws.next_carryover.l1", 3_000),
        ("ca.schd.ws.next_carryover.l2", 87_000),
        ("ca.schd.ws.next_carryover.l3", 5_900),
        ("ca.schd.ws.next_carryover.l4", 81_100),
        ("ca.schd.ws.next_carryover.l5", 84_100),
        ("ca.schd.ws.next_carryover.l6", 10_000),
        ("ca.schd.ws.next_carryover.l7", 3_000),
        ("ca.schd.ws.next_carryover.l8", 7_000),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn schd_example_2a_and_2b_carryover_offsets_fed_gain_and_mfs_1500_limit() {
    // Part 2A: Single, CA carryover $9,000 vs Federal $0
    let g2a = eval_ca(
        "single",
        105_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(100_000)),
            ("us.capital_sales.0.proceeds", d(15_000)),
            ("us.capital_sales.0.basis", d(10_000)),
            ("us.f1040.l7a", d(5_000)),
            ("ca.capital_loss.prior.direct_carryover", d(9_000)),
        ],
    );
    assert_no_blocking_diags(&g2a);
    assert_eq!(g2a.get_value("ca.schd.required"), &Value::Bool(true));
    for (id, expected) in [
        ("ca.schd.l4", 5_000),
        ("ca.schd.l5", 0),
        ("ca.schd.l6", 9_000),
        ("ca.schd.l7", 9_000),
        ("ca.schd.l8", -4_000),
        ("ca.schd.l9", -3_000),
        ("ca.schd.l10", 5_000),
        ("ca.schd.l11", -3_000),
        ("ca.schd.l12a", 8_000),
        ("ca.schca.l7a.b", 8_000),
        ("ca.f540.l17", 97_000),
        ("ca.schd.ws.next_carryover.l8", 1_000),
    ] {
        assert_eq!(dollars(&g2a, id), Money::from_dollars(expected), "2A {id}");
    }

    // Part 2B: MFS $1,500 limit
    let g2b = eval_ca(
        "mfs",
        99_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(100_000)),
            ("us.capital_sales.0.proceeds", d(10_000)),
            ("us.capital_sales.0.basis", d(11_000)),
            ("us.capital_sales.0.ca_basis", d(14_000)),
            ("us.f1040.l7a", d(-1_000)),
        ],
    );
    assert_no_blocking_diags(&g2b);
    assert_eq!(g2b.get_value("ca.schd.required"), &Value::Bool(true));
    for (id, expected) in [
        ("ca.schd.l8", -4_000),
        ("ca.schd.l9b", 1_500),
        ("ca.schd.l9", -1_500),
        ("ca.schd.l10", -1_000),
        ("ca.schd.l11", -1_500),
        ("ca.schd.l12a", 500),
        ("ca.schca.l7a.b", 500),
        ("ca.f540.l17", 98_500),
        ("ca.f540.l18", 5_900),
        ("ca.schd.ws.next_carryover.l4", 92_600),
        ("ca.schd.ws.next_carryover.l6", 4_000),
        ("ca.schd.ws.next_carryover.l7", 1_500),
        ("ca.schd.ws.next_carryover.l8", 2_500),
    ] {
        assert_eq!(dollars(&g2b, id), Money::from_dollars(expected), "2B {id}");
    }
}

#[test]
fn schd_example_3_hsa_capital_gain_and_basis_difference() {
    let g = eval_ca(
        "single",
        78_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(80_000)),
            ("us.w2.0.box17", d(4_000)),
            ("us.1099-b.0.proceeds", d(12_000)),
            ("us.1099-b.0.basis", d(14_000)),
            ("us.1099-b.0.ca_basis", d(10_000)),
            ("us.f1040.l7a", d(-2_000)),
            ("ca.hsa.interest", d(200)),
            ("ca.hsa.capital_gain", d(3_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("ca.schd.required"), &Value::Bool(true));

    for (id, expected) in [
        ("ca.schd.l1.d", 0),
        ("ca.schd.l1.e", 5_000),
        ("ca.schd.l4", 5_000),
        ("ca.schd.l7", 0),
        ("ca.schd.l8", 5_000),
        ("ca.schd.l10", -2_000),
        ("ca.schd.l11", 5_000),
        ("ca.schd.l12b", 7_000),
        ("ca.schca.l2b.c", 200),
        ("ca.schca.l7a.c", 7_000),
        ("ca.f540.l16", 7_200),
        ("ca.f540.l17", 85_200),
        ("ca.f540.l18", 5_900),
        ("ca.f540.l19", 79_300),
        ("ca.f540.l31", 3_692),
        ("ca.f540.l32", 158),
        ("ca.f540.l33", 3_534),
        ("ca.f540.l64", 3_534),
        ("ca.f540.l71", 4_000),
        ("ca.f540.l115", 466),
        ("ca.schd.ws.next_carryover.l8", 0),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn schd_example_4_negative_pre_floor_taxable_income_carryover() {
    let g = eval_ca(
        "single",
        4_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(4_000)),
            ("us.capital_sales.0.proceeds", d(5_000)),
            ("us.capital_sales.0.basis", d(5_000)),
            ("us.capital_sales.0.ca_basis", d(10_000)),
            ("us.f1040.l7a", d(0)),
        ],
    );
    assert_no_blocking_diags(&g);
    for (id, expected) in [
        ("ca.schd.l8", -5_000),
        ("ca.schd.l9", -3_000),
        ("ca.schd.l10", 0),
        ("ca.schd.l11", -3_000),
        ("ca.schd.l12a", 3_000),
        ("ca.schca.l7a.b", 3_000),
        ("ca.f540.l17", 1_000),
        ("ca.f540.l18", 5_900),
        ("ca.f540.l19", 0),
        ("ca.schd.ws.next_carryover.l1", 3_000),
        ("ca.schd.ws.next_carryover.l2", 1_000),
        ("ca.schd.ws.next_carryover.l3", 5_900),
        ("ca.schd.ws.next_carryover.l4", -4_900),
        ("ca.schd.ws.next_carryover.l5", 0),
        ("ca.schd.ws.next_carryover.l6", 5_000),
        ("ca.schd.ws.next_carryover.l7", 0),
        ("ca.schd.ws.next_carryover.l8", 5_000),
    ] {
        assert_eq!(dollars(&g, id), Money::from_dollars(expected), "{id}");
    }
}

#[test]
fn schd_unsupported_boundaries_and_hsa_archer_msa_still_gated() {
    let cases: Vec<Vec<(&str, Value)>> = vec![
        vec![("us.schd.ws.carryover.l8", d(1_000))], // unconfirmed federal carryover
        vec![
            ("ca.capital_loss.prior.agi", d(30_000)),
            ("ca.capital_loss.prior.deduction", d(5_706)),
            ("ca.capital_loss.prior.schd_l8", d(-4_000)),
        ], // incomplete carryover (missing schd_l11)
        vec![("ca.schd.l2.d", d(250))],
        vec![("ca.schd.l2.e", d(250))],
        vec![("us.schd.l5", d(500))],
        vec![("us.schd.l12", d(500))],
        vec![("us.schd.l4", d(100))],
        vec![("us.schd.l11", d(100))],
        vec![("ca.schd.qsbs_adjustment", d(5_000))],
        vec![("ca.schd.qof_adjustment", d(5_000))],
        vec![("us.1099-b.0.qof", Value::Bool(true))],
        vec![("us.1099-b.0.section1202", Value::Bool(true))],
        vec![("ca.schd.assisted_housing_deferral", Value::Bool(true))],
        vec![("ca.schd.patent_capital_asset", Value::Bool(true))],
        vec![("ca.schd.pre1987_basis_difference", Value::Bool(true))],
        vec![("ca.hsa.archer_msa_rollover", d(1_000))],
    ];
    for (idx, facts) in cases.into_iter().enumerate() {
        let g = eval_ca("single", 60_000, &facts);
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported),
            "Schedule D boundary case #{idx} ({facts:?}) should emit Unsupported"
        );
    }
}

#[test]
fn phase3_ftb3885a_ftb3801_rental_adjustments() {
    let g = eval_ca(
        "single",
        100_000,
        &[
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(108_000)),
            ("us.f8582.l6", d(108_000)),
            ("us.rental.property.0.property_type", Value::Integer(1)),
            ("us.rental.property.0.fair_rental_days", Value::Integer(365)),
            ("us.rental.property.0.l18", d(10_000)),
            ("us.rental.property.0.l21", d(-12_000)),
            ("us.rental.property.0.l22", d(8_000)),
            ("ca.rental.property.0.ca_depreciation_override", d(7_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(dollars(&g, "ca.ftb3885a.0.l6"), Money::from_dollars(7_000));
    assert_eq!(dollars(&g, "ca.ftb3885a.0.l7"), Money::from_dollars(10_000));
    assert_eq!(dollars(&g, "ca.ftb3885a.0.l8b"), Money::from_dollars(3_000));
    // Col F = -12,000 + 3,000 = -9,000 loss. Special allowance = min(9,000, 25,000 - 0 = 21,000) -> 9,000.
    // Allowed loss CA = $9,000 vs Fed $8,000 => col_e = -$9,000 - (-$8,000) = -$1,000 => Schedule CA Line 5 Col B = $1,000.
    assert_eq!(
        dollars(&g, "ca.ftb3801.property.0.col_f"),
        Money::from_dollars(-9_000)
    );
    assert_eq!(
        dollars(&g, "ca.rental.property.0.allowed_loss"),
        Money::from_dollars(9_000)
    );
    assert_eq!(dollars(&g, "ca.schca.s1.l5.b"), Money::from_dollars(1_000));
    assert_eq!(dollars(&g, "ca.schca.s1.l10.b"), Money::from_dollars(1_000));
    assert_eq!(dollars(&g, "ca.f540.l14"), Money::from_dollars(1_000));
}

#[test]
fn phase3_ftb3532_hoh_2026_dates_and_qualifying_relative_limit() {
    // Qualifying relative with $5,250 gross income (< $5,300 TY2026 threshold) succeeds;
    // at $5,300 it emits an Error.
    let ok = eval_ca(
        "hoh",
        65_000,
        &[
            (
                "us.taxpayer.marital_status_dec31",
                Value::Text("never_married".into()),
            ),
            ("us.hoh.qualifying_people", Value::Text("0:qr".into())),
            ("us.person.0.relationship", Value::Text("parent".into())),
            ("us.person.0.dob", Value::Date(Date::new(1958, 5, 1))),
            ("us.person.0.gross_income", d(5_250)),
            ("ca.ftb3532.person.0.days", Value::Integer(200)),
        ],
    );
    assert_no_blocking_diags(&ok);
    assert_eq!(ok.get_value("ca.f3532.required"), &Value::Bool(true));
    assert_eq!(ok.get_value("ca.f3532.l1a"), &Value::Bool(true));
    assert_eq!(ok.get_value("ca.f3532.l2d"), &Value::Bool(true));
    assert_eq!(dollars(&ok, "ca.f3532.l4"), Money::from_dollars(5_250));

    let over = eval_ca(
        "hoh",
        65_000,
        &[
            (
                "us.taxpayer.marital_status_dec31",
                Value::Text("never_married".into()),
            ),
            ("us.hoh.qualifying_people", Value::Text("0:qr".into())),
            ("us.person.0.relationship", Value::Text("parent".into())),
            ("us.person.0.dob", Value::Date(Date::new(1958, 5, 1))),
            ("us.person.0.gross_income", d(5_300)),
            ("ca.ftb3532.person.0.days", Value::Integer(200)),
        ],
    );
    assert!(
        over.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Error
                && diag.ids.contains(&"us.person.0.gross_income".into()))
    );
}

#[test]
fn phase3_ftb3506_dependent_care_credit() {
    let g = eval_ca(
        "single",
        38_000,
        &[
            ("ca.ftb3506.qualifying_persons_count", Value::Integer(1)),
            ("ca.ftb3506.qualified_expenses", d(3_000)),
            ("ca.taxpayer.earned_income", d(38_000)),
            ("ca.ftb3506.eligibility_confirmed", Value::Bool(true)),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(38_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    // AGI $38,000 => Line 7 = 23% ($3,000 * 23% = $690), Line 9 = 50% ($690 * 50% = $345)
    assert_eq!(dollars(&g, "ca.f3506.l8"), Money::from_dollars(690));
    assert_eq!(dollars(&g, "ca.f3506.l12"), Money::from_dollars(345));
    assert_eq!(dollars(&g, "ca.f540.l40"), Money::from_dollars(345));
}

#[test]
fn phase3_f540nr_part_year_and_ty2026_unsupported_guards() {
    // Part-year resident: $100,000 Fed AGI ($60,000 CA wages earned as CA resident, 212 days)
    let g = eval_ca(
        "single",
        100_000,
        &[
            ("ca.residency", Value::Text("part_year_resident".into())),
            ("ca.f540nr.days_in_ca", Value::Integer(212)),
            ("ca.schcanr.l1a.ca_source", d(60_000)),
            ("ca.renters_credit.eligible", Value::Bool(true)),
            ("ca.renters_credit.months_in_ca", Value::Integer(7)),
            ("us.w2.0.box1", d(100_000)),
            ("us.w2.0.box15", Value::Text("CA".into())),
            ("us.w2.0.box16", d(60_000)),
            ("us.w2.0.box17", d(3_000)),
        ],
    );
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("ca.f540nr.required"), &Value::Bool(true));
    assert_eq!(dollars(&g, "ca.f540nr.l17"), Money::from_dollars(100_000));
    assert_eq!(dollars(&g, "ca.f540nr.l32"), Money::from_dollars(60_000));
    assert_eq!(dollars(&g, "ca.summary.agi"), Money::from_dollars(60_000));
    // AGI $60,000 > $55,830 cap => $0 renter credit; verify below-cap gets 7 months = $35
    assert_eq!(dollars(&g, "ca.f540nr.l61"), Money::ZERO);

    let g_renter = eval_ca(
        "single",
        40_000,
        &[
            ("ca.residency", Value::Text("part_year_resident".into())),
            ("ca.f540nr.days_in_ca", Value::Integer(212)),
            ("ca.schcanr.l1a.ca_source", d(30_000)),
            ("ca.renters_credit.eligible", Value::Bool(true)),
            ("ca.renters_credit.months_in_ca", Value::Integer(7)),
        ],
    );
    assert_no_blocking_diags(&g_renter);
    assert_eq!(dollars(&g_renter, "ca.f540nr.l61"), Money::from_dollars(35));

    // Special credit Line 51 on Form 540NR emits Unsupported pending 2026 CCPI caps
    let g_special = eval_ca(
        "single",
        60_000,
        &[
            ("ca.residency", Value::Text("nonresident".into())),
            ("ca.f540nr.credit.joint_custody_hoh", Value::Bool(true)),
        ],
    );
    assert!(g_special.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && diag
                .ids
                .contains(&"ca.f540nr.credit.joint_custody_hoh".into())
    }));
}
