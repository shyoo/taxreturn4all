use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use lopdf::Document;
use sha2::{Digest, Sha256};
use t4a_money::Money;
use t4a_pdf::{Cover, FieldKind, FieldMap, Value, assemble, fill, inspect, read_values};

fn inner_thread_count() -> usize {
    std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

fn run_parallel<T: Sync>(items: &[T], work: impl Fn(&T) + Sync) {
    if items.is_empty() {
        return;
    }
    let workers = inner_thread_count().min(items.len());
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= items.len() {
                            break;
                        }
                        work(&items[idx]);
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn maps() -> &'static [FieldMap] {
    static MAPS: OnceLock<Vec<FieldMap>> = OnceLock::new();
    MAPS.get_or_init(|| {
        let mut paths = std::fs::read_dir(root().join("forms/2025"))
            .unwrap()
            .map(|p| p.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "toml"))
            .collect::<Vec<_>>();
        paths.sort();
        paths
            .iter()
            .map(|p| FieldMap::parse(&std::fs::read_to_string(p).unwrap()).unwrap())
            .collect()
    })
}
fn resolve_pdf(map: &FieldMap) -> PathBuf {
    if let Some(rel) = map.pdf.strip_prefix("research/cache/") {
        let bundled = root().join("forms/official/2025").join(rel);
        if bundled.exists() {
            return bundled;
        }
    }
    let direct = root().join(&map.pdf);
    if direct.exists() {
        return direct;
    }
    if let Some(rel) = map.pdf.strip_prefix("research/cache/")
        && let Ok(cache_dir) = std::env::var("T4A_CACHE_DIR")
    {
        let from_cache = PathBuf::from(cache_dir).join(rel);
        if from_cache.exists() {
            return from_cache;
        }
    }
    direct
}
fn require_research_cache() -> bool {
    std::env::var("T4A_REQUIRE_RESEARCH_CACHE").is_ok_and(|v| v == "1")
}
fn load_shared(path: &Path) -> Arc<Document> {
    static SHARED_CACHE: OnceLock<RwLock<HashMap<PathBuf, Arc<Document>>>> = OnceLock::new();
    let cache = SHARED_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(doc) = cache.read().unwrap().get(path) {
        return Arc::clone(doc);
    }
    let doc = Arc::new(t4a_pdf::load(path).unwrap());
    let mut guard = cache.write().unwrap();
    let entry = guard
        .entry(path.to_path_buf())
        .or_insert_with(|| Arc::clone(&doc));
    Arc::clone(entry)
}
fn try_load_shared(map: &FieldMap) -> Option<Arc<Document>> {
    let path = resolve_pdf(map);
    if map.pdf.starts_with("research/cache/") && !path.exists() && !require_research_cache() {
        eprintln!(
            "skipping {} ({}): missing optional research/cache file",
            map.form, map.pdf
        );
        return None;
    }
    Some(load_shared(&path))
}
fn try_load(map: &FieldMap) -> Option<Document> {
    try_load_shared(map).map(|doc| (*doc).clone())
}
fn load(map: &FieldMap) -> Document {
    (*load_shared(&resolve_pdf(map))).clone()
}

