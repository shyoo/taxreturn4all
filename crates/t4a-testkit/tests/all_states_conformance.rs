//! Automatic 8-point conformance suite across every jurisdiction registered for TY2025 and TY2026.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use t4a_testkit::conformance::{
    assert_encrypted_save_reopen_parity_for_year_with_mode,
    assert_export_refuses_unsupported_for_year, assert_income_monotonicity_for_year,
    assert_incremental_equals_recompute_all_for_year, assert_rule_and_citation_integrity_for_year,
    assert_summary_and_metadata_contract_for_year, assert_tier2_pynr_and_ostc_invariants_for_year,
    assert_withholding_linearity_and_isolation_for_year, assert_zero_income_baseline_for_year,
    available_2025_states, available_2026_states,
};

fn encrypted_save_reopen_check(tax_year: u32, state_code: &str) {
    let use_passphrase = matches!(state_code, "ca" | "ny");
    assert_encrypted_save_reopen_parity_for_year_with_mode(tax_year, state_code, use_passphrase);
}

fn inner_thread_count() -> usize {
    std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

type Job = Box<dyn FnOnce() + Send>;

struct WorkerPool {
    queue: Mutex<VecDeque<Job>>,
    available: Condvar,
}

impl WorkerPool {
    fn global() -> &'static Self {
        static POOL: OnceLock<&'static WorkerPool> = OnceLock::new();
        POOL.get_or_init(|| {
            let workers = inner_thread_count();
            let pool: &'static WorkerPool = Box::leak(Box::new(WorkerPool {
                queue: Mutex::new(VecDeque::new()),
                available: Condvar::new(),
            }));
            for idx in 0..workers {
                std::thread::Builder::new()
                    .name(format!("t4a-conformance-{idx}"))
                    .spawn(move || {
                        loop {
                            let job = {
                                let mut guard = pool.queue.lock().unwrap();
                                loop {
                                    if let Some(job) = guard.pop_front() {
                                        break job;
                                    }
                                    guard = pool.available.wait(guard).unwrap();
                                }
                            };
                            job();
                        }
                    })
                    .expect("spawn conformance worker thread");
            }
            pool
        })
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}

fn run_for_states_parallel(tax_year: u32, check_name: &'static str, check: fn(u32, &str)) {
    let states = if tax_year == 2026 {
        available_2026_states()
    } else {
        available_2025_states()
    };
    let refs: Vec<&str> = states.iter().map(String::as_str).collect();
    run_for_state_list_parallel(tax_year, check_name, &refs, check);
}

