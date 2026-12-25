//! Comprehensive audit ensuring every form line across all TY2025 and TY2026
//! federal and state forms carries a helpful, human-readable official description.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use t4a_session::{GetFormRequest, NewReturnRequest, Session, is_unhelpful_form_label};

fn inner_thread_count() -> usize {
    std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// Pre-existing TY2025 state form metadata stubs that do not yet have mapped
/// lines in `Session::get_form()`. Do NOT expand this list; fix new forms instead.
const ALLOWED_TY2025_UNMAPPED_STUBS: &[&str] = &[
    "ar.ar1000f",
    "ar.ar1000adj",
    "md.f502b",
    "md.f502cg",
    "md.f502r",
    "mn.m1dqc",
    "mt.sch3",
    "mt.sch4",
    "ne.sch2",
    "nc.d400tc",
    "sc.tc60",
    "tc40",
    "tc40a",
    "tc40w",
    "wi.sch2",
];

const EXPECTED_FEDERAL_FORMS: &[&str] = &[
    "us.f1040",
    "us.sch1",
    "us.sch2",
    "us.sch3",
    "us.scha",
    "us.schb",
    "us.schc",
    "us.schd",
    "us.sche",
    "us.k1",
    "us.f8889",
    "us.f8606",
    "us.f8959",
    "us.f8960",
    "us.f8582",
    "us.f4562",
    "us.f8283",
    "us.f8829",
    "us.schh",
    "us.f5695",
    "us.f4797",
    "us.f8839",
    "us.f461",
    "us.f8814",
    "us.f8995a",
    "us.f8615",
    "us.f2555",
    "us.f8962",
    "us.f1116",
];

fn audit_year(tax_year: u32, allowed_stubs: &[&str]) {
    let mut probe = Session::new();
    let jurisdictions: Vec<String> = probe
        .list_jurisdictions(tax_year)
        .into_iter()
        .filter(|j| j.code != "us")
        .map(|j| j.code)
        .collect();

    let mut violations = Vec::new();
    let mut audited_forms = BTreeSet::new();
    let mut checked_lines = 0usize;

    // Audit federal-only first and verify all expected federal forms are exposed.
    probe
        .new_return(NewReturnRequest {
            tax_year,
            states: vec![],
        })
        .unwrap_or_else(|e| panic!("new_return({tax_year}, []) failed: {e}"));
    let fed_ids: BTreeSet<String> = probe.list_forms().into_iter().map(|f| f.id).collect();
    for &expected in EXPECTED_FEDERAL_FORMS {
        assert!(
            fed_ids.contains(expected),
            "TY{tax_year}: missing federal form {expected} in list_forms(): {fed_ids:?}"
        );
    }

    let workers = inner_thread_count().min(jurisdictions.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Vec<(usize, BTreeSet<String>, Vec<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut local_checked = 0usize;
                    let mut local_forms = BTreeSet::new();
                    let mut local_violations = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= jurisdictions.len() {
                            break;
                        }
                        let state = &jurisdictions[idx];
                        let mut session = Session::new();
                        session
                            .new_return(NewReturnRequest {
                                tax_year,
                                states: vec![state.clone()],
                            })
                            .unwrap_or_else(|e| {
                                panic!("new_return({tax_year}, [{state}]) failed: {e}")
                            });

                        // Expand repeat groups that commonly expose per-instance lines so we audit them too.
                        if state == "ca" || state == "ny" {
                            for group in ["us.rental.property", "us.f4797.sale"] {
                                let _ = session.add_group_instance(
                                    t4a_session::AddGroupInstanceRequest {
                                        group: group.into(),
                                    },
                                );
                            }
                        }

                        for meta in session.list_forms() {
                            if !local_forms.insert(meta.id.clone()) {
                                continue;
                            }
                            match session.get_form(GetFormRequest {
                                form: meta.id.clone(),
                            }) {
                                Ok(view) => {
                                    for line in view.lines {
                                        if line.id.contains(".ws.") {
                                            continue;
                                        }
                                        local_checked += 1;
                                        if is_unhelpful_form_label(&line.id, &line.label) {
                                            local_violations.push(format!(
                                                "TY{tax_year} [{state}] {} -> {} = {:?}",
                                                meta.id, line.id, line.label
                                            ));
                                        }
                                    }
                                }
                                Err(e) => {
                                    if !allowed_stubs.contains(&meta.id.as_str()) {
                                        local_violations.push(format!(
                                            "TY{tax_year} [{state}] {} get_form error: {e}",
                                            meta.id
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    (local_checked, local_forms, local_violations)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (local_checked, local_forms, local_violations) in results {
        checked_lines += local_checked;
        audited_forms.extend(local_forms);
        violations.extend(local_violations);
    }
    violations.sort();

    assert!(
        checked_lines > 0,
        "TY{tax_year}: expected non-zero audited lines"
    );
    assert!(
        violations.is_empty(),
        "TY{tax_year}: found {} unhelpful or failing form line descriptions across {} forms ({} lines):\n{}",
        violations.len(),
        audited_forms.len(),
        checked_lines,
        violations.join("\n")
    );
}

#[test]
fn all_ty2025_forms_have_helpful_official_descriptions() {
    audit_year(2025, ALLOWED_TY2025_UNMAPPED_STUBS);
}

#[test]
fn all_ty2026_forms_have_helpful_official_descriptions() {
    audit_year(2026, &[]);
}

#[test]
fn spot_checks_key_official_descriptions_and_fixes_mislabeled_lines() {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into(), "ny".into()],
    })
    .unwrap();

    let find_label = |form: &str, id: &str| -> String {
        let view = s
            .get_form(GetFormRequest { form: form.into() })
            .unwrap_or_else(|e| panic!("get_form({form}) failed: {e}"));
        view.lines
            .into_iter()
            .find(|l| l.id == id)
            .unwrap_or_else(|| panic!("missing line {id} on {form}"))
            .label
    };

    assert!(find_label("ca.schca", "ca.schca.l1a.a").contains("W-2"));
    assert!(find_label("ca.schca", "ca.schca.s2.l5b.a").contains("real estate taxes"));
    assert!(find_label("ca.schca", "ca.schca.s2.l7").contains("deductible taxes"));
    assert!(find_label("us.scha", "us.scha.l5c").contains("personal property taxes"));
    assert!(find_label("us.f1040", "us.f1040.l10").contains("Adjustments to income"));
    assert!(find_label("us.f8606", "us.f8606.taxpayer.l2").contains("traditional IRAs"));
    // Verifies off-by-one raw label correction ("Line 11 amount" -> Line 12 description).
    assert!(find_label("ny.it216", "ny.it216.l12").contains("Line 12"));

    // Verify TY2026 transfer line descriptions match actual rule sources.
    let mut s26 = Session::new();
    s26.new_return(NewReturnRequest {
        tax_year: 2026,
        states: vec![],
    })
    .unwrap();
    let find_label_26 = |form: &str, id: &str| -> String {
        let view = s26
            .get_form(GetFormRequest { form: form.into() })
            .unwrap_or_else(|e| panic!("get_form({form}) failed: {e}"));
        view.lines
            .into_iter()
            .find(|l| l.id == id)
            .unwrap_or_else(|| panic!("missing line {id} on {form}"))
            .label
    };
    assert!(find_label_26("us.f1040", "us.f1040.l1i").contains("combat pay"));
    assert!(find_label_26("us.sch2", "us.sch2.l17a").contains("Household employment"));

    // Sanity check detector catches raw IDs, bare line codes, and generic placeholders.
    assert!(is_unhelpful_form_label("ca.schca.l1a.a", "ca.schca.l1a.a"));
    assert!(is_unhelpful_form_label("ca.schca.s1.l1.a", "S1 l1 a"));
    assert!(is_unhelpful_form_label("ca.schca.l1a.a", "L1a a"));
    assert!(is_unhelpful_form_label("us.f8606.taxpayer.l2", "l2"));
    assert!(is_unhelpful_form_label(
        "ny.it201att.l12a.amount",
        "Line 12a amount"
    ));
    assert!(!is_unhelpful_form_label(
        "ca.schca.l1a.a",
        "Total amount from Form(s) W-2, box 1 — Federal amount (Col A)"
    ));
}