#[test]
fn all_official_blanks_match_registered_sources_and_edition() {
    let registry: toml::Value = toml::from_str(
        &std::fs::read_to_string(root().join("research/sources/forms-2025.toml")).unwrap(),
    )
    .unwrap();
    let sources = registry["source"].as_array().unwrap();
    assert_eq!(sources.len(), 36);
    run_parallel(sources, |source| {
        assert_eq!(source["revision"].as_str(), Some("2025"));
        let url = source["url"].as_str().unwrap();
        assert!(
            url.starts_with("https://www.irs.gov/") || url.starts_with("https://www.ftb.ca.gov/")
        );
        let id = source["id"].as_str().unwrap();
        let form = id.split('.').nth(2).unwrap();
        let path = root().join(format!("forms/official/2025/{form}.pdf"));
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            source["sha256"].as_str().unwrap(),
            "{form}"
        );
        let doc = load_shared(&path);
        assert!(
            doc.extract_text(&[1]).unwrap().contains("2025"),
            "{form} edition"
        );
        assert!(!inspect(&doc).unwrap().is_empty(), "{form} is fillable");
    });
    let rental_registry: toml::Value = toml::from_str(
        &std::fs::read_to_string(root().join("research/sources/fed-rental-2025.toml")).unwrap(),
    )
    .unwrap();
    let rental_sources = rental_registry["source"].as_array().unwrap();
    let core_registry: toml::Value = toml::from_str(
        &std::fs::read_to_string(root().join("research/sources/fed-core-2025.toml")).unwrap(),
    )
    .unwrap();
    let core_sources = core_registry["source"].as_array().unwrap();
    let ca_registry: toml::Value = toml::from_str(
        &std::fs::read_to_string(root().join("research/sources/ca-2025.toml")).unwrap(),
    )
    .unwrap();
    let ca_sources = ca_registry["source"].as_array().unwrap();
    let amend_registry: toml::Value = toml::from_str(
        &std::fs::read_to_string(root().join("research/sources/us-1040x-params.toml")).unwrap(),
    )
    .unwrap();
    let amend_sources = amend_registry["source"].as_array().unwrap();
    let all_maps = maps();
    let mut state_registries: BTreeMap<String, Vec<toml::Value>> = BTreeMap::new();
    for map in all_maps {
        if map.jurisdiction != "us" && map.pdf.starts_with("research/cache/") {
            state_registries
                .entry(map.jurisdiction.clone())
                .or_insert_with(|| {
                    let sources_dir = root().join("research/sources");
                    let prefix = format!("{}-", map.jurisdiction);
                    let mut paths: Vec<PathBuf> = std::fs::read_dir(&sources_dir)
                        .unwrap()
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| {
                            p.extension().is_some_and(|ext| ext == "toml")
                                && p.file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| n.starts_with(&prefix))
                        })
                        .collect();
                    paths.sort();
                    assert!(
                        !paths.is_empty(),
                        "missing source registry for {}",
                        map.jurisdiction
                    );
                    let mut entries = Vec::new();
                    for path in paths {
                        let reg: toml::Value =
                            toml::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| {
                                panic!("failed reading source registry {}: {e}", path.display())
                            }))
                            .unwrap();
                        if let Some(arr) = reg.get("source").and_then(toml::Value::as_array) {
                            entries.extend(arr.iter().cloned());
                        }
                    }
                    entries
                });
        }
    }

    run_parallel(all_maps, |map| {
        if map.jurisdiction != "us" && map.pdf.starts_with("research/cache/") {
            let jur_sources = &state_registries[&map.jurisdiction];
            let source = jur_sources
                .iter()
                .find(|s| s["id"].as_str() == Some(&map.source))
                .unwrap_or_else(|| panic!("missing {} source {}", map.jurisdiction, map.source));
            let path = resolve_pdf(map);
            if map.pdf.starts_with("research/cache/") && !path.exists() && !require_research_cache()
            {
                eprintln!(
                    "skipping {} ({}): missing optional research/cache file",
                    map.form, map.pdf
                );
                return;
            }
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                source["sha256"].as_str().unwrap(),
                "{}",
                map.form
            );
            let doc = load_shared(&path);
            assert!(
                source["title"].as_str().unwrap().contains("2025")
                    || source["revision"]
                        .as_str()
                        .is_some_and(|r| r.contains("2025")),
                "{} source title/revision contains 2025 in {}-2025.toml",
                map.form,
                map.jurisdiction
            );
            if map.overlay {
                assert!(
                    inspect(&doc).unwrap().is_empty(),
                    "{} has unexpected AcroForm widgets for an overlay map",
                    map.form
                );
            } else {
                assert!(
                    !inspect(&doc).unwrap().is_empty(),
                    "{} is fillable",
                    map.form
                );
            }
        } else if let Some(source) = rental_sources
            .iter()
            .chain(core_sources.iter())
            .chain(ca_sources.iter())
            .chain(amend_sources.iter())
            .find(|s| s["id"].as_str() == Some(&map.source))
        {
            let path = resolve_pdf(map);
            if map.pdf.starts_with("research/cache/") && !path.exists() && !require_research_cache()
            {
                eprintln!(
                    "skipping {} ({}): missing optional research/cache file",
                    map.form, map.pdf
                );
                return;
            }
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                source["sha256"].as_str().unwrap(),
                "{}",
                map.form
            );
            let doc = load_shared(&path);
            assert!(
                doc.extract_text(&[1]).unwrap().contains("2025"),
                "{} edition",
                map.form
            );
            if map.overlay {
                assert!(
                    inspect(&doc).unwrap().is_empty(),
                    "{} has unexpected AcroForm widgets for an overlay map",
                    map.form
                );
            } else {
                assert!(
                    !inspect(&doc).unwrap().is_empty(),
                    "{} is fillable",
                    map.form
                );
            }
        } else {
            assert!(
                sources
                    .iter()
                    .any(|s| s["id"].as_str() == Some(&map.source)),
                "missing official source for {}",
                map.form
            );
        }
    });
}

