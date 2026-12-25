use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use t4a_session::{GetFormRequest, NewReturnRequest, Session, SetFactRequest};

fn parse_form_tab_labels() -> BTreeSet<String> {
    let guided_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/lib/engine/guided.ts");
    let src = fs::read_to_string(&guided_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", guided_path.display()));
    let marker = "export const FORM_TAB_LABELS: Record<string, string> = {";
    let start = src
        .find(marker)
        .unwrap_or_else(|| panic!("missing FORM_TAB_LABELS in {}", guided_path.display()))
        + marker.len();
    let rest = &src[start..];
    let end = rest
        .find("\n};")
        .unwrap_or_else(|| panic!("unterminated FORM_TAB_LABELS in {}", guided_path.display()));
    let block = &rest[..end];

    let mut keys = BTreeSet::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(after_quote) = trimmed.strip_prefix('\'')
            && let Some(key_end) = after_quote.find('\'')
        {
            keys.insert(after_quote[..key_end].to_string());
        }
    }
    assert!(
        !keys.is_empty(),
        "parsed zero keys from FORM_TAB_LABELS in {}",
        guided_path.display()
    );
    keys
}

#[test]
fn all_41_ty2026_jurisdictions_and_k1_render_in_forms_view_and_have_tab_labels() {
    let form_tab_labels = parse_form_tab_labels();

    // Verify TY2026 Federal-only forms include Schedule K-1 with lines and a FORM_TAB_LABELS entry.
    let mut fed_session = Session::new();
    let jurs = fed_session.list_jurisdictions(2026);
    assert_eq!(
        jurs.len(),
        41,
        "expected 41 active TY2026 sub-federal jurisdictions"
    );

    fed_session
        .new_return(NewReturnRequest {
            tax_year: 2026,
            states: vec![],
        })
        .unwrap();
    let fed_forms = fed_session.list_forms();
    assert!(
        fed_forms.iter().any(|f| f.id == "us.k1"),
        "expected us.k1 in TY2026 federal list_forms()"
    );
    for f in &fed_forms {
        assert!(
            form_tab_labels.contains(&f.id),
            "missing FORM_TAB_LABELS entry for federal form {}",
            f.id
        );
        let view = fed_session
            .get_form(GetFormRequest { form: f.id.clone() })
            .unwrap_or_else(|e| panic!("get_form({}) failed: {e}", f.id));
        assert_eq!(view.title, f.label, "title mismatch for {}", f.id);
        assert!(
            !view.lines.is_empty(),
            "expected non-empty lines for federal form {}",
            f.id
        );
    }

    // Verify every active TY2026 sub-federal jurisdiction's forms resolve cleanly and have UI labels.
    let workers = std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .min(jurs.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Vec<(usize, Vec<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut checked_local = 0usize;
                    let mut local_failures = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= jurs.len() {
                            break;
                        }
                        let jur = &jurs[idx];
                        let mut session = Session::new();
                        session
                            .new_return(NewReturnRequest {
                                tax_year: 2026,
                                states: vec![jur.code.clone()],
                            })
                            .unwrap_or_else(|e| {
                                panic!("new_return(2026, [{}]) failed: {e}", jur.code)
                            });

                        for (id, value) in [
                            ("us.filing_status", json!("single")),
                            ("us.taxpayer.marital_status_dec31", json!("never_married")),
                            ("us.taxpayer.dob", json!({ "date": "1988-05-14" })),
                            ("us.w2.0.box1", json!("75000")),
                        ] {
                            session
                                .set_fact(SetFactRequest {
                                    id: id.into(),
                                    value: Some(value),
                                })
                                .unwrap_or_else(|e| {
                                    panic!("set_fact({id}) failed for {}: {e}", jur.code)
                                });
                        }

                        let state_forms: Vec<_> = session
                            .list_forms()
                            .into_iter()
                            .filter(|f| !f.id.starts_with("us."))
                            .collect();

                        for f in state_forms {
                            checked_local += 1;
                            match session.get_form(GetFormRequest { form: f.id.clone() }) {
                                Ok(view) => {
                                    if view.title.is_empty() || view.title != f.label {
                                        local_failures.push(format!(
                                            "title mismatch for ({}, {}): got {:?}, expected {:?}",
                                            jur.code, f.id, view.title, f.label
                                        ));
                                    }
                                    if view.lines.is_empty() {
                                        local_failures.push(format!(
                                            "empty lines for ({}, {})",
                                            jur.code, f.id
                                        ));
                                    }
                                }
                                Err(e) => local_failures
                                    .push(format!("get_form({}, {}) failed: {e}", jur.code, f.id)),
                            }
                            if !form_tab_labels.contains(&f.id) {
                                local_failures.push(format!(
                                    "missing FORM_TAB_LABELS entry for ({}, {})",
                                    jur.code, f.id
                                ));
                            }
                        }
                    }
                    (checked_local, local_failures)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut checked_state_forms = 0usize;
    let mut failures = Vec::new();
    for (checked_local, local_failures) in results {
        checked_state_forms += checked_local;
        failures.extend(local_failures);
    }
    failures.sort();

    assert!(
        failures.is_empty(),
        "TY2026 41-state forms audit found {} issue(s):\n{}",
        failures.len(),
        failures.join("\n")
    );

    assert!(
        checked_state_forms >= 150,
        "expected >= 150 active TY2026 state forms across 41 jurisdictions, got {checked_state_forms}"
    );
}
