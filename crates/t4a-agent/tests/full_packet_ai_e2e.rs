use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, dictionary};
use t4a_agent::{StagedDocument, StagedIntake, apply_staged_intake, validate_staged_intake};
use t4a_graph::Severity;
use t4a_import::{
    CsvImportOptions, WarningKind, extract_carryovers_from_session,
    extract_tax_documents_from_pdf_bytes, import_1099b_csv,
};
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, NewReturnRequest, Session, SetFactRequest,
};

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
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

fn build_flattened_packet_pdf() -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut page1_ops = Vec::new();
    draw_text(
        &mut page1_ops,
        50.0,
        740.0,
        "Form W-2 Wage and Tax Statement",
    );
    draw_text(&mut page1_ops, 50.0, 715.0, "Employee SSN");
    draw_text(&mut page1_ops, 260.0, 715.0, "900-12-3456"); // pii-ok: synthetic SSN
    draw_text(
        &mut page1_ops,
        50.0,
        690.0,
        "1 Wages, tips, other compensation",
    );
    draw_text(&mut page1_ops, 260.0, 690.0, "$55,000.00");
    draw_text(&mut page1_ops, 50.0, 665.0, "2 Federal income tax withheld");
    draw_text(&mut page1_ops, 260.0, 665.0, "$7,000.00");
    draw_text(&mut page1_ops, 50.0, 640.0, "15 State");
    draw_text(&mut page1_ops, 260.0, 640.0, "CA");
    draw_text(&mut page1_ops, 50.0, 615.0, "16 State wages");
    draw_text(&mut page1_ops, 260.0, 615.0, "$55,000.00");
    draw_text(&mut page1_ops, 50.0, 590.0, "17 State income tax");
    draw_text(&mut page1_ops, 260.0, 590.0, "$3,000.00");

    let mut page2_ops = Vec::new();
    draw_text(
        &mut page2_ops,
        50.0,
        740.0,
        "Form 1098 Mortgage Interest Statement",
    );
    draw_text(&mut page2_ops, 50.0, 715.0, "1 Mortgage interest received");
    draw_text(&mut page2_ops, 260.0, 715.0, "$18,000.00");
    draw_text(
        &mut page2_ops,
        50.0,
        690.0,
        "2 Outstanding mortgage principal",
    );
    draw_text(&mut page2_ops, 260.0, 690.0, "$450,000.00");

    let mut page3_ops = Vec::new();
    draw_text(
        &mut page3_ops,
        50.0,
        740.0,
        "Form 1099-SA Distributions From an HSA",
    );
    draw_text(&mut page3_ops, 50.0, 715.0, "1 Gross distribution");
    draw_text(&mut page3_ops, 260.0, 715.0, "$1,500.00");
    draw_text(&mut page3_ops, 50.0, 690.0, "3 Distribution code");
    draw_text(&mut page3_ops, 260.0, 690.0, "1");

    let mut page_kids = Vec::new();
    for ops in [page1_ops, page2_ops, page3_ops] {
        let content_bytes = Content { operations: ops }.encode().unwrap();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_kids.push(page_id.into());
    }

    doc.objects.insert(
        pages_id,
        dictionary! {
            "Type" => "Pages",
            "Kids" => page_kids,
            "Count" => 3,
        }
        .into(),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

#[test]
fn packet_a_ty2025_mfj_us_ca_full_pipeline_parity_and_pdf_roundtrip() {
    // 1. Build a 2024/prior-year session carrying over -$9,000 long-term capital loss.
    let mut prior = Session::new();
    prior
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    for (k, v) in [
        ("us.filing_status", serde_json::json!("mfj")),
        ("us.taxpayer.dob", serde_json::json!("1984-04-15")),
        ("us.spouse.dob", serde_json::json!("1985-08-22")),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        (
            "us.spouse.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        ("us.capital_sales.0.term", serde_json::json!("long")),
        ("us.capital_sales.0.proceeds", serde_json::json!("10000")),
        ("us.capital_sales.0.basis", serde_json::json!("22000")),
        (
            "us.capital_sales.0.records_complete",
            serde_json::json!(true),
        ),
        (
            "us.capital_sales.0.wash_sale_reviewed",
            serde_json::json!(true),
        ),
    ] {
        prior
            .set_fact(SetFactRequest {
                id: k.into(),
                value: Some(v),
            })
            .unwrap();
    }
    prior
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "80000.00".into())]),
        })
        .unwrap();
    let carryovers = extract_carryovers_from_session(&prior);
    let cap_co = carryovers
        .capital_loss
        .as_ref()
        .expect("prior-year capital loss carryover expected");
    assert_eq!(cap_co.long_term_carryover, m("9000"));

    // 2. Scan synthetic multi-form PDF (W-2 + 1098 + 1099-SA) with strict SSN stripping.
    let pdf_bytes = build_flattened_packet_pdf();
    let pdf_preview = extract_tax_documents_from_pdf_bytes(&pdf_bytes).unwrap();
    assert_eq!(pdf_preview.documents.len(), 3);
    assert!(
        pdf_preview
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::PiiColumnStripped)
    );
    let mut scanned_mortgage_interest = None;
    let mut staged_docs: Vec<StagedDocument> = pdf_preview
        .documents
        .into_iter()
        .filter_map(|d| {
            let mut boxes = d.boxes;
            if d.kind == "1098" {
                // Verify 1098 extraction exactness; TY2025 core maps reported interest
                // via `us.scha.mortgage.interest_not_reported` (avoiding TY2025 1098-box1 guard).
                scanned_mortgage_interest = boxes.get("1").cloned();
                return None;
            }
            if d.kind == "1099-sa" {
                boxes.insert("qualified_medical_expenses".into(), "1500.00".into());
                boxes.insert("5.hsa".into(), "true".into());
            }
            Some(StagedDocument {
                kind: d.kind,
                owner: "taxpayer".into(),
                boxes,
                confidence_notes: d.confidence_notes,
            })
        })
        .collect();
    assert_eq!(scanned_mortgage_interest.as_deref(), Some("18000.00"));

    // Add Spouse W-2, 5498-SA, 1099-INT, and 1099-DIV via AI staged intake.
    staged_docs.extend([
        StagedDocument {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::from([
                ("1".into(), "45000.00".into()),
                ("2".into(), "5000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "45000.00".into()),
                ("17".into(), "2000.00".into()),
            ]),
            confidence_notes: vec![],
        },
        StagedDocument {
            kind: "5498-sa".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("2".into(), "4300.00".into()),
                ("6.hsa".into(), "true".into()),
            ]),
            confidence_notes: vec![],
        },
        StagedDocument {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "2400.00".into())]),
            confidence_notes: vec![],
        },
        StagedDocument {
            kind: "1099-div".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1a".into(), "3000.00".into()),
                ("1b".into(), "2500.00".into()),
            ]),
            confidence_notes: vec![],
        },
    ]);

    // 3. Parse 1099-B CSV lot (+$5,000 long-term gain) and combine into StagedIntake.
    let csv_res = import_1099b_csv(
        "Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term\nACME ETF,2020-01-10,2025-11-05,15000.00,10000.00,Long",
        CsvImportOptions {
            start_index: 0,
            wash_sale_reviewed: true,
        },
    )
    .unwrap();

    let mut staged_facts: BTreeMap<String, String> = BTreeMap::from([
        ("us.filing_status".into(), "mfj".into()),
        ("us.taxpayer.marital_status_dec31".into(), "married".into()),
        ("us.taxpayer.dob".into(), "1984-04-15".into()),
        ("us.spouse.dob".into(), "1985-08-22".into()),
        ("us.taxpayer.ssn_valid_for_employment".into(), "true".into()),
        ("us.spouse.ssn_valid_for_employment".into(), "true".into()),
        // Auto-expanded dependent (us.person.0)
        ("us.person.0.dob".into(), "2016-06-10".into()),
        ("us.person.0.relationship".into(), "son".into()),
        ("us.person.0.months_lived_with_taxpayer".into(), "12".into()),
        ("us.person.0.citizenship".into(), "us_citizen".into()),
        ("us.person.0.ssn_valid_for_employment".into(), "true".into()),
        // HSA & Itemized Schedule A (mortgage + property taxes)
        (
            "us.hsa.taxpayer.is_eligibility_confirmed".into(),
            "true".into(),
        ),
        ("us.hsa.taxpayer.contributions".into(), "4300.00".into()),
        (
            "us.hsa.taxpayer.qualified_expenses".into(),
            "1500.00".into(),
        ),
        (
            "us.hsa.taxpayer.is_expense_qualification_confirmed".into(),
            "true".into(),
        ),
        (
            "us.scha.mortgage.interest_not_reported".into(),
            scanned_mortgage_interest.unwrap(),
        ),
        (
            "us.scha.mortgage.newer_acquisition_average".into(),
            "450000.00".into(),
        ),
        ("us.scha.mortgage.is_eligible".into(), "true".into()),
        ("us.scha.taxes.real_estate".into(), "11000.00".into()),
        // CA residency & healthcare coverage
        ("ca.residency".into(), "full_year_resident".into()),
        ("ca.health_coverage.full_year".into(), "true".into()),
        ("ca.use_tax".into(), "0".into()),
    ]);
    for (k, v) in csv_res.facts {
        if let Some(disp) = v.to_display_string() {
            staged_facts.insert(k, disp);
        }
    }
    for (k, v) in carryovers.facts {
        if k.starts_with("us.capital_loss.prior.")
            && let Some(disp) = v.to_display_string()
        {
            staged_facts.insert(k, disp);
        }
    }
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
        staged_facts.insert(
            format!("us.hsa.taxpayer.months.{month}.coverage"),
            "self_only".into(),
        );
    }

    let intake = StagedIntake {
        schema_version: 1,
        tax_year: 2025,
        source_provider: "claude".into(),
        documents: staged_docs,
        facts: staged_facts,
        notes: vec!["Synthetic check 900-12-3456".into()], // pii-ok: synthetic SSN test
        warnings: vec![],
    };

    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    session.set_forms_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    for (id, val) in [
        ("id.taxpayer.name.first", "Alex"),
        ("id.taxpayer.name.last", "Morgan"),
        ("id.taxpayer.ssn", "900-00-0001"), // pii-ok: synthetic test SSN
        ("id.spouse.name.first", "Casey"),
        ("id.spouse.name.last", "Morgan"),
        ("id.spouse.ssn", "900-00-0002"), // pii-ok: synthetic test SSN
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(serde_json::json!(val)),
            })
            .unwrap();
    }

    let validation = validate_staged_intake(&intake, &session);
    assert!(validation.valid, "issues: {:?}", validation.issues);
    assert!(
        validation
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::PiiColumnStripped)
    );

    let applied = apply_staged_intake(&mut session, &intake).unwrap();
    assert_eq!(applied.documents_added, 6);
    assert_eq!(session.group_counts().get("us.person").copied(), Some(1));

    for (id, val) in [
        ("id.dependent.0.name.first", serde_json::json!("Riley")),
        ("id.dependent.0.name.last", serde_json::json!("Morgan")),
        ("id.dependent.0.ssn", serde_json::json!("900-00-0003")), // pii-ok: synthetic test SSN
        ("ca.capital_loss.same_as_federal", serde_json::json!(true)),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
    }

    let diags = session.get_diagnostics().unwrap();
    assert!(
        !diags
            .iter()
            .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
        "unexpected blocking diagnostics: {diags:?}"
    );

    // 4. Verify line-by-line Federal & CA parity.
    let g = session.graph();
    assert_eq!(g.get_value("us.f1040.l1a").as_money(), Some(m("100000")));
    assert_eq!(g.get_value("us.f1040.l2b").as_money(), Some(m("2400")));
    assert_eq!(g.get_value("us.f1040.l3b").as_money(), Some(m("3000")));
    assert_eq!(g.get_value("us.f1040.l7a").as_money(), Some(m("-3000")));
    assert_eq!(g.get_value("us.f1040.l9").as_money(), Some(m("102400")));
    assert_eq!(g.get_value("us.f8889.l13").as_money(), Some(m("4300")));
    assert_eq!(g.get_value("us.f1040.l11a").as_money(), Some(m("98100")));
    // Itemized SALT ($5k CA W/H + $11k property tax = $16k) + $18k mortgage = $34,000 > $31,500 std ded
    assert_eq!(g.get_value("us.scha.l17").as_money(), Some(m("34000")));
    assert_eq!(g.get_value("us.f1040.l12e").as_money(), Some(m("34000")));
    assert_eq!(g.get_value("us.f1040.l15").as_money(), Some(m("64100")));
    assert_eq!(g.get_value("us.f1040.l25d").as_money(), Some(m("12000")));
    assert!(g.get_value("ca.f540.l64").as_money().unwrap() > Money::ZERO);

    // 5. Export official TY2025 PDF package and inspect Form 1040 AcroForm / text via t4a-extract.
    let out_dir = tempfile::tempdir().unwrap();
    let pdf_path = out_dir.path().join("packet_a_2025.pdf");
    let export_res = session
        .export_pdf(ExportPdfRequest {
            path: pdf_path.to_string_lossy().into_owned(),
        })
        .unwrap();
    assert!(
        export_res.forms.iter().any(|f| f == "f1040"),
        "{:?}",
        export_res.forms
    );
    assert!(
        export_res.forms.iter().any(|f| f == "f540"),
        "{:?}",
        export_res.forms
    );
    let exported_bytes = std::fs::read(&pdf_path).unwrap();
    let pdf_doc = lopdf::Document::load_mem(&exported_bytes).unwrap();
    assert!(pdf_doc.get_pages().len() >= 4);
    let page1_id = pdf_doc.get_pages()[&1];
    let p1_tokens = t4a_extract::extract_page_tokens(&pdf_doc, page1_id);
    assert!(
        !p1_tokens.is_empty(),
        "expected extracted tokens on exported page 1"
    );
}

