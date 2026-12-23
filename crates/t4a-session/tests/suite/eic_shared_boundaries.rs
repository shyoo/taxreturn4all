//! Export refuses EIC diagnostics that the EIC rule reports on facts shared with other rules,
//! each raised by actual synthetic inputs on the public Direct File pilot
//! (fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml), and allows export once
//! the input is zero, removed or resolved.
use t4a_graph::Severity;
use t4a_session::{ExportPdfRequest, Session, SetFactRequest};

const PILOT: &str = "fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml";
const SENTINEL: &[u8] = b"existing file that a refused export must not replace";

fn scenario() -> t4a_model::Scenario {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(PILOT);
    t4a_model::Scenario::from_file(path).unwrap()
}

fn load(scenario: &t4a_model::Scenario) -> Session {
    let mut session = Session::new();
    session.load_scenario(scenario).unwrap();
    session
}

fn set(session: &mut Session, id: &str, value: Option<serde_json::Value>) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value,
        })
        .unwrap();
}

fn out(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("t4a_eic_shared_{}_{name}.pdf", std::process::id()))
}

/// Diagnostics of `severity` on exactly `[id]` raised by an EIC rule node, and those raised
/// by any other rule.
fn raised(session: &Session, severity: Severity, id: &str) -> (usize, usize) {
    let mut eic = 0;
    let mut other = 0;
    for (node, d) in session.graph().diagnostics_by_node() {
        if d.severity == severity && d.ids == [id] {
            if t4a_fed_2025::is_eic_node(node) {
                eic += 1;
            } else {
                other += 1;
            }
        }
    }
    (eic, other)
}

/// The export is refused for an EIC diagnostic before anything is written: an existing file at
/// the destination keeps its contents.
fn assert_refused(session: &Session, name: &str, mentions: &str) {
    let path = out(name);
    std::fs::write(&path, SENTINEL).unwrap();
    let error = session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap_err()
        .to_string();
    assert_eq!(std::fs::read(&path).unwrap(), SENTINEL, "{name}");
    std::fs::remove_file(&path).unwrap();
    assert!(error.contains("Filing export refused"), "{name}: {error}");
    assert!(error.contains(mentions), "{name}: {error}");
}

fn assert_exports(session: &Session, name: &str) -> t4a_session::ExportPdfResponse {
    let path = out(name);
    let response = session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(path.exists(), "{name}");
    std::fs::remove_file(&path).unwrap();
    response
}

#[test]
fn schedule_e_rental_8814_and_farm_amounts_block_export() {
    // i1040gi (2025) p.40 Step 2 q.4: Schedule E, rental of personal property not used in a
    // trade or business and Form 8814 send the filer to Pub 596 Worksheet 1 (unsupported).
    // p.47 Worksheet B line 2a: Schedule F line 34 farm profit (unsupported).
    // Schedule E, Form 8814 and Schedule F are also unimplemented forms: their own rules
    // report any supplied value, zero included, on the input. Those are not EIC diagnostics.
    for (input, line, form_boundary) in [
        ("us.sche.l41", "us.sch1.l5", true),
        ("us.personal_property_rental_income", "us.sch1.l8l", false),
        ("us.f8814.l12", "us.f8814.l12", true),
        ("us.schf.l34", "us.schf.l34", true),
    ] {
        let mut session = load(&scenario());
        // Zero is no such income, so the EIC rule raises nothing.
        set(&mut session, input, Some(serde_json::json!("0")));
        assert_eq!(raised(&session, Severity::Unsupported, line).0, 0, "{line}");
        assert_eq!(
            raised(&session, Severity::Unsupported, input).1,
            usize::from(form_boundary),
            "{input}"
        );
        if !form_boundary {
            assert_exports(&session, "zero");
        }

        set(&mut session, input, Some(serde_json::json!("400")));
        assert_eq!(raised(&session, Severity::Unsupported, line).0, 1, "{line}");
        assert_eq!(
            session.graph().get_value("us.eic.eligible").as_bool(),
            Some(false)
        );
        assert_refused(&session, "worksheet1", line);

        // Removing the amount clears the diagnostic and the derived EIC is filed again.
        set(&mut session, input, None);
        assert_eq!(raised(&session, Severity::Unsupported, line).0, 0, "{line}");
        assert_eq!(
            session.graph().get_value("us.f1040.l27a").as_money(),
            Some(t4a_money::Money::from_dollars(251))
        );
        assert_exports(&session, "removed");
    }
}

