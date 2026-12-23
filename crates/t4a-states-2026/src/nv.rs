//! Nevada TY2026 state tax module (`nv`).
//!
//! Nevada constitutionally prohibits any income tax on the wages or personal income of natural
//! persons (`Nev. Const. art. 10, § 1(9)`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_state::StateModule;
use t4a_states_common::NoIncomeTaxState;

/// Verbatim Nevada TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nv.toml");

/// Typed parameters parsed from [`PARAMS_TOML`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub state_code: String,
    pub display_name: String,
    pub tax_year: u32,
    pub tax_regime: String,
    pub individual_income_tax: bool,
    pub source: String,
    pub source_ids: Vec<String>,
    pub primary_form: String,
    pub note: String,
}

impl Params {
    fn validate(&self) {
        assert_eq!(self.state_code, "nv");
        assert_eq!(self.display_name, "Nevada");
        assert_eq!(self.tax_year, 2026);
        assert_eq!(self.tax_regime, "no_income_tax");
        assert!(
            !self.individual_income_tax,
            "Nevada levies no individual income tax"
        );
        assert!(
            !self.source.trim().is_empty(),
            "nv.toml source citation must not be empty"
        );
        assert!(
            !self.source_ids.is_empty(),
            "nv.toml source_ids must not be empty"
        );
        assert!(
            self.primary_form.is_empty(),
            "Nevada has no individual income tax form"
        );
    }
}

static PARAMS: OnceLock<Params> = OnceLock::new();

/// Loads and caches the verified Nevada TY2026 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid nv.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2026 Nevada [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let p = params();
    Arc::new(NoIncomeTaxState::new(
        &p.state_code,
        &p.display_name,
        p.tax_year,
        &p.source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};
    use t4a_model::InterviewRegistry;
    use t4a_money::Money;
    use t4a_state::StateTaxRegime;

    #[test]
    fn params_and_module_confirm_no_income_tax() {
        let p = params();
        assert!(!p.individual_income_tax);

        let m = module();
        assert_eq!(m.state_code(), "nv");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        assert!(reg.asks("nv.residency"));

        let mut g = Graph::new();
        m.register_rules(&mut g).expect("register_rules");
        g.recompute_all();
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(82_000)));
        assert_eq!(
            g.get_value("nv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        g.set_value("nv.unsupported.commerce_tax", Value::Bool(true));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
    }
}
