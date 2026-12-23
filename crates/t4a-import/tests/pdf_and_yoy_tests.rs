use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_import::{
    ImportError, WarningKind, YearOverYearLine, YoyCategory, compare_sessions,
    compare_with_prior_file, extract_carryovers_from_file, extract_carryovers_from_pdf_bytes,
    extract_tax_documents_from_pdf_bytes, extract_tax_documents_from_pdf_file,
};
use t4a_model::ResidencyKind;
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, NewReturnRequest, SaveReturnRequest, Session, SetFactRequest,
};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};

static NEXT_TMP_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_file(name: &str) -> PathBuf {
    let n = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "t4a-import-yoy-pdf-{}-{n}-{name}",
        std::process::id()
    ))
}

fn draw_text(ops: &mut Vec<Operation>, x: f32, y: f32, text: &str) {
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new(
        "Tf",
        vec![Object::Name(b"F1".to_vec()), Object::Integer(10)],
    ));
    ops.push(Operation::new(
        "Tm",
        vec![
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(1),
            Object::Real(x),
            Object::Real(y),
        ],
    ));
    ops.push(Operation::new(
        "Tj",
        vec![Object::string_literal(text.as_bytes().to_vec())],
    ));
    ops.push(Operation::new("ET", vec![]));
}

type WidgetSpec<'a> = (&'a str, &'a str, &'a str);
type PageSpec<'a> = (Vec<Operation>, Vec<WidgetSpec<'a>>);

fn build_pdf_from_pages(pages_ops: Vec<PageSpec<'_>>) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });

    let mut page_kids = Vec::new();
    let mut acro_fields = Vec::new();

    for (ops, widgets) in pages_ops {
        let content = Content { operations: ops };
        let content_bytes = content.encode().unwrap();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let page_id = doc.new_object_id();

        let mut annots = Vec::new();
        for (idx, (name, tooltip, value)) in widgets.into_iter().enumerate() {
            let y_pos = 700 - (idx as i64) * 20;
            let mut widget_dict = dictionary! {
                "Type" => "Annot",
                "Subtype" => "Widget",
                "FT" => "Tx",
                "T" => Object::string_literal(name.as_bytes().to_vec()),
                "V" => Object::string_literal(value.as_bytes().to_vec()),
                "Rect" => vec![
                    Object::Integer(50),
                    Object::Integer(y_pos),
                    Object::Integer(250),
                    Object::Integer(y_pos + 14),
                ],
                "P" => page_id,
            };
            if !tooltip.is_empty() {
                widget_dict.set("TU", Object::string_literal(tooltip.as_bytes().to_vec()));
            }
            let widget_id = doc.add_object(widget_dict);
            annots.push(Object::Reference(widget_id));
            acro_fields.push(Object::Reference(widget_id));
        }

        let mut page_dict = dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        };
        if !annots.is_empty() {
            page_dict.set("Annots", annots);
        }
        doc.objects.insert(page_id, Object::Dictionary(page_dict));
        page_kids.push(Object::Reference(page_id));
    }

    let pages_dict = dictionary! {
        "Type" => "Pages",
        "Count" => page_kids.len() as i64,
        "Kids" => page_kids,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let mut catalog = dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    };
    if !acro_fields.is_empty() {
        let acro_id = doc.add_object(Dictionary::from_iter(vec![(
            b"Fields".to_vec(),
            Object::Array(acro_fields),
        )]));
        catalog.set("AcroForm", acro_id);
    }
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", catalog_id);

    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn flattened_w2_pdf_extracts_canonical_boxes_and_strips_all_pii() {
    let mut ops = Vec::new();
    draw_text(
        &mut ops,
        50.0,
        750.0,
        "Form W-2 Wage and Tax Statement 2025",
    );

    // Planted synthetic PII fields (must NEVER appear in extracted boxes)
    draw_text(&mut ops, 50.0, 720.0, "a Employee's social security number");
    draw_text(&mut ops, 50.0, 704.0, "900-00-0000"); // pii-ok: synthetic test SSN
    draw_text(&mut ops, 300.0, 720.0, "b Employer identification number");
    draw_text(&mut ops, 300.0, 704.0, "00-0000000"); // pii-ok: synthetic test EIN
    draw_text(
        &mut ops,
        50.0,
        680.0,
        "c Employer's name, address, and ZIP code",
    );
    draw_text(&mut ops, 50.0, 664.0, "Synthetic Acme Corp 94105");
    draw_text(&mut ops, 50.0, 640.0, "e Employee's name");
    draw_text(&mut ops, 50.0, 624.0, "Jordan Synthetic");

    // Two-column IRS grid style boxes (label above, value below)
    draw_text(&mut ops, 300.0, 680.0, "1 Wages, tips, other compensation");
    draw_text(&mut ops, 305.0, 662.0, "$92,500.00");
    draw_text(&mut ops, 470.0, 680.0, "2 Federal income tax withheld");
    draw_text(&mut ops, 475.0, 662.0, "$14,250.50");

    draw_text(&mut ops, 300.0, 635.0, "3 Social security wages");
    draw_text(&mut ops, 305.0, 617.0, "92,500.00");
    draw_text(&mut ops, 470.0, 635.0, "4 Social security tax withheld");
    draw_text(&mut ops, 475.0, 617.0, "5,735.00");

    draw_text(&mut ops, 300.0, 590.0, "5 Medicare wages and tips");
    draw_text(&mut ops, 305.0, 572.0, "92,500.00");
    draw_text(&mut ops, 470.0, 590.0, "6 Medicare tax withheld");
    draw_text(&mut ops, 475.0, 572.0, "1,341.25");

    // Inline row style for Box 10, Box 12a, Box 15, Box 16, Box 17
    draw_text(&mut ops, 50.0, 520.0, "10 Dependent care benefits");
    draw_text(&mut ops, 240.0, 520.0, "$2,500.00");
    draw_text(&mut ops, 50.0, 495.0, "12a See instructions for box 12");
    draw_text(&mut ops, 240.0, 495.0, "D");
    draw_text(&mut ops, 280.0, 495.0, "$6,000.00");
    draw_text(&mut ops, 50.0, 470.0, "15 State");
    draw_text(&mut ops, 120.0, 470.0, "CA");
    draw_text(&mut ops, 200.0, 470.0, "16 State wages, tips, etc.");
    draw_text(&mut ops, 360.0, 470.0, "92,500.00");
    draw_text(&mut ops, 50.0, 445.0, "17 State income tax");
    draw_text(&mut ops, 200.0, 445.0, "$4,100.00");

    let pdf_bytes = build_pdf_from_pages(vec![(ops, vec![])]);
    let preview = extract_tax_documents_from_pdf_bytes(&pdf_bytes).unwrap();

    assert_eq!(preview.documents.len(), 1);
    let doc = &preview.documents[0];
    assert_eq!(doc.kind, "w2");
    assert_eq!(doc.page, 1);

    assert_eq!(doc.boxes.get("1").map(String::as_str), Some("92500.00"));
    assert_eq!(doc.boxes.get("2").map(String::as_str), Some("14250.50"));
    assert_eq!(doc.boxes.get("3").map(String::as_str), Some("92500.00"));
    assert_eq!(doc.boxes.get("4").map(String::as_str), Some("5735.00"));
    assert_eq!(doc.boxes.get("5").map(String::as_str), Some("92500.00"));
    assert_eq!(doc.boxes.get("6").map(String::as_str), Some("1341.25"));
    assert_eq!(doc.boxes.get("10").map(String::as_str), Some("2500.00"));
    assert_eq!(doc.boxes.get("12a.code").map(String::as_str), Some("D"));
    assert_eq!(
        doc.boxes.get("12a.amount").map(String::as_str),
        Some("6000.00")
    );
    assert_eq!(doc.boxes.get("15").map(String::as_str), Some("CA"));
    assert_eq!(doc.boxes.get("16").map(String::as_str), Some("92500.00"));
    assert_eq!(doc.boxes.get("17").map(String::as_str), Some("4100.00"));

    // Assert zero PII leaks into boxes or serialized preview
    let serialized = serde_json::to_string(&preview).unwrap();
    assert!(!serialized.contains("900-00-0000")); // pii-ok: negative assertion for synthetic test SSN
    assert!(!serialized.contains("00-0000000")); // pii-ok: negative assertion for synthetic test EIN
    assert!(!serialized.contains("Jordan Synthetic"));
    assert!(!serialized.contains("Synthetic Acme"));
    assert!(!serialized.contains("94105"));
    assert!(
        preview
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::PiiColumnStripped)
    );
    assert!(
        doc.confidence_notes
            .iter()
            .any(|n| n.to_ascii_lowercase().contains("verify"))
    );
}

