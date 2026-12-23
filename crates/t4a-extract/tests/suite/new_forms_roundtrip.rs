//! Round-trip fill -> flatten -> extract tests for the 9 additional US/CA 2025 forms:
//! `f1040v`, `scheic`, `f2210`, `f5329`, `f6251`, `f7206`, `f8880`, `f3506`, and `f5805`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use t4a_extract::extract_document;
use t4a_money::Money;
use t4a_pdf::{FieldMap, PrintedForm, Value, assemble, fill, load};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_map(form: &str) -> FieldMap {
    FieldMap::parse(
        &std::fs::read_to_string(root().join(format!("forms/2025/{form}.fields.toml"))).unwrap(),
    )
    .unwrap()
}

fn fill_and_flatten(form: &str, values: &BTreeMap<String, Value>) -> PrintedForm {
    let map = load_map(form);
    let doc = load(root().join(&map.pdf)).unwrap();
    fill(doc, &map, values).unwrap().flatten().unwrap()
}

fn fill_pii_baseline(values: &mut BTreeMap<String, Value>, map: &FieldMap) {
    for f in &map.fields {
        if !f.pii {
            continue;
        }
        match f.kind {
            t4a_pdf::FieldKind::Ssn => {
                values.insert(f.id.clone(), Value::Text("000000001".into()));
            }
            t4a_pdf::FieldKind::Text => {
                values.insert(f.id.clone(), Value::Text("X".into()));
            }
            _ => {}
        }
    }
}

#[test]
fn round_trip_fills_flattens_and_extracts_all_nine_newly_embedded_forms() {
    let us_forms: Vec<(&str, Vec<(&str, Value)>)> = vec![
        (
            "f1040v",
            vec![("us.f1040v.l3", Value::Money(Money::from_dollars(1234)))],
        ),
        (
            "scheic",
            vec![("us.scheic.l4a.0.yes", Value::Checkbox(true))],
        ),
        (
            "f2210",
            vec![
                ("us.f2210.l1", Value::Money(Money::from_dollars(4500))),
                ("us.f2210.l9.more_no", Value::Checkbox(true)),
                ("us.f2210.l10.a", Value::Money(Money::from_dollars(900))),
            ],
        ),
        (
            "f5329",
            vec![
                (
                    "us.f5329.taxpayer.l1",
                    Value::Money(Money::from_dollars(2500)),
                ),
                (
                    "us.f5329.taxpayer.l42",
                    Value::Money(Money::from_dollars(400)),
                ),
            ],
        ),
        (
            "f6251",
            vec![
                ("us.f6251.l1a", Value::Money(Money::from_dollars(82000))),
                ("us.f6251.l12", Value::Money(Money::from_dollars(15000))),
            ],
        ),
        (
            "f7206",
            vec![("us.f7206.0.l1", Value::Money(Money::from_dollars(6400)))],
        ),
        (
            "f8880",
            vec![
                ("us.f8880.l1.a", Value::Money(Money::from_dollars(1800))),
                ("us.f8880.l11.ws1", Value::Money(Money::from_dollars(950))),
            ],
        ),
    ];

    let mut us_printed = Vec::new();
    for (form, entries) in &us_forms {
        let map = load_map(form);
        let mut values = BTreeMap::new();
        fill_pii_baseline(&mut values, &map);
        for (id, v) in entries {
            values.insert((*id).to_string(), v.clone());
        }
        us_printed.push(fill_and_flatten(form, &values));
    }

    let us_doc = assemble(
        "us",
        us_printed,
        &t4a_pdf::Cover {
            mailing_address: vec!["Internal Revenue Service".into()],
            attachments: vec![],
        },
    )
    .unwrap();
    let us_out = extract_document(&us_doc).unwrap();
    assert_eq!(
        us_out.values.get("us.f1040v.l3").map(String::as_str),
        Some("1234.00")
    );
    assert_eq!(
        us_out.values.get("us.scheic.l4a.0.yes").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        us_out.values.get("us.f2210.l1").map(String::as_str),
        Some("4500")
    );
    assert_eq!(
        us_out.values.get("us.f2210.l9.more_no").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        us_out.values.get("us.f2210.l10.a").map(String::as_str),
        Some("900")
    );
    assert_eq!(
        us_out
            .values
            .get("us.f5329.taxpayer.l1")
            .map(String::as_str),
        Some("2500")
    );
    assert_eq!(
        us_out
            .values
            .get("us.f5329.taxpayer.l42")
            .map(String::as_str),
        Some("400")
    );
    assert_eq!(
        us_out.values.get("us.f6251.l1a").map(String::as_str),
        Some("82000")
    );
    assert_eq!(
        us_out.values.get("us.f6251.l12").map(String::as_str),
        Some("15000")
    );
    assert_eq!(
        us_out.values.get("us.f7206.0.l1").map(String::as_str),
        Some("6400")
    );
    assert_eq!(
        us_out.values.get("us.f8880.l1.a").map(String::as_str),
        Some("1800")
    );
    assert_eq!(
        us_out.values.get("us.f8880.l11.ws1").map(String::as_str),
        Some("950")
    );
    assert!(!us_out.values.keys().any(|k| k.starts_with("id.")));

    let ca_forms: Vec<(&str, Vec<(&str, Value)>)> = vec![
        (
            "f3506",
            vec![
                ("ca.f3506.l4", Value::Money(Money::from_dollars(3200))),
                ("ca.f3506.l13", Value::Money(Money::from_dollars(1500))),
            ],
        ),
        (
            "f5805",
            vec![
                ("ca.f5805.l1", Value::Money(Money::from_dollars(4100))),
                ("ca.f5805.l2", Value::Money(Money::from_dollars(3700))),
            ],
        ),
    ];

    let mut ca_printed = Vec::new();
    for (form, entries) in &ca_forms {
        let map = load_map(form);
        let mut values = BTreeMap::new();
        fill_pii_baseline(&mut values, &map);
        for (id, v) in entries {
            values.insert((*id).to_string(), v.clone());
        }
        ca_printed.push(fill_and_flatten(form, &values));
    }
    let ca_doc = assemble(
        "ca",
        ca_printed,
        &t4a_pdf::Cover {
            mailing_address: vec!["Franchise Tax Board".into()],
            attachments: vec![],
        },
    )
    .unwrap();
    let ca_out = extract_document(&ca_doc).unwrap();
    assert_eq!(
        ca_out.values.get("ca.f3506.l4").map(String::as_str),
        Some("3200")
    );
    assert_eq!(
        ca_out.values.get("ca.f3506.l13").map(String::as_str),
        Some("1500")
    );
    assert_eq!(
        ca_out.values.get("ca.f5805.l1").map(String::as_str),
        Some("4100")
    );
    assert_eq!(
        ca_out.values.get("ca.f5805.l2").map(String::as_str),
        Some("3700")
    );
    assert!(!ca_out.values.keys().any(|k| k.starts_with("id.")));
}

