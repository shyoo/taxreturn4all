//! Tennessee tax year 2025 module (`NoIncomeTax` regime).
//!
//! Tennessee has no broad-based individual income tax (`Tenn. Const. art. II, § 28`), and the
//! Hall Income Tax on interest and dividends (`T.C.A. § 67-2-102`) was repealed (0% rate) effective
//! January 1, 2021 (`Public Chapter 181`, IMPROVE Act, §§ 13, 15).

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Tennessee TY2025 parameter file, verbatim.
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

/// Verified TY2025 Tennessee tax parameters from `params/tn.toml`.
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

/// Builds the Tennessee TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    let params = Params::load();
    Arc::new(NoIncomeTaxState::new(
        "tn",
        "Tennessee",
        2025,
        &params.individual_income_tax.source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};
    use t4a_model::{InterviewRegistry, ResidencyKind, Scenario};
    use t4a_state::StateTaxRegime;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<t4a_graph::Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("tn register_rules");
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
        assert_eq!(p.regime.regime, "no_income_tax");
        assert!(!p.regime.filing_required);
        assert!(p.regime.source.contains("Tenn. Const. art. II, § 28"));
        assert_eq!(p.individual_income_tax.earned_income_rate, Rate::ZERO);
        assert_eq!(p.individual_income_tax.hall_income_tax_rate, Rate::ZERO);
        assert_eq!(
            p.individual_income_tax
                .hall_income_tax_repeal_effective_date,
            "2021-01-01"
        );
        assert_eq!(p.individual_income_tax.standard_deduction, Money::ZERO);
        assert_eq!(p.individual_income_tax.personal_exemption, Money::ZERO);
        assert!(
            p.individual_income_tax
                .source
                .contains("T.C.A. §§ 67-2-102, 67-2-124(c)")
        );

        let bad = PARAMS_TOML.replace("filing_required", "filing_requiredd");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "tn");
        assert_eq!(m.display_name(), "Tennessee");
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
        assert_eq!(summary.agi_line.as_deref(), Some("tn.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("tn.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("tn.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("tn.residency"));
        let page = interview.get_page(Some("tn"), &Graph::new()).unwrap();
        assert_eq!(page.questions.len(), 1);
        assert_eq!(page.questions[0].fact, "tn.residency");
    }

    #[test]
    fn rules_compute_zero_tax_warn_on_withholding_and_flag_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Fallback from l11b to l11a
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(110_000)));
        assert_eq!(
            g.get_value("tn.summary.agi").as_money(),
            Some(Money::from_dollars(110_000))
        );
        // l11b overrides l11a when present
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(105_000)));
        assert_eq!(
            g.get_value("tn.summary.agi").as_money(),
            Some(Money::from_dollars(105_000))
        );
        assert_eq!(
            g.get_value("tn.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("tn.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Erroneous TN withholding triggers Warning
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

        // Out-of-scope marker triggers Unsupported
        g.set_value("tn.unsupported.franchise_excise", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .contains(&"tn.unsupported.franchise_excise".to_string())
        }));
    }

    #[test]
    fn fixture_single_wages_interest_dividends() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/tn/tn-single-wages-interest-dividends.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_retiree_investments() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/tn/tn-mfj-retiree-investments.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_erroneous_withholding() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/tn/tn-erroneous-withholding.toml"
        ));
        assert!(
            diags.iter().all(|d| d.severity == Severity::Warning),
            "expected only warnings, got: {diags:?}"
        );
        assert_eq!(diags.len(), 1);
        assert_expected_lines(&scenario, &graph);
    }
}
