//! Washington tax year 2025 module (`NoIncomeTax` ordinary income + Tier 1 Capital Gains
//! Excise Tax boundary guard).
//!
//! Washington imposes no individual wage or ordinary income tax for TY2025 (`wa-dor.income-tax.2025`),
//! but imposes a Capital Gains Excise Tax (`RCW 82.87`, `ESSB 5813`) above the TY2025 `$278,000`
//! standard deduction. Tier 1 guards that boundary with an explicit `Unsupported` diagnostic
//! (`wa.capital_gains`) rather than silently returning `$0`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Washington TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/wa.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndividualIncomeTaxParams {
    pub source: String,
    pub has_individual_income_tax: bool,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsExciseParams {
    pub source: String,
    pub tier1_supported: bool,
    pub standard_deduction: Money,
    pub charitable_donation_threshold: Money,
    pub charitable_donation_max_deduction: Money,
    pub qfosb_max_income: Money,
    pub tier1_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub base_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub surtax_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub combined_top_rate: Rate,
}

/// Verified TY2025 Washington tax parameters from `params/wa.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub individual_income_tax: IndividualIncomeTaxParams,
    pub capital_gains_excise: CapitalGainsExciseParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/wa.toml"))
    }
}

/// Washington TY2025 [`StateModule`] wrapping [`NoIncomeTaxState`] with a Tier 1 `RCW 82.87`
/// capital gains excise tax boundary check and interview question.
#[derive(Clone)]
pub struct Washington2025(NoIncomeTaxState);

impl Washington2025 {
    pub fn new() -> Self {
        let params = Params::load();
        let standard_deduction = params.capital_gains_excise.standard_deduction;
        let cg_cite = params.capital_gains_excise.source.clone();

        let inner =
            NoIncomeTaxState::new("wa", "Washington", 2025, &params.individual_income_tax.source)
                .with_custom_rules(move |graph| {
                    let cite = cg_cite.clone();
                    graph.register_derived(DerivedNodeDef::new(
                        "wa.capital_gains.scope",
                        "Washington Capital Gains Excise Tax Tier 1 boundary",
                        format!(
                            "Flags Washington-allocated LTCG (or federal Schedule D line 15 fallback) above {} as outside Tier 1 scope",
                            standard_deduction.display_us()
                        ),
                        vec![Citation::new(cite.clone())],
                        vec![
                            "wa.capital_gains.wa_long_term_gains".into(),
                            "us.schd.l15".into(),
                        ],
                        move |ctx| {
                            let ltcg = if !ctx
                                .get("wa.capital_gains.wa_long_term_gains")
                                .is_absent()
                            {
                                ctx.get_money("wa.capital_gains.wa_long_term_gains")
                            } else {
                                ctx.get_money("us.schd.l15")
                            };
                            let over_threshold = ltcg > standard_deduction;
                            if over_threshold {
                                ctx.emit_unsupported(
                                    "Washington Capital Gains Excise Tax above the $278,000 TY2025 standard deduction is outside Tier 1 scope (RCW 82.87 / ESSB 5813)",
                                    vec!["wa.capital_gains".into()],
                                    Some(cite.clone()),
                                );
                            }
                            Value::Bool(over_threshold)
                        },
                    ))
                });

        Self(inner)
    }
}

impl Default for Washington2025 {
    fn default() -> Self {
        Self::new()
    }
}

impl StateModule for Washington2025 {
    fn state_code(&self) -> &str {
        self.0.state_code()
    }

    fn display_name(&self) -> &str {
        self.0.display_name()
    }

    fn tax_year(&self) -> u32 {
        self.0.tax_year()
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        self.0.supported_residency_kinds()
    }

    fn tax_regime(&self) -> StateTaxRegime {
        self.0.tax_regime()
    }

    fn primary_form(&self) -> Option<&str> {
        self.0.primary_form()
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        self.0.forms()
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        self.0.register_rules(graph)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        self.0.register_interview(registry);
        let params = Params::load();
        registry.register_question(
            QuestionDef::new(
                "wa.capital_gains.wa_long_term_gains",
                QuestionKind::Money,
                "wa",
                "Washington-allocated net long-term capital gains",
            )
            .with_help(
                "Optional net long-term capital gains allocated to Washington after RCW 82.87.050 exemptions (e.g., real estate and retirement accounts). Leave blank to evaluate federal Schedule D line 15 against the $278,000 TY2025 standard deduction.",
            )
            .with_citation(&params.capital_gains_excise.source),
        );
    }

