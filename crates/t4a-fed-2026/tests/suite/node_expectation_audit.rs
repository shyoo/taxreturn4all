//! Audits TY2026 federal derived-node reference coverage across `crates/t4a-fed-2026/tests/`,
//! `fixtures/ats/2026/`, and `fixtures/synthetic/2026/`, and executes direct expectation tests
//! for critical output lines that had zero external references on base `9414099bd`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

/// Core TY2026 output nodes required to be covered by tests or fixtures.
const CRITICAL_OUTPUT_NODES: &[&str] = &[
    "us.f1040.l1a",
    "us.f1040.l1z",
    "us.f1040.l2b",
    "us.f1040.l3a",
    "us.f1040.l3b",
    "us.f1040.l5b",
    "us.f1040.l6b",
    "us.f1040.l7a",
    "us.f1040.l9",
    "us.f1040.l11a",
    "us.f1040.l11b",
    "us.f1040.l12e",
    "us.f1040.l15",
    "us.f1040.l16",
    "us.f1040.l18",
    "us.f1040.l19",
    "us.f1040.l21",
    "us.f1040.l22",
    "us.f1040.l24",
    "us.f1040.l25a",
    "us.f1040.l25b",
    "us.f1040.l25c",
    "us.f1040.l25d",
    "us.f1040.l27a",
    "us.f1040.l28",
    "us.f1040.l33",
    "us.f1040.l34",
    "us.f1040.l37",
    "us.f8959.l18",
    "us.f8959.l24",
    "us.f8960.l17",
    "us.schd.l7",
    "us.schd.l15",
    "us.schd.l16",
    "us.schd.l21",
    "us.sch8812.l14",
    "us.sch8812.l27",
    "us.eic.credit",
    "us.schse.l12",
    "us.schse.l13",
    "us.f6251.l11",
    "us.f8995.l15",
    "us.f8962.l26",
    "us.f8962.l29",
];

/// Critical nodes verified directly by [`critical_blind_spot_expectations`] below because they
/// had zero external references in `tests/` or `fixtures/` on base `9414099bd`.
const COMPANION_ASSERTED_NODES: &[&str] = &[
    "us.f1040.l6b",
    "us.f1040.l25c",
    "us.f1040.l28",
    "us.f8959.l24",
    "us.schd.l7",
    "us.schd.l16",
    "us.schd.l21",
];

/// In TY2026, Form 8962 lines 28 and 29 are Reserved (the repayment cap was repealed and excess
/// advance PTC repayment is uncapped on `us.f8962.l27`).
const TY2026_RESERVED_NODES: &[(&str, &str)] = &[("us.f8962.l29", "us.f8962.l27")];

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
}

fn d(s: &str) -> Date {
    Date::from_str(s).unwrap()
}

fn eval_graph(setup: impl FnOnce(&mut Graph)) -> Graph {
    static BASE_TEMPLATE: std::sync::OnceLock<Graph> = std::sync::OnceLock::new();
    let mut g = BASE_TEMPLATE
        .get_or_init(|| {
            let mut g = Graph::new();
            let mut iv = InterviewRegistry::new();
            g.register_batch(|graph| t4a_fed_2026::register(graph, &mut iv))
                .expect("register TY2026 federal rules");
            g
        })
        .clone();
    setup(&mut g);
    g.recompute_all();
    g
}

fn assert_money(g: &Graph, id: &str, expected: &str) {
    assert_eq!(
        g.get_value(id).as_money(),
        Some(m(expected)),
        "line {id} got {:?}, expected {expected}",
        g.get_value(id)
    );
}

fn assert_no_blocking_diags(g: &Graph) {
    let bad: Vec<_> = g
        .get_diagnostics()
        .into_iter()
        .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(bad.is_empty(), "unexpected blocking diagnostics: {bad:?}");
}

fn collect_files_with_ext(dir: &Path, ext: &str, skip_name: Option<&str>, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            collect_files_with_ext(&path, ext, skip_name, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext)
            && skip_name.is_none_or(|skip| name.to_str() != Some(skip))
        {
            out.push(path);
        }
    }
}

