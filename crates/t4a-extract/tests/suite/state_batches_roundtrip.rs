use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use t4a_extract::{extract_document, readable_line_ids};
use t4a_money::Money;
use t4a_pdf::{FieldKind, FieldMap, Value, fill};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const BATCH_FORMS: &[&str] = &[
    "co_dr0104",
    "il1040",
    "in_it40",
    "ma_form1",
    "md502",
    "mn_m1",
    "or40",
    "pa40",
    "ut_tc40",
    "va760",
    "ar1000f",
    "az140",
    "id40",
    "ks_k40",
    "ky740",
    "la_it540",
    "mo1040",
    "ms_80_105",
    "ne_1040n",
    "oh_it1040",
    "hi_n11",
    "nj_1040",
    "ok_511",
    "ri_1040",
    "ri_sch_m",
    "vt_in111",
    "wi_form1",
    "dc_d40",
    "dc_schi",
    "dc_schs",
    "de_pitres",
    "de_pitrss",
    "ga_f500",
    "ia_1040",
    "nd_nd1",
    "al_f40",
    "mi_mi1040",
    "mi_sch1",
    "mi_schedulew",
    "mi_f4884",
    "mt_f2",
    "mt_sch1",
    "nc_d400",
    "nc_schs",
    "nc_scha",
];

#[test]
fn embedded_maps_cover_all_113_2025_field_maps() {
    let readable = readable_line_ids(1).unwrap();
    let forms_dir = root().join("forms/2025");
    let mut disk_maps = Vec::new();
    for entry in std::fs::read_dir(&forms_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().is_some_and(|e| e == "toml") {
            let stem = p
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .strip_suffix(".fields")
                .unwrap()
                .to_string();
            disk_maps.push((stem, p));
        }
    }
    assert_eq!(disk_maps.len(), 117);

    let embedded_forms: BTreeSet<String> = readable.values().cloned().collect();
    for (stem, path) in disk_maps {
        let map = FieldMap::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let has_readable = map.fields.iter().any(|f| {
            !f.pii
                && matches!(
                    f.kind,
                    FieldKind::MoneyDollars | FieldKind::MoneyCents | FieldKind::Checkbox
                )
        });
        if has_readable {
            let expected_key = if stem == "f1040sr" { "f1040" } else { &stem };
            assert!(
                embedded_forms.contains(expected_key),
                "missing embedded extractor map for {stem}"
            );
        }
    }
}

