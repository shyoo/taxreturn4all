//! Integration tests verifying TY2025 PDF export & engine fixes (synthetic data only).

use serde_json::json;
use t4a_pdf::FieldMap;
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, NewReturnRequest, Session, SetFactRequest,
    export::extract_form_values,
};

fn new_session(states: &[&str]) -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: states.iter().map(|s| (*s).to_string()).collect(),
        })
        .unwrap();
    session
}

fn set(session: &mut Session, id: &str, value: serde_json::Value) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(value),
        })
        .unwrap_or_else(|e| panic!("set {id}: {e}"));
}

fn load_map(rel: &str) -> FieldMap {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    FieldMap::parse(&std::fs::read_to_string(root.join(rel)).unwrap()).unwrap()
}

fn all_months_family(session: &mut Session, owner: &str) {
    for month in [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ] {
        set(
            session,
            &format!("us.hsa.{owner}.months.{month}.coverage"),
            json!("family"),
        );
    }
}

#[test]
fn f8889_exports_per_owner_when_only_w2_code_w_present() {
    let mut session = new_session(&[]);
    set(&mut session, "us.filing_status", json!("mfj"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(&mut session, "id.taxpayer.name.first", json!("Alex"));
    set(&mut session, "id.taxpayer.name.last", json!("Morgan"));
    set(&mut session, "id.taxpayer.ssn", json!("000-00-0001")); // pii-ok: synthetic test SSN
    set(&mut session, "id.spouse.name.first", json!("Jordan"));
    set(&mut session, "id.spouse.name.last", json!("Morgan"));
    set(&mut session, "id.spouse.ssn", json!("000-00-0002")); // pii-ok: synthetic test SSN
    set(&mut session, "us.taxpayer.dob", json!("1985-05-01"));
    set(&mut session, "us.spouse.dob", json!("1986-06-01"));

    // Both spouses have employer HSA contributions (W-2 Code W) and $0 personal deduction (Line 13 == 0).
    for (owner, w2_w, alloc) in [
        ("taxpayer", "3000.00", "4275.00"),
        ("spouse", "2000.00", "4275.00"),
    ] {
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: owner.into(),
                boxes: [
                    ("1".into(), "100000.00".into()),
                    ("12a.code".into(), "W".into()),
                    ("12a.amount".into(), w2_w.into()),
                ]
                .into_iter()
                .collect(),
            })
            .unwrap();
        all_months_family(&mut session, owner);
        set(
            &mut session,
            &format!("us.hsa.{owner}.is_eligibility_confirmed"),
            json!(true),
        );
        set(
            &mut session,
            &format!("us.hsa.{owner}.family_allocation"),
            json!(alloc),
        );
        set(
            &mut session,
            &format!("us.hsa.{owner}.is_family_allocation_confirmed"),
            json!(true),
        );
    }

    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8889".to_string()),
        "forms={:?}",
        resp.forms
    );
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let mut full_text = String::new();
    for pno in doc.get_pages().keys() {
        full_text.push_str(&doc.extract_text(&[*pno]).unwrap_or_default());
        full_text.push('\n');
    }
    assert!(
        full_text.contains("3000"),
        "taxpayer W-2 Code W line 9 missing"
    );
    assert!(
        full_text.contains("2000"),
        "spouse W-2 Code W line 9 missing"
    );
    assert!(
        full_text.contains("Jordan Morgan"),
        "spouse Form 8889 copy missing"
    );
    assert!(
        full_text.contains("000000002"),
        "spouse SSN missing on Form 8889 copy"
    );

    // Verify Form 1040 dropout cyan background is stripped from exported package.
    let raw_str = String::from_utf8_lossy(&bytes);
    assert!(!raw_str.contains("0.863 1 0.984 rg"));
}