/// Checks whether `node_id` appears as a full dotted-identifier token inside `corpus`
/// (preventing e.g. `us.f1040.l1` from matching `us.f1040.l11a`).
fn corpus_mentions_node(corpus: &str, node_id: &str) -> bool {
    let needle = node_id.as_bytes();
    let hay = corpus.as_bytes();
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    let is_id_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-';
    let mut start = 0;
    while let Some(rel) = corpus[start..].find(node_id) {
        let idx = start + rel;
        let end = idx + needle.len();
        let prev_ok = idx == 0 || !is_id_byte(hay[idx - 1]);
        let next_ok = end == hay.len() || !is_id_byte(hay[end]);
        if prev_ok && next_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

/// Companion executed assertions for critical TY2026 output nodes that lacked external
/// references on base `9414099bd`.
#[test]
fn critical_blind_spot_expectations() {
    // 1. Form 8959 line 24 -> Form 1040 line 25c (Additional Medicare Tax withholding credit)
    // High earner: $300,000 * 1.45% = $4,350 regular Medicare; $5,250 withheld -> $900 credit.
    let g_high = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-06-15")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("300000")));
        g.set_value("us.w2.0.box2", Value::Money(m("50000")));
        g.set_value("us.w2.0.box5", Value::Money(m("300000")));
        g.set_value("us.w2.0.box6", Value::Money(m("5250")));
    });
    assert_no_blocking_diags(&g_high);
    assert_money(&g_high, "us.f8959.l18", "900");
    assert_money(&g_high, "us.f8959.l24", "900");
    assert_money(&g_high, "us.f1040.l25c", "900");
    assert_money(&g_high, "us.f1040.l25d", "50900");

    // Odd-thousand $0.50 rounding tie: $35,000 * 1.45% = $507.50 -> $508 regular -> $0 credit.
    let g_tie = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-06-15")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("35000")));
        g.set_value("us.w2.0.box2", Value::Money(m("2000")));
        g.set_value("us.w2.0.box5", Value::Money(m("35000")));
        g.set_value("us.w2.0.box6", Value::Money(m("508")));
    });
    assert_no_blocking_diags(&g_tie);
    assert_money(&g_tie, "us.f8959.l24", "0");
    assert_money(&g_tie, "us.f1040.l25c", "0");
    assert_money(&g_tie, "us.f1040.l25d", "2000");

    // 2. Form 1040 line 6b (taxable Social Security benefits, IRS Pub 505 Ws 2-2)
    // Single, SSA-1099 Box 5 = $20,000, W-2 wages = $40,000 -> combined = $50,000.
    // Tier 1: min(0.5 * (50000 - 25000), 0.5 * 9000, 10000) = $4,500.
    // Tier 2: 0.85 * (50000 - 34000) = $13,600. Sum = $18,100; 85% cap = $17,000.
    let g_ss = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1958-04-10")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("40000")));
        g.set_value("us.ssa1099.benefits", Value::Money(m("20000")));
    });
    assert_no_blocking_diags(&g_ss);
    assert_money(&g_ss, "us.f1040.l6b", "17000");

    // 3. Form 1040 line 28 (Additional Child Tax Credit copied from Schedule 8812 line 27)
    // Matches TY2026 ATS Scenario 14: Single, 2 children born 2016/2017, W-2 = $35,000.
    // Taxable income = 35,000 - 16,100 = 18,900; regular tax = 2,020; CTC = 4,400; ACTC = 2,380.
    let g_actc = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1990-05-01")));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("unmarried".into()),
        );
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        for (i, dob) in [(0, "2016-01-01"), (1, "2017-01-01")] {
            g.set_value(
                format!("us.person.{i}.relationship"),
                Value::Enum("son".into()),
            );
            g.set_value(format!("us.person.{i}.dob"), Value::Date(d(dob)));
            g.set_value(
                format!("us.person.{i}.months_lived_with_taxpayer"),
                Value::Integer(12),
            );
            g.set_value(
                format!("us.person.{i}.ssn_valid_for_employment"),
                Value::Bool(true),
            );
            g.set_value(format!("us.person.{i}.is_us_citizen"), Value::Bool(true));
            g.set_value(format!("us.person.{i}.is_resident"), Value::Bool(true));
        }
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("35000")));
        g.set_value("us.w2.0.box2", Value::Money(m("2000")));
    });
    assert_no_blocking_diags(&g_actc);
    assert_money(&g_actc, "us.sch8812.l27", "2380");
    assert_money(&g_actc, "us.f1040.l28", "2380");

    // 4. Schedule D lines 7, 16, and 21 (net ST loss, net combined loss, $3,000 annual cap)
    let g_schd = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1988-02-20")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.eic.opt_out", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l1a.d", Value::Money(m("10000")));
        g.set_value("us.schd.l1a.e", Value::Money(m("18000")));
        g.set_value("us.schd.l8a.d", Value::Money(m("5000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("3000")));
    });
    assert_no_blocking_diags(&g_schd);
    assert_money(&g_schd, "us.schd.l7", "-8000");
    assert_money(&g_schd, "us.schd.l15", "2000");
    assert_money(&g_schd, "us.schd.l16", "-6000");
    assert_money(&g_schd, "us.schd.l21", "-3000");
    assert_money(&g_schd, "us.f1040.l7a", "-3000");
}

