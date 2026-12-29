use std::collections::BTreeMap;
use std::str::FromStr;
use t4a_graph::{Severity, Value};
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, NewReturnRequest, OpenReturnRequest, SaveReturnRequest,
    Session, SessionError, SetFactRequest,
};

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
}

#[test]
fn ty2026_new_return_jurisdictions_forms_and_pdf_gate() {
    let mut s2026 = Session::new();
    let handle = s2026
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .expect("2026 federal-only return should succeed");
    assert_eq!(handle.tax_year, 2026);
    assert!(handle.states.is_empty());

    // All 42 Wave-1..4 + pilot + NM 2026 states are registered; unrolled states like `ma` are rejected cleanly.
    let jurs_2026: Vec<String> = s2026
        .list_jurisdictions(2026)
        .into_iter()
        .map(|m| m.code)
        .collect();
    assert_eq!(
        jurs_2026,
        vec![
            "al", "ak", "az", "ca", "co", "ct", "de", "fl", "ga", "hi", "il", "in", "ia", "ks",
            "ky", "la", "mi", "mn", "ms", "mo", "ne", "nv", "nh", "nj", "nm", "ny", "nc", "oh",
            "ok", "pa", "pr", "ri", "sd", "tn", "tx", "ut", "vt", "va", "wa", "wv", "wi", "wy",
        ]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>()
    );

    let err = s2026
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec!["ma".into()],
        })
        .unwrap_err();
    assert!(matches!(
        err,
        SessionError::UnsupportedJurisdiction { tax_year: 2026, .. }
    ));

    // Wave-1 TY2026 state return (e.g., GA + IL) computes alongside Federal.
    s2026
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec!["ga".into(), "il".into()],
        })
        .expect("2026 US + GA + IL return should succeed");
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        ("ga.residency", serde_json::json!("full_year_resident")),
        ("il.residency", serde_json::json!("full_year_resident")),
    ] {
        s2026
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    s2026
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "60000.00".into())]),
        })
        .unwrap();
    let wave1_summary = s2026.get_summary().unwrap();
    let wave1_ids: Vec<&str> = wave1_summary
        .jurisdictions
        .iter()
        .map(|j| j.id.as_str())
        .collect();
    assert_eq!(wave1_ids, vec!["us", "ga", "il"]);

    // Multi-state 2026 return (US + CA + NY) computes all three jurisdiction summaries.
    let multi = s2026
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec!["ca".into(), "ny".into()],
        })
        .expect("2026 US + CA + NY return should succeed");
    assert_eq!(multi.tax_year, 2026);
    assert_eq!(multi.states, vec!["ca".to_string(), "ny".to_string()]);
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        ("ca.residency", serde_json::json!("full_year_resident")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
        ("ny.residency", serde_json::json!("full_year_resident")),
        ("ny.deduction_choice", serde_json::json!("standard")),
        ("ny.sales_use_tax", serde_json::json!("0")),
        ("ny.nyc.full_year_resident", serde_json::json!(false)),
        ("ny.yonkers.full_year_resident", serde_json::json!(false)),
    ] {
        s2026
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    s2026
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "62000.00".into()),
                ("2".into(), "7000.00".into()),
            ]),
        })
        .unwrap();
    let multi_summary = s2026.get_summary().unwrap();
    let j_ids: Vec<&str> = multi_summary
        .jurisdictions
        .iter()
        .map(|j| j.id.as_str())
        .collect();
    assert_eq!(j_ids, vec!["us", "ca", "ny"]);

    // Verify 2026 repeatable group expansion (`us.edu.student` and `us.rental.property`) works.
    let stu = s2026
        .add_group_instance(t4a_session::AddGroupInstanceRequest {
            group: "us.edu.student".into(),
        })
        .expect("2026 us.edu.student group should expand");
    assert_eq!(stu.index, 0);
    let prop = s2026
        .add_group_instance(t4a_session::AddGroupInstanceRequest {
            group: "us.rental.property".into(),
        })
        .expect("2026 us.rental.property group should expand");
    assert_eq!(prop.index, 0);

    // Re-create clean 2026 session and verify list_forms exposes all 29 federal forms (incl. Sch A–D, Forms 8889/8606/8959/8960, K-1, Form 8962 & Form 1116).
    s2026
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
    let forms_2026: Vec<String> = s2026.list_forms().into_iter().map(|f| f.id).collect();
    assert_eq!(
        forms_2026.len(),
        29,
        "unexpected 2026 form count: {forms_2026:?}"
    );
    for present in [
        "us.f1040",
        "us.sch1",
        "us.sch2",
        "us.sch3",
        "us.scha",
        "us.schb",
        "us.schc",
        "us.schd",
        "us.sche",
        "us.k1",
        "us.f8889",
        "us.f8606",
        "us.f8959",
        "us.f8960",
        "us.f4562",
        "us.f8283",
        "us.f8582",
        "us.f8829",
        "us.schh",
        "us.f5695",
        "us.f4797",
        "us.f8839",
        "us.f461",
        "us.f8814",
        "us.f8995a",
        "us.f8615",
        "us.f2555",
        "us.f8962",
        "us.f1116",
    ] {
        assert!(
            forms_2026.iter().any(|id| id == present),
            "expected {present} in 2026 forms: {forms_2026:?}"
        );
    }

    // 2025 retains all federal forms including Schedules A–D and Forms 8889/8606/8959/8960.
    let mut s2025 = Session::new();
    s2025
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    let forms_2025: Vec<String> = s2025.list_forms().into_iter().map(|f| f.id).collect();
    assert_eq!(forms_2025.len(), 29);
    for id in [
        "us.f8995a",
        "us.f1116",
        "us.k1",
        "us.f8962",
        "us.f4797",
        "us.f8829",
        "us.f461",
        "us.schh",
        "us.f5695",
        "us.f8839",
        "us.f8814",
        "us.f8615",
        "us.f2555",
    ] {
        assert!(
            forms_2025.iter().any(|f| f == id),
            "missing {id} in {forms_2025:?}"
        );
    }

    // PDF export is gated for 2026 with exact user-facing explanation.
    let tmp_pdf = std::env::temp_dir().join(format!("t4a-2026-gate-{}.pdf", std::process::id()));
    let pdf_err = s2026
        .export_pdf(ExportPdfRequest {
            path: tmp_pdf.to_string_lossy().into(),
        })
        .unwrap_err();
    assert_eq!(
        pdf_err.to_string(),
        "graph error: Official fillable IRS PDFs for tax year 2026 have not been published yet; paper-filing PDF export requires final 2026 forms."
    );
}

