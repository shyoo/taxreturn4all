//! New Hampshire TY2026 state tax module (`nh`).
//!
//! New Hampshire imposes no broad-based personal income tax and repealed its Interest & Dividends
//! Tax (RSA Chapter 77) effective January 1, 2025 (`Laws 2023, ch. 79, §§ 79:85-79:88`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// Verbatim New Hampshire TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/nh.toml");

/// `[regime]` section of `nh.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub filing_required: bool,
}

/// `[individual_income_tax]` section of `nh.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub wage_income_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub interest_and_dividends_rate: Rate,
    pub interest_and_dividends_repeal_effective_date: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub prior_year_2024_interest_and_dividends_rate: Rate,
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
            "nh.toml [regime] source citation must not be empty"
        );
        assert_eq!(self.regime.regime, "no_income_tax");
        assert!(
            !self.regime.filing_required,
            "New Hampshire requires no individual income tax return for TY2026"
        );
        assert!(
            !self.individual_income_tax.source.trim().is_empty(),
            "nh.toml [individual_income_tax] source citation must not be empty"
        );
        assert_eq!(self.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(
            self.individual_income_tax.interest_and_dividends_rate,
            Rate::ZERO
        );
        assert_eq!(
            self.individual_income_tax
                .interest_and_dividends_repeal_effective_date,
            "2025-01-01"
        );
    }
}

static PARAMS: OnceLock<Params> = OnceLock::new();

/// Loads and caches the verified New Hampshire TY2026 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid nh.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2026 New Hampshire [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let p = params();
    Arc::new(NoIncomeTaxState::new(
        "nh",
        "New Hampshire",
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
    fn params_and_module_confirm_zero_tax_after_repeal() {
        let parsed = params();
        assert_eq!(parsed.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(
            parsed.individual_income_tax.interest_and_dividends_rate,
            Rate::ZERO
        );

        let m = module();
        assert_eq!(m.state_code(), "nh");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);
        assert_eq!(m.primary_form(), None);

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        assert!(reg.asks("nh.residency"));

        let mut g = Graph::new();
        m.register_rules(&mut g).expect("register_rules");
        g.recompute_all();
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(95_500)));
        assert_eq!(
            g.get_value("nh.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        g.set_value("nh.unsupported.business_profits_tax", Value::Bool(true));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
    }
}
