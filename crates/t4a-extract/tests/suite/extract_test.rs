//! Integration tests for t4a-extract with synthetic data only.
//! Strictly tests PII rejection, field extraction accuracy, coordinate shift tolerance,
//! multi-instance line ID generation, and repo path protection.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream};
use t4a_extract::{ExtractOutput, extract_and_write, extract_document, is_inside_repo};
use t4a_money::Money;
use t4a_pdf::{Cover, FieldMap, Value, assemble, fill};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_map(form: &str) -> FieldMap {
    let path = repo_root().join(format!("forms/2025/{form}.fields.toml"));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("Failed to read field map: {}", path.display()));
    FieldMap::parse(&content).expect("Valid field map")
}

fn load_official_pdf(pdf_rel: &str) -> Document {
    let path = repo_root().join(pdf_rel);
    Document::load(&path).unwrap_or_else(|_| panic!("Failed to load PDF: {}", path.display()))
}

/// Shifts all drawing on a page by (dx, dy) in points to mimic third-party printer displacement.
fn shift_page_content(doc: &mut Document, page_id: lopdf::ObjectId, dx: f32, dy: f32) {
    if let Ok(content_bytes) = doc.get_page_content(page_id) {
        if let Ok(mut content) = Content::decode(&content_bytes) {
            let shift_op = Operation::new(
                "cm",
                vec![1.into(), 0.into(), 0.into(), 1.into(), dx.into(), dy.into()],
            );
            content.operations.insert(0, shift_op);
            if let Ok(encoded) = content.encode() {
                let _ = doc.change_page_content(page_id, encoded);
            }
        }
    }
}

/// Appends a scaled non-standard page (e.g. 300x400 thumbnail) to an assembled document.
fn append_scaled_page(doc: &mut Document) {
    let page_id = doc.new_object_id();
    let content_id = doc.new_object_id();

    let ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"Helvetica".to_vec()), 8.into()]),
        Operation::new("Td", vec![20.into(), 200.into()]),
        Operation::new(
            "Tj",
            vec![Object::string_literal("SCALED DIAGNOSTIC THUMBNAIL")],
        ),
        Operation::new("ET", vec![]),
    ];
    let content = Content { operations: ops };
    let content_stream = Stream::new(lopdf::Dictionary::new(), content.encode().unwrap());
    doc.objects
        .insert(content_id, Object::Stream(content_stream));

    // Get pages root
    let pages_id = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .and_then(|root_id| doc.get_dictionary(root_id))
        .and_then(|dict| dict.get(b"Pages"))
        .and_then(Object::as_reference)
        .expect("Valid pages root in catalog");

    let mut page_dict = lopdf::Dictionary::new();
    page_dict.set("Type", Object::Name(b"Page".to_vec()));
    page_dict.set("Parent", Object::Reference(pages_id));
    page_dict.set(
        "MediaBox",
        Object::Array(vec![0.into(), 0.into(), 300.into(), 400.into()]),
    );
    page_dict.set("Contents", Object::Reference(content_id));
    page_dict.set("Resources", Object::Dictionary(lopdf::Dictionary::new()));

    doc.objects.insert(page_id, Object::Dictionary(page_dict));

    // Update Pages root dictionary
    if let Ok(pages_dict) = doc.get_dictionary_mut(pages_id) {
        if let Ok(Object::Array(kids)) = pages_dict.get_mut(b"Kids") {
            kids.push(Object::Reference(page_id));
        }
        if let Ok(Object::Integer(count)) = pages_dict.get_mut(b"Count") {
            *count += 1;
        }
    }
}