#[test]
fn node_expectation_audit_covers_all_critical_ty2026_outputs() {
    let mut g = Graph::new();
    let mut iv = InterviewRegistry::new();
    g.register_batch(|graph| t4a_fed_2026::register(graph, &mut iv))
        .expect("register TY2026 federal rules");
    let derived: BTreeSet<String> = g.derived_defs().keys().cloned().collect();
    assert!(
        !derived.is_empty(),
        "expected registered TY2026 derived nodes"
    );

    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect_files_with_ext(
        &repo_root.join("crates/t4a-fed-2026/tests"),
        "rs",
        Some("node_expectation_audit.rs"),
        &mut files,
    );
    collect_files_with_ext(
        &repo_root.join("fixtures/ats/2026"),
        "toml",
        None,
        &mut files,
    );
    collect_files_with_ext(
        &repo_root.join("fixtures/synthetic/2026"),
        "toml",
        None,
        &mut files,
    );

    let mut corpus = String::new();
    for file in &files {
        if let Ok(content) = fs::read_to_string(file) {
            corpus.push_str(&content);
            corpus.push('\n');
        }
    }

    let companion_set: BTreeSet<&str> = COMPANION_ASSERTED_NODES.iter().copied().collect();
    let mut external_covered = BTreeSet::new();
    let mut combined_covered = BTreeSet::new();
    for node_id in &derived {
        let in_external = corpus_mentions_node(&corpus, node_id);
        let in_companion = companion_set.contains(node_id.as_str());
        if in_external {
            external_covered.insert(node_id.as_str());
        }
        if in_external || in_companion {
            combined_covered.insert(node_id.as_str());
        }
    }

    // Verify Reserved nodes are genuinely absent in TY2026 (and their replacement node is covered).
    for &(reserved, replacement) in TY2026_RESERVED_NODES {
        assert!(
            !derived.contains(reserved),
            "TY2026 reserved node {reserved} is now registered — add real test coverage!"
        );
        assert!(
            derived.contains(replacement) && combined_covered.contains(replacement),
            "replacement node {replacement} for reserved {reserved} must be registered and covered"
        );
    }

    let reserved_set: BTreeSet<&str> = TY2026_RESERVED_NODES
        .iter()
        .map(|&(reserved, _)| reserved)
        .collect();
    let mut missing_critical = Vec::new();
    for &node_id in CRITICAL_OUTPUT_NODES {
        if reserved_set.contains(node_id) {
            continue;
        }
        assert!(
            derived.contains(node_id),
            "critical node {node_id} is not registered in TY2026 federal graph"
        );
        if !combined_covered.contains(node_id) {
            missing_critical.push(node_id);
        }
    }

    println!(
        "TY2026 derived-node expectation audit: {}/{} total covered ({} external across {} files, {} companion-asserted in critical_blind_spot_expectations)",
        combined_covered.len(),
        derived.len(),
        external_covered.len(),
        files.len(),
        companion_set.len(),
    );

    assert!(
        missing_critical.is_empty(),
        "critical TY2026 output nodes missing test/fixture references: {missing_critical:?}"
    );
    // Conservative regression floor to fail loudly if fixture/test coverage drops unexpectedly.
    const MIN_COVERED_NODES: usize = 350;
    assert!(
        combined_covered.len() >= MIN_COVERED_NODES,
        "expected >= {MIN_COVERED_NODES} covered TY2026 derived nodes, got {}/{}",
        combined_covered.len(),
        derived.len()
    );
}
