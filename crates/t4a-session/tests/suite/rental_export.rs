//! Integration tests for Schedule E, Form 8582, FTB 3801 & FTB 3885A PDF Export (Wave 4B).
//!
//! Covers Scenarios RE1–RE4 hand-derived in `research/SCHE-RENTAL-SCENARIOS-2025.md`:
//! - RE1: Single filer with rental profit -> exports `sche` (no Form 8582, FTB 3801, or FTB 3885A).
//! - RE2: MFJ filers with rental loss allowed under $25k exception -> exports `sche`, `f8582`, `f3801`.
//! - RE3: Single filer with two properties and MAGI phaseout -> exports `sche`, `f8582`, `f3801`.
//! - RE4: Single filer with foreign rental property (ADS) with CA depreciation difference -> exports `sche`, `f8582`, `f3801`, `f3885a`, `schca`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::Document;
use t4a_pdf::{FieldMap, fill, read_values};
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, GetFormRequest, NewReturnRequest, Session, SetFactRequest,
};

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

fn set_money(session: &mut Session, id: &str, val: &str) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(serde_json::json!(val)),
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

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn load_map(rel: &str) -> FieldMap {
    let content = std::fs::read_to_string(repo_root().join(rel)).unwrap();
    FieldMap::parse(&content).unwrap()
}

