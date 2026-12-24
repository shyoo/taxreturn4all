//! Integration tests verifying Wave 5 PDF export, `t4a-session` form views,
//! and `t4a-extract` / token round-trips for:
//! - Federal Form 8283 Section B (Parts I–V)
//! - California Schedule CA (540) Part II charitable percentage limit (50% vs 60% Fed)
//! - New York Form IT-2105.9 Part 3 Regular Method
//! - Federal Form 2210 Part III Regular Method & Form 1040 Line 38 flow

use std::collections::BTreeMap;

use lopdf::Document;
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

#[test]
fn test_wave5_export_f8283_section_b() {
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
    set_str(&mut session, "us.taxpayer.dob", "1985-05-01");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Jordan");
    set_str(&mut session, "id.taxpayer.name.last", "Vance");
    set_str(&mut session, "id.taxpayer.ssn", "111-22-3333"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1985-05-01");

    set_str(&mut session, "id.address.street", "400 Parkside Ave");
    set_str(&mut session, "id.address.city", "Portland");
    set_str(&mut session, "id.address.state", "OR");
    set_str(&mut session, "id.address.zip", "97201");

    set_str(&mut session, "id.w2.0.employer.ein", "12-3456789"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Cascadia Lab");

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "30000.00".into()),
                ("2".into(), "1500.00".into()),
                ("17".into(), "1200.00".into()),
            ]),
        })
        .unwrap();

    set_money(&mut session, "us.scha.taxes.real_estate", "8000.00");

    // CB1 Section B Art (< $20,000) Row 0 with Parts I, IV, V complete
    set_str(&mut session, "us.f8283.b.l2.property_type", "c");
    set_str(
        &mut session,
        "us.f8283.b.l3.0.description",
        "Antique sterling silver tea service",
    );
    set_str(&mut session, "us.f8283.b.l3.0.condition", "Very good");
    set_money(&mut session, "us.f8283.b.l3.0.appraised_fmv", "12000.00");
    set_str(&mut session, "us.f8283.b.l3.0.date_acquired", "2016-08");
    set_str(
        &mut session,
        "us.f8283.b.l3.0.acquisition_manner",
        "inheritance",
    );
    set_money(&mut session, "us.f8283.b.l3.0.basis", "3500.00");
    set_money(
        &mut session,
        "us.f8283.b.l3.0.bargain_sale_received",
        "0.00",
    );
    set_str(
        &mut session,
        "us.f8283.b.l3.0.category",
        "capital_gain_first",
    );
    set_bool(&mut session, "us.f8283.b.l3.0.held_over_12_months", true);
    set_bool(
        &mut session,
        "us.f8283.b.l3.0.is_tangible_personal_property",
        true,
    );
    set_bool(&mut session, "us.f8283.b.l3.0.acknowledgment", true);

    set_str(
        &mut session,
        "us.f8283.b.p4.appraiser_name",
        "Elena Rostova",
    );
    set_str(
        &mut session,
        "us.f8283.b.p4.title",
        "Accredited Senior Appraiser",
    );
    set_str(
        &mut session,
        "us.f8283.b.p4.identifying_number",
        "AP-99412-OR",
    );
    set_str(
        &mut session,
        "us.f8283.b.p4.business_address",
        "400 Market St, Suite 210",
    );
    set_str(
        &mut session,
        "us.f8283.b.p4.city_state_zip",
        "Portland, OR 97201",
    );
    set_bool(&mut session, "us.f8283.b.p4.signed", true);
    set_str(&mut session, "us.f8283.b.p4.date_signed", "2025-07-02");
    set_bool(
        &mut session,
        "us.f8283.b.p4.appraisal_received_on_time",
        true,
    );
    set_bool(&mut session, "us.f8283.b.p4.fee_not_percentage", true);

    set_str(
        &mut session,
        "us.f8283.b.p5.donee_name",
        "Willamette Decorative Arts Museum",
    );
    set_str(&mut session, "us.f8283.b.p5.donee_ein", "93-0001234"); /* pii-ok: synthetic test EIN */
    set_str(&mut session, "us.f8283.b.p5.donee_address", "810 Park Ave");
    set_str(
        &mut session,
        "us.f8283.b.p5.donee_city_state_zip",
        "Portland, OR 97205",
    );
    set_str(&mut session, "us.f8283.b.p5.date_received", "2025-07-10");
    set_bool(&mut session, "us.f8283.b.p5.unrelated_use", false);
    set_str(
        &mut session,
        "us.f8283.b.p5.authorized_title",
        "Director of Finance",
    );
    set_bool(&mut session, "us.f8283.b.p5.signed", true);
    set_str(&mut session, "us.f8283.b.p5.date_signed", "2025-07-18");

    let f8283_view = session
        .get_form(GetFormRequest {
            form: "us.f8283".into(),
        })
        .unwrap();
    assert!(f8283_view.title.contains("8283"));

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_wave5_f8283_sec_b_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("f8283_section_b_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave5_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(resp.forms.contains(&"f8283".into()), "{:?}", resp.forms);

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(extracted.per_form_page_counts.get("f8283"), Some(&2));
    assert_eq!(
        v.get("us.f8283.b.l3.0.appraised_fmv").map(String::as_str),
        Some("12000")
    );
    assert_eq!(
        v.get("us.f8283.b.l3.0.amount_claimed").map(String::as_str),
        Some("12000")
    );
    assert_eq!(v.get("us.f8283.b.l2.c").map(String::as_str), Some("true"));
    assert_eq!(
        v.get("us.f8283.b.p5.l0.unrelated_use.no")
            .map(String::as_str),
        Some("true")
    );

    // Confirm Page 2 text fields (Part IV appraiser / Part V donee) rendered into the PDF
    let mut all_tokens = Vec::new();
    for &page_id in doc.get_pages().values() {
        all_tokens.extend(
            t4a_extract::extract_page_tokens(&doc, page_id)
                .into_iter()
                .map(|t| t.text),
        );
    }
    let joined = all_tokens.join(" ");
    assert!(joined.contains("Rostova"), "missing appraiser text");
    assert!(joined.contains("Willamette"), "missing donee text");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave5_export_ca_schca_charity_50pct_cap() {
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
    set_str(&mut session, "us.taxpayer.dob", "1980-06-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Morgan");
    set_str(&mut session, "id.taxpayer.name.last", "Hayes");
    set_str(&mut session, "id.taxpayer.ssn", "222-33-4444"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1980-06-15");

    set_str(&mut session, "id.address.street", "500 Oak St");
    set_str(&mut session, "id.address.city", "Sacramento");
    set_str(&mut session, "id.address.state", "CA");
    set_str(&mut session, "id.address.zip", "95814");

    set_str(&mut session, "id.w2.0.employer.ein", "34-5678901"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Valley Design Co");

    // $60,000 AGI stays below Single Schedule P exemption ($67,764) while triggering
    // CA's 50% federal-AGI cash limit ($30,000 vs federal 60% = $36,000 -> $33,000 allowed)
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "60000.00".into()),
                ("2".into(), "5000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "60000.00".into()),
                ("17".into(), "2500.00".into()),
            ]),
        })
        .unwrap();

    set_money(&mut session, "us.scha.taxes.real_estate", "3500.00");
    set_money(
        &mut session,
        "us.scha.charity.cash_first.0.amount",
        "33000.00",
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
    set_bool(&mut session, "ca.health_coverage.full_year", true);
    set_bool(&mut session, "ca.ftb3514.opt_out", true);

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_wave5_ca_charity_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("ca_schca_charity_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave5_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(resp.forms.contains(&"f540".into()), "{:?}", resp.forms);
    assert!(resp.forms.contains(&"schca".into()), "{:?}", resp.forms);

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(
        v.get("ca.schca.s2.l11.a").map(String::as_str),
        Some("33000")
    );
    assert_eq!(v.get("ca.schca.s2.l11.b").map(String::as_str), Some("3000"));
    assert_eq!(
        v.get("ca.schca.s2.l14.a").map(String::as_str),
        Some("33000")
    );
    assert_eq!(v.get("ca.schca.s2.l14.b").map(String::as_str), Some("3000"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave5_export_ny_it2105_9_regular_method() {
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
    set_str(&mut session, "us.taxpayer.dob", "1985-04-10");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Taylor");
    set_str(&mut session, "id.taxpayer.name.last", "Brooks");
    set_str(&mut session, "id.taxpayer.ssn", "333-44-5555"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1985-04-10");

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
                ("1".into(), "40000.00".into()),
                ("2".into(), "5000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "40000.00".into()),
                ("17".into(), "1200.00".into()),
            ]),
        })
        .unwrap();

    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "60000.00".into())]),
        })
        .unwrap();

    // PR1 Regular Method on IT-201
    set_bool(&mut session, "ny.it2105_9.prior_year.full_12_months", true);
    set_bool(
        &mut session,
        "ny.it2105_9.prior_year.had_tax_liability",
        true,
    );
    set_money(&mut session, "ny.it2105_9.prior_year.tax", "4000.00");
    set_money(&mut session, "ny.it2105_9.prior_year.ny_agi", "85000.00");
    set_money(&mut session, "ny.it2105_9.star_credit_received", "0.00");

    set_str(
        &mut session,
        "ny.it2105_9.estimated_payment.0.date",
        "2025-04-15",
    );
    set_money(
        &mut session,
        "ny.it2105_9.estimated_payment.0.amount",
        "200.00",
    );
    set_str(
        &mut session,
        "ny.it2105_9.estimated_payment.1.date",
        "2025-05-06",
    );
    set_money(
        &mut session,
        "ny.it2105_9.estimated_payment.1.amount",
        "1500.00",
    );
    set_str(
        &mut session,
        "ny.it2105_9.estimated_payment.2.date",
        "2025-11-10",
    );
    set_money(
        &mut session,
        "ny.it2105_9.estimated_payment.2.amount",
        "250.00",
    );
    set_str(
        &mut session,
        "ny.it2105_9.estimated_payment.3.date",
        "2026-01-10",
    );
    set_money(
        &mut session,
        "ny.it2105_9.estimated_payment.3.amount",
        "500.00",
    );
    set_str(&mut session, "ny.it2105_9.return_filed_date", "2026-04-15");
    set_money(&mut session, "ny.it2105_9.return_balance_paid", "1302.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_wave5_ny_it2105_9_reg_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("ny_it2105_9_regular_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave5_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(resp.forms.contains(&"it201".into()), "{:?}", resp.forms);
    assert!(resp.forms.contains(&"it2105_9".into()), "{:?}", resp.forms);

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(extracted.per_form_page_counts.get("it2105_9"), Some(&2));
    assert_eq!(v.get("ny.it2105_9.l25.a").map(String::as_str), Some("1000"));
    assert_eq!(v.get("ny.it2105_9.l26.b").map(String::as_str), Some("1800"));
    assert_eq!(v.get("ny.it2105_9.l39").map(String::as_str), Some("19"));
    assert_eq!(v.get("ny.it201.l81").map(String::as_str), Some("19"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_wave5_export_fed_f2210_regular_method() {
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
    set_str(&mut session, "us.taxpayer.dob", "1980-06-15");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Casey");
    set_str(&mut session, "id.taxpayer.name.last", "Morgan");
    set_str(&mut session, "id.taxpayer.ssn", "555-66-7777"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1980-06-15");

    set_str(&mut session, "id.address.street", "900 Elm St");
    set_str(&mut session, "id.address.city", "Austin");
    set_str(&mut session, "id.address.state", "TX");
    set_str(&mut session, "id.address.zip", "78701");

    set_str(&mut session, "id.w2.0.employer.ein", "67-8901234"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.w2.0.employer.name", "Lone Star Corp");
    set_str(&mut session, "id.1099-int.0.payer.ein", "78-9012345"); /* pii-ok: synthetic test fixture fake ein */
    set_str(&mut session, "id.1099-int.0.payer.name", "Capitol Bank");

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "100000.00".into()),
                ("2".into(), "4000.00".into()),
            ]),
        })
        .unwrap();

    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "20000.00".into())]),
        })
        .unwrap();

    // PR4 Federal Form 2210 Regular Method ($13 penalty -> Form 1040 Line 38 & Line 37 = $5,880)
    set_bool(&mut session, "us.prior.return_filed_12_months", true);
    set_money(&mut session, "us.prior.agi_2024", "100000.00");
    set_money(&mut session, "us.prior.tax_2024", "12000.00");
    set_bool(&mut session, "us.f2210.uses_regular_method", true);
    set_str(&mut session, "us.estimated_payment.0.date", "2025-05-20");
    set_money(&mut session, "us.estimated_payment.0.amount", "5000.00");
    set_str(&mut session, "us.estimated_payment.1.date", "2025-09-15");
    set_money(&mut session, "us.estimated_payment.1.amount", "1000.00");
    set_str(&mut session, "us.estimated_payment.2.date", "2026-01-15");
    set_money(&mut session, "us.estimated_payment.2.amount", "2000.00");

    let temp_dir =
        std::env::temp_dir().join(format!("t4a_wave5_fed_f2210_reg_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let export_path = temp_dir.join("fed_f2210_regular_export.pdf");

    let resp = match session.export_pdf(ExportPdfRequest {
        path: export_path.to_str().unwrap().into(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, "wave5_export.rs") => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(resp.forms.contains(&"f1040".into()), "{:?}", resp.forms);
    assert!(resp.forms.contains(&"f2210".into()), "{:?}", resp.forms);

    let doc = Document::load(&export_path).unwrap();
    let extracted = t4a_extract::extract_document(&doc).expect("extraction failed");
    let v = &extracted.values;

    assert_eq!(v.get("us.f1040.l38").map(String::as_str), Some("13"));
    assert_eq!(v.get("us.f1040.l37").map(String::as_str), Some("5880"));

    // Verify Form 2210 Page 2 rendered Line 19 = 13 and Section A installment amounts
    let mut found_f2210_p2 = false;
    for (&page_num, &page_id) in &doc.get_pages() {
        // Pages 1-2 are Form 1040; Form 2210 follows afterwards.
        if page_num <= 2 {
            continue;
        }
        let tokens = t4a_extract::extract_page_tokens(&doc, page_id);
        let texts: Vec<&str> = tokens.iter().map(|t| t.text.trim()).collect();
        if texts.iter().any(|t| *t == "6,000." || *t == "6000")
            && texts.iter().any(|t| *t == "13." || *t == "13")
        {
            found_f2210_p2 = true;
            break;
        }
    }
    assert!(
        found_f2210_p2,
        "expected Form 2210 Page 2 rendered tokens (`6,000.` and `13.`)"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}