#[test]
fn acroform_and_multipage_1099_pdfs_extract_cleanly_and_feed_session() {
    // Page 1: AcroForm W-2 with planted SSN & EIN
    let mut p1_ops = Vec::new();
    draw_text(&mut p1_ops, 50.0, 750.0, "Form W-2 Wage and Tax Statement");
    let p1_widgets = vec![
        ("employee_ssn", "Employee SSN", "900-00-0000"), // pii-ok: synthetic test SSN
        ("employer_ein", "Employer EIN", "00-0000000"),  // pii-ok: synthetic test EIN
        ("employer_name", "Employer's name", "Synthetic Employer LLC"),
        ("box1", "Wages, tips, other compensation", "$78,000.00"),
        ("box2", "Federal income tax withheld", "$9,400.00"),
        ("box12a_code", "", "W"),
        ("box12a_amount", "", "3,000.00"),
        ("box15", "State", "NY"),
        ("box16", "State wages", "78000"),
        ("box17", "State income tax", "3,900.00"),
    ];

    // Page 2: Cover page with no tax form (must be skipped)
    let mut p2_ops = Vec::new();
    draw_text(&mut p2_ops, 50.0, 700.0, "Tax Document Packet Cover Sheet");

    // Page 3: Flattened 1099-INT
    let mut p3_ops = Vec::new();
    draw_text(&mut p3_ops, 50.0, 750.0, "Form 1099-INT Interest Income");
    draw_text(&mut p3_ops, 50.0, 720.0, "RECIPIENT'S TIN 900-00-0000"); // pii-ok: synthetic test SSN
    draw_text(&mut p3_ops, 50.0, 680.0, "1 Interest income");
    draw_text(&mut p3_ops, 250.0, 680.0, "$1,250.75");
    draw_text(&mut p3_ops, 50.0, 655.0, "2 Early withdrawal penalty");
    draw_text(&mut p3_ops, 250.0, 655.0, "$45.00");
    draw_text(
        &mut p3_ops,
        50.0,
        630.0,
        "3 Interest on U.S. Savings Bonds and Treasury obligations",
    );
    draw_text(&mut p3_ops, 420.0, 630.0, "$320.00");
    draw_text(&mut p3_ops, 50.0, 605.0, "4 Federal income tax withheld");
    draw_text(&mut p3_ops, 250.0, 605.0, "$120.00");
    draw_text(&mut p3_ops, 50.0, 580.0, "8 Tax-exempt interest");
    draw_text(&mut p3_ops, 250.0, 580.0, "$200.00");

    // Page 4: Flattened 1099-DIV
    let mut p4_ops = Vec::new();
    draw_text(
        &mut p4_ops,
        50.0,
        750.0,
        "Form 1099-DIV Dividends and Distributions",
    );
    draw_text(&mut p4_ops, 50.0, 720.0, "PAYER'S TIN 00-0000000"); // pii-ok: synthetic test EIN
    draw_text(&mut p4_ops, 50.0, 680.0, "1a Total ordinary dividends");
    draw_text(&mut p4_ops, 260.0, 680.0, "$3,400.00");
    draw_text(&mut p4_ops, 50.0, 655.0, "1b Qualified dividends");
    draw_text(&mut p4_ops, 260.0, 655.0, "$2,800.00");
    draw_text(&mut p4_ops, 50.0, 630.0, "2a Total capital gain distr.");
    draw_text(&mut p4_ops, 260.0, 630.0, "$550.00");
    draw_text(&mut p4_ops, 50.0, 605.0, "4 Federal income tax withheld");
    draw_text(&mut p4_ops, 260.0, 605.0, "$0.00");
    draw_text(&mut p4_ops, 50.0, 580.0, "7 Foreign tax paid");
    draw_text(&mut p4_ops, 260.0, 580.0, "$85.50");

    // Page 5: Flattened 1099-NEC
    let mut p5_ops = Vec::new();
    draw_text(
        &mut p5_ops,
        50.0,
        750.0,
        "Form 1099-NEC Nonemployee Compensation",
    );
    draw_text(&mut p5_ops, 50.0, 720.0, "RECIPIENT'S TIN 900-00-0000"); // pii-ok: synthetic test SSN
    draw_text(&mut p5_ops, 50.0, 680.0, "1 Nonemployee compensation");
    draw_text(&mut p5_ops, 260.0, 680.0, "$12,000.00");
    draw_text(&mut p5_ops, 50.0, 655.0, "4 Federal income tax withheld");
    draw_text(&mut p5_ops, 260.0, 655.0, "$1,200.00");

    // Page 6: Flattened 1099-R
    let mut p6_ops = Vec::new();
    draw_text(
        &mut p6_ops,
        50.0,
        750.0,
        "Form 1099-R Distributions From Pensions, Annuities",
    );
    draw_text(&mut p6_ops, 50.0, 720.0, "RECIPIENT'S TIN 900-00-0000"); // pii-ok: synthetic test SSN
    draw_text(&mut p6_ops, 50.0, 680.0, "1 Gross distribution");
    draw_text(&mut p6_ops, 260.0, 680.0, "$24,000.00");
    draw_text(&mut p6_ops, 50.0, 655.0, "2a Taxable amount");
    draw_text(&mut p6_ops, 260.0, 655.0, "$24,000.00");
    draw_text(&mut p6_ops, 50.0, 630.0, "4 Federal income tax withheld");
    draw_text(&mut p6_ops, 260.0, 630.0, "$2,400.00");
    draw_text(&mut p6_ops, 50.0, 605.0, "7 Distribution code(s)");
    draw_text(&mut p6_ops, 260.0, 605.0, "7");
    draw_text(&mut p6_ops, 50.0, 580.0, "14 State tax withheld");
    draw_text(&mut p6_ops, 260.0, 580.0, "$960.00");

    let pdf_bytes = build_pdf_from_pages(vec![
        (p1_ops, p1_widgets),
        (p2_ops, vec![]),
        (p3_ops, vec![]),
        (p4_ops, vec![]),
        (p5_ops, vec![]),
        (p6_ops, vec![]),
    ]);

    let pdf_path = temp_file("multi-forms.pdf");
    std::fs::write(&pdf_path, &pdf_bytes).unwrap();
    let preview = extract_tax_documents_from_pdf_file(&pdf_path).unwrap();
    let _ = std::fs::remove_file(&pdf_path);

    assert_eq!(preview.documents.len(), 5);

    // 1. W-2 (AcroForm)
    let w2 = &preview.documents[0];
    assert_eq!(w2.kind, "w2");
    assert_eq!(w2.page, 1);
    assert_eq!(w2.boxes.get("1").map(String::as_str), Some("78000.00"));
    assert_eq!(w2.boxes.get("2").map(String::as_str), Some("9400.00"));
    assert_eq!(w2.boxes.get("12a.code").map(String::as_str), Some("W"));
    assert_eq!(
        w2.boxes.get("12a.amount").map(String::as_str),
        Some("3000.00")
    );
    assert_eq!(w2.boxes.get("15").map(String::as_str), Some("NY"));
    assert_eq!(w2.boxes.get("16").map(String::as_str), Some("78000.00"));
    assert_eq!(w2.boxes.get("17").map(String::as_str), Some("3900.00"));

    // 2. 1099-INT (page 3)
    let f_int = &preview.documents[1];
    assert_eq!(f_int.kind, "1099-int");
    assert_eq!(f_int.page, 3);
    assert_eq!(f_int.boxes.get("1").map(String::as_str), Some("1250.75"));
    assert_eq!(f_int.boxes.get("2").map(String::as_str), Some("45.00"));
    assert_eq!(f_int.boxes.get("3").map(String::as_str), Some("320.00"));
    assert_eq!(f_int.boxes.get("4").map(String::as_str), Some("120.00"));
    assert_eq!(f_int.boxes.get("8").map(String::as_str), Some("200.00"));

    // 3. 1099-DIV (page 4)
    let f_div = &preview.documents[2];
    assert_eq!(f_div.kind, "1099-div");
    assert_eq!(f_div.page, 4);
    assert_eq!(f_div.boxes.get("1a").map(String::as_str), Some("3400.00"));
    assert_eq!(f_div.boxes.get("1b").map(String::as_str), Some("2800.00"));
    assert_eq!(f_div.boxes.get("2a").map(String::as_str), Some("550.00"));
    assert_eq!(f_div.boxes.get("4").map(String::as_str), Some("0.00"));
    assert_eq!(f_div.boxes.get("7").map(String::as_str), Some("85.50"));

    // 4. 1099-NEC (page 5)
    let f_nec = &preview.documents[3];
    assert_eq!(f_nec.kind, "1099-nec");
    assert_eq!(f_nec.page, 5);
    assert_eq!(f_nec.boxes.get("1").map(String::as_str), Some("12000.00"));
    assert_eq!(f_nec.boxes.get("4").map(String::as_str), Some("1200.00"));

    // 5. 1099-R (page 6)
    let f_r = &preview.documents[4];
    assert_eq!(f_r.kind, "1099-r");
    assert_eq!(f_r.page, 6);
    assert_eq!(f_r.boxes.get("1").map(String::as_str), Some("24000.00"));
    assert_eq!(f_r.boxes.get("2a").map(String::as_str), Some("24000.00"));
    assert_eq!(f_r.boxes.get("4").map(String::as_str), Some("2400.00"));
    assert_eq!(f_r.boxes.get("7").map(String::as_str), Some("7"));
    assert_eq!(f_r.boxes.get("14").map(String::as_str), Some("960.00"));

    let serialized = serde_json::to_string(&preview).unwrap();
    assert!(!serialized.contains("900-00-0000")); // pii-ok: negative assertion for synthetic test SSN
    assert!(!serialized.contains("00-0000000")); // pii-ok: negative assertion for synthetic test EIN
    assert!(!serialized.contains("Synthetic Employer LLC"));
    assert!(
        preview
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::PiiColumnStripped)
    );

    // Feed extracted boxes directly into Session::add_document to prove canonical compatibility
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    for extracted in preview.documents {
        session
            .add_document(AddDocumentRequest {
                kind: extracted.kind,
                owner: "taxpayer".into(),
                boxes: extracted.boxes,
            })
            .unwrap();
    }
    assert_eq!(
        session.graph().get_value("us.f1040.l1a"),
        &Value::Money(Money::from_dollars(78_000))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l2b"),
        &Value::Money(Money::from_dollars(1_571))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l3b"),
        &Value::Money(Money::from_dollars(3_400))
    );
}

