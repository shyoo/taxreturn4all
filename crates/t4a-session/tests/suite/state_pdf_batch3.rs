//! End-to-end PDF export tests for Batch 3 state field maps
//! (`oh`, `az`, `mo`, `ky`, `la`, `ks`, `ar`, `ms`, `ne`, `id`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::{Document, Object};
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
    std::env::temp_dir().join(format!("t4a_batch3_{tag}_{}.pdf", std::process::id()))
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

fn push_pdf_text_op(out: &mut String, obj: &Object) {
    match obj {
        Object::String(bytes, _) => {
            out.push_str(&String::from_utf8_lossy(bytes));
        }
        Object::Array(items) => {
            for item in items {
                push_pdf_text_op(out, item);
            }
        }
        _ => {}
    }
}

fn collect_page_text_with_tj_fallback(doc: &Document, page: u32) -> String {
    match doc.extract_text(&[page]) {
        Ok(text) => text,
        // Some DOR blanks (AZ 140, AR1000F, KS K-40) carry background Type0 fonts with
        // missing or unparseable /ToUnicode CMaps; fall back to decoded Tj/TJ strings
        // so rendered cover/form text is still inspected.
        Err(err)
            if matches!(&err, lopdf::Error::DictKey(k) if k == "ToUnicode")
                || err.to_string().contains("ToUnicode") =>
        {
            let page_id = doc.get_pages()[&page];
            let content = doc.get_and_decode_page_content(page_id).unwrap();
            let mut out = String::new();
            for op in content.operations {
                if (op.operator == "Tj" || op.operator == "TJ")
                    && let Some(first) = op.operands.first()
                {
                    push_pdf_text_op(&mut out, first);
                    out.push('\n');
                }
            }
            out
        }
        Err(err) => panic!("page {page} extract_text failed: {err}"),
    }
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
        .map(|p| collect_page_text_with_tj_fallback(&doc, p))
        .collect();
    Some((raw, doc, page_texts))
}

#[test]
fn export_ohio_it1040_refund_and_balance_due() {
    // $75,000 wages, MAGI $75,000 -> exemption $2,150 -> taxable $72,850, tax $1,629.
    // Withholding $1,800 -> refund $171; withholding $1,200 -> balance due $429.
    let mut s_ref =
        setup_single_resident_session("oh", "75000.00", "1800.00", "8500.00", "Columbus", "43215");
    set_str(&mut s_ref, "oh.residency", "full_year_resident");
    set_str(&mut s_ref, "oh.estimated_payments", "0.00");
    set_bool(&mut s_ref, "oh.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "oh.local_tax_applicable", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "oh_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 2679"), "OH refund PO Box");
    assert!(all_ref.contains("43270-2679"), "OH refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("75000"), "OH line 1/3 MAGI");
    assert!(all_ref.contains("2150"), "OH line 4 exemption");
    assert!(all_ref.contains("72850"), "OH line 5/7 taxable");
    assert!(all_ref.contains("1629"), "OH line 8a/10/13 tax");
    assert!(all_ref.contains("171"), "OH line 26 refund");

    let mut s_due =
        setup_single_resident_session("oh", "75000.00", "1200.00", "8500.00", "Columbus", "43215");
    set_str(&mut s_due, "oh.residency", "full_year_resident");
    set_str(&mut s_due, "oh.estimated_payments", "0.00");
    set_bool(&mut s_due, "oh.other_state_credit_claimed", false);
    set_bool(&mut s_due, "oh.local_tax_applicable", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "oh_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 2057"), "OH payment PO Box");
    assert!(all_due.contains("43270-2057"), "OH payment ZIP");
    assert!(all_due.contains("429"), "OH amount due");
}

#[test]
fn export_arizona_f140_refund_and_balance_due() {
    // $75,000 wages, std ded $15,750 -> taxable $59,250, flat 2.5% tax = $1,481.
    // Withholding $2,000 -> refund $519; withholding $1,000 -> balance due $481.
    let mut s_ref =
        setup_single_resident_session("az", "75000.00", "2000.00", "8500.00", "Phoenix", "85004");
    set_str(&mut s_ref, "az.residency", "full_year_resident");
    set_bool(&mut s_ref, "az.other_state_credit_claimed", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "az_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 52138"), "AZ refund PO Box");
    assert!(all_ref.contains("85072-2138"), "AZ refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("59250"), "AZ line 45 taxable income");
    assert!(all_ref.contains("1481"), "AZ line 46/52 tax");
    assert!(all_ref.contains("519"), "AZ line 61/79 refund");

    let mut s_due =
        setup_single_resident_session("az", "75000.00", "1000.00", "8500.00", "Phoenix", "85004");
    set_str(&mut s_due, "az.residency", "full_year_resident");
    set_bool(&mut s_due, "az.other_state_credit_claimed", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "az_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 52016"), "AZ payment PO Box");
    assert!(all_due.contains("85072-2016"), "AZ payment ZIP");
    assert!(all_due.contains("481"), "AZ line 80 amount owed");
}

