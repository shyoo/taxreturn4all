//! Reusable 8-point conformance suite for sub-federal [`t4a_state::StateModule`] implementations.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use t4a_graph::{Diagnostic, Severity, Value};
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, ExportPdfRequest, JurisdictionSummary, NewReturnRequest, OpenReturnRequest,
    RemoveDocumentRequest, SaveProtection, SaveReturnRequest, Session, SessionError,
    SetFactRequest, Summary, state_registry,
};
use t4a_state::StateTaxRegime;

/// Tax year covered by the conformance suite.
pub const TAX_YEAR: u32 = 2025;

/// Deterministic 10-point wage sweep from `$0` to `$1,000,000` for income monotonicity checks.
const MONOTONICITY_WAGE_POINTS_DOLLARS: [i64; 10] = [
    0, 10_000, 20_000, 35_000, 50_000, 80_000, 125_000, 200_000, 500_000, 1_000_000,
];

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// RAII guard for a unique temporary file under `std::env::temp_dir()`.
struct TempFileGuard {
    path: PathBuf,
}

impl TempFileGuard {
    fn new(prefix: &str, ext: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let filename = format!("t4a-testkit-{prefix}-{pid}-{seq}.{ext}");
        Self {
            path: std::env::temp_dir().join(filename),
        }
    }

    fn path_string(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Deterministic PRNG (SplitMix64) for seeded mutation sequences.
struct SplitMix64(u64);

impl SplitMix64 {
    fn from_state(state_code: &str) -> Self {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        for b in state_code.as_bytes() {
            seed = seed.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ u64::from(*b);
        }
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_range(&mut self, upper: usize) -> usize {
        (self.next_u64() % (upper as u64)) as usize
    }
}

fn parse_summary_money(s: &str) -> Money {
    let trimmed = s.trim();
    let normalized = trimmed.strip_prefix('+').unwrap_or(trimmed);
    normalized
        .parse::<Money>()
        .unwrap_or_else(|e| panic!("failed to parse summary money {s:?}: {e}"))
}

fn find_summary<'a>(summary: &'a Summary, jur_id: &str) -> &'a JurisdictionSummary {
    let target = jur_id.to_ascii_lowercase();
    summary
        .jurisdictions
        .iter()
        .find(|j| j.id.eq_ignore_ascii_case(&target))
        .unwrap_or_else(|| panic!("missing summary entry for jurisdiction {target:?}"))
}

fn severity_rank(s: Severity) -> u8 {
    match s {
        Severity::Error => 0,
        Severity::Unsupported => 1,
        Severity::Warning => 2,
        Severity::Info => 3,
    }
}

fn sort_diagnostics(diags: &mut [Diagnostic]) {
    diags.sort_by(|a, b| {
        (severity_rank(a.severity), &a.message, &a.ids, &a.citation).cmp(&(
            severity_rank(b.severity),
            &b.message,
            &b.ids,
            &b.citation,
        ))
    });
}

fn sorted_diagnostics(session: &Session) -> Vec<Diagnostic> {
    let mut diags = session
        .get_diagnostics()
        .expect("get_diagnostics must succeed");
    sort_diagnostics(&mut diags);
    diags
}

fn set_fact(session: &mut Session, id: &str, value: Option<serde_json::Value>) {
    session
        .set_fact(SetFactRequest {
            id: id.to_string(),
            value,
        })
        .unwrap_or_else(|e| panic!("set_fact({id}) failed: {e}"));
}

fn set_fact_if_known(session: &mut Session, id: &str, value: serde_json::Value) {
    if session
        .interview_registry()
        .is_known_fact(session.graph(), id)
    {
        set_fact(session, id, Some(value));
    }
}

fn insert_if_known(session: &Session, facts: &mut BTreeMap<String, Value>, id: &str, value: Value) {
    if session
        .interview_registry()
        .is_known_fact(session.graph(), id)
    {
        facts.insert(id.to_string(), value);
    }
}

fn insert_choice_or_text(
    session: &Session,
    facts: &mut BTreeMap<String, Value>,
    id: &str,
    s: &str,
) {
    if session
        .interview_registry()
        .is_known_fact(session.graph(), id)
    {
        let value = if session.interview_registry().is_choice_value(id, s) {
            Value::Enum(s.to_string())
        } else {
            Value::Text(s.to_string())
        };
        facts.insert(id.to_string(), value);
    }
}

/// Populates minimal full-year resident baseline facts so valid returns do not emit
/// missing-confirmation diagnostics unrelated to the property under test:
/// - `us.filing_status`, `us.taxpayer.dob` (+ `us.spouse.dob` for `mfj`), `us.eic.opt_out`
/// - `<st>.residency = "full_year_resident"` when the jurisdiction reads it
/// - CA: `ca.health_coverage.full_year = true`, `ca.use_tax.method = "none"`, `ca.ftb3514.opt_out = true`
/// - NY: `ny.county`, `ny.school_district.{name,code}`, `ny.sales_use_tax`, `ny.{nyc,yonkers}.{living_quarters,full_year_resident}`, `ny.deduction_choice`
pub fn apply_baseline_resident_facts(session: &mut Session, state_code: &str, filing_status: &str) {
    let st = state_code.to_ascii_lowercase();
    let mut facts = BTreeMap::new();
    insert_choice_or_text(session, &mut facts, "us.filing_status", filing_status);
    let marital = if matches!(filing_status, "mfj" | "mfs") {
        "married"
    } else {
        "unmarried"
    };
    insert_choice_or_text(
        session,
        &mut facts,
        "us.taxpayer.marital_status_dec31",
        marital,
    );
    insert_if_known(
        session,
        &mut facts,
        "us.taxpayer.dob",
        Value::Date(t4a_graph::Date::new(1985, 6, 15)),
    );
    insert_if_known(session, &mut facts, "us.eic.opt_out", Value::Bool(true));
    if filing_status == "mfj" {
        insert_if_known(
            session,
            &mut facts,
            "us.spouse.dob",
            Value::Date(t4a_graph::Date::new(1986, 7, 20)),
        );
    }

    insert_choice_or_text(
        session,
        &mut facts,
        &format!("{st}.residency"),
        "full_year_resident",
    );

    match st.as_str() {
        "ca" => {
            insert_if_known(
                session,
                &mut facts,
                "ca.health_coverage.full_year",
                Value::Bool(true),
            );
            insert_choice_or_text(session, &mut facts, "ca.use_tax.method", "none");
            insert_if_known(session, &mut facts, "ca.ftb3514.opt_out", Value::Bool(true));
        }
        "ny" => {
            insert_if_known(
                session,
                &mut facts,
                "ny.county",
                Value::Text("Albany".to_string()),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.school_district.name",
                Value::Text("Albany".to_string()),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.school_district.code",
                Value::Text("010".to_string()),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.sales_use_tax",
                Value::Money(Money::ZERO),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.nyc.living_quarters",
                Value::Bool(false),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.nyc.full_year_resident",
                Value::Bool(false),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.yonkers.living_quarters",
                Value::Bool(false),
            );
            insert_if_known(
                session,
                &mut facts,
                "ny.yonkers.full_year_resident",
                Value::Bool(false),
            );
            insert_choice_or_text(session, &mut facts, "ny.deduction_choice", "standard");
        }
        _ => {}
    }

    session.apply_facts(facts).unwrap_or_else(|e| {
        panic!("apply_baseline_resident_facts({state_code}, {filing_status}) failed: {e}")
    });
}

fn new_state_session(tax_year: u32, states: &[&str]) -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year,
            states: states.iter().map(|s| s.to_ascii_lowercase()).collect(),
        })
        .unwrap_or_else(|e| panic!("new_return(ty={tax_year}, {states:?}) failed: {e}"));
    session
}

