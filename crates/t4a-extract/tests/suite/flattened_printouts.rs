//! Invented printouts only. Never copy private PDF streams, coordinates or amounts here.

use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, dictionary};
use t4a_extract::{
    classify_page, extract_document, extract_page_tokens, validate_and_normalize_amount,
};
use t4a_pdf::FieldMap;

fn map(form: &str) -> FieldMap {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    FieldMap::parse(
        &std::fs::read_to_string(root.join(format!("forms/2025/{form}.fields.toml"))).unwrap(),
    )
    .unwrap()
}

fn text(ops: &mut Vec<Operation>, value: &str, x: f32, y: f32) {
    ops.extend([
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 8.into()]),
        Operation::new(
            "Tm",
            vec![1.into(), 0.into(), 0.into(), 1.into(), x.into(), y.into()],
        ),
        Operation::new("Tj", vec![Object::string_literal(value)]),
        Operation::new("ET", vec![]),
    ]);
}

fn value(ops: &mut Vec<Operation>, form: &str, id: &str, amount: &str) {
    let m = map(form);
    let f = m.fields.iter().find(|f| f.id == id).unwrap();
    let [x0, y0, x1, y1] = f.rect;
    // Use official geometry, independently of the reader's approximate glyph widths.
    text(ops, amount, (x0 + x1) / 2.0 - 12.0, (y0 + y1) / 2.0 - 4.0);
}

fn page(form: &str, number: u32) -> Vec<Operation> {
    let mut ops = Vec::new();
    let (heading, footer) = match (form, number) {
        ("f1040", 1) => ("Form 1040 Individual Income Tax Return", "Form 1040 (2025)"),
        ("f1040", 2) => (
            "Form 1040 (2025) Page 2 Amount from line 11a Total Tax",
            "Form 1040 (2025)",
        ),
        ("f8949", 1) => (
            "Form 8949 Sales and Other Dispositions of Capital Assets",
            "Form 8949 (2025)",
        ),
        ("schd", 1) => (
            "Schedule D (Form 1040) Capital Gains and Losses",
            "Schedule D (Form 1040) 2025",
        ),
        _ => panic!("unsupported synthetic test page"),
    };
    text(&mut ops, heading, 36.0, 760.0);
    text(&mut ops, "OMB No. 1545-0074 2025", 36.0, 740.0);
    text(&mut ops, footer, 430.0, 10.0);
    ops
}

#[test]
fn printed_next_row_number_is_not_an_adjustment_amount() {
    // irs.blank.f1040sd.2025 p.1: the printed line-4 label is immediately below
    // the line-3(g) input cell. All geometry comes from the registered official map.
    let fields = map("schd");
    let line4 = fields.fields.iter().find(|f| f.id == "us.schd.l4").unwrap();
    let mut printed = page("schd", 1);
    text(
        &mut printed,
        "4",
        line4.rect[0] - 12.0,
        (line4.rect[1] + line4.rect[3]) / 2.0,
    );
    value(&mut printed, "schd", "us.schd.l1a.d", "2,460.");
    let result = extract_document(&document(vec![printed.clone()])).unwrap();
    assert!(!result.values.contains_key("us.schd.l3.g"));
    assert_eq!(result.values["us.schd.l1a.d"], "2460");
    // A real small amount inside the cell must still be read.
    value(&mut printed, "schd", "us.schd.l3.g", "4.");
    let result = extract_document(&document(vec![printed])).unwrap();
    assert_eq!(result.values["us.schd.l3.g"], "4");
}

fn document(pages: Vec<Vec<Operation>>) -> Document {
    let mut doc = Document::with_version("1.5");
    let root = doc.new_object_id();
    let font =
        doc.add_object(dictionary! {"Type"=>"Font", "Subtype"=>"Type1", "BaseFont"=>"Helvetica"});
    let mut kids = Vec::new();
    for operations in pages {
        let contents = doc.add_object(lopdf::Stream::new(
            dictionary! {},
            Content { operations }.encode().unwrap(),
        ));
        let p = doc.add_object(dictionary! {
            "Type"=>"Page", "Parent"=>root,
            "MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()],
            "Contents"=>contents,
            "Resources"=>dictionary! {"Font"=>dictionary! {"F1"=>font}},
        });
        kids.push(Object::Reference(p));
    }
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {"Type"=>"Pages", "Count"=>kids.len() as i64, "Kids"=>kids}),
    );
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog", "Pages"=>root});
    doc.trailer.set("Root", catalog);
    doc
}

