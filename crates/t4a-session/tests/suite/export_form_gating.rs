//! Integration tests for US and CA PDF export form gating predicates.
//!
//! Verifies that unnecessary / all-$0 forms are suppressed while legally required
//! $0-tax forms remain exported (`irs.i8889.2025`, `irs.i8995a.2025`, `irs.i8949.2025`,
//! `irs.i8606.2025`, `irs.i8959.2025`, `ftb.i3514.2025`, `ftb.i3801.2025`).
//! All fixtures are strictly synthetic.

use std::collections::BTreeMap;

use lopdf::Document;
use serde_json::json;
use t4a_graph::Value;
use t4a_money::Money;
use t4a_session::{AddDocumentRequest, NewReturnRequest, Session, SetFactRequest};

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

fn set_single_taxpayer(session: &mut Session, first: &str, last: &str, ssn: &str, ca: bool) {
    set(session, "us.filing_status", json!("single"));
    set(
        session,
        "us.taxpayer.marital_status_dec31",
        json!("never_married"),
    );
    set(session, "us.taxpayer.dob", json!("1988-03-15"));
    set(session, "us.taxpayer.ssn_valid_for_employment", json!(true));
    set(session, "us.eic.opt_out", json!(true));
    set(session, "id.taxpayer.name.first", json!(first));
    set(session, "id.taxpayer.name.last", json!(last));
    set(session, "id.taxpayer.ssn", json!(ssn));
    set(session, "id.address.street", json!("100 Example Ave"));
    set(session, "id.address.city", json!("Sacramento"));
    set(session, "id.address.state", json!("CA"));
    set(session, "id.address.zip", json!("95814"));
    if ca {
        set(session, "ca.filing_status", json!("single"));
        set(session, "ca.residency", json!("full_year_resident"));
        set(session, "ca.health_coverage.full_year", json!(true));
        set(session, "ca.use_tax.method", json!("none"));
    }
}

fn set_mfj_taxpayers(session: &mut Session, ca: bool) {
    set(session, "us.filing_status", json!("mfj"));
    set(
        session,
        "us.taxpayer.marital_status_dec31",
        json!("married"),
    );
    set(session, "us.taxpayer.dob", json!("1985-05-01"));
    set(session, "us.spouse.dob", json!("1986-06-01"));
    set(session, "us.taxpayer.ssn_valid_for_employment", json!(true));
    set(session, "us.spouse.ssn_valid_for_employment", json!(true));
    set(session, "us.eic.opt_out", json!(true));
    set(session, "id.taxpayer.name.first", json!("Alex"));
    set(session, "id.taxpayer.name.last", json!("Sample"));
    set(session, "id.taxpayer.ssn", json!("000-00-0101")); // pii-ok: synthetic test SSN
    set(session, "id.spouse.name.first", json!("Jordan"));
    set(session, "id.spouse.name.last", json!("Sample"));
    set(session, "id.spouse.ssn", json!("000-00-0102")); // pii-ok: synthetic test SSN
    set(session, "id.address.street", json!("200 Example St"));
    set(session, "id.address.city", json!("Sacramento"));
    set(session, "id.address.state", json!("CA"));
    set(session, "id.address.zip", json!("95814"));
    if ca {
        set(session, "ca.filing_status", json!("mfj"));
        set(session, "ca.residency", json!("full_year_resident"));
        set(session, "ca.health_coverage.full_year", json!(true));
        set(session, "ca.use_tax.method", json!("none"));
    }
}

fn all_months_coverage(session: &mut Session, owner: &str, coverage: &str) {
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
            json!(coverage),
        );
    }
}

#[test]
fn simple_w2_us_ca_exports_only_f1040_and_f540() {
    let mut session = new_session(&["ca"]);
    set_single_taxpayer(
        &mut session,
        "Morgan",
        "Sample",
        "000-00-0111", // pii-ok: synthetic test SSN
        true,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "65000.00".into()),
                ("2".into(), "9000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "65000.00".into()),
                ("17".into(), "4000.00".into()),
            ]),
        })
        .unwrap();

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert_eq!(resp.forms, vec!["f1040", "f540"]);
}