#[test]
fn form_4797_blocks_export_only_above_the_investment_income_limit() {
    // i1040gi (2025) p.40 Step 2 q.2-3: investment income over $11,950 stops the credit unless
    // Form 4797 is filed, which continues to Pub 596 Worksheet 1 (unsupported).
    let with_interest = |interest: &str| {
        let mut s = scenario();
        s.documents.retain(|d| d.kind == "w2");
        s.documents[0].boxes.insert("1".into(), "5000".into());
        s.documents.push(t4a_model::DocumentEntry {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: [("1".to_string(), interest.to_string())].into(),
        });
        load(&s)
    };
    let mut session = with_interest("12000");
    assert_eq!(
        session.graph().get_value("us.f1040.l11b").as_money(),
        Some(t4a_money::Money::from_dollars(17_000))
    );
    // Over the limit without Form 4797 is a determined Step 2 "STOP", not a boundary.
    assert_eq!(raised(&session, Severity::Unsupported, "us.f4797.l7").0, 0);
    assert_eq!(
        session.graph().get_value("us.eic.eligible").as_bool(),
        Some(false)
    );
    assert_exports(&session, "over_limit");
    let set_f4797_gain = |session: &mut Session| {
        set(
            session,
            "us.f4797.sale.0.property_type",
            Some(serde_json::json!("nondepreciable_1231")),
        );
        set(
            session,
            "us.f4797.sale.0.held_over_1_year",
            Some(serde_json::json!(true)),
        );
        set(
            session,
            "us.f4797.sale.0.gross_sales_price",
            Some(serde_json::json!("1500.00")),
        );
        set(
            session,
            "us.f4797.sale.0.cost_basis",
            Some(serde_json::json!("1000.00")),
        );
    };
    set_f4797_gain(&mut session);
    assert_eq!(raised(&session, Severity::Unsupported, "us.f4797.l7").0, 1);
    assert_refused(&session, "4797", "us.f4797.l7");

    // At or under the limit, a Form 4797 amount does not reach question 3.
    let mut session = with_interest("1000");
    set_f4797_gain(&mut session);
    assert_eq!(raised(&session, Severity::Unsupported, "us.f4797.l7").0, 0);
    assert_eq!(
        session.graph().get_value("us.eic.eligible").as_bool(),
        Some(true)
    );
    assert_exports(&session, "under_limit");
}

#[test]
fn statutory_employee_w2_blocks_export() {
    // i1040gi (2025) p.42 Step 5 q.2 and p.47 Worksheet B line 3: statutory employee income
    // filed on Schedule C (unsupported). The EIC rule reports the W-2 wildcard; the W-2
    // document rule separately reports the actual copy.
    let mut session = load(&scenario());
    set(
        &mut session,
        "us.w2.0.box13.statutory",
        Some(serde_json::json!(false)),
    );
    assert_eq!(
        raised(&session, Severity::Unsupported, "us.w2.*.box13.statutory").0,
        0
    );
    assert_exports(&session, "not_statutory");
    set(
        &mut session,
        "us.w2.0.box13.statutory",
        Some(serde_json::json!(true)),
    );
    assert_eq!(
        raised(&session, Severity::Unsupported, "us.w2.*.box13.statutory"),
        (1, 0)
    );
    assert_eq!(
        raised(&session, Severity::Unsupported, "us.w2.0.box13.statutory"),
        (0, 1)
    );
    assert_refused(&session, "statutory", "us.w2.*.box13.statutory");
}

