//! South Dakota TY2026 state tax module (`sd`).
//!
//! South Dakota imposes no individual income tax (`sd-dor.individuals-taxes.2026`;
//! `S.D. Const. art. XI, §§ 2, 13-15`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// Verbatim South Dakota TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/sd.toml");

/// `[regime]` section of `sd.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub filing_required: bool,
}

/// `[individual_income_tax]` section of `sd.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub wage_income_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub investment_income_rate: Rate,
    pub standard_deduction: Money,
    pub personal_exemption: Money,
}

/// Typed parameters parsed from [`PARAMS_TOML`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub individual_income_tax: IndividualIncomeTaxParams,
}

impl Params {
    fn validate(&self) {
        assert!(
            !self.regime.source.trim().is_empty(),
            "sd.toml [regime] source citation must not be empty"
        );
        assert_eq!(self.regime.regime, "no_income_tax");
        assert!(
            !self.regime.filing_required,
            "South Dakota requires no individual income tax return"
        );
        assert!(
            !self.individual_income_tax.source.trim().is_empty(),
            "sd.toml [individual_income_tax] source citation must not be empty"
        );
        assert_eq!(self.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(
            self.individual_income_tax.investment_income_rate,
            Rate::ZERO
        );
    }
}

static PARAMS: OnceLock<Params> = OnceLock::new();

/// Loads and caches the verified South Dakota TY2026 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid sd.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2026 South Dakota [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let p = params();
    Arc::new(NoIncomeTaxState::new(
        "sd",
        "South Dakota",
        2026,
        &p.regime.source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};
    use t4a_model::InterviewRegistry;
    use t4a_state::StateTaxRegime;

    #[test]
    fn params_and_module_confirm_zero_tax() {
        let p = params();
        assert_eq!(p.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(p.individual_income_tax.investment_income_rate, Rate::ZERO);

        let m = module();
        assert_eq!(m.state_code(), "sd");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        assert!(reg.asks("sd.residency"));

        let mut g = Graph::new();
        m.register_rules(&mut g).expect("register_rules");
        g.recompute_all();
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(106_000)));
        assert_eq!(
            g.get_value("sd.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        g.set_value("sd.unsupported.bank_franchise_tax", Value::Bool(true));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
    }
}
