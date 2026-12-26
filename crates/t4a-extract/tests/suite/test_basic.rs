use lopdf::Document;
use std::path::PathBuf;
use t4a_extract::{classify_page, extract_page_tokens};
use t4a_pdf::FieldMap;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const EXTRACTOR_SUPPORTED_FORMS: &[&str] = &[
    "f1040", "f1040sr", "f1040v", "sch1", "sch1a", "sch2", "sch3", "scha", "schb", "schc", "schd",
    "sche", "scheic", "schse", "sch8812", "f2210", "f2441", "f4562", "f5329", "f6251", "f7206",
    "f8283", "f8582", "f8606", "f8863", "f8880", "f8889", "f8949", "f8959", "f8960", "f8995",
    "f1116", "f540", "f540nr", "schca", "schcanr", "f3506", "f3514", "f3532", "f3801", "f3885a",
    "f5805", "it201", "it201v", "it2", "it1099r", "it196", "it203", "it203b", "it203att", "it209",
    "it2105_9", "it213", "it214", "it215", "it216", "it225", "it227", "it272", "it360_1", "y203",
    "it112r", "it201att",
];

fn resolve_optional_pdf(rel: &str) -> Option<PathBuf> {
    if let Some(cache_rel) = rel.strip_prefix("research/cache/") {
        let bundled = root().join("forms/official/2025").join(cache_rel);
        if bundled.exists() {
            return Some(bundled);
        }
    }
    let mut pdf_path = root().join(rel);
    if !pdf_path.exists() {
        let alt = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel);
        if alt.exists() {
            pdf_path = alt;
        } else if let Some(cache_rel) = rel.strip_prefix("research/cache/")
            && let Ok(cache_dir) = std::env::var("T4A_CACHE_DIR")
        {
            let from_cache = PathBuf::from(cache_dir).join(cache_rel);
            if from_cache.exists() {
                pdf_path = from_cache;
            }
        }
    }
    if rel.starts_with("research/cache/")
        && !pdf_path.exists()
        && std::env::var("T4A_REQUIRE_RESEARCH_CACHE").as_deref() != Ok("1")
    {
        eprintln!("skipping {rel}: missing optional research/cache file");
        return None;
    }
    Some(pdf_path)
}

#[test]
fn test_classify_all_forty_one_official_forms() {
    let fields_dir = root().join("forms/2025");
    let mut map_paths = std::fs::read_dir(fields_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "toml"))
        .filter(|p| {
            let stem = p
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .strip_suffix(".fields")
                .unwrap_or("");
            EXTRACTOR_SUPPORTED_FORMS.contains(&stem)
        })
        .collect::<Vec<_>>();
    map_paths.sort();

    assert_eq!(map_paths.len(), 63);

    for map_path in map_paths {
        let content = std::fs::read_to_string(&map_path).unwrap();
        let map = FieldMap::parse(&content).unwrap();
        let Some(pdf_path) = resolve_optional_pdf(&map.pdf) else {
            continue;
        };
        let doc = Document::load(&pdf_path).unwrap();
        let pages = doc.get_pages();

        // Check each page mapped in the field map
        let max_mapped_page = map.fields.iter().map(|f| f.page).max().unwrap_or(1);
        for page_num in 1..=max_mapped_page {
            let page_id = pages[&page_num];
            let tokens = extract_page_tokens(&doc, page_id);
            let classification = classify_page(&tokens, 612.0, 792.0);
            assert!(
                classification.is_some(),
                "Failed to classify {} page {page_num}",
                map.form
            );
            let c = classification.unwrap();
            assert_eq!(
                c.form, map.form,
                "Form mismatch for {} page {page_num}: got {}",
                map.form, c.form
            );
            assert_eq!(
                c.form_page, page_num,
                "Page number mismatch for {} page {page_num}: got {}",
                map.form, c.form_page
            );
        }
    }
}

fn page_map() -> t4a_pdf::FieldMap {
    t4a_pdf::FieldMap::parse(
        r#"
form = "f1040"
jurisdiction = "us"
year = 2025
source = "synthetic"
pdf = "unused.pdf"
sequence = "0"
complete = false

[[fields]]
id = "id.bank.account"
field = "account"
kind = "text"
page = 2
rect = [180.0, 265.0, 424.8, 276.0]
pii = true

[[fields]]
id = "us.f1040.l35a"
field = "refund"
kind = "money-dollars"
page = 2
rect = [180.0, 277.0, 424.8, 288.0]
pii = false

[[fields]]
id = "us.f1040.l0.signature_date"
field = "date"
kind = "date"
page = 2
rect = [500.0, 100.0, 560.0, 110.0]
pii = false
"#,
    )
    .unwrap()
}

