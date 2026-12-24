//! End-to-end PDF export tests for Batch 5 state field maps
//! (`dc` (`d40` + `schi`), `de` (`pitres`), `ga` (`f500`), `ia` (`ia1040`), `nd` (`nd1`)).

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::{Document, Object};
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, ExportPdfResponse, NewReturnRequest, Session,
    SetFactRequest,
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
    std::env::temp_dir().join(format!("t4a_batch5_{tag}_{}.pdf", std::process::id()))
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

fn collect_rendered_tj_tokens(doc: &Document) -> Vec<String> {
    let mut tokens = Vec::new();
    for page_id in doc.get_pages().values() {
        let content = doc.get_and_decode_page_content(*page_id).unwrap();
        for op in content.operations {
            if (op.operator == "Tj" || op.operator == "TJ")
                && let Some(first) = op.operands.first()
            {
                let mut s = String::new();
                push_pdf_text_op(&mut s, first);
                if !s.is_empty() {
                    tokens.push(s);
                }
            }
        }
    }
    tokens
}

type ExportedPdf = (
    ExportPdfResponse,
    Vec<u8>,
    Document,
    Vec<String>,
    Vec<String>,
);

fn export_and_collect_text(session: &Session, tag: &str) -> Option<ExportedPdf> {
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
    assert!(
        !doc.catalog().unwrap().has(b"AcroForm"),
        "{tag}: exported PDF must be flattened (no AcroForm)"
    );
    let page_count = doc.get_pages().len();
    assert_eq!(page_count as u32, resp.pages);
    let page_texts = (1..=page_count as u32)
        .map(|p| collect_page_text_with_tj_fallback(&doc, p))
        .collect();
    let tj_tokens = collect_rendered_tj_tokens(&doc);
    Some((resp, raw, doc, page_texts, tj_tokens))
}