#[test]
fn test_synthetic_package_extraction_and_pii_safety() {
    let mut us_forms = Vec::new();
    let mut ca_forms = Vec::new();
    let mut expected_money_values: BTreeMap<String, String> = BTreeMap::new();

    // 1. Form 1040
    {
        let map = load_map("f1040");
        let mut values = BTreeMap::new();
        // Fake PII fields (must be scrubbed/dropped by construction)
        values.insert(
            "id.taxpayer.name.first".into(),
            Value::Text("SYNTHETICFIRST".into()),
        );
        values.insert(
            "id.taxpayer.name.last".into(),
            Value::Text("SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );
        values.insert(
            "id.address.street".into(),
            Value::Text("742 EVERGREEN TERRACE".into()),
        );
        values.insert("id.address.city".into(), Value::Text("SPRINGFIELD".into()));
        values.insert("id.address.zip".into(), Value::Text("97477".into()));
        values.insert("id.bank.routing".into(), Value::Text("123456789".into()));

        // Mapped Money fields
        values.insert(
            "us.f1040.l1a".into(),
            Value::Money(Money::from_dollars(55000)),
        );
        values.insert(
            "us.f1040.l7a".into(),
            Value::Money(Money::from_dollars(-1500)),
        );
        values.insert(
            "us.f1040.l15".into(),
            Value::Money(Money::from_dollars(39250)),
        );
        values.insert(
            "us.f1040.l24".into(),
            Value::Money(Money::from_dollars(4500)),
        );

        expected_money_values.insert("us.f1040.l1a".into(), "55000".into());
        expected_money_values.insert("us.f1040.l7a".into(), "-1500".into());
        expected_money_values.insert("us.f1040.l15".into(), "39250".into());
        expected_money_values.insert("us.f1040.l24".into(), "4500".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        us_forms.push(printed);
    }

    // 2. Schedule 1
    {
        let map = load_map("sch1");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name".into(),
            Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );

        values.insert("us.sch1.l8a".into(), Value::Money(Money::from_dollars(-42)));
        values.insert(
            "us.sch1.l10".into(),
            Value::Money(Money::from_dollars(12000)),
        );

        expected_money_values.insert("us.sch1.l8a".into(), "-42".into());
        expected_money_values.insert("us.sch1.l10".into(), "12000".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        us_forms.push(printed);
    }

    // 3. Schedule C
    {
        let map = load_map("schc");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name".into(),
            Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );
        values.insert(
            "id.business.name".into(),
            Value::Text("ACME CONSULTING".into()),
        );
        values.insert("id.business.ein".into(), Value::Text("123456789".into()));
        values.insert(
            "us.schc.l0.business.activity".into(),
            Value::Text("CONSULTING SERVICES".into()),
        );

        values.insert(
            "us.schc.l1".into(),
            Value::Money(Money::from_dollars(75000)),
        );
        values.insert(
            "us.schc.l7".into(),
            Value::Money(Money::from_dollars(75000)),
        );
        values.insert(
            "us.schc.l28".into(),
            Value::Money(Money::from_dollars(25000)),
        );
        values.insert(
            "us.schc.l31".into(),
            Value::Money(Money::from_dollars(50000)),
        );

        expected_money_values.insert("us.schc.0.l1".into(), "75000".into());
        expected_money_values.insert("us.schc.0.l7".into(), "75000".into());
        expected_money_values.insert("us.schc.0.l28".into(), "25000".into());
        expected_money_values.insert("us.schc.0.l31".into(), "50000".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        us_forms.push(printed);
    }

    // 4. Schedule D
    {
        let map = load_map("schd");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name".into(),
            Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );

        values.insert(
            "us.schd.l1a.d".into(),
            Value::Money(Money::from_dollars(1000)),
        );
        values.insert(
            "us.schd.l1a.h".into(),
            Value::Money(Money::from_dollars(250)),
        );
        values.insert("us.schd.l7".into(), Value::Money(Money::from_dollars(250)));
        values.insert("us.schd.l16".into(), Value::Money(Money::from_dollars(250)));

        expected_money_values.insert("us.schd.l1a.d".into(), "1000".into());
        expected_money_values.insert("us.schd.l1a.h".into(), "250".into());
        expected_money_values.insert("us.schd.l7".into(), "250".into());
        expected_money_values.insert("us.schd.l16".into(), "250".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        us_forms.push(printed);
    }

    // 5. Form 8949
    {
        let map = load_map("f8949");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name.short".into(),
            Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn.short".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );
        values.insert(
            "us.f8949.short.l1.0.a".into(),
            Value::Text("SYNTHETIC CORP STOCK".into()),
        );

        values.insert(
            "us.f8949.short.l1.0.d".into(),
            Value::Money(Money::from_dollars(4200)),
        );
        values.insert(
            "us.f8949.short.l1.0.e".into(),
            Value::Money(Money::from_dollars(3500)),
        );
        values.insert(
            "us.f8949.short.l1.0.h".into(),
            Value::Money(Money::from_dollars(700)),
        );

        expected_money_values.insert("us.f8949.0.short.l1.0.d".into(), "4200".into());
        expected_money_values.insert("us.f8949.0.short.l1.0.e".into(), "3500".into());
        expected_money_values.insert("us.f8949.0.short.l1.0.h".into(), "700".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        us_forms.push(printed);
    }

    // 6. Form 540 (California)
    {
        let map = load_map("f540");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name.first".into(),
            Value::Text("SYNTHETICFIRST".into()),
        );
        values.insert(
            "id.taxpayer.name.last".into(),
            Value::Text("SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );

        values.insert(
            "ca.f540.l12".into(),
            Value::Money(Money::from_dollars(55000)),
        );
        values.insert(
            "ca.f540.l17".into(),
            Value::Money(Money::from_dollars(55000)),
        );
        values.insert(
            "ca.f540.l19".into(),
            Value::Money(Money::from_dollars(49600)),
        );
        values.insert(
            "ca.f540.l31".into(),
            Value::Money(Money::from_dollars(1850)),
        );

        expected_money_values.insert("ca.f540.l12".into(), "55000".into());
        expected_money_values.insert("ca.f540.l17".into(), "55000".into());
        expected_money_values.insert("ca.f540.l19".into(), "49600".into());
        expected_money_values.insert("ca.f540.l31".into(), "1850".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        ca_forms.push(printed);
    }

    // 7. Schedule CA (540)
    {
        let map = load_map("schca");
        let mut values = BTreeMap::new();
        values.insert(
            "id.taxpayer.name".into(),
            Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
        );
        values.insert(
            "id.taxpayer.ssn".into(),
            Value::Text("000-00-0000".into()), /* pii-ok: synthetic test fixture fake ssn */
        );

        values.insert(
            "ca.schca.l1a.a".into(),
            Value::Money(Money::from_dollars(55000)),
        );
        values.insert(
            "ca.schca.l1a.b".into(),
            Value::Money(Money::from_dollars(500)),
        );
        values.insert(
            "ca.schca.l1a.c".into(),
            Value::Money(Money::from_dollars(200)),
        );

        expected_money_values.insert("ca.schca.l1a.a".into(), "55000".into());
        expected_money_values.insert("ca.schca.l1a.b".into(), "500".into());
        expected_money_values.insert("ca.schca.l1a.c".into(), "200".into());

        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        ca_forms.push(printed);
    }

    // Count pages belonging to the official forms
    let total_official_form_pages: usize = us_forms
        .iter()
        .chain(ca_forms.iter())
        .map(|f| f.document().get_pages().len())
        .sum();

    // Assemble US package with Cover page
    let cover_us = Cover {
        mailing_address: vec![
            "INTERNAL REVENUE SERVICE".into(),
            "AUSTIN TX 73301-0002".into(),
        ],
        attachments: vec!["Form 1040, Schedule 1, Schedule C, Schedule D, Form 8949".into()],
    };
    let mut us_doc = assemble("us", us_forms, &cover_us).expect("Assemble US package");

    // Assemble CA package with Cover page
    let cover_ca = Cover {
        mailing_address: vec![
            "FRANCHISE TAX BOARD".into(),
            "PO BOX 942840 SACRAMENTO CA".into(),
        ],
        attachments: vec!["Form 540, Schedule CA (540)".into()],
    };
    let mut ca_doc = assemble("ca", ca_forms, &cover_ca).expect("Assemble CA package");

    // Merge ca_doc into us_doc
    ca_doc.renumber_objects_with(us_doc.max_id + 1);
    let us_pages_id = us_doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .and_then(|root_id| us_doc.get_dictionary(root_id))
        .and_then(|dict| dict.get(b"Pages"))
        .and_then(Object::as_reference)
        .expect("Valid pages root in catalog");

    let ca_pages = ca_doc.get_pages();
    for (_, page_id) in ca_pages {
        if let Ok(pdict) = ca_doc.get_dictionary_mut(page_id) {
            pdict.set("Parent", Object::Reference(us_pages_id));
        }
        if let Ok(pages_dict) = us_doc.get_dictionary_mut(us_pages_id) {
            if let Ok(Object::Array(kids)) = pages_dict.get_mut(b"Kids") {
                kids.push(Object::Reference(page_id));
            }
            if let Ok(Object::Integer(count)) = pages_dict.get_mut(b"Count") {
                *count += 1;
            }
        }
    }
    us_doc.max_id = ca_doc.max_id;
    us_doc.objects.extend(ca_doc.objects);

    let mut doc = us_doc;

    // Apply coordinate shift to Form 1040 page 1 (which is page 2 in the assembled doc)
    let pages = doc.get_pages();
    let form1040_p1_id = pages[&2];
    shift_page_content(&mut doc, form1040_p1_id, 2.5, -1.8);

    // Append scaled page (thumbnail)
    append_scaled_page(&mut doc);

    let total_pages_in_doc = doc.get_pages().len();
    // 2 covers + 1 scaled page + total_official_form_pages
    assert_eq!(total_pages_in_doc, total_official_form_pages + 3);

    // Extract return values from the assembled flattened document
    let output: ExtractOutput = extract_document(&doc).expect("Extraction should succeed");

    // Page count assertions
    assert_eq!(
        output.pages_total, total_pages_in_doc,
        "Total pages must include cover and scaled pages"
    );
    assert_eq!(
        output.pages_recognised, total_official_form_pages,
        "Recognised pages must match only official forms (skipping covers and scaled page)"
    );

    // Round-trip assertions: every mapped money field must match exactly
    for (line_id, expected_val) in &expected_money_values {
        assert_eq!(
            output.values.get(line_id),
            Some(expected_val),
            "Mapped line {} did not round trip: expected {}, got {:?}",
            line_id,
            expected_val,
            output.values.get(line_id)
        );
    }

    // PII LEAKAGE ASSERTIONS
    let json_str = output.to_json().expect("Valid JSON");
    let scenario_str = output.to_scenario_toml();

    let forbidden_pii_strings = [
        "SYNTHETICFIRST",
        "SYNTHETICLAST",
        "742 EVERGREEN",
        "SPRINGFIELD",
        "97477",
        "000-00-0000", // pii-ok: synthetic test fixture fake ssn
        "000000000",
        "CONSULTING SERVICES",
        "SYNTHETIC CORP STOCK",
    ];

    for forbidden in &forbidden_pii_strings {
        assert!(
            !json_str.contains(forbidden),
            "CRITICAL PII LEAK: found '{}' in output JSON!",
            forbidden
        );
        assert!(
            !scenario_str.contains(forbidden),
            "CRITICAL PII LEAK: found '{}' in scenario TOML!",
            forbidden
        );
    }

    // Assert no value in output contains 9-digit runs
    for (k, v) in &output.values {
        assert!(
            !v.chars().any(|c| c.is_alphabetic()) || v == "true",
            "Value for line {} contains letters: {}",
            k,
            v
        );
        assert!(
            !v.contains("000000000"),
            "Value for line {} contains 9-digit SSN run: {}",
            k,
            v
        );
    }

    // File writing safety assertions
    let temp_dir = std::env::temp_dir();
    let safe_json_path = temp_dir.join(format!("t4a-test-{}.json", std::process::id()));
    let safe_scenario_path = temp_dir.join(format!("t4a-test-{}.toml", std::process::id()));

    // Writing outside repository should succeed
    output
        .write_to_file(&safe_json_path, false)
        .expect("Writing outside repository must succeed");
    assert!(safe_json_path.exists());
    let _ = std::fs::remove_file(&safe_json_path);

    output
        .write_to_file(&safe_scenario_path, true)
        .expect("Writing scenario outside repository must succeed");
    assert!(safe_scenario_path.exists());
    let _ = std::fs::remove_file(&safe_scenario_path);

    // Writing inside repository working tree must be refused
    let inside_repo_path = repo_root().join("target/forbidden_output.json");
    assert!(
        is_inside_repo(&inside_repo_path),
        "target path must be detected as inside repo"
    );
    let result = output.write_to_file(&inside_repo_path, false);
    assert!(
        result.is_err(),
        "Must refuse to write output inside repository working tree"
    );

    // Also test extract_and_write directly
    let temp_pdf_path = temp_dir.join(format!("t4a-test-{}.pdf", std::process::id()));
    doc.save(&temp_pdf_path).unwrap();

    let out_result = extract_and_write(&temp_pdf_path, &safe_json_path, false);
    assert!(out_result.is_ok());
    let _ = std::fs::remove_file(&temp_pdf_path);
    let _ = std::fs::remove_file(&safe_json_path);
}

#[test]
fn test_multi_instance_forms_and_continuation_pages() {
    let mut forms = Vec::new();

    // Schedule C instance 0
    {
        let map = load_map("schc");
        let mut values = BTreeMap::new();
        values.insert(
            "us.schc.l31".into(),
            Value::Money(Money::from_dollars(50000)),
        );
        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        forms.push(printed);
    }

    // Schedule C instance 1
    {
        let map = load_map("schc");
        let mut values = BTreeMap::new();
        values.insert(
            "us.schc.l31".into(),
            Value::Money(Money::from_dollars(20000)),
        );
        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        forms.push(printed);
    }

    // Form 8949 instance 0 (page 1)
    {
        let map = load_map("f8949");
        let mut values = BTreeMap::new();
        values.insert(
            "us.f8949.short.l1.0.d".into(),
            Value::Money(Money::from_dollars(1000)),
        );
        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        forms.push(printed);
    }

    // Form 8949 instance 1 (continuation page)
    {
        let map = load_map("f8949");
        let mut values = BTreeMap::new();
        values.insert(
            "us.f8949.short.l1.0.d".into(),
            Value::Money(Money::from_dollars(2000)),
        );
        let official = load_official_pdf(&map.pdf);
        let printed = fill(official, &map, &values).unwrap().flatten().unwrap();
        forms.push(printed);
    }

    let cover = Cover {
        mailing_address: vec!["IRS".into(), "AUSTIN TX".into()],
        attachments: vec!["Schedule C, Form 8949".into()],
    };
    let doc = assemble("us", forms, &cover).expect("Assemble multi-instance package");

    let output = extract_document(&doc).expect("Extraction should succeed");

    // Verify instance 0 ids
    assert_eq!(
        output.values.get("us.schc.0.l31"),
        Some(&"50000".to_string())
    );
    // Multi-instance forms carry only instanced ids; the engine's us.schc.l31 is the total.
    assert_eq!(output.values.get("us.schc.l31"), None);

    // Verify instance 1 ID
    assert_eq!(
        output.values.get("us.schc.1.l31"),
        Some(&"20000".to_string())
    );

    // Verify 8949 continuation page
    assert_eq!(
        output.values.get("us.f8949.0.short.l1.0.d"),
        Some(&"1000".to_string())
    );
    assert_eq!(output.values.get("us.f8949.short.l1.0.d"), None);
    assert_eq!(
        output.values.get("us.f8949.1.short.l1.0.d"),
        Some(&"2000".to_string())
    );
}

#[test]
fn test_form_8863_multi_student_extraction() {
    let map = load_map("f8863");

    // Page 1: summary lines
    let mut p1_values = BTreeMap::new();
    p1_values.insert(
        "id.taxpayer.name".into(),
        Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
    );
    p1_values.insert(
        "id.taxpayer.ssn.part1".into(),
        Value::Text("000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    p1_values.insert(
        "id.taxpayer.ssn.part2".into(),
        Value::Text("00".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    p1_values.insert(
        "id.taxpayer.ssn.part3".into(),
        Value::Text("0000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    p1_values.insert(
        "us.f8863.l1".into(),
        Value::Money(Money::from_dollars(2500)),
    );
    p1_values.insert(
        "us.f8863.l8".into(),
        Value::Money(Money::from_dollars(2500)),
    );
    p1_values.insert(
        "us.f8863.l9".into(),
        Value::Money(Money::from_dollars(1000)),
    );
    p1_values.insert(
        "us.f8863.l19".into(),
        Value::Money(Money::from_dollars(1200)),
    );

    let printed_p1 = fill(load_official_pdf(&map.pdf), &map, &p1_values)
        .unwrap()
        .flatten()
        .unwrap()
        .retain_pages(&[1])
        .unwrap();

    // Page 2: Student 0 (AOTC)
    let mut s0_values = BTreeMap::new();
    s0_values.insert(
        "id.taxpayer.name.page2".into(),
        Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
    );
    s0_values.insert(
        "id.taxpayer.ssn.page2.part1".into(),
        Value::Text("000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s0_values.insert(
        "id.taxpayer.ssn.page2.part2".into(),
        Value::Text("00".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s0_values.insert(
        "id.taxpayer.ssn.page2.part3".into(),
        Value::Text("0000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s0_values.insert(
        "id.edu.student.name".into(),
        Value::Text("STUDENT ZERO".into()),
    );
    s0_values.insert(
        "us.f8863.student.l27".into(),
        Value::Money(Money::from_dollars(4000)),
    );
    s0_values.insert(
        "us.f8863.student.l28".into(),
        Value::Money(Money::from_dollars(2000)),
    );
    s0_values.insert(
        "us.f8863.student.l29".into(),
        Value::Money(Money::from_dollars(500)),
    );
    s0_values.insert(
        "us.f8863.student.l30".into(),
        Value::Money(Money::from_dollars(2500)),
    );

    let printed_s0 = fill(load_official_pdf(&map.pdf), &map, &s0_values)
        .unwrap()
        .flatten()
        .unwrap()
        .retain_pages(&[2])
        .unwrap();

    // Page 2: Student 1 (LLC)
    let mut s1_values = BTreeMap::new();
    s1_values.insert(
        "id.taxpayer.name.page2".into(),
        Value::Text("SYNTHETICFIRST SYNTHETICLAST".into()),
    );
    s1_values.insert(
        "id.taxpayer.ssn.page2.part1".into(),
        Value::Text("000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s1_values.insert(
        "id.taxpayer.ssn.page2.part2".into(),
        Value::Text("00".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s1_values.insert(
        "id.taxpayer.ssn.page2.part3".into(),
        Value::Text("0000".into()), /* pii-ok: synthetic test fixture fake ssn */
    );
    s1_values.insert(
        "id.edu.student.name".into(),
        Value::Text("STUDENT ONE".into()),
    );
    s1_values.insert(
        "us.f8863.student.l31".into(),
        Value::Money(Money::from_dollars(6000)),
    );

    let printed_s1 = fill(load_official_pdf(&map.pdf), &map, &s1_values)
        .unwrap()
        .flatten()
        .unwrap()
        .retain_pages(&[2])
        .unwrap();

    let cover = Cover {
        mailing_address: vec![
            "INTERNAL REVENUE SERVICE".into(),
            "AUSTIN TX 73301-0002".into(),
        ],
        attachments: vec!["Form 8863".into()],
    };
    let assembled = assemble("us", vec![printed_p1, printed_s0, printed_s1], &cover).unwrap();

    let output = extract_document(&assembled).unwrap();
    assert_eq!(output.pages_total, 4); // 1 cover + 1 page 1 + 2 page 2s
    assert_eq!(output.pages_recognised, 3);
    assert_eq!(*output.per_form_page_counts.get("f8863").unwrap(), 3);

    // Page 1 lines have no instance prefix
    assert_eq!(output.values.get("us.f8863.l1").unwrap(), "2500");
    assert_eq!(output.values.get("us.f8863.l8").unwrap(), "2500");
    assert_eq!(output.values.get("us.f8863.l9").unwrap(), "1000");
    assert_eq!(output.values.get("us.f8863.l19").unwrap(), "1200");

    // Student 0 lines mapped to us.f8863.0.*
    assert_eq!(output.values.get("us.f8863.0.l27").unwrap(), "4000");
    assert_eq!(output.values.get("us.f8863.0.l28").unwrap(), "2000");
    assert_eq!(output.values.get("us.f8863.0.l29").unwrap(), "500");
    assert_eq!(output.values.get("us.f8863.0.l30").unwrap(), "2500");

    // Student 1 lines mapped to us.f8863.1.*
    assert_eq!(output.values.get("us.f8863.1.l31").unwrap(), "6000");
}
