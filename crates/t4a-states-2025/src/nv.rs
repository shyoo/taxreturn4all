//! Nevada TY2025 state tax module (`nv`).
//!
//! Nevada constitutionally prohibits any income tax on the wages or personal income of natural
//! persons (`Nev. Const. art. 10, § 1(9)`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_state::StateModule;
use t4a_states_common::NoIncomeTaxState;

/// Verbatim Nevada TY2025 parameter file.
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
        assert_eq!(self.tax_year, 2025);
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

/// Loads and caches the verified Nevada TY2025 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid nv.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2025 Nevada [`StateModule`].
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
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("nv.toml must parse");
        parsed.validate();
        assert_eq!(parsed, *params());
        assert!(!parsed.source.trim().is_empty());
        assert!(!parsed.individual_income_tax);
        assert_eq!(parsed.tax_regime, "no_income_tax");
    }

    #[test]
    fn module_exposes_expected_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "nv");
        assert_eq!(m.display_name(), "Nevada");
        assert_eq!(m.tax_year(), 2025);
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

        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("nv.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("nv.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("nv.summary.refund_or_owed")
        );

        let mut registry = InterviewRegistry::new();
        m.register_interview(&mut registry);
        assert!(
            registry
                .questions()
                .iter()
                .any(|q| q.fact == "nv.residency")
        );
    }

    #[test]
    fn graph_computes_zero_tax_reads_agi_and_isolates_withholding() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        // Fallback to us.f1040.l11a when l11b is absent
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(82_000)));
        assert_eq!(
            g.get_value("nv.summary.agi").as_money(),
            Some(Money::from_dollars(82_000))
        );

        // Prefer us.f1040.l11b when present
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(160_000)));
        assert_eq!(
            g.get_value("nv.summary.agi").as_money(),
            Some(Money::from_dollars(160_000))
        );

        // W-2 state isolation: NV $0 withholding + CA $3,100 withholding
        g.set_value("us.w2.0.box15", Value::Text("NV".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        g.set_value("us.w2.1.box15", Value::Text("CA".into()));
        g.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(3_100)));

        assert_eq!(
            g.get_value("nv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("nv.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Erroneous NV withholding (case-insensitive) triggers Warning and refund
        g.set_value("us.w2.0.box15", Value::Text("nv".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(600)));
        assert_eq!(
            g.get_value("nv.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(600))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }

    #[test]
    fn graph_emits_unsupported_on_nv_unsupported_facts() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        g.set_value("nv.unsupported.commerce_tax", Value::Bool(true));

        assert_eq!(
            g.get_value("nv.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "nv.unsupported.commerce_tax")
                && d.citation.as_deref().is_some_and(|c| !c.is_empty())
        }));
    }
}
