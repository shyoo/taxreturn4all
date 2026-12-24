//! End-to-end PDF export tests for Batch 6 state field maps
//! (`al` (`f40`), `mi` (`mi1040` + `sch1` + `schedulew`), `mt` (`f2` + `sch1`), `nc` (`d400` + `d400schs`)).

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
    std::env::temp_dir().join(format!("t4a_batch6_{tag}_{}.pdf", std::process::id()))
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
fn export_alabama_f40_refund_and_balance_due() {
    let mut s_ref = setup_single_resident_session(
        "al",
        "65000.00",
        "4500.00",
        "7500.00",
        "Montgomery",
        "36104",
    );
    set_str(&mut s_ref, "al.residency", "full_year_resident");
    set_bool(&mut s_ref, "al.other_state_credit_claimed", false);
    set_bool(&mut s_ref, "al.local_tax_applicable", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "al_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"f40".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 154"), "AL refund PO Box");
    assert!(
        all_ref.contains("Montgomery, AL 36135-0001"),
        "AL refund ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"65000".to_string()), "AL Form 40 AGI");

    let mut s_due =
        setup_single_resident_session("al", "65000.00", "500.00", "7500.00", "Montgomery", "36104");
    set_str(&mut s_due, "al.residency", "full_year_resident");
    set_bool(&mut s_due, "al.other_state_credit_claimed", false);
    set_bool(&mut s_due, "al.local_tax_applicable", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "al_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"f40".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 2401"), "AL balance due PO Box");
    assert!(
        all_due.contains("Montgomery, AL 36140-0001"),
        "AL balance due ZIP"
    );
    assert!(tokens_due.contains(&"500".to_string()), "AL withholding");
}

#[test]
fn export_michigan_mi1040_sch1_schedulew_refund_and_balance_due() {
    let add_treasury_int = |session: &mut Session| {
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("3".into(), "4000.00".into())]),
            })
            .unwrap();
    };

    let mut s_ref =
        setup_single_resident_session("mi", "65000.00", "4000.00", "7500.00", "Lansing", "48933");
    add_treasury_int(&mut s_ref);
    set_str(&mut s_ref, "mi.residency", "full_year_resident");
    set_bool(&mut s_ref, "mi.local_tax_applicable", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "mi_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"mi1040".to_string()));
    assert!(resp_ref.forms.contains(&"sch1".to_string()));
    assert!(resp_ref.forms.contains(&"schedulew".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("Lansing, MI 48956"), "MI refund address");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"69000".to_string()), "MI-1040 AGI");
    assert!(
        tokens_ref.contains(&"4000".to_string()),
        "MI Sch 1 subtraction / WH"
    );

    let mut s_due =
        setup_single_resident_session("mi", "65000.00", "500.00", "7500.00", "Lansing", "48933");
    add_treasury_int(&mut s_due);
    set_str(&mut s_due, "mi.residency", "full_year_resident");
    set_bool(&mut s_due, "mi.local_tax_applicable", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "mi_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"mi1040".to_string()));
    assert!(resp_due.forms.contains(&"sch1".to_string()));
    assert!(resp_due.forms.contains(&"schedulew".to_string()));
    let all_due = pages_due.join("\n");
    assert!(
        all_due.contains("Lansing, MI 48929"),
        "MI balance due address"
    );
    assert!(all_due.contains("State of Michigan"), "MI payee");
    assert!(tokens_due.contains(&"500".to_string()), "MI withholding");
}

#[test]
fn export_montana_f2_and_sch1_refund_and_balance_due() {
    let add_treasury_int = |session: &mut Session| {
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("3".into(), "4000.00".into())]),
            })
            .unwrap();
    };

    let mut s_ref =
        setup_single_resident_session("mt", "65000.00", "4500.00", "7500.00", "Helena", "59601");
    add_treasury_int(&mut s_ref);
    set_str(&mut s_ref, "mt.residency", "full_year_resident");
    set_bool(&mut s_ref, "mt.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "mt_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"f2".to_string()));
    assert!(resp_ref.forms.contains(&"sch1".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 6577"), "MT refund PO Box");
    assert!(all_ref.contains("Helena, MT 59604-6577"), "MT refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(tokens_ref.contains(&"69000".to_string()), "MT Form 2 AGI");
    assert!(
        tokens_ref.contains(&"4000".to_string()),
        "MT Sch 1 US bond interest"
    );

    let mut s_due =
        setup_single_resident_session("mt", "65000.00", "500.00", "7500.00", "Helena", "59601");
    add_treasury_int(&mut s_due);
    set_str(&mut s_due, "mt.residency", "full_year_resident");
    set_bool(&mut s_due, "mt.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "mt_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"f2".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 6308"), "MT balance due PO Box");
    assert!(
        all_due.contains("Montana Department of Revenue"),
        "MT payment payee"
    );
    assert!(tokens_due.contains(&"500".to_string()), "MT withholding");
}

#[test]
fn export_north_carolina_d400_and_schs_refund_and_balance_due() {
    let add_treasury_int = |session: &mut Session| {
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("3".into(), "4000.00".into())]),
            })
            .unwrap();
    };

    let mut s_ref =
        setup_single_resident_session("nc", "65000.00", "4000.00", "7500.00", "Raleigh", "27601");
    add_treasury_int(&mut s_ref);
    set_str(&mut s_ref, "nc.residency", "full_year_resident");
    set_bool(&mut s_ref, "nc.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "nc_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"d400".to_string()));
    assert!(resp_ref.forms.contains(&"d400schs".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box R"), "NC refund PO Box");
    assert!(all_ref.contains("Raleigh, NC 27634-0001"), "NC refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"69000".to_string()),
        "NC D-400 l6 Fed AGI"
    );
    assert!(
        tokens_ref.contains(&"4000".to_string()),
        "NC Sch S US bond deduction"
    );

    let mut s_due =
        setup_single_resident_session("nc", "65000.00", "500.00", "7500.00", "Raleigh", "27601");
    add_treasury_int(&mut s_due);
    set_str(&mut s_due, "nc.residency", "full_year_resident");
    set_bool(&mut s_due, "nc.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "nc_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"d400".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 25000"), "NC balance due PO Box");
    assert!(
        all_due.contains("NC Department of Revenue"),
        "NC payment payee"
    );
    assert!(tokens_due.contains(&"500".to_string()), "NC withholding");
}