#[test]
fn mfj_both_hdhp_confirmed_only_one_spouse_hsa_exports_one_f8889() {
    let mut session = new_session(&[]);
    set_mfj_taxpayers(&mut session, false);
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "120000.00".into()),
                ("2".into(), "15000.00".into()),
            ]),
        })
        .unwrap();

    // Both spouses confirm HDHP coverage (so both have validated == true),
    // but only taxpayer has HSA contributions.
    for owner in ["taxpayer", "spouse"] {
        all_months_coverage(&mut session, owner, "family");
        set(
            &mut session,
            &format!("us.hsa.{owner}.is_active"),
            json!(true),
        );
        set(
            &mut session,
            &format!("us.hsa.{owner}.is_eligibility_confirmed"),
            json!(true),
        );
    }
    set(
        &mut session,
        "us.hsa.taxpayer.contributions",
        json!("3000.00"),
    );
    set(
        &mut session,
        "us.hsa.taxpayer.family_allocation",
        json!("8550.00"),
    );
    set(
        &mut session,
        "us.hsa.taxpayer.is_family_allocation_confirmed",
        json!(true),
    );
    set(
        &mut session,
        "us.hsa.spouse.family_allocation",
        json!("0.00"),
    );
    set(
        &mut session,
        "us.hsa.spouse.is_family_allocation_confirmed",
        json!(true),
    );

    assert_eq!(
        session.graph().get_value("us.f8889.taxpayer.validated"),
        &Value::Bool(true)
    );
    assert_eq!(
        session.graph().get_value("us.f8889.spouse.validated"),
        &Value::Bool(true)
    );

    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8889".to_string()),
        "forms={:?}",
        resp.forms
    );

    let doc = Document::load_mem(&bytes).unwrap();
    let mut f8889_pages = Vec::new();
    for pno in doc.get_pages().keys() {
        let txt = doc.extract_text(&[*pno]).unwrap_or_default();
        if txt.contains("8889") && txt.contains("Health Savings Accounts") {
            f8889_pages.push(txt);
        }
    }
    assert_eq!(
        f8889_pages.len(),
        1,
        "expected exactly 1 Form 8889 page, got {}",
        f8889_pages.len()
    );
    assert!(
        f8889_pages[0].contains("Alex Sample") || f8889_pages[0].contains("000000101"),
        "expected taxpayer Form 8889 copy"
    );
    assert!(
        !f8889_pages[0].contains("Jordan Sample") && !f8889_pages[0].contains("000000102"),
        "spouse Form 8889 copy must not be printed when spouse has $0 HSA activity"
    );
}

#[test]
fn covered_only_1099b_direct_to_schd_omits_blank_f8949() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Casey",
        "Sample",
        "000-00-0121", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "12000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-b".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1d".into(), "12500.00".into()),
                ("1e".into(), "14000.00".into()),
                ("2".into(), "short".into()),
                ("12".into(), "true".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-b".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1d".into(), "30000.00".into()),
                ("1e".into(), "21000.00".into()),
                ("2".into(), "long".into()),
                ("12".into(), "true".into()),
            ]),
        })
        .unwrap();
    set(&mut session, "us.1099-b.0.records_complete", json!(true));
    set(&mut session, "us.1099-b.0.wash_sale_reviewed", json!(true));
    set(&mut session, "us.1099-b.1.records_complete", json!(true));
    set(&mut session, "us.1099-b.1.wash_sale_reviewed", json!(true));

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"schd".to_string()),
        "forms={:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"f8949".to_string()),
        "covered-only Box A/D 1099-B lots must not emit blank Form 8949: forms={:?}",
        resp.forms
    );
}

#[test]
fn high_income_phased_out_sstb_zero_qbi_and_zero_carryforward_omits_f8995a() {
    let mut session = new_session(&[]);
    set_mfj_taxpayers(&mut session, false);
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "600000.00".into()),
                ("2".into(), "180000.00".into()),
            ]),
        })
        .unwrap();
    set(&mut session, "us.f8995a.biz.0.is_sstb", json!(true));
    set(&mut session, "us.f8995a.biz.0.qbi_input", json!("50000.00"));

    assert_eq!(
        session.graph().get_value("us.f8995a.active"),
        &Value::Bool(true)
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l13a").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("us.f8995a.l39").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("us.f8995a.l40").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session
            .graph()
            .get_value("us.f8995a.schc_l6_carryforward")
            .as_money(),
        Some(Money::ZERO)
    );

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        !resp.forms.contains(&"f8995a".to_string()),
        "all-$0 Form 8995-A must be suppressed: forms={:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"f8995".to_string()),
        "Form 8995 must not be emitted either: forms={:?}",
        resp.forms
    );
}

