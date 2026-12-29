//! Tax session manager implementing the `docs/ENGINE_API.md` contract.

pub mod amend;
pub mod crypto;
#[cfg(test)]
mod demo_rules;
pub mod export;
mod form_descriptions;
pub mod history;
mod interview_enrichment;
mod schc_interview;
pub mod session;
pub mod types;

#[cfg(kani)]
mod kani_proofs;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

pub use amend::{AmendInputs, AmendLine, AmendReturnView};
pub use crypto::{
    CodecRegistry, CryptoError, MAGIC_HEADER_V2, ReturnCodec, SaveProtection, decrypt_any,
    decrypt_with_passphrase, encrypt_envelope_v2, encrypt_with_passphrase, requires_passphrase,
};
pub use form_descriptions::is_unhelpful_form_label;
pub use history::{
    AutoSaveResult, AutoSaveSettings, AutoSaveSettingsUpdate, AutoSaveSettingsUpdateResult,
    HistorySaveOutcome, HistorySnapshotMeta, HistoryStore, HistoryTrigger, RestoredHistoryResult,
    default_history_dir,
};
pub use session::{Session, SessionError};
pub use t4a_model::{
    CapitalLossHistory, CapitalLossYearRecord, CarryoverHistory, CharitableCarryoverHistoryItem,
    MortgagePointsHistory, RentalDepreciationHistory, ResumeState,
};
pub use types::*;

type BaseTemplateKey = (u32, Vec<String>);
type BaseTemplateCache =
    HashMap<BaseTemplateKey, (t4a_graph::Graph, Arc<t4a_model::InterviewRegistry>)>;
type SessionInterviewCache = HashMap<BaseTemplateKey, Arc<t4a_model::InterviewRegistry>>;

static DEFAULT_STATE_REGISTRY: OnceLock<Arc<t4a_state::StateRegistry>> = OnceLock::new();
static BASE_TEMPLATE_CACHE: OnceLock<RwLock<BaseTemplateCache>> = OnceLock::new();
static SESSION_INTERVIEW_CACHE: OnceLock<RwLock<SessionInterviewCache>> = OnceLock::new();

pub(crate) fn shared_state_registry() -> Arc<t4a_state::StateRegistry> {
    Arc::clone(DEFAULT_STATE_REGISTRY.get_or_init(|| {
        let mut registry = t4a_state::StateRegistry::new();
        registry.register(Arc::new(t4a_ca_2025::California2025));
        registry.register(Arc::new(t4a_ca_2026::California2026));
        registry.register(Arc::new(t4a_ny_2025::NewYork2025));
        registry.register(Arc::new(t4a_ny_2026::NewYork2026));
        t4a_states_2025::register_all(&mut registry);
        t4a_states_2026::register_all(&mut registry);
        Arc::new(registry)
    }))
}

/// Production state modules. Kept at the composition boundary so state crates
/// can depend on the framework without creating a dependency cycle.
pub fn state_registry() -> t4a_state::StateRegistry {
    shared_state_registry().as_ref().clone()
}

fn normalize_state_codes(states: &[String]) -> Vec<String> {
    states.iter().map(|s| s.to_ascii_lowercase()).collect()
}

pub(crate) fn expand_household_questions(interview: &mut t4a_model::InterviewRegistry) {
    let patterns: Vec<String> = interview
        .questions()
        .iter()
        .filter(|q| {
            q.fact.starts_with("us.person.*.") || q.fact.starts_with("ca.ftb3532.person.*.")
        })
        .map(|q| q.fact.clone())
        .collect();
    let household_limit = interview
        .groups()
        .iter()
        .find(|group| group.kind == "us.person")
        .map_or(0, |group| group.max);
    let expansions: Vec<(&str, usize)> = patterns
        .iter()
        .map(|pattern| (pattern.as_str(), household_limit))
        .collect();
    interview.expand_many_question_instances(&expansions);
}