#[test]
fn test_re1_rental_profit_export() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ca.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1987-04-12");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Alex");
    set_str(&mut session, "id.taxpayer.name.last", "Morgan");
    set_str(&mut session, "id.taxpayer.ssn", "987-65-4320"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1987-04-12");

    set_str(&mut session, "id.address.street", "100 Main St");
    set_str(&mut session, "id.address.city", "Sacramento");
    set_str(&mut session, "id.address.state", "CA");
    set_str(&mut session, "id.address.zip", "95814");

    set_str(&mut session, "ca.residency", "full_year_resident");
    set_bool(&mut session, "ca.health_coverage.full_year", true);

    // W-2: $75,000 wages, $8,000 federal withholding, $3,500 CA withholding
    set_str(&mut session, "id.w2.0.employer.ein", "11-2233445"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Pacific Tech Corp");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "75000.00".into()),
                ("2".into(), "8000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "75000.00".into()),
                ("17".into(), "3500.00".into()),
            ]),
        })
        .unwrap();

    // Rental Property A: Single-family residence, 100% rental use, profit $6,000
    set_str(
        &mut session,
        "us.rental.property.0.address.street",
        "100 Main St",
    );
    set_str(
        &mut session,
        "us.rental.property.0.address.city",
        "Sacramento",
    );
    set_str(&mut session, "us.rental.property.0.address.state", "CA");
    set_str(&mut session, "us.rental.property.0.address.zip", "95814");
    set_int(&mut session, "us.rental.property.0.property_type", 1);
    set_int(&mut session, "us.rental.property.0.fair_rental_days", 365);
    set_int(&mut session, "us.rental.property.0.personal_use_days", 0);
    set_bool(&mut session, "us.rental.property.0.qjv", false);
    set_bool(
        &mut session,
        "us.rental.property.0.active_participation",
        true,
    );

    set_money(&mut session, "us.rental.property.0.l3", "24000.00");
    set_money(&mut session, "us.rental.property.0.l5", "200.00");
    set_money(&mut session, "us.rental.property.0.l7", "800.00");
    set_money(&mut session, "us.rental.property.0.l9", "1200.00");
    set_money(&mut session, "us.rental.property.0.l11", "1800.00");
    set_money(&mut session, "us.rental.property.0.l12", "6000.00");
    set_money(&mut session, "us.rental.property.0.l14", "1000.00");
    set_money(&mut session, "us.rental.property.0.l16", "2500.00");
    set_money(&mut session, "us.rental.property.0.l18_user", "4500.00");
    set_money(&mut session, "us.payment.amount_enclosed", "0.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_rental_export_re1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("re1_export.pdf");

    let resp = session
        .export_pdf(ExportPdfRequest {
            path: export_path.to_str().unwrap().into(),
        })
        .unwrap();

    // Exported forms must be ["f1040", "sch1", "sche", "f540"] (no f8582, f3801, f3885a)
    assert_eq!(resp.forms, vec!["f1040", "sch1", "sche", "f540"]);

    // Verify Schedule E field mappings via read_values
    let sche_map = load_map("forms/2025/sche.fields.toml");
    let sche_vals = t4a_session::export::extract_form_values(&session, &sche_map);
    let sche_doc = Document::load(repo_root().join(&sche_map.pdf)).unwrap();
    let sche_filled = fill(sche_doc, &sche_map, &sche_vals).unwrap();
    let sche_read = read_values(sche_filled.document(), &sche_map).unwrap();

    assert_eq!(
        sche_read.get("id.taxpayer.name").map(String::as_str),
        Some("Alex Morgan")
    );
    assert_eq!(
        sche_read.get("id.taxpayer.ssn").map(String::as_str),
        Some("987654320") /* pii-ok: synthetic test fixture fake ssn digits */
    );
    assert_eq!(
        sche_read.get("us.sche.l23a").map(String::as_str),
        Some("24000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23c").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23d").map(String::as_str),
        Some("4500")
    );
    assert_eq!(
        sche_read.get("us.sche.l23e").map(String::as_str),
        Some("18000")
    );
    assert_eq!(
        sche_read.get("us.sche.l24").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        sche_read.get("us.sche.l26").map(String::as_str),
        Some("6000")
    );
    assert_eq!(
        sche_read.get("us.rental.property.0.l3").map(String::as_str),
        Some("24000")
    );
    assert_eq!(
        sche_read
            .get("us.rental.property.0.l20")
            .map(String::as_str),
        Some("18000")
    );
    assert_eq!(
        sche_read
            .get("us.rental.property.0.l21")
            .map(String::as_str),
        Some("6000")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_re2_rental_loss_export() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status (MFJ)
    set_str(&mut session, "us.filing_status", "mfj");
    set_str(&mut session, "ca.filing_status", "mfj");
    set_str(&mut session, "us.taxpayer.marital_status_dec31", "married");
    set_str(&mut session, "us.taxpayer.dob", "1982-06-20");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_str(&mut session, "us.spouse.dob", "1984-09-15");
    set_bool(&mut session, "us.spouse.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "David");
    set_str(&mut session, "id.taxpayer.name.last", "Chen");
    set_str(&mut session, "id.taxpayer.ssn", "987-65-4321"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1982-06-20");

    set_str(&mut session, "id.spouse.name.first", "Sarah");
    set_str(&mut session, "id.spouse.name.last", "Chen");
    set_str(&mut session, "id.spouse.ssn", "987-65-4322"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.spouse.dob", "1984-09-15");

    set_str(&mut session, "id.address.street", "250 Pine St");
    set_str(&mut session, "id.address.city", "Fresno");
    set_str(&mut session, "id.address.state", "CA");
    set_str(&mut session, "id.address.zip", "93701");

    set_str(&mut session, "ca.residency", "full_year_resident");
    set_bool(&mut session, "ca.health_coverage.full_year", true);

    // W-2 Wages: David $60,000, Sarah $30,000 (total $90,000)
    set_str(&mut session, "id.w2.0.employer.ein", "22-3344556"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.w2.0.employer.name",
        "Central Valley Health",
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "60000.00".into()),
                ("2".into(), "6000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "60000.00".into()),
                ("17".into(), "2500.00".into()),
            ]),
        })
        .unwrap();

    set_str(&mut session, "id.w2.1.employer.ein", "33-4455667"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.1.employer.name", "Fresno Unified");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "30000.00".into()),
                ("2".into(), "2500.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "30000.00".into()),
                ("17".into(), "1000.00".into()),
            ]),
        })
        .unwrap();

    // Rental Property A: Loss -$14,000 ($18,000 rents, $32,000 expenses), QJV = true, Active = true
    set_str(
        &mut session,
        "us.rental.property.0.address.street",
        "250 Pine St",
    );
    set_str(&mut session, "us.rental.property.0.address.city", "Fresno");
    set_str(&mut session, "us.rental.property.0.address.state", "CA");
    set_str(&mut session, "us.rental.property.0.address.zip", "93701");
    set_int(&mut session, "us.rental.property.0.property_type", 1);
    set_int(&mut session, "us.rental.property.0.fair_rental_days", 365);
    set_int(&mut session, "us.rental.property.0.personal_use_days", 0);
    set_bool(&mut session, "us.rental.property.0.qjv", true);
    set_bool(
        &mut session,
        "us.rental.property.0.active_participation",
        true,
    );

    set_money(&mut session, "us.rental.property.0.l3", "18000.00");
    set_money(&mut session, "us.rental.property.0.l5", "300.00");
    set_money(&mut session, "us.rental.property.0.l7", "1200.00");
    set_money(&mut session, "us.rental.property.0.l9", "1500.00");
    set_money(&mut session, "us.rental.property.0.l12", "12000.00");
    set_money(&mut session, "us.rental.property.0.l14", "2000.00");
    set_money(&mut session, "us.rental.property.0.l16", "5000.00");
    set_money(&mut session, "us.rental.property.0.l18_user", "10000.00");

    // Elect to attach Form 8582
    set_bool(&mut session, "us.f8582.must_file", true);
    set_money(&mut session, "us.payment.amount_enclosed", "0.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_rental_export_re2_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("re2_export.pdf");

    let resp = session
        .export_pdf(ExportPdfRequest {
            path: export_path.to_str().unwrap().into(),
        })
        .unwrap();

    // Exported forms must be ["f1040", "sch1", "sche", "f8582", "f540", "f3801"]
    assert_eq!(
        resp.forms,
        vec!["f1040", "sch1", "sche", "f8582", "f540", "f3801"]
    );

    // Verify Schedule E field mappings via read_values
    let sche_map = load_map("forms/2025/sche.fields.toml");
    let sche_vals = t4a_session::export::extract_form_values(&session, &sche_map);
    let sche_filled = fill(
        Document::load(repo_root().join(&sche_map.pdf)).unwrap(),
        &sche_map,
        &sche_vals,
    )
    .unwrap();
    let sche_read = read_values(sche_filled.document(), &sche_map).unwrap();
    println!("sche_read keys: {:?}", sche_read.keys().collect::<Vec<_>>());
    println!("sche_read l26: {:?}", sche_read.get("us.sche.l26"));

    assert_eq!(
        sche_read.get("us.sche.l23a").map(String::as_str),
        Some("18000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23e").map(String::as_str),
        Some("32000")
    );
    assert_eq!(
        sche_read.get("us.sche.l25").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        sche_read.get("us.sche.l26").map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        sche_read
            .get("us.rental.property.0.l21")
            .map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        sche_read
            .get("us.rental.property.0.l22")
            .map(String::as_str),
        Some("14000")
    );

    // Verify Form 8582 field mappings via read_values
    let f8582_map = load_map("forms/2025/f8582.fields.toml");
    let f8582_vals = t4a_session::export::extract_form_values(&session, &f8582_map);
    let f8582_filled = fill(
        Document::load(repo_root().join(&f8582_map.pdf)).unwrap(),
        &f8582_map,
        &f8582_vals,
    )
    .unwrap();
    let f8582_read = read_values(f8582_filled.document(), &f8582_map).unwrap();

    assert_eq!(
        f8582_read.get("us.f8582.l1b").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l1d").map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l3").map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l4").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l9").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l11").map(String::as_str),
        Some("14000")
    );

    // Verify FTB 3801 field mappings via read_values
    let f3801_map = load_map("forms/2025/f3801.fields.toml");
    let f3801_vals = t4a_session::export::extract_form_values(&session, &f3801_map);
    let f3801_filled = fill(
        Document::load(repo_root().join(&f3801_map.pdf)).unwrap(),
        &f3801_map,
        &f3801_vals,
    )
    .unwrap();
    let f3801_read = read_values(f3801_filled.document(), &f3801_map).unwrap();

    assert_eq!(
        f3801_read.get("ca.ftb3801.l1b").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l1d").map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l3").map(String::as_str),
        Some("-14000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l4").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l9").map(String::as_str),
        Some("14000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l11").map(String::as_str),
        Some("14000")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_re3_two_properties_magi_phaseout_export() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ca.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1980-02-14");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Marcus");
    set_str(&mut session, "id.taxpayer.name.last", "Vance");
    set_str(&mut session, "id.taxpayer.ssn", "987-65-4323"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1980-02-14");

    set_str(&mut session, "id.address.street", "500 Oak Ave");
    set_str(&mut session, "id.address.city", "Oakland");
    set_str(&mut session, "id.address.state", "CA");
    set_str(&mut session, "id.address.zip", "94612");

    set_str(&mut session, "ca.residency", "full_year_resident");
    set_bool(&mut session, "ca.health_coverage.full_year", true);

    // W-2 Wages: $120,000 (MAGI = $120,000; phases out $25,000 allowance to $15,000)
    set_str(&mut session, "id.w2.0.employer.ein", "44-5566778"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Bay Area Consulting");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "120000.00".into()),
                ("2".into(), "18000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "120000.00".into()),
                ("17".into(), "8000.00".into()),
            ]),
        })
        .unwrap();

    // Property A (Index 0): Duplex (Type 2), Rents $18,000, Expenses $30,000 = Loss -$12,000
    set_str(
        &mut session,
        "us.rental.property.0.address.street",
        "500 Oak Ave",
    );
    set_str(&mut session, "us.rental.property.0.address.city", "Oakland");
    set_str(&mut session, "us.rental.property.0.address.state", "CA");
    set_str(&mut session, "us.rental.property.0.address.zip", "94612");
    set_int(&mut session, "us.rental.property.0.property_type", 2);
    set_int(&mut session, "us.rental.property.0.fair_rental_days", 365);
    set_int(&mut session, "us.rental.property.0.personal_use_days", 0);
    set_bool(
        &mut session,
        "us.rental.property.0.active_participation",
        true,
    );

    set_money(&mut session, "us.rental.property.0.l3", "18000.00");
    set_money(&mut session, "us.rental.property.0.l12", "12000.00");
    set_money(&mut session, "us.rental.property.0.l14", "4000.00");
    set_money(&mut session, "us.rental.property.0.l16", "4000.00");
    set_money(&mut session, "us.rental.property.0.l18_user", "10000.00");

    // Property B (Index 1): Single Family (Type 1), Rents $10,000, Expenses $20,000 = Loss -$10,000
    set_str(
        &mut session,
        "us.rental.property.1.address.street",
        "750 Elm St",
    );
    set_str(&mut session, "us.rental.property.1.address.city", "Oakland");
    set_str(&mut session, "us.rental.property.1.address.state", "CA");
    set_str(&mut session, "us.rental.property.1.address.zip", "94612");
    set_int(&mut session, "us.rental.property.1.property_type", 1);
    set_int(&mut session, "us.rental.property.1.fair_rental_days", 365);
    set_int(&mut session, "us.rental.property.1.personal_use_days", 0);
    set_bool(
        &mut session,
        "us.rental.property.1.active_participation",
        true,
    );

    set_money(&mut session, "us.rental.property.1.l3", "10000.00");
    set_money(&mut session, "us.rental.property.1.l12", "10000.00");
    set_money(&mut session, "us.rental.property.1.l16", "4000.00");
    set_money(&mut session, "us.rental.property.1.l18_user", "6000.00");
    set_money(&mut session, "us.payment.amount_enclosed", "0.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_rental_export_re3_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("re3_export.pdf");

    let resp = session
        .export_pdf(ExportPdfRequest {
            path: export_path.to_str().unwrap().into(),
        })
        .unwrap();

    // Exported forms must be ["f1040", "sch1", "sche", "f8582", "f540", "f3801"]
    assert_eq!(
        resp.forms,
        vec!["f1040", "sch1", "sche", "f8582", "f540", "f3801"]
    );

    // Verify Schedule E field mappings via read_values
    let sche_map = load_map("forms/2025/sche.fields.toml");
    let sche_vals = t4a_session::export::extract_form_values(&session, &sche_map);
    let sche_filled = fill(
        Document::load(repo_root().join(&sche_map.pdf)).unwrap(),
        &sche_map,
        &sche_vals,
    )
    .unwrap();
    let sche_read = read_values(sche_filled.document(), &sche_map).unwrap();
    println!("sche_read keys: {:?}", sche_read.keys().collect::<Vec<_>>());
    println!("sche_read l26: {:?}", sche_read.get("us.sche.l26"));

    assert_eq!(
        sche_read.get("us.sche.l23a").map(String::as_str),
        Some("28000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23e").map(String::as_str),
        Some("50000")
    );
    assert_eq!(
        sche_read.get("us.sche.l25").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        sche_read.get("us.sche.l26").map(String::as_str),
        Some("-15000")
    );

    // Verify Form 8582 field mappings via read_values
    let f8582_map = load_map("forms/2025/f8582.fields.toml");
    let f8582_vals = t4a_session::export::extract_form_values(&session, &f8582_map);
    let f8582_filled = fill(
        Document::load(repo_root().join(&f8582_map.pdf)).unwrap(),
        &f8582_map,
        &f8582_vals,
    )
    .unwrap();
    let f8582_read = read_values(f8582_filled.document(), &f8582_map).unwrap();

    assert_eq!(
        f8582_read.get("us.f8582.l1b").map(String::as_str),
        Some("22000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l1d").map(String::as_str),
        Some("-22000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l3").map(String::as_str),
        Some("-22000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l4").map(String::as_str),
        Some("22000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l5").map(String::as_str),
        Some("150000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l6").map(String::as_str),
        Some("120000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l7").map(String::as_str),
        Some("30000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l8").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l9").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l11").map(String::as_str),
        Some("15000")
    );

    // Verify FTB 3801 field mappings via read_values
    let f3801_map = load_map("forms/2025/f3801.fields.toml");
    let f3801_vals = t4a_session::export::extract_form_values(&session, &f3801_map);
    let f3801_filled = fill(
        Document::load(repo_root().join(&f3801_map.pdf)).unwrap(),
        &f3801_map,
        &f3801_vals,
    )
    .unwrap();
    let f3801_read = read_values(f3801_filled.document(), &f3801_map).unwrap();

    assert_eq!(
        f3801_read.get("ca.ftb3801.l1b").map(String::as_str),
        Some("22000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l1d").map(String::as_str),
        Some("-22000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l3").map(String::as_str),
        Some("-22000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l4").map(String::as_str),
        Some("22000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l5").map(String::as_str),
        Some("150000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l6").map(String::as_str),
        Some("120000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l7").map(String::as_str),
        Some("30000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l8").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l9").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l11").map(String::as_str),
        Some("15000")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_re4_foreign_rental_ads_adjustment_export() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    // Taxpayer identity & filing status
    set_str(&mut session, "us.filing_status", "single");
    set_str(&mut session, "ca.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1984-11-05");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Elena");
    set_str(&mut session, "id.taxpayer.name.last", "Rostova");
    set_str(&mut session, "id.taxpayer.ssn", "987-65-4324"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1984-11-05");

    set_str(&mut session, "id.address.street", "12 Baker St");
    set_str(&mut session, "id.address.city", "San Francisco");
    set_str(&mut session, "id.address.state", "CA");
    set_str(&mut session, "id.address.zip", "94102");

    set_str(&mut session, "ca.residency", "full_year_resident");
    set_bool(&mut session, "ca.health_coverage.full_year", true);

    // W-2 Wages: $80,000
    set_str(&mut session, "id.w2.0.employer.ein", "55-6677889"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Global FinTech Ltd");
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "10000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "80000.00".into()),
                ("17".into(), "4200.00".into()),
            ]),
        })
        .unwrap();

    // Foreign Property A (London, UK): 30-year ADS placed in service Aug 2020, basis $360,000, prior $52,500
    set_str(
        &mut session,
        "us.rental.property.0.address.street",
        "12 Baker St",
    );
    set_str(&mut session, "us.rental.property.0.address.city", "London");
    set_str(&mut session, "us.rental.property.0.address.state", "UK");
    set_str(&mut session, "us.rental.property.0.address.zip", "NW1 6XE");
    set_int(&mut session, "us.rental.property.0.property_type", 1);
    set_int(&mut session, "us.rental.property.0.fair_rental_days", 365);
    set_int(&mut session, "us.rental.property.0.personal_use_days", 0);
    set_bool(&mut session, "us.rental.property.0.is_foreign", true);
    set_bool(
        &mut session,
        "us.rental.property.0.active_participation",
        true,
    );

    set_int(
        &mut session,
        "us.rental.property.0.placed_in_service_year",
        2020,
    );
    set_int(
        &mut session,
        "us.rental.property.0.placed_in_service_month",
        8,
    );
    set_money(
        &mut session,
        "us.rental.property.0.building_basis",
        "360000.00",
    );
    set_money(
        &mut session,
        "us.rental.property.0.prior_depreciation",
        "52500.00",
    );

    // ADS eligibility flags
    for flag in [
        "owned_residential_building",
        "rental_only_from_placement",
        "mandatory_foreign_ads_from_placement",
        "no_tax_exempt_use",
        "no_tax_exempt_bond_financing",
        "no_lease_based_minimum",
        "unchanged_separate_building_cost_basis",
        "full_calendar_years_without_disposition",
        "non_table_sl_from_placement",
        "reconciled_allowed_or_allowable_history",
    ] {
        set_bool(
            &mut session,
            &format!("us.rental.property.0.eligibility.{flag}"),
            true,
        );
    }

    // Rental income and expenses: Rents $20,000, operating expenses $13,000, fed depr $12,000 -> total exp $25,000, loss -$5,000
    set_money(&mut session, "us.rental.property.0.l3", "20000.00");
    set_money(&mut session, "us.rental.property.0.l7", "1500.00");
    set_money(&mut session, "us.rental.property.0.l9", "2000.00");
    set_money(&mut session, "us.rental.property.0.l11", "2500.00");
    set_money(&mut session, "us.rental.property.0.l14", "3000.00");
    set_money(&mut session, "us.rental.property.0.l16", "4000.00");

    // California depreciation override: $9,000 (reflecting CA 40-year ADS)
    set_money(
        &mut session,
        "ca.rental.property.0.ca_depreciation_override",
        "9000.00",
    );

    // Elect to attach Form 8582
    set_bool(&mut session, "us.f8582.must_file", true);
    set_money(&mut session, "us.payment.amount_enclosed", "0.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_test_rental_export_re4_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let export_path = temp_dir.join("re4_export.pdf");

    let resp = session
        .export_pdf(ExportPdfRequest {
            path: export_path.to_str().unwrap().into(),
        })
        .unwrap();

    // Exported forms must include ["f1040", "sch1", "sche", "f8582", "f540", "schca", "f3801", "f3885a"]
    assert_eq!(
        resp.forms,
        vec![
            "f1040", "sch1", "sche", "f8582", "f540", "schca", "f3801", "f3885a"
        ]
    );

    // Verify Schedule E field mappings via read_values
    let sche_map = load_map("forms/2025/sche.fields.toml");
    let sche_vals = t4a_session::export::extract_form_values(&session, &sche_map);
    let sche_filled = fill(
        Document::load(repo_root().join(&sche_map.pdf)).unwrap(),
        &sche_map,
        &sche_vals,
    )
    .unwrap();
    let sche_read = read_values(sche_filled.document(), &sche_map).unwrap();
    println!("sche_read keys: {:?}", sche_read.keys().collect::<Vec<_>>());
    println!("sche_read l26: {:?}", sche_read.get("us.sche.l26"));

    assert_eq!(
        sche_read.get("us.sche.l23a").map(String::as_str),
        Some("20000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23d").map(String::as_str),
        Some("12000")
    );
    assert_eq!(
        sche_read.get("us.sche.l23e").map(String::as_str),
        Some("25000")
    );
    assert_eq!(
        sche_read.get("us.sche.l25").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        sche_read.get("us.sche.l26").map(String::as_str),
        Some("-5000")
    );

    // Verify Form 8582 field mappings via read_values
    let f8582_map = load_map("forms/2025/f8582.fields.toml");
    let f8582_vals = t4a_session::export::extract_form_values(&session, &f8582_map);
    let f8582_filled = fill(
        Document::load(repo_root().join(&f8582_map.pdf)).unwrap(),
        &f8582_map,
        &f8582_vals,
    )
    .unwrap();
    let f8582_read = read_values(f8582_filled.document(), &f8582_map).unwrap();

    assert_eq!(
        f8582_read.get("us.f8582.l1b").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l1d").map(String::as_str),
        Some("-5000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l3").map(String::as_str),
        Some("-5000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l4").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l9").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        f8582_read.get("us.f8582.l11").map(String::as_str),
        Some("5000")
    );

    // Verify FTB 3885A field mappings via read_values: Line 6 CA dep $9,000, Line 7 Fed dep $12,000, Line 8b $3,000
    let f3885a_map = load_map("forms/2025/f3885a.fields.toml");
    let f3885a_vals = t4a_session::export::extract_form_values(&session, &f3885a_map);
    let f3885a_filled = fill(
        Document::load(repo_root().join(&f3885a_map.pdf)).unwrap(),
        &f3885a_map,
        &f3885a_vals,
    )
    .unwrap();
    let f3885a_read = read_values(f3885a_filled.document(), &f3885a_map).unwrap();

    assert_eq!(
        f3885a_read.get("ca.ftb3885a.0.l6").map(String::as_str),
        Some("9000")
    );
    assert_eq!(
        f3885a_read.get("ca.ftb3885a.0.l7").map(String::as_str),
        Some("12000")
    );
    assert_eq!(
        f3885a_read.get("ca.ftb3885a.0.l8b").map(String::as_str),
        Some("3000")
    );

    // Verify FTB 3801 field mappings via read_values: Side 1 net loss $2,000 allowed
    let f3801_map = load_map("forms/2025/f3801.fields.toml");
    let f3801_vals = t4a_session::export::extract_form_values(&session, &f3801_map);
    let f3801_filled = fill(
        Document::load(repo_root().join(&f3801_map.pdf)).unwrap(),
        &f3801_map,
        &f3801_vals,
    )
    .unwrap();
    let f3801_read = read_values(f3801_filled.document(), &f3801_map).unwrap();

    assert_eq!(
        f3801_read.get("ca.ftb3801.l1b").map(String::as_str),
        Some("2000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l1d").map(String::as_str),
        Some("-2000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l3").map(String::as_str),
        Some("-2000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l4").map(String::as_str),
        Some("2000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l9").map(String::as_str),
        Some("2000")
    );
    assert_eq!(
        f3801_read.get("ca.ftb3801.l11").map(String::as_str),
        Some("2000")
    );

    // Verify Schedule CA (540) Line 5 Column C (addition) = $3,000
    let schca_map = load_map("forms/2025/schca.fields.toml");
    let schca_vals = t4a_session::export::extract_form_values(&session, &schca_map);
    let schca_filled = fill(
        Document::load(repo_root().join(&schca_map.pdf)).unwrap(),
        &schca_map,
        &schca_vals,
    )
    .unwrap();
    let schca_read = read_values(schca_filled.document(), &schca_map).unwrap();

    assert_eq!(
        schca_read.get("ca.schca.s1.l5.c").map(String::as_str),
        Some("3000")
    );

    // Perform round-trip extraction on the assembled PDF package
    let extracted = t4a_extract::extract_pdf(&export_path).expect("extraction failed");
    let v = &extracted.values;
    assert_eq!(v.get("us.sche.l26").map(String::as_str), Some("-5000"));
    assert_eq!(v.get("us.f8582.l11").map(String::as_str), Some("5000"));
    assert_eq!(v.get("ca.ftb3801.l11").map(String::as_str), Some("2000"));
    assert_eq!(v.get("ca.ftb3885a.0.l6").map(String::as_str), Some("9000"));
    assert_eq!(v.get("ca.ftb3885a.0.l7").map(String::as_str), Some("12000"));
    assert_eq!(v.get("ca.ftb3885a.0.l8b").map(String::as_str), Some("3000"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_rental_get_form_titles_and_lines() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    let expected_forms = [
        (
            "us.sche",
            "Schedule E (Form 1040) — Supplemental Income and Loss",
        ),
        ("us.f8582", "Form 8582 — Passive Activity Loss Limitations"),
        (
            "ca.f3801",
            "Form FTB 3801 — Passive Activity Loss Limitations",
        ),
        (
            "ca.f3885a",
            "Form FTB 3885A — Depreciation and Amortization Adjustments",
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
}
