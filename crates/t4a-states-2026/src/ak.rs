//! Alaska TY2026 state tax module (`ak`).
//!
//! Alaska levies no individual income tax (`AS 43.20.012(a)(1)`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_state::StateModule;
use t4a_states_common::NoIncomeTaxState;

/// Verbatim Alaska TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/ak.toml");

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
        assert_eq!(self.state_code, "ak");
        assert_eq!(self.display_name, "Alaska");
        assert_eq!(self.tax_year, 2026);
        assert_eq!(self.tax_regime, "no_income_tax");
        assert!(
            !self.individual_income_tax,
            "Alaska levies no individual income tax"
        );
        assert!(
            !self.source.trim().is_empty(),
            "ak.toml source citation must not be empty"
        );
        assert!(
            !self.source_ids.is_empty(),
            "ak.toml source_ids must not be empty"
        );
        assert!(
            self.primary_form.is_empty(),
            "Alaska has no individual income tax form"
        );
    }
}

static PARAMS: OnceLock<Params> = OnceLock::new();

/// Loads and caches the verified Alaska TY2026 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid ak.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2026 Alaska [`StateModule`].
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
    use t4a_model::{InterviewRegistry, ResidencyKind};
    use t4a_money::Money;
    use t4a_state::StateTaxRegime;

    #[test]
    fn params_parse_cleanly_and_confirm_no_income_tax() {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("ak.toml must parse");
        parsed.validate();
        assert_eq!(parsed, *params());
        assert!(!parsed.individual_income_tax);
        assert_eq!(parsed.tax_regime, "no_income_tax");
    }

    #[test]
    fn module_exposes_expected_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "ak");
        assert_eq!(m.display_name(), "Alaska");
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.tax_regime(), StateTaxRegime::NoIncomeTax);
        assert_eq!(m.primary_form(), None);
        assert!(m.forms().is_empty());
        assert_eq!(
            m.supported_residency_kinds(),
            &[
                ResidencyKind::FullYearResident,
                ResidencyKind::PartYearResident,
                ResidencyKind::Nonresident,
            ]
        );
        let mut registry = InterviewRegistry::new();
        m.register_interview(&mut registry);
        assert!(
            registry
                .questions()
                .iter()
                .any(|q| q.fact == "ak.residency")
        );
    }

    #[test]
    fn graph_computes_zero_tax_and_guards_withholding_and_unsupported() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(140_000)));
        g.set_value("us.w2.0.box15", Value::Text("AK".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        g.set_value("us.w2.1.box15", Value::Text("CA".into()));
        g.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(2_500)));

        assert_eq!(
            g.get_value("ak.summary.agi").as_money(),
            Some(Money::from_dollars(140_000))
        );
        assert_eq!(
            g.get_value("ak.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("ak.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(425)));
        assert_eq!(
            g.get_value("ak.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(425))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );

        g.set_value("ak.unsupported.corporate_income_tax", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "ak.unsupported.corporate_income_tax")
        }));
    }
}
