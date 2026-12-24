//! End-to-end PDF export integration tests for Batch 1 states: IL, PA, MA, VA, CO.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use lopdf::Document;
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, NewReturnRequest, Session, SetFactRequest,
};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempPdfGuard {
    dir: PathBuf,
}

impl TempPdfGuard {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "t4a_batch1_pdf_{label}_{}_{}",
            std::process::id(),
            n
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }
}

impl Drop for TempPdfGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn set_fact(session: &mut Session, id: &str, value: serde_json::Value) {
    session
        .set_fact(SetFactRequest {
            id: id.to_string(),
            value: Some(value),
        })
        .unwrap_or_else(|e| panic!("set_fact({id}) failed: {e}"));
}

fn build_resident_session(state: &str, state_upper: &str, wages: &str, state_wh: &str) -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![state.to_string()],
        })
        .unwrap();

    set_fact(
        &mut session,
        "us.filing_status",
        serde_json::json!("single"),
    );
    set_fact(
        &mut session,
        "us.taxpayer.marital_status_dec31",
        serde_json::json!("never_married"),
    );
    set_fact(
        &mut session,
        "us.taxpayer.dob",
        serde_json::json!("1985-06-15"),
    );
    set_fact(
        &mut session,
        "us.taxpayer.ssn_valid_for_employment",
        serde_json::json!(true),
    );
    set_fact(&mut session, "us.eic.opt_out", serde_json::json!(true));
    set_fact(
        &mut session,
        &format!("{state}.residency"),
        serde_json::json!("full_year_resident"),
    );
    if state == "il" {
        set_fact(&mut session, "il.use_tax.method", serde_json::json!("none"));
    }

    // Synthetic identity
    set_fact(
        &mut session,
        "id.taxpayer.name.first",
        serde_json::json!("Alex"),
    );
    set_fact(
        &mut session,
        "id.taxpayer.name.last",
        serde_json::json!("Mercer"),
    );
    set_fact(
        &mut session,
        "id.taxpayer.ssn",
        serde_json::json!("000-00-0001"), /* pii-ok: synthetic test fixture fake ssn */
    );
    set_fact(
        &mut session,
        "id.address.street",
        serde_json::json!("100 Synthetic Way"),
    );
    set_fact(
        &mut session,
        "id.address.city",
        serde_json::json!("Testville"),
    );
    set_fact(
        &mut session,
        "id.address.state",
        serde_json::json!(state_upper),
    );
    set_fact(&mut session, "id.address.zip", serde_json::json!("12345"));

    session
        .add_document(AddDocumentRequest {
            kind: "w2".to_string(),
            owner: "taxpayer".to_string(),
            boxes: BTreeMap::from([
                ("1".to_string(), wages.to_string()),
                ("2".to_string(), "8000.00".to_string()),
                ("4".to_string(), "2000.00".to_string()),
                ("6".to_string(), "870.00".to_string()),
                ("15".to_string(), state_upper.to_string()),
                ("16".to_string(), wages.to_string()),
                ("17".to_string(), state_wh.to_string()),
            ]),
        })
        .unwrap();

    session
}

fn export_and_collect_text(
    session: &Session,
    dir: &TempPdfGuard,
    filename: &str,
) -> Option<(Document, Vec<String>, String)> {
    let out_path = dir.dir.join(filename);
    let resp = match session.export_pdf(ExportPdfRequest {
        path: out_path.to_string_lossy().into_owned(),
    }) {
        Ok(r) => r,
        Err(e) if crate::skip_if_missing_cached_blank(&e, filename) => return None,
        Err(e) => panic!("export_pdf({filename}) failed: {e}"),
    };
    let raw = std::fs::read(&out_path).unwrap();
    assert!(
        raw.starts_with(b"%PDF-"),
        "{filename} must start with %PDF-"
    );

    let doc = Document::load(&out_path).unwrap();
    let page_count = doc.get_pages().len();
    assert!(
        page_count > 3,
        "{filename} expected >3 pages, got {page_count}"
    );

    let mut all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    all_pages.sort();
    let extracted = doc.extract_text(&all_pages).unwrap_or_default();

    Some((doc, resp.forms, extracted))
}

fn page_contains_all(doc: &Document, needles: &[&str]) -> bool {
    for page_id in doc.get_pages().values() {
        if let Ok(content) = doc.get_page_content(*page_id) {
            let text = String::from_utf8_lossy(&content);
            if needles.iter().all(|n| text.contains(n)) {
                return true;
            }
        }
    }
    false
}