#[test]
fn ca_caleitc_eligible_but_zero_credit_omits_f3514() {
    let mut session = new_session(&["ca"]);
    set_single_taxpayer(
        &mut session,
        "Riley",
        "Sample",
        "000-00-0131", // pii-ok: synthetic test SSN
        true,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "45000.00".into()),
                ("2".into(), "4500.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "45000.00".into()),
                ("17".into(), "1500.00".into()),
            ]),
        })
        .unwrap();
    set(
        &mut session,
        "ca.ftb3514.eligibility_confirmed",
        json!(true),
    );
    set(&mut session, "ca.ftb3514.investment_income", json!("0.00"));
    // Simulate a state graph reporting ca.f3514.eligible == true while all credits remain $0.
    // (The TY2025 CSV lookup table returns >= $1 for every whole dollar in 1..=32900.)
    session
        .graph_mut()
        .set_value("ca.f3514.eligible", Value::Bool(true));

    assert_eq!(
        session.graph().get_value("ca.f3514.eligible"),
        &Value::Bool(true)
    );
    assert_eq!(
        session.graph().get_value("ca.f540.l75").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("ca.f540.l76").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("ca.f540.l77").as_money(),
        Some(Money::ZERO)
    );

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert_eq!(
        session.graph().get_value("ca.f3514.eligible"),
        &Value::Bool(true),
        "override test precondition: eligible flag remained true"
    );
    assert!(
        !resp.forms.contains(&"f3514".to_string()),
        "eligible-but-$0-credit FTB 3514 must be suppressed: forms={:?}",
        resp.forms
    );
}

#[test]
fn rental_net_profit_without_passive_loss_omits_f8582_and_f3801() {
    let mut session = new_session(&["ca"]);
    set_single_taxpayer(
        &mut session,
        "Taylor",
        "Sample",
        "000-00-0141", // pii-ok: synthetic test SSN
        true,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "75000.00".into()),
                ("2".into(), "12000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "75000.00".into()),
                ("17".into(), "4500.00".into()),
            ]),
        })
        .unwrap();

    // Profitable rental property with a CA depreciation override that creates FTB 3885A
    // and Schedule CA line 5c adjustments while both federal and CA stay in net profit.
    set(&mut session, "us.rental.property.0.property_type", json!(1));
    set(
        &mut session,
        "us.rental.property.0.address.street",
        json!("300 Rental Way"),
    );
    set(
        &mut session,
        "us.rental.property.0.address.city",
        json!("Sacramento"),
    );
    set(
        &mut session,
        "us.rental.property.0.address.state",
        json!("CA"),
    );
    set(
        &mut session,
        "us.rental.property.0.address.zip",
        json!("95814"),
    );
    set(
        &mut session,
        "us.rental.property.0.fair_rental_days",
        json!(365),
    );
    set(
        &mut session,
        "us.rental.property.0.personal_use_days",
        json!(0),
    );
    set(&mut session, "us.rental.property.0.is_foreign", json!(true));
    set(
        &mut session,
        "us.rental.property.0.active_participation",
        json!(true),
    );
    set(
        &mut session,
        "us.rental.property.0.placed_in_service_year",
        json!(2020),
    );
    set(
        &mut session,
        "us.rental.property.0.placed_in_service_month",
        json!(8),
    );
    set(
        &mut session,
        "us.rental.property.0.building_basis",
        json!("360000.00"),
    );
    set(
        &mut session,
        "us.rental.property.0.prior_depreciation",
        json!("52500.00"),
    );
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
        set(
            &mut session,
            &format!("us.rental.property.0.eligibility.{flag}"),
            json!(true),
        );
    }
    // Rents $30,000, expenses $2,000, fed ADS depr $12,000 -> fed profit $16,000.
    set(&mut session, "us.rental.property.0.l3", json!("30000.00"));
    set(&mut session, "us.rental.property.0.l7", json!("2000.00"));

    // First verify matching federal/CA depreciation: only sche exported, no f8582/f3801/f3885a.
    let (_bytes, resp_same) = session.export_pdf_bytes().unwrap();
    assert!(
        resp_same.forms.contains(&"sche".to_string()),
        "{:?}",
        resp_same.forms
    );
    assert!(
        !resp_same.forms.contains(&"f8582".to_string()),
        "{:?}",
        resp_same.forms
    );
    assert!(
        !resp_same.forms.contains(&"f3801".to_string()),
        "{:?}",
        resp_same.forms
    );
    assert!(
        !resp_same.forms.contains(&"f3885a".to_string()),
        "{:?}",
        resp_same.forms
    );

    // Now introduce a CA depreciation override ($9,000 vs $12,000 federal -> +$3,000 CA addition).
    // Both federal ($16,000) and CA ($19,000) remain net profit with zero passive losses.
    set(
        &mut session,
        "ca.rental.property.0.ca_depreciation_override",
        json!("9000.00"),
    );
    assert_eq!(
        session.graph().get_value("ca.ftb3885a.0.l8b").as_money(),
        Some(Money::from_dollars(3000))
    );
    assert_eq!(
        session.graph().get_value("ca.schca.s1.l5.c").as_money(),
        Some(Money::from_dollars(3000))
    );
    assert_eq!(
        session.graph().get_value("ca.ftb3801.l1b").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("ca.ftb3801.l1c").as_money(),
        Some(Money::ZERO)
    );

    let (_bytes, resp_diff) = session.export_pdf_bytes().unwrap();
    assert!(
        resp_diff.forms.contains(&"sche".to_string()),
        "{:?}",
        resp_diff.forms
    );
    assert!(
        resp_diff.forms.contains(&"f3885a".to_string()),
        "{:?}",
        resp_diff.forms
    );
    assert!(
        resp_diff.forms.contains(&"schca".to_string()),
        "{:?}",
        resp_diff.forms
    );
    assert!(
        !resp_diff.forms.contains(&"f8582".to_string()),
        "net-profit rental must not emit Form 8582: {:?}",
        resp_diff.forms
    );
    assert!(
        !resp_diff.forms.contains(&"f3801".to_string()),
        "positive-only rental with CA depr diff and zero losses must not emit FTB 3801: {:?}",
        resp_diff.forms
    );
}