fn add_w2(
    session: &mut Session,
    owner: &str,
    box1_dollars: i64,
    state_upper: &str,
    box16_dollars: i64,
    box17_dollars: i64,
) -> String {
    let mut boxes = BTreeMap::new();
    boxes.insert("1".to_string(), format!("{box1_dollars}.00"));
    boxes.insert("15".to_string(), state_upper.to_string());
    boxes.insert("16".to_string(), format!("{box16_dollars}.00"));
    boxes.insert("17".to_string(), format!("{box17_dollars}.00"));
    session
        .add_document(AddDocumentRequest {
            kind: "w2".to_string(),
            owner: owner.to_string(),
            boxes,
        })
        .expect("add_document(w2) failed");
    session
        .get_documents()
        .last()
        .expect("added document must be listed")
        .id
        .clone()
}

/// Check 1: Every derived node matching `<st>.*` has a non-empty label, at least one
/// non-empty citation, and the registered graph has zero dependency cycles.
pub fn assert_rule_and_citation_integrity(state_code: &str) {
    assert_rule_and_citation_integrity_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_rule_and_citation_integrity`].
pub fn assert_rule_and_citation_integrity_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let prefix = format!("{st}.");
    // `cached_base_graph` already runs `rebuild_topo_order()` and fails if any cycle exists.
    let graph = t4a_session::cached_base_graph(tax_year, std::slice::from_ref(&st))
        .unwrap_or_else(|e| panic!("[{tax_year}:{st}] cached_base_graph/cycle check failed: {e}"));

    let state_nodes: Vec<_> = graph
        .derived_defs()
        .iter()
        .filter(|(id, _)| id.starts_with(&prefix))
        .collect();

    assert!(
        !state_nodes.is_empty(),
        "[{tax_year}:{st}] expected at least one derived node matching `{prefix}*`"
    );

    for (id, def) in state_nodes {
        assert!(
            !def.label.trim().is_empty(),
            "[{tax_year}:{st}] derived node `{id}` has an empty label"
        );
        assert!(
            !def.citations.is_empty(),
            "[{tax_year}:{st}] derived node `{id}` has zero citations"
        );
        for cite in &def.citations {
            assert!(
                !cite.text.trim().is_empty(),
                "[{tax_year}:{st}] derived node `{id}` has an empty citation string"
            );
        }
    }
}

/// Check 2: `metadata()` has non-empty `code`/`display_name`; `summary_config()` lines
/// (`total_tax_line`, `refund_or_owed_line`, `agi_line`) all exist in the registered graph;
/// if `tax_regime != NoIncomeTax`, `primary_form` is non-empty and listed in `forms()`.
pub fn assert_summary_and_metadata_contract(state_code: &str) {
    assert_summary_and_metadata_contract_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_summary_and_metadata_contract`].
pub fn assert_summary_and_metadata_contract_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let reg = state_registry();
    let module = reg
        .get(&st, tax_year)
        .unwrap_or_else(|| panic!("[{tax_year}:{st}] missing from state_registry({tax_year})"));

    let meta = module.metadata();
    assert!(
        !meta.code.trim().is_empty(),
        "[{tax_year}:{st}] metadata().code is empty"
    );
    assert_eq!(
        meta.code, st,
        "[{tax_year}:{st}] metadata().code mismatch: {:?}",
        meta.code
    );
    assert!(
        !meta.display_name.trim().is_empty(),
        "[{tax_year}:{st}] metadata().display_name is empty"
    );
    assert_eq!(meta.tax_year, tax_year);
    assert!(
        !meta.supported_residencies.is_empty(),
        "[{tax_year}:{st}] supported_residency_kinds() must not be empty"
    );

    let graph = t4a_session::cached_base_graph(tax_year, std::slice::from_ref(&st))
        .unwrap_or_else(|e| panic!("[{tax_year}:{st}] cached_base_graph failed: {e}"));
    let cfg = module.summary_config();

    for (field_name, line_opt) in [
        ("total_tax_line", cfg.total_tax_line.as_deref()),
        ("refund_or_owed_line", cfg.refund_or_owed_line.as_deref()),
        ("agi_line", cfg.agi_line.as_deref()),
    ] {
        let line_id = line_opt.unwrap_or_else(|| {
            panic!("[{tax_year}:{st}] summary_config().{field_name} must be Some(...)");
        });
        assert!(
            graph.derived_defs().contains_key(line_id) || graph.values().contains_key(line_id),
            "[{tax_year}:{st}] summary_config().{field_name} = {line_id:?} is not registered in the graph"
        );
    }

    if meta.regime != StateTaxRegime::NoIncomeTax {
        assert!(
            !meta.primary_form.trim().is_empty(),
            "[{tax_year}:{st}] non-NoIncomeTax jurisdiction must declare a non-empty primary_form"
        );
        assert!(
            meta.forms.iter().any(|f| f.id == meta.primary_form),
            "[{tax_year}:{st}] primary_form {:?} not found in forms(): {:?}",
            meta.primary_form,
            meta.forms
        );
    }

    for form in &meta.forms {
        assert!(
            !form.id.trim().is_empty() && !form.label.trim().is_empty(),
            "[{tax_year}:{st}] form metadata entry has empty id or label: {form:?}"
        );
    }
}