fn run_for_state_list_parallel(
    tax_year: u32,
    check_name: &'static str,
    states: &[&str],
    check: fn(u32, &str),
) {
    let total = states.len();
    let pool = WorkerPool::global();
    let state = Arc::new((
        Mutex::new(Vec::<String>::new()),
        Mutex::new(total),
        Condvar::new(),
    ));

    {
        let mut queue = pool.queue.lock().unwrap();
        for &st in states {
            let st_owned = st.to_string();
            let state_cl = Arc::clone(&state);
            queue.push_back(Box::new(move || {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    check(tax_year, &st_owned)
                }));
                if let Err(err) = res {
                    state_cl.0.lock().unwrap().push(format!(
                        "[{tax_year}:{check_name}:{st_owned}] {}",
                        panic_message(err)
                    ));
                }
                let mut rem = state_cl.1.lock().unwrap();
                *rem -= 1;
                if *rem == 0 {
                    state_cl.2.notify_all();
                }
            }));
        }
        pool.available.notify_all();
    }

    let mut rem = state.1.lock().unwrap();
    while *rem > 0 {
        rem = state.2.wait(rem).unwrap();
    }
    let mut failures = state.0.lock().unwrap();
    if !failures.is_empty() {
        failures.sort();
        panic!(
            "{} failure(s) in {check_name} (TY{tax_year}):\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

#[test]
fn all_states_rule_and_citation_integrity() {
    run_for_states_parallel(
        2025,
        "rule_and_citation_integrity",
        assert_rule_and_citation_integrity_for_year,
    );
}

#[test]
fn all_states_summary_and_metadata_contract() {
    run_for_states_parallel(
        2025,
        "summary_and_metadata_contract",
        assert_summary_and_metadata_contract_for_year,
    );
}

#[test]
fn all_states_zero_income_baseline() {
    run_for_states_parallel(
        2025,
        "zero_income_baseline",
        assert_zero_income_baseline_for_year,
    );
}

#[test]
fn all_states_incremental_equals_recompute_all() {
    run_for_states_parallel(
        2025,
        "incremental_equals_recompute_all",
        assert_incremental_equals_recompute_all_for_year,
    );
}

#[test]
fn all_states_withholding_linearity_and_isolation() {
    run_for_states_parallel(
        2025,
        "withholding_linearity_and_isolation",
        assert_withholding_linearity_and_isolation_for_year,
    );
}

#[test]
fn all_states_income_monotonicity() {
    run_for_states_parallel(
        2025,
        "income_monotonicity",
        assert_income_monotonicity_for_year,
    );
}

#[test]
fn all_states_encrypted_save_reopen_parity() {
    run_for_states_parallel(
        2025,
        "encrypted_save_reopen_parity",
        encrypted_save_reopen_check,
    );
}

#[test]
fn all_states_export_refuses_unsupported() {
    run_for_states_parallel(
        2025,
        "export_refuses_unsupported",
        assert_export_refuses_unsupported_for_year,
    );
}

#[test]
fn ty2026_rule_and_citation_integrity() {
    run_for_states_parallel(
        2026,
        "rule_and_citation_integrity",
        assert_rule_and_citation_integrity_for_year,
    );
}

#[test]
fn ty2026_summary_and_metadata_contract() {
    run_for_states_parallel(
        2026,
        "summary_and_metadata_contract",
        assert_summary_and_metadata_contract_for_year,
    );
}

#[test]
fn ty2026_zero_income_baseline() {
    run_for_states_parallel(
        2026,
        "zero_income_baseline",
        assert_zero_income_baseline_for_year,
    );
}

#[test]
fn ty2026_incremental_equals_recompute_all() {
    run_for_states_parallel(
        2026,
        "incremental_equals_recompute_all",
        assert_incremental_equals_recompute_all_for_year,
    );
}

#[test]
fn ty2026_withholding_linearity_and_isolation() {
    run_for_states_parallel(
        2026,
        "withholding_linearity_and_isolation",
        assert_withholding_linearity_and_isolation_for_year,
    );
}

#[test]
fn ty2026_income_monotonicity() {
    run_for_states_parallel(
        2026,
        "income_monotonicity",
        assert_income_monotonicity_for_year,
    );
}

#[test]
fn ty2026_encrypted_save_reopen_parity() {
    run_for_states_parallel(
        2026,
        "encrypted_save_reopen_parity",
        encrypted_save_reopen_check,
    );
}

#[test]
fn ty2026_export_refuses_unsupported() {
    run_for_states_parallel(
        2026,
        "export_refuses_unsupported",
        assert_export_refuses_unsupported_for_year,
    );
}

#[test]
fn ty2026_wave_a_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_a_tier2",
        &["il", "pa", "nj", "va", "ga"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}

#[test]
fn ty2026_wave_b_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_b_tier2",
        &["oh", "nc", "mi"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}

#[test]
fn ty2026_wave_c_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_c_tier2",
        &["co", "mn", "wi", "in", "mo", "az"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}

#[test]
fn ty2026_wave_d_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_d_tier2",
        &["al", "ct", "ky", "la", "ok", "ut"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}

#[test]
fn ty2026_wave_e_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_e_tier2",
        &["ia", "ks", "ms", "ne", "wv"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}

#[test]
fn ty2026_wave_f_tier2_conformance() {
    run_for_state_list_parallel(
        2026,
        "wave_f_tier2",
        &["de", "hi", "pr", "ri", "vt"],
        assert_tier2_pynr_and_ostc_invariants_for_year,
    );
}
