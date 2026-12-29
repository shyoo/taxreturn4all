use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use t4a_graph::{Diagnostic, Graph, Severity, Value};
use t4a_model::{InterviewRegistry, Scenario};
use t4a_money::Money;
use t4a_state::{StateModule, StateRegistry};

const ALL_2026_STATES: &[&str] = &[
    "ak", "al", "az", "co", "ct", "de", "fl", "ga", "hi", "ia", "il", "in", "ks", "ky", "la", "mi",
    "mn", "mo", "ms", "nc", "ne", "nh", "nj", "nm", "nv", "oh", "ok", "pa", "pr", "ri", "sd", "tn",
    "tx", "ut", "va", "vt", "wa", "wi", "wv", "wy",
];

fn fed_2026_baseline() -> &'static (Graph, InterviewRegistry) {
    static BASELINE: OnceLock<(Graph, InterviewRegistry)> = OnceLock::new();
    BASELINE.get_or_init(|| {
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        graph
            .register_batch(|g| t4a_fed_2026::register(g, &mut interview))
            .expect("fed 2026 register");
        (graph, interview)
    })
}

fn state_registry_2026() -> &'static StateRegistry {
    static REGISTRY: OnceLock<StateRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = StateRegistry::new();
        t4a_states_2026::register_all(&mut registry);
        registry
    })
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("states")
        .join("2026")
}

fn collect_toml_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                Some(path)
            } else {
                None
            }
        })
        .collect();
    files.sort();
    files
}

fn format_value(val: &Value) -> String {
    match val {
        Value::Absent => "<absent>".to_string(),
        Value::Money(m) => {
            if m.cents() % 100 == 0 {
                (m.cents() / 100).to_string()
            } else {
                m.to_string()
            }
        }
        Value::Integer(i) => i.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) | Value::Enum(s) => s.clone(),
        Value::Date(d) => d.to_string(),
        Value::Rate(r) => format!("{r:?}"),
    }
}

fn build_state_baseline(state_code: &str) -> (Graph, InterviewRegistry) {
    let (base_graph, base_interview) = fed_2026_baseline();
    let mut graph = base_graph.clone();
    let mut interview = base_interview.clone();

    let m = state_registry_2026()
        .get(state_code, 2026)
        .unwrap_or_else(|| panic!("state {state_code} 2026 must be registered"));
    graph
        .register_batch(|g| m.register_rules(g))
        .unwrap_or_else(|e| panic!("{state_code} register_rules failed: {e}"));
    m.register_interview(&mut interview);
    (graph, interview)
}

fn run_state_fixture_with_baseline(
    state_code: &str,
    path: &Path,
    base_graph: &Graph,
    interview: &InterviewRegistry,
) -> (Scenario, Graph, Vec<Diagnostic>) {
    let toml_src = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let scenario = Scenario::from_toml_str(&toml_src)
        .unwrap_or_else(|e| panic!("invalid scenario {}: {e}", path.display()));

    assert_eq!(
        scenario.meta.tax_year,
        2026,
        "fixture {} must set tax_year = 2026",
        path.display()
    );
    assert!(
        scenario.meta.jurisdictions.iter().any(|j| j == state_code),
        "fixture {} must list {state_code} in jurisdictions",
        path.display()
    );

    let mut graph = base_graph.clone();
    scenario.populate_graph(&mut graph);

    let mut diags = graph.get_diagnostics();
    let behind_boundary = |fact_id: &str| -> bool {
        scenario
            .meta
            .expected_unsupported
            .iter()
            .any(|expected| fact_id == expected || fact_id.starts_with(&format!("{expected}.")))
            || (scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|expected| expected == "nc.itemized_deductions")
                && fact_id.starts_with("nc.itemized."))
    };
    let facts = scenario.to_graph_facts();
    diags.extend(
        interview.unread_fact_errors(&graph, facts.keys().filter(|id| !behind_boundary(id))),
    );

    (scenario, graph, diags)
}

#[test]
fn all_2026_state_fixtures_match_expected_outputs_and_boundaries() {
    let root = fixtures_root();
    let total_fixtures = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(ALL_2026_STATES.len());

    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= ALL_2026_STATES.len() {
                            break;
                        }
                        let state_code = ALL_2026_STATES[idx];
                        let dir = root.join(state_code);
                        let files = collect_toml_files(&dir);
                        assert!(
                            files.len() >= 2,
                            "expected at least 2 fixtures for {state_code} in {}, found {}",
                            dir.display(),
                            files.len()
                        );
                        let (base_graph, base_interview) = build_state_baseline(state_code);

                        for path in files {
                            total_fixtures.fetch_add(1, Ordering::Relaxed);
                            let (scenario, graph, diags) = run_state_fixture_with_baseline(
                                state_code,
                                &path,
                                &base_graph,
                                &base_interview,
                            );

                            let errors: Vec<_> = diags
                                .iter()
                                .filter(|d| d.severity == Severity::Error)
                                .collect();
                            assert!(
                                errors.is_empty(),
                                "{}: unexpected Severity::Error diagnostics: {errors:#?}",
                                path.display()
                            );

                            let actual_unsupported: BTreeSet<String> = diags
                                .iter()
                                .filter(|d| d.severity == Severity::Unsupported)
                                .flat_map(|d| d.ids.iter().cloned())
                                .collect();
                            let expected_unsupported: BTreeSet<String> =
                                scenario.meta.expected_unsupported.iter().cloned().collect();
                            assert_eq!(
                                actual_unsupported,
                                expected_unsupported,
                                "{}: Unsupported diagnostic mismatch (all diags: {diags:#?})",
                                path.display()
                            );

                            for (line_id, expected_str) in &scenario.expected {
                                let actual = format_value(graph.get_value(line_id));
                                assert_eq!(
                                    &actual,
                                    expected_str,
                                    "{}: mismatch at {line_id} (actual={actual}, expected={expected_str})",
                                    path.display()
                                );
                            }

                            let file_name =
                                path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                            if file_name.contains("erroneous-withholding") {
                                assert!(
                                    diags.iter().any(|d| d.severity == Severity::Warning),
                                    "{}: expected Warning diagnostic for erroneous withholding",
                                    path.display()
                                );
                            }
                            if file_name == "nj-single-w2-renter.toml" {
                                assert!(
                                    !diags.iter().any(|d| {
                                        d.severity == Severity::Info
                                            && d.ids.iter().any(|id| id == "nj.nj1040.l43")
                                    }),
                                    "{}: < $100k now uses the 2026 NJ Tax Table (no Info fallback expected on nj.nj1040.l43)",
                                    path.display()
                                );
                            }
                        }
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });

    let total_fixtures = total_fixtures.into_inner();
    assert!(
        total_fixtures >= 45,
        "expected >= 45 total 2026 state fixtures across 15 states, ran {total_fixtures}"
    );
}