#[test]
fn malformed_pdf_bytes_returns_pdf_error() {
    let err = extract_tax_documents_from_pdf_bytes(b"not a valid pdf").unwrap_err();
    assert!(matches!(err, ImportError::Pdf(_)));
}

struct MockCalifornia2026;

impl StateModule for MockCalifornia2026 {
    fn state_code(&self) -> &str {
        "ca"
    }
    fn display_name(&self) -> &str {
        "California"
    }
    fn tax_year(&self) -> u32 {
        2026
    }
    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[ResidencyKind::FullYearResident]
    }
    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Progressive
    }
    fn primary_form(&self) -> Option<&str> {
        Some("ca.f540")
    }
    fn forms(&self) -> Vec<StateFormMeta> {
        vec![StateFormMeta::new("ca.f540", "Form 540")]
    }
    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            agi_line: Some("ca.f540.l17".into()),
            total_tax_line: Some("ca.f540.l64".into()),
            refund_or_owed_line: Some("ca.summary.refund_or_owed".into()),
        }
    }
    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_derived(DerivedNodeDef::new(
            "ca.f540.l17",
            "CA AGI",
            "us.f1040.l11b",
            vec![Citation::new("FTB 540 2026")],
            vec!["us.f1040.l11b".into()],
            |c| Value::Money(c.get_money("us.f1040.l11b")),
        ))?;
        graph.register_derived(DerivedNodeDef::new(
            "ca.f540.l64",
            "CA Total Tax",
            "5% of CA AGI",
            vec![Citation::new("FTB 540 2026")],
            vec!["ca.f540.l17".into()],
            |c| {
                let agi = c.get_money("ca.f540.l17");
                Value::Money(Money::from_cents(agi.cents() / 20))
            },
        ))?;
        graph.register_derived(DerivedNodeDef::new(
            "ca.summary.refund_or_owed",
            "CA Refund / (Owed)",
            "withholding - tax",
            vec![Citation::new("FTB 540 2026")],
            vec!["us.w2.*.box17".into(), "ca.f540.l64".into()],
            |c| {
                let wh = c.sum_money("us.w2.*.box17");
                let tax = c.get_money("ca.f540.l64");
                Value::Money(wh - tax)
            },
        ))
    }
}

fn find_line<'a>(lines: &'a [YearOverYearLine], id: &str) -> &'a YearOverYearLine {
    lines
        .iter()
        .find(|l| l.id == id)
        .unwrap_or_else(|| panic!("missing YoY line {id}"))
}

fn setup_base_facts(session: &mut Session) {
    for (id, val) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!("1985-05-10")),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        ("us.eic.opt_out", serde_json::json!(true)),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
    }
}