#[test]
fn tokens_inside_private_boxes_never_reach_a_money_field() {
    let map = page_map();
    let fields: Vec<_> = map.fields.iter().collect();
    // Inside the account box, but within tolerance of the refund box just above it.
    assert!(t4a_extract::select_field(&fields, 300.0, 275.0, true, false, 5.0).is_none());
    // Date boxes are not on the allowlist even when not marked PII.
    assert!(t4a_extract::select_field(&fields, 530.0, 105.0, true, false, 5.0).is_none());
    // A genuine refund amount still lands.
    let hit = t4a_extract::select_field(&fields, 300.0, 282.0, true, false, 5.0).unwrap();
    assert_eq!(hit.id, "us.f1040.l35a");
}

#[test]
fn only_multi_instance_forms_carry_an_index_on_their_first_page() {
    use t4a_extract::output_line_id;
    assert_eq!(output_line_id("f1040", "us.f1040.l11", 0), "us.f1040.l11");
    assert_eq!(output_line_id("schc", "us.schc.l31", 0), "us.schc.0.l31");
    assert_eq!(output_line_id("schc", "us.schc.l31", 1), "us.schc.1.l31");
    assert_eq!(output_line_id("f8863", "us.f8863.l1", 0), "us.f8863.l1");
    assert_eq!(
        output_line_id("f8863", "us.f8863.student.l27", 0),
        "us.f8863.0.l27"
    );
    assert_eq!(
        output_line_id("f8863", "us.f8863.student.l27", 1),
        "us.f8863.1.l27"
    );
}