#[test]
fn all_24_ty2026_states_satisfy_metadata_citation_and_baseline_contracts() {
    let registry = state_registry_2026();
    let registered = registry.available_states(2026);
    let expected: Vec<String> = ALL_2026_STATES.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(registered, expected);

    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(ALL_2026_STATES.len());

    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= ALL_2026_STATES.len() {
                            break;
                        }
                        let state_code = ALL_2026_STATES[idx];
                        let m = registry
                            .get(state_code, 2026)
                            .expect("2026 module registered");
                        let m: &dyn StateModule = m.as_ref();
                        assert_eq!(m.tax_year(), 2026);

                        let empty_graph = Graph::new();
                        for form in m.forms() {
                            assert_eq!(
                                m.form_required(&form.id, &empty_graph),
                                Some(false),
                                "{state_code} form {} must return Some(false) pending 2026 PDFs",
                                form.id
                            );
                        }
                        if let Some(primary) = m.primary_form() {
                            assert_eq!(m.form_required(primary, &empty_graph), Some(false));
                        }

                        let summary = m.summary_config();
                        let total_tax_line = summary
                            .total_tax_line
                            .as_deref()
                            .unwrap_or_else(|| panic!("{state_code}: missing summary total_tax_line"));
                        let refund_line = summary
                            .refund_or_owed_line
                            .as_deref()
                            .unwrap_or_else(|| {
                                panic!("{state_code}: missing summary refund_or_owed_line")
                            });
                        let agi_line = summary
                            .agi_line
                            .as_deref()
                            .unwrap_or_else(|| panic!("{state_code}: missing summary agi_line"));

                        let (state_graph, _interview) = build_state_baseline(state_code);
                        let mut g = state_graph.clone();

                        // Citation integrity: every state-owned derived node carries at least one citation.
                        let prefix = format!("{state_code}.");
                        for (node_id, def) in g.derived_defs() {
                            if node_id.starts_with(&prefix) {
                                assert!(
                                    !def.citations.is_empty(),
                                    "{state_code}: node {node_id} missing citations"
                                );
                            }
                        }

                        // Zero-income baseline must evaluate to $0 without Error/Unsupported diagnostics.
                        g.set_value("us.filing_status", Value::Enum("single".into()));
                        g.set_value(
                            "us.taxpayer.marital_status_dec31",
                            Value::Enum("never_married".into()),
                        );
                        g.set_value(
                            format!("{state_code}.residency"),
                            Value::Enum("full_year_resident".into()),
                        );
                        g.recompute_all();

                        let bad_diags: Vec<_> = g
                            .get_diagnostics()
                            .into_iter()
                            .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
                            .collect();
                        assert!(
                            bad_diags.is_empty(),
                            "{state_code}: zero-income baseline emitted bad diagnostics: {bad_diags:#?}"
                        );
                        assert_eq!(g.get_value(agi_line).as_money(), Some(Money::ZERO));
                        assert_eq!(g.get_value(total_tax_line).as_money(), Some(Money::ZERO));
                        assert_eq!(g.get_value(refund_line).as_money(), Some(Money::ZERO));

                        // Incremental update parity against full recompute_all.
                        let mut g_inc = state_graph;
                        g_inc.recompute_all();
                        g_inc.set_value("us.filing_status", Value::Enum("single".into()));
                        g_inc.set_value(
                            "us.taxpayer.marital_status_dec31",
                            Value::Enum("never_married".into()),
                        );
                        g_inc.set_value(
                            "us.taxpayer.dob",
                            Value::Date(t4a_graph::Date::new(1988, 5, 1)),
                        );
                        g_inc.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
                        g_inc.set_value("us.eic.opt_out", Value::Bool(true));
                        g_inc.set_value(
                            format!("{state_code}.residency"),
                            Value::Enum("full_year_resident".into()),
                        );
                        g_inc.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
                        g_inc.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(90_000)));
                        g_inc.set_value(
                            "us.w2.0.box15",
                            Value::Text(state_code.to_ascii_uppercase()),
                        );
                        g_inc.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(90_000)));
                        g_inc.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(0)));

                        let mut g_full = g_inc.clone();
                        g_full.recompute_all();
                        assert_eq!(g_inc.get_value(agi_line), g_full.get_value(agi_line));
                        assert_eq!(
                            g_inc.get_value(total_tax_line),
                            g_full.get_value(total_tax_line)
                        );
                        assert_eq!(g_inc.get_value(refund_line), g_full.get_value(refund_line));
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });
}