#[test]
fn export_missouri_mo1040_refund_and_balance_due() {
    // $200,000 wages, MO std ded $15,750 -> MO taxable $184,250, tax $8,484.
    // Withholding $8,500 -> refund $16; withholding $8,000 -> amount due $484.
    let mut s_ref = setup_single_resident_session(
        "mo",
        "200000.00",
        "8500.00",
        "38000.00",
        "Jefferson City",
        "65101",
    );
    set_str(&mut s_ref, "mo.residency", "full_year_resident");
    set_bool(&mut s_ref, "mo.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "mo.local_tax_applicable", false);
    set_str(&mut s_ref, "mo.estimated_payments", "0.00");

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "mo_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 500"), "MO refund PO Box");
    assert!(all_ref.contains("65105-0500"), "MO refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("184250"), "MO line 29Y taxable income");
    assert!(all_ref.contains("8484"), "MO line 30Y/36 tax");
    assert!(all_ref.contains("16"), "MO line 49/53 refund");

    let mut s_due = setup_single_resident_session(
        "mo",
        "200000.00",
        "8000.00",
        "38000.00",
        "Jefferson City",
        "65101",
    );
    set_str(&mut s_due, "mo.residency", "full_year_resident");
    set_bool(&mut s_due, "mo.other_state_credit_claimed", false);
    set_bool(&mut s_due, "mo.local_tax_applicable", false);
    set_str(&mut s_due, "mo.estimated_payments", "0.00");

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "mo_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 329"), "MO payment PO Box");
    assert!(all_due.contains("65105-0329"), "MO payment ZIP");
    assert!(all_due.contains("484"), "MO line 56 amount due");
}

#[test]
fn export_kentucky_f740_refund_and_balance_due() {
    // $75,000 wages, std ded $3,270 -> taxable $71,730, 4.0% tax = $2,869.
    // Withholding $3,000 -> refund $131; withholding $2,500 -> balance due $369.
    let mut s_ref =
        setup_single_resident_session("ky", "75000.00", "3000.00", "9000.00", "Frankfort", "40601");
    set_str(&mut s_ref, "ky.residency", "full_year_resident");
    set_bool(&mut s_ref, "ky.local_tax_applicable", false);
    set_bool(&mut s_ref, "ky.other_state_credit_claimed", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ky_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("40618-0006"), "KY refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("71730"), "KY line 11 taxable income");
    assert!(all_ref.contains("2869"), "KY line 12/26 tax");
    assert!(all_ref.contains("131"), "KY line 41 refund");

    let mut s_due =
        setup_single_resident_session("ky", "75000.00", "2500.00", "9000.00", "Frankfort", "40601");
    set_str(&mut s_due, "ky.residency", "full_year_resident");
    set_bool(&mut s_due, "ky.local_tax_applicable", false);
    set_bool(&mut s_due, "ky.other_state_credit_claimed", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ky_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("40619-0008"), "KY payment ZIP");
    assert!(all_due.contains("369"), "KY line 36 balance due");
}

#[test]
fn export_louisiana_it540_refund_and_balance_due() {
    // $75,000 wages, std ded $12,500 -> taxable $62,500, 3% flat tax = $1,875.
    // Withholding $2,000 -> refund $125; withholding $1,500 -> amount due $375.
    let mut s_ref = setup_single_resident_session(
        "la",
        "75000.00",
        "2000.00",
        "8000.00",
        "Baton Rouge",
        "70802",
    );
    set_str(&mut s_ref, "la.residency", "full_year_resident");

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "la_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 3440"), "LA refund PO Box");
    assert!(all_ref.contains("70821-3440"), "LA refund ZIP");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(all_ref.contains("12500"), "LA line 8 standard deduction");
    assert!(all_ref.contains("62500"), "LA line 10 taxable income");
    assert!(all_ref.contains("1875"), "LA line 11 tax");
    assert!(all_ref.contains("125"), "LA overpayment");

    let mut s_due = setup_single_resident_session(
        "la",
        "75000.00",
        "1500.00",
        "8000.00",
        "Baton Rouge",
        "70802",
    );
    set_str(&mut s_due, "la.residency", "full_year_resident");

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "la_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 3550"), "LA payment PO Box");
    assert!(all_due.contains("70821-3550"), "LA payment ZIP");
    assert!(all_due.contains("375"), "LA amount due");
}