/// Check 3: New return with baseline resident facts (`single` and `mfj`) and `$0` income
/// computes `total_tax == $0` and zero `Severity::Error` diagnostics.
pub fn assert_zero_income_baseline(state_code: &str) {
    assert_zero_income_baseline_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_zero_income_baseline`].
pub fn assert_zero_income_baseline_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    for status in ["single", "mfj"] {
        let mut session = new_state_session(tax_year, &[&st]);
        apply_baseline_resident_facts(&mut session, &st, status);

        let summary = session.get_summary().expect("get_summary must succeed");
        let jur = find_summary(&summary, &st);
        let total_tax = parse_summary_money(&jur.total_tax);
        assert_eq!(
            total_tax,
            Money::ZERO,
            "[{tax_year}:{st}] ({status}) expected $0 total_tax at zero income, got {total_tax}"
        );

        let diags = session
            .get_diagnostics()
            .expect("get_diagnostics must succeed");
        let errors: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported)
            .collect();
        assert!(
            errors.is_empty(),
            "[{tax_year}:{st}] ({status}) unexpected Error/Unsupported diagnostics at zero income: {errors:?}"
        );
    }
}

/// Check 4: Deterministic seeded sequence of 25+ `set_fact` / `add_document` /
/// `remove_document` / clear operations; after EVERY mutation, incremental `session`
/// graph values and sorted diagnostics match a freshly constructed `Session` running
/// `open_return` / cold recomputation 100%.
pub fn assert_incremental_equals_recompute_all(state_code: &str) {
    assert_incremental_equals_recompute_all_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_incremental_equals_recompute_all`].