#[test]
fn terminal_decimal_points_normalize_without_weakening_identifier_rejection() {
    for (input, expected) in [
        ("24,680.", "24680"),
        ("0.", "0"),
        ("$720.", "720"),
        ("(1,234.)", "-1234"),
        ("-98.", "-98"),
        ("123.45", "123.45"),
    ] {
        assert_eq!(
            validate_and_normalize_amount(input).as_deref(),
            Some(expected)
        );
    }
    for input in [
        ".",
        "123..",
        "12,34.",
        "1.234",
        "123456789.",
        "123-45-6789.", // pii-ok: synthetic identifier rejection
        "12-3456789.",  // pii-ok: synthetic identifier rejection
        "ABC123.",
    ] {
        // pii-ok: invented identifier-shaped rejection inputs
        assert!(validate_and_normalize_amount(input).is_none());
    }
}

#[test]
fn worksheet_mentions_and_unrelated_omb_headings_never_consume_form_instances() {
    let mut worksheet = Vec::new();
    text(
        &mut worksheet,
        "Schedule A Itemized Deductions Worksheet",
        36.0,
        760.0,
    );
    // Even a copied official identifier in the body does not establish official geometry.
    text(
        &mut worksheet,
        "Schedule A (Form 1040) 2025 OMB No. 1545-0074",
        36.0,
        400.0,
    );
    value(&mut worksheet, "f1040", "us.f1040.l1a", "999.");
    let mut unrelated = Vec::new();
    text(
        &mut unrelated,
        "Form 9999 OMB No. 1545-0000 2025",
        36.0,
        760.0,
    );
    text(&mut unrelated, "Form 8606 Roth IRAs", 36.0, 400.0);
    let mut official = page("f1040", 1);
    value(&mut official, "f1040", "us.f1040.l1a", "24,680.");
    // A fake short identity number inside an identity box must remain excluded.
    value(&mut official, "f1040", "id.taxpayer.name.first", "54321.");
    let doc = document(vec![worksheet, unrelated, official]);
    let result = extract_document(&doc).unwrap();
    assert_eq!(result.pages_recognised, 1);
    assert_eq!(result.values.len(), 1);
    assert_eq!(result.values["us.f1040.l1a"], "24680");
    assert!(!result.values.keys().any(|id| id.starts_with("id.")));
}

#[test]
fn singleton_reprints_are_skipped_but_different_returns_keep_distinct_values() {
    let mut first = page("f1040", 1);
    value(&mut first, "f1040", "us.f1040.l1a", "24,680.");
    let mut second_page = page("f1040", 2);
    value(&mut second_page, "f1040", "us.f1040.l24", "720.");
    let mut different = page("f1040", 1);
    value(&mut different, "f1040", "us.f1040.l1a", "31,420.");
    let result = extract_document(&document(vec![
        first.clone(),
        second_page.clone(),
        first,
        second_page,
        different,
    ]))
    .unwrap();
    assert_eq!(result.pages_recognised, 5);
    assert_eq!(result.duplicate_pages_skipped, 2);
    assert_eq!(result.values["us.f1040.l1a"], "24680");
    assert_eq!(result.values["us.f1040.1.l1a"], "31420");
    assert_eq!(result.values["us.f1040.l24"], "720");
    assert_eq!(result.values.len(), 3);
    // Identity is part of duplicate detection in memory, even when all amounts match.
    let mut other_person = page("f1040", 1);
    value(&mut other_person, "f1040", "us.f1040.l1a", "24,680.");
    value(
        &mut other_person,
        "f1040",
        "id.taxpayer.name.first",
        "SYNTHETIC",
    );
    let mut original = page("f1040", 1);
    value(&mut original, "f1040", "us.f1040.l1a", "24,680.");
    let result = extract_document(&document(vec![original, other_person])).unwrap();
    assert_eq!(result.duplicate_pages_skipped, 0);
    assert!(result.values.contains_key("us.f1040.1.l1a"));
}

#[test]
fn identical_transaction_pages_are_not_deduplicated() {
    let mut transaction = page("f8949", 1);
    value(&mut transaction, "f8949", "us.f8949.short.l1.0.d", "840.");
    let result = extract_document(&document(vec![transaction.clone(), transaction])).unwrap();
    assert_eq!(result.duplicate_pages_skipped, 0);
    assert_eq!(result.values["us.f8949.0.short.l1.0.d"], "840");
    assert_eq!(result.values["us.f8949.1.short.l1.0.d"], "840");
}