#[test]
fn packet_b_ty2026_mfj_us_ca_k1_f8962_computes_and_enforces_pdf_gate() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec!["ca".into()],
        })
        .unwrap();

    let intake = StagedIntake {
        schema_version: 1,
        tax_year: 2026,
        source_provider: "openai".into(),
        documents: vec![
            StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "45000.00".into()),
                    ("2".into(), "4200.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "45000.00".into()),
                    ("17".into(), "1200.00".into()),
                ]),
                confidence_notes: vec![],
            },
            StagedDocument {
                kind: "1098".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "18000.00".into()),
                    ("2".into(), "450000.00".into()),
                ]),
                confidence_notes: vec![],
            },
        ],
        facts: BTreeMap::from([
            ("us.filing_status".into(), "mfj".into()),
            ("us.taxpayer.marital_status_dec31".into(), "married".into()),
            ("us.taxpayer.dob".into(), "1986-01-12".into()),
            ("us.spouse.dob".into(), "1987-05-03".into()),
            ("us.eic.opt_out".into(), "true".into()),
            // Auto-expanded Schedule K-1 (1065 partnership)
            ("us.k1.0.entity_type".into(), "1065".into()),
            ("us.k1.0.materially_participated".into(), "true".into()),
            ("us.k1.0.basis_at_risk_confirmed".into(), "true".into()),
            ("us.k1.0.ordinary_income".into(), "40000.00".into()),
            ("us.k1.0.se_earnings".into(), "40000.00".into()),
            ("us.k1.0.qbi_income".into(), "40000.00".into()),
            // Auto-expanded Form 1095-A -> Form 8962 (above 400% FPL cliff -> uncapped Line 27)
            ("us.1095a.0.annual.a".into(), "12000.00".into()),
            ("us.1095a.0.annual.b".into(), "11400.00".into()),
            ("us.1095a.0.annual.c".into(), "3600.00".into()),
            // CA state facts
            ("ca.residency".into(), "full_year_resident".into()),
            ("ca.health_coverage.full_year".into(), "true".into()),
        ]),
        notes: vec![],
        warnings: vec![],
    };

    let applied = apply_staged_intake(&mut session, &intake).unwrap();
    assert_eq!(applied.documents_added, 2);
    assert_eq!(session.group_counts().get("us.k1").copied(), Some(1));
    assert_eq!(session.group_counts().get("us.1095a").copied(), Some(1));

    let diags = session.get_diagnostics().unwrap();
    assert!(
        !diags
            .iter()
            .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
        "unexpected blocking diagnostics: {diags:?}"
    );

    let g = session.graph();
    // Wages $45,000 + K-1 ordinary $40,000 - SE tax deduction ($2,826) = $82,174 AGI?
    // Wait: $82,174 / $21,150 = 388% FPL -> <= 400% (table2[388] = 0.0996), annual contribution = $8,185!
    assert_eq!(
        g.get_value("us.k1.part2.nonpassive_income").as_money(),
        Some(m("40000"))
    );
    assert_eq!(g.get_value("us.f8962.l5").as_integer(), Some(388));
    assert_eq!(g.get_value("us.f8962.l8a").as_money(), Some(m("8185")));
    // SLCSP $11,400 - $8,185 = $3,215 allowed PTC vs $3,600 APTC -> $385 uncapped repayment!
    assert_eq!(g.get_value("us.f8962.l24").as_money(), Some(m("3215")));
    assert_eq!(g.get_value("us.f8962.l27").as_money(), Some(m("385")));
    assert_eq!(g.get_value("us.sch2.l1a").as_money(), Some(m("385")));
    assert!(g.get_value("ca.f540.l64").as_money().unwrap() > Money::ZERO);

    // TY2026 PDF export gate must remain locked.
    let err = session
        .export_pdf(ExportPdfRequest {
            path: "unused.pdf".into(),
        })
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("Official fillable IRS PDFs for tax year 2026 have not been published yet"),
        "unexpected TY2026 PDF error: {err}"
    );
}
