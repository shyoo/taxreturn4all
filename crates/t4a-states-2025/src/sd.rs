//! South Dakota TY2025 state tax module (`sd`).
//!
//! South Dakota imposes no individual income tax (`sd-dor.individuals-taxes.2025`;
//! `S.D. Const. art. XI, §§ 2, 13-15`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// Verbatim South Dakota TY2025 parameter file.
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

/// Loads and caches the verified South Dakota TY2025 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid sd.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2025 South Dakota [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let p = params();
    Arc::new(NoIncomeTaxState::new(
        "sd",
        "South Dakota",
        2025,
        &p.regime.source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};
    use t4a_model::{InterviewRegistry, ResidencyKind};
    use t4a_state::StateTaxRegime;

    #[test]
    fn params_parse_cleanly_and_confirm_zero_rates() {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("sd.toml must parse");
        parsed.validate();
        assert_eq!(parsed, *params());
        assert!(!parsed.regime.source.trim().is_empty());
        assert!(!parsed.individual_income_tax.source.trim().is_empty());
        assert_eq!(parsed.regime.regime, "no_income_tax");
        assert!(!parsed.regime.filing_required);
        assert_eq!(parsed.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(
            parsed.individual_income_tax.investment_income_rate,
            Rate::ZERO
        );
        assert_eq!(parsed.individual_income_tax.standard_deduction, Money::ZERO);
        assert_eq!(parsed.individual_income_tax.personal_exemption, Money::ZERO);
    }

    #[test]
    fn module_exposes_expected_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "sd");
        assert_eq!(m.display_name(), "South Dakota");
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
        assert_eq!(summary.agi_line.as_deref(), Some("sd.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("sd.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("sd.summary.refund_or_owed")
        );

        let mut registry = InterviewRegistry::new();
        m.register_interview(&mut registry);
        assert!(
            registry
                .questions()
                .iter()
                .any(|q| q.fact == "sd.residency")
        );
    }

    #[test]
    fn graph_computes_zero_tax_reads_agi_and_isolates_withholding() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        // Fallback to us.f1040.l11a when l11b is absent
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(75_000)));
        assert_eq!(
            g.get_value("sd.summary.agi").as_money(),
            Some(Money::from_dollars(75_000))
        );

        // Prefer us.f1040.l11b when present
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(106_000)));
        assert_eq!(
            g.get_value("sd.summary.agi").as_money(),
            Some(Money::from_dollars(106_000))
        );

        // W-2 state isolation: SD $0 withholding + MN $1,500 withholding
        g.set_value("us.w2.0.box15", Value::Text("SD".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        g.set_value("us.w2.1.box15", Value::Text("MN".into()));
        g.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_500)));

        assert_eq!(
            g.get_value("sd.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("sd.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Erroneous SD withholding (case-insensitive) triggers Warning and refund
        g.set_value("us.w2.0.box15", Value::Text("sd".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(500)));
        assert_eq!(
            g.get_value("sd.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(500))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }

    #[test]
    fn graph_emits_unsupported_on_sd_unsupported_facts() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        g.set_value("sd.unsupported.bank_franchise_tax", Value::Bool(true));

        assert_eq!(
            g.get_value("sd.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "sd.unsupported.bank_franchise_tax")
                && d.citation.as_deref().is_some_and(|c| !c.is_empty())
        }));
    }
}