#[test]
fn yoy_comparison_across_2025_saved_file_and_2026_active_session() {
    // 1. Build TY2025 prior session (Federal + CA)
    let mut prior = Session::new();
    prior
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    setup_base_facts(&mut prior);
    prior
        .set_fact(SetFactRequest {
            id: "ca.residency.status".into(),
            value: Some(serde_json::json!("resident")),
        })
        .unwrap();
    prior
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "80000.00".into()),
                ("2".into(), "10000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "80000.00".into()),
                ("17".into(), "4000.00".into()),
            ]),
        })
        .unwrap();
    prior
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "500.00".into())]),
        })
        .unwrap();
    // Capital loss in 2025 -> -$3,000.00 allowed in us.f1040.l7a
    for (id, val) in [
        ("us.1099-b.0.box1d", serde_json::json!("1000")),
        ("us.1099-b.0.box1e", serde_json::json!("5000")),
        ("us.1099-b.0.box2", serde_json::json!("short")),
        ("us.1099-b.0.box12", serde_json::json!(true)),
        ("us.1099-b.0.records_complete", serde_json::json!(true)),
        ("us.1099-b.0.wash_sale_reviewed", serde_json::json!(true)),
    ] {
        prior
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
    }

    let plain_path = temp_file("prior-2025-plain.t4a");
    let enc_path = temp_file("prior-2025-enc.t4a");
    let passphrase = "yoy-test-passphrase";
    prior
        .save_return(SaveReturnRequest {
            path: plain_path.display().to_string(),
            passphrase: None,
        })
        .unwrap();
    prior
        .save_return(SaveReturnRequest {
            path: enc_path.display().to_string(),
            passphrase: Some(passphrase.into()),
        })
        .unwrap();

    // 2. Build TY2026 current session (Federal + mock CA 2026)
    let mut current = Session::new();
    current.register_state_module(Arc::new(MockCalifornia2026));
    current
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec!["ca".into()],
        })
        .unwrap();
    setup_base_facts(&mut current);
    current
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "95000.00".into()),
                ("2".into(), "13500.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "95000.00".into()),
                ("17".into(), "5200.00".into()),
            ]),
        })
        .unwrap();
    current
        .add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "1200.00".into())]),
        })
        .unwrap();
    // Set TY2026 non-itemizer charity contribution (not present in TY2025)
    current
        .set_fact(SetFactRequest {
            id: "us.charity.non_itemizer_cash".into(),
            value: Some(serde_json::json!("400")),
        })
        .unwrap();

    // 3. Passphrase error handling on encrypted .t4a
    assert_eq!(
        compare_with_prior_file(&enc_path, None, &current).unwrap_err(),
        ImportError::PassphraseRequired
    );
    assert_eq!(
        compare_with_prior_file(&enc_path, Some(""), &current).unwrap_err(),
        ImportError::PassphraseRequired
    );
    assert!(matches!(
        compare_with_prior_file(&enc_path, Some("wrong-pw"), &current).unwrap_err(),
        ImportError::Session(_)
    ));

    // 4. Compare via plaintext file, encrypted file, and direct sessions
    let cmp_enc = compare_with_prior_file(&enc_path, Some(passphrase), &current).unwrap();
    let cmp_plain = compare_with_prior_file(&plain_path, None, &current).unwrap();
    let cmp_direct = compare_sessions(&prior, &current).unwrap();
    let _ = std::fs::remove_file(&plain_path);
    let _ = std::fs::remove_file(&enc_path);

    assert_eq!(cmp_enc, cmp_plain);
    assert_eq!(cmp_enc, cmp_direct);
    assert_eq!(cmp_enc.prior_tax_year, 2025);
    assert_eq!(cmp_enc.current_tax_year, 2026);

    // Core lines & exact Money deltas
    let wages = find_line(&cmp_enc.lines, "us.f1040.l1a");
    assert_eq!(wages.category, YoyCategory::Income);
    assert_eq!(wages.prior_value.as_deref(), Some("80000.00"));
    assert_eq!(wages.current_value.as_deref(), Some("95000.00"));
    assert_eq!(wages.delta.as_deref(), Some("15000.00"));

    let interest = find_line(&cmp_enc.lines, "us.f1040.l2b");
    assert_eq!(interest.prior_value.as_deref(), Some("500.00"));
    assert_eq!(interest.current_value.as_deref(), Some("1200.00"));
    assert_eq!(interest.delta.as_deref(), Some("700.00"));

    // Optional line present in prior (negative -$3000.00) and zero in current
    let cap_gain = find_line(&cmp_enc.lines, "us.f1040.l7a");
    assert_eq!(cap_gain.prior_value.as_deref(), Some("-3000.00"));
    assert_eq!(cap_gain.current_value.as_deref(), Some("0.00"));
    assert_eq!(cap_gain.delta.as_deref(), Some("3000.00"));

    // TY2026-only optional line -> prior_value is None, delta is None
    let charity = find_line(&cmp_enc.lines, "us.f1040.charity_non_itemizer");
    assert_eq!(charity.category, YoyCategory::Deductions);
    assert_eq!(charity.prior_value, None);
    assert_eq!(charity.current_value.as_deref(), Some("400.00"));
    assert_eq!(charity.delta, None);

    // Optional lines that are zero in both years (e.g. dividends l3b, QBI l13a) are omitted
    assert!(cmp_enc.lines.iter().all(|l| l.id != "us.f1040.l3b"));
    assert!(cmp_enc.lines.iter().all(|l| l.id != "us.f1040.l13a"));

    // Verify exact Money math on summary refund/owed and CA state summary
    let prior_fed_tax = prior.graph().get_value("us.f1040.l24").as_money().unwrap();
    let current_fed_tax = current
        .graph()
        .get_value("us.f1040.l24")
        .as_money()
        .unwrap();
    let total_tax = find_line(&cmp_enc.lines, "us.f1040.l24");
    assert_eq!(total_tax.category, YoyCategory::TaxAndCredits);
    assert_eq!(
        total_tax.delta.as_deref(),
        Some((current_fed_tax - prior_fed_tax).to_string().as_str())
    );

    let fed_ro = find_line(&cmp_enc.lines, "us.summary.refund_or_owed");
    assert_eq!(fed_ro.category, YoyCategory::Payments);
    assert!(fed_ro.prior_value.is_some());
    assert!(fed_ro.current_value.is_some());
    assert!(fed_ro.delta.is_some());

    // CA state summary lines
    let ca_agi = find_line(&cmp_enc.lines, "ca.summary.agi");
    assert_eq!(ca_agi.category, YoyCategory::State);
    assert_eq!(ca_agi.label, "California AGI");
    assert_eq!(ca_agi.prior_value.as_deref(), Some("77500.00"));
    assert_eq!(ca_agi.current_value.as_deref(), Some("96200.00"));
    assert_eq!(ca_agi.delta.as_deref(), Some("18700.00"));

    let ca_tax = find_line(&cmp_enc.lines, "ca.summary.total_tax");
    assert_eq!(ca_tax.category, YoyCategory::State);
    assert_eq!(ca_tax.label, "California Total Tax");
    assert!(ca_tax.delta.is_some());

    let ca_ro = find_line(&cmp_enc.lines, "ca.summary.refund_or_owed");
    assert_eq!(ca_ro.category, YoyCategory::State);
    assert_eq!(ca_ro.label, "California Refund / (Owed)");
    assert!(ca_ro.delta.is_some());
}

#[test]
fn yoy_empty_sessions_still_include_core_zero_lines() {
    let mut prior = Session::new();
    prior
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    let mut current = Session::new();
    current
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();

    let cmp = compare_sessions(&prior, &current).unwrap();
    for core_id in [
        "us.f1040.l1a",
        "us.f1040.l11b",
        "us.f1040.l15",
        "us.f1040.l24",
        "us.f1040.l25d",
        "us.summary.refund_or_owed",
    ] {
        let line = find_line(&cmp.lines, core_id);
        assert_eq!(line.prior_value.as_deref(), Some("0.00"));
        assert_eq!(line.current_value.as_deref(), Some("0.00"));
        assert_eq!(line.delta.as_deref(), Some("0.00"));
    }
    for ded_id in ["us.f1040.l12e", "us.f1040.l14"] {
        let line = find_line(&cmp.lines, ded_id);
        assert_eq!(line.prior_value.as_deref(), Some("15750.00"));
        assert_eq!(line.current_value.as_deref(), Some("16100.00"));
        assert_eq!(line.delta.as_deref(), Some("350.00"));
    }
}

fn draw_text_8pt(ops: &mut Vec<Operation>, x: f32, y: f32, text: &str) {
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new(
        "Tf",
        vec![Object::Name(b"F1".to_vec()), Object::Integer(8)],
    ));
    ops.push(Operation::new(
        "Tm",
        vec![
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(1),
            Object::Real(x),
            Object::Real(y),
        ],
    ));
    ops.push(Operation::new(
        "Tj",
        vec![Object::string_literal(text.as_bytes().to_vec())],
    ));
    ops.push(Operation::new("ET", vec![]));
}

struct SyntheticPriorPdfSpec<'a> {
    wages: &'a str,
    cap_gain_loss_l7a: &'a str,
    agi_l11a: &'a str,
    agi_l11b: &'a str,
    deductions_l14: &'a str,
    taxable_income_l15: &'a str,
    total_tax_l24: &'a str,
    withholding_l25d: &'a str,
    overpaid_l34: &'a str,
    schd_l7: &'a str,
    schd_l15: &'a str,
    schd_l16: &'a str,
    schd_l21: &'a str,
}