#[test]
fn export_kansas_k40_refund_and_balance_due() {
    // $60,040 wages, std ded $3,605 + exemption $9,160 = $12,765 -> taxable $47,275, tax $2,551.
    // Withholding $2,500 -> balance due $51; withholding $3,000 -> refund $449.
    let mut s_due =
        setup_single_resident_session("ks", "60040.00", "2500.00", "7000.00", "Topeka", "66603");
    set_str(&mut s_due, "ks.residency", "full_year_resident");
    set_str(&mut s_due, "ks.estimated_payments", "0.00");
    set_bool(&mut s_due, "ks.other_state_credit_claimed", false);
    set_bool(&mut s_due, "ks.local_tax_applicable", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ks_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 750260"), "KS cover PO Box");
    assert!(all_due.contains("66699-0260"), "KS cover ZIP");
    assert!(all_due.contains("Jordan"), "taxpayer first name");
    assert!(all_due.contains("47275"), "KS line 7 taxable income");
    assert!(all_due.contains("2551"), "KS line 8/12 tax");
    assert!(all_due.contains("51"), "KS line 28/32 balance due");

    let mut s_ref =
        setup_single_resident_session("ks", "60040.00", "3000.00", "7000.00", "Topeka", "66603");
    set_str(&mut s_ref, "ks.residency", "full_year_resident");
    set_str(&mut s_ref, "ks.estimated_payments", "0.00");
    set_bool(&mut s_ref, "ks.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "ks.local_tax_applicable", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ks_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 750260"), "KS cover PO Box");
    assert!(all_ref.contains("449"), "KS refund");
}