#[test]
fn matching_text_with_different_resource_bindings_is_not_a_duplicate() {
    let mut first = page("f1040", 1);
    value(&mut first, "f1040", "us.f1040.l1a", "24,680.");
    let mut doc = document(vec![first.clone(), first]);
    let second_id = doc.get_pages()[&2];
    // Same visible text, but a different resource binding could carry different embedded
    // identity or drawing content. Do not infer a duplicate from token equality alone.
    let unused_font =
        doc.add_object(dictionary! {"Type"=>"Font", "Subtype"=>"Type1", "BaseFont"=>"Courier"});
    let resources = doc
        .get_dictionary_mut(second_id)
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap();
    resources
        .get_mut(b"Font")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("Unused", unused_font);
    let result = extract_document(&doc).unwrap();
    assert_eq!(result.duplicate_pages_skipped, 0);
    assert!(result.values.contains_key("us.f1040.1.l1a"));
}

#[test]
fn official_marker_in_the_body_or_prior_year_marker_is_insufficient() {
    // Non-1040/Schedule D forms reject prior-year (2024) markers even with 2025 in the body.
    let mut prior_year_8949 = page("f8949", 1);
    for op in &mut prior_year_8949 {
        if let Some(Object::String(bytes, _)) = op.operands.first_mut() {
            *bytes = String::from_utf8(bytes.clone())
                .unwrap()
                .replace("2025", "2024")
                .into_bytes();
        }
    }
    text(&mut prior_year_8949, "2025", 36.0, 400.0);
    let doc = document(vec![prior_year_8949]);
    let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
    assert!(classify_page(&tokens, 612.0, 792.0).is_none());

    // Form 1040 rejects unsupported older editions (e.g. 2023) and wrong OMB numbers.
    let mut old_1040 = page("f1040", 1);
    for op in &mut old_1040 {
        if let Some(Object::String(bytes, _)) = op.operands.first_mut() {
            *bytes = String::from_utf8(bytes.clone())
                .unwrap()
                .replace("2025", "2023")
                .into_bytes();
        }
    }
    text(&mut old_1040, "2025", 36.0, 400.0);
    let doc = document(vec![old_1040]);
    let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
    assert!(classify_page(&tokens, 612.0, 792.0).is_none());

    // Form 1040 and Schedule D accept 2024 and 2026 editions when OMB No. 1545-0074 matches.
    for (form, page_num) in [("f1040", 1), ("f1040", 2), ("schd", 1)] {
        for edition in ["2024", "2026"] {
            let mut ops = page(form, page_num);
            for op in &mut ops {
                if let Some(Object::String(bytes, _)) = op.operands.first_mut() {
                    *bytes = String::from_utf8(bytes.clone())
                        .unwrap()
                        .replace("2025", edition)
                        .into_bytes();
                }
            }
            let doc = document(vec![ops]);
            let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
            let classified = classify_page(&tokens, 612.0, 792.0).expect("edition classified");
            assert_eq!(classified.form, form);
            assert_eq!(classified.form_page, page_num);
        }
    }
}

#[test]
fn california_edition_footers_identify_every_side_without_text_barcodes() {
    // Official FTB edition/side wording; all page contents and amounts are invented.
    for (form, title, sides) in [
        ("f540", "Form 540", 6),
        ("schca", "Schedule CA (540)", 6),
        ("f3514", "FTB 3514", 4),
    ] {
        for side in 1..=sides {
            for marker in [
                format!("{title} 2025 Side {side}"),
                format!("Side {side} {title} 2025"),
            ] {
                for y in [10.0, 760.0] {
                    let mut ops = Vec::new();
                    text(&mut ops, &marker, 36.0, y);
                    let doc = document(vec![ops]);
                    let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
                    let classified = classify_page(&tokens, 612.0, 792.0).unwrap();
                    assert_eq!(classified.form, form);
                    assert_eq!(classified.form_page, side);
                }
            }
        }
    }
}

#[test]
fn california_body_mentions_wrong_editions_and_unrelated_side_markers_are_rejected() {
    for title in ["Form 540", "Schedule CA (540)", "FTB 3514"] {
        for marker in [
            format!("{title} 2024 Side 1"),
            format!("{title} 2025"),
            format!("{title} Side 1"),
        ] {
            let mut ops = Vec::new();
            text(&mut ops, &marker, 36.0, 10.0);
            text(&mut ops, &format!("{title} 2025 Side 1"), 36.0, 400.0);
            text(&mut ops, "Unrelated document 2025 Side 1", 36.0, 760.0);
            let doc = document(vec![ops]);
            let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
            assert!(classify_page(&tokens, 612.0, 792.0).is_none());
        }
    }
}

#[test]
fn california_footer_only_page_extracts_amounts_and_excludes_identity() {
    let mut ops = Vec::new();
    text(&mut ops, "Schedule CA (540) 2025 Side 1", 36.0, 10.0);
    value(&mut ops, "schca", "ca.schca.l1a.a", "24,680.");
    value(&mut ops, "schca", "id.taxpayer.name", "54321.");
    let result = extract_document(&document(vec![ops])).unwrap();
    assert_eq!(result.pages_recognised, 1);
    assert_eq!(result.values.len(), 1);
    assert_eq!(result.values["ca.schca.l1a.a"], "24680");
}