#[test]
fn backdoor_roth_zero_taxable_still_exports_f8606() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Devon",
        "Sample",
        "000-00-0151", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "200000.00".into()),
                ("2".into(), "40000.00".into()),
            ]),
        })
        .unwrap();
    set(&mut session, "us.w2.0.box13.retirement", json!(true));
    set(
        &mut session,
        "us.ira_contributions.taxpayer",
        json!("7000.00"),
    );
    set(&mut session, "us.ira.taxpayer.prior_basis", json!("0.00"));
    set(
        &mut session,
        "us.ira.taxpayer.year_end_value",
        json!("0.00"),
    );
    session
        .add_document(AddDocumentRequest {
            kind: "1099-r".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "7000.00".into()),
                ("2a".into(), "7000.00".into()),
                ("7".into(), "2".into()),
                ("7.ira_sep_simple".into(), "true".into()),
                ("is_conversion".into(), "true".into()),
            ]),
        })
        .unwrap();

    assert_eq!(
        session
            .graph()
            .get_value("us.f8606.taxpayer.l18")
            .as_money(),
        Some(Money::ZERO)
    );
    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8606".to_string()),
        "Backdoor Roth with $0 taxable must still export Form 8606: forms={:?}",
        resp.forms
    );
}

#[test]
fn w2_code_w_hsa_zero_personal_deduction_still_exports_f8889() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Jamie",
        "Sample",
        "000-00-0161", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "95000.00".into()),
                ("2".into(), "14000.00".into()),
                ("12a.code".into(), "W".into()),
                ("12a.amount".into(), "2000.00".into()),
            ]),
        })
        .unwrap();
    all_months_coverage(&mut session, "taxpayer", "self_only");
    set(
        &mut session,
        "us.hsa.taxpayer.is_eligibility_confirmed",
        json!(true),
    );

    assert_eq!(
        session
            .graph()
            .get_value("us.f8889.taxpayer.l13")
            .as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("us.f8889.taxpayer.l9").as_money(),
        Some(Money::from_dollars(2000))
    );

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8889".to_string()),
        "W-2 Code W HSA with $0 personal deduction must still export Form 8889: forms={:?}",
        resp.forms
    );
}

