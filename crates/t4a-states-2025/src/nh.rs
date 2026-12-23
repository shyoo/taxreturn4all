//! New Hampshire TY2025 state tax module (`nh`).
//!
//! New Hampshire imposes no broad-based personal income tax and repealed its Interest & Dividends
//! Tax (RSA Chapter 77) effective January 1, 2025 (`Laws 2023, ch. 79, §§ 79:85-79:88`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// Verbatim New Hampshire TY2025 parameter file.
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
            "New Hampshire requires no individual income tax return for TY2025"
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

/// Loads and caches the verified New Hampshire TY2025 parameters.
pub fn params() -> &'static Params {
    PARAMS.get_or_init(|| {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("valid nh.toml");
        parsed.validate();
        parsed
    })
}

/// Returns the TY2025 New Hampshire [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let p = params();
    Arc::new(NoIncomeTaxState::new(
        "nh",
        "New Hampshire",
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
    fn params_parse_cleanly_and_confirm_zero_rates_after_repeal() {
        let parsed: Params = toml::from_str(PARAMS_TOML).expect("nh.toml must parse");
        parsed.validate();
        assert_eq!(parsed, *params());
        assert!(!parsed.regime.source.trim().is_empty());
        assert!(!parsed.individual_income_tax.source.trim().is_empty());
        assert_eq!(parsed.regime.regime, "no_income_tax");
        assert!(!parsed.regime.filing_required);
        assert_eq!(parsed.individual_income_tax.wage_income_rate, Rate::ZERO);
        assert_eq!(
            parsed.individual_income_tax.interest_and_dividends_rate,
            Rate::ZERO
        );
        assert_eq!(
            parsed
                .individual_income_tax
                .prior_year_2024_interest_and_dividends_rate,
            Rate::percent("3").expect("3% prior rate")
        );
        assert_eq!(parsed.individual_income_tax.standard_deduction, Money::ZERO);
        assert_eq!(parsed.individual_income_tax.personal_exemption, Money::ZERO);
    }

    #[test]
    fn module_exposes_expected_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "nh");
        assert_eq!(m.display_name(), "New Hampshire");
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
        assert_eq!(summary.agi_line.as_deref(), Some("nh.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("nh.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("nh.summary.refund_or_owed")
        );

        let mut registry = InterviewRegistry::new();
        m.register_interview(&mut registry);
        assert!(
            registry
                .questions()
                .iter()
                .any(|q| q.fact == "nh.residency")
        );
    }

    #[test]
    fn graph_computes_zero_tax_reads_agi_and_isolates_withholding() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        // Fallback to us.f1040.l11a when l11b is absent
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(95_500)));
        assert_eq!(
            g.get_value("nh.summary.agi").as_money(),
            Some(Money::from_dollars(95_500))
        );

        // Prefer us.f1040.l11b when present
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(88_000)));
        assert_eq!(
            g.get_value("nh.summary.agi").as_money(),
            Some(Money::from_dollars(88_000))
        );

        // W-2 state isolation: NH $0 withholding + MA $1,800 withholding
        g.set_value("us.w2.0.box15", Value::Text("NH".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));
        g.set_value("us.w2.1.box15", Value::Text("MA".into()));
        g.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_800)));

        assert_eq!(
            g.get_value("nh.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("nh.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Erroneous NH withholding (case-insensitive) triggers Warning and refund
        g.set_value("us.w2.0.box15", Value::Text("nh".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_200)));
        assert_eq!(
            g.get_value("nh.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(1_200))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }

    #[test]
    fn graph_emits_unsupported_on_nh_unsupported_facts() {
        let mut g = Graph::new();
        module().register_rules(&mut g).expect("register_rules");
        g.recompute_all();

        g.set_value("nh.unsupported.business_profits_tax", Value::Bool(true));

        assert_eq!(
            g.get_value("nh.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "nh.unsupported.business_profits_tax")
                && d.citation.as_deref().is_some_and(|c| !c.is_empty())
        }));
    }
}