    fn summary_config(&self) -> StateSummaryConfig {
        self.0.summary_config()
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        self.0.form_required(form, graph)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        self.0.export_cover(graph)
    }
}

/// Builds the Washington TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Washington2025::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("wa register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id.starts_with(&format!("{e}.")))
        };
        let facts = scenario.to_graph_facts();
        diags.extend(
            interview.unread_fact_errors(&graph, facts.keys().filter(|id| !behind_boundary(id))),
        );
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

        let cg = &p.capital_gains_excise;
        assert!(!cg.tier1_supported);
        assert_eq!(cg.standard_deduction, Money::from_dollars(278_000));
        assert_eq!(
            cg.charitable_donation_threshold,
            Money::from_dollars(278_000)
        );
        assert_eq!(
            cg.charitable_donation_max_deduction,
            Money::from_dollars(111_000)
        );
        assert_eq!(cg.qfosb_max_income, Money::from_dollars(11_095_000));
        assert_eq!(cg.tier1_threshold, Money::from_dollars(1_000_000));
        assert_eq!(cg.base_rate, Rate::percent("7").unwrap());
        assert_eq!(cg.surtax_rate, Rate::percent("2.90").unwrap());
        assert_eq!(cg.combined_top_rate, Rate::percent("9.90").unwrap());
        assert!(cg.source.contains("RCW 82.87.040"));

        let bad = PARAMS_TOML.replace("standard_deduction", "std_deduction");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "wa");
        assert_eq!(m.display_name(), "Washington");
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
        assert_eq!(summary.agi_line.as_deref(), Some("wa.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("wa.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("wa.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("wa.residency"));
        assert!(interview.asks("wa.capital_gains.wa_long_term_gains"));

        let page = interview.get_page(Some("wa"), &Graph::new()).unwrap();
        let facts: Vec<&str> = page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert_eq!(
            facts,
            vec!["wa.residency", "wa.capital_gains.wa_long_term_gains"]
        );
    }

    #[test]
    fn capital_gains_under_or_equal_threshold_produces_zero_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value(
            "wa.capital_gains.wa_long_term_gains",
            Value::Money(Money::from_dollars(200_000)),
        );
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Exact $278,000 threshold is not strictly greater than standard deduction -> supported
        g.set_value(
            "wa.capital_gains.wa_long_term_gains",
            Value::Money(Money::from_dollars(278_000)),
        );
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
    }

    #[test]
    fn capital_gains_over_threshold_via_wa_long_term_gains_emits_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value(
            "wa.capital_gains.wa_long_term_gains",
            Value::Money(Money::from_dollars(350_000)),
        );
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(true));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(unsupported[0].ids, vec!["wa.capital_gains".to_string()]);
        assert!(unsupported[0].citation.is_some());
    }

    #[test]
    fn capital_gains_over_threshold_via_schd_l15_fallback_emits_unsupported() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Under threshold via fallback -> no unsupported
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(250_000)));
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Over threshold via fallback -> Unsupported("wa.capital_gains")
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(350_000)));
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(true));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(unsupported[0].ids, vec!["wa.capital_gains".to_string()]);
    }

    #[test]
    fn capital_gains_explicit_zero_override_suppresses_schd_fallback() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(400_000)));
        g.set_value(
            "wa.capital_gains.wa_long_term_gains",
            Value::Money("0.00".parse().unwrap()),
        );
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
        assert_eq!(
            g.get_value("wa.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn erroneous_wa_withholding_warns_and_reflects_refund() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.w2.0.box15", Value::Text("WA".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(750)));
        assert_eq!(
            g.get_value("wa.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(750))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Warning)
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wa/wa-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ltcg_under_threshold() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wa/wa-ltcg-under-threshold.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_ltcg_over_threshold_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wa/wa-ltcg-over-threshold-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["wa.capital_gains".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_real_estate_exempt_override() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/wa/wa-real-estate-exempt-override.toml"
        ));
        assert!(
            !diags
                .iter()
                .any(|d| matches!(d.severity, Severity::Unsupported | Severity::Error)),
            "unexpected diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