fn build_2024_f1040_and_schd_pdf(spec: &SyntheticPriorPdfSpec<'_>) -> Vec<u8> {
    // Form 1040 Page 1 (2024 IRS layout: Lines 11–15 sit on Page 1) with synthetic PII that must NEVER be retained
    let mut p1 = Vec::new();
    draw_text_8pt(
        &mut p1,
        36.0,
        760.0,
        "Form 1040 Individual Income Tax Return",
    );
    draw_text_8pt(&mut p1, 36.0, 740.0, "OMB No. 1545-0074 2024");
    draw_text_8pt(&mut p1, 430.0, 10.0, "Form 1040 (2024)");
    draw_text_8pt(&mut p1, 40.0, 688.0, "Jordan Synthetic");
    draw_text_8pt(&mut p1, 475.0, 688.0, "900-00-0000"); // pii-ok: synthetic test SSN
    draw_text_8pt(&mut p1, 40.0, 640.0, "742 Evergreen Terrace");
    draw_text_8pt(&mut p1, 510.0, 356.0, spec.wages); // us.f1040.l1a (2024)
    draw_text_8pt(&mut p1, 510.0, 165.0, spec.cap_gain_loss_l7a); // us.f1040.l7a (2024)
    draw_text_8pt(&mut p1, 510.0, 116.0, spec.agi_l11a); // us.f1040.l11a (2024)
    draw_text_8pt(&mut p1, 510.0, 80.0, spec.deductions_l14); // us.f1040.l14 (2024)
    draw_text_8pt(&mut p1, 510.0, 68.0, spec.taxable_income_l15); // us.f1040.l15 (2024)

    // Form 1040 Page 2 (2024 IRS layout: starts at Line 16; optional l11b kept empty on genuine 2024)
    let mut p2 = Vec::new();
    draw_text_8pt(
        &mut p2,
        36.0,
        760.0,
        "Form 1040 (2024) Page 2 Amount from line 11 Total Tax",
    );
    draw_text_8pt(&mut p2, 430.0, 10.0, "Form 1040 (2024)");
    if !spec.agi_l11b.is_empty() {
        draw_text_8pt(&mut p2, 510.0, 747.0, spec.agi_l11b);
    }
    draw_text_8pt(&mut p2, 510.0, 650.0, spec.total_tax_l24); // us.f1040.l24 (2024)
    draw_text_8pt(&mut p2, 510.0, 590.0, spec.withholding_l25d); // us.f1040.l25d (2024)
    if !spec.overpaid_l34.is_empty() {
        draw_text_8pt(&mut p2, 510.0, 482.0, spec.overpaid_l34); // us.f1040.l34 (2024)
    }

    // Schedule D Page 1 (2024 IRS layout: Line 15 sits 12pt higher than 2025)
    let mut p3 = Vec::new();
    draw_text_8pt(
        &mut p3,
        36.0,
        760.0,
        "Schedule D (Form 1040) Capital Gains and Losses",
    );
    draw_text_8pt(&mut p3, 36.0, 740.0, "OMB No. 1545-0074 2024");
    draw_text_8pt(&mut p3, 430.0, 10.0, "Schedule D (Form 1040) 2024");
    draw_text_8pt(&mut p3, 510.0, 363.0, spec.schd_l7); // us.schd.l7 (2024)
    draw_text_8pt(&mut p3, 510.0, 63.0, spec.schd_l15); // us.schd.l15 (2024)

    // Schedule D Page 2 (2024)
    let mut p4 = Vec::new();
    draw_text_8pt(
        &mut p4,
        36.0,
        760.0,
        "Schedule D (Form 1040) 2024 Page 2 Part III Combine lines 7 and 15",
    );
    draw_text_8pt(&mut p4, 430.0, 10.0, "Schedule D (Form 1040) 2024");
    draw_text_8pt(&mut p4, 496.0, 699.0, spec.schd_l16); // us.schd.l16
    draw_text_8pt(&mut p4, 496.0, 363.0, spec.schd_l21); // us.schd.l21

    build_pdf_from_pages(vec![(p1, vec![]), (p2, vec![]), (p3, vec![]), (p4, vec![])])
}

#[test]
fn prior_year_pdf_extracts_2024_carryovers_preserves_negative_ti_and_strips_pii() {
    // 1. Standard positive taxable income case: ST -$4,000 + LT -$8,000 = -$12,000, -$3,000 allowed -> $1,000 ST + $8,000 LT carryover
    let pdf_bytes = build_2024_f1040_and_schd_pdf(&SyntheticPriorPdfSpec {
        wages: "$85,000",
        cap_gain_loss_l7a: "-3,000",
        agi_l11a: "82,000",
        agi_l11b: "82,000",
        deductions_l14: "14,600",
        taxable_income_l15: "67,400",
        total_tax_l24: "9,200",
        withholding_l25d: "10,500",
        overpaid_l34: "1,300",
        schd_l7: "-4,000",
        schd_l15: "-8,000",
        schd_l16: "-12,000",
        schd_l21: "3,000",
    });

    let pdf_path = temp_file("prior-2024.pdf");
    std::fs::write(&pdf_path, &pdf_bytes).unwrap();
    let bundle = extract_carryovers_from_file(&pdf_path, None).unwrap();
    let _ = std::fs::remove_file(&pdf_path);

    assert_eq!(bundle.source_tax_year, 2024);
    let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
    assert_eq!(cap.taxable_income, Money::from_dollars(67_400));
    assert_eq!(cap.schd_l7, Money::from_dollars(-4_000));
    assert_eq!(cap.schd_l15, Money::from_dollars(-8_000));
    assert_eq!(cap.schd_l16, Money::from_dollars(-12_000));
    assert_eq!(cap.schd_l21, Money::from_dollars(-3_000));
    assert_eq!(cap.short_term_carryover, Money::from_dollars(1_000));
    assert_eq!(cap.long_term_carryover, Money::from_dollars(8_000));
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.taxable_income"),
        Some(&Value::Money(Money::from_dollars(67_400)))
    );
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.schd_l7"),
        Some(&Value::Money(Money::from_dollars(-4_000)))
    );
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.schd_l15"),
        Some(&Value::Money(Money::from_dollars(-8_000)))
    );
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.schd_l16"),
        Some(&Value::Money(Money::from_dollars(-12_000)))
    );
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.schd_l21"),
        Some(&Value::Money(Money::from_dollars(-3_000)))
    );

    // Zero PII retained in serialized bundle
    let json = serde_json::to_string(&bundle).unwrap();
    assert!(!json.contains("Jordan Synthetic"));
    assert!(!json.contains("900-00-0000")); // pii-ok: negative assertion for synthetic test SSN
    assert!(!json.contains("742 Evergreen"));

    // 2. Negative pre-floor taxable income preserved: AGI $2,000 - Deductions $14,600 = -$12,600
    //    Line 15 on the printed return is $0, so using AGI - Line 14 preserves full $8,000 carryover!
    let neg_ti_pdf = build_2024_f1040_and_schd_pdf(&SyntheticPriorPdfSpec {
        wages: "5,000",
        cap_gain_loss_l7a: "-3,000",
        agi_l11a: "2,000",
        agi_l11b: "2,000",
        deductions_l14: "14,600",
        taxable_income_l15: "0",
        total_tax_l24: "0",
        withholding_l25d: "500",
        overpaid_l34: "500",
        schd_l7: "-2,000",
        schd_l15: "-6,000",
        schd_l16: "-8,000",
        schd_l21: "(3,000)",
    });
    let neg_bundle = extract_carryovers_from_pdf_bytes(&neg_ti_pdf).unwrap();
    let neg_cap = neg_bundle.capital_loss.as_ref().unwrap();
    assert_eq!(neg_cap.taxable_income, Money::from_dollars(-12_600));
    assert_eq!(neg_cap.short_term_carryover, Money::from_dollars(2_000));
    assert_eq!(neg_cap.long_term_carryover, Money::from_dollars(6_000));
    assert!(neg_bundle.warnings.is_empty());

    // 3. Unrecognized PDF returns ImportError::Pdf
    let mut unrecognized_ops = Vec::new();
    draw_text_8pt(&mut unrecognized_ops, 50.0, 700.0, "Random Bank Statement");
    let unrecognized_pdf = build_pdf_from_pages(vec![(unrecognized_ops, vec![])]);
    let err = extract_carryovers_from_pdf_bytes(&unrecognized_pdf).unwrap_err();
    assert!(matches!(err, ImportError::Pdf(_)));
}