#[test]
fn f8606_exports_per_owner_for_clean_mfj_backdoor_roth() {
    let mut session = new_session(&[]);
    set(&mut session, "us.filing_status", json!("mfj"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(&mut session, "id.taxpayer.name.first", json!("Taylor"));
    set(&mut session, "id.taxpayer.name.last", json!("Reed"));
    set(&mut session, "id.taxpayer.ssn", json!("000-00-0011")); // pii-ok: synthetic test SSN
    set(&mut session, "id.spouse.name.first", json!("Casey"));
    set(&mut session, "id.spouse.name.last", json!("Reed"));
    set(&mut session, "id.spouse.ssn", json!("000-00-0012")); // pii-ok: synthetic test SSN
    set(&mut session, "us.taxpayer.dob", json!("1990-01-01"));
    set(&mut session, "us.spouse.dob", json!("1991-02-02"));
    set(&mut session, "us.w2.0.box1", json!("250000.00"));
    set(&mut session, "us.w2.0.box13.retirement_plan", json!(true));
    set(&mut session, "us.w2.1.owner", json!("spouse"));
    set(&mut session, "us.w2.1.box1", json!("150000.00"));
    set(&mut session, "us.w2.1.box13.retirement_plan", json!(true));

    for owner in ["taxpayer", "spouse"] {
        set(
            &mut session,
            &format!("us.ira_contributions.{owner}"),
            json!("7000.00"),
        );
        set(
            &mut session,
            &format!("us.ira.{owner}.prior_basis"),
            json!("0.00"),
        );
        set(
            &mut session,
            &format!("us.ira.{owner}.year_end_value"),
            json!("0.00"),
        );
        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: owner.into(),
                boxes: [
                    ("1".into(), "7000.00".into()),
                    ("2a".into(), "7000.00".into()),
                    ("7".into(), "2".into()),
                    ("7.ira_sep_simple".into(), "true".into()),
                    ("is_conversion".into(), "true".into()),
                ]
                .into_iter()
                .collect(),
            })
            .unwrap();
    }

    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8606".to_string()),
        "forms={:?}",
        resp.forms
    );
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    // Should contain 2 copies of 2-page Form 8606 (4 pages total for f8606).
    let mut f8606_pages_with_ratio = 0;
    let mut saw_spouse = false;
    for pno in doc.get_pages().keys() {
        let txt = doc.extract_text(&[*pno]).unwrap_or_default();
        if txt.contains("0000") && txt.contains("7000") {
            f8606_pages_with_ratio += 1;
        }
        if txt.contains("Casey Reed") && txt.contains("000000012") && txt.contains("7000") {
            saw_spouse = true;
        }
    }
    assert_eq!(
        f8606_pages_with_ratio, 2,
        "expected 2 Form 8606 copies with ratio 1.0000"
    );
    assert!(saw_spouse, "expected spouse Form 8606 copy");
}