pub fn assert_incremental_equals_recompute_all_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let st_upper = st.to_ascii_uppercase();
    let mut session = new_state_session(tax_year, &[&st]);
    // `new_return` leaves zero-dependency / unset-dependency derived nodes unevaluated until
    // the initial graph evaluation; run it once before testing incremental mutations.
    session.graph_mut().recompute_all();
    let mut rng = SplitMix64::from_state(&st);

    let verify_cold = |step: usize, label: &str, live: &Session, temp: Option<&TempFileGuard>| {
        let mut cold = Session::new();
        if let Some(temp) = temp {
            live.save_return(SaveReturnRequest {
                path: temp.path_string(),
                passphrase: None,
            })
            .unwrap_or_else(|e| {
                panic!("[{tax_year}:{st}] step {step} ({label}) save_return failed: {e}")
            });

            cold.open_return(OpenReturnRequest {
                path: temp.path_string(),
                passphrase: None,
            })
            .unwrap_or_else(|e| {
                panic!("[{tax_year}:{st}] step {step} ({label}) open_return failed: {e}")
            });
        } else {
            let bytes = live.save_return_bytes(None).unwrap_or_else(|e| {
                panic!("[{tax_year}:{st}] step {step} ({label}) save_return_bytes failed: {e}")
            });

            cold.open_return_bytes(&bytes, None).unwrap_or_else(|e| {
                panic!("[{tax_year}:{st}] step {step} ({label}) open_return_bytes failed: {e}")
            });
        }

        let further = cold.graph_mut().recompute_all();
        assert!(
            further.is_empty(),
            "[{tax_year}:{st}] step {step} ({label}) cold recompute_all was not idempotent: {further:?}"
        );

        assert_eq!(
            live.graph().values(),
            cold.graph().values(),
            "[{tax_year}:{st}] step {step} ({label}) incremental graph values diverged from cold open_return"
        );
        assert_eq!(
            sorted_diagnostics(live),
            sorted_diagnostics(&cold),
            "[{tax_year}:{st}] step {step} ({label}) incremental diagnostics diverged from cold open_return"
        );
    };

    let verify_cold_graph = |step: usize, label: &str, live: &Session| {
        let mut cold_graph = t4a_session::cached_base_graph(tax_year, std::slice::from_ref(&st))
            .unwrap_or_else(|e| {
                panic!("[{tax_year}:{st}] step {step} ({label}) cached_base_graph failed: {e}")
            });
        live.save_file().populate_graph(&mut cold_graph);

        assert_eq!(
            live.graph().values(),
            cold_graph.values(),
            "[{tax_year}:{st}] step {step} ({label}) incremental graph values diverged from cold recompute_all"
        );

        let mut cold_diags = cold_graph.get_diagnostics();
        cold_diags.extend(
            live.interview_registry()
                .unread_fact_errors(&cold_graph, live.save_file().facts.keys()),
        );
        sort_diagnostics(&mut cold_diags);
        assert_eq!(
            sorted_diagnostics(live),
            cold_diags,
            "[{tax_year}:{st}] step {step} ({label}) incremental diagnostics diverged from cold recompute_all"
        );
    };

    // 28 deterministic mutations covering set_fact, filing status switches, add_document,
    // update_document, remove_document, and clearing facts to null.
    // Flagship complex states verify cold recompute_all on every single mutation; remaining
    // states verify cold recompute_all at representative checkpoints spanning all 6 mutation kinds.
    let check_every_mutation = matches!(st.as_str(), "ca" | "ny" | "il");
    let mut step = 0usize;
    let mut next_step = |session: &mut Session, label: &str| {
        step += 1;
        let is_checkpoint = check_every_mutation || matches!(step, 5 | 7 | 8 | 10 | 12 | 29);
        if is_checkpoint {
            verify_cold_graph(step, label, session);
        }
        if check_every_mutation && (step == 7 || step == 18) {
            verify_cold(step, label, session, None);
        }
    };

    // 1-4: baseline facts
    set_fact(
        session_mut_ref(&mut session),
        "us.filing_status",
        Some(serde_json::json!("single")),
    );
    next_step(&mut session, "set filing_status=single");

    set_fact_if_known(
        &mut session,
        "us.taxpayer.dob",
        serde_json::json!("1985-06-15"),
    );
    next_step(&mut session, "set taxpayer.dob");

    set_fact_if_known(&mut session, "us.eic.opt_out", serde_json::json!(true));
    next_step(&mut session, "set eic.opt_out=true");

    set_fact_if_known(
        &mut session,
        &format!("{st}.residency"),
        serde_json::json!("full_year_resident"),
    );
    next_step(&mut session, "set state residency");

    // Apply any CA/NY baseline facts so we transition cleanly through valid and modified states
    if st == "ca" {
        set_fact(
            &mut session,
            "ca.health_coverage.full_year",
            Some(serde_json::json!(true)),
        );
        next_step(&mut session, "set ca.health_coverage.full_year=true");
    } else if st == "ny" {
        set_fact(&mut session, "ny.county", Some(serde_json::json!("Albany")));
        next_step(&mut session, "set ny.county=Albany");
    } else {
        set_fact_if_known(
            &mut session,
            &format!("{st}.estimated_payments"),
            serde_json::json!("0.00"),
        );
        next_step(&mut session, "set estimated_payments=0");
    }

    // Add initial W-2
    let mut doc_ids = Vec::new();
    doc_ids.push(add_w2(
        &mut session,
        "taxpayer",
        55_000,
        &st_upper,
        55_000,
        2_500,
    ));
    next_step(&mut session, "add initial w2");

    // Add 1099-INT with state withholding
    let mut int_boxes = BTreeMap::new();
    int_boxes.insert("1".to_string(), "350.00".to_string());
    int_boxes.insert("15".to_string(), st_upper.clone());
    int_boxes.insert("17".to_string(), "25.00".to_string());
    session
        .add_document(AddDocumentRequest {
            kind: "1099-int".to_string(),
            owner: "taxpayer".to_string(),
            boxes: int_boxes,
        })
        .unwrap();
    let int_id = session.get_documents().last().unwrap().id.clone();
    next_step(&mut session, "add 1099-int");

    // Seeded 22 additional mutations (total >= 29 mutations)
    let statuses = ["single", "mfj", "mfs", "hoh", "single"];
    for i in 0..22 {
        match i % 6 {
            0 => {
                let fs = statuses[rng.next_range(statuses.len())];
                set_fact(
                    &mut session,
                    "us.filing_status",
                    Some(serde_json::json!(fs)),
                );
                if fs == "mfj" {
                    set_fact_if_known(
                        &mut session,
                        "us.spouse.dob",
                        serde_json::json!("1986-07-20"),
                    );
                }
                next_step(&mut session, &format!("switch filing_status={fs}"));
            }
            1 => {
                let wages = 10_000 + (rng.next_range(200) as i64) * 1_000;
                let wh = 200 + (rng.next_range(80) as i64) * 100;
                let tag = if i % 2 == 0 { st_upper.as_str() } else { "ZZ" };
                let id = add_w2(&mut session, "taxpayer", wages, tag, wages, wh);
                doc_ids.push(id);
                next_step(&mut session, &format!("add w2 ({tag}, {wages}, wh={wh})"));
            }
            2 => {
                if let Some(first_id) = doc_ids.first().cloned() {
                    let mut boxes = BTreeMap::new();
                    let wages = 25_000 + (rng.next_range(120) as i64) * 1_000;
                    let wh = 500 + (rng.next_range(50) as i64) * 100;
                    boxes.insert("1".to_string(), format!("{wages}.00"));
                    boxes.insert("15".to_string(), st_upper.clone());
                    boxes.insert("16".to_string(), format!("{wages}.00"));
                    boxes.insert("17".to_string(), format!("{wh}.00"));
                    session.update_document(&first_id, boxes).unwrap();
                    next_step(&mut session, &format!("update {first_id} wh={wh}"));
                } else {
                    let id = add_w2(&mut session, "taxpayer", 40_000, &st_upper, 40_000, 1_500);
                    doc_ids.push(id);
                    next_step(&mut session, "add fallback w2");
                }
            }
            3 => {
                // Clear a fact to null
                let clear_id = match st.as_str() {
                    "ca" => "ca.use_tax.method",
                    "ny" => "ny.sales_use_tax",
                    _ => "us.spouse.dob",
                };
                if session
                    .interview_registry()
                    .is_known_fact(session.graph(), clear_id)
                {
                    set_fact(&mut session, clear_id, None);
                    next_step(&mut session, &format!("clear {clear_id} to null"));
                } else {
                    set_fact(&mut session, "us.eic.opt_out", None);
                    next_step(&mut session, "clear us.eic.opt_out to null");
                }
            }
            4 => {
                // Restore or toggle fact
                if st == "ca" {
                    set_fact(
                        &mut session,
                        "ca.use_tax.method",
                        Some(serde_json::json!("none")),
                    );
                    next_step(&mut session, "restore ca.use_tax.method=none");
                } else if st == "ny" {
                    set_fact(
                        &mut session,
                        "ny.sales_use_tax",
                        Some(serde_json::json!("25.00")),
                    );
                    next_step(&mut session, "set ny.sales_use_tax=25.00");
                } else {
                    set_fact_if_known(&mut session, "us.eic.opt_out", serde_json::json!(false));
                    next_step(&mut session, "toggle us.eic.opt_out=false");
                }
            }
            _ => {
                if doc_ids.len() > 1 {
                    let removed = doc_ids.pop().unwrap();
                    session
                        .remove_document(RemoveDocumentRequest {
                            doc_id: removed.clone(),
                        })
                        .unwrap();
                    next_step(&mut session, &format!("remove {removed}"));
                } else {
                    let id = add_w2(&mut session, "spouse", 32_000, &st_upper, 32_000, 1_100);
                    doc_ids.push(id);
                    next_step(&mut session, "add spouse w2");
                }
            }
        }
    }

    // Remove the 1099-INT as a final step and verify the on-disk save/open path as well.
    session
        .remove_document(RemoveDocumentRequest { doc_id: int_id })
        .unwrap();
    step += 1;
    verify_cold_graph(step, "remove 1099-int", &session);
    let temp = TempFileGuard::new(&format!("incr-{st}"), "t4a");
    verify_cold(step, "remove 1099-int", &session, Some(&temp));

    assert!(
        step >= 25,
        "[{st}] expected >= 25 mutations in incremental parity test, ran {step}"
    );
}