#[test]
fn prior_year_2024_anchored_shifted_pdf_extracts_exact_carryover_without_warnings() {
    // Shift every row vertically by +10pt from standard 2024 coordinates to prove printed
    // box-number anchor extraction handles commercial software print offsets cleanly.
    let dy = 10.0_f32;

    let mut p1 = Vec::new();
    draw_text_8pt(
        &mut p1,
        36.0,
        760.0,
        "Form 1040 Individual Income Tax Return",
    );
    draw_text_8pt(&mut p1, 36.0, 740.0, "OMB No. 1545-0074 2024");
    draw_text_8pt(&mut p1, 430.0, 10.0, "Form 1040 (2024)");
    draw_text_8pt(&mut p1, 40.0, 688.0, "Alex Anchored");
    draw_text_8pt(&mut p1, 475.0, 688.0, "900-00-0001"); // pii-ok: synthetic test SSN
    for (label, y, amt) in [
        ("1a", 356.0 + dy, "120,000"),
        ("7", 165.0 + dy, "-3,000"),
        ("11", 116.0 + dy, "117,000"),
        ("12", 104.0 + dy, "29,200"),
        ("14", 80.0 + dy, "29,200"),
        ("15", 68.0 + dy, "87,800"),
    ] {
        draw_text_8pt(&mut p1, 489.0, y, label);
        draw_text_8pt(&mut p1, 524.0, y, amt);
    }

    let mut p2 = Vec::new();
    draw_text_8pt(
        &mut p2,
        36.0,
        760.0,
        "Form 1040 (2024) Page 2 Amount from line 11 Total Tax",
    );
    draw_text_8pt(&mut p2, 430.0, 10.0, "Form 1040 (2024)");
    for (label, y, amt) in [
        ("16", 745.0 + dy, "10,000"),
        ("24", 650.0 + dy, "10,000"),
        ("25d", 590.0 + dy, "11,500"),
        ("33", 494.0 + dy, "11,500"),
    ] {
        draw_text_8pt(&mut p2, 489.0, y, label);
        draw_text_8pt(&mut p2, 524.0, y, amt);
    }

    let mut p3 = Vec::new();
    draw_text_8pt(
        &mut p3,
        36.0,
        760.0,
        "Schedule D (Form 1040) Capital Gains and Losses",
    );
    draw_text_8pt(&mut p3, 36.0, 740.0, "OMB No. 1545-0074 2024");
    draw_text_8pt(&mut p3, 430.0, 10.0, "Schedule D (Form 1040) 2024");
    draw_text_8pt(&mut p3, 490.0, 363.0 + dy, "7");
    draw_text_8pt(&mut p3, 528.0, 363.0 + dy, "-50");
    draw_text_8pt(&mut p3, 489.0, 63.0 + dy, "15");
    draw_text_8pt(&mut p3, 528.0, 63.0 + dy, "-9,950");

    let mut p4 = Vec::new();
    draw_text_8pt(
        &mut p4,
        36.0,
        760.0,
        "Schedule D (Form 1040) 2024 Page 2 Part III Combine lines 7 and 15",
    );
    draw_text_8pt(&mut p4, 430.0, 10.0, "Schedule D (Form 1040) 2024");
    draw_text_8pt(&mut p4, 474.0, 699.0 + dy, "16");
    draw_text_8pt(&mut p4, 528.0, 699.0 + dy, "-10,000");
    // Line 21 has preprinted parentheses on the form, so magnitude prints positively.
    draw_text_8pt(&mut p4, 474.0, 363.0 + dy, "21");
    draw_text_8pt(&mut p4, 528.0, 363.0 + dy, "3,000");

    let pdf_bytes =
        build_pdf_from_pages(vec![(p1, vec![]), (p2, vec![]), (p3, vec![]), (p4, vec![])]);
    let bundle = extract_carryovers_from_pdf_bytes(&pdf_bytes).unwrap();

    assert_eq!(bundle.source_tax_year, 2024);
    assert!(
        bundle.warnings.is_empty(),
        "unexpected warnings: {:?}",
        bundle.warnings
    );
    let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
    assert_eq!(cap.taxable_income, Money::from_dollars(87_800));
    assert_eq!(cap.schd_l7, Money::from_dollars(-50));
    assert_eq!(cap.schd_l15, Money::from_dollars(-9_950));
    assert_eq!(cap.schd_l16, Money::from_dollars(-10_000));
    assert_eq!(cap.schd_l21, Money::from_dollars(-3_000));
    assert_eq!(cap.short_term_carryover, Money::ZERO);
    assert_eq!(cap.long_term_carryover, Money::from_dollars(7_000));

    let json = serde_json::to_string(&bundle).unwrap();
    assert!(!json.contains("Alex Anchored"));
    assert!(!json.contains("900-00-0001")); // pii-ok: negative assertion
}

#[test]
fn prior_year_2025_pdf_carryover_uses_2025_layout_coordinates() {
    let mut p1 = Vec::new();
    draw_text_8pt(
        &mut p1,
        36.0,
        760.0,
        "Form 1040 Individual Income Tax Return",
    );
    draw_text_8pt(&mut p1, 36.0, 740.0, "OMB No. 1545-0074 2025");
    draw_text_8pt(&mut p1, 430.0, 10.0, "Form 1040 (2025)");
    draw_text_8pt(&mut p1, 510.0, 333.0, "90,000"); // us.f1040.l1a
    draw_text_8pt(&mut p1, 510.0, 93.0, "-3,000"); // us.f1040.l7a
    draw_text_8pt(&mut p1, 510.0, 33.0, "87,000"); // us.f1040.l11a

    let mut p2 = Vec::new();
    draw_text_8pt(
        &mut p2,
        36.0,
        760.0,
        "Form 1040 (2025) Page 2 Amount from line 11a Total Tax",
    );
    draw_text_8pt(&mut p2, 430.0, 10.0, "Form 1040 (2025)");
    draw_text_8pt(&mut p2, 510.0, 747.0, "87,000"); // us.f1040.l11b (2025)
    draw_text_8pt(&mut p2, 510.0, 651.0, "15,750"); // us.f1040.l14 (2025)
    draw_text_8pt(&mut p2, 510.0, 639.0, "71,250"); // us.f1040.l15 (2025)

    let mut p3 = Vec::new();
    draw_text_8pt(
        &mut p3,
        36.0,
        760.0,
        "Schedule D (Form 1040) Capital Gains and Losses",
    );
    draw_text_8pt(&mut p3, 36.0, 740.0, "OMB No. 1545-0074 2025");
    draw_text_8pt(&mut p3, 430.0, 10.0, "Schedule D (Form 1040) 2025");
    draw_text_8pt(&mut p3, 510.0, 363.0, "-1,000"); // us.schd.l7 (2025)
    draw_text_8pt(&mut p3, 510.0, 51.0, "-7,000"); // us.schd.l15 (2025)

    let mut p4 = Vec::new();
    draw_text_8pt(
        &mut p4,
        36.0,
        760.0,
        "Schedule D (Form 1040) 2025 Page 2 Part III Combine lines 7 and 15",
    );
    draw_text_8pt(&mut p4, 430.0, 10.0, "Schedule D (Form 1040) 2025");
    draw_text_8pt(&mut p4, 496.0, 699.0, "-8,000"); // us.schd.l16
    draw_text_8pt(&mut p4, 496.0, 363.0, "3,000"); // us.schd.l21

    let pdf_bytes =
        build_pdf_from_pages(vec![(p1, vec![]), (p2, vec![]), (p3, vec![]), (p4, vec![])]);
    let bundle = extract_carryovers_from_pdf_bytes(&pdf_bytes).unwrap();
    assert_eq!(bundle.source_tax_year, 2025);
    assert!(
        bundle.warnings.is_empty(),
        "unexpected warnings: {:?}",
        bundle.warnings
    );
    let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
    assert_eq!(cap.taxable_income, Money::from_dollars(71_250));
    assert_eq!(cap.short_term_carryover, Money::ZERO);
    assert_eq!(cap.long_term_carryover, Money::from_dollars(5_000));
}

#[test]
fn prior_year_pdf_warns_and_uses_positive_l15_when_agi_minus_deductions_mismatches() {
    let mismatched_pdf = build_2024_f1040_and_schd_pdf(&SyntheticPriorPdfSpec {
        wages: "$80,000",
        cap_gain_loss_l7a: "-3,000",
        agi_l11a: "15,000",
        agi_l11b: "",
        deductions_l14: "30,000", // intentionally inconsistent -> computed TI = -15,000
        taxable_income_l15: "50,000",
        total_tax_l24: "6,000",
        withholding_l25d: "7,000",
        overpaid_l34: "1,000",
        schd_l7: "-1,000",
        schd_l15: "-8,000",
        schd_l16: "-9,000",
        schd_l21: "3,000",
    });

    let bundle = extract_carryovers_from_pdf_bytes(&mismatched_pdf).unwrap();
    let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
    assert_eq!(cap.taxable_income, Money::from_dollars(50_000));
    assert_eq!(cap.short_term_carryover, Money::ZERO);
    assert_eq!(cap.long_term_carryover, Money::from_dollars(6_000));
    assert!(
        bundle
            .warnings
            .iter()
            .any(|w| w.message.contains("does not match Line 15")),
        "expected TI mismatch warning, got {:?}",
        bundle.warnings
    );
}