pub(crate) fn build_base_graph_and_interview(
    tax_year: u32,
    states: &[String],
    reg: &t4a_state::StateRegistry,
) -> Result<(t4a_graph::Graph, t4a_model::InterviewRegistry), SessionError> {
    if !matches!(tax_year, 2025 | 2026) {
        return Err(SessionError::UnsupportedJurisdiction {
            jurisdiction: "us".into(),
            tax_year,
        });
    }
    let mut state_mods = Vec::with_capacity(states.len());
    for state_code in states {
        let state_mod =
            reg.get(state_code, tax_year)
                .ok_or_else(|| SessionError::UnsupportedJurisdiction {
                    jurisdiction: state_code.clone(),
                    tax_year,
                })?;
        state_mods.push(state_mod);
    }

    let (mut graph, mut interview) = if states.is_empty() {
        let mut graph = t4a_graph::Graph::new();
        let mut interview = t4a_model::InterviewRegistry::new();
        let mut fed_err: Option<SessionError> = None;
        graph
            .register_batch(|g| {
                if let Err(err) = register_federal_rules(tax_year, "us", g, &mut interview) {
                    fed_err = Some(err);
                }
                Ok(())
            })
            .map_err(|e| SessionError::Graph(e.to_string()))?;
        if let Some(err) = fed_err {
            return Err(err);
        }
        (graph, interview)
    } else {
        let (graph, fed_interview) = cached_base_graph_and_interview_arc(tax_year, &[])?;
        (graph, (*fed_interview).clone())
    };

    if !state_mods.is_empty() {
        graph
            .register_batch(|g| {
                for state_mod in &state_mods {
                    state_mod.register_rules(g)?;
                }
                Ok(())
            })
            .map_err(|e| SessionError::Graph(e.to_string()))?;
        for state_mod in &state_mods {
            state_mod.register_interview(&mut interview);
        }
    }
    graph.recompute_all();
    Ok((graph, interview))
}

/// Returns a cloned base graph for `(tax_year, states)`,
/// caching rule compilation and single-batch topological sorting across calls and threads.
pub fn cached_base_graph(
    tax_year: u32,
    states: &[String],
) -> Result<t4a_graph::Graph, SessionError> {
    let (graph, _) = cached_base_graph_and_interview_arc(tax_year, states)?;
    Ok(graph)
}

/// Returns a cloned base graph and shared unexpanded interview registry for `(tax_year, states)`,
/// caching rule compilation and single-batch topological sorting across calls and threads.
pub fn cached_base_graph_and_interview_arc(
    tax_year: u32,
    states: &[String],
) -> Result<(t4a_graph::Graph, Arc<t4a_model::InterviewRegistry>), SessionError> {
    let key = (tax_year, normalize_state_codes(states));
    let cache = BASE_TEMPLATE_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some((graph, interview)) = cache.read().expect("base template lock poisoned").get(&key) {
        return Ok((graph.clone(), Arc::clone(interview)));
    }
    let reg = shared_state_registry();
    let (graph, interview) = build_base_graph_and_interview(tax_year, &key.1, &reg)?;
    let built = (graph, Arc::new(interview));
    let mut guard = cache.write().expect("base template lock poisoned");
    let entry = guard
        .entry(key)
        .or_insert_with(|| (built.0.clone(), Arc::clone(&built.1)));
    Ok((entry.0.clone(), Arc::clone(&entry.1)))
}

/// Returns a cloned base graph and unexpanded interview registry for `(tax_year, states)`,
/// caching rule compilation and single-batch topological sorting across calls and threads.
pub fn cached_base_graph_and_interview(
    tax_year: u32,
    states: &[String],
) -> Result<(t4a_graph::Graph, t4a_model::InterviewRegistry), SessionError> {
    let (graph, interview) = cached_base_graph_and_interview_arc(tax_year, states)?;
    Ok((graph, (*interview).clone()))
}