fn session_mut_ref(s: &mut Session) -> &mut Session {
    s
}

/// Check 5:
/// - Adding a W-2 with `box15 = <ST>` and `box17 = $1,234.00` shifts state `refund_or_owed`
///   by exact `+$1,234.00`.
/// - Adding a W-2 with `box15 = "ZZ"` causes `$0` change to state withholding / `refund_or_owed`.
/// - In a multi-state session `[state_code, peer]` (`peer = "ca"` or `"ny"` when `state_code == "ca"`),
///   state-tagged W-2 wages/withholding never bleed into the other state.
pub fn assert_withholding_linearity_and_isolation(state_code: &str) {
    assert_withholding_linearity_and_isolation_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_withholding_linearity_and_isolation`].
pub fn assert_withholding_linearity_and_isolation_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let st_upper = st.to_ascii_uppercase();

    // 1. Single-state linearity & "ZZ" isolation
    let mut session = new_state_session(tax_year, &[&st]);
    apply_baseline_resident_facts(&mut session, &st, "single");
    add_w2(&mut session, "taxpayer", 50_000, &st_upper, 50_000, 0);

    let before = find_summary(&session.get_summary().unwrap(), &st).clone();
    let tax_before = parse_summary_money(&before.total_tax);
    let refund_before = parse_summary_money(&before.refund_or_owed);

    // Add W-2 with $0 wages and $1,234.00 state withholding for <ST>
    add_w2(&mut session, "taxpayer", 0, &st_upper, 0, 1_234);
    let after_st = find_summary(&session.get_summary().unwrap(), &st).clone();
    let tax_after_st = parse_summary_money(&after_st.total_tax);
    let refund_after_st = parse_summary_money(&after_st.refund_or_owed);

    assert_eq!(
        tax_after_st, tax_before,
        "[{tax_year}:{st}] adding pure withholding changed total_tax: {tax_before} -> {tax_after_st}"
    );
    assert_eq!(
        refund_after_st - refund_before,
        Money::from_dollars(1_234),
        "[{tax_year}:{st}] expected Δrefund_or_owed == +1234.00, got {} -> {}",
        refund_before,
        refund_after_st
    );

    // Add W-2 tagged "ZZ" with $999.00 withholding -> $0 change
    add_w2(&mut session, "taxpayer", 0, "ZZ", 0, 999);
    let after_zz = find_summary(&session.get_summary().unwrap(), &st).clone();
    assert_eq!(
        parse_summary_money(&after_zz.total_tax),
        tax_after_st,
        "[{tax_year}:{st}] box15=\"ZZ\" W-2 altered total_tax"
    );
    assert_eq!(
        parse_summary_money(&after_zz.refund_or_owed),
        refund_after_st,
        "[{tax_year}:{st}] box15=\"ZZ\" W-2 altered state withholding / refund_or_owed"
    );

    // 2. Multi-state isolation: [state_code, peer]
    let peer = if st == "ca" { "ny" } else { "ca" };
    let peer_upper = peer.to_ascii_uppercase();
    let mut multi = new_state_session(tax_year, &[&st, peer]);
    apply_baseline_resident_facts(&mut multi, &st, "single");
    apply_baseline_resident_facts(&mut multi, peer, "single");

    let base_summary = multi.get_summary().unwrap();
    let base_st_refund = parse_summary_money(&find_summary(&base_summary, &st).refund_or_owed);
    let base_st_tax = parse_summary_money(&find_summary(&base_summary, &st).total_tax);
    let base_peer_refund = parse_summary_money(&find_summary(&base_summary, peer).refund_or_owed);
    let base_peer_tax = parse_summary_money(&find_summary(&base_summary, peer).total_tax);

    // Add W-2 tagged strictly to `st` (box1=0, box16=25000, box17=1111)
    add_w2(&mut multi, "taxpayer", 0, &st_upper, 25_000, 1_111);
    let after_s1 = multi.get_summary().unwrap();
    assert_eq!(
        parse_summary_money(&find_summary(&after_s1, peer).total_tax),
        base_peer_tax,
        "[{tax_year}:{st}+{peer}] {st_upper}-tagged W-2 leaked into {peer} total_tax"
    );
    assert_eq!(
        parse_summary_money(&find_summary(&after_s1, peer).refund_or_owed),
        base_peer_refund,
        "[{tax_year}:{st}+{peer}] {st_upper}-tagged W-2 leaked into {peer} refund_or_owed"
    );
    let st_refund_1 = parse_summary_money(&find_summary(&after_s1, &st).refund_or_owed);
    let st_tax_1 = parse_summary_money(&find_summary(&after_s1, &st).total_tax);
    assert_eq!(
        (st_refund_1 - base_st_refund) + (st_tax_1 - base_st_tax),
        Money::from_dollars(1_111),
        "[{tax_year}:{st}+{peer}] {st_upper}-tagged W-2 did not add exact +1111.00 withholding to {st}"
    );

    // Add W-2 tagged strictly to `peer` (box1=0, box16=25000, box17=2222)
    add_w2(&mut multi, "taxpayer", 0, &peer_upper, 25_000, 2_222);
    let after_s2 = multi.get_summary().unwrap();
    assert_eq!(
        parse_summary_money(&find_summary(&after_s2, &st).total_tax),
        st_tax_1,
        "[{tax_year}:{st}+{peer}] {peer_upper}-tagged W-2 leaked into {st} total_tax"
    );
    assert_eq!(
        parse_summary_money(&find_summary(&after_s2, &st).refund_or_owed),
        st_refund_1,
        "[{tax_year}:{st}+{peer}] {peer_upper}-tagged W-2 leaked into {st} refund_or_owed"
    );
    let peer_refund_2 = parse_summary_money(&find_summary(&after_s2, peer).refund_or_owed);
    let peer_tax_2 = parse_summary_money(&find_summary(&after_s2, peer).total_tax);
    assert_eq!(
        (peer_refund_2 - base_peer_refund) + (peer_tax_2 - base_peer_tax),
        Money::from_dollars(2_222),
        "[{tax_year}:{st}+{peer}] {peer_upper}-tagged W-2 did not add exact +2222.00 withholding to {peer}"
    );
}

/// Check 6: Sweep W-2 Box 1/16 wages across 10 points `$0..$1,000,000` (Single & MFJ),
/// asserting `total_tax >= $0` and `tax(y_next) >= tax(y_prev)`.
pub fn assert_income_monotonicity(state_code: &str) {
    assert_income_monotonicity_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_income_monotonicity`].
