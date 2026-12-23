//! Wyoming tax year 2025 module (`NoIncomeTax` regime).
//!
//! Wyoming has enacted no individual income tax (`Wyo. Const. art. 15, § 18`; `wy-dor.home.2025`).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::Rate;
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Wyoming TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/wy.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    pub has_individual_income_tax: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

/// Verified TY2025 Wyoming tax parameters from `params/wy.toml`.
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
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/wy.toml"))
    }
}

/// Builds the Wyoming TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let params = Params::load();
    Arc::new(NoIncomeTaxState::new(
        "wy",
        "Wyoming",
        2025,
        &params.individual_income_tax.source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};
    use t4a_model::{InterviewRegistry, ResidencyKind, Scenario};
    use t4a_money::Money;
    use t4a_state::StateTaxRegime;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<t4a_graph::Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("wy register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let facts = scenario.to_graph_facts();
        diags.extend(interview.unread_fact_errors(&graph, facts.keys()));
        (scenario, graph, diags)
    }

    fn assert_expected_lines(scenario: &Scenario, graph: &Graph) {
        for (line_id, expected_str) in &scenario.expected {
            let expected_money: Money = expected_str
                .parse()
                .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
            assert_eq!(
                graph.get_value(line_id).as_money(),
                Some(expected_money),
                "line {line_id} mismatch in {}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert!(!p.individual_income_tax.has_individual_income_tax);
        assert_eq!(p.individual_income_tax.rate, Rate::ZERO);
        assert!(
            p.individual_income_tax
                .source
                .contains("Wyo. Const. art. 15, § 18")
        );

        let bad = PARAMS_TOML.replace("has_individual_income_tax", "has_income_tax");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "wy");
        assert_eq!(m.display_name(), "Wyoming");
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
        assert_eq!(summary.agi_line.as_deref(), Some("wy.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("wy.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("wy.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("wy.residency"));
        let page = interview.get_page(Some("wy"), &Graph::new()).unwrap();
        assert_eq!(page.questions.len(), 1);
        assert_eq!(page.questions[0].fact, "wy.residency");
    }

    #[test]
    fn rules_compute_zero_tax_warn_on_withholding_and_flag_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(85_000)));
        assert_eq!(
            g.get_value("wy.summary.agi").as_money(),
            Some(Money::from_dollars(85_000))
        );
        assert_eq!(
            g.get_value("wy.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("wy.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Erroneous WY withholding triggers Warning
        g.set_value("us.w2.0.box15", Value::Text("WY".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(800)));
        assert_eq!(
            g.get_value("wy.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(800))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );

        // Out-of-scope marker triggers Unsupported
        g.set_value("wy.unsupported.mineral_severance", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .contains(&"wy.unsupported.mineral_severance".to_string())
        }));
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wy/wy-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_retiree() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wy/wy-mfj-retiree.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_erroneous_withholding() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wy/wy-erroneous-withholding.toml"
        ));
        assert!(
            diags.iter().all(|d| d.severity == Severity::Warning),
            "expected only warnings, got: {diags:?}"
        );
        assert_eq!(diags.len(), 1);
        assert_expected_lines(&scenario, &graph);
    }
}
