//! End-to-end PDF export tests for Batch 4 state field maps
//! (`nj`, `ok`, `ri` + `ri_sch_m`, `hi`, `wi`, `vt`).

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
    std::env::temp_dir().join(format!("t4a_batch4_{tag}_{}.pdf", std::process::id()))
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
        // Some DOR blanks carry background Type0 fonts with missing or unparseable
        // /ToUnicode CMaps; fall back to decoded Tj/TJ strings so rendered cover/form
        // text is still inspected.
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
fn export_new_jersey_nj1040_refund_and_balance_due() {
    // $65,000 wages, rent $24,000 -> prop tax $4,320, regular exemption $1,000 ->
    // Line 42 taxable $59,680, tax $1,805.
    // Withholding $2,500 -> refund $695; withholding $1,500 -> balance due $305.
    let mut s_ref =
        setup_single_resident_session("nj", "65000.00", "2500.00", "7500.00", "Trenton", "08608");
    set_str(&mut s_ref, "nj.residency", "full_year_resident");
    set_str(&mut s_ref, "nj.property_tax.residency_type", "tenant");
    set_str(&mut s_ref, "nj.property_tax.rent_paid", "24000.00");

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "nj_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"nj1040".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 555"), "NJ refund PO Box");
    assert!(all_ref.contains("Trenton NJ 08647-0555"), "NJ refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"1000".to_string()),
        "NJ line 6 regular exemption"
    );
    // Digit boxes render individual digits; verify key digits appear in rendered Tj tokens.
    for d in ["6", "5", "9", "8", "1", "0"] {
        assert!(
            tokens_ref.iter().any(|t| t == d),
            "NJ refund missing rendered digit {d}"
        );
    }

    let mut s_due =
        setup_single_resident_session("nj", "65000.00", "1500.00", "7500.00", "Trenton", "08608");
    set_str(&mut s_due, "nj.residency", "full_year_resident");
    set_str(&mut s_due, "nj.property_tax.residency_type", "tenant");
    set_str(&mut s_due, "nj.property_tax.rent_paid", "24000.00");

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "nj_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"nj1040".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 111"), "NJ payment PO Box");
    assert!(all_due.contains("Trenton NJ 08645-0111"), "NJ payment ZIP");
    assert!(
        all_due.contains("State of New Jersey - TGI"),
        "NJ payment payee"
    );
    for d in ["3", "0", "5"] {
        assert!(
            tokens_due.iter().any(|t| t == d),
            "NJ balance due missing rendered digit {d}"
        );
    }
}