#[test]
fn export_dc_d40_and_schi_refund_and_balance_due() {
    // $65,000 W-2 + $4,000 U.S. Treasury interest -> Fed AGI $69,000, Schedule I subtracts $4,000 ->
    // DC AGI $65,000, std ded $15,000 -> DC taxable $50,000.
    let add_treasury_int = |session: &mut Session| {
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("3".into(), "4000.00".into())]),
            })
            .unwrap();
    };

    let mut s_ref = setup_single_resident_session(
        "dc",
        "65000.00",
        "5000.00",
        "7500.00",
        "Washington",
        "20001",
    );
    add_treasury_int(&mut s_ref);
    set_str(&mut s_ref, "dc.residency", "full_year_resident");
    set_bool(&mut s_ref, "dc.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "dc.has_full_year_health_coverage", true);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "dc_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"d40".to_string()));
    assert!(resp_ref.forms.contains(&"schi".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 96145"), "DC refund PO Box");
    assert!(
        all_ref.contains("Washington, DC 20090-6145"),
        "DC refund ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"69000".to_string()), "DC D-40 line 4");
    assert!(tokens_ref.contains(&"4000".to_string()), "DC Sch I Calc B");
    assert!(tokens_ref.contains(&"65000".to_string()), "DC D-40 line 16");
    assert!(tokens_ref.contains(&"50000".to_string()), "DC D-40 line 19");

    let mut s_due =
        setup_single_resident_session("dc", "65000.00", "500.00", "7500.00", "Washington", "20001");
    add_treasury_int(&mut s_due);
    set_str(&mut s_due, "dc.residency", "full_year_resident");
    set_bool(&mut s_due, "dc.other_state_credit_claimed", false);
    set_bool(&mut s_due, "dc.has_full_year_health_coverage", true);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "dc_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"d40".to_string()));
    assert!(resp_due.forms.contains(&"schi".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 96169"), "DC payment PO Box");
    assert!(all_due.contains("DC Treasurer"), "DC payment payee");
    assert!(tokens_due.contains(&"500".to_string()), "DC withholding");
}

#[test]
fn export_delaware_pitres_refund_and_balance_due() {
    // $65,000 W-2 -> DE AGI $65,000, std ded $3,250 -> DE taxable $61,750.
    let mut s_ref = setup_single_resident_session(
        "de",
        "65000.00",
        "4000.00",
        "7500.00",
        "Wilmington",
        "19801",
    );
    set_str(&mut s_ref, "de.residency", "full_year_resident");

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "de_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"pitres".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 8710"), "DE refund PO Box");
    assert!(
        all_ref.contains("Wilmington, DE 19899-8710"),
        "DE refund ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"65000".to_string()), "DE PIT-RES l1");
    assert!(tokens_ref.contains(&"61750".to_string()), "DE PIT-RES l23");

    let mut s_due =
        setup_single_resident_session("de", "65000.00", "500.00", "7500.00", "Wilmington", "19801");
    set_str(&mut s_due, "de.residency", "full_year_resident");

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "de_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"pitres".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 508"), "DE payment PO Box");
    assert!(
        all_due.contains("Delaware Division of Revenue"),
        "DE payment payee"
    );
    assert!(tokens_due.contains(&"500".to_string()), "DE withholding");
}

#[test]
fn export_georgia_f500_refund_and_balance_due() {
    // $65,000 W-2 -> GA std ded $12,000 -> taxable $53,000, tax 5.19% = $2,751.
    // Withholding $3,500 -> refund $749; withholding $1,000 -> balance due $1,751.
    let mut s_ref =
        setup_single_resident_session("ga", "65000.00", "3500.00", "7500.00", "Atlanta", "30303");
    set_str(&mut s_ref, "ga.residency", "full_year_resident");
    set_bool(&mut s_ref, "ga.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "ga_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"f500".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 740392"), "GA refund PO Box");
    assert!(all_ref.contains("Atlanta, GA 30374-0392"), "GA refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"65000".to_string()), "GA Form 500 l8");
    assert!(
        tokens_ref.contains(&"53000".to_string()),
        "GA Form 500 l15c"
    );
    assert!(tokens_ref.contains(&"2751".to_string()), "GA Form 500 l16");
    assert!(tokens_ref.contains(&"749".to_string()), "GA Form 500 l46");

    let mut s_due =
        setup_single_resident_session("ga", "65000.00", "1000.00", "7500.00", "Atlanta", "30303");
    set_str(&mut s_due, "ga.residency", "full_year_resident");
    set_bool(&mut s_due, "ga.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "ga_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"f500".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 740399"), "GA payment PO Box");
    assert!(
        all_due.contains("Georgia Department of Revenue"),
        "GA payment payee"
    );
    assert!(tokens_due.contains(&"1751".to_string()), "GA Form 500 l45");
}

#[test]
fn export_iowa_ia1040_refund_and_balance_due() {
    // $75,000 W-2 -> FTI $59,250, IA tax 3.8% = $2,252 less $40 personal credit = $2,212.
    // Withholding $2,500 -> refund $288; withholding $2,200 -> balance due $12.
    let mut s_ref = setup_single_resident_session(
        "ia",
        "75000.00",
        "2500.00",
        "9000.00",
        "Des Moines",
        "50309",
    );
    set_str(&mut s_ref, "ia.residency", "full_year_resident");
    set_bool(&mut s_ref, "ia.local_tax_applicable", false);
    set_bool(&mut s_ref, "ia.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "ia_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"ia1040".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 9187"), "IA cover PO Box");
    assert!(all_ref.contains("Des Moines, IA 50306-9187"), "IA ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"75000".to_string()), "IA 1040 l1c");
    assert!(tokens_ref.contains(&"59250".to_string()), "IA 1040 l4");
    assert!(tokens_ref.contains(&"2252".to_string()), "IA 1040 l5");
    assert!(tokens_ref.contains(&"2212".to_string()), "IA 1040 l12");
    assert!(tokens_ref.contains(&"288".to_string()), "IA 1040 l32");

    let mut s_due = setup_single_resident_session(
        "ia",
        "75000.00",
        "2200.00",
        "9000.00",
        "Des Moines",
        "50309",
    );
    set_str(&mut s_due, "ia.residency", "full_year_resident");
    set_bool(&mut s_due, "ia.local_tax_applicable", false);
    set_bool(&mut s_due, "ia.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "ia_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"ia1040".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 9187"), "IA payment PO Box");
    assert!(
        all_due.contains("Iowa Department of Revenue"),
        "IA payment payee"
    );
    assert!(tokens_due.contains(&"12".to_string()), "IA 1040 l34");
}

#[test]
fn export_north_dakota_nd1_refund_and_balance_due() {
    // $75,000 W-2 -> Fed AGI $75,000, std ded $15,750 -> ND taxable $59,250.
    let mut s_ref =
        setup_single_resident_session("nd", "75000.00", "2000.00", "9000.00", "Bismarck", "58501");
    set_str(&mut s_ref, "nd.residency", "full_year_resident");
    set_bool(&mut s_ref, "nd.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "nd_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"nd1".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 5621"), "ND cover PO Box");
    assert!(all_ref.contains("Bismarck, ND 58506-5621"), "ND ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"75000".to_string()), "ND-1 l1a");
    assert!(tokens_ref.contains(&"59250".to_string()), "ND-1 l1b");

    let mut s_due =
        setup_single_resident_session("nd", "75000.00", "0.00", "9000.00", "Bismarck", "58501");
    set_str(&mut s_due, "nd.residency", "full_year_resident");
    set_bool(&mut s_due, "nd.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, _)) = export_and_collect_text(&s_due, "nd_due") else {
        return;
    };
    assert!(resp_due.forms.contains(&"nd1".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 5621"), "ND payment PO Box");
    assert!(
        all_due.contains("ND Office of State Tax Commissioner"),
        "ND payment payee"
    );
}