#[test]
fn california_radio_groups_and_separate_package() {
    let maps = maps();
    let map = maps.iter().find(|m| m.form == "f540").unwrap();
    let mut values = BTreeMap::from([
        ("ca.f540.l1.single".into(), Value::Checkbox(true)),
        ("ca.f540.l2.joint".into(), Value::Checkbox(false)),
        ("ca.f540.l15".into(), Value::Money(Money::from_dollars(-42))),
    ]);
    let filled = fill(load(map), map, &values).unwrap();
    let stored = read_values(filled.document(), map).unwrap();
    assert_eq!(stored["ca.f540.l1.single"], "true");
    assert_eq!(stored["ca.f540.l2.joint"], "false");
    assert_eq!(stored["ca.f540.l15"], "(42)");
    let forms = vec![filled.flatten().unwrap()];
    let cover = Cover {
        mailing_address: vec!["SYNTHETIC MAILING ADDRESS".into()],
        attachments: vec![],
    };
    let doc = assemble("ca", forms, &cover).unwrap();
    assert_eq!(doc.get_pages().len(), 7);
    assert!(doc.extract_text(&[3]).unwrap().contains("(42)"));
    values.insert("ca.f540.l2.joint".into(), Value::Checkbox(true));
    assert!(fill(load(map), map, &values).is_err());
}

