//! Integration tests for New York TY2025 PDF export, encrypted save/reopen,
//! and round-trip extraction (Wave 4 / Piece G).

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::Document;
use t4a_pdf::{FieldMap, fill, read_values};
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, GetFormRequest,
    GetInterviewRequest, NewReturnRequest, OpenReturnRequest, SaveReturnRequest, Session,
    SetFactRequest,
};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn resolve_map_pdf(root: &std::path::Path, map_pdf: &str) -> PathBuf {
    if let Some(rel) = map_pdf.strip_prefix("research/cache/") {
        let bundled = root.join("forms/official/2025").join(rel);
        if bundled.exists() {
            return bundled;
        }
    }
    root.join(map_pdf)
}

fn set_str(session: &mut Session, id: &str, val: &str) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(serde_json::Value::String(val.into())),
        })
        .unwrap();
}

fn set_bool(session: &mut Session, id: &str, val: bool) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(serde_json::Value::Bool(val)),
        })
        .unwrap();
}

fn set_int(session: &mut Session, id: &str, val: i64) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(serde_json::json!(val)),
        })
        .unwrap();
}

fn set_money(session: &mut Session, id: &str, val: &str) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(serde_json::json!(val)),
        })
        .unwrap();
}

#[test]
fn test_ny_export_n1_refund() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status facts
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1990-05-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Jane");
    set_str(&mut session, "id.taxpayer.name.last", "Doe");
    set_str(&mut session, "id.taxpayer.ssn", "123-45-6789"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1990-05-15");

    set_str(&mut session, "id.address.street", "100 State St");
    set_str(&mut session, "id.address.city", "Albany");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12207");

    set_str(&mut session, "ny.county", "Albany");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Albany City School District",
    );
    set_str(&mut session, "ny.school_district.code", "011");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Acme Corp");
    set_str(&mut session, "id.1099-int.0.payer.ein", "98-7654321"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-int.0.payer.name",
        "First National Bank",
    );

    // W-2: wages $48,250, federal withholding $4,000 (refund), NY withholding $2,100
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "48250.00".into()),
                ("2".into(), "4000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "48250.00".into()),
                ("17".into(), "2100.00".into()),
            ]),
        })
        .unwrap();

    // 1099-INT: taxable interest $150
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "150.00".into())]),
        })
        .unwrap();

    // Encrypted save & reload verification
    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_n1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let save_path = temp_dir.join("n1_encrypted.t4a");
    let save_path_str = save_path.to_str().unwrap().to_string();
    let passphrase = "test-passphrase-n1";

    session
        .save_return(SaveReturnRequest {
            path: save_path_str.clone(),
            passphrase: Some(passphrase.to_string()),
        })
        .unwrap();

    // Verify raw file is encrypted and does not leak identity PII
    let raw = std::fs::read(&save_path).unwrap();
    assert_eq!(&raw[..10], t4a_session::MAGIC_HEADER_V2);
    let raw_str = String::from_utf8_lossy(&raw);
    assert!(!raw_str.contains("123-45-6789")); /* pii-ok: synthetic test fixture fake ssn */
    assert!(!raw_str.contains("Jane"));
    assert!(!raw_str.contains("Doe"));

    // Reopen with passphrase
    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: save_path_str,
            passphrase: Some(passphrase.to_string()),
        })
        .unwrap();

    // Export PDF
    let export_path = temp_dir.join("n1_export.pdf");
    let resp = match reopened.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    // Exported forms must be ["f1040", "it201", "it2"]
    assert_eq!(resp.forms, vec!["f1040", "it201", "it2"]);

    // Load exported PDF
    let doc = Document::load(&export_path).unwrap();

    // Verify NY Cover contains PO BOX 61000, ALBANY NY 12261-0001
    let mut found_cover = false;
    for (_page_num, page_id) in doc.get_pages() {
        if let Ok(content) = doc.get_page_content(page_id) {
            let content_str = String::from_utf8_lossy(&content);
            if content_str.contains("PO BOX 61000") && content_str.contains("ALBANY NY 12261-0001")
            {
                found_cover = true;
                break;
            }
        }
    }
    assert!(
        found_cover,
        "NY cover letter with PO BOX 61000, ALBANY NY 12261-0001 not found"
    );

    // Perform round-trip extraction using t4a_extract::extract_document
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it201.l1").map(|s| s.as_str()), Some("48250"));
    assert_eq!(v.get("ny.it201.l33").map(|s| s.as_str()), Some("48400"));
    assert_eq!(v.get("ny.it201.l34").map(|s| s.as_str()), Some("8000"));
    assert_eq!(v.get("ny.it201.l39").map(|s| s.as_str()), Some("2059"));
    assert_eq!(v.get("ny.it201.l72").map(|s| s.as_str()), Some("2100"));
    assert_eq!(v.get("ny.it201.l77").map(|s| s.as_str()), Some("41"));
    assert_eq!(v.get("ny.it2.0.l1").map(|s| s.as_str()), Some("48250"));
    assert_eq!(v.get("ny.it2.0.l17a").map(|s| s.as_str()), Some("2100"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_n3_balance_due() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status facts
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1985-03-20");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "John");
    set_str(&mut session, "id.taxpayer.name.last", "Smith");
    set_str(&mut session, "id.taxpayer.ssn", "987-65-4321"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1985-03-20");

    set_str(&mut session, "id.address.street", "500 Main St");
    set_str(&mut session, "id.address.city", "Buffalo");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "14201");

    set_str(&mut session, "ny.county", "Erie");
    set_str(&mut session, "ny.school_district.name", "Buffalo");
    set_str(&mut session, "ny.school_district.code", "073");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Empire State Consulting",
    );

    // W-2: wages $130,000, federal withholding $0 (balance due -> f1040v), NY withholding $6,850
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "130000.00".into()),
                ("2".into(), "0.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "130000.00".into()),
                ("17".into(), "6850.00".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_n3_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("n3_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    // Exported forms must be ["f1040", "f1040v", "it201", "it2", "it201v"]
    assert_eq!(
        resp.forms,
        vec!["f1040", "f1040v", "it201", "it2", "it201v"]
    );

    // Load exported PDF
    let doc = Document::load(&export_path).unwrap();

    // Verify NY Cover contains PO BOX 15555, ALBANY NY 12212-5555
    let mut found_cover = false;
    for (_page_num, page_id) in doc.get_pages() {
        if let Ok(content) = doc.get_page_content(page_id) {
            let content_str = String::from_utf8_lossy(&content);
            if content_str.contains("PO BOX 15555") && content_str.contains("ALBANY NY 12212-5555")
            {
                found_cover = true;
                break;
            }
        }
    }
    assert!(
        found_cover,
        "NY cover letter with PO BOX 15555, ALBANY NY 12212-5555 not found"
    );

    // Perform round-trip extraction using t4a_extract::extract_document
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it201.l39").map(|s| s.as_str()), Some("7006"));
    assert_eq!(v.get("ny.it201.l80").map(|s| s.as_str()), Some("156"));
    assert_eq!(v.get("ny.it201v.l1").map(|s| s.as_str()), Some("156"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_n4_retiree_1099r() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status facts
    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ny.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1959-04-10");
    set_str(&mut session, "us.spouse.dob", "1959-07-22");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Robert");
    set_str(&mut session, "id.taxpayer.name.last", "Doe");
    set_str(&mut session, "id.taxpayer.ssn", "123-45-6789"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1959-04-10");

    set_str(&mut session, "id.spouse.name.first", "Mary");
    set_str(&mut session, "id.spouse.name.last", "Doe");
    set_str(&mut session, "id.spouse.ssn", "987-65-4321"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.dob", "1959-07-22");

    set_str(&mut session, "id.address.street", "200 Salina St");
    set_str(&mut session, "id.address.city", "Syracuse");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "13202");

    set_str(&mut session, "ny.county", "Onondaga");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Syracuse City School District",
    );
    set_str(&mut session, "ny.school_district.code", "541");

    set_str(
        &mut session,
        "id.1099-r.0.payer.name",
        "New York State and Local Retirement System",
    );
    set_str(&mut session, "id.1099-r.0.payer.ein", "11-1111111"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-r.1.payer.name",
        "Synthetic Vanguard Fiduciary Trust",
    );
    set_str(&mut session, "id.1099-r.1.payer.ein", "22-2222222"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-int.0.payer.name",
        "Synthetic First National Bank",
    );
    set_str(&mut session, "id.1099-int.0.payer.ein", "99-9999999"); /* pii-ok: synthetic test fixture fake ein */

    // 1099-INT: interest $20,000
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "20000.00".into())]),
        })
        .unwrap();

    // 1099-R #0: NYS pension $4,000, NY withholding $100
    session
        .add_document(AddDocumentRequest {
            kind: "1099-r".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "4000.00".into()),
                ("2a".into(), "4000.00".into()),
                ("7".into(), "7".into()),
                ("7.ira_sep_simple".into(), "false".into()),
                ("14".into(), "100.00".into()),
                ("15".into(), "NY".into()),
            ]),
        })
        .unwrap();

    // 1099-R #1: Traditional IRA / private pension $3,000, NY withholding $50
    session
        .add_document(AddDocumentRequest {
            kind: "1099-r".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "3000.00".into()),
                ("2a".into(), "3000.00".into()),
                ("7".into(), "7".into()),
                ("7.ira_sep_simple".into(), "false".into()),
                ("14".into(), "50.00".into()),
                ("15".into(), "NY".into()),
            ]),
        })
        .unwrap();

    // SSA-1099: Social Security benefits $16,000
    session
        .add_document(AddDocumentRequest {
            kind: "ssa-1099".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("3".into(), "16000.00".into()),
                ("4".into(), "0.00".into()),
                ("5".into(), "16000.00".into()),
            ]),
        })
        .unwrap();

    // NY Subtractions / Exclusions
    session
        .set_fact(SetFactRequest {
            id: "ny.pension_nys_govt".into(),
            value: Some(serde_json::json!("4000.00")),
        })
        .unwrap();
    session
        .set_fact(SetFactRequest {
            id: "ny.pension_exclusion_taxpayer".into(),
            value: Some(serde_json::json!("3000.00")),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_n4_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("n4_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert_eq!(
        resp.forms,
        vec!["f1040", "sch1a", "schb", "it201", "it1099r"]
    );

    // Load exported PDF
    let doc = Document::load(&export_path).unwrap();

    // Verify Federal Cover contains Kansas City, MO 64999-0002 (IRS 1040 Instructions p. 126)
    let mut found_fed_cover = false;
    for (_page_num, page_id) in doc.get_pages() {
        if let Ok(content) = doc.get_page_content(page_id) {
            let content_str = String::from_utf8_lossy(&content);
            if content_str.contains("Kansas City") && content_str.contains("64999-0002") {
                found_fed_cover = true;
                break;
            }
        }
    }
    assert!(
        found_fed_cover,
        "Federal cover letter with Kansas City, MO 64999-0002 not found"
    );

    // Perform round-trip extraction using t4a_extract::extract_document
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it201.l33").map(|s| s.as_str()), Some("20000"));
    assert_eq!(v.get("ny.it201.l34").map(|s| s.as_str()), Some("16050"));
    assert_eq!(v.get("ny.it201.l39").map(|s| s.as_str()), Some("159"));
    assert_eq!(v.get("ny.it201.l40").map(|s| s.as_str()), Some("25"));
    assert_eq!(v.get("ny.it201.l44").map(|s| s.as_str()), Some("134"));
    assert_eq!(v.get("ny.it201.l72").map(|s| s.as_str()), Some("150"));
    assert_eq!(v.get("ny.it201.l77").map(|s| s.as_str()), Some("16"));

    // Form IT-1099-R lines
    assert_eq!(v.get("ny.it1099r.0.l1").map(|s| s.as_str()), Some("4000"));
    assert_eq!(v.get("ny.it1099r.0.l2a").map(|s| s.as_str()), Some("4000"));
    assert_eq!(v.get("ny.it1099r.0.l14").map(|s| s.as_str()), Some("100"));
    assert_eq!(v.get("ny.it1099r.1.l1").map(|s| s.as_str()), Some("3000"));
    assert_eq!(v.get("ny.it1099r.1.l2a").map(|s| s.as_str()), Some("3000"));
    assert_eq!(v.get("ny.it1099r.1.l14").map(|s| s.as_str()), Some("50"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nyc1_single_resident() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1995-06-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Alex");
    set_str(&mut session, "id.taxpayer.name.last", "Rivera");
    set_str(&mut session, "id.taxpayer.ssn", "111-22-3333"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1995-06-15");

    set_str(&mut session, "id.address.street", "350 5th Ave");
    set_str(&mut session, "id.address.city", "New York");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "10118");

    set_str(&mut session, "ny.county", "New York");
    set_str(
        &mut session,
        "ny.school_district.name",
        "New York City Public Schools",
    );
    set_str(&mut session, "ny.school_district.code", "001");
    set_bool(&mut session, "ny.nyc.full_year_resident", true);
    set_int(&mut session, "ny.nyc.months_lived_taxpayer", 12);

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Synthetic Gotham Consulting LLC",
    );
    set_str(&mut session, "id.1099-int.0.payer.ein", "98-7654321"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-int.0.payer.name",
        "Synthetic Manhattan Bank",
    );

    // W-2: wages $48,000, federal withholding $4,200, NY withholding $2,100, NYC withholding $1,400
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "48000.00".into()),
                ("2".into(), "4200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "48000.00".into()),
                ("17".into(), "2100.00".into()),
                ("18".into(), "48000.00".into()),
                ("19".into(), "1400.00".into()),
                ("20".into(), "NYC".into()),
            ]),
        })
        .unwrap();

    // 1099-INT: taxable interest $250
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "250.00".into())]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nyc1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nyc1_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    // Must be ["f1040", "it201", "it2"] -- it1099r MUST NOT be included!
    assert_eq!(resp.forms, vec!["f1040", "it201", "it2"]);

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it201.l47").map(|s| s.as_str()), Some("40250"));
    assert_eq!(v.get("ny.it201.l47a").map(|s| s.as_str()), Some("1441"));
    assert_eq!(v.get("ny.it201.l49").map(|s| s.as_str()), Some("1441"));
    assert_eq!(v.get("ny.it201.l61").map(|s| s.as_str()), Some("3492"));
    assert_eq!(v.get("ny.it201.l69").map(|s| s.as_str()), Some("63"));
    assert_eq!(v.get("ny.it201.l69a").map(|s| s.as_str()), Some("85"));
    assert_eq!(v.get("ny.it201.l73").map(|s| s.as_str()), Some("1400"));
    assert_eq!(v.get("ny.it201.l77").map(|s| s.as_str()), Some("156"));

    // Verify filled form values via read_values
    let root = fixture_root();
    let it201_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it201.fields.toml")).unwrap(),
    )
    .unwrap();
    let it201_vals = t4a_session::export::extract_form_values(&session, &it201_map);
    let it201_filled = fill(
        Document::load(resolve_map_pdf(&root, &it201_map.pdf)).unwrap(),
        &it201_map,
        &it201_vals,
    )
    .unwrap();
    let it201_read = read_values(it201_filled.document(), &it201_map).unwrap();

    assert_eq!(
        it201_read.get("ny.it201.l47").map(String::as_str),
        Some("40250")
    );
    assert_eq!(
        it201_read.get("ny.it201.l47a").map(String::as_str),
        Some("1441")
    );
    assert_eq!(
        it201_read.get("ny.it201.l49").map(String::as_str),
        Some("1441")
    );
    assert_eq!(
        it201_read.get("ny.it201.l61").map(String::as_str),
        Some("3492")
    );
    assert_eq!(
        it201_read.get("ny.it201.l69").map(String::as_str),
        Some("63")
    );
    assert_eq!(
        it201_read.get("ny.it201.l69a").map(String::as_str),
        Some("85")
    );
    assert_eq!(
        it201_read.get("ny.it201.l73").map(String::as_str),
        Some("1400")
    );
    assert_eq!(
        it201_read.get("ny.it201.l77").map(String::as_str),
        Some("156")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nc1_eic_and_child_credit() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.person".into(),
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "hoh");
    set_str(&mut session, "ny.filing_status", "hoh");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "unmarried",
    );
    set_str(&mut session, "us.taxpayer.dob", "1992-04-10");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_eic", true);
    set_bool(
        &mut session,
        "us.taxpayer.is_qualifying_child_of_another",
        false,
    );
    set_bool(
        &mut session,
        "us.taxpayer.can_be_claimed_as_dependent",
        false,
    );
    set_bool(&mut session, "us.taxpayer.paid_over_half_home_costs", true);
    set_str(&mut session, "us.eic.prior_disallowance", "none");

    set_str(&mut session, "id.taxpayer.name.first", "Linda");
    set_str(&mut session, "id.taxpayer.name.last", "Lin");
    set_str(&mut session, "id.taxpayer.ssn", "222-33-4444"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1992-04-10");

    set_str(&mut session, "id.address.street", "50 State St");
    set_str(&mut session, "id.address.city", "Albany");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12207");

    set_str(&mut session, "ny.county", "Albany");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Albany City School District",
    );
    set_str(&mut session, "ny.school_district.code", "011");

    // Person 0: Leo Lin (son, age 3)
    set_str(&mut session, "us.person.0.relationship", "son");
    set_str(&mut session, "us.person.0.dob", "2022-06-20");
    set_bool(
        &mut session,
        "us.person.0.is_permanently_totally_disabled",
        false,
    );
    set_str(&mut session, "us.person.0.citizenship", "us_citizen");
    set_bool(&mut session, "us.person.0.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.person.0.ssn_valid_for_eic", true);
    set_bool(&mut session, "us.person.0.has_valid_tin", true);
    set_int(&mut session, "us.person.0.months_lived_with_taxpayer", 12);
    set_bool(&mut session, "us.person.0.eic_home_in_us_confirmed", true);
    set_money(&mut session, "us.person.0.gross_income", "0.00");
    set_bool(
        &mut session,
        "us.person.0.taxpayer_provided_over_half_support",
        true,
    );
    set_bool(
        &mut session,
        "us.person.0.provided_over_half_own_support",
        false,
    );
    set_bool(&mut session, "us.person.0.files_joint_return", false);
    set_bool(&mut session, "us.person.0.is_married", false);
    set_bool(&mut session, "us.person.0.has_competing_claim", false);
    set_bool(
        &mut session,
        "us.person.0.custodial_parent_released_claim",
        false,
    );

    set_str(&mut session, "id.dependent.0.name.first", "Leo");
    set_str(&mut session, "id.dependent.0.name.last", "Lin");
    set_str(&mut session, "id.dependent.0.ssn", "000-00-1112"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.dependent.0.dob", "2022-06-20");
    set_str(&mut session, "id.dependent.0.relationship", "son");

    // NY facts for IT-213 and IT-215
    set_int(&mut session, "ny.dependents.count", 1);
    set_bool(&mut session, "ny.it213.claim_credit", true);
    set_int(&mut session, "ny.it213.child.0.age_dec31", 3);
    set_bool(&mut session, "ny.it215.claim_credit", true);
    set_bool(&mut session, "ny.it215.claimed_federal_eic", true);

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Capital Tech Services LLC",
    );

    // W-2: wages $24,000, fed withholding $400, NY withholding $600
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "24000.00".into()),
                ("2".into(), "400.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "24000.00".into()),
                ("17".into(), "600.00".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nc1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nc1_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it213".to_string()));
    assert!(resp.forms.contains(&"it215".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Verify filled form values via read_values
    let root = fixture_root();

    // Form IT-213 verification
    let it213_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it213.fields.toml")).unwrap(),
    )
    .unwrap();
    let it213_vals = t4a_session::export::extract_form_values(&session, &it213_map);
    let it213_filled = fill(
        Document::load(resolve_map_pdf(&root, &it213_map.pdf)).unwrap(),
        &it213_map,
        &it213_vals,
    )
    .unwrap();
    let it213_read = read_values(it213_filled.document(), &it213_map).unwrap();

    assert_eq!(
        it213_read.get("id.taxpayer.name").map(String::as_str),
        Some("Linda Lin")
    );
    assert_eq!(
        it213_read.get("id.taxpayer.ssn").map(String::as_str),
        Some("222334444")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(it213_read.get("ny.it213.l1").map(String::as_str), Some("1"));
    assert_eq!(
        it213_read.get("ny.it213.l2").map(String::as_str),
        Some("1000")
    );
    assert_eq!(it213_read.get("ny.it213.l3").map(String::as_str), Some("0"));
    assert_eq!(it213_read.get("ny.it213.l4").map(String::as_str), Some("0"));
    assert_eq!(
        it213_read.get("ny.it213.l5").map(String::as_str),
        Some("1000")
    );
    assert_eq!(
        it213_read.get("ny.it213.l6").map(String::as_str),
        Some("24000")
    );
    assert_eq!(it213_read.get("ny.it213.l7").map(String::as_str), Some("0"));
    assert_eq!(it213_read.get("ny.it213.l8").map(String::as_str), Some("0"));
    assert_eq!(
        it213_read.get("ny.it213.l9").map(String::as_str),
        Some("1000")
    );

    // Form IT-215 verification
    let it215_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it215.fields.toml")).unwrap(),
    )
    .unwrap();
    let it215_vals = t4a_session::export::extract_form_values(&session, &it215_map);
    let it215_filled = fill(
        Document::load(resolve_map_pdf(&root, &it215_map.pdf)).unwrap(),
        &it215_map,
        &it215_vals,
    )
    .unwrap();
    let it215_read = read_values(it215_filled.document(), &it215_map).unwrap();

    assert_eq!(
        it215_read.get("id.taxpayer.name").map(String::as_str),
        Some("Linda Lin")
    );
    assert_eq!(
        it215_read.get("id.taxpayer.ssn").map(String::as_str),
        Some("222334444")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        it215_read.get("ny.it215.l6").map(String::as_str),
        Some("24000")
    );
    assert_eq!(
        it215_read.get("ny.it215.l9").map(String::as_str),
        Some("24000")
    );
    assert_eq!(
        it215_read.get("ny.it215.l10").map(String::as_str),
        Some("4220")
    );
    assert_eq!(
        it215_read.get("ny.it215.l12").map(String::as_str),
        Some("1266")
    );
    assert_eq!(
        it215_read.get("ny.it215.l13").map(String::as_str),
        Some("473")
    );
    assert_eq!(
        it215_read.get("ny.it215.l14").map(String::as_str),
        Some("60")
    );
    assert_eq!(
        it215_read.get("ny.it215.l15").map(String::as_str),
        Some("60")
    );
    assert_eq!(
        it215_read.get("ny.it215.l16").map(String::as_str),
        Some("1206")
    );

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it213.l9").map(String::as_str), Some("1000"));
    assert_eq!(v.get("ny.it215.l16").map(String::as_str), Some("1206"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nc2_child_care_and_child_credit() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ny.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1990-01-01");
    set_str(&mut session, "us.spouse.dob", "1992-01-01");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "David");
    set_str(&mut session, "id.taxpayer.name.last", "Miller");
    set_str(&mut session, "id.taxpayer.ssn", "333-44-5555"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.name.first", "Sarah");
    set_str(&mut session, "id.spouse.name.last", "Miller");
    set_str(&mut session, "id.spouse.ssn", "444-55-6666"); /* pii-ok: synthetic test fixture fake ssn */

    set_str(&mut session, "id.address.street", "123 Elmwood Ave");
    set_str(&mut session, "id.address.city", "Buffalo");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "14222");

    set_str(&mut session, "ny.county", "Erie");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Buffalo City School District",
    );
    set_str(&mut session, "ny.school_district.code", "068");

    // Earned income for taxpayer & spouse
    set_money(&mut session, "us.taxpayer.earned_income", "32000.00");
    set_money(&mut session, "us.spouse.earned_income", "26000.00");

    // NY facts for IT-213 and IT-216
    set_int(&mut session, "ny.dependents.count", 2);
    set_bool(&mut session, "ny.it213.claim_credit", true);
    set_int(&mut session, "ny.it213.child.0.age_dec31", 2);
    set_int(&mut session, "ny.it213.child.1.age_dec31", 6);

    set_bool(&mut session, "ny.it216.claim_credit", true);
    set_money(&mut session, "ny.it216.person.0.expenses_paid", "3600.00");
    set_bool(&mut session, "ny.it216.person.0.under_4_dec31", true);
    set_money(&mut session, "ny.it216.person.1.expenses_paid", "2800.00");
    set_bool(&mut session, "ny.it216.person.1.under_4_dec31", false);

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Acme Corp");
    set_str(&mut session, "id.w2.1.employer.ein", "98-7654321"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.1.employer.name", "Beta Inc");

    // W-2 #0 (David): $32,000 wages, NY withholding $1,100
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "32000.00".into()),
                ("2".into(), "1200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "32000.00".into()),
                ("17".into(), "1100.00".into()),
            ]),
        })
        .unwrap();

    // W-2 #1 (Sarah): $26,000 wages, NY withholding $900
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "26000.00".into()),
                ("2".into(), "900.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "26000.00".into()),
                ("17".into(), "900.00".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nc2_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nc2_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it213".to_string()));
    assert!(resp.forms.contains(&"it216".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Verify filled form values via read_values
    let root = fixture_root();

    // Form IT-213 verification
    let it213_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it213.fields.toml")).unwrap(),
    )
    .unwrap();
    let it213_vals = t4a_session::export::extract_form_values(&session, &it213_map);
    let it213_filled = fill(
        Document::load(resolve_map_pdf(&root, &it213_map.pdf)).unwrap(),
        &it213_map,
        &it213_vals,
    )
    .unwrap();
    let it213_read = read_values(it213_filled.document(), &it213_map).unwrap();

    assert_eq!(it213_read.get("ny.it213.l1").map(String::as_str), Some("1"));
    assert_eq!(
        it213_read.get("ny.it213.l2").map(String::as_str),
        Some("1000")
    );
    assert_eq!(it213_read.get("ny.it213.l3").map(String::as_str), Some("1"));
    assert_eq!(
        it213_read.get("ny.it213.l4").map(String::as_str),
        Some("330")
    );
    assert_eq!(
        it213_read.get("ny.it213.l5").map(String::as_str),
        Some("1330")
    );
    assert_eq!(
        it213_read.get("ny.it213.l6").map(String::as_str),
        Some("58000")
    );
    assert_eq!(it213_read.get("ny.it213.l7").map(String::as_str), Some("0"));
    assert_eq!(it213_read.get("ny.it213.l8").map(String::as_str), Some("0"));
    assert_eq!(
        it213_read.get("ny.it213.l9").map(String::as_str),
        Some("1330")
    );

    // Form IT-216 verification
    let it216_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it216.fields.toml")).unwrap(),
    )
    .unwrap();
    let it216_vals = t4a_session::export::extract_form_values(&session, &it216_map);
    let it216_filled = fill(
        Document::load(resolve_map_pdf(&root, &it216_map.pdf)).unwrap(),
        &it216_map,
        &it216_vals,
    )
    .unwrap();
    let it216_read = read_values(it216_filled.document(), &it216_map).unwrap();

    assert_eq!(
        it216_read.get("ny.it216.l3a").map(String::as_str),
        Some("6400")
    );
    assert_eq!(
        it216_read.get("ny.it216.l5").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        it216_read.get("ny.it216.l6").map(String::as_str),
        Some("32000")
    );
    assert_eq!(
        it216_read.get("ny.it216.l7").map(String::as_str),
        Some("26000")
    );
    assert_eq!(
        it216_read.get("ny.it216.l8").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        it216_read.get("ny.it216.l9").map(String::as_str),
        Some("58000")
    );
    assert_eq!(
        it216_read.get("ny.it216.l11").map(String::as_str),
        Some("1200")
    );
    assert_eq!(
        it216_read.get("ny.it216.l12").map(String::as_str),
        Some("1200")
    );
    assert_eq!(
        it216_read.get("ny.it216.l14").map(String::as_str),
        Some("884")
    );

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it216.l14").map(String::as_str), Some("884"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nc4_real_property_tax_credit() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1958-09-14");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Arthur");
    set_str(&mut session, "id.taxpayer.name.last", "Pendelton");
    set_str(&mut session, "id.taxpayer.ssn", "555-66-7777"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1958-09-14");

    set_str(&mut session, "id.address.street", "400 East Ave");
    set_str(&mut session, "id.address.city", "Rochester");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "14607");

    set_str(&mut session, "ny.county", "Monroe");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Rochester City School District",
    );
    set_str(&mut session, "ny.school_district.code", "556");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Rochester Community Arts Corp",
    );

    // W-2: wages $12,000, NY withholding $150
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "12000.00".into()),
                ("2".into(), "0.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "12000.00".into()),
                ("17".into(), "150.00".into()),
            ]),
        })
        .unwrap();

    // IT-214 inputs
    set_bool(&mut session, "ny.it214.claim_credit", true);
    set_bool(&mut session, "ny.it214.residence_same_six_months", true);
    set_bool(&mut session, "ny.it214.senior_65_or_older", true);
    set_str(&mut session, "ny.it214.occupancy_type", "renter");
    set_money(&mut session, "ny.it214.total_rent_paid", "4800.00");
    set_int(&mut session, "ny.it214.months_rent_paid", 12);
    set_str(&mut session, "ny.it214.rent_includes_utilities", "none");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nc4_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nc4_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it214".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Verify filled form values via read_values
    let root = fixture_root();
    let it214_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it214.fields.toml")).unwrap(),
    )
    .unwrap();
    let it214_vals = t4a_session::export::extract_form_values(&session, &it214_map);
    let it214_filled = fill(
        Document::load(resolve_map_pdf(&root, &it214_map.pdf)).unwrap(),
        &it214_map,
        &it214_vals,
    )
    .unwrap();
    let it214_read = read_values(it214_filled.document(), &it214_map).unwrap();

    assert_eq!(
        it214_read.get("id.taxpayer.name.first").map(String::as_str),
        Some("Arthur")
    );
    assert_eq!(
        it214_read.get("id.taxpayer.name.last").map(String::as_str),
        Some("Pendelton")
    );
    assert_eq!(
        it214_read.get("id.taxpayer.ssn").map(String::as_str),
        Some("555667777")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        it214_read.get("id.address.street").map(String::as_str),
        Some("400 East Ave")
    );
    assert_eq!(
        it214_read.get("ny.it214.l8").map(String::as_str),
        Some("12000")
    );
    assert_eq!(
        it214_read.get("ny.it214.l10").map(String::as_str),
        Some("720")
    );
    assert_eq!(
        it214_read.get("ny.it214.l11").map(String::as_str),
        Some("4800")
    );
    assert_eq!(
        it214_read.get("ny.it214.l12").map(String::as_str),
        Some("4800")
    );
    assert_eq!(
        it214_read.get("ny.it214.l13").map(String::as_str),
        Some("400")
    );
    assert_eq!(
        it214_read.get("ny.it214.l14").map(String::as_str),
        Some("1200")
    );
    assert_eq!(
        it214_read.get("ny.it214.l18").map(String::as_str),
        Some("1200")
    );
    assert_eq!(
        it214_read.get("ny.it214.l19").map(String::as_str),
        Some("720")
    );
    assert_eq!(
        it214_read.get("ny.it214.l20").map(String::as_str),
        Some("200")
    );

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it214.l20").map(String::as_str), Some("200"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nc5_college_tuition_credit() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ny.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1975-03-10");
    set_str(&mut session, "us.spouse.dob", "1977-08-25");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Robert");
    set_str(&mut session, "id.taxpayer.name.last", "Hayes");
    set_str(&mut session, "id.taxpayer.ssn", "666-77-8888"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.name.first", "Linda");
    set_str(&mut session, "id.spouse.name.last", "Hayes");
    set_str(&mut session, "id.spouse.ssn", "777-88-9999"); /* pii-ok: synthetic test fixture fake ssn */

    set_str(&mut session, "id.address.street", "10 Delaware Ave");
    set_str(&mut session, "id.address.city", "Delmar");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12054");

    set_str(&mut session, "ny.county", "Albany");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Bethlehem Central School District",
    );
    set_str(&mut session, "ny.school_district.code", "047");

    // W-2 #0 (Robert): wages $50,000, NY withholding $2,400
    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Albany Commercial Corp",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "50000.00".into()),
                ("2".into(), "4500.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "50000.00".into()),
                ("17".into(), "2400.00".into()),
            ]),
        })
        .unwrap();

    // W-2 #1 (Linda): wages $35,000, NY withholding $1,400
    set_str(&mut session, "id.w2.1.employer.ein", "98-7654321"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.1.employer.name", "Delmar Tech LLC");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "35000.00".into()),
                ("2".into(), "2800.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "35000.00".into()),
                ("17".into(), "1400.00".into()),
            ]),
        })
        .unwrap();

    // Dependent & IT-272 inputs
    set_int(&mut session, "ny.dependents.count", 1);
    set_bool(&mut session, "ny.it272.claim_credit", true);
    set_bool(&mut session, "ny.it272.student.0.is_undergraduate", true);
    set_money(
        &mut session,
        "ny.it272.student.0.tuition_expenses_paid",
        "8500.00",
    );
    set_money(
        &mut session,
        "ny.it272.student.0.scholarships_grants",
        "2500.00",
    );

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nc5_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nc5_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it272".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Verify filled form values via read_values
    let root = fixture_root();
    let it272_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/it272.fields.toml")).unwrap(),
    )
    .unwrap();
    let it272_vals = t4a_session::export::extract_form_values(&session, &it272_map);
    let it272_filled = fill(
        Document::load(resolve_map_pdf(&root, &it272_map.pdf)).unwrap(),
        &it272_map,
        &it272_vals,
    )
    .unwrap();
    let it272_read = read_values(it272_filled.document(), &it272_map).unwrap();

    assert_eq!(
        it272_read.get("id.taxpayer.name").map(String::as_str),
        Some("Robert Hayes")
    );
    assert_eq!(
        it272_read.get("id.taxpayer.ssn").map(String::as_str),
        Some("666778888")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        it272_read.get("id.spouse.name").map(String::as_str),
        Some("Linda Hayes")
    );
    assert_eq!(
        it272_read.get("id.spouse.ssn").map(String::as_str),
        Some("777889999")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        it272_read.get("ny.it272.l3").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        it272_read.get("ny.it272.l6").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        it272_read.get("ny.it272.l7").map(String::as_str),
        Some("240")
    );

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it272.l7").map(String::as_str), Some("240"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nm1_itemized_deductions_it196() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ny.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1982-05-14");
    set_str(&mut session, "us.spouse.dob", "1983-08-22");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Thomas");
    set_str(&mut session, "id.taxpayer.name.last", "Reynolds");
    set_str(&mut session, "id.taxpayer.ssn", "111-22-3333"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1982-05-14");

    set_str(&mut session, "id.spouse.name.first", "Claire");
    set_str(&mut session, "id.spouse.name.last", "Reynolds");
    set_str(&mut session, "id.spouse.ssn", "222-33-4444"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.dob", "1983-08-22");

    set_str(&mut session, "id.address.street", "400 State St");
    set_str(&mut session, "id.address.city", "Albany");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12203");

    set_str(&mut session, "ny.county", "Albany");
    set_str(&mut session, "ny.school_district.name", "Albany City SD");
    set_str(&mut session, "ny.school_district.code", "005");

    // W-2 #0 (Thomas): wages $100,000, NY withholding $5,000
    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Empire Tech Solutions LLC",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "100000.00".into()),
                ("2".into(), "15000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "100000.00".into()),
                ("17".into(), "5000.00".into()),
            ]),
        })
        .unwrap();

    // W-2 #1 (Claire): wages $80,000, NY withholding $4,500
    set_str(&mut session, "id.w2.1.employer.ein", "98-7654321"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.1.employer.name",
        "Capital Region Health Inc",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "12000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "80000.00".into()),
                ("17".into(), "4500.00".into()),
            ]),
        })
        .unwrap();

    // Form IT-196 inputs (Scenario NM1)
    set_str(&mut session, "ny.it196.l5.tax_type", "income_tax");
    set_money(&mut session, "ny.it196.l5", "9500.00");
    set_money(&mut session, "ny.it196.l6", "18000.00");
    set_money(&mut session, "ny.it196.l10", "16000.00");
    set_money(&mut session, "ny.it196.l16", "6000.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nm1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nm1_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it196".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it196.l9").map(String::as_str), Some("27500"));
    assert_eq!(v.get("ny.it196.l40").map(String::as_str), Some("49500"));
    assert_eq!(v.get("ny.it196.l49").map(String::as_str), Some("40000"));
    assert_eq!(v.get("ny.it201.l34").map(String::as_str), Some("40000"));
    assert_eq!(v.get("ny.it201.l78").map(String::as_str), Some("1800"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_nm4_modifications_it225() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1989-11-03");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Daniel");
    set_str(&mut session, "id.taxpayer.name.last", "Keller");
    set_str(&mut session, "id.taxpayer.ssn", "333-44-5555"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1989-11-03");

    set_str(&mut session, "id.address.street", "210 East Ave");
    set_str(&mut session, "id.address.city", "Rochester");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "14604");

    set_str(&mut session, "ny.county", "Monroe");
    set_str(&mut session, "ny.school_district.name", "Rochester City SD");
    set_str(&mut session, "ny.school_district.code", "495");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Genesee Precision Manufacturing LLC",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "85000.00".into()),
                ("2".into(), "12500.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "85000.00".into()),
                ("17".into(), "4200.00".into()),
            ]),
        })
        .unwrap();

    // Form IT-225 inputs (Scenario NM4)
    set_str(&mut session, "ny.it225.add.0.code", "A-201");
    set_money(&mut session, "ny.it225.add.0.amount", "1500.00");
    set_str(&mut session, "ny.it225.add.1.code", "A-209");
    set_money(&mut session, "ny.it225.add.1.amount", "2500.00");
    set_str(&mut session, "ny.it225.sub.0.code", "S-210");
    set_money(&mut session, "ny.it225.sub.0.amount", "1200.00");
    set_str(&mut session, "ny.it225.sub.1.code", "S-118");
    set_money(&mut session, "ny.it225.sub.1.amount", "2800.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_nm4_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("nm4_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it225".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it225.l9").map(String::as_str), Some("4000"));
    assert_eq!(v.get("ny.it225.l18").map(String::as_str), Some("4000"));
    assert_eq!(v.get("ny.it201.l23").map(String::as_str), Some("4000"));
    assert_eq!(v.get("ny.it201.l31").map(String::as_str), Some("4000"));
    assert_eq!(v.get("ny.it201.l78").map(String::as_str), Some("129"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny5_1_yonkers_resident() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ny.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1990-01-01");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);
    set_str(&mut session, "id.taxpayer.name.first", "Liam");
    set_str(&mut session, "id.taxpayer.name.last", "Davis");
    set_str(&mut session, "id.taxpayer.ssn", "111-22-3333"); /* pii-ok: synthetic test fixture fake ssn */

    // Spouse
    set_str(&mut session, "us.spouse.dob", "1992-01-01");
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_str(&mut session, "id.spouse.name.first", "Olivia");
    set_str(&mut session, "id.spouse.name.last", "Davis");
    set_str(&mut session, "id.spouse.ssn", "222-33-4444"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.dob", "1992-01-01");

    // Address & school district
    set_str(&mut session, "id.address.street", "100 Riverdale Ave");
    set_str(&mut session, "id.address.city", "Yonkers");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "10701");
    set_str(&mut session, "ny.county", "Westchester");
    set_str(&mut session, "ny.school_district.name", "Yonkers City SD");
    set_str(&mut session, "ny.school_district.code", "716");

    // Yonkers residency (full year)
    set_bool(&mut session, "ny.yonkers.living_quarters", true);
    set_int(&mut session, "ny.yonkers.months_lived_taxpayer", 12);
    set_int(&mut session, "ny.yonkers.months_lived_spouse", 12);
    set_bool(&mut session, "ny.yonkers.full_year_resident", true);

    // NYC residency
    set_bool(&mut session, "ny.nyc.living_quarters", false);
    set_bool(&mut session, "ny.nyc.full_year_resident", false);

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // Earned income
    set_money(&mut session, "us.taxpayer.earned_income", "42000.00");
    set_money(&mut session, "us.spouse.earned_income", "20000.00");

    set_str(&mut session, "id.w2.0.employer.ein", "11-2223333"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Liam Employer LLC");
    set_str(&mut session, "id.w2.1.employer.ein", "44-5556666"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.1.employer.name", "Olivia Employer Inc");

    // W-2 #0 (Liam)
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "42000.00".into()),
                ("2".into(), "3200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "42000.00".into()),
                ("17".into(), "1650.00".into()),
                ("18".into(), "42000.00".into()),
                ("19".into(), "350.00".into()),
                ("20".into(), "YONKERS".into()),
            ]),
        })
        .unwrap();

    // W-2 #1 (Olivia)
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "20000.00".into()),
                ("2".into(), "1100.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "20000.00".into()),
                ("17".into(), "650.00".into()),
                ("18".into(), "20000.00".into()),
                ("19".into(), "150.00".into()),
                ("20".into(), "YONKERS".into()),
            ]),
        })
        .unwrap();

    // Dependent Noah (age 3)
    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.person".into(),
        })
        .unwrap();
    set_str(&mut session, "us.person.0.relationship", "son");
    set_str(&mut session, "us.person.0.dob", "2022-04-15");
    set_bool(
        &mut session,
        "us.person.0.is_permanently_totally_disabled",
        false,
    );
    set_str(&mut session, "us.person.0.citizenship", "us_citizen");
    set_bool(&mut session, "us.person.0.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.person.0.has_valid_tin", true);
    set_int(&mut session, "us.person.0.months_lived_with_taxpayer", 12);
    set_money(&mut session, "us.person.0.gross_income", "0.00");
    set_bool(
        &mut session,
        "us.person.0.taxpayer_provided_over_half_support",
        true,
    );
    set_bool(
        &mut session,
        "us.person.0.provided_over_half_own_support",
        false,
    );
    set_bool(&mut session, "us.person.0.files_joint_return", false);
    set_bool(&mut session, "us.person.0.is_married", false);
    set_bool(&mut session, "us.person.0.has_competing_claim", false);
    set_bool(
        &mut session,
        "us.person.0.custodial_parent_released_claim",
        false,
    );

    set_str(&mut session, "id.dependent.0.name.first", "Noah");
    set_str(&mut session, "id.dependent.0.name.last", "Davis");
    set_str(&mut session, "id.dependent.0.ssn", "000-00-5555"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.dependent.0.dob", "2022-04-15");
    set_str(&mut session, "id.dependent.0.relationship", "son");

    set_int(&mut session, "ny.dependents.count", 1);
    set_bool(&mut session, "ny.it213.claim_credit", true);
    set_int(&mut session, "ny.it213.child.0.age_dec31", 3);

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny5_1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny5_1_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it213".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it201.l55").map(String::as_str), Some("191"));
    assert_eq!(v.get("ny.it201.l74").map(String::as_str), Some("500"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny5_2_yonkers_nonresident_y203() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1994-06-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "Maya");
    set_str(&mut session, "id.taxpayer.name.last", "Lin");
    set_str(&mut session, "id.taxpayer.ssn", "333-44-5555"); /* pii-ok: synthetic test fixture fake ssn */

    // Address & school district (White Plains, NY)
    set_str(&mut session, "id.address.street", "200 Hamilton Ave");
    set_str(&mut session, "id.address.city", "White Plains");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "10601");
    set_str(&mut session, "ny.county", "Westchester");
    set_str(
        &mut session,
        "ny.school_district.name",
        "White Plains City SD",
    );
    set_str(&mut session, "ny.school_district.code", "688");

    // Yonkers nonresident wage earner (Item D2)
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.worked_in_yonkers", true);

    // NYC residency
    set_bool(&mut session, "ny.nyc.living_quarters", false);
    set_bool(&mut session, "ny.nyc.full_year_resident", false);

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // Earned income
    set_money(&mut session, "us.taxpayer.earned_income", "24000.00");

    set_str(&mut session, "id.w2.0.employer.ein", "33-4445555"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "White Plains Tech");

    // W-2: $24,000 wages, NY tax $750, Yonkers tax $105
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "24000.00".into()),
                ("2".into(), "1200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "24000.00".into()),
                ("17".into(), "750.00".into()),
                ("18".into(), "24000.00".into()),
                ("19".into(), "105.00".into()),
                ("20".into(), "YONKERS".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny5_2_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny5_2_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"y203".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.y203.l1").map(String::as_str), Some("24000"));
    assert_eq!(v.get("ny.y203.l4").map(String::as_str), Some("1000"));
    assert_eq!(v.get("ny.y203.l6").map(String::as_str), Some("115"));
    assert_eq!(v.get("ny.it201.l56").map(String::as_str), Some("115"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny5_3_nyc_mctmt() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1988-10-10");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "Elena");
    set_str(&mut session, "id.taxpayer.name.last", "Rostova");
    set_str(&mut session, "id.taxpayer.ssn", "555-66-7777"); /* pii-ok: synthetic test fixture fake ssn */

    // Address & school district (Queens, NYC)
    set_str(&mut session, "id.address.street", "45-10 Court Square");
    set_str(&mut session, "id.address.city", "Long Island City");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "11101");
    set_str(&mut session, "ny.county", "Queens");
    set_str(
        &mut session,
        "ny.school_district.name",
        "New York City Public Schools",
    );
    set_str(&mut session, "ny.school_district.code", "001");

    // NYC full year residency
    set_int(&mut session, "ny.nyc.months_lived_taxpayer", 12);
    set_bool(&mut session, "ny.nyc.full_year_resident", true);

    // Yonkers residency
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.worked_in_yonkers", false);

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // Schedule C self-employment income
    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.schc".into(),
        })
        .unwrap();
    set_money(&mut session, "us.schc.0.gross_receipts", "123000.00");
    set_str(&mut session, "id.schc.0.business_name", "Elena Consulting");

    // MCTMT allocations
    set_money(&mut session, "ny.mctmt.zone1.taxpayer_earnings", "60028.00");
    set_money(&mut session, "ny.mctmt.zone2.taxpayer_earnings", "53563.00");

    // Estimated tax payments
    set_money(&mut session, "ny.estimated_payments_made", "10500.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny5_3_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny5_3_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it201".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(v.get("ny.it201.l54a").map(String::as_str), Some("60028"));
    assert_eq!(v.get("ny.it201.l54b").map(String::as_str), Some("53563"));
    assert_eq!(v.get("ny.it201.l54c").map(String::as_str), Some("360"));
    assert_eq!(v.get("ny.it201.l54d").map(String::as_str), Some("182"));
    assert_eq!(v.get("ny.it201.l54e").map(String::as_str), Some("542"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny5_4_it112r_resident_credit() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1991-03-20");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "David");
    set_str(&mut session, "id.taxpayer.name.last", "Kramer");
    set_str(&mut session, "id.taxpayer.ssn", "666-77-8888"); /* pii-ok: synthetic test fixture fake ssn */

    // Address & school district (Rye, NY)
    set_str(&mut session, "id.address.street", "500 Main St");
    set_str(&mut session, "id.address.city", "Rye");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "10580");
    set_str(&mut session, "ny.county", "Westchester");
    set_str(&mut session, "ny.school_district.name", "Rye City SD");
    set_str(&mut session, "ny.school_district.code", "560");

    // Residency
    set_bool(&mut session, "ny.nyc.living_quarters", false);
    set_bool(&mut session, "ny.nyc.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.worked_in_yonkers", false);

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // W-2: CT wages $80,000, withholding $3,500
    set_str(&mut session, "id.w2.0.employer.ein", "77-8889999"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Stamford Financial Corp",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "10000.00".into()),
                ("15".into(), "CT".into()),
                ("16".into(), "80000.00".into()),
                ("17".into(), "3500.00".into()),
            ]),
        })
        .unwrap();

    // 1099-INT: interest $1,000
    set_str(&mut session, "id.1099-int.0.payer.ein", "88-9990000"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-int.0.payer.name",
        "First Bank of Rye",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "1000.00".into())]),
        })
        .unwrap();

    // Form IT-112-R facts
    set_bool(&mut session, "ny.it112r.required", true);
    set_str(&mut session, "ny.it112r.other_state", "CT");
    set_money(&mut session, "ny.it112r.col_b.l1", "80000.00");
    set_money(&mut session, "ny.it112r.tax_paid_taxpayer", "3200.00");
    set_money(&mut session, "ny.it112r.prepayments", "3500.00");

    // Estimated tax payments
    set_money(&mut session, "ny.estimated_payments_made", "700.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny5_4_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny5_4_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it112r".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    println!("PER FORM PAGE COUNTS: {:?}", extracted.per_form_page_counts);
    println!(
        "ALL EXTRACTED KEYS: {:?}",
        extracted.values.keys().collect::<Vec<_>>()
    );
    let v = &extracted.values;
    assert_eq!(
        v.get("ny.it112r.col_a.l22").map(String::as_str),
        Some("81000")
    );
    assert_eq!(
        v.get("ny.it112r.col_b.l22").map(String::as_str),
        Some("80000")
    );
    assert_eq!(v.get("ny.it112r.l24").map(String::as_str), Some("3200"));
    assert_eq!(v.get("ny.it112r.l27").map(String::as_str), Some("3804"));
    assert_eq!(v.get("ny.it112r.l34").map(String::as_str), Some("3200"));
    assert_eq!(v.get("ny.it201.l41").map(String::as_str), Some("3200"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_get_form_and_interview() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    let expected_forms = [
        (
            "ny.it196",
            "Form IT-196 — New York Resident, Nonresident, and Part-Year Resident Itemized Deductions",
        ),
        ("ny.it225", "Form IT-225 — New York State Modifications"),
        (
            "ny.it213",
            "Form IT-213 — Claim for Empire State Child Credit",
        ),
        (
            "ny.it214",
            "Form IT-214 — Claim for Real Property Tax Credit",
        ),
        ("ny.it215", "Form IT-215 — Claim for Earned Income Credit"),
        (
            "ny.it216",
            "Form IT-216 — Claim for Child and Dependent Care Credit",
        ),
        (
            "ny.it272",
            "Form IT-272 — Claim for College Tuition Credit or Itemized Deduction",
        ),
        (
            "ny.y203",
            "Form Y-203 — Yonkers Nonresident Earnings Tax Return",
        ),
        (
            "ny.it112r",
            "Form IT-112-R — New York State Resident Credit",
        ),
        (
            "ny.it201att",
            "Form IT-201-ATT — Other Tax Credits and Taxes",
        ),
        (
            "ny.it203",
            "Form IT-203 — Nonresident and Part-Year Resident Income Tax Return",
        ),
        (
            "ny.it203b",
            "Form IT-203-B — Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction",
        ),
        (
            "ny.it203att",
            "Form IT-203-ATT — Other Tax Credits and Taxes",
        ),
        (
            "ny.it360_1",
            "Form IT-360.1 — Change of City Resident Status",
        ),
    ];

    for (form_id, expected_title) in expected_forms {
        let view = session
            .get_form(GetFormRequest {
                form: form_id.into(),
            })
            .unwrap_or_else(|e| panic!("failed to get form {form_id}: {e:?}"));
        assert_eq!(view.form, form_id);
        assert_eq!(view.title, expected_title);
        assert!(
            !view.lines.is_empty(),
            "form {form_id} lines should not be empty"
        );
    }

    // Verify NY-4 interview questions are present in Session::get_interview
    let interview = session
        .get_interview(GetInterviewRequest {
            section: Some("new_york".into()),
        })
        .expect("get_interview failed for new_york section");

    let question_facts: std::collections::HashSet<_> = interview
        .questions
        .iter()
        .map(|q| q.fact.as_str())
        .collect();

    // Form IT-196 questions
    assert!(question_facts.contains("ny.deduction_choice"));
    assert!(question_facts.contains("ny.it196.l1"));
    assert!(question_facts.contains("ny.it196.l2"));
    assert!(question_facts.contains("ny.it196.l5"));
    assert!(question_facts.contains("ny.it196.l6"));
    assert!(question_facts.contains("ny.it196.l7"));
    assert!(question_facts.contains("ny.it196.l8"));
    assert!(question_facts.contains("ny.it196.l10"));
    assert!(question_facts.contains("ny.it196.l11"));
    assert!(question_facts.contains("ny.it196.l12"));
    assert!(question_facts.contains("ny.it196.l13"));
    assert!(question_facts.contains("ny.it196.l14"));
    assert!(question_facts.contains("ny.it196.l16"));
    assert!(question_facts.contains("ny.it196.l16a"));
    assert!(question_facts.contains("ny.it196.l17"));
    assert!(question_facts.contains("ny.it196.l18"));
    assert!(question_facts.contains("ny.it196.l19"));
    assert!(question_facts.contains("ny.it196.l21"));
    assert!(question_facts.contains("ny.it196.l22"));
    assert!(question_facts.contains("ny.it196.l23"));
    assert!(question_facts.contains("ny.it196.l24"));
    assert!(question_facts.contains("ny.it196.union_dues"));
    for line in 29..=38 {
        let id = format!("ny.it196.l{line}");
        assert!(
            question_facts.contains(id.as_str()),
            "missing interview question for {id}"
        );
    }
    assert!(question_facts.contains("ny.it196.l41"));
    assert!(question_facts.contains("ny.it196.l44"));
    assert!(question_facts.contains("ny.it196.l48"));

    // Form IT-225 questions
    for ch in ['a', 'b', 'c', 'd', 'e', 'f', 'g'] {
        let l1_code = format!("ny.it225.l1{ch}.code");
        let l1_amt = format!("ny.it225.l1{ch}.amount");
        let l5_code = format!("ny.it225.l5{ch}.code");
        let l5_amt = format!("ny.it225.l5{ch}.amount");
        let l10_code = format!("ny.it225.l10{ch}.code");
        let l10_amt = format!("ny.it225.l10{ch}.amount");
        let l14_code = format!("ny.it225.l14{ch}.code");
        let l14_amt = format!("ny.it225.l14{ch}.amount");

        assert!(
            question_facts.contains(l1_code.as_str()),
            "missing question {l1_code}"
        );
        assert!(
            question_facts.contains(l1_amt.as_str()),
            "missing question {l1_amt}"
        );
        assert!(
            question_facts.contains(l5_code.as_str()),
            "missing question {l5_code}"
        );
        assert!(
            question_facts.contains(l5_amt.as_str()),
            "missing question {l5_amt}"
        );
        assert!(
            question_facts.contains(l10_code.as_str()),
            "missing question {l10_code}"
        );
        assert!(
            question_facts.contains(l10_amt.as_str()),
            "missing question {l10_amt}"
        );
        assert!(
            question_facts.contains(l14_code.as_str()),
            "missing question {l14_code}"
        );
        assert!(
            question_facts.contains(l14_amt.as_str()),
            "missing question {l14_amt}"
        );
    }
}

#[test]
fn test_ny_export_ny6_nonresident_and_allocation() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(&mut session, "ny.residency", "nonresident");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1994-06-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "David");
    set_str(&mut session, "id.taxpayer.name.last", "Miller");
    set_str(&mut session, "id.taxpayer.ssn", "555-66-7777"); /* pii-ok: synthetic test fixture fake ssn */

    // Address (nonresident NJ address)
    set_str(&mut session, "id.address.street", "500 Main St");
    set_str(&mut session, "id.address.city", "Fort Lee");
    set_str(&mut session, "id.address.state", "NJ");
    set_str(&mut session, "id.address.zip", "07024");
    set_str(&mut session, "id.address.country", "USA");

    // Nonresident living quarters / Yonkers work
    set_bool(&mut session, "ny.it203.item_h", false);
    set_bool(&mut session, "ny.living_quarters_in_nys", false);
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.worked_in_yonkers", true);
    set_money(
        &mut session,
        "ny.yonkers_nonresident_earnings_tax",
        "300.00",
    );
    set_money(
        &mut session,
        "ny.yonkers.nonresident_earnings_tax_y203",
        "300.00",
    );

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // Form IT-203-B Schedule A: Job 1 wage allocation (100% NY / Yonkers)
    set_int(&mut session, "ny.it203b.sch_a.1.l1a", 365);
    set_int(&mut session, "ny.it203b.sch_a.1.l1b", 104);
    set_int(&mut session, "ny.it203b.sch_a.1.l1c", 11);
    set_int(&mut session, "ny.it203b.sch_a.1.l1d", 5);
    set_int(&mut session, "ny.it203b.sch_a.1.l1e", 10);
    set_int(&mut session, "ny.it203b.sch_a.1.l1f", 0);
    set_int(&mut session, "ny.it203b.sch_a.1.l1i", 0);
    set_int(&mut session, "ny.it203b.sch_a.1.l1j", 0);
    set_money(&mut session, "ny.it203b.sch_a.1.l1o", "60000.00");

    // W-2: $60,000 wages, NY tax $2,800, Yonkers tax $300
    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Metro Corp");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "60000.00".into()),
                ("2".into(), "5000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "60000.00".into()),
                ("17".into(), "2800.00".into()),
                ("18".into(), "60000.00".into()),
                ("19".into(), "300.00".into()),
                ("20".into(), "YONKERS".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny6_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny6_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it203".to_string()));
    assert!(resp.forms.contains(&"it203b".to_string()));
    assert!(resp.forms.contains(&"y203".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    let v = &extracted.values;
    assert_eq!(v.get("ny.it203.l1.fed").map(String::as_str), Some("60000"));
    assert_eq!(v.get("ny.it203.l1.nys").map(String::as_str), Some("60000"));
    assert_eq!(
        v.get("ny.it203b.sch_a.1.l1p").map(String::as_str),
        Some("60000")
    );
    assert_eq!(v.get("ny.y203.l1").map(String::as_str), Some("60000"));
    assert_eq!(v.get("ny.it2.0.l1").map(String::as_str), Some("60000"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny6b_part_year_and_att() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1992-04-10");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "Sophia");
    set_str(&mut session, "id.taxpayer.name.last", "Vance");
    set_str(&mut session, "id.taxpayer.ssn", "666-77-8888"); /* pii-ok: synthetic test fixture fake ssn */

    // Address
    set_str(&mut session, "id.address.street", "123 Main St");
    set_str(&mut session, "id.address.city", "White Plains");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "10601");
    set_str(&mut session, "ny.county", "Westchester");
    set_str(
        &mut session,
        "ny.school_district.name",
        "White Plains City SD",
    );
    set_str(&mut session, "ny.school_district.code", "701");

    // NYC residency items (Item E & Item F) - part year resident
    set_str(&mut session, "ny.nyc_resident", "part_year");
    set_bool(&mut session, "ny.nyc.living_quarters", true);
    set_int(&mut session, "ny.nyc.days_spent", 181);
    set_int(&mut session, "ny.nyc.months", 6);
    set_int(&mut session, "ny.it201.item_f", 6);

    // Yonkers residency (Item D2)
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);

    // Deduction choice
    set_str(&mut session, "ny.deduction_choice", "standard");

    // Form IT-360.1 inputs
    set_bool(&mut session, "ny.it360_1.required", true);
    set_str(&mut session, "ny.it360_1.residency_change_box", "nyc");
    set_bool(&mut session, "ny.it360_1.l0.box_a", true);
    set_money(&mut session, "ny.it360_1.col_a.l1", "60000.00");
    set_money(&mut session, "ny.it360_1.col_b.l1", "30000.00");
    set_int(&mut session, "ny.it360_1.nyc_months", 6);

    // Form IT-201-ATT inputs (triggers IT-201-ATT)
    set_money(&mut session, "ny.other_nys_taxes_it201att", "250.00");

    // W-2
    set_str(&mut session, "id.w2.0.employer.ein", "34-5678901"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Empire State Media");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "60000.00".into()),
                ("2".into(), "5200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "60000.00".into()),
                ("17".into(), "2400.00".into()),
                ("18".into(), "30000.00".into()),
                ("19".into(), "900.00".into()),
                ("20".into(), "NYC".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny6b_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny6b_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"f1040".to_string()));
    assert!(resp.forms.contains(&"it201".to_string()));
    assert!(resp.forms.contains(&"it360_1".to_string()));
    assert!(resp.forms.contains(&"it201att".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    let v = &extracted.values;
    assert_eq!(v.get("ny.it201.l1").map(String::as_str), Some("60000"));
    assert_eq!(
        v.get("ny.it360_1.l1.col_a").map(String::as_str),
        Some("60000")
    );
    assert_eq!(
        v.get("ny.it360_1.l1.col_b").map(String::as_str),
        Some("30000")
    );
    assert_eq!(v.get("ny.it2.0.l1").map(String::as_str), Some("60000"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ny_export_ny6_part_year_it203att() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    // Filing status & Taxpayer
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ny.filing_status", "single");
    set_str(&mut session, "ny.residency", "part_year_resident");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1995-08-20");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "id.taxpayer.name.first", "Lucas");
    set_str(&mut session, "id.taxpayer.name.last", "Brown");
    set_str(&mut session, "id.taxpayer.ssn", "777-88-9999"); /* pii-ok: synthetic test fixture fake ssn */

    // Address
    set_str(&mut session, "id.address.street", "400 Oak St");
    set_str(&mut session, "id.address.city", "Albany");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12207");

    // IT-203-ATT inputs
    set_bool(&mut session, "ny.it203att.required", true);
    set_money(&mut session, "ny.it203att.l7", "150.00");

    // W-2
    set_str(&mut session, "id.w2.0.employer.ein", "45-6789012"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Albany Tech");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "50000.00".into()),
                ("2".into(), "4000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "50000.00".into()),
                ("17".into(), "2000.00".into()),
            ]),
        })
        .unwrap();

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_ny_export_ny6_att_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("ny6_att_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "ny_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(resp.forms.contains(&"it203".to_string()));
    assert!(resp.forms.contains(&"it203att".to_string()));
    assert!(resp.forms.contains(&"it2".to_string()));

    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    let v = &extracted.values;
    assert_eq!(v.get("ny.it203.l1.fed").map(String::as_str), Some("50000"));
    assert_eq!(v.get("ny.it203att.l8").map(String::as_str), Some("150"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn ny6_it203_it203b_it360_1_and_att_interview_questions_registered_and_cited() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    let interview = session
        .get_interview(GetInterviewRequest {
            section: Some("new_york".into()),
        })
        .expect("get_interview failed for new_york");

    let by_fact: std::collections::HashMap<&str, &t4a_model::Question> = interview
        .questions
        .iter()
        .map(|q| (q.fact.as_str(), q))
        .collect();

    // Form IT-203 (Page 1-4)
    for (id, expected_kind, cite_substr) in [
        ("ny.it203.required", t4a_model::QuestionKind::Bool, "IT-203"),
        ("ny.it203.item_b", t4a_model::QuestionKind::Bool, "IT-203"),
        (
            "ny.it203.item_g_date_tp",
            t4a_model::QuestionKind::Date,
            "IT-203",
        ),
        (
            "ny.it203.item_g_status_tp",
            t4a_model::QuestionKind::Choice,
            "IT-203",
        ),
        (
            "ny.it203.item_h_days",
            t4a_model::QuestionKind::Count,
            "IT-203",
        ),
        (
            "ny.it203.l1.nys_override",
            t4a_model::QuestionKind::Money,
            "IT-203",
        ),
        ("ny.it203.l2.nys", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l20.fed", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l20.nys", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l41", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l52b", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l65", t4a_model::QuestionKind::Money, "IT-203"),
        ("ny.it203.l72", t4a_model::QuestionKind::Money, "IT-203"),
        // Form IT-203-B
        (
            "ny.it203b.required",
            t4a_model::QuestionKind::Bool,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_a.1.l1a",
            t4a_model::QuestionKind::Count,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_a.1.l1o",
            t4a_model::QuestionKind::Money,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_b.quarters_maintained",
            t4a_model::QuestionKind::Bool,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_b.days_in_nys",
            t4a_model::QuestionKind::Count,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_c.l1.yes",
            t4a_model::QuestionKind::Bool,
            "IT-203-B",
        ),
        (
            "ny.it203b.sch_c.l2",
            t4a_model::QuestionKind::Money,
            "IT-203-B",
        ),
        // Form IT-203-ATT
        (
            "ny.it203att.required",
            t4a_model::QuestionKind::Bool,
            "IT-203-ATT",
        ),
        (
            "ny.it203att.l7",
            t4a_model::QuestionKind::Money,
            "IT-203-ATT",
        ),
        (
            "ny.it203att.l16a",
            t4a_model::QuestionKind::Money,
            "IT-203-ATT",
        ),
        (
            "ny.it203att.l32",
            t4a_model::QuestionKind::Money,
            "IT-203-ATT",
        ),
        // Form IT-360.1
        (
            "ny.it360_1.required",
            t4a_model::QuestionKind::Bool,
            "IT-360.1",
        ),
        (
            "ny.it360_1.residency_change_box",
            t4a_model::QuestionKind::Choice,
            "IT-360.1",
        ),
        (
            "ny.it360_1.l0.box_a",
            t4a_model::QuestionKind::Bool,
            "IT-360.1",
        ),
        (
            "ny.it360_1.nyc_residence_from",
            t4a_model::QuestionKind::Date,
            "IT-360.1",
        ),
        (
            "ny.it360_1.nyc_months",
            t4a_model::QuestionKind::Count,
            "IT-360.1",
        ),
        (
            "ny.it360_1.l1.col_b",
            t4a_model::QuestionKind::Money,
            "IT-360.1",
        ),
        (
            "ny.it360_1.l21.col_b",
            t4a_model::QuestionKind::Money,
            "IT-360.1",
        ),
        ("ny.it360_1.l66", t4a_model::QuestionKind::Money, "IT-360.1"),
        // Form IT-201-ATT sub-schedules
        (
            "ny.it201att.line_a_convicted",
            t4a_model::QuestionKind::Bool,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l2a.code",
            t4a_model::QuestionKind::Text,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l2a.amount",
            t4a_model::QuestionKind::Money,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l6a.code",
            t4a_model::QuestionKind::Text,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l6n.amount",
            t4a_model::QuestionKind::Money,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l12l.amount",
            t4a_model::QuestionKind::Money,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l20a.code",
            t4a_model::QuestionKind::Text,
            "IT-201-ATT",
        ),
        (
            "ny.it201att.l20l.amount",
            t4a_model::QuestionKind::Money,
            "IT-201-ATT",
        ),
    ] {
        let q = by_fact
            .get(id)
            .unwrap_or_else(|| panic!("missing NY-6 interview question {id}"));
        assert_eq!(q.kind, expected_kind, "wrong QuestionKind for {id}");
        assert!(
            q.citation
                .as_deref()
                .is_some_and(|c| c.contains(cite_substr)),
            "expected citation of {id} to contain {cite_substr:?}, got {:?}",
            q.citation
        );
    }

    // Verify Choice options on Item G status, IT-360.1 box, and supported NY residency options
    let item_g_tp = by_fact["ny.it203.item_g_status_tp"];
    assert_eq!(
        item_g_tp
            .choices
            .as_ref()
            .expect("item_g_status_tp choices")
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        vec!["1", "2", "3"]
    );
    let change_box = by_fact["ny.it360_1.residency_change_box"];
    assert_eq!(
        change_box
            .choices
            .as_ref()
            .expect("residency_change_box choices")
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        vec!["nyc", "yonkers", "both"]
    );
    let ny_res = by_fact["ny.residency"];
    assert!(
        ny_res
            .choices
            .as_ref()
            .unwrap()
            .iter()
            .all(|c| !c.label.contains("not supported"))
    );
}
