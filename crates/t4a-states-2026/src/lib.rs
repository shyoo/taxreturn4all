//! Tax year 2026 modules for US states.
//!
//! Individual jurisdiction modules register themselves into [`t4a_state::StateRegistry`]
//! through [`register_all`].

use t4a_state::StateRegistry;

pub mod ak;
pub mod al;
pub mod az;
pub mod co;
pub mod ct;
pub mod de;
pub mod fl;
pub mod ga;
pub mod hi;
pub mod ia;
pub mod il;
pub mod r#in;
pub mod ks;
pub mod ky;
pub mod la;
pub mod mi;
pub mod mn;
pub mod mo;
pub mod ms;
pub mod nc;
pub mod ne;
pub mod nh;
pub mod nj;
pub mod nm;
pub mod nv;
pub mod oh;
pub mod ok;
pub mod pa;
pub mod pr;
pub mod ri;
pub mod sd;
pub mod tn;
pub mod tx;
pub mod ut;
pub mod va;
pub mod vt;
pub mod wa;
pub mod wi;
pub mod wv;
pub mod wy;

/// Registers all implemented TY2026 state jurisdiction modules into `registry`.
pub fn register_all(registry: &mut StateRegistry) {
    registry.register(ak::module());
    registry.register(al::module());
    registry.register(az::module());
    registry.register(co::module());
    registry.register(ct::module());
    registry.register(de::module());
    registry.register(fl::module());
    registry.register(ga::module());
    registry.register(hi::module());
    registry.register(ia::module());
    registry.register(il::module());
    registry.register(r#in::module());
    registry.register(ks::module());
    registry.register(ky::module());
    registry.register(la::module());
    registry.register(mi::module());
    registry.register(mn::module());
    registry.register(mo::module());
    registry.register(ms::module());
    registry.register(nc::module());
    registry.register(ne::module());
    registry.register(nh::module());
    registry.register(nj::module());
    registry.register(nm::module());
    registry.register(nv::module());
    registry.register(oh::module());
    registry.register(ok::module());
    registry.register(pa::module());
    registry.register(pr::module());
    registry.register(ri::module());
    registry.register(sd::module());
    registry.register(tn::module());
    registry.register(tx::module());
    registry.register(ut::module());
    registry.register(va::module());
    registry.register(vt::module());
    registry.register(wa::module());
    registry.register(wi::module());
    registry.register(wv::module());
    registry.register(wy::module());
}

#[cfg(test)]
pub(crate) fn cached_fed_state_graph(
    code: &str,
    module: &dyn t4a_state::StateModule,
) -> (t4a_graph::Graph, t4a_model::InterviewRegistry) {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};
    type CacheMap = HashMap<String, (t4a_graph::Graph, t4a_model::InterviewRegistry)>;
    static CACHE: OnceLock<RwLock<CacheMap>> = OnceLock::new();

    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(hit) = cache.read().unwrap().get(code) {
        return hit.clone();
    }

    let mut graph = t4a_graph::Graph::new();
    let mut interview = t4a_model::InterviewRegistry::new();
    graph
        .register_batch(|g| {
            t4a_fed_2026::register(g, &mut interview)?;
            module.register_rules(g)?;
            Ok(())
        })
        .expect("fed 2026 + state register");
    module.register_interview(&mut interview);
    graph.recompute_all();

    let mut guard = cache.write().unwrap();
    let entry = guard
        .entry(code.to_string())
        .or_insert_with(|| (graph, interview));
    entry.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_all_registers_all_40_ty2026_states() {
        let mut registry = StateRegistry::new();
        register_all(&mut registry);
        assert_eq!(
            registry.available_states(2026),
            vec![
                "ak", "al", "az", "co", "ct", "de", "fl", "ga", "hi", "ia", "il", "in", "ks", "ky",
                "la", "mi", "mn", "mo", "ms", "nc", "ne", "nh", "nj", "nm", "nv", "oh", "ok", "pa",
                "pr", "ri", "sd", "tn", "tx", "ut", "va", "vt", "wa", "wi", "wv", "wy"
            ]
        );
    }
}