#[test]
fn f8995a_exports_when_active_and_omits_manual_attach_note() {
    let mut session = new_session(&[]);
    set(&mut session, "us.filing_status", json!("mfj"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(&mut session, "id.taxpayer.name.first", json!("Sam"));
    set(&mut session, "id.taxpayer.name.last", json!("Lee"));
    set(&mut session, "id.taxpayer.ssn", json!("000-00-0021")); // pii-ok: synthetic test SSN
    set(&mut session, "us.w2.0.box1", json!("450000.00"));
    set(&mut session, "us.1099-div.0.box1a", json!("1000.00"));
    set(&mut session, "us.1099-div.0.box5", json!("1000.00"));

    assert_eq!(
        session.graph().get_value("us.f8995a.active"),
        &t4a_graph::Value::Bool(true)
    );
    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8995a".to_string()),
        "forms={:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"f8995".to_string()),
        "should not also export f8995"
    );

    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let cover_text = doc.extract_text(&[1]).unwrap_or_default();
    assert!(
        !cover_text.contains("Attach Form 8995-A (computed values are shown"),
        "manual-attach note should be removed when f8995a is printed"
    );
    let mut saw_qbi_200 = false;
    for pno in doc.get_pages().keys() {
        let txt = doc.extract_text(&[*pno]).unwrap_or_default();
        if txt.contains("8995-A") && txt.contains("200") {
            saw_qbi_200 = true;
        }
    }
    assert!(
        saw_qbi_200,
        "Form 8995-A PDF must print computed $200 Line 39 deduction"
    );
}

#[test]
fn ca_schd_exports_with_line1_rows_and_schca_l7a() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    set(&mut session, "us.filing_status", json!("single"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("single"),
    );
    set(&mut session, "ca.health_coverage.full_year", json!(true));
    set(&mut session, "id.taxpayer.name.first", json!("Pat"));
    set(&mut session, "id.taxpayer.name.last", json!("Kim"));
    set(&mut session, "id.taxpayer.ssn", json!("000-00-0031")); // pii-ok: synthetic test SSN
    set(&mut session, "us.w2.0.box1", json!("80000.00"));
    set(&mut session, "us.w2.0.box15", json!("CA"));
    set(&mut session, "ca.hsa.capital_gain", json!("1200.00"));

    assert_eq!(
        session.graph().get_value("ca.schd.required"),
        &t4a_graph::Value::Bool(true)
    );
    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.iter().filter(|f| f.as_str() == "schd").count() == 1,
        "CA Schedule D should export when ca.schd.required is true: forms={:?}",
        resp.forms
    );
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let mut saw_hsa_gain = false;
    for pno in doc.get_pages().keys() {
        let txt = doc.extract_text(&[*pno]).unwrap_or_default();
        if txt.contains("HSA capital gain") && txt.contains("1200") {
            saw_hsa_gain = true;
        }
    }
    assert!(
        saw_hsa_gain,
        "CA Schedule D PDF should print HSA capital gain Line 1 row"
    );
    // Ensure a capital-sale doc triggers CA Schedule D export cleanly too when basis differs.
    session
        .add_document(AddDocumentRequest {
            kind: "capital-sale".into(),
            boxes: [
                ("description".into(), "Index ETF".into()),
                ("proceeds".into(), "5000.00".into()),
                ("basis".into(), "4000.00".into()),
                ("ca_basis".into(), "3500.00".into()),
                ("term".into(), "long".into()),
            ]
            .into_iter()
            .collect(),
            owner: "taxpayer".into(),
        })
        .unwrap();
    let map = load_map("forms/2025/caschd.fields.toml");
    let vals = extract_form_values(&session, &map);
    assert!(
        matches!(vals.get("ca.schd.l1.a.a"), Some(t4a_pdf::Value::Text(s)) if s == "Index ETF")
    );
}