#[test]
fn round_trip_all_45_batch_1_to_6_state_forms_and_strip_pii() {
    assert_eq!(BATCH_FORMS.len(), 45);
    let tested = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let workers = std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .min(BATCH_FORMS.len());

    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut worker_failures = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= BATCH_FORMS.len() {
                            break;
                        }
                        let stem = BATCH_FORMS[idx];
                        let map_path = root().join(format!("forms/2025/{stem}.fields.toml"));
                        let map =
                            FieldMap::parse(&std::fs::read_to_string(&map_path).unwrap()).unwrap();
                        let mut pdf_path =
                            if let Some(rel) = map.pdf.strip_prefix("research/cache/") {
                                let bundled = root().join("forms/official/2025").join(rel);
                                if bundled.exists() {
                                    bundled
                                } else {
                                    root().join(&map.pdf)
                                }
                            } else {
                                root().join(&map.pdf)
                            };
                        if !pdf_path.exists()
                            && let Some(rel) = map.pdf.strip_prefix("research/cache/")
                            && let Ok(cache_dir) = std::env::var("T4A_CACHE_DIR")
                        {
                            pdf_path = PathBuf::from(cache_dir).join(rel);
                        }
                        if !pdf_path.exists() {
                            continue;
                        }
                        tested.fetch_add(1, Ordering::Relaxed);

                        let doc = t4a_pdf::load(&pdf_path).unwrap();
                        let mut values = BTreeMap::new();
                        let mut expected_money: Vec<(String, String, u32)> = Vec::new();
                        let mut seen_pages = BTreeSet::new();

                        for m in &map.fields {
                            if !m.pii
                                && matches!(m.kind, FieldKind::MoneyDollars | FieldKind::MoneyCents)
                                && seen_pages.insert(m.page)
                            {
                                let dollars = 123 + (m.page as i64 * 17);
                                let mut expected = if m.kind == FieldKind::MoneyCents {
                                    format!("{dollars}.00")
                                } else {
                                    dollars.to_string()
                                };
                                if matches!(
                                    m.negative,
                                    t4a_pdf::NegativeStyle::PreprintedParentheses
                                ) {
                                    expected = format!("-{expected}");
                                }
                                values.insert(
                                    m.id.clone(),
                                    Value::Money(Money::from_dollars(dollars)),
                                );
                                expected_money.push((m.id.clone(), expected, m.page));
                            }
                        }

                        let mut planted_pii_id: Option<String> = None;
                        let mut planted_pii_lit = "98765";
                        if let Some(pii_field) = map.fields.iter().find(|m| {
                            m.pii
                                && !m.id.contains(".digit")
                                && matches!(
                                    m.kind,
                                    FieldKind::MoneyDollars
                                        | FieldKind::MoneyCents
                                        | FieldKind::Text
                                )
                        }) {
                            let pii_val = match pii_field.kind {
                                FieldKind::Text => Value::Text(planted_pii_lit.into()),
                                _ => Value::Money(Money::from_dollars(98765)),
                            };
                            values.insert(pii_field.id.clone(), pii_val);
                            planted_pii_id = Some(pii_field.id.clone());
                        } else if let Some(pii_field) = map.fields.iter().find(|m| {
                            m.pii
                                && matches!(
                                    m.kind,
                                    FieldKind::MoneyDollars
                                        | FieldKind::MoneyCents
                                        | FieldKind::Text
                                )
                        }) {
                            planted_pii_lit = "9";
                            let pii_val = match pii_field.kind {
                                FieldKind::Text => Value::Text("9".into()),
                                _ => Value::Money(Money::from_dollars(9)),
                            };
                            values.insert(pii_field.id.clone(), pii_val);
                            planted_pii_id = Some(pii_field.id.clone());
                        }

                        let has_any_non_pii_extractable = map.fields.iter().any(|m| {
                            !m.pii
                                && matches!(
                                    m.kind,
                                    FieldKind::MoneyDollars
                                        | FieldKind::MoneyCents
                                        | FieldKind::Checkbox
                                )
                        });
                        if expected_money.is_empty() && has_any_non_pii_extractable {
                            worker_failures
                                .push(format!("{stem}: no selectable non-PII money fields"));
                            continue;
                        }

                        let printed = match fill(doc, &map, &values).and_then(|f| f.flatten()) {
                            Ok(p) => p,
                            Err(e) => {
                                worker_failures.push(format!("{stem}: fill/flatten error: {e}"));
                                continue;
                            }
                        };

                        let extracted = match extract_document(printed.document()) {
                            Ok(e) => e,
                            Err(e) => {
                                worker_failures.push(format!("{stem}: extract error: {e}"));
                                continue;
                            }
                        };

                        if !extracted.per_form_page_counts.contains_key(stem) {
                            worker_failures.push(format!(
                                "{stem}: not recognized (recognised={:?})",
                                extracted.per_form_page_counts
                            ));
                            continue;
                        }

                        for (id, expected, page) in &expected_money {
                            // Official AL Form 40 booklet embeds an identical blank copy of Page 31
                            // (federal tax deduction worksheet) on p44 immediately before mapped p45,
                            // so extracting the entire booklet numbers p45 as instance 1 (`al.f40.1.*`).
                            let got = extracted.values.get(id).or_else(|| {
                                let (prefix, rest) = id.split_once('.')?;
                                let second_dot = rest.find('.')?;
                                let candidate = format!(
                                    "{prefix}.{}.1.{}",
                                    &rest[..second_dot],
                                    &rest[second_dot + 1..]
                                );
                                (stem == "al_f40" && *page == 45)
                                    .then(|| extracted.values.get(&candidate))
                                    .flatten()
                            });
                            if got.map(String::as_str) != Some(expected.as_str()) {
                                worker_failures.push(format!(
                                    "{stem} p{page}: {id} expected {expected}, got {got:?}",
                                ));
                            }
                        }

                        if let Some(pii_id) = planted_pii_id
                            && extracted.values.contains_key(&pii_id)
                        {
                            worker_failures.push(format!("{stem}: leaked PII field {pii_id}"));
                        }
                        if extracted.values.values().any(|v| v == planted_pii_lit) {
                            worker_failures.push(format!(
                                "{stem}: leaked planted PII value {planted_pii_lit}"
                            ));
                        }
                    }
                    worker_failures
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });

    let tested_count = tested.into_inner();
    if tested_count == 0 && std::env::var("T4A_REQUIRE_RESEARCH_CACHE").as_deref() != Ok("1") {
        eprintln!("skipping Batch 1-6 roundtrip: no cached PDFs found in research/cache/");
        return;
    }
    assert!(
        tested_count > 0,
        "expected cached Batch 1-6 PDFs to be tested"
    );
    assert!(
        failures.is_empty(),
        "{} failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