#[test]
fn export_arkansas_ar1000f_refund_and_balance_due() {
    // $75,000 wages, std ded $2,470 -> taxable $72,530, tax $2,409 - $29 credit = $2,380.
    // Withholding $2,200 -> balance due $180; withholding $2,600 -> refund $220.
    let mut s_due = setup_single_resident_session(
        "ar",
        "75000.00",
        "2200.00",
        "8500.00",
        "Little Rock",
        "72201",
    );
    set_str(&mut s_due, "ar.residency", "full_year_resident");
    set_bool(&mut s_due, "ar.other_state_credit_claimed", false);
    set_bool(&mut s_due, "ar.border_city_exemption", false);
    set_bool(&mut s_due, "ar.aroi_adjustments_nonzero", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ar_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 2144"), "AR tax-due PO Box");
    assert!(all_due.contains("72203-2144"), "AR tax-due ZIP");
    assert!(all_due.contains("Jordan"), "taxpayer first name");
    assert!(all_due.contains("72530"), "AR line 28 taxable income");
    assert!(all_due.contains("2380"), "AR line 38 net tax");
    assert!(all_due.contains("180"), "AR line 51 balance due");

    let mut s_ref = setup_single_resident_session(
        "ar",
        "75000.00",
        "2600.00",
        "8500.00",
        "Little Rock",
        "72201",
    );
    set_str(&mut s_ref, "ar.residency", "full_year_resident");
    set_bool(&mut s_ref, "ar.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "ar.border_city_exemption", false);
    set_bool(&mut s_ref, "ar.aroi_adjustments_nonzero", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ar_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 1000"), "AR refund PO Box");
    assert!(all_ref.contains("72203-1000"), "AR refund ZIP");
    assert!(all_ref.contains("220"), "AR refund");
}

#[test]
fn export_mississippi_80105_refund_and_balance_due() {
    // $65,000 wages, std ded $2,300 + exemption $6,000 -> taxable $56,700, tax $2,055.
    // Withholding $2,100 -> refund $45; withholding $1,800 -> balance due $255.
    let mut s_ref =
        setup_single_resident_session("ms", "65000.00", "2100.00", "7000.00", "Jackson", "39201");
    set_str(&mut s_ref, "ms.residency", "full_year_resident");

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ms_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 23058"), "MS refund PO Box");
    assert!(all_ref.contains("39225-3058"), "MS refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("56700"), "MS line 16a taxable income");
    assert!(all_ref.contains("2055"), "MS line 17 tax");
    assert!(all_ref.contains("45"), "MS line 34 refund");

    let mut s_due =
        setup_single_resident_session("ms", "65000.00", "1800.00", "7000.00", "Jackson", "39201");
    set_str(&mut s_due, "ms.residency", "full_year_resident");

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ms_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 23050"), "MS payment PO Box");
    assert!(all_due.contains("39225-3050"), "MS payment ZIP");
    assert!(all_due.contains("255"), "MS balance due");
}

#[test]
fn export_nebraska_1040n_refund_and_balance_due() {
    // $60,000 wages, std ded $8,600 -> taxable $51,400, tax $2,195 - $171 credit = $2,024.
    // Withholding $2,000 -> balance due $24; withholding $2,300 -> refund $276.
    let mut s_due =
        setup_single_resident_session("ne", "60000.00", "2000.00", "6500.00", "Lincoln", "68508");
    set_str(&mut s_due, "ne.residency", "full_year_resident");
    set_str(&mut s_due, "ne.estimated_payments", "0.00");
    set_bool(&mut s_due, "ne.other_state_credit_claimed", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "ne_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 98934"), "NE balance-due PO Box");
    assert!(all_due.contains("68509-8934"), "NE balance-due ZIP");
    assert!(all_due.contains("Jordan"), "taxpayer first name");
    assert!(all_due.contains("51400"), "NE line 14 taxable income");
    assert!(all_due.contains("2024"), "NE line 35 net tax");
    assert!(all_due.contains("24"), "NE line 59 balance due");

    let mut s_ref =
        setup_single_resident_session("ne", "60000.00", "2300.00", "6500.00", "Lincoln", "68508");
    set_str(&mut s_ref, "ne.residency", "full_year_resident");
    set_str(&mut s_ref, "ne.estimated_payments", "0.00");
    set_bool(&mut s_ref, "ne.other_state_credit_claimed", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "ne_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 98912"), "NE refund PO Box");
    assert!(all_ref.contains("68509-8912"), "NE refund ZIP");
    assert!(all_ref.contains("276"), "NE line 63 refund");
}

#[test]
fn export_idaho_f40_refund_and_balance_due() {
    // $60,000 wages, std ded $15,750 -> taxable $44,250, tax $2,090 + $10 PBF = $2,100.
    // Food Tax Credit $155 -> withholding $2,200 gives refund $255; $1,800 gives due $145.
    let mut s_ref =
        setup_single_resident_session("id", "60000.00", "2200.00", "6500.00", "Boise", "83702");
    set_str(&mut s_ref, "id.residency", "full_year_resident");
    set_str(&mut s_ref, "id.estimated_payments", "0.00");
    set_bool(&mut s_ref, "id.other_state_credit_claimed", false);

    let Some((_, _, pages_ref)) = export_and_collect_text(&s_ref, "id_refund") else {
        return;
    };
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 56"), "ID refund PO Box");
    assert!(all_ref.contains("83756-0056"), "ID refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("44250"), "ID line 19 taxable income");
    assert!(all_ref.contains("2100"), "ID line 32 total tax");
    assert!(all_ref.contains("155"), "ID line 43 grocery credit");
    assert!(all_ref.contains("255"), "ID line 55/56a refund");

    let mut s_due =
        setup_single_resident_session("id", "60000.00", "1800.00", "6500.00", "Boise", "83702");
    set_str(&mut s_due, "id.residency", "full_year_resident");
    set_str(&mut s_due, "id.estimated_payments", "0.00");
    set_bool(&mut s_due, "id.other_state_credit_claimed", false);

    let Some((_, _, pages_due)) = export_and_collect_text(&s_due, "id_due") else {
        return;
    };
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 83784"), "ID payment PO Box");
    assert!(all_due.contains("83707-3784"), "ID payment ZIP");
    assert!(all_due.contains("145"), "ID line 54 balance due");
}