#[test]
fn stroked_diagonal_cross_marks_checkbox_without_matching_box_outlines_or_unstroked_paths() {
    let m = map("f1040");
    let single = m
        .fields
        .iter()
        .find(|f| f.id == "us.f1040.l0.filing.single")
        .unwrap()
        .rect;
    let mfj = m
        .fields
        .iter()
        .find(|f| f.id == "us.f1040.l0.filing.mfj")
        .unwrap()
        .rect;
    let mfs = m
        .fields
        .iter()
        .find(|f| f.id == "us.f1040.l0.filing.mfs")
        .unwrap()
        .rect;

    let mut ops = page("f1040", 1);
    // Empty checkbox outline on MFJ (axis-aligned `re` + `S` must not count as checked).
    ops.extend([
        Operation::new(
            "re",
            vec![
                mfj[0].into(),
                mfj[1].into(),
                (mfj[2] - mfj[0]).into(),
                (mfj[3] - mfj[1]).into(),
            ],
        ),
        Operation::new("S", vec![]),
    ]);
    // Unstroked diagonal path (`n`) on MFS must not count as checked.
    ops.extend([
        Operation::new("m", vec![(mfs[0] + 1.0).into(), (mfs[1] + 1.0).into()]),
        Operation::new("l", vec![(mfs[2] - 1.0).into(), (mfs[3] - 1.0).into()]),
        Operation::new("m", vec![(mfs[0] + 1.0).into(), (mfs[3] - 1.0).into()]),
        Operation::new("l", vec![(mfs[2] - 1.0).into(), (mfs[1] + 1.0).into()]),
        Operation::new("n", vec![]),
    ]);
    // Stroked diagonal cross (`m`/`l`/`m`/`l`/`S`) inside the Single checkbox must read as checked.
    ops.extend([
        Operation::new(
            "m",
            vec![(single[0] + 1.0).into(), (single[1] + 1.0).into()],
        ),
        Operation::new(
            "l",
            vec![(single[2] - 1.0).into(), (single[3] - 1.0).into()],
        ),
        Operation::new(
            "m",
            vec![(single[0] + 1.0).into(), (single[3] - 1.0).into()],
        ),
        Operation::new(
            "l",
            vec![(single[2] - 1.0).into(), (single[1] + 1.0).into()],
        ),
        Operation::new("S", vec![]),
    ]);

    let result = extract_document(&document(vec![ops])).unwrap();
    assert_eq!(
        result
            .values
            .get("us.f1040.l0.filing.single")
            .map(String::as_str),
        Some("true")
    );
    assert!(!result.values.contains_key("us.f1040.l0.filing.mfj"));
    assert!(!result.values.contains_key("us.f1040.l0.filing.mfs"));
}

#[test]
fn ftb_3532_is_recognised_by_its_footer_or_either_barcode_but_not_a_body_mention() {
    // FTB 3532 (2025) is one page with no Side number. The official blank's footer reads
    // "8481253 ... FTB 3532 2025"; a commercial printout of the same edition was seen with
    // barcode 8481254. All amounts here are invented.
    for markers in [
        &["FTB 3532 2025"][..],
        &["8481253"][..],
        &["8481254"][..],
        &["8481254", "FTB 3532 2025"][..],
    ] {
        let mut ops = Vec::new();
        for (i, marker) in markers.iter().enumerate() {
            text(&mut ops, marker, 300.0 + 150.0 * i as f32, 20.0);
        }
        value(&mut ops, "f3532", "ca.f3532.l4", "1,250");
        value(&mut ops, "f3532", "ca.f3532.l5", "365");
        value(&mut ops, "f3532", "id.f3532.person.ssn", "54321.");
        let result = extract_document(&document(vec![ops])).unwrap();
        assert_eq!(result.pages_recognised, 1, "{markers:?}");
        assert_eq!(result.values["ca.f3532.l4"], "1250", "{markers:?}");
        assert_eq!(result.values["ca.f3532.l5"], "365", "{markers:?}");
        assert!(!result.values.contains_key("id.f3532.person.ssn"));
    }
    // A mention in the body, or a prior edition's footer, is not the form.
    for (marker, y) in [("FTB 3532 2025", 400.0), ("FTB 3532 2024", 20.0)] {
        let mut ops = Vec::new();
        text(&mut ops, marker, 300.0, y);
        let doc = document(vec![ops]);
        let tokens = extract_page_tokens(&doc, doc.get_pages()[&1]);
        assert!(classify_page(&tokens, 612.0, 792.0).is_none(), "{marker}");
    }
}
