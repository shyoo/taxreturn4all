//! Washington tax year 2026 module (`NoIncomeTax` ordinary income + Tier 1 Capital Gains
//! Excise Tax boundary guard).
//!
//! Washington imposes no individual wage or ordinary income tax for TY2026 (`wa-dor.income-tax.2026`),
//! but imposes a Capital Gains Excise Tax (`RCW 82.87`) above the published TY2026 **`$290,000`**
//! standard deduction (`wa-dor.capital-gains-owe.2026`). Tier 1 guards that boundary with an
//! explicit `Unsupported` diagnostic (`wa.capital_gains`) rather than silently returning `$0`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{NoIncomeTaxState, deserialize_percent_rate};

/// The Washington TY2026 parameter file, verbatim.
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

/// Verified TY2026 Washington tax parameters from `params/wa.toml`.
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

/// Washington TY2026 [`StateModule`] wrapping [`NoIncomeTaxState`] with a Tier 1 `RCW 82.87`
/// capital gains excise tax boundary check and interview question.
#[derive(Clone)]
pub struct Washington2026(NoIncomeTaxState);

impl Washington2026 {
    pub fn new() -> Self {
        let params = Params::load();
        let standard_deduction = params.capital_gains_excise.standard_deduction;
        let cg_cite = params.capital_gains_excise.source.clone();

        let inner =
            NoIncomeTaxState::new("wa", "Washington", 2026, &params.individual_income_tax.source)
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
                                    format!(
                                        "Washington Capital Gains Excise Tax above the {} TY2026 standard deduction is outside Tier 1 scope (RCW 82.87)",
                                        standard_deduction.display_us()
                                    ),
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

impl Default for Washington2026 {
    fn default() -> Self {
        Self::new()
    }
}

impl StateModule for Washington2026 {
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
                "Optional net long-term capital gains allocated to Washington after RCW 82.87.050 exemptions (e.g., real estate and retirement accounts). Leave blank to evaluate federal Schedule D line 15 against the $290,000 TY2026 standard deduction.",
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

/// Builds the Washington TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Washington2026::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;

    #[test]
    fn params_load_and_verify_ty2026_thresholds() {
        let p = Params::load();
        assert!(!p.individual_income_tax.has_individual_income_tax);
        assert_eq!(p.individual_income_tax.rate, Rate::ZERO);

        let cg = &p.capital_gains_excise;
        assert!(!cg.tier1_supported);
        assert_eq!(cg.standard_deduction, Money::from_dollars(290_000));
        assert_eq!(
            cg.charitable_donation_threshold,
            Money::from_dollars(290_000)
        );
        assert_eq!(
            cg.charitable_donation_max_deduction,
            Money::from_dollars(116_000)
        );
        assert_eq!(cg.qfosb_max_income, Money::from_dollars(11_578_000));
        assert_eq!(cg.tier1_threshold, Money::from_dollars(1_000_000));
        assert_eq!(cg.base_rate, Rate::percent("7").unwrap());
        assert_eq!(cg.surtax_rate, Rate::percent("2.90").unwrap());
        assert_eq!(cg.combined_top_rate, Rate::percent("9.90").unwrap());
    }

    #[test]
    fn capital_gains_threshold_boundary_290k() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Exactly $290,000 is within the TY2026 standard deduction -> supported
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(290_000)));
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // $290,001 exceeds standard deduction -> Unsupported("wa.capital_gains")
        g.set_value("us.schd.l15", Value::Money(Money::from_dollars(290_001)));
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(true));
        let unsupported: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1);
        assert_eq!(unsupported[0].ids, vec!["wa.capital_gains".to_string()]);

        // Explicit exempt override suppresses Schedule D fallback
        g.set_value(
            "wa.capital_gains.wa_long_term_gains",
            Value::Money(Money::ZERO),
        );
        assert_eq!(g.get_value("wa.capital_gains.scope"), &Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
    }
}