#[test]
fn yoy_comparison_from_2024_flattened_pdf_computes_exact_federal_deltas() {
    // 2024 Form 1040 PDF with AGI only on Page 1 (l11a) to verify l11a -> l11b fallback
    let prior_pdf = build_2024_f1040_and_schd_pdf(&SyntheticPriorPdfSpec {
        wages: "$80,000.00",
        cap_gain_loss_l7a: "-3,000",
        agi_l11a: "77,000",
        agi_l11b: "",
        deductions_l14: "14,600",
        taxable_income_l15: "62,400",
        total_tax_l24: "8,900",
        withholding_l25d: "10,200",
        overpaid_l34: "1,300",
        schd_l7: "-4,000",
        schd_l15: "0",
        schd_l16: "-4,000",
        schd_l21: "3,000",
    });
    let pdf_path = temp_file("prior-yoy-2024.pdf");
    std::fs::write(&pdf_path, &prior_pdf).unwrap();

    let mut current = Session::new();
    current
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
    setup_base_facts(&mut current);
    current
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "95000.00".into()),
                ("2".into(), "13500.00".into()),
            ]),
        })
        .unwrap();

    let cmp = compare_with_prior_file(&pdf_path, None, &current).unwrap();
    let _ = std::fs::remove_file(&pdf_path);

    assert_eq!(cmp.prior_tax_year, 2024);
    assert_eq!(cmp.current_tax_year, 2026);
    assert!(cmp.lines.iter().all(|l| l.category != YoyCategory::State));

    let wages = find_line(&cmp.lines, "us.f1040.l1a");
    assert_eq!(wages.prior_value.as_deref(), Some("80000.00"));
    assert_eq!(wages.current_value.as_deref(), Some("95000.00"));
    assert_eq!(wages.delta.as_deref(), Some("15000.00"));

    let agi = find_line(&cmp.lines, "us.f1040.l11b");
    assert_eq!(agi.prior_value.as_deref(), Some("77000.00"));
    assert_eq!(agi.current_value.as_deref(), Some("95000.00"));
    assert_eq!(agi.delta.as_deref(), Some("18000.00"));

    let cap_loss = find_line(&cmp.lines, "us.f1040.l7a");
    assert_eq!(cap_loss.prior_value.as_deref(), Some("-3000.00"));
    assert_eq!(cap_loss.current_value.as_deref(), Some("0.00"));
    assert_eq!(cap_loss.delta.as_deref(), Some("3000.00"));

    let fed_ro = find_line(&cmp.lines, "us.summary.refund_or_owed");
    assert_eq!(fed_ro.prior_value.as_deref(), Some("1300.00"));
    assert!(fed_ro.delta.is_some());
}