#[test]
fn competing_child_claim_without_parent_facts_blocks_export_even_after_opt_out() {
    // i1040gi (2025) p.41 Step 3 and p.44 "Qualifying child of more than one person": the
    // tiebreaker needs the parent facts, so the child cannot be counted or dropped.
    let mut session = load(&scenario());
    session
        .add_group_instance(t4a_session::AddGroupInstanceRequest {
            group: "us.person".into(),
        })
        .unwrap();
    for (id, value) in [
        ("us.person.0.relationship", serde_json::json!("son")),
        ("us.person.0.dob", serde_json::json!("2015-06-01")),
        (
            "us.person.0.eic_home_in_us_confirmed",
            serde_json::json!(true),
        ),
        ("us.person.0.has_competing_claim", serde_json::json!(true)),
    ] {
        set(&mut session, id, Some(value));
    }
    let (eic, dependency) = raised(&session, Severity::Error, "us.person.0.relationship");
    assert!(eic > 0, "EIC competing-claim Error");
    assert!(dependency > 0, "dependency competing-claim Error");
    assert_refused(&session, "competing", "EIC competing claims");

    // Electing out of the EIC does not resolve the missing comparison facts.
    set(
        &mut session,
        "us.eic.opt_out",
        Some(serde_json::json!(true)),
    );
    assert!(raised(&session, Severity::Error, "us.person.0.relationship").0 > 0);
    assert_refused(&session, "competing_opt_out", "EIC competing claims");

    // Answering them removes the EIC Error.
    set(
        &mut session,
        "us.person.0.taxpayer_is_parent",
        Some(serde_json::json!(true)),
    );
    set(
        &mut session,
        "us.person.0.other_claimant_is_parent",
        Some(serde_json::json!(false)),
    );
    assert_eq!(
        raised(&session, Severity::Error, "us.person.0.relationship"),
        (0, 0)
    );
}

#[test]
fn opt_out_resolves_eic_boundaries_but_not_an_independent_credit_blocker() {
    // Personal-property rental income (Schedule 1 line 8l) is otherwise supported, so the
    // EIC Worksheet 1 boundary is its only diagnostic.
    let mut session = load(&scenario());
    set(
        &mut session,
        "us.personal_property_rental_income",
        Some(serde_json::json!("400")),
    );
    assert_refused(&session, "rental", "us.sch1.l8l");
    // Line 27c: electing out leaves line 27a blank, so the Worksheet 1 question is moot.
    set(
        &mut session,
        "us.eic.opt_out",
        Some(serde_json::json!(true)),
    );
    assert_eq!(
        raised(&session, Severity::Unsupported, "us.sch1.l8l"),
        (0, 0)
    );
    assert_exports(&session, "opt_out");
    // An excluded-income addback is an Additional Child Tax Credit / education boundary
    // (Schedule 8812 line 2b), not an EIC one; the election does not waive it.
    set(
        &mut session,
        "us.f2555.elected",
        Some(serde_json::json!(true)),
    );
    set(
        &mut session,
        "us.f2555.qualifies_test",
        Some(serde_json::json!(true)),
    );
    set(
        &mut session,
        "us.f2555.qualifying_days",
        Some(serde_json::json!(365)),
    );
    set(
        &mut session,
        "us.f2555.l19",
        Some(serde_json::json!("1000.00")),
    );
    assert!(raised(&session, Severity::Unsupported, "us.f2555.excluded_income").1 > 0);
    let path = out("credit");
    std::fs::write(&path, SENTINEL).unwrap();
    let error = session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap_err()
        .to_string();
    assert_eq!(std::fs::read(&path).unwrap(), SENTINEL);
    std::fs::remove_file(&path).unwrap();
    assert!(error.contains("Filing export refused"), "{error}");
}