#[test]
fn hsa_additional_tax_does_not_emit_blank_f8606() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Quinn",
        "Sample",
        "000-00-0171", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "85000.00".into()),
                ("2".into(), "15000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-sa".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "1000.00".into()), ("3".into(), "1".into())]),
        })
        .unwrap();
    set(
        &mut session,
        "us.hsa.taxpayer.qualified_expenses",
        json!("0.00"),
    );

    assert_eq!(
        session.graph().get_value("us.sch2.l17c").as_money(),
        Some(Money::from_dollars(200))
    );
    assert_eq!(
        session.graph().get_value("us.sch2.l18").as_money(),
        Some(Money::from_dollars(200))
    );

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8889".to_string()),
        "forms={:?}",
        resp.forms
    );
    assert!(
        !resp.forms.contains(&"f8606".to_string()),
        "HSA additional tax on Schedule 2 line 18 must not emit blank Form 8606: forms={:?}",
        resp.forms
    );
}

#[test]
fn f8959_withholding_credit_with_zero_additional_tax_still_exports_f8959() {
    let mut session = new_session(&[]);
    set_mfj_taxpayers(&mut session, false);
    // One spouse earns $220,000 so employer withholds 0.9% Additional Medicare Tax on $20,000 ($180),
    // while combined MFJ wages remain below the $250,000 threshold (Schedule 2 line 11 == $0).
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "220000.00".into()),
                ("2".into(), "35000.00".into()),
                ("5".into(), "220000.00".into()),
                ("6".into(), "3370.00".into()),
            ]),
        })
        .unwrap();

    assert_eq!(
        session.graph().get_value("us.sch2.l11").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(
        session.graph().get_value("us.f8959.l24").as_money(),
        Some(Money::from_dollars(180))
    );
    assert_eq!(
        session.graph().get_value("us.f8959.must_file"),
        &Value::Bool(true)
    );

    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f8959".to_string()),
        "Form 8959 must be exported when Additional Medicare Tax was withheld even if net tax is $0: forms={:?}",
        resp.forms
    );
}

#[test]
fn f1116_passive_over_direct_limit_exports_filled_form_1116_and_omits_manual_attachment_note() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Morgan",
        "Sample",
        "000-00-0121", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "10000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-div".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1a".into(), "8000.00".into()),
                ("7".into(), "450.00".into()),
                ("foreign_tax.is_eligible".into(), "true".into()),
                ("foreign_tax.refundable_excess".into(), "0.00".into()),
                ("foreign_tax.related_payment_tax".into(), "0.00".into()),
            ]),
        })
        .unwrap();
    set(
        &mut session,
        "us.f1116.passive.gross_foreign_income",
        json!("8000.00"),
    );

    let l35 = session
        .graph()
        .get_value("us.f1116.l35")
        .as_money()
        .unwrap();
    assert!(l35 > Money::ZERO, "expected positive Form 1116 credit");
    assert_eq!(
        session.graph().get_value("us.sch3.l1").as_money(),
        Some(l35)
    );
    let expected_dollars = ((l35.cents() + 50) / 100).to_string();

    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        resp.forms.contains(&"f1116".to_string()),
        "Form 1116 must be exported when taxes exceed direct limit: forms={:?}",
        resp.forms
    );
    let doc = Document::load_mem(&bytes).unwrap();
    let cover = doc.extract_text(&[1]).unwrap();
    assert!(
        !cover.contains("Attach Form 1116"),
        "cover sheet should not ask user to manually attach generated Form 1116:\n{cover}"
    );

    let mut f1116_p1 = Vec::new();
    let mut f1116_p2 = Vec::new();
    for p in 1..=(doc.get_pages().len() as u32) {
        let txt = doc.extract_text(&[p]).unwrap();
        if txt.contains("Form 1116") && txt.contains("Foreign Country or U.S. Territory") {
            f1116_p1.push(txt);
        } else if txt.contains("Form 1116 (2025)") && txt.contains("Figuring the Credit") {
            f1116_p2.push(txt);
        }
    }
    assert_eq!(f1116_p1.len(), 1, "expected 1 Form 1116 page 1");
    assert_eq!(f1116_p2.len(), 1, "expected 1 Form 1116 page 2");
    assert!(f1116_p1[0].contains("RIC"), "expected RIC label on line i");
    assert!(
        f1116_p1[0].contains("8000"),
        "expected gross income 8000 on page 1"
    );
    assert!(
        f1116_p1[0].contains("450"),
        "expected foreign tax 450 on page 1"
    );
    assert!(
        f1116_p2[0].contains(&expected_dollars),
        "expected credit {expected_dollars} on page 2"
    );
}