#[test]
fn state_pdf_export_illinois_refund_and_balance_due() {
    let tmp = TempPdfGuard::new("il");

    // Refund case: $60,000 wages, $5,000 IL withholding
    let s_ref = build_resident_session("il", "IL", "60000.00", "5000.00");
    let Some((doc, forms, text)) = export_and_collect_text(&s_ref, &tmp, "il_refund.pdf") else {
        return;
    };
    assert!(forms.contains(&"il1040".to_string()), "forms={forms:?}");
    assert!(
        page_contains_all(&doc, &["PO Box 19041", "62794-9041"]),
        "IL refund cover address missing"
    );
    assert!(text.contains("Alex"), "taxpayer first name missing");
    assert!(text.contains("Mercer"), "taxpayer last name missing");
    assert!(text.contains("60000"), "IL line 1 FAGI missing");
    assert!(text.contains("2829"), "IL line 12 tax missing");
    assert!(text.contains("5000"), "IL line 25 withholding missing");
    assert!(text.contains("2171"), "IL line 38 refund missing");

    // Balance-due case: $60,000 wages, $100 IL withholding
    let s_due = build_resident_session("il", "IL", "60000.00", "100.00");
    let Some((doc_due, _, text_due)) = export_and_collect_text(&s_due, &tmp, "il_due.pdf") else {
        return;
    };
    assert!(
        page_contains_all(&doc_due, &["PO Box 19027", "62794-9027"]),
        "IL payment cover address missing"
    );
    assert!(text_due.contains("2729"), "IL line 41 amount owed missing");
}

#[test]
fn state_pdf_export_pennsylvania_refund_and_balance_due() {
    let tmp = TempPdfGuard::new("pa");

    // Refund case: $60,000 wages, $5,000 PA withholding -> PA tax 3.07% * 60000 = 1842, refund 3158
    let s_ref = build_resident_session("pa", "PA", "60000.00", "5000.00");
    let Some((doc, forms, text)) = export_and_collect_text(&s_ref, &tmp, "pa_refund.pdf") else {
        return;
    };
    assert!(forms.contains(&"pa40".to_string()), "forms={forms:?}");
    assert!(
        page_contains_all(&doc, &["3 Revenue Place", "17129-0003"]),
        "PA refund cover address missing"
    );
    assert!(text.contains("Alex"), "taxpayer first name missing");
    assert!(text.contains("Mercer"), "taxpayer last name missing");
    assert!(text.contains("60000"), "PA line 1a wages missing");
    assert!(text.contains("1842"), "PA line 12 tax missing");
    assert!(text.contains("5000"), "PA line 13 withholding missing");
    assert!(text.contains("3158"), "PA line 29 overpayment missing");

    // Balance-due case: $60,000 wages, $100 PA withholding -> owed 1742
    let s_due = build_resident_session("pa", "PA", "60000.00", "100.00");
    let Some((doc_due, _, text_due)) = export_and_collect_text(&s_due, &tmp, "pa_due.pdf") else {
        return;
    };
    assert!(
        page_contains_all(&doc_due, &["1 Revenue Place", "17129-0001"]),
        "PA payment cover address missing"
    );
    assert!(text_due.contains("1742"), "PA line 28 tax due missing");
}

#[test]
fn state_pdf_export_massachusetts_refund_and_balance_due() {
    let tmp = TempPdfGuard::new("ma");

    // Refund case: $60,000 wages, FICA cap $2,000, personal exemption $4,400 -> 5% * 53600 = 2680
    let s_ref = build_resident_session("ma", "MA", "60000.00", "5000.00");
    let Some((doc, forms, text)) = export_and_collect_text(&s_ref, &tmp, "ma_refund.pdf") else {
        return;
    };
    assert!(forms.contains(&"f1".to_string()), "forms={forms:?}");
    assert!(
        page_contains_all(&doc, &["PO Box 7000", "02204-7000"]),
        "MA refund cover address missing"
    );
    assert!(text.contains("Alex"), "taxpayer first name missing");
    assert!(text.contains("Mercer"), "taxpayer last name missing");
    assert!(text.contains("60000"), "MA line 3 wages missing");
    assert!(text.contains("2680"), "MA line 22 tax missing");
    assert!(text.contains("5000"), "MA line 38 withholding missing");
    assert!(text.contains("2320"), "MA line 54 refund missing");

    // Balance-due case: $60,000 wages, $100 MA withholding -> tax due 2580
    let s_due = build_resident_session("ma", "MA", "60000.00", "100.00");
    let Some((doc_due, _, text_due)) = export_and_collect_text(&s_due, &tmp, "ma_due.pdf") else {
        return;
    };
    assert!(
        page_contains_all(&doc_due, &["PO Box 7003", "02204-7003"]),
        "MA payment cover address missing"
    );
    assert!(text_due.contains("2580"), "MA line 55 tax due missing");
}