#[test]
fn export_oklahoma_f511_refund_and_balance_due() {
    // $65,000 wages, std ded $6,350 + exemption $1,000 -> taxable $57,650, tax $2,551.
    // Withholding $3,000 -> refund $449; withholding $2,500 -> balance due $51.
    let mut s_ref = setup_single_resident_session(
        "ok",
        "65000.00",
        "3000.00",
        "6500.00",
        "Oklahoma City",
        "73102",
    );
    set_str(&mut s_ref, "ok.residency", "full_year_resident");
    set_bool(&mut s_ref, "ok.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "ok_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"f511".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 26800"), "OK cover PO Box");
    assert!(
        all_ref.contains("Oklahoma City, OK 73126-0800"),
        "OK cover ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"57650".to_string()),
        "OK line 13 taxable"
    );
    assert!(tokens_ref.contains(&"2551".to_string()), "OK line 14a tax");
    assert!(tokens_ref.contains(&"449".to_string()), "OK line 38 refund");

    let mut s_due = setup_single_resident_session(
        "ok",
        "65000.00",
        "2500.00",
        "6500.00",
        "Oklahoma City",
        "73102",
    );
    set_str(&mut s_due, "ok.residency", "full_year_resident");
    set_bool(&mut s_due, "ok.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "ok_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"f511".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 26800"), "OK payment PO Box");
    assert!(
        all_due.contains("Oklahoma Tax Commission"),
        "OK payment instructions"
    );
    assert!(
        tokens_due.contains(&"51".to_string()),
        "OK line 39 balance due"
    );
}

#[test]
fn export_rhode_island_ri1040_and_sch_m_refund_and_balance_due() {
    // $75,000 W-2 + $4,000 U.S. Treasury interest (1099-INT box 3) -> Fed AGI $79,000.
    // Schedule M line 1a = $4,000 -> Modified Fed AGI = $75,000 ->
    // RI std ded $10,900 + exemption $5,100 -> RI taxable = $59,000 -> tax $2,213.
    // Withholding $2,500 -> refund $287; withholding $2,000 -> balance due $213.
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
        "ri",
        "75000.00",
        "2500.00",
        "8500.00",
        "Providence",
        "02903",
    );
    add_treasury_int(&mut s_ref);
    set_str(&mut s_ref, "ri.residency", "full_year_resident");
    set_bool(&mut s_ref, "ri.health_coverage.full_year", true);
    set_bool(&mut s_ref, "ri.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "ri_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"ri1040".to_string()));
    assert!(
        resp_ref.forms.contains(&"schm".to_string()),
        "RI Schedule M must be included when ri.schm.l1y != 0"
    );
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("One Capitol Hill"), "RI cover street");
    assert!(
        all_ref.contains("Providence, RI 02908-5806"),
        "RI refund ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"79000".to_string()),
        "RI line 1 Fed AGI"
    );
    assert!(
        tokens_ref.contains(&"4000".to_string()),
        "RI Schedule M line 1a/1y Treasury interest"
    );
    assert!(
        tokens_ref.contains(&"59000".to_string()),
        "RI line 7 taxable"
    );
    assert!(tokens_ref.contains(&"2213".to_string()), "RI line 8 tax");
    assert!(tokens_ref.contains(&"287".to_string()), "RI line 17 refund");

    let mut s_due = setup_single_resident_session(
        "ri",
        "75000.00",
        "2000.00",
        "8500.00",
        "Providence",
        "02903",
    );
    add_treasury_int(&mut s_due);
    set_str(&mut s_due, "ri.residency", "full_year_resident");
    set_bool(&mut s_due, "ri.health_coverage.full_year", true);
    set_bool(&mut s_due, "ri.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "ri_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"ri1040".to_string()));
    assert!(resp_due.forms.contains(&"schm".to_string()));
    let all_due = pages_due.join("\n");
    assert!(
        all_due.contains("Providence, RI 02908-5807"),
        "RI payment ZIP"
    );
    assert!(
        tokens_due.contains(&"213".to_string()),
        "RI line 15a/15c balance due"
    );
}

#[test]
fn export_hawaii_n11_refund_and_balance_due() {
    // $60,019 wages, std ded $4,400 + exemption $1,144 -> taxable $54,475, tax $3,031.
    // Withholding $3,200 -> refund $169; withholding $2,800 -> balance due $231.
    let mut s_ref =
        setup_single_resident_session("hi", "60019.00", "3200.00", "6500.00", "Honolulu", "96813");
    set_str(&mut s_ref, "hi.residency", "full_year_resident");
    set_str(&mut s_ref, "hi.estimated_payments", "0.00");
    set_bool(&mut s_ref, "hi.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "hi_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"n11".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("P.O. Box 3559"), "HI refund PO Box");
    assert!(all_ref.contains("Honolulu, HI 96811-3559"), "HI refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"54475".to_string()),
        "HI line 26 taxable"
    );
    assert!(
        tokens_ref.contains(&"3031".to_string()),
        "HI line 27/36 tax"
    );
    assert!(tokens_ref.contains(&"169".to_string()), "HI line 45 refund");

    let mut s_due =
        setup_single_resident_session("hi", "60019.00", "2800.00", "6500.00", "Honolulu", "96813");
    set_str(&mut s_due, "hi.residency", "full_year_resident");
    set_str(&mut s_due, "hi.estimated_payments", "0.00");
    set_bool(&mut s_due, "hi.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "hi_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"n11".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("P.O. Box 1530"), "HI payment PO Box");
    assert!(
        all_due.contains("Honolulu, HI 96806-1530"),
        "HI payment ZIP"
    );
    assert!(
        tokens_due.contains(&"231".to_string()),
        "HI line 48 amount owed"
    );
}