#[test]
fn f1116_multi_category_passive_and_general_exports_two_copies_with_part_iv_on_largest_only() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Morgan",
        "Sample",
        "000-00-0122", // pii-ok: synthetic test SSN
        false,
    );
    set(&mut session, "us.taxpayer.dob", json!("1960-05-01"));
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "50000.00".into()),
                ("2".into(), "5000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "20000.00".into())]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "10000.00".into()),
                ("6".into(), "1500.00".into()),
                ("foreign_tax.is_eligible".into(), "true".into()),
                ("foreign_tax.refundable_excess".into(), "0.00".into()),
                ("foreign_tax.related_payment_tax".into(), "0.00".into()),
            ]),
        })
        .unwrap();
    set(
        &mut session,
        "us.f1116.general.gross_foreign_income",
        json!("20000.00"),
    );
    set(&mut session, "us.f1116.general.tax_paid", json!("5000.00"));
    set(
        &mut session,
        "us.f1116.passive.gross_foreign_income",
        json!("10000.00"),
    );
    set(
        &mut session,
        "us.f1116.passive.foreign_qdcg_confirmed_zero",
        json!(true),
    );

    let general_l24 = session
        .graph()
        .get_value("us.f1116.general.l24")
        .as_money()
        .unwrap();
    let passive_l24 = session
        .graph()
        .get_value("us.f1116.passive.l24")
        .as_money()
        .unwrap();
    let l35 = session
        .graph()
        .get_value("us.f1116.l35")
        .as_money()
        .unwrap();
    assert!(general_l24 > passive_l24);
    assert_eq!(
        session.graph().get_value("us.sch3.l1").as_money(),
        Some(l35)
    );
    let total_dollars = ((l35.cents() + 50) / 100).to_string();
    let passive_dollars = ((passive_l24.cents() + 50) / 100).to_string();

    let (bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(resp.forms.contains(&"f1116".to_string()));

    let doc = Document::load_mem(&bytes).unwrap();
    let mut f1116_p2 = Vec::new();
    for p in 1..=(doc.get_pages().len() as u32) {
        let txt = doc.extract_text(&[p]).unwrap();
        if txt.contains("Form 1116 (2025)") && txt.contains("Figuring the Credit") {
            f1116_p2.push(txt);
        }
    }
    assert_eq!(
        f1116_p2.len(),
        2,
        "expected 2 Form 1116 copies (4 pages total)"
    );
    // First copy (summary = general, larger l24) contains Part IV totals (total_dollars & passive_dollars).
    assert!(
        f1116_p2[0].contains(&total_dollars),
        "first Form 1116 copy (summary) missing Part IV total {total_dollars}"
    );
    assert!(
        f1116_p2[0].contains(&passive_dollars),
        "first Form 1116 copy (summary) missing passive line 27 {passive_dollars}"
    );
    // Second copy (passive attachment) must NOT contain the combined Part IV total (irs.i1116.2025 p. 25).
    assert!(
        !f1116_p2[1].contains(&total_dollars),
        "second Form 1116 copy must leave Part IV blank (found {total_dollars})"
    );
}

#[test]
fn f1116_direct_election_within_limit_does_not_export_f1116() {
    let mut session = new_session(&[]);
    set_single_taxpayer(
        &mut session,
        "Morgan",
        "Sample",
        "000-00-0123", // pii-ok: synthetic test SSN
        false,
    );
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "70000.00".into()),
                ("2".into(), "8000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-div".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1a".into(), "3000.00".into()),
                ("7".into(), "150.00".into()),
                ("foreign_tax.is_eligible".into(), "true".into()),
                ("foreign_tax.refundable_excess".into(), "0.00".into()),
                ("foreign_tax.related_payment_tax".into(), "0.00".into()),
            ]),
        })
        .unwrap();
    set(
        &mut session,
        "us.foreign_tax.elect_without_1116",
        json!(true),
    );
    for id in [
        "us.foreign_tax.is_eligible_individual",
        "us.foreign_tax.has_only_passive_foreign_income",
        "us.foreign_tax.has_all_income_on_qualified_statements",
        "us.foreign_tax.has_no_line12_reductions",
        "us.foreign_tax.has_no_special_cases",
    ] {
        set(&mut session, id, json!(true));
    }
    set(
        &mut session,
        "us.foreign_tax.has_other_foreign_taxes",
        json!(false),
    );
    set(
        &mut session,
        "us.foreign_tax.has_redetermination",
        json!(false),
    );

    assert_eq!(
        session.graph().get_value("us.sch3.l1").as_money(),
        Some(Money::from_dollars(150))
    );
    let (_bytes, resp) = session.export_pdf_bytes().unwrap();
    assert!(
        !resp.forms.contains(&"f1116".to_string()),
        "direct § 904(j) election must not export Form 1116: forms={:?}",
        resp.forms
    );
}