#[test]
fn ca_schd_1099b_correct_basis_avoids_spurious_adjustment_and_fills_line1() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    set(&mut session, "us.filing_status", json!("mfj"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(&mut session, "ca.health_coverage.full_year", json!(true));
    session
        .add_document(AddDocumentRequest {
            kind: "1099-b".into(),
            boxes: [
                ("1a".into(), "RSU Sale".into()),
                ("1d".into(), "10000.00".into()),
                ("1e".into(), "0.00".into()),
                ("5".into(), "true".into()),
                ("12".into(), "false".into()),
                ("2".into(), "long".into()),
                ("correct_basis".into(), "9500.00".into()),
                ("records_complete".into(), "true".into()),
                ("wash_sale_reviewed".into(), "true".into()),
            ]
            .into_iter()
            .collect(),
            owner: "taxpayer".into(),
        })
        .unwrap();

    assert_eq!(
        session.graph().get_value("ca.schd.l1.e"),
        &t4a_graph::Value::Money(t4a_money::Money::from_dollars(500))
    );
    assert_eq!(
        session.graph().get_value("ca.schd.l12a"),
        &t4a_graph::Value::Money(t4a_money::Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("ca.schd.l12b"),
        &t4a_graph::Value::Money(t4a_money::Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("ca.schca.l7a.c"),
        &t4a_graph::Value::Money(t4a_money::Money::ZERO)
    );

    let map = load_map("forms/2025/caschd.fields.toml");
    let vals = extract_form_values(&session, &map);
    assert!(matches!(vals.get("ca.schd.l1.a.a"), Some(t4a_pdf::Value::Text(s)) if s == "RSU Sale"));
    assert!(matches!(
        vals.get("ca.schd.l1.a.b"),
        Some(t4a_pdf::Value::Money(m)) if *m == t4a_money::Money::from_dollars(10_000)
    ));
    assert!(matches!(
        vals.get("ca.schd.l1.a.c"),
        Some(t4a_pdf::Value::Money(m)) if *m == t4a_money::Money::from_dollars(9_500)
    ));
    assert!(matches!(
        vals.get("ca.schd.l1.a.e"),
        Some(t4a_pdf::Value::Money(m)) if *m == t4a_money::Money::from_dollars(500)
    ));
}

#[test]
fn schc_header_checkboxes_bridge_from_canonical_facts() {
    let mut session = new_session(&[]);
    set(&mut session, "us.filing_status", json!("single"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("single"),
    );
    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.schc".into(),
        })
        .unwrap();
    set(&mut session, "us.schc.0.gross_receipts", json!("1000.00"));
    set(&mut session, "us.schc.0.exp.l8", json!("2500.00"));
    set(&mut session, "us.schc.0.accounting_method", json!("cash"));
    set(
        &mut session,
        "us.schc.0.materially_participated",
        json!(true),
    );
    set(&mut session, "us.schc.0.started_or_acquired", json!(true));
    set(&mut session, "us.schc.0.made_1099_payments", json!(false));
    set(&mut session, "us.schc.0.at_risk_all", json!(true));

    let map = load_map("forms/2025/schc.fields.toml");
    let vals = t4a_session::export::extract_form_values_for_instance(&session, &map, Some(0));
    for key in [
        "us.schc.l0.accounting.cash",
        "us.schc.l0.participation.yes",
        "us.schc.l0.new",
        "us.schc.l0.payment.no",
        "us.schc.l32a",
    ] {
        assert!(
            matches!(vals.get(key), Some(t4a_pdf::Value::Checkbox(true))),
            "expected {key} to be checked, got {:?}",
            vals.get(key)
        );
    }
    assert!(!vals.contains_key("us.schc.l0.filed.yes"));
    assert!(!vals.contains_key("us.schc.l0.filed.no"));
}

#[test]
fn f1040_and_f1040sr_emit_no_dependent_rows_when_disqualified() {
    let mut session = new_session(&[]);
    set(&mut session, "us.filing_status", json!("mfj"));
    set(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(
        &mut session,
        "us.spouse.can_be_claimed_as_dependent",
        json!(true),
    );
    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.person".into(),
        })
        .unwrap();
    set(&mut session, "us.person.0.relationship", json!("son"));
    set(&mut session, "us.person.0.dob", json!("2015-05-05"));
    set(
        &mut session,
        "us.person.0.months_lived_with_taxpayer",
        json!(12),
    );
    set(&mut session, "us.person.0.citizenship", json!("us_citizen"));
    set(&mut session, "id.dependent.0.name.first", json!("Chris"));
    set(&mut session, "id.dependent.0.name.last", json!("Morgan"));
    set(&mut session, "id.dependent.0.ssn", json!("000-00-0099")); // pii-ok: synthetic test SSN

    assert_eq!(
        session.graph().get_value("us.dependents.count"),
        &t4a_graph::Value::Integer(0)
    );
    for rel in [
        "forms/2025/f1040.fields.toml",
        "forms/2025/f1040sr.fields.toml",
    ] {
        let map = load_map(rel);
        let vals = extract_form_values(&session, &map);
        let leaked: Vec<_> = vals
            .keys()
            .filter(|k| k.starts_with("id.dependent.") || k.starts_with("us.f1040.l0.dependent."))
            .collect();
        assert!(
            leaked.is_empty(),
            "{rel} leaked dependent fields: {leaked:?}"
        );
    }
}

#[test]
fn ca_schca_part2_side5_and_side6_export_and_reconcile() {
    use std::collections::BTreeMap;
    use t4a_session::ExportPdfRequest;

    let set_base_identity = |session: &mut Session| {
        set(session, "id.taxpayer.name.first", json!("Casey"));
        set(session, "id.taxpayer.name.last", json!("Rivera"));
        set(session, "id.taxpayer.ssn", json!("000-00-0101")); // pii-ok: synthetic test SSN
        set(session, "id.taxpayer.dob", json!("1984-03-10"));
        set(session, "id.address.street", json!("100 Synthetic Way"));
        set(session, "id.address.city", json!("Sacramento"));
        set(session, "id.address.state", json!("CA"));
        set(session, "id.address.zip", json!("95814"));
        set(session, "id.w2.0.employer.ein", json!("12-3456789")); // pii-ok: synthetic test EIN
        set(session, "id.w2.0.employer.name", json!("Example Corp"));
        set(
            session,
            "us.taxpayer.marital_status_dec31",
            json!("married"),
        );
        set(session, "us.taxpayer.dob", json!("1984-03-10"));
        set(session, "us.taxpayer.ssn_valid_for_employment", json!(true));
        set(session, "us.eic.opt_out", json!(true));
        set(session, "ca.health_coverage.full_year", json!(true));
        set(session, "ca.ftb3514.opt_out", json!(true));
    };

    let parse_i64 = |v: &BTreeMap<String, String>, k: &str| -> i64 {
        v.get(k)
            .unwrap_or_else(|| panic!("missing extracted PDF field {k}; keys={:?}", v.keys()))
            .replace(',', "")
            .parse::<i64>()
            .unwrap_or_else(|e| panic!("bad int on {k}={:?}: {e}", v.get(k)))
    };

    // Case 1: High-income MFJ above SALT cap AND above CA Line 29 phase-out threshold ($504,411).
    // Federal takes $31,500 standard deduction while CA itemizes -> 5000 CB checked.
    let mut s1 = new_session(&["ca"]);
    set_base_identity(&mut s1);
    set(&mut s1, "us.filing_status", json!("mfj"));
    set(&mut s1, "id.spouse.name.first", json!("Riley"));
    set(&mut s1, "id.spouse.name.last", json!("Rivera"));
    set(&mut s1, "id.spouse.ssn", json!("000-00-0102")); // pii-ok: synthetic test SSN
    set(&mut s1, "id.spouse.dob", json!("1985-07-20"));
    set(&mut s1, "us.spouse.dob", json!("1985-07-20"));
    set(&mut s1, "us.spouse.ssn_valid_for_employment", json!(true));

    s1.add_document(AddDocumentRequest {
        kind: "w2".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([
            ("1".into(), "560000.00".into()),
            ("2".into(), "110000.00".into()),
            ("15".into(), "CA".into()),
            ("16".into(), "560000.00".into()),
            ("17".into(), "42000.00".into()),
        ]),
    })
    .unwrap();
    set(&mut s1, "us.scha.taxes.real_estate", json!("14000.00"));
    set(&mut s1, "us.scha.taxes.personal_property", json!("1200.00"));
    set(&mut s1, "us.scha.mortgage.is_eligible", json!(true));
    set(
        &mut s1,
        "us.scha.mortgage.newer_acquisition_average",
        json!("700000.00"),
    );
    s1.add_document(AddDocumentRequest {
        kind: "1098".into(),
        owner: "joint".into(),
        boxes: BTreeMap::from([
            ("1".into(), "5000.00".into()),
            ("2".into(), "700000.00".into()),
        ]),
    })
    .unwrap();
    // Amortized refinance points -> Schedule A Line 8c ($240 = $7,200 * 12 / 360)
    set(
        &mut s1,
        "us.scha.mortgage.points.0.is_eligible",
        json!(true),
    );
    set(
        &mut s1,
        "us.scha.mortgage.points.0.is_reported",
        json!(false),
    );
    set(
        &mut s1,
        "us.scha.mortgage.points.0.is_same_lender_refinance",
        json!(false),
    );
    set(&mut s1, "us.scha.mortgage.points.0.has_ended", json!(false));
    set(&mut s1, "us.scha.mortgage.points.0.paid", json!("7200.00"));
    set(&mut s1, "us.scha.mortgage.points.0.term_months", json!(360));
    set(
        &mut s1,
        "us.scha.mortgage.points.0.payments_this_year",
        json!(12),
    );
    set(
        &mut s1,
        "us.scha.mortgage.points.0.previously_deducted",
        json!("0.00"),
    );
    set(
        &mut s1,
        "us.scha.charity.cash_first.0.amount",
        json!("1500.00"),
    );
    set(
        &mut s1,
        "us.scha.charity.cash_first.0.benefits",
        json!("0.00"),
    );
    set(
        &mut s1,
        "us.scha.charity.cash_first.0.is_eligible",
        json!(true),
    );
    set(
        &mut s1,
        "us.scha.charity.cash_first.0.has_acknowledgment",
        json!(true),
    );

    let dir = std::env::temp_dir().join(format!("t4a_schca_s2_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let pdf1_path = std::env::var("T4A_SAVE_SCHCA_TEST_PDF")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| dir.join("case1_high_income.pdf"));
    let resp1 = s1
        .export_pdf(ExportPdfRequest {
            path: pdf1_path.to_str().unwrap().into(),
        })
        .unwrap();
    assert!(resp1.forms.contains(&"schca".into()), "{:?}", resp1.forms);

    let doc1 = lopdf::Document::load(&pdf1_path).unwrap();
    let ext1 = t4a_extract::extract_document(&doc1).expect("extract case1");
    let v1 = &ext1.values;

    // Side 5: 5000 CB, Taxes (5a-5e, 7) with SALT cap addback, Interest (8a, 8c, 8e, 10)
    assert_eq!(
        v1.get("ca.schca.s2.l0.not_itemized_federal")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(parse_i64(v1, "ca.schca.s2.l5a.a"), 42000);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l5a.b"), 42000);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l5b.a"), 14000);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l5c.a"), 1200);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l5d.a"), 57200);
    let l5e_a = parse_i64(v1, "ca.schca.s2.l5e.a");
    let l5e_b = parse_i64(v1, "ca.schca.s2.l5e.b");
    let l5e_c = parse_i64(v1, "ca.schca.s2.l5e.c");
    assert!(
        l5e_a < 57200 && l5e_c > 0,
        "expected SALT cap addback: 5e=({l5e_a}, {l5e_b}, {l5e_c})"
    );
    assert_eq!(l5e_a - l5e_b + l5e_c, 15200);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l7.a"), l5e_a);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l7.b"), 42000);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l7.c"), l5e_c);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l8a.a"), 5000);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l8c.a"), 240);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l8e.a"), 5240);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l10.a"), 5240);

    // Side 6: Charity (11, 14), Totals (17, 18), Final (26, 28, 29 phase-out, 30 == Form 540 L18)
    assert_eq!(parse_i64(v1, "ca.schca.s2.l11.a"), 1500);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l14.a"), 1500);
    let l17_a = parse_i64(v1, "ca.schca.s2.l17.a");
    let l17_b = parse_i64(v1, "ca.schca.s2.l17.b");
    let l17_c = parse_i64(v1, "ca.schca.s2.l17.c");
    let l18 = parse_i64(v1, "ca.schca.s2.l18");
    assert_eq!(l17_a - l17_b + l17_c, l18);
    assert_eq!(l18, 15200 + 5240 + 1500);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l26"), l18);
    assert_eq!(parse_i64(v1, "ca.schca.s2.l28"), l18);
    let l29 = parse_i64(v1, "ca.schca.s2.l29");
    let l30 = parse_i64(v1, "ca.schca.s2.l30");
    assert!(
        l29 < l18,
        "expected CA Line 29 phase-out: l29={l29}, l18={l18}"
    );
    assert_eq!(l30, l29);
    assert_eq!(l30, parse_i64(v1, "ca.f540.l18"));

    // Case 2: Single below SALT cap with medical > 7.5% AGI, foreign property tax (Line 6),
    // CA > Fed mortgage interest (Line 8a.c / 8e.c / 10.c), and CA misc expenses (Lines 19-25).
    let mut s2 = new_session(&["ca"]);
    set_base_identity(&mut s2);
    set(&mut s2, "us.filing_status", json!("single"));
    set(
        &mut s2,
        "us.taxpayer.marital_status_dec31",
        json!("never_married"),
    );
    s2.add_document(AddDocumentRequest {
        kind: "w2".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([
            ("1".into(), "100000.00".into()),
            ("2".into(), "15000.00".into()),
            ("15".into(), "CA".into()),
            ("16".into(), "100000.00".into()),
            ("17".into(), "5000.00".into()),
        ]),
    })
    .unwrap();
    set(&mut s2, "us.scha.medical.0.paid", json!("10000.00"));
    set(&mut s2, "us.scha.medical.0.is_eligible", json!(true));
    set(&mut s2, "ca.hsa.medical_expenses", json!("500.00"));
    set(&mut s2, "us.scha.taxes.real_estate", json!("4000.00"));
    set(
        &mut s2,
        "ca.itemized.foreign_property_taxes",
        json!("800.00"),
    );
    set(&mut s2, "us.scha.mortgage.is_eligible", json!(true));
    set(
        &mut s2,
        "us.scha.mortgage.newer_acquisition_average",
        json!("900000.00"),
    );
    s2.add_document(AddDocumentRequest {
        kind: "1098".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([
            ("1".into(), "18000.00".into()),
            ("2".into(), "900000.00".into()),
        ]),
    })
    .unwrap();
    set(&mut s2, "ca.itemized.mortgage_interest", json!("18000.00"));
    set(
        &mut s2,
        "ca.itemized.mortgage_eligibility_confirmed",
        json!(true),
    );
    set(&mut s2, "ca.itemized.employee_expenses", json!("2500.00"));
    set(&mut s2, "ca.itemized.tax_preparation_fees", json!("500.00"));

    let pdf2_path = std::env::var("T4A_SAVE_SCHCA_CASE2_PDF")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| dir.join("case2_medical_misc.pdf"));
    s2.export_pdf(ExportPdfRequest {
        path: pdf2_path.to_str().unwrap().into(),
    })
    .unwrap();
    let doc2 = lopdf::Document::load(&pdf2_path).unwrap();
    let ext2 = t4a_extract::extract_document(&doc2).expect("extract case2");
    let v2 = &ext2.values;

    assert_eq!(parse_i64(v2, "ca.schca.s2.l1.a"), 10000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l2.a"), 100000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l3.a"), 7500);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l4.a"), 2500);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l4.c"), 500);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l5d.a"), 9000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l5e.a"), 9000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l5e.b"), 5000);
    assert_eq!(v2.get("ca.schca.s2.l5e.c"), None);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l6.c"), 800);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l7.a"), 9000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l7.b"), 5000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l7.c"), 800);
    // IRS Pub. 936 ratio rounds to 4 decimal places: 750,000 / 900,000 = 0.8333 -> 18,000 * 0.8333 = 14,994
    assert_eq!(parse_i64(v2, "ca.schca.s2.l8a.a"), 14994);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l8a.c"), 3006);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l8e.c"), 3006);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l10.a"), 14994);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l10.c"), 3006);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l19"), 2500);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l20"), 500);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l22"), 3000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l23"), 100000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l24"), 2000);
    assert_eq!(parse_i64(v2, "ca.schca.s2.l25"), 1000);
    assert_eq!(
        parse_i64(v2, "ca.schca.s2.l17.a") - parse_i64(v2, "ca.schca.s2.l17.b")
            + parse_i64(v2, "ca.schca.s2.l17.c"),
        parse_i64(v2, "ca.schca.s2.l18")
    );
    assert_eq!(
        parse_i64(v2, "ca.schca.s2.l26"),
        parse_i64(v2, "ca.schca.s2.l18") + 1000
    );
    assert_eq!(
        parse_i64(v2, "ca.schca.s2.l30"),
        parse_i64(v2, "ca.f540.l18")
    );
    // Text fields (e.g. Line 6 type) are verified via PDF extracted text.
    let page_nums: Vec<u32> = doc2.get_pages().keys().copied().collect();
    let case2_text = doc2.extract_text(&page_nums).unwrap_or_default();
    assert!(
        case2_text.contains("Foreign property taxes"),
        "expected Line 6 description text in exported PDF"
    );

    if std::env::var("T4A_SAVE_SCHCA_TEST_PDF").is_err()
        && std::env::var("T4A_SAVE_SCHCA_CASE2_PDF").is_err()
    {
        let _ = std::fs::remove_dir_all(&dir);
    }
}