#[test]
fn export_wisconsin_form1_refund_and_balance_due() {
    // $45,000 wages, rent $12,000 (heat not included) -> std ded $10,476 + exemp $700 ->
    // taxable $33,824, tax $1,357 - $300 SPTC = $1,057 net tax.
    // Withholding $2,200 -> refund $1,143; withholding $800 -> balance due $257.
    let mut s_ref =
        setup_single_resident_session("wi", "45000.00", "2200.00", "4500.00", "Madison", "53703");
    set_str(&mut s_ref, "wi.residency", "full_year_resident");
    set_str(&mut s_ref, "wi.estimated_payments", "0.00");
    set_bool(&mut s_ref, "wi.other_state_credit_claimed", false);
    set_str(&mut s_ref, "wi.rent_paid_heat_not_included", "12000.00");

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "wi_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"form1".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 59"), "WI refund PO Box");
    assert!(all_ref.contains("Madison, WI 53785-0001"), "WI refund ZIP");
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"33824".to_string()),
        "WI line 11 taxable"
    );
    assert!(
        tokens_ref.contains(&"1057".to_string()),
        "WI line 22 net tax"
    );
    assert!(
        tokens_ref.contains(&"1143".to_string()),
        "WI line 40 refund"
    );

    let mut s_due =
        setup_single_resident_session("wi", "45000.00", "800.00", "4500.00", "Madison", "53703");
    set_str(&mut s_due, "wi.residency", "full_year_resident");
    set_str(&mut s_due, "wi.estimated_payments", "0.00");
    set_bool(&mut s_due, "wi.other_state_credit_claimed", false);
    set_str(&mut s_due, "wi.rent_paid_heat_not_included", "12000.00");

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "wi_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"form1".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 268"), "WI payment PO Box");
    assert!(all_due.contains("Madison, WI 53790-0001"), "WI payment ZIP");
    assert!(
        tokens_due.contains(&"257".to_string()),
        "WI line 45 amount owed"
    );
}

#[test]
fn export_vermont_in111_refund_and_balance_due() {
    // $75,000 wages, std ded $7,650 + exemption $5,300 -> taxable $62,050, tax $2,490.
    // Withholding $2,500 -> refund $10; withholding $2,000 -> balance due $490.
    let mut s_ref = setup_single_resident_session(
        "vt",
        "75000.00",
        "2500.00",
        "8500.00",
        "Montpelier",
        "05602",
    );
    set_str(&mut s_ref, "vt.residency", "full_year_resident");
    set_bool(&mut s_ref, "vt.other_state_credit_claimed", false);

    let Some((resp_ref, _, _, pages_ref, tokens_ref)) =
        export_and_collect_text(&s_ref, "vt_refund")
    else {
        return;
    };
    assert!(resp_ref.forms.contains(&"in111".to_string()));
    let all_ref = pages_ref.join("\n");
    assert!(all_ref.contains("PO Box 1881"), "VT refund PO Box");
    assert!(
        all_ref.contains("Montpelier, VT 05601-1881"),
        "VT refund ZIP"
    );
    assert!(all_ref.contains("Jordan"), "taxpayer first name");
    assert!(all_ref.contains("Mercer"), "taxpayer last name");
    assert!(
        tokens_ref.contains(&"62050".to_string()),
        "VT line 7 taxable"
    );
    assert!(tokens_ref.contains(&"2490".to_string()), "VT line 8/25 tax");
    assert!(tokens_ref.contains(&"10".to_string()), "VT line 29 refund");

    let mut s_due = setup_single_resident_session(
        "vt",
        "75000.00",
        "2000.00",
        "8500.00",
        "Montpelier",
        "05602",
    );
    set_str(&mut s_due, "vt.residency", "full_year_resident");
    set_bool(&mut s_due, "vt.other_state_credit_claimed", false);

    let Some((resp_due, _, _, pages_due, tokens_due)) = export_and_collect_text(&s_due, "vt_due")
    else {
        return;
    };
    assert!(resp_due.forms.contains(&"in111".to_string()));
    let all_due = pages_due.join("\n");
    assert!(all_due.contains("PO Box 1779"), "VT payment PO Box");
    assert!(
        all_due.contains("Montpelier, VT 05601-1779"),
        "VT payment ZIP"
    );
    assert!(
        tokens_due.contains(&"490".to_string()),
        "VT line 32 balance due"
    );
}