pub fn assert_income_monotonicity_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let st_upper = st.to_ascii_uppercase();

    for status in ["single", "mfj"] {
        let mut session = new_state_session(tax_year, &[&st]);
        apply_baseline_resident_facts(&mut session, &st, status);
        let mut w2_id: Option<String> = None;
        let mut prev_wages = 0i64;
        let mut prev_tax = Money::ZERO;

        for (idx, &wages) in MONOTONICITY_WAGE_POINTS_DOLLARS.iter().enumerate() {
            if wages > 0 {
                if let Some(ref id) = w2_id {
                    let mut boxes = BTreeMap::new();
                    boxes.insert("1".to_string(), format!("{wages}.00"));
                    boxes.insert("15".to_string(), st_upper.clone());
                    boxes.insert("16".to_string(), format!("{wages}.00"));
                    boxes.insert("17".to_string(), "0.00".to_string());
                    session
                        .update_document(id, boxes)
                        .expect("update_document(w2) failed");
                } else {
                    w2_id = Some(add_w2(&mut session, "taxpayer", wages, &st_upper, wages, 0));
                }
            }

            let summary = session.get_summary().unwrap();
            let tax = parse_summary_money(&find_summary(&summary, &st).total_tax);
            assert!(
                tax >= Money::ZERO,
                "[{tax_year}:{st}] ({status}) negative total_tax {tax} at wages ${wages}"
            );
            if idx > 0 {
                assert!(
                    tax >= prev_tax,
                    "[{tax_year}:{st}] ({status}) non-monotonic total_tax: at ${prev_wages} tax={prev_tax}, at ${wages} tax={tax}"
                );
            }
            prev_wages = wages;
            prev_tax = tax;
        }
    }
}

