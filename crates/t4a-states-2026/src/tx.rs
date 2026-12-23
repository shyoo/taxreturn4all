//! Texas tax year 2026 module (`NoIncomeTax` regime).
//!
//! Texas constitutionally prohibits any tax on the net incomes of individuals (`Tex. Const. art.
//! VIII, § 24-a`) and any tax on realized or unrealized capital gains of individuals, families,
//! estates, or trusts (`Tex. Const. art. VIII, § 24-b`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::Rate;
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Texas TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/tx.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    pub has_individual_income_tax: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

/// Verified TY2026 Texas tax parameters from `params/tx.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub individual_income_tax: IndividualIncomeTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/tx.toml"))
    }
}

/// Builds the Texas TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let params = Params::load();
    Arc::new(NoIncomeTaxState::new(
        "tx",
        "Texas",
        2026,
        &params.individual_income_tax.source,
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
    fn params_and_module_confirm_zero_tax() {
        let p = Params::load();
        assert!(!p.individual_income_tax.has_individual_income_tax);
        assert_eq!(p.individual_income_tax.rate, Rate::ZERO);

        let m = module();
        assert_eq!(m.state_code(), "tx");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        assert!(reg.asks("tx.residency"));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_200)));
        assert_eq!(
            g.get_value("tx.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(1_200))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }
}