pub(crate) fn cached_session_interview(
    tax_year: u32,
    states: &[String],
) -> Result<Arc<t4a_model::InterviewRegistry>, SessionError> {
    let key = (tax_year, normalize_state_codes(states));
    let cache = SESSION_INTERVIEW_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(hit) = cache
        .read()
        .expect("session interview lock poisoned")
        .get(&key)
    {
        return Ok(Arc::clone(hit));
    }
    let arc_interview = if key.1.is_empty() {
        let (graph, base_interview) = cached_base_graph_and_interview_arc(tax_year, &[])?;
        let mut expanded = (*base_interview).clone();
        expand_household_questions(&mut expanded);
        schc_interview::enrich_schedule_c_questions(&mut expanded, tax_year);
        interview_enrichment::enrich_federal_form_questions(&mut expanded);
        // Remove derived Schedule E / Form 8582 output lines that cannot be edited
        // via set_fact so they do not appear as broken money inputs inside Rental Property cards.
        expanded.retain_questions(|q| {
            !(graph.derived_defs().contains_key(&q.fact) && is_rental_computed_output_fact(&q.fact))
        });
        Arc::new(expanded)
    } else {
        let fed_interview = cached_session_interview(tax_year, &[])?;
        let reg = shared_state_registry();
        let mut state_mods = Vec::with_capacity(key.1.len());
        for state_code in &key.1 {
            let state_mod = reg.get(state_code, tax_year).ok_or_else(|| {
                SessionError::UnsupportedJurisdiction {
                    jurisdiction: state_code.clone(),
                    tax_year,
                }
            })?;
            state_mods.push(state_mod);
        }
        let mut expanded = (*fed_interview).clone();
        for state_mod in &state_mods {
            state_mod.register_interview(&mut expanded);
        }
        let has_ca = key.1.iter().any(|s| s == "ca");
        if has_ca {
            expand_household_questions(&mut expanded);
        }
        interview_enrichment::enrich_state_form_questions(&mut expanded, &key.1);
        if has_ca {
            let graph = cached_base_graph(tax_year, &key.1)?;
            expanded.retain_questions(|q| {
                !(q.fact.starts_with("ca.ftb3885a.") && graph.derived_defs().contains_key(&q.fact))
            });
        }
        Arc::new(expanded)
    };
    let mut guard = cache.write().expect("session interview lock poisoned");
    let entry = guard
        .entry(key)
        .or_insert_with(|| Arc::clone(&arc_interview));
    Ok(Arc::clone(entry))
}

fn is_rental_computed_output_fact(fact: &str) -> bool {
    fact.starts_with("us.sche.l")
        || fact.starts_with("us.f8582.l")
        || fact.starts_with("ca.ftb3885a.")
        || (fact.starts_with("us.rental.property.")
            && (fact.ends_with(".l18")
                || fact.ends_with(".l20")
                || fact.ends_with(".l21")
                || fact.ends_with(".l22")
                || fact.ends_with(".unallowed_loss_carryforward")))
}

pub(crate) fn cached_session_graph_and_interview(
    tax_year: u32,
    states: &[String],
) -> Result<(t4a_graph::Graph, Arc<t4a_model::InterviewRegistry>), SessionError> {
    let interview = cached_session_interview(tax_year, states)?;
    let graph = cached_base_graph(tax_year, states)?;
    Ok((graph, interview))
}

/// Selects an implemented federal rule set by tax year and jurisdiction.
pub fn register_federal_rules(
    tax_year: u32,
    jurisdiction: &str,
    graph: &mut t4a_graph::Graph,
    interview: &mut t4a_model::InterviewRegistry,
) -> Result<(), SessionError> {
    match (tax_year, jurisdiction) {
        (2025, "us") => {
            t4a_fed_2025::register(graph, interview).map_err(|e| SessionError::Graph(e.to_string()))
        }
        (2026, "us") => {
            t4a_fed_2026::register(graph, interview).map_err(|e| SessionError::Graph(e.to_string()))
        }
        _ => Err(SessionError::UnsupportedJurisdiction {
            jurisdiction: jurisdiction.into(),
            tax_year,
        }),
    }
}

#[cfg(test)]
mod base_graph_tests {
    use super::*;
    use crate::types::{NewReturnRequest, SetFactRequest};

