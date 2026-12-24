//! End-to-end PDF export tests for Batch 2 state field maps (`in`, `mn`, `md`, `or`, `ut`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::Document;
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, NewReturnRequest, Session, SetFactRequest,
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

fn temp_pdf_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("t4a_batch2_{tag}_{}.pdf", std::process::id()))
}

struct TempPdfCleanup(PathBuf);
impl Drop for TempPdfCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn setup_single_resident_session(
    state: &str,
    wages: &str,
    state_wh: &str,
    fed_wh: &str,
    city: &str,
    zip: &str,
) -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![state.into()],
        })
        .unwrap();

    set_str(&mut session, "us.filing_status", "single");
    set_str(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        "never_married",
    );
    set_str(&mut session, "us.taxpayer.dob", "1988-05-14");
    set_bool(&mut session, "us.taxpayer.ssn_valid_for_employment", true);
    set_bool(&mut session, "us.eic.opt_out", true);

    set_str(&mut session, "id.taxpayer.name.first", "Jordan");
    set_str(&mut session, "id.taxpayer.name.middle", "A");
    set_str(&mut session, "id.taxpayer.name.last", "Mercer");
    set_str(&mut session, "id.taxpayer.ssn", "000-00-0001"); /* pii-ok: synthetic test fixture fake ssn */
    set_str(&mut session, "id.taxpayer.dob", "1988-05-14");
    set_str(&mut session, "id.address.street", "123 Synthetic Ave");
    set_str(&mut session, "id.address.city", city);
    set_str(
        &mut session,
        "id.address.state",
        &state.to_ascii_uppercase(),
    );
    set_str(&mut session, "id.address.zip", zip);

    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), wages.into()),
                ("2".into(), fed_wh.into()),
                ("15".into(), state.to_ascii_uppercase()),
                ("16".into(), wages.into()),
                ("17".into(), state_wh.into()),
            ]),
        })
        .unwrap();

    session
}

fn export_and_collect_text(
    session: &Session,
    tag: &str,
) -> Option<(Vec<u8>, Document, Vec<String>)> {
    let path = temp_pdf_path(tag);
    let _cleanup = TempPdfCleanup(path.clone());
    let resp = match session.export_pdf(ExportPdfRequest {
        path: path.to_string_lossy().into_owned(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, tag) => return None,
        Err(e) => panic!("export_pdf({tag}) failed: {e}"),
    };
    assert!(resp.pages > 2, "{tag}: expected multi-page PDF");
    let raw = std::fs::read(&path).unwrap();
    assert!(raw.starts_with(b"%PDF-"), "{tag}: expected %PDF- header");
    let doc = Document::load(&path).unwrap();
    let page_count = doc.get_pages().len();
    assert_eq!(page_count as u32, resp.pages);
    let page_texts = (1..=page_count as u32)
        .map(|p| doc.extract_text(&[p]).unwrap())
        .collect();
    Some((raw, doc, page_texts))
}

#[test]
fn export_indiana_it40_refund_and_balance_due() {
    // Refund scenario: $60,000 wages, tax $1,770, withholding $2,500 -> refund $730
    let mut s_ref = setup_single_resident_session(
        "in",
        "60000.00",
        "2500.00",
        "7000.00",
        "Indianapolis",
        "46204",
    );
    set_str(&mut s_ref, "in.residency", "full_year_resident");
    set_bool(&mut s_ref, "in.local_tax_applicable", false);
    set_bool(&mut s_ref, "in.other_state_credit_claimed", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "in_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 40"), "IN refund cover address");
    assert!(all_ref.contains("46206-0040"), "IN refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("60000"), "IN line 1 AGI");
    assert!(all_ref.contains("59000"), "IN line 7 taxable AGI");
    assert!(all_ref.contains("1770"), "IN line 8 tax");
    assert!(all_ref.contains("730"), "IN line 21 refund");

    // Balance due scenario: $60,000 wages, tax $1,770, withholding $1,200 -> due $570
    let mut s_due = setup_single_resident_session(
        "in",
        "60000.00",
        "1200.00",
        "7000.00",
        "Indianapolis",
        "46204",
    );
    set_str(&mut s_due, "in.residency", "full_year_resident");
    set_bool(&mut s_due, "in.local_tax_applicable", false);
    set_bool(&mut s_due, "in.other_state_credit_claimed", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "in_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(
        all_due.contains("P.O. Box 7224"),
        "IN payment cover address"
    );
    assert!(all_due.contains("46207-7224"), "IN payment ZIP");
    assert!(all_due.contains("570"), "IN line 23/26 amount due");
}

#[test]
fn export_minnesota_m1_end_to_end() {
    // $75,000 wages, std ded $14,950 -> taxable $60,050, tax $3,611, withholding $4,000 -> refund $389
    let mut session =
        setup_single_resident_session("mn", "75000.00", "4000.00", "9000.00", "St. Paul", "55101");
    set_str(&mut session, "mn.residency", "full_year_resident");
    set_str(&mut session, "mn.estimated_payments", "0.00");
    set_bool(&mut session, "mn.other_state_credit_claimed", false);
    set_bool(&mut session, "mn.itemizes", false);

    let Some((_, _, pages)) = export_and_collect_text(&session, "mn_refund") else {
        return;
    };
    let all = pages.join("\n");
    assert!(all.contains("Mail Station 0010"), "MN cover mail station");
    assert!(all.contains("55146-0010"), "MN cover ZIP");
    assert!(all.contains("Mercer"), "taxpayer last name");
    assert!(all.contains("75000"), "MN line 1 FAGI");
    assert!(all.contains("14950"), "MN line 4 standard deduction");
    assert!(all.contains("60050"), "MN line 9 taxable income");
    assert!(all.contains("3611"), "MN line 10/19 tax");
    assert!(all.contains("4000"), "MN line 20 withholding");
    assert!(all.contains("389"), "MN line 24 refund");
}

#[test]
fn export_maryland_502_balance_due_and_refund() {
    // Montgomery County (3.20%): $85,000 wages, std ded $3,350, exemption $3,200, taxable $78,450,
    // MD tax $3,675, local $2,510, total $6,185. Withholding $6,000 -> due $185.
    let mut s_due = setup_single_resident_session(
        "md",
        "85000.00",
        "6000.00",
        "11000.00",
        "Rockville",
        "20850",
    );
    set_str(&mut s_due, "md.residency", "full_year_resident");
    set_bool(&mut s_due, "md.local_tax_applicable", true);
    set_str(&mut s_due, "md.county", "montgomery");

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "md_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 8888"), "MD payment cover PO Box");
    assert!(all_due.contains("21401-8888"), "MD payment cover ZIP");
    assert!(all_due.contains("Mercer"), "taxpayer last name");
    assert!(all_due.contains("78450"), "MD line 20 taxable net income");
    assert!(all_due.contains("3675"), "MD line 21 state tax");
    assert!(all_due.contains("2510"), "MD line 28 local tax");
    assert!(all_due.contains("6185"), "MD line 34 total tax");
    assert!(all_due.contains("185"), "MD line 47 balance due");

    // Refund scenario: withholding $7,000 -> refund $815
    let mut s_ref = setup_single_resident_session(
        "md",
        "85000.00",
        "7000.00",
        "11000.00",
        "Rockville",
        "20850",
    );
    set_str(&mut s_ref, "md.residency", "full_year_resident");
    set_bool(&mut s_ref, "md.local_tax_applicable", true);
    set_str(&mut s_ref, "md.county", "montgomery");

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "md_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(
        all_ref.contains("110 Carroll Street"),
        "MD no-payment street"
    );
    assert!(all_ref.contains("21411-0001"), "MD no-payment ZIP");
    assert!(all_ref.contains("815"), "MD line 50 refund");
}