#[test]
fn test_round_trip_y203_it112r_it201att() {
    use std::collections::BTreeMap;
    use t4a_extract::extract_document;
    use t4a_money::Money;
    use t4a_pdf::{Value, fill};

    // 1. Form Y-203 round-trip
    {
        let map_path = root().join("forms/2025/y203.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ny.y203.l1".into(),
                Value::Money(Money::from_dollars(24000)),
            );
            values.insert("ny.y203.l4".into(), Value::Money(Money::from_dollars(1000)));
            values.insert("ny.y203.l6".into(), Value::Money(Money::from_dollars(115)));

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(
                extracted.values.get("ny.y203.l1").map(|s| s.as_str()),
                Some("24000")
            );
            assert_eq!(
                extracted.values.get("ny.y203.l4").map(|s| s.as_str()),
                Some("1000")
            );
            assert_eq!(
                extracted.values.get("ny.y203.l6").map(|s| s.as_str()),
                Some("115")
            );
        }
    }

    // 2. Form IT-112-R round-trip
    {
        let map_path = root().join("forms/2025/it112r.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ny.it112r.col_a.l22".into(),
                Value::Money(Money::from_dollars(81000)),
            );
            values.insert(
                "ny.it112r.col_b.l22".into(),
                Value::Money(Money::from_dollars(80000)),
            );
            values.insert(
                "ny.it112r.l24".into(),
                Value::Money(Money::from_dollars(3200)),
            );
            values.insert(
                "ny.it112r.l27".into(),
                Value::Money(Money::from_dollars(3804)),
            );
            values.insert(
                "ny.it112r.l34".into(),
                Value::Money(Money::from_dollars(3200)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(
                extracted
                    .values
                    .get("ny.it112r.col_a.l22")
                    .map(|s| s.as_str()),
                Some("81000")
            );
            assert_eq!(
                extracted
                    .values
                    .get("ny.it112r.col_b.l22")
                    .map(|s| s.as_str()),
                Some("80000")
            );
            assert_eq!(
                extracted.values.get("ny.it112r.l24").map(|s| s.as_str()),
                Some("3200")
            );
            assert_eq!(
                extracted.values.get("ny.it112r.l27").map(|s| s.as_str()),
                Some("3804")
            );
            assert_eq!(
                extracted.values.get("ny.it112r.l34").map(|s| s.as_str()),
                Some("3200")
            );
        }
    }

    // 3. Form IT-201-ATT round-trip
    {
        let map_path = root().join("forms/2025/it201att.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ny.it201att.l7".into(),
                Value::Money(Money::from_dollars(250)),
            );
            values.insert(
                "ny.it201att.l10".into(),
                Value::Money(Money::from_dollars(150)),
            );
            values.insert(
                "ny.it201att.l18".into(),
                Value::Money(Money::from_dollars(400)),
            );
            values.insert(
                "ny.it201att.l30".into(),
                Value::Money(Money::from_dollars(300)),
            );
            values.insert(
                "ny.it201att.l34".into(),
                Value::Money(Money::from_dollars(175)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(
                extracted.values.get("ny.it201att.l7").map(|s| s.as_str()),
                Some("250")
            );
            assert_eq!(
                extracted.values.get("ny.it201att.l10").map(|s| s.as_str()),
                Some("150")
            );
            assert_eq!(
                extracted.values.get("ny.it201att.l18").map(|s| s.as_str()),
                Some("400")
            );
            assert_eq!(
                extracted.values.get("ny.it201att.l30").map(|s| s.as_str()),
                Some("300")
            );
            assert_eq!(
                extracted.values.get("ny.it201att.l34").map(|s| s.as_str()),
                Some("175")
            );
        }
    }
}

#[test]
fn test_round_trip_wave4_forms() {
    use std::collections::BTreeMap;
    use t4a_extract::extract_document;
    use t4a_money::Money;
    use t4a_pdf::{Value, fill};

    // 1. CA Form 540NR round-trip (5 mapped sides)
    {
        let map_path = root().join("forms/2025/f540nr.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert("ca.f540nr.l1.single".into(), Value::Checkbox(true));
            values.insert(
                "ca.f540nr.l13".into(),
                Value::Money(Money::from_dollars(120000)),
            );
            values.insert(
                "ca.f540nr.l19".into(),
                Value::Money(Money::from_dollars(108920)),
            );
            values.insert(
                "ca.f540nr.l32".into(),
                Value::Money(Money::from_dollars(60000)),
            );
            values.insert(
                "ca.f540nr.l42".into(),
                Value::Money(Money::from_dollars(3200)),
            );
            values.insert(
                "ca.f540nr.l74".into(),
                Value::Money(Money::from_dollars(3120)),
            );
            values.insert(
                "ca.f540nr.l81".into(),
                Value::Money(Money::from_dollars(3500)),
            );
            values.insert(
                "ca.f540nr.l101".into(),
                Value::Money(Money::from_dollars(380)),
            );
            values.insert(
                "ca.f540nr.l125".into(),
                Value::Money(Money::from_dollars(380)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("f540nr"), Some(&6));
            assert_eq!(
                extracted
                    .values
                    .get("ca.f540nr.l1.single")
                    .map(|s| s.as_str()),
                Some("true")
            );
            assert_eq!(
                extracted.values.get("ca.f540nr.l13").map(|s| s.as_str()),
                Some("120000")
            );
            assert_eq!(
                extracted.values.get("ca.f540nr.l32").map(|s| s.as_str()),
                Some("60000")
            );
            assert_eq!(
                extracted.values.get("ca.f540nr.l74").map(|s| s.as_str()),
                Some("3120")
            );
            assert_eq!(
                extracted.values.get("ca.f540nr.l125").map(|s| s.as_str()),
                Some("380")
            );
        }
    }

    // 2. CA Schedule CA (540NR) round-trip (5 mapped sides)
    {
        let map_path = root().join("forms/2025/schcanr.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ca.schcanr.l1a.a".into(),
                Value::Money(Money::from_dollars(120000)),
            );
            values.insert(
                "ca.schcanr.l1a.d".into(),
                Value::Money(Money::from_dollars(120000)),
            );
            values.insert(
                "ca.schcanr.l1a.e".into(),
                Value::Money(Money::from_dollars(60000)),
            );
            values.insert(
                "ca.schcanr.s1.l27.d".into(),
                Value::Money(Money::from_dollars(120000)),
            );
            values.insert(
                "ca.schcanr.s1.l27.e".into(),
                Value::Money(Money::from_dollars(60000)),
            );
            values.insert(
                "ca.schcanr.l5".into(),
                Value::Money(Money::from_dollars(54460)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("schcanr"), Some(&5));
            assert_eq!(
                extracted.values.get("ca.schcanr.l1a.e").map(|s| s.as_str()),
                Some("60000")
            );
            assert_eq!(
                extracted
                    .values
                    .get("ca.schcanr.s1.l27.e")
                    .map(|s| s.as_str()),
                Some("60000")
            );
            assert_eq!(
                extracted.values.get("ca.schcanr.l5").map(|s| s.as_str()),
                Some("54460")
            );
        }
    }

    // 3. Federal Form 4562 round-trip (3 pages)
    {
        let map_path = root().join("forms/2025/f4562.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "us.f4562.l12".into(),
                Value::Money(Money::from_dollars(10000)),
            );
            values.insert(
                "us.f4562.l14".into(),
                Value::Money(Money::from_dollars(5000)),
            );
            values.insert(
                "us.f4562.l22".into(),
                Value::Money(Money::from_dollars(15000)),
            );
            values.insert(
                "us.f4562.l44".into(),
                Value::Money(Money::from_dollars(600)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("f4562"), Some(&3));
            assert_eq!(
                extracted.values.get("us.f4562.l12").map(|s| s.as_str()),
                Some("10000")
            );
            assert_eq!(
                extracted.values.get("us.f4562.l22").map(|s| s.as_str()),
                Some("15000")
            );
            assert_eq!(
                extracted.values.get("us.f4562.l44").map(|s| s.as_str()),
                Some("600")
            );
        }
    }

    // 4. Federal Form 8283 round-trip (2 pages, page 1 mapped)
    {
        let map_path = root().join("forms/2025/f8283.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "us.f8283.a.l1.0.basis".into(),
                Value::Money(Money::from_dollars(2000)),
            );
            values.insert(
                "us.f8283.a.l1.0.fmv".into(),
                Value::Money(Money::from_dollars(1200)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("f8283"), Some(&2));
            assert_eq!(
                extracted
                    .values
                    .get("us.f8283.a.l1.0.basis")
                    .map(|s| s.as_str()),
                Some("2000")
            );
            assert_eq!(
                extracted
                    .values
                    .get("us.f8283.a.l1.0.fmv")
                    .map(|s| s.as_str()),
                Some("1200")
            );
        }
    }

    // 5. NY Form IT-2105.9, IT-209, IT-227 round-trips
    {
        let map_path = root().join("forms/2025/it2105_9.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ny.it2105_9.l1".into(),
                Value::Money(Money::from_dollars(4000)),
            );
            values.insert(
                "ny.it2105_9.l21".into(),
                Value::Money(Money::from_dollars(1500)),
            );
            values.insert(
                "ny.it2105_9.l24".into(),
                Value::Money(Money::from_dollars(95)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("it2105_9"), Some(&2));
            assert_eq!(
                extracted.values.get("ny.it2105_9.l24").map(|s| s.as_str()),
                Some("95")
            );
        }
    }
    {
        let map_path = root().join("forms/2025/it209.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert(
                "ny.it209.l16".into(),
                Value::Money(Money::from_dollars(18000)),
            );
            values.insert(
                "ny.it209.l32".into(),
                Value::Money(Money::from_dollars(892)),
            );
            values.insert(
                "ny.it209.l43".into(),
                Value::Money(Money::from_dollars(892)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("it209"), Some(&4));
            assert_eq!(
                extracted.values.get("ny.it209.l16").map(|s| s.as_str()),
                Some("18000")
            );
            assert_eq!(
                extracted.values.get("ny.it209.l32").map(|s| s.as_str()),
                Some("892")
            );
            assert_eq!(
                extracted.values.get("ny.it209.l43").map(|s| s.as_str()),
                Some("892")
            );
        }
    }
    {
        let map_path = root().join("forms/2025/it227.fields.toml");
        let map = FieldMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
        if let Some(pdf_path) = resolve_optional_pdf(&map.pdf) {
            let doc = Document::load(&pdf_path).unwrap();

            let mut values = BTreeMap::new();
            values.insert("ny.it227.l1".into(), Value::Money(Money::from_dollars(25)));
            values.insert(
                "ny.it227.p2.l1".into(),
                Value::Money(Money::from_dollars(25)),
            );

            let printed = fill(doc, &map, &values).unwrap().flatten().unwrap();
            let extracted = extract_document(printed.document()).unwrap();
            assert_eq!(extracted.per_form_page_counts.get("it227"), Some(&2));
            assert_eq!(
                extracted.values.get("ny.it227.l1").map(|s| s.as_str()),
                Some("25")
            );
            assert_eq!(
                extracted.values.get("ny.it227.p2.l1").map(|s| s.as_str()),
                Some("25")
            );
        }
    }
}
