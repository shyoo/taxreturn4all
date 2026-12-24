//! Integration tests verifying Wave 4 PDF export, `t4a-session` form views,
//! and `t4a-extract` round-trip extraction for:
//! - California Form 540NR and Schedule CA (540NR)
//! - Federal Form 4562 and Form 8283
//! - New York NY-7 Forms IT-2105.9, IT-209, and IT-227

use std::collections::BTreeMap;

use lopdf::Document;
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, GetFormRequest,
    NewReturnRequest, Session, SetFactRequest,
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
fn test_wave4_export_ca_540nr_and_schcanr() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1988-03-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Jordan");
    set_str(&mut session, "id.taxpayer.name.last", "Taylor");
    set_str(&mut session, "id.taxpayer.ssn", "111-22-3333"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1988-03-15");

    set_str(&mut session, "id.address.street", "450 Sierra St");
    set_str(&mut session, "id.address.city", "Reno");
    set_str(&mut session, "id.address.state", "NV");
    set_str(&mut session, "id.address.zip", "89501");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Sierra Logistics");
    set_str(&mut session, "id.1099-int.0.payer.ein", "23-4567890"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.1099-int.0.payer.name", "Nevada Bank");
    set_str(&mut session, "id.1099-div.0.payer.ein", "34-5678901"); /* pii-ok: synthetic test fixture fake ein */
    set_str(
        &mut session,
        "id.1099-div.0.payer.name",
        "Nevada Index Fund",
    );

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "90000.00".into()),
                ("2".into(), "10500.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "60000.00".into()),
                ("17".into(), "3000.00".into()),
            ]),
        })
        .unwrap();

    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "2500.00".into())]),
        })
        .unwrap();

    session
        .add_document(AddDocumentRequest {
            kind: "1099-div".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1a".into(), "1500.00".into())]),
        })
        .unwrap();

    // CA-NR1 nonresident inputs + $500 estimated tax (regression check: l82 > 0 is not CalEITC)
    set_str(&mut session, "ca.residency.status", "nonresident");
    set_str(&mut session, "ca.f540nr.domicile_state", "NV");
    set_str(&mut session, "ca.f540nr.nonresident_full_year_state", "NV");
    set_int(&mut session, "ca.f540nr.days_in_ca", 120);
    set_bool(&mut session, "ca.f540nr.owned_ca_property", false);
    set_money(&mut session, "ca.interest.resident_amount", "0.00");
    set_money(&mut session, "ca.dividends.resident_amount", "0.00");
    set_money(&mut session, "ca.estimated_tax.paid", "500.00");
    set_bool(&mut session, "ca.health_coverage.full_year", true);
    set_bool(&mut session, "ca.ftb3514.opt_out", true);

    let f540nr_view = session
        .get_form(GetFormRequest {
            form: "ca.f540nr".into(),
        })
        .unwrap();
    assert!(f540nr_view.title.contains("540NR"));
    assert!(!f540nr_view.lines.is_empty());

    let schcanr_view = session
        .get_form(GetFormRequest {
            form: "ca.schcanr".into(),
        })
        .unwrap();
    assert!(schcanr_view.title.contains("540NR"));
    assert!(!schcanr_view.lines.is_empty());

    let temp_dir = std::env::temp_dir().join(format!("t4a_wave4_ca_540nr_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("ca_540nr_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave4_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(
        resp.forms.contains(&"f540nr".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"schcanr".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"f540".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"schca".to_string()),
        "{:?}",
        resp.forms
    );

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ca.f540nr.l13").map(String::as_str), Some("94000"));
    assert_eq!(v.get("ca.f540nr.l32").map(String::as_str), Some("60000"));
    assert_eq!(v.get("ca.f540nr.l35").map(String::as_str), Some("56358"));
    assert_eq!(v.get("ca.f540nr.l74").map(String::as_str), Some("2872"));
    assert_eq!(v.get("ca.f540nr.l81").map(String::as_str), Some("3000"));
    assert_eq!(v.get("ca.f540nr.l82").map(String::as_str), Some("500"));
    assert_eq!(v.get("ca.schcanr.l5").map(String::as_str), Some("56358"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave4_export_f4562_and_f8283() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1985-04-12");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Morgan");
    set_str(&mut session, "id.taxpayer.name.last", "Chen");
    set_str(&mut session, "id.taxpayer.ssn", "222-33-4444"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1985-04-12");
    set_str(&mut session, "id.address.street", "200 Oak Ave");
    set_str(&mut session, "id.address.city", "Tacoma");
    set_str(&mut session, "id.address.state", "WA");
    set_str(&mut session, "id.address.zip", "98402");

    // Schedule C + Form 4562 Section 179 + 5-yr / 7-yr MACRS
    session
        .add_group_instance(AddGroupInstanceRequest {
            group: "us.schc".into(),
        })
        .unwrap();
    set_str(&mut session, "id.f4562.activity_name", "Chen Cloud Systems");
    set_money(&mut session, "us.schc.0.gross_receipts", "250000.00");
    set_money(&mut session, "us.schc.0.exp.l18", "70000.00");
    set_money(
        &mut session,
        "us.f4562.schc.0.l2.total_sec179_property_cost",
        "60000.00",
    );
    set_money(&mut session, "us.f4562.schc.0.sec179.0.cost", "40000.00");
    set_money(
        &mut session,
        "us.f4562.schc.0.sec179.0.elected_cost",
        "30000.00",
    );
    set_bool(&mut session, "us.f4562.schc.0.l14.elect_out", true);
    set_money(&mut session, "us.f4562.schc.0.gds.l19b.basis", "20000.00");
    set_money(&mut session, "us.f4562.schc.0.gds.l19c.basis", "10000.00");

    // Itemized deductions (> $15,750 standard deduction) + Form 8283 Section A Row 0
    set_money(&mut session, "us.scha.taxes.income", "15000.00");
    set_money(&mut session, "us.scha.taxes.real_estate", "8000.00");

    set_money(
        &mut session,
        "us.scha.charity.cash_first.0.amount",
        "1500.00",
    );
    set_money(
        &mut session,
        "us.scha.charity.cash_first.0.benefits",
        "0.00",
    );
    set_bool(
        &mut session,
        "us.scha.charity.cash_first.0.is_eligible",
        true,
    );
    set_bool(
        &mut session,
        "us.scha.charity.cash_first.0.has_acknowledgment",
        true,
    );

    set_str(
        &mut session,
        "us.f8283.a.l1.0.donee",
        "Harbor Community Thrift, 100 Bay St, Tacoma, WA 98402",
    );
    set_bool(&mut session, "us.f8283.a.l1.0.is_vehicle", false);
    set_str(
        &mut session,
        "us.f8283.a.l1.0.description",
        "Living room furniture set, good used condition",
    );
    set_str(
        &mut session,
        "us.f8283.a.l1.0.date_contributed",
        "2025-05-14",
    );
    set_str(&mut session, "us.f8283.a.l1.0.date_acquired", "2021-06");
    set_str(
        &mut session,
        "us.f8283.a.l1.0.acquisition_manner",
        "purchase",
    );
    set_money(&mut session, "us.f8283.a.l1.0.basis", "2000.00");
    set_money(&mut session, "us.f8283.a.l1.0.fmv", "1600.00");
    set_str(
        &mut session,
        "us.f8283.a.l1.0.fmv_method",
        "thrift_shop_value",
    );
    set_str(&mut session, "us.f8283.a.l1.0.category", "ordinary_first");
    set_bool(
        &mut session,
        "us.f8283.a.l1.0.is_clothing_or_household",
        true,
    );
    set_bool(&mut session, "us.f8283.a.l1.0.is_good_used_condition", true);
    set_bool(&mut session, "us.f8283.a.l1.0.acknowledgment", true);

    let f4562_view = session
        .get_form(GetFormRequest {
            form: "us.f4562".into(),
        })
        .unwrap();
    assert!(f4562_view.title.contains("4562"));
    assert!(!f4562_view.lines.is_empty());

    let f8283_view = session
        .get_form(GetFormRequest {
            form: "us.f8283".into(),
        })
        .unwrap();
    assert!(f8283_view.title.contains("8283"));
    assert!(!f8283_view.lines.is_empty());

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_wave4_f4562_f8283_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("f4562_f8283_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave4_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(
        resp.forms.contains(&"f1040".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"f4562".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"f8283".to_string()),
        "{:?}",
        resp.forms
    );

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("us.f4562.l12").map(String::as_str), Some("30000"));
    assert_eq!(v.get("us.f4562.l22").map(String::as_str), Some("35429"));
    assert_eq!(
        v.get("us.f8283.a.l1.0.fmv").map(String::as_str),
        Some("1600")
    );
    assert_eq!(
        v.get("us.f8283.a.l1.0.basis").map(String::as_str),
        Some("2000")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave4_export_ny7_it2105_9_and_it227() {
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
    set_str(&mut session, "us.taxpayer.dob", "1990-05-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Alex");
    set_str(&mut session, "id.taxpayer.name.last", "Mercer");
    set_str(&mut session, "id.taxpayer.ssn", "333-44-5555"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1990-05-15");

    set_str(&mut session, "id.address.street", "100 State St");
    set_str(&mut session, "id.address.city", "Albany");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "12207");

    set_str(&mut session, "ny.residency", "full_year_resident");
    set_str(&mut session, "ny.county", "Albany");
    set_str(
        &mut session,
        "ny.school_district.name",
        "Albany City School District",
    );
    set_str(&mut session, "ny.school_district.code", "005");
    set_bool(&mut session, "ny.foreign_financial_account", false);
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.nyc.living_quarters", false);
    set_bool(&mut session, "ny.nyc.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_money(&mut session, "ny.sales_use_tax", "0.00");

    set_str(&mut session, "id.w2.0.employer.ein", "45-6789012"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Hudson Tech LLC");
    set_str(&mut session, "id.1099-int.0.payer.ein", "56-7890123"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.1099-int.0.payer.name", "Albany Bank");

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "90000.00".into()),
                ("2".into(), "12000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "90000.00".into()),
                ("17".into(), "2000.00".into()),
            ]),
        })
        .unwrap();

    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "2000.00".into())]),
        })
        .unwrap();

    // Form IT-2105.9 (NY7-1) + Form IT-227 Line 1 voluntary contribution
    set_bool(&mut session, "ny.it2105_9.prior_year.full_12_months", true);
    set_bool(
        &mut session,
        "ny.it2105_9.prior_year.had_tax_liability",
        true,
    );
    set_money(&mut session, "ny.it2105_9.prior_year.tax", "3000.00");
    set_money(&mut session, "ny.it2105_9.prior_year.ny_agi", "70000.00");
    set_money(&mut session, "ny.it2105_9.star_credit_received", "0.00");
    set_bool(&mut session, "ny.it2105_9.short_method_eligible", true);
    set_bool(&mut session, "ny.it2105_9.paid_on_or_after_apr15", true);
    set_int(&mut session, "ny.it2105_9.days_paid_before_apr15", 0);
    set_money(&mut session, "ny.it227.l1.input", "25.00");

    let it2105_9_view = session
        .get_form(GetFormRequest {
            form: "ny.it2105_9".into(),
        })
        .unwrap();
    assert!(it2105_9_view.title.contains("IT-2105.9"));
    assert!(!it2105_9_view.lines.is_empty());

    let it227_view = session
        .get_form(GetFormRequest {
            form: "ny.it227".into(),
        })
        .unwrap();
    assert!(it227_view.title.contains("IT-227"));
    assert!(!it227_view.lines.is_empty());

    let temp_dir = std::env::temp_dir().join(format!(
        "t4a_wave4_ny7_it2105_9_it227_{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("ny7_it2105_9_it227_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave4_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(
        resp.forms.contains(&"it201".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"it2105_9".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"it227".to_string()),
        "{:?}",
        resp.forms
    );

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it2105_9.l24").map(String::as_str), Some("63"));
    assert_eq!(v.get("ny.it227.l1").map(String::as_str), Some("25"));
    assert_eq!(v.get("ny.it227.p2.l1").map(String::as_str), Some("25"));
    assert_eq!(v.get("ny.it201.l60").map(String::as_str), Some("25"));
    assert_eq!(v.get("ny.it201.l81").map(String::as_str), Some("63"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave4_export_ny7_it209() {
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
        "unmarried",
    );
    set_str(&mut session, "us.taxpayer.dob", "1993-05-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_eic", true);
    set_bool(&mut session, "us.main_home_in_us_over_half_year", true);
    set_bool(
        &mut session,
        "us.taxpayer.can_be_claimed_as_dependent",
        false,
    );
    set_bool(
        &mut session,
        "us.taxpayer.is_qualifying_child_of_another",
        false,
    );
    set_str(&mut session, "us.eic.prior_disallowance", "none");

    set_str(&mut session, "id.taxpayer.name.first", "Sam");
    set_str(&mut session, "id.taxpayer.name.last", "Miller");
    set_str(&mut session, "id.taxpayer.ssn", "444-55-6666"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1993-05-15");

    set_str(&mut session, "id.address.street", "200 Salina St");
    set_str(&mut session, "id.address.city", "Syracuse");
    set_str(&mut session, "id.address.state", "NY");
    set_str(&mut session, "id.address.zip", "13202");

    set_str(&mut session, "ny.residency", "full_year_resident");
    set_str(&mut session, "ny.county", "Onondaga");
    set_str(&mut session, "ny.school_district.name", "Syracuse");
    set_str(&mut session, "ny.school_district.code", "618");
    set_bool(&mut session, "ny.foreign_financial_account", false);
    set_bool(&mut session, "ny.yonkers.living_quarters", false);
    set_bool(&mut session, "ny.nyc.living_quarters", false);
    set_bool(&mut session, "ny.nyc.full_year_resident", false);
    set_bool(&mut session, "ny.yonkers.full_year_resident", false);
    set_money(&mut session, "ny.sales_use_tax", "0.00");

    set_str(&mut session, "id.w2.0.employer.ein", "67-8901234"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Central NY Services");

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "18000.00".into()),
                ("2".into(), "1200.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "18000.00".into()),
                ("17".into(), "200.00".into()),
            ]),
        })
        .unwrap();

    // Form IT-209 (NY7-3)
    set_bool(&mut session, "ny.it209.claim_credit", true);
    set_int(&mut session, "ny.it209.taxpayer_age", 32);
    set_int(&mut session, "ny.it209.noncustodial_children_count", 1);
    set_bool(&mut session, "ny.it209.scu_order_in_effect", true);
    set_bool(&mut session, "ny.it209.support_payments_current", true);
    set_bool(&mut session, "ny.it209.has_valid_ssn", true);
    set_bool(&mut session, "ny.it209.filed_form_2555", false);
    set_money(&mut session, "ny.it209.investment_income", "0.00");
    set_bool(&mut session, "ny.it209.claimed_federal_eic", true);
    set_bool(
        &mut session,
        "ny.it209.claimed_federal_eic_with_children",
        false,
    );
    set_money(&mut session, "ny.it209.federal_eic_amount", "83.00");

    let it209_view = session
        .get_form(GetFormRequest {
            form: "ny.it209".into(),
        })
        .unwrap();
    assert!(it209_view.title.contains("IT-209"));
    assert!(!it209_view.lines.is_empty());

    let temp_dir = std::env::temp_dir().join(format!("t4a_wave4_ny7_it209_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("ny7_it209_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave4_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };

    assert!(
        resp.forms.contains(&"it201".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        resp.forms.contains(&"it209".to_string()),
        "{:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"it215".to_string()),
        "{:?}",
        resp.forms
    );

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("ny.it209.l43").map(String::as_str), Some("866"));
    assert_eq!(v.get("ny.it201.l66").map(String::as_str), Some("866"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