#[test]
fn state_pdf_export_virginia_refund_and_balance_due() {
    let tmp = TempPdfGuard::new("va");

    // Refund case: $60,000 wages, std ded $8,750, exemp $930 -> TI $50,320 -> tax $2,713
    let s_ref = build_resident_session("va", "VA", "60000.00", "5000.00");
    let Some((doc, forms, text)) = export_and_collect_text(&s_ref, &tmp, "va_refund.pdf") else {
        return;
    };
    assert!(forms.contains(&"f760".to_string()), "forms={forms:?}");
    assert!(
        page_contains_all(&doc, &["P.O. Box 1498", "23218-1498"]),
        "VA refund cover address missing"
    );
    assert!(text.contains("Alex"), "taxpayer first name missing");
    assert!(text.contains("Mercer"), "taxpayer last name missing");
    assert!(text.contains("60000"), "VA line 1 FAGI missing");
    assert!(text.contains("50320"), "VA line 15 taxable income missing");
    assert!(text.contains("2636"), "VA line 16 tax missing");
    assert!(text.contains("5000"), "VA line 19a withholding missing");
    assert!(text.contains("2364"), "VA line 36 refund missing");

    // Balance-due case: $60,000 wages, $100 VA withholding -> tax $2,636 - $100 = $2,536
    let s_due = build_resident_session("va", "VA", "60000.00", "100.00");
    let Some((doc_due, _, text_due)) = export_and_collect_text(&s_due, &tmp, "va_due.pdf") else {
        return;
    };
    assert!(
        page_contains_all(&doc_due, &["P.O. Box 760", "23218-0760"]),
        "VA payment cover address missing"
    );
    assert!(text_due.contains("2536"), "VA line 35 amount owed missing");
}

#[test]
fn state_pdf_export_colorado_refund_and_balance_due() {
    let tmp = TempPdfGuard::new("co");

    // Refund case: $60,000 wages, $5,000 CO withholding
    let s_ref = build_resident_session("co", "CO", "60000.00", "5000.00");
    let Some((doc, forms, text)) = export_and_collect_text(&s_ref, &tmp, "co_refund.pdf") else {
        return;
    };
    assert!(forms.contains(&"dr0104".to_string()), "forms={forms:?}");
    assert!(
        page_contains_all(&doc, &["Colorado Department of Revenue", "80261-0005"]),
        "CO refund cover address missing"
    );
    assert!(text.contains("Alex"), "taxpayer first name missing");
    assert!(text.contains("Mercer"), "taxpayer last name missing");
    assert!(
        text.contains("44250"),
        "CO line 1 federal taxable income missing"
    );
    assert!(text.contains("60000"), "CO line 34 FAGI missing");
    assert!(text.contains("5000"), "CO line 24 withholding missing");
    let co_tax = (s_ref
        .graph()
        .get_value("co.dr0104.l13")
        .as_money()
        .unwrap()
        .round_dollars()
        .cents()
        / 100)
        .to_string();
    let co_refund = (s_ref
        .graph()
        .get_value("co.dr0104.l42")
        .as_money()
        .unwrap()
        .round_dollars()
        .cents()
        / 100)
        .to_string();
    assert!(text.contains(&co_tax), "CO line 13 tax ({co_tax}) missing");
    assert!(
        text.contains(&co_refund),
        "CO line 42 refund ({co_refund}) missing"
    );

    // Balance-due case: $60,000 wages, $100 CO withholding
    let s_due = build_resident_session("co", "CO", "60000.00", "100.00");
    let Some((doc_due, _, text_due)) = export_and_collect_text(&s_due, &tmp, "co_due.pdf") else {
        return;
    };
    assert!(
        page_contains_all(&doc_due, &["Colorado Department of Revenue", "80261-0006"]),
        "CO payment cover address missing"
    );
    let co_due = (s_due
        .graph()
        .get_value("co.dr0104.l47")
        .as_money()
        .unwrap()
        .round_dollars()
        .cents()
        / 100)
        .to_string();
    assert!(
        text_due.contains(&co_due),
        "CO line 47 amount owed ({co_due}) missing"
    );
}