    #[test]
    fn incremental_set_fact_populates_ky_standard_deduction_and_ostc_without_recompute_all() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec!["il".into(), "ky".into()],
            })
            .expect("new_return 2026 il+ky");

        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            ("us.w2.0.box1", serde_json::json!("60000")),
            ("us.w2.0.box15", serde_json::json!("KY")),
            ("us.w2.0.box16", serde_json::json!("60000")),
            ("us.w2.1.box1", serde_json::json!("40000")),
            ("us.w2.1.box15", serde_json::json!("NY")),
            ("us.w2.1.box16", serde_json::json!("40000")),
            ("ky.residency", serde_json::json!("full_year_resident")),
            ("ky.other_state_credit_claimed", serde_json::json!(true)),
            ("ky.ostc.other_state", serde_json::json!("NY")),
            ("ky.ostc.qualifying_income", serde_json::json!("40000")),
            ("ky.ostc.tax_paid", serde_json::json!("3000")),
            ("il.residency", serde_json::json!("nonresident")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .expect("set_fact");
        }

        let std_ded = session.explain("ky.f740.l10").expect("explain ky.f740.l10");
        assert_eq!(std_ded.value.as_deref(), Some("3360.00"));

        let summary = session.get_summary().expect("get_summary");
        let ky = summary
            .jurisdictions
            .iter()
            .find(|j| j.id == "ky")
            .expect("ky jurisdiction summary");
        assert_eq!(ky.total_tax, "1982.00");
        let il = summary
            .jurisdictions
            .iter()
            .find(|j| j.id == "il")
            .expect("il jurisdiction summary");
        assert_eq!(il.total_tax, "0.00");

        let sch_itc = session
            .get_form(crate::types::GetFormRequest {
                form: "ky.sch_itc".into(),
            })
            .expect("get_form ky.sch_itc");
        let ws_l10 = sch_itc
            .lines
            .iter()
            .find(|l| l.id == "ky.ostc.ws.l10")
            .expect("ky.ostc.ws.l10 on ky.sch_itc");
        assert_eq!(ws_l10.value.as_deref(), Some("1400.00"));

        let mut pa_session = Session::new();
        pa_session
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec!["pa".into()],
            })
            .expect("new_return 2026 pa");
        let pa40 = pa_session
            .get_form(crate::types::GetFormRequest {
                form: "pa40".into(),
            })
            .expect("get_form pa40");
        assert!(pa40.lines.iter().any(|l| l.id.starts_with("pa.pa40.")));
    }

    #[test]
    fn cached_session_interview_matches_full_enrichment_for_representative_states() {
        for state in ["ca", "ny", "il", "tx"] {
            let states = vec![state.to_string()];
            let (graph, base_interview) =
                cached_base_graph_and_interview_arc(2025, &states).expect("base template");
            let mut full = (*base_interview).clone();
            expand_household_questions(&mut full);
            schc_interview::enrich_schedule_c_questions(&mut full, 2025);
            interview_enrichment::enrich_other_form_questions(&mut full);
            full.retain_questions(|q| {
                !(graph.derived_defs().contains_key(&q.fact)
                    && is_rental_computed_output_fact(&q.fact))
            });

            let cached = cached_session_interview(2025, &states).expect("cached interview");
            let snapshot = |reg: &t4a_model::InterviewRegistry| {
                let mut rows: Vec<_> = reg
                    .questions()
                    .iter()
                    .map(|q| {
                        (
                            q.fact.clone(),
                            q.label.clone(),
                            q.help.clone(),
                            format!("{:?}", q.kind),
                            q.required,
                            q.choices
                                .as_ref()
                                .map(|cs| {
                                    cs.iter()
                                        .map(|c| (c.value.clone(), c.label.clone()))
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default(),
                        )
                    })
                    .collect();
                rows.sort();
                rows
            };
            assert_eq!(
                snapshot(&cached),
                snapshot(&full),
                "cached_session_interview diverged from full enrichment for state={state}"
            );
        }
    }
}