#[test]
fn extracts_1098_1099g_1099sa_and_ssa1099_pdfs_and_strips_pii() {
    // Page 1: Form 1098 Mortgage Interest with SSN
    let mut ops_1098 = Vec::new();
    draw_text(
        &mut ops_1098,
        50.0,
        740.0,
        "Form 1098 Mortgage Interest Statement",
    );
    draw_text(&mut ops_1098, 50.0, 710.0, "BORROWER SSN 900-12-3456"); // pii-ok: synthetic SSN
    draw_text(
        &mut ops_1098,
        50.0,
        680.0,
        "1 Mortgage interest received $18,000.00",
    );
    draw_text(
        &mut ops_1098,
        50.0,
        650.0,
        "2 Outstanding mortgage principal $450,000.00",
    );
    draw_text(
        &mut ops_1098,
        50.0,
        620.0,
        "6 Points paid on purchase $1,200.00",
    );

    // Page 2: Form 1099-G
    let mut ops_1099g = Vec::new();
    draw_text(
        &mut ops_1099g,
        50.0,
        740.0,
        "Form 1099-G Certain Government Payments",
    );
    draw_text(
        &mut ops_1099g,
        50.0,
        710.0,
        "1 Unemployment compensation $4,200.00",
    );
    draw_text(
        &mut ops_1099g,
        50.0,
        680.0,
        "4 Federal income tax withheld $420.00",
    );

    // Page 3: Form 1099-SA
    let mut ops_1099sa = Vec::new();
    draw_text(
        &mut ops_1099sa,
        50.0,
        740.0,
        "Form 1099-SA Distributions From an HSA",
    );
    draw_text(
        &mut ops_1099sa,
        50.0,
        710.0,
        "1 Gross distribution $1,500.00",
    );
    draw_text(&mut ops_1099sa, 50.0, 680.0, "3 Distribution code 1");

    // Page 4: Form SSA-1099
    let mut ops_ssa = Vec::new();
    draw_text(
        &mut ops_ssa,
        50.0,
        740.0,
        "Form SSA-1099 Social Security Benefit Statement",
    );
    draw_text(&mut ops_ssa, 50.0, 710.0, "Box 5 Net Benefits $24,000.00");
    draw_text(
        &mut ops_ssa,
        50.0,
        680.0,
        "Box 6 Voluntary Federal Income Tax Withheld $1,200.00",
    );

    let pdf = build_pdf_from_pages(vec![
        (ops_1098, vec![]),
        (ops_1099g, vec![]),
        (ops_1099sa, vec![]),
        (ops_ssa, vec![]),
    ]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    assert_eq!(res.documents.len(), 4);
    assert_eq!(res.documents[0].kind, "1098");
    assert_eq!(res.documents[0].boxes["1"], "18000.00");
    assert_eq!(res.documents[0].boxes["2"], "450000.00");
    assert_eq!(res.documents[0].boxes["6"], "1200.00");
    assert_eq!(res.documents[1].kind, "1099-g");
    assert_eq!(res.documents[1].boxes["1"], "4200.00");
    assert_eq!(res.documents[1].boxes["4"], "420.00");
    assert_eq!(res.documents[2].kind, "1099-sa");
    assert_eq!(res.documents[2].boxes["1"], "1500.00");
    assert_eq!(res.documents[2].boxes["3"], "1");
    assert_eq!(res.documents[3].kind, "ssa-1099");
    assert_eq!(res.documents[3].boxes["5"], "24000.00");
    assert_eq!(res.documents[3].boxes["6"], "1200.00");
    assert!(
        res.warnings
            .iter()
            .any(|w| w.kind == WarningKind::PiiColumnStripped),
        "expected PiiColumnStripped warning when SSN present"
    );
    let json = serde_json::to_string(&res.documents).unwrap();
    assert!(!json.contains("900-12-3456")); // pii-ok: synthetic SSN check
}

#[test]
fn extracts_transferred_pair_of_1098_pdfs_with_dates() {
    let mut ops_old = Vec::new();
    draw_text(
        &mut ops_old,
        50.0,
        740.0,
        "Form 1098 Mortgage Interest Statement",
    );
    draw_text(
        &mut ops_old,
        50.0,
        680.0,
        "1 Mortgage interest received $7,500.00",
    );
    draw_text(
        &mut ops_old,
        50.0,
        650.0,
        "2 Outstanding mortgage principal $628,000.00",
    );
    draw_text(
        &mut ops_old,
        50.0,
        620.0,
        "3 Mortgage origination date 07/01/20",
    );

    let mut ops_new = Vec::new();
    draw_text(
        &mut ops_new,
        50.0,
        740.0,
        "Form 1098 Mortgage Interest Statement",
    );
    draw_text(
        &mut ops_new,
        50.0,
        680.0,
        "1 Mortgage interest received $10,200.00",
    );
    draw_text(
        &mut ops_new,
        50.0,
        650.0,
        "2 Outstanding mortgage principal $621,000.00",
    );
    draw_text(
        &mut ops_new,
        50.0,
        620.0,
        "3 Mortgage origination date 07/01/2020",
    );
    draw_text(
        &mut ops_new,
        50.0,
        590.0,
        "11 Mortgage acquisition date 06/01/2025",
    );

    let pdf = build_pdf_from_pages(vec![(ops_old, vec![]), (ops_new, vec![])]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    assert_eq!(res.documents.len(), 2);
    assert_eq!(res.documents[0].kind, "1098");
    assert_eq!(res.documents[0].boxes["1"], "7500.00");
    assert_eq!(res.documents[0].boxes["2"], "628000.00");
    assert_eq!(
        res.documents[0].boxes.get("3").map(String::as_str),
        Some("2020-07-01")
    );
    assert!(!res.documents[0].boxes.contains_key("11"));
    assert_eq!(res.documents[1].kind, "1098");
    assert_eq!(res.documents[1].boxes["1"], "10200.00");
    assert_eq!(res.documents[1].boxes["2"], "621000.00");
    assert_eq!(
        res.documents[1].boxes.get("3").map(String::as_str),
        Some("2020-07-01"),
        "docs={:?}",
        res.documents
    );
    assert_eq!(
        res.documents[1].boxes.get("11").map(String::as_str),
        Some("2025-06-01"),
        "docs={:?}",
        res.documents
    );
}

#[test]
fn scans_synthetic_5498sa_pdf_boxes_and_defaults_hsa() {
    let mut ops = Vec::new();
    draw_text(&mut ops, 50.0, 740.0, "Form 5498-SA");
    draw_text(
        &mut ops,
        50.0,
        710.0,
        "HSA, Archer MSA, or Medicare Advantage MSA Information",
    );
    draw_text(
        &mut ops,
        50.0,
        680.0,
        "1 Employee or self-employed person's Archer MSA contributions $ 0.00",
    );
    draw_text(
        &mut ops,
        50.0,
        650.0,
        "2 Total contributions made in 2025 $ 4,300.00",
    );
    draw_text(
        &mut ops,
        50.0,
        620.0,
        "3 Total HSA or Archer MSA contributions made in 2026 for 2025 $ 0.00",
    );
    draw_text(&mut ops, 50.0, 590.0, "4 Rollover contributions $ 0.00");
    draw_text(
        &mut ops,
        50.0,
        560.0,
        "5 Fair market value of HSA, Archer MSA, or MA MSA $ 12,500.00",
    );
    let pdf = build_pdf_from_pages(vec![(ops, vec![])]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    assert_eq!(res.documents.len(), 1);
    let doc = &res.documents[0];
    assert_eq!(doc.kind, "5498-sa");
    assert_eq!(doc.boxes.get("2").map(String::as_str), Some("4300.00"));
    assert_eq!(doc.boxes.get("5").map(String::as_str), Some("12500.00"));
    assert_eq!(doc.boxes.get("6.hsa").map(String::as_str), Some("true"));
    assert!(!doc.boxes.contains_key("1"));
    assert!(!doc.boxes.contains_key("3"));
    assert!(!doc.boxes.contains_key("4"));
}

#[test]
fn scans_consolidated_1099_single_page_into_div_int_and_misc_without_bleed() {
    let mut ops = Vec::new();
    // Cover/summary line mentioning multiple codes MUST be ignored by the section splitter.
    draw_text(
        &mut ops,
        50.0,
        760.0,
        "Consolidated Forms 1099-DIV, 1099-INT, and 1099-MISC Summary",
    );

    draw_text(
        &mut ops,
        50.0,
        710.0,
        "Form 1099-DIV Dividends and Distributions",
    );
    draw_text(
        &mut ops,
        50.0,
        685.0,
        "1a Total ordinary dividends $ 320.50",
    );
    draw_text(&mut ops, 50.0, 665.0, "1b Qualified dividends $ 210.25");
    draw_text(&mut ops, 50.0, 645.0, "5 Section 199A dividends $ 12.00");

    draw_text(&mut ops, 50.0, 560.0, "Form 1099-INT Interest Income");
    draw_text(&mut ops, 50.0, 535.0, "1 Interest income $ 145.75");
    draw_text(
        &mut ops,
        50.0,
        515.0,
        "3 Interest on U.S. Savings Bonds $ 40.00",
    );
    draw_text(&mut ops, 50.0, 495.0, "6 Foreign tax paid $ 5.25");

    draw_text(
        &mut ops,
        50.0,
        410.0,
        "Form 1099-MISC Miscellaneous Information",
    );
    draw_text(
        &mut ops,
        50.0,
        385.0,
        "8 Substitute payments in lieu of dividends or interest $ 18.40",
    );
    draw_text(&mut ops, 50.0, 365.0, "16 State tax withheld $ 0.00");

    let pdf = build_pdf_from_pages(vec![(ops, vec![])]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    assert_eq!(res.documents.len(), 3, "docs={:?}", res.documents);

    let d_div = &res.documents[0];
    assert_eq!(d_div.kind, "1099-div");
    assert_eq!(d_div.boxes.get("1a").map(String::as_str), Some("320.50"));
    assert_eq!(d_div.boxes.get("1b").map(String::as_str), Some("210.25"));
    assert_eq!(d_div.boxes.get("5").map(String::as_str), Some("12.00"));
    assert!(!d_div.boxes.contains_key("1"));

    let d_int = &res.documents[1];
    assert_eq!(d_int.kind, "1099-int");
    assert_eq!(d_int.boxes.get("1").map(String::as_str), Some("145.75"));
    assert_eq!(d_int.boxes.get("3").map(String::as_str), Some("40.00"));
    assert_eq!(d_int.boxes.get("6").map(String::as_str), Some("5.25"));
    assert!(!d_int.boxes.contains_key("1a"));

    let d_misc = &res.documents[2];
    assert_eq!(d_misc.kind, "1099-misc");
    assert_eq!(d_misc.boxes.get("8").map(String::as_str), Some("18.40"));
    assert!(!d_misc.boxes.contains_key("16"));
}

#[test]
fn scans_consolidated_1099_skips_all_zero_sections() {
    let mut ops = Vec::new();
    draw_text(
        &mut ops,
        50.0,
        710.0,
        "Form 1099-DIV Dividends and Distributions",
    );
    draw_text(&mut ops, 50.0, 685.0, "1a Total ordinary dividends $ 88.00");

    draw_text(&mut ops, 50.0, 560.0, "Form 1099-INT Interest Income");
    draw_text(&mut ops, 50.0, 535.0, "1 Interest income $ 19.50");

    draw_text(
        &mut ops,
        50.0,
        410.0,
        "Form 1099-MISC Miscellaneous Information",
    );
    draw_text(&mut ops, 50.0, 385.0, "3 Other income $ 0.00");
    draw_text(
        &mut ops,
        50.0,
        365.0,
        "8 Substitute payments in lieu of dividends or interest $ 0.00",
    );

    let pdf = build_pdf_from_pages(vec![(ops, vec![])]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    let kinds: Vec<&str> = res.documents.iter().map(|d| d.kind.as_str()).collect();
    assert_eq!(
        kinds,
        vec!["1099-div", "1099-int"],
        "docs={:?}",
        res.documents
    );
}

#[test]
fn scans_standalone_1099misc_box3_and_box8() {
    let mut ops = Vec::new();
    draw_text(&mut ops, 50.0, 740.0, "Form 1099-MISC");
    draw_text(&mut ops, 50.0, 710.0, "Miscellaneous Information");
    draw_text(&mut ops, 50.0, 680.0, "3 Other income $ 250.00");
    draw_text(
        &mut ops,
        50.0,
        650.0,
        "8 Substitute payments in lieu of dividends or interest $ 42.15",
    );
    draw_text(&mut ops, 50.0, 620.0, "16 State tax withheld $ 10.00");

    let pdf = build_pdf_from_pages(vec![(ops, vec![])]);
    let res = extract_tax_documents_from_pdf_bytes(&pdf).unwrap();
    assert_eq!(res.documents.len(), 1);
    let doc = &res.documents[0];
    assert_eq!(doc.kind, "1099-misc");
    assert_eq!(doc.boxes.get("3").map(String::as_str), Some("250.00"));
    assert_eq!(doc.boxes.get("8").map(String::as_str), Some("42.15"));
    assert_eq!(doc.boxes.get("16").map(String::as_str), Some("10.00"));
}