#[test]
fn ty2026_single_60k_charity_save_load_and_prior_year_carryover() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();

    session
        .set_fact(SetFactRequest {
            id: "us.filing_status".into(),
            value: Some(serde_json::json!("single")),
        })
        .unwrap();
    session
        .set_fact(SetFactRequest {
            id: "us.taxpayer.dob".into(),
            value: Some(serde_json::json!("1992-04-12")),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "60000.00".into())]),
        })
        .unwrap();

    assert_eq!(
        session
            .graph()
            .get_value("us.std_deduction.total")
            .as_money(),
        Some(m("16100"))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l15").as_money(),
        Some(m("43900"))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l16").as_money(),
        Some(m("5020"))
    );
    let diags = session.get_diagnostics().unwrap();
    assert!(
        diags
            .iter()
            .any(|d| { d.severity == Severity::Info && d.message.contains("$100,000") })
    );

    // Add § 170(p) non-itemizer cash charity ($1,500 -> capped at $1,000 -> flows into l14).
    session
        .set_fact(SetFactRequest {
            id: "us.charity.non_itemizer_cash".into(),
            value: Some(serde_json::json!("1500.00")),
        })
        .unwrap();
    assert_eq!(
        session
            .graph()
            .get_value("us.f1040.charity_non_itemizer")
            .as_money(),
        Some(m("1000"))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l14").as_money(),
        Some(m("17100"))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l15").as_money(),
        Some(m("42900"))
    );

    // Encrypted .t4a save/load round-trip preserves tax_year: 2026 and facts.
    let t4a_path = std::env::temp_dir().join(format!("t4a-2026-rt-{}.t4a", std::process::id()));
    let pass = "synthetic-test-passphrase-2026";
    session
        .save_return(SaveReturnRequest {
            path: t4a_path.to_string_lossy().into(),
            passphrase: Some(pass.into()),
        })
        .unwrap();

    let mut reopened = Session::new();
    let reopened_handle = reopened
        .open_return(OpenReturnRequest {
            path: t4a_path.to_string_lossy().into(),
            passphrase: Some(pass.into()),
        })
        .unwrap();
    let _ = std::fs::remove_file(&t4a_path);
    assert_eq!(reopened_handle.tax_year, 2026);
    assert_eq!(
        reopened
            .graph()
            .get_value("us.f1040.charity_non_itemizer")
            .as_money(),
        Some(m("1000"))
    );
    assert_eq!(
        reopened.graph().get_value("us.f1040.l14").as_money(),
        Some(m("17100"))
    );

    // 2025 -> 2026 prior-year capital loss carryover import via t4a_import.
    let mut s2025 = Session::new();
    s2025
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    s2025
        .apply_facts(BTreeMap::from([
            ("us.filing_status".into(), Value::Enum("single".into())),
            (
                "us.taxpayer.dob".into(),
                Value::Date("1992-04-12".parse().unwrap()),
            ),
            (
                "us.taxpayer.ssn_valid_for_employment".into(),
                Value::Bool(true),
            ),
            ("us.w2.0.owner".into(), Value::Enum("taxpayer".into())),
            ("us.w2.0.box1".into(), Value::Money(m("50000"))),
            ("us.capital_sales.0.term".into(), Value::Enum("long".into())),
            (
                "us.capital_sales.0.proceeds".into(),
                Value::Money(m("10000")),
            ),
            ("us.capital_sales.0.basis".into(), Value::Money(m("20000"))),
            (
                "us.capital_sales.0.records_complete".into(),
                Value::Bool(true),
            ),
            (
                "us.capital_sales.0.wash_sale_reviewed".into(),
                Value::Bool(true),
            ),
        ]))
        .unwrap();
    let bundle = t4a_import::extract_carryovers_from_session(&s2025);
    let cap = bundle
        .capital_loss
        .expect("capital loss carryover expected");
    assert_eq!(cap.long_term_carryover, m("7000"));

    // Import into 2026 session -> carries forward -$7,000 LT loss, deducting -$3,000 on Form 1040 l7a.
    let mut s2026_co = Session::new();
    s2026_co
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
    let mut carry_facts: BTreeMap<String, Value> = bundle
        .facts
        .into_iter()
        .filter(|(k, _)| k.starts_with("us.capital_loss.prior."))
        .collect();
    carry_facts.insert("us.filing_status".into(), Value::Enum("single".into()));
    carry_facts.insert("us.w2.0.owner".into(), Value::Enum("taxpayer".into()));
    carry_facts.insert("us.w2.0.box1".into(), Value::Money(m("50000")));
    s2026_co.apply_facts(carry_facts).unwrap();
    assert_eq!(
        s2026_co.graph().get_value("us.schd.l14").as_money(),
        Some(m("-7000"))
    );
    assert_eq!(
        s2026_co.graph().get_value("us.f1040.l7a").as_money(),
        Some(m("-3000"))
    );
}
