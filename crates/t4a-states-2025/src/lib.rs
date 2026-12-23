//! Tax year 2025 modules for US states, DC, and Puerto Rico.
//!
//! Individual jurisdiction modules (Waves 1–4) register themselves into [`t4a_state::StateRegistry`]
//! through [`register_all`].

use t4a_state::StateRegistry;

pub mod ak;
pub mod al;
pub mod ar;
pub mod az;
pub mod co;
pub mod ct;
pub mod dc;
pub mod de;
pub mod fl;
pub mod ga;
pub mod hi;
pub mod ia;
pub mod id;
pub mod il;
pub mod r#in;
pub mod ks;
pub mod ky;
pub mod la;
pub mod ma;
pub mod md;
pub mod me;
pub mod mi;
pub mod mn;
pub mod mo;
pub mod ms;
pub mod mt;
pub mod nc;
pub mod nd;
pub mod ne;
pub mod nh;
pub mod nj;
pub mod nm;
pub mod nv;
pub mod oh;
pub mod ok;
pub mod or;
pub mod pa;
pub mod pr;
pub mod ri;
pub mod sc;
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

/// Registers all implemented TY2025 sub-federal jurisdiction modules into `registry`.
pub fn register_all(registry: &mut StateRegistry) {
    registry.register(ak::module());
    registry.register(al::module());
    registry.register(ar::module());
    registry.register(az::module());
    registry.register(co::module());
    registry.register(ct::module());
    registry.register(dc::module());
    registry.register(de::module());
    registry.register(fl::module());
    registry.register(ga::module());
    registry.register(hi::module());
    registry.register(ia::module());
    registry.register(id::module());
    registry.register(il::module());
    registry.register(r#in::module());
    registry.register(ks::module());
    registry.register(ky::module());
    registry.register(la::module());
    registry.register(ma::module());
    registry.register(md::module());
    registry.register(me::module());
    registry.register(mi::module());
    registry.register(mn::module());
    registry.register(mo::module());
    registry.register(ms::module());
    registry.register(mt::module());
    registry.register(nc::module());
    registry.register(nd::module());
    registry.register(ne::module());
    registry.register(nh::module());
    registry.register(nj::module());
    registry.register(nm::module());
    registry.register(nv::module());
    registry.register(oh::module());
    registry.register(ok::module());
    registry.register(or::module());
    registry.register(pa::module());
    registry.register(pr::module());
    registry.register(ri::module());
    registry.register(sc::module());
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
mod tests {
    use super::*;

    #[test]
    fn register_all_registers_all_50_states_2025_jurisdictions() {
        let mut registry = StateRegistry::new();
        register_all(&mut registry);
        assert_eq!(
            registry.available_states(2025),
            vec![
                "ak", "al", "ar", "az", "co", "ct", "dc", "de", "fl", "ga", "hi", "ia", "id", "il",
                "in", "ks", "ky", "la", "ma", "md", "me", "mi", "mn", "mo", "ms", "mt", "nc", "nd",
                "ne", "nh", "nj", "nm", "nv", "oh", "ok", "or", "pa", "pr", "ri", "sc", "sd", "tn",
                "tx", "ut", "va", "vt", "wa", "wi", "wv", "wy"
            ]
        );
    }
}