#[test]
fn export_oregon_or40_refund_and_balance_due() {
    // $65,000 wages, fed tax $5,755, OR taxable $56,410, OR tax $4,626 - $256 = $4,370.
    // Withholding $4,500 -> refund $130.
    let mut s_ref =
        setup_single_resident_session("or", "65000.00", "4500.00", "6500.00", "Salem", "97301");
    set_str(&mut s_ref, "or.residency", "full_year_resident");
    set_str(&mut s_ref, "or.estimated_payments", "0.00");
    set_bool(&mut s_ref, "or.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "or.local_tax_applicable", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "or_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 14700"), "OR refund cover PO Box");
    assert!(all_ref.contains("97309-0930"), "OR refund cover ZIP");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("56410"), "OR line 19 taxable income");
    assert!(all_ref.contains("4626"), "OR line 20 Oregon tax");
    assert!(all_ref.contains("4370"), "OR line 31 net tax");
    assert!(all_ref.contains("130"), "OR line 41/47 refund");

    // Balance due scenario: withholding $3,500 -> due $870
    let mut s_due =
        setup_single_resident_session("or", "65000.00", "3500.00", "6500.00", "Salem", "97301");
    set_str(&mut s_due, "or.residency", "full_year_resident");
    set_str(&mut s_due, "or.estimated_payments", "0.00");
    set_bool(&mut s_due, "or.other_state_credit_claimed", false);
    set_bool(&mut s_due, "or.local_tax_applicable", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "or_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 14555"), "OR payment cover PO Box");
    assert!(all_due.contains("97309-0940"), "OR payment cover ZIP");
    assert!(all_due.contains("870"), "OR line 42/46 tax due");
}

#[test]
fn export_utah_tc40_refund_and_balance_due() {
    // $60,000 wages, 4.5% tax $2,700, taxpayer tax credit $402 -> net tax $2,298.
    // Withholding $2,400 -> refund $102.
    let mut s_ref = setup_single_resident_session(
        "ut",
        "60000.00",
        "2400.00",
        "7000.00",
        "Salt Lake City",
        "84101",
    );
    set_str(&mut s_ref, "ut.residency", "full_year_resident");

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ut_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("84134-0260"), "UT refund cover ZIP");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("2700"), "UT line 10 gross tax");
    assert!(all_ref.contains("402"), "UT line 20 taxpayer tax credit");
    assert!(all_ref.contains("2298"), "UT line 22/32 net tax");
    assert!(all_ref.contains("2400"), "UT line 33 withholding");
    assert!(all_ref.contains("102"), "UT line 42 refund");

    // Balance due scenario: withholding $1,800 -> due $498
    let mut s_due = setup_single_resident_session(
        "ut",
        "60000.00",
        "1800.00",
        "7000.00",
        "Salt Lake City",
        "84101",
    );
    set_str(&mut s_due, "ut.residency", "full_year_resident");

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ut_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("84134-0266"), "UT payment cover ZIP");
    assert!(all_due.contains("498"), "UT line 39/41 tax due");
}