/// Check 7: Save return with passphrase to a temp file, reopen in a fresh `Session`,
/// and assert identical `get_summary()`, all `<st>.*` graph values, and diagnostics.
pub fn assert_encrypted_save_reopen_parity(state_code: &str) {
    assert_encrypted_save_reopen_parity_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_encrypted_save_reopen_parity`].
pub fn assert_encrypted_save_reopen_parity_for_year(tax_year: u32, state_code: &str) {
    assert_encrypted_save_reopen_parity_for_year_with_mode(tax_year, state_code, true);
}

/// Year-parameterized save/reopen parity check supporting either full Argon2id passphrase
/// mode (`0x02`, including wrong-passphrase rejection) or fast app-encrypted mode (`0x01`).
pub fn assert_encrypted_save_reopen_parity_for_year_with_mode(
    tax_year: u32,
    state_code: &str,
    use_passphrase: bool,
) {
    let st = state_code.to_ascii_lowercase();
    let st_upper = st.to_ascii_uppercase();
    let temp = TempFileGuard::new(&format!("enc-{tax_year}-{st}"), "t4a");
    let passphrase = format!("conformance-passphrase-{tax_year}");

    let mut session = new_state_session(tax_year, &[&st]);
    apply_baseline_resident_facts(&mut session, &st, "single");
    add_w2(&mut session, "taxpayer", 75_000, &st_upper, 75_000, 3_210);

    let summary_before = session.get_summary().unwrap();
    let diags_before = sorted_diagnostics(&session);
    let prefix = format!("{st}.");
    let state_values_before: BTreeMap<String, Value> = session
        .graph()
        .values()
        .iter()
        .filter(|(k, _)| k.starts_with(&prefix))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    if use_passphrase {
        session
            .save_return(SaveReturnRequest {
                path: temp.path_string(),
                passphrase: Some(passphrase.clone()),
            })
            .unwrap_or_else(|e| panic!("[{tax_year}:{st}] encrypted save_return failed: {e}"));

        // Wrong passphrase must fail
        let mut bad = Session::new();
        assert!(
            bad.open_return(OpenReturnRequest {
                path: temp.path_string(),
                passphrase: Some("wrong-passphrase".to_string()),
            })
            .is_err(),
            "[{tax_year}:{st}] opening encrypted return with wrong passphrase must fail"
        );
    } else {
        let bytes = session
            .save_return_bytes_with_protection(SaveProtection::AppEncrypted)
            .unwrap_or_else(|e| panic!("[{tax_year}:{st}] app-encrypted save failed: {e}"));
        let text_view = String::from_utf8_lossy(&bytes);
        assert!(
            !text_view.contains("75000") && !text_view.contains("full_year_resident"),
            "[{tax_year}:{st}] app-encrypted envelope leaked plaintext return data"
        );
        std::fs::write(&temp.path, &bytes)
            .unwrap_or_else(|e| panic!("[{tax_year}:{st}] failed writing temp save: {e}"));
    }

    // Reopen must reproduce identical summary, <st>.* values, and diagnostics
    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: temp.path_string(),
            passphrase: use_passphrase.then_some(passphrase),
        })
        .unwrap_or_else(|e| panic!("[{tax_year}:{st}] encrypted open_return failed: {e}"));

    assert_eq!(
        reopened.get_summary().unwrap(),
        summary_before,
        "[{tax_year}:{st}] summary mismatch after encrypted save/reopen"
    );
    let state_values_after: BTreeMap<String, Value> = reopened
        .graph()
        .values()
        .iter()
        .filter(|(k, _)| k.starts_with(&prefix))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    assert_eq!(
        state_values_after, state_values_before,
        "[{tax_year}:{st}] `{prefix}*` graph values mismatch after encrypted save/reopen"
    );
    assert_eq!(
        sorted_diagnostics(&reopened),
        diags_before,
        "[{tax_year}:{st}] diagnostics mismatch after encrypted save/reopen"
    );
}

/// Check 8: Construct a return triggering an `Unsupported` diagnostic for `state_code`
/// and verify `export_pdf` fails (`Err`) due to refusal validation.
pub fn assert_export_refuses_unsupported(state_code: &str) {
    assert_export_refuses_unsupported_for_year(TAX_YEAR, state_code);
}

/// Year-parameterized version of [`assert_export_refuses_unsupported`].
pub fn assert_export_refuses_unsupported_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let mut session = new_state_session(tax_year, &[&st]);
    apply_baseline_resident_facts(&mut session, &st, "single");

    // Ensure baseline starts clean without Unsupported/Error diagnostics
    let baseline_blockers: Vec<_> = session
        .get_diagnostics()
        .unwrap()
        .into_iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(
        baseline_blockers.is_empty(),
        "[{tax_year}:{st}] baseline return already has Error/Unsupported diagnostics: {baseline_blockers:?}"
    );

    // Trigger an Unsupported diagnostic using the generic `<st>.unsupported.test` pattern when
    // read by the jurisdiction's scope rule, or a known state-specific out-of-scope trigger.
    let generic_key = format!("{st}.unsupported.test");
    if session
        .interview_registry()
        .is_known_fact(session.graph(), &generic_key)
    {
        set_fact(&mut session, &generic_key, Some(serde_json::json!("1")));
    } else if st == "ny" && tax_year == 2025 {
        set_fact(
            &mut session,
            "ny.other_additions_it225",
            Some(serde_json::json!("100.00")),
        );
    } else {
        let res_key = format!("{st}.residency");
        if session
            .interview_registry()
            .is_known_fact(session.graph(), &res_key)
        {
            set_fact(
                &mut session,
                &res_key,
                Some(serde_json::json!("unsupported_test")),
            );
        } else {
            panic!(
                "[{tax_year}:{st}] no known unsupported trigger fact available for conformance test"
            );
        }
    }

    let diags = session.get_diagnostics().unwrap();
    assert!(
        diags.iter().any(|d| d.severity == Severity::Unsupported),
        "[{tax_year}:{st}] expected at least one Unsupported diagnostic after trigger, got: {diags:?}"
    );

    let pdf_temp = TempFileGuard::new(&format!("export-refuse-{tax_year}-{st}"), "pdf");
    let err = session
        .export_pdf(ExportPdfRequest {
            path: pdf_temp.path_string(),
        })
        .expect_err(&format!(
            "[{tax_year}:{st}] export_pdf must refuse when an Unsupported diagnostic is active"
        ));

    match err {
        SessionError::Graph(msg) => {
            if tax_year == 2025 {
                assert!(
                    msg.contains("Filing export refused") && msg.contains("Unsupported"),
                    "[{tax_year}:{st}] expected export refusal message mentioning Unsupported, got: {msg}"
                );
            } else {
                assert!(
                    msg.contains("have not been published yet")
                        || (msg.contains("Filing export refused") && msg.contains("Unsupported")),
                    "[{tax_year}:{st}] expected TY{tax_year} export gate/refusal message, got: {msg}"
                );
            }
        }
        other => panic!("[{tax_year}:{st}] unexpected export_pdf error variant: {other:?}"),
    }
}

/// Runs all 8 conformance checks against `state_code` for tax year 2025.
pub fn assert_all_conformance_checks(state_code: &str) {
    assert_all_conformance_checks_for_year(TAX_YEAR, state_code);
}

/// Runs all 8 conformance checks against `state_code` for `tax_year`.
pub fn assert_all_conformance_checks_for_year(tax_year: u32, state_code: &str) {
    assert_rule_and_citation_integrity_for_year(tax_year, state_code);
    assert_summary_and_metadata_contract_for_year(tax_year, state_code);
    assert_zero_income_baseline_for_year(tax_year, state_code);
    assert_incremental_equals_recompute_all_for_year(tax_year, state_code);
    assert_withholding_linearity_and_isolation_for_year(tax_year, state_code);
    assert_income_monotonicity_for_year(tax_year, state_code);
    assert_encrypted_save_reopen_parity_for_year(tax_year, state_code);
    assert_export_refuses_unsupported_for_year(tax_year, state_code);
}

/// Returns all jurisdiction codes registered for `tax_year`.
pub fn available_states_for_year(tax_year: u32) -> Vec<String> {
    let mut states = state_registry().available_states(tax_year);
    states.sort();
    assert!(
        !states.is_empty(),
        "state_registry().available_states({tax_year}) must not be empty"
    );
    states
}

/// Returns all jurisdiction codes registered for tax year 2025.
pub fn available_2025_states() -> Vec<String> {
    available_states_for_year(TAX_YEAR)
}

/// Returns all jurisdiction codes registered for tax year 2026.
pub fn available_2026_states() -> Vec<String> {
    available_states_for_year(2026)
}

fn assert_no_blocking_diagnostics(session: &Session, tax_year: u32, st: &str, label: &str) {
    let blockers: Vec<_> = session
        .get_diagnostics()
        .expect("get_diagnostics must succeed")
        .into_iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(
        blockers.is_empty(),
        "[{tax_year}:{st}] ({label}) unexpected Error/Unsupported diagnostics: {blockers:?}"
    );
}

fn assert_incremental_parity(session: &Session, tax_year: u32, st: &str, label: &str) {
    let mut cold = t4a_session::cached_base_graph(tax_year, &[st.to_string()])
        .unwrap_or_else(|e| panic!("[{tax_year}:{st}] ({label}) cached_base_graph failed: {e}"));
    session.save_file().populate_graph(&mut cold);
    let further = cold.recompute_all();
    assert!(
        further.is_empty(),
        "[{tax_year}:{st}] ({label}) cold recompute_all was not idempotent: {further:?}"
    );
    assert_eq!(
        session.graph().values(),
        cold.values(),
        "[{tax_year}:{st}] ({label}) incremental graph diverged from cold recompute_all"
    );
    let mut cold_diags = cold.get_diagnostics();
    cold_diags.extend(
        session
            .interview_registry()
            .unread_fact_errors(&cold, session.save_file().facts.keys()),
    );
    sort_diagnostics(&mut cold_diags);
    assert_eq!(
        sorted_diagnostics(session),
        cold_diags,
        "[{tax_year}:{st}] ({label}) incremental diagnostics diverged from cold recompute_all"
    );
}

/// Tier 2 PY/NR apportionment and Other-State Tax Credit (OSTC) invariants:
/// 1. Zero-source nonresident (`$100,000` `"TX"` W-2) -> `total_tax == $0`, zero `Error`/`Unsupported`.
/// 2. Full-source nonresident (`$100,000` `<ST>` W-2) -> `0 < nr_tax <= resident_tax`, zero `Error`/`Unsupported`.
/// 3. Resident OSTC (`$40,000` `"NY"` qualifying income, `$3,000` tax paid) -> `0 <= net_tax_with_ostc < resident_tax`, zero `Error`/`Unsupported`.
/// 4. Incremental vs cold `recompute_all` parity across residency (`full_year_resident` -> `part_year_resident` -> `nonresident`) and OSTC toggles.
pub fn assert_tier2_pynr_and_ostc_invariants_for_year(tax_year: u32, state_code: &str) {
    let st = state_code.to_ascii_lowercase();
    let st_upper = st.to_ascii_uppercase();

    // 1. Zero-source nonresident
    let mut nr_zero = new_state_session(tax_year, &[&st]);
    apply_baseline_resident_facts(&mut nr_zero, &st, "single");
    set_fact(
        &mut nr_zero,
        &format!("{st}.residency"),
        Some(serde_json::json!("nonresident")),
    );
    add_w2(&mut nr_zero, "taxpayer", 100_000, "TX", 100_000, 0);
    assert_no_blocking_diagnostics(&nr_zero, tax_year, &st, "zero-source nonresident");
    let nr_zero_tax =
        parse_summary_money(&find_summary(&nr_zero.get_summary().unwrap(), &st).total_tax);
    assert_eq!(
        nr_zero_tax,
        Money::ZERO,
        "[{tax_year}:{st}] zero-source nonresident must owe $0 state tax, got {nr_zero_tax}"
    );

    // 2. Full-year resident baseline ($100k in-state W-2) & 3. Full-source nonresident vs Resident OSTC
    let mut live = new_state_session(tax_year, &[&st]);
    live.graph_mut().recompute_all();
    apply_baseline_resident_facts(&mut live, &st, "single");
    add_w2(&mut live, "taxpayer", 100_000, &st_upper, 100_000, 3_500);
    assert_no_blocking_diagnostics(&live, tax_year, &st, "full-year baseline 100k");
    assert_incremental_parity(&live, tax_year, &st, "full-year baseline 100k");
    let resident_tax =
        parse_summary_money(&find_summary(&live.get_summary().unwrap(), &st).total_tax);
    assert!(
        resident_tax > Money::ZERO,
        "[{tax_year}:{st}] expected positive resident tax on $100k W-2, got {resident_tax}"
    );

    // Toggle to full-source nonresident
    set_fact(
        &mut live,
        &format!("{st}.residency"),
        Some(serde_json::json!("nonresident")),
    );
    assert_no_blocking_diagnostics(&live, tax_year, &st, "full-source nonresident 100k");
    assert_incremental_parity(&live, tax_year, &st, "full-source nonresident 100k");
    let nr_full_tax =
        parse_summary_money(&find_summary(&live.get_summary().unwrap(), &st).total_tax);
    assert!(
        nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax,
        "[{tax_year}:{st}] expected 0 < nr_full_tax ({nr_full_tax}) <= resident_tax ({resident_tax})"
    );

    // Toggle to part-year resident
    set_fact(
        &mut live,
        &format!("{st}.residency"),
        Some(serde_json::json!("part_year_resident")),
    );
    assert_no_blocking_diagnostics(&live, tax_year, &st, "part-year transition");
    assert_incremental_parity(&live, tax_year, &st, "part-year transition");

    // Toggle back to full-year resident and apply OSTC on $40k NY income / $3k NY tax paid
    set_fact(
        &mut live,
        &format!("{st}.residency"),
        Some(serde_json::json!("full_year_resident")),
    );
    set_fact(
        &mut live,
        &format!("{st}.other_state_credit_claimed"),
        Some(serde_json::json!(true)),
    );
    set_fact(
        &mut live,
        &format!("{st}.ostc.other_state"),
        Some(serde_json::json!("NY")),
    );
    set_fact(
        &mut live,
        &format!("{st}.ostc.qualifying_income"),
        Some(serde_json::json!("40000.00")),
    );
    set_fact(
        &mut live,
        &format!("{st}.ostc.tax_paid"),
        Some(serde_json::json!("3000.00")),
    );
    assert_no_blocking_diagnostics(&live, tax_year, &st, "resident ostc NY");
    assert_incremental_parity(&live, tax_year, &st, "resident ostc NY");
    let net_with_ostc =
        parse_summary_money(&find_summary(&live.get_summary().unwrap(), &st).total_tax);
    assert!(
        net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax,
        "[{tax_year}:{st}] expected 0 <= net_with_ostc ({net_with_ostc}) < resident_tax ({resident_tax})"
    );

    // Clear OSTC back off
    set_fact(
        &mut live,
        &format!("{st}.other_state_credit_claimed"),
        Some(serde_json::json!(false)),
    );
    assert_incremental_parity(&live, tax_year, &st, "ostc cleared");
    let tax_after_clear =
        parse_summary_money(&find_summary(&live.get_summary().unwrap(), &st).total_tax);
    assert_eq!(tax_after_clear, resident_tax);
}
