//! Tennessee tax year 2026 module (`NoIncomeTax` regime).
//!
//! Tennessee has no broad-based individual income tax (`Tenn. Const. art. II, § 28`), and the
//! Hall Income Tax on interest and dividends (`T.C.A. § 67-2-102`) was repealed (0% rate) effective
//! January 1, 2021 (`Public Chapter 181`, IMPROVE Act, §§ 13, 15).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Tennessee TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/tn.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub earned_income_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub hall_income_tax_rate: Rate,
    pub hall_income_tax_repeal_effective_date: String,
    pub standard_deduction: Money,
    pub personal_exemption: Money,
}

/// Verified TY2026 Tennessee tax parameters from `params/tn.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub individual_income_tax: IndividualIncomeTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/tn.toml"))
    }
}

/// Builds the Tennessee TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let params = Params::load();
    Arc::new(NoIncomeTaxState::new(
        "tn",
        "Tennessee",
        2026,
        &params.individual_income_tax.source,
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
        let p = Params::load();
        assert_eq!(p.regime.regime, "no_income_tax");
        assert!(!p.regime.filing_required);
        assert_eq!(p.individual_income_tax.earned_income_rate, Rate::ZERO);
        assert_eq!(p.individual_income_tax.hall_income_tax_rate, Rate::ZERO);

        let m = module();
        assert_eq!(m.state_code(), "tn");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        assert!(reg.asks("tn.residency"));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.w2.0.box15", Value::Text("TN".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(900)));
        assert_eq!(
            g.get_value("tn.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(900))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }
}