#[test]
fn sequence_suffixes_sort_after_their_numeric_form() {
    let maps = maps();
    let forms = ["sch2", "f8949", "sch1a", "schd", "sch1"]
        .iter()
        .map(|name| {
            let m = maps
                .iter()
                .find(|m| m.jurisdiction == "us" && m.form == *name)
                .unwrap();
            fill(load(m), m, &BTreeMap::new())
                .unwrap()
                .flatten()
                .unwrap()
        })
        .collect();
    let cover = Cover {
        mailing_address: vec!["SYNTHETIC MAILING ADDRESS".into()],
        attachments: vec![],
    };
    let package = assemble("us", forms, &cover).unwrap();
    let text = package.extract_text(&[1]).unwrap();
    let offsets =
        ["sch1\n", "sch1a\n", "sch2\n", "schd\n", "f8949\n"].map(|s| text.find(s).unwrap());
    assert!(offsets.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn every_mapping_exists_with_exact_geometry_and_valid_ids() {
    let maps = maps();
    for required in [
        "f1040", "sch1", "sch2", "sch3", "scha", "schb", "schd", "f8949",
    ] {
        assert!(
            maps.iter()
                .any(|m| m.jurisdiction == "us" && m.form == required && m.complete),
            "missing complete {required}"
        );
    }
    run_parallel(maps, |map| {
        let Some(doc) = try_load_shared(map) else {
            return;
        };
        map.validate(&doc)
            .unwrap_or_else(|e| panic!("{}: {e}", map.form));
    });
}

#[test]
fn all_mapped_values_survive_save_reload_and_flatten_into_text() {
    run_parallel(maps(), |map| {
        let mut values = BTreeMap::new();
        for m in &map.fields {
            values.insert(
                m.id.clone(),
                match m.kind {
                    FieldKind::Checkbox => Value::Checkbox(false),
                    FieldKind::MoneyDollars | FieldKind::MoneyCents => {
                        Value::Money(Money::from_dollars(42))
                    }
                    FieldKind::Ssn => Value::Text("000000000".into()),
                    _ => Value::Text("7".into()),
                },
            );
        }
        let Some(doc) = try_load(map) else {
            return;
        };
        let filled = fill(doc, map, &values).unwrap_or_else(|e| panic!("{}: {e}", map.form));
        let mut bytes = Vec::new();
        filled.document().clone().save_to(&mut bytes).unwrap();
        let reread = Document::load_mem(&bytes).unwrap();
        if map.overlay {
            assert!(read_values(&reread, map).is_err());
        } else {
            let stored = read_values(&reread, map).unwrap();
            assert_eq!(stored.len(), map.fields.len());
            for m in &map.fields {
                let expected = match m.kind {
                    FieldKind::Checkbox => "false",
                    FieldKind::MoneyDollars => "42",
                    FieldKind::MoneyCents => "42.00",
                    FieldKind::Ssn => "000000000",
                    _ => "7",
                };
                assert_eq!(stored[&m.id], expected, "{} {}", map.form, m.id);
            }
            if map.fields.iter().any(|m| m.kind != FieldKind::Checkbox) {
                assert!(
                    fill(reread, map, &values).is_err(),
                    "{}: filled PDF must be rejected on refill",
                    map.form
                );
            }
        }
        let printed = filled.flatten().unwrap();
        let mut bytes = Vec::new();
        printed.into_document().save_to(&mut bytes).unwrap();
        let flat = Document::load_mem(&bytes).unwrap();
        assert!(!flat.catalog().unwrap().has(b"AcroForm"));
        assert!(inspect(&flat).unwrap().is_empty());
        if map.overlay && !map.fields.is_empty() {
            assert!(
                fill(flat.clone(), map, &values).is_err(),
                "{}: flattened overlay PDF must be rejected on refill",
                map.form
            );
        }
        let mapped_pages: BTreeSet<u32> = map.fields.iter().map(|m| m.page).collect();
        for page in &mapped_pages {
            let extracted_text = match flat.extract_text(&[*page]) {
                Ok(text) => Some(text),
                // Official DOR blanks like AR1000F, KS K-40, and AZ Form 140 carry background Type0
                // fonts with missing/unparseable /ToUnicode CMaps; `rendered` below still
                // verifies our Type1 Tj text layer.
                Err(err)
                    if matches!(&err, lopdf::Error::DictKey(k) if k == "ToUnicode")
                        || err.to_string().contains("ToUnicode") =>
                {
                    None
                }
                Err(err) => panic!("{} page {page}: {err}", map.form),
            };
            let expected = map
                .fields
                .iter()
                .filter(|m| m.page == *page && m.kind != FieldKind::Checkbox)
                .count();
            // Each populated field is a separate Tj, so ensure all are in the text layer.
            let content = flat
                .get_and_decode_page_content(flat.get_pages()[page])
                .unwrap();
            let rendered = content
                .operations
                .iter()
                .filter(|op| {
                    op.operator == "Tj"
                        && op.operands.first().is_some_and(|o| {
                            o.as_str().is_ok_and(|s| {
                                [b"7".as_slice(), b"42", b"42.00", b"000000000"].contains(&s)
                            })
                        })
                })
                .count();
            assert!(
                rendered >= expected,
                "{} page {page}: {rendered} < {expected}",
                map.form
            );
            let has_ssn = map
                .fields
                .iter()
                .any(|m| m.page == *page && m.kind == FieldKind::Ssn);
            let has_non_ssn = map.fields.iter().any(|m| {
                m.page == *page && !matches!(m.kind, FieldKind::Checkbox | FieldKind::Ssn)
            });
            if let Some(text) = extracted_text {
                if has_non_ssn {
                    assert!(
                        text.contains('7') || text.contains("42"),
                        "{} page {page}: missing '7' or \"42\" in extracted text",
                        map.form
                    );
                }
                if has_ssn {
                    assert!(
                        text.contains("000000000") || text.contains('0'),
                        "{} page {page}: missing SSN digits in extracted text",
                        map.form
                    );
                }
            }
        }
    });
}

#[test]
fn money_rounding_negatives_checks_and_rejections() {
    let map = maps()
        .iter()
        .find(|m| m.jurisdiction == "us" && m.form == "f1040")
        .unwrap();
    let values = BTreeMap::from([
        (
            "us.f1040.l1a".into(),
            Value::Money(Money::from_cents(123450)),
        ),
        (
            "us.f1040.l7a".into(),
            Value::Money(Money::from_cents(-123450)),
        ),
        ("us.f1040.l0.filing.single".into(), Value::Checkbox(true)),
    ]);
    let filled = fill(load(map), map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[1])
        .unwrap();
    assert!(text.contains("1235"));
    assert!(text.contains("-1235"));
    assert!(text.contains('X'));
    for values in [
        BTreeMap::from([("us.f1040.l999".into(), Value::Money(Money::ZERO))]),
        BTreeMap::from([("us.f1040.l1a".into(), Value::Text("42".into()))]),
        BTreeMap::from([("id.taxpayer.name.first".into(), Value::Text("\n".into()))]),
        BTreeMap::from([(
            "id.taxpayer.name.first".into(),
            Value::Text("a".repeat(500)),
        )]),
    ] {
        assert!(fill(load(map), map, &values).is_err());
    }
}

#[test]
fn assembly_is_sorted_and_rejects_mixed_jurisdictions() {
    let maps = maps();
    let make = |name| {
        let m = maps
            .iter()
            .find(|m| m.jurisdiction == "us" && m.form == name)
            .unwrap();
        fill(load(m), m, &BTreeMap::new())
            .unwrap()
            .flatten()
            .unwrap()
    };
    let cover = Cover {
        mailing_address: vec!["ADDRESS PROVIDED BY CALLER".into()],
        attachments: vec!["Attach wage statements as instructed.".into()],
    };
    let package = assemble(
        "us",
        vec![make("schb"), make("f1040"), make("sch1")],
        &cover,
    )
    .unwrap();
    assert_eq!(package.get_pages().len(), 6);
    assert!(
        package
            .extract_text(&[1])
            .unwrap()
            .contains("Sign and date")
    );
    assert!(
        package
            .extract_text(&[4])
            .unwrap()
            .contains("Additional Income")
    );
    assert!(
        package
            .extract_text(&[6])
            .unwrap()
            .contains("Interest and Ordinary Dividends")
    );
    assert!(assemble("ca", vec![make("f1040")], &cover).is_err());
}

#[test]
fn negative_number_formatting_with_citations() {
    let maps = maps();

    // 1. Form 8949 col (g) and (h) require parentheses for negative adjustments / loss
    // Citation: IRS Form 8949 Instructions (2025) pp. 8, 11 ("enter it as a negative amount using parentheses")
    let f8949_map = maps.iter().find(|m| m.form == "f8949").unwrap();
    let values = BTreeMap::from([
        (
            "us.f8949.short.l1.0.g".into(),
            Value::Money(Money::from_dollars(-1235)),
        ),
        (
            "us.f8949.short.l1.0.h".into(),
            Value::Money(Money::from_dollars(-4500)),
        ),
    ]);
    let filled = fill(load(f8949_map), f8949_map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[1])
        .unwrap();
    assert!(
        text.contains("(1235)"),
        "f8949 col g negative in parentheses"
    );
    assert!(
        text.contains("(4500)"),
        "f8949 col h negative in parentheses"
    );

    // 2. California Form 540 line 18 (taxable income) and line 15 require parentheses
    // Citation: FTB 540 Booklet (2025) p. 13 ("If California taxable income is a negative amount, enter the amount in parentheses.")
    let f540_map = maps.iter().find(|m| m.form == "f540").unwrap();
    let values = BTreeMap::from([
        (
            "ca.f540.l15".into(),
            Value::Money(Money::from_dollars(-1235)),
        ),
        (
            "ca.f540.l18".into(),
            Value::Money(Money::from_dollars(-8900)),
        ),
    ]);
    let filled = fill(load(f540_map), f540_map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[2])
        .unwrap();
    assert!(
        text.contains("(1235)"),
        "f540 line 15 negative in parentheses"
    );
    assert!(
        text.contains("(8900)"),
        "f540 line 18 negative in parentheses"
    );

    // 3. Schedule 1 line 8a (preprinted parentheses: emit magnitude)
    // Citation: IRS Form 1040 Schedule 1 (2025) line 8a (official form preprints "( )")
    let sch1_map = maps
        .iter()
        .find(|m| m.jurisdiction == "us" && m.form == "sch1")
        .unwrap();
    let values = BTreeMap::from([(
        "us.sch1.l8a".into(),
        Value::Money(Money::from_dollars(-1235)),
    )]);
    let filled = fill(load(sch1_map), sch1_map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[1])
        .unwrap();
    assert!(
        text.contains("1235"),
        "sch1 line 8a preprinted parentheses emits magnitude"
    );
    assert!(
        !text.contains("-1235"),
        "sch1 line 8a should not emit minus sign inside preprinted parentheses"
    );

    // 4. Form 6251 line 2b (preprinted parentheses: emit magnitude)
    // Citation: IRS Form 6251 (2025) line 2b (official form preprints "( )" for refund)
    let f6251_map = maps.iter().find(|m| m.form == "f6251").unwrap();
    let values = BTreeMap::from([(
        "us.f6251.l2b".into(),
        Value::Money(Money::from_dollars(-1235)),
    )]);
    let filled = fill(load(f6251_map), f6251_map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[1])
        .unwrap();
    assert!(
        text.contains("1235"),
        "f6251 line 2b preprinted parentheses emits magnitude"
    );
    assert!(
        !text.contains("-1235"),
        "f6251 line 2b should not emit minus sign inside preprinted parentheses"
    );

    // 5. Form 1040 line 7a (minus sign otherwise)
    // Citation: IRS Form 1040 Instructions (2025) p. 33 ("enter negative amounts with a minus sign")
    let f1040_map = maps
        .iter()
        .find(|m| m.jurisdiction == "us" && m.form == "f1040")
        .unwrap();
    let values = BTreeMap::from([(
        "us.f1040.l7a".into(),
        Value::Money(Money::from_dollars(-1235)),
    )]);
    let filled = fill(load(f1040_map), f1040_map, &values).unwrap();
    let text = filled
        .flatten()
        .unwrap()
        .document()
        .extract_text(&[1])
        .unwrap();
    assert!(
        text.contains("-1235"),
        "f1040 line 7a negative formats with minus sign"
    );
}

#[test]
fn accented_latin_names_round_trip_and_non_winansi_fails() {
    let map = maps()
        .iter()
        .find(|m| m.jurisdiction == "us" && m.form == "f1040")
        .unwrap();
    let values = BTreeMap::from([
        (
            "id.taxpayer.name.first".into(),
            Value::Text("José François".into()),
        ),
        (
            "id.taxpayer.name.last".into(),
            Value::Text("Müller-García €100—‘ok’".into()),
        ),
    ]);
    let filled = fill(load(map), map, &values).unwrap();
    let mut pre_flatten_bytes = Vec::new();
    filled
        .document()
        .clone()
        .save_to(&mut pre_flatten_bytes)
        .unwrap();
    let reread = Document::load_mem(&pre_flatten_bytes).unwrap();
    let stored = read_values(&reread, map).unwrap();
    assert_eq!(stored["id.taxpayer.name.first"], "José François");
    assert_eq!(stored["id.taxpayer.name.last"], "Müller-García €100—‘ok’");

    let printed = filled.flatten().unwrap();
    let mut flat_bytes = Vec::new();
    printed.into_document().save_to(&mut flat_bytes).unwrap();
    let flat = Document::load_mem(&flat_bytes).unwrap();
    let text = flat.extract_text(&[1]).unwrap();
    assert!(text.contains("José François"));
    assert!(text.contains("Müller-García €100—‘ok’"));

    for bad in ["田中", "😀", "\u{0081}", "José\nGarcía"] {
        let bad_values =
            BTreeMap::from([("id.taxpayer.name.first".into(), Value::Text(bad.into()))]);
        assert!(
            fill(load(map), map, &bad_values).is_err(),
            "non-WinAnsi {bad:?} must fail"
        );
    }
}

#[test]
fn flattened_f1040_strips_cyan_dropout_background() {
    let map = maps()
        .iter()
        .find(|m| m.jurisdiction == "us" && m.form == "f1040")
        .unwrap();
    let values = BTreeMap::from([
        ("id.taxpayer.name.first".into(), Value::Text("Alex".into())),
        (
            "us.f1040.l1a".into(),
            Value::Money(Money::from_dollars(1234)),
        ),
    ]);
    let printed = fill(load(map), map, &values).unwrap().flatten().unwrap();
    let mut flat_bytes = Vec::new();
    printed.into_document().save_to(&mut flat_bytes).unwrap();
    let flat = Document::load_mem(&flat_bytes).unwrap();
    let text = flat.extract_text(&[1]).unwrap();
    assert!(text.contains("Alex"));
    assert!(text.contains("1234"));
    for (&page_num, &page_id) in &flat.get_pages() {
        let content_bytes = flat.get_page_content(page_id).unwrap();
        let decoded = lopdf::content::Content::decode(&content_bytes).unwrap();
        let has_cyan = decoded.operations.iter().any(|op| {
            if op.operator != "rg" || op.operands.len() != 3 {
                return false;
            }
            let as_f = |o: &lopdf::Object| match o {
                lopdf::Object::Real(v) => Some(*v),
                lopdf::Object::Integer(v) => Some(*v as f32),
                _ => None,
            };
            matches!((as_f(&op.operands[0]), as_f(&op.operands[1]), as_f(&op.operands[2])),
                (Some(r), Some(g), Some(b))
                if (r - 0.863).abs() < 0.01 && (g - 1.0).abs() < 0.01 && (b - 0.984).abs() < 0.01)
        });
        assert!(
            !has_cyan,
            "flattened Form 1040 page {page_num} still contains cyan dropout fill"
        );
    }
}

#[test]
fn merge_documents_preserves_oc_properties_for_off_layers() {
    let f3885a_map = maps()
        .iter()
        .find(|m| m.jurisdiction == "ca" && m.form == "f3885a")
        .unwrap();
    let f540_map = maps()
        .iter()
        .find(|m| m.jurisdiction == "ca" && m.form == "f540")
        .unwrap();
    let d1 = fill(load(f540_map), f540_map, &BTreeMap::new())
        .unwrap()
        .flatten()
        .unwrap()
        .into_document();
    let d2 = fill(load(f3885a_map), f3885a_map, &BTreeMap::new())
        .unwrap()
        .flatten()
        .unwrap()
        .into_document();
    let merged = t4a_pdf::merge_documents(vec![d1, d2]).unwrap();
    let catalog = merged.catalog().unwrap();
    let oc_props = catalog
        .get(b"OCProperties")
        .expect("merged catalog must preserve OCProperties")
        .as_dict()
        .unwrap();
    let ocgs = oc_props.get(b"OCGs").unwrap().as_array().unwrap();
    assert!(!ocgs.is_empty(), "OCGs array must be non-empty");
    let d_cfg = oc_props.get(b"D").unwrap().as_dict().unwrap();
    let off = d_cfg.get(b"OFF").unwrap().as_array().unwrap();
    assert!(
        !off.is_empty(),
        "Guides and Grids OFF layer must stay OFF after merge"
    );
}