#[test]
fn f5329_copies_are_not_deduplicated_even_with_identical_dollar_amounts() {
    let f5329_map = load_map("f5329");
    let mut tp = BTreeMap::new();
    tp.insert("id.taxpayer.name".into(), Value::Text("Alex Mercer".into()));
    tp.insert(
        "us.f5329.taxpayer.l1".into(),
        Value::Money(Money::from_dollars(1000)),
    );
    let mut sp = BTreeMap::new();
    sp.insert(
        "id.taxpayer.name".into(),
        Value::Text("Jordan Mercer".into()),
    );
    sp.insert(
        "us.f5329.taxpayer.l1".into(),
        Value::Money(Money::from_dollars(1000)),
    );

    let p1 = fill(load(root().join(&f5329_map.pdf)).unwrap(), &f5329_map, &tp)
        .unwrap()
        .flatten()
        .unwrap();
    let p2 = fill(load(root().join(&f5329_map.pdf)).unwrap(), &f5329_map, &sp)
        .unwrap()
        .flatten()
        .unwrap();

    let assembled = assemble(
        "us",
        vec![p1, p2],
        &t4a_pdf::Cover {
            mailing_address: vec!["Internal Revenue Service".into()],
            attachments: vec![],
        },
    )
    .unwrap();
    let out = extract_document(&assembled).unwrap();
    assert_eq!(out.duplicate_pages_skipped, 0);
    assert_eq!(out.per_form_page_counts.get("f5329").copied(), Some(4));
    assert_eq!(
        out.values.get("us.f5329.taxpayer.l1").map(String::as_str),
        Some("1000")
    );
}