#[test]
fn list_export_forms_matches_exported_pdf_forms_one_for_one() {
    let mut session = new_session(&["ca"]);
    set_mfj_taxpayers(&mut session, true);
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "140000.00".into()),
                ("2".into(), "22000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "140000.00".into()),
                ("17".into(), "9000.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "2100.00".into())]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-div".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1a".into(), "1800.00".into()),
                ("1b".into(), "1400.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1099-b".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("entry_mode".into(), "individual".into()),
                ("1a".into(), "100 sh VTI".into()),
                ("1b".into(), "2022-05-01".into()),
                ("1c".into(), "2025-09-15".into()),
                ("1d".into(), "25000.00".into()),
                ("1e".into(), "18000.00".into()),
                ("2".into(), "long".into()),
                ("5".into(), "true".into()),
                ("12".into(), "false".into()),
            ]),
        })
        .unwrap();
    set(&mut session, "us.1099-b.0.records_complete", json!(true));
    set(&mut session, "us.1099-b.0.wash_sale_reviewed", json!(true));
    set(&mut session, "us.scha.taxes.real_estate", json!("14000.00"));
    set(
        &mut session,
        "us.scha.taxes.personal_property",
        json!("1200.00"),
    );
    set(&mut session, "us.scha.mortgage.is_eligible", json!(true));
    set(
        &mut session,
        "us.scha.mortgage.newer_acquisition_average",
        json!("500000.00"),
    );
    session
        .add_document(AddDocumentRequest {
            kind: "1098".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "22000.00".into()),
                ("2".into(), "500000.00".into()),
                ("3".into(), "2022-04-01".into()),
            ]),
        })
        .unwrap();
    set(
        &mut session,
        "us.scha.charity.cash_first.0.amount",
        json!("2500.00"),
    );
    set(
        &mut session,
        "us.scha.charity.cash_first.0.benefits",
        json!("0.00"),
    );
    set(
        &mut session,
        "us.scha.charity.cash_first.0.is_eligible",
        json!(true),
    );
    set(
        &mut session,
        "us.scha.charity.cash_first.0.has_acknowledgment",
        json!(true),
    );
    all_months_coverage(&mut session, "taxpayer", "family");
    all_months_coverage(&mut session, "spouse", "family");
    set(&mut session, "us.hsa.taxpayer.is_active", json!(true));
    set(
        &mut session,
        "us.hsa.taxpayer.is_eligibility_confirmed",
        json!(true),
    );
    set(
        &mut session,
        "us.hsa.taxpayer.contributions",
        json!("2000.00"),
    );
    set(
        &mut session,
        "us.hsa.taxpayer.family_allocation",
        json!("8550.00"),
    );
    set(
        &mut session,
        "us.hsa.taxpayer.is_family_allocation_confirmed",
        json!(true),
    );
    set(
        &mut session,
        "us.hsa.spouse.family_allocation",
        json!("0.00"),
    );
    set(
        &mut session,
        "us.hsa.spouse.is_family_allocation_confirmed",
        json!(true),
    );

    let preview = session.list_export_forms();
    let (_bytes, resp) = session.export_pdf_bytes().unwrap();

    let preview_ids: Vec<&str> = preview.iter().map(|f| f.form.as_str()).collect();
    let exported_ids: Vec<&str> = resp.forms.iter().map(String::as_str).collect();
    assert_eq!(
        preview_ids, exported_ids,
        "list_export_forms must match export_pdf_bytes resp.forms exactly"
    );
    assert!(preview_ids.contains(&"f1040"));
    assert!(preview_ids.contains(&"schb"));
    assert!(preview_ids.contains(&"schd"));
    assert!(preview_ids.contains(&"f8949"));
    assert!(preview_ids.contains(&"scha"));
    assert!(preview_ids.contains(&"f8889"));
    assert!(preview_ids.contains(&"f540"));
    assert!(preview_ids.contains(&"schca"));
    for item in &preview {
        assert!(!item.code.is_empty());
        assert!(!item.name.is_empty());
        assert!(item.copies >= 1);
    }
}
