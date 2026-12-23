//! Reusable [`StateModule`] for jurisdictions with no broad-based individual income tax.

use std::sync::Arc;

use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::Money;
use t4a_state::{StateModule, StateSummaryConfig, StateTaxRegime};

use crate::withholding::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Optional hook invoked after default no-income-tax summary/scope nodes are registered, allowing
/// states with special taxes (e.g., capital gains excise) to add or override nodes.
pub type CustomRulesHook = Arc<dyn Fn(&mut Graph) -> Result<(), GraphError> + Send + Sync>;

/// Reusable `StateModule` implementation for no-individual-income-tax states (`AK`, `FL`, `NV`,
/// `NH`, `SD`, `TN`, `TX`, `WA`, `WY`).
#[derive(Clone)]
pub struct NoIncomeTaxState {
    pub code: String,
    pub display_name: String,
    pub tax_year: u32,
    pub citation: String,
    pub custom_rules: Option<CustomRulesHook>,
}

impl NoIncomeTaxState {
    pub fn new(
        code: impl Into<String>,
        display_name: impl Into<String>,
        tax_year: u32,
        citation: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into().to_ascii_lowercase(),
            display_name: display_name.into(),
            tax_year,
            citation: citation.into(),
            custom_rules: None,
        }
    }

    pub fn with_custom_rules<F>(mut self, hook: F) -> Self
    where
        F: Fn(&mut Graph) -> Result<(), GraphError> + Send + Sync + 'static,
    {
        self.custom_rules = Some(Arc::new(hook));
        self
    }
}

impl StateModule for NoIncomeTaxState {
    fn state_code(&self) -> &str {
        &self.code
    }

    fn display_name(&self) -> &str {
        &self.display_name
    }

    fn tax_year(&self) -> u32 {
        self.tax_year
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::NoIncomeTax
    }

    fn primary_form(&self) -> Option<&str> {
        None
    }

    fn summary_config(&self) -> StateSummaryConfig {
        let st = self.code.to_ascii_lowercase();
        StateSummaryConfig {
            total_tax_line: Some(format!("{st}.summary.total_tax")),
            refund_or_owed_line: Some(format!("{st}.summary.refund_or_owed")),
            agi_line: Some(format!("{st}.summary.agi")),
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let st = self.code.to_ascii_lowercase();
        let st_upper = self.code.to_ascii_uppercase();
        let display_name = self.display_name.clone();
        let citation = self.citation.clone();

        graph.register_batch(|g| {
            g.register_derived(DerivedNodeDef::new(
                format!("{st}.summary.agi"),
                format!("{display_name} Federal AGI reference"),
                "Federal Adjusted Gross Income (no state individual income tax)",
                vec![Citation::new(citation.clone())],
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| {
                    let agi = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    Value::Money(agi)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                format!("{st}.summary.total_tax"),
                format!("{display_name} individual income tax"),
                format!("{display_name} has no broad-based individual income tax ($0.00)"),
                vec![Citation::new(citation.clone())],
                vec![],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            let mut refund_deps = vec![format!("{st}.summary.total_tax")];
            refund_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            refund_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            let st_for_refund = st_upper.clone();
            let total_tax_id = format!("{st}.summary.total_tax");
            g.register_derived(DerivedNodeDef::new(
                format!("{st}.summary.refund_or_owed"),
                format!("{display_name} refund or amount owed"),
                "state withholding minus state tax",
                vec![Citation::new(citation.clone())],
                refund_deps,
                move |ctx| {
                    let withheld = sum_state_w2_withholding(ctx, &st_for_refund)
                        + sum_state_1099_withholding(ctx, &st_for_refund);
                    let tax = ctx.get_money(&total_tax_id);
                    Value::Money(withheld - tax)
                },
            ))?;

            let mut scope_deps = vec![format!("{st}.residency"), format!("{st}.unsupported.*")];
            scope_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            scope_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            let st_for_scope = st_upper.clone();
            let unsupported_pattern = format!("{st}.unsupported.*");
            let cite_for_scope = citation.clone();
            let name_for_scope = display_name.clone();
            g.register_derived(DerivedNodeDef::new(
                format!("{st}.scope"),
                format!("{display_name} scope and zero-withholding check"),
                format!("Verifies zero state income tax withholding on W-2/1099 for {display_name}"),
                vec![Citation::new(citation)],
                scope_deps,
                move |ctx| {
                    for (key, _) in ctx.query(&unsupported_pattern) {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported {name_for_scope} scope"),
                            vec![key.to_string()],
                            Some(cite_for_scope.clone()),
                        );
                    }
                    let w2_wh = sum_state_w2_withholding(ctx, &st_for_scope);
                    let f1099_wh = sum_state_1099_withholding(ctx, &st_for_scope);
                    if w2_wh > Money::ZERO || f1099_wh > Money::ZERO {
                        ctx.emit_warning(
                            format!(
                                "{name_for_scope} levies no individual wage/income tax; non-zero {st_for_scope} withholding on a W-2 or 1099 may indicate an employer reporting error"
                            ),
                            vec![],
                            Some(cite_for_scope.clone()),
                        );
                    }
                    Value::Bool(true)
                },
            ))?;

            if let Some(hook) = &self.custom_rules {
                hook(g)?;
            }

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let st = self.code.to_ascii_lowercase();
        registry.add_section(st.clone(), format!("{} state tax", self.display_name));
        registry.register_question(
            QuestionDef::new(
                format!("{st}.residency"),
                QuestionKind::Choice,
                st,
                format!("{} residency status", self.display_name),
            )
            .with_help(format!(
                "{} has no broad-based individual wage or income tax return.",
                self.display_name
            ))
            .with_choices(vec![
                Choice::new("full_year_resident", "Full-year resident"),
                Choice::new("part_year_resident", "Part-year resident"),
                Choice::new("nonresident", "Nonresident"),
            ])
            .with_citation(&self.citation),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{DerivedNodeDef, Severity};

    #[test]
    fn no_income_tax_state_computes_zero_tax_and_warns_on_withholding() {
        let tx = NoIncomeTaxState::new("tx", "Texas", 2025, "Tex. Const. art. VIII, § 24-a");
        assert_eq!(tx.state_code(), "tx");
        assert_eq!(tx.display_name(), "Texas");
        assert_eq!(tx.tax_year(), 2025);
        assert_eq!(tx.tax_regime(), StateTaxRegime::NoIncomeTax);
        assert_eq!(tx.primary_form(), None);
        assert!(tx.forms().is_empty());

        let meta = tx.metadata();
        assert_eq!(meta.code, "tx");
        assert_eq!(meta.regime, StateTaxRegime::NoIncomeTax);
        assert_eq!(meta.primary_form, "");

        let mut g = Graph::new();
        tx.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(95_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::ZERO));

        assert_eq!(
            g.get_value("tx.summary.agi").as_money(),
            Some(Money::from_dollars(95_000))
        );
        assert_eq!(
            g.get_value("tx.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g.get_value("tx.summary.refund_or_owed").as_money(),
            Some(Money::ZERO)
        );
        assert!(g.get_diagnostics().is_empty());

        // Non-zero TX withholding on W-2 triggers a warning and reflects overwithheld amount
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(500)));
        assert_eq!(
            g.get_value("tx.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(500))
        );
        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| d.severity == Severity::Warning));
    }

    #[test]
    fn no_income_tax_state_supports_custom_rules_hook() {
        let wa =
            NoIncomeTaxState::new("wa", "Washington", 2025, "RCW 82.87").with_custom_rules(|g| {
                g.register_derived(DerivedNodeDef::new(
                    "wa.summary.total_tax",
                    "Washington capital gains tax",
                    "Custom WA excise tax override",
                    vec![Citation::new("RCW 82.87")],
                    vec![],
                    |_ctx| Value::Money(Money::from_dollars(1_400)),
                ))
            });
        let mut g = Graph::new();
        wa.register_rules(&mut g).unwrap();
        g.recompute_all();
        assert_eq!(
            g.get_value("wa.summary.total_tax").as_money(),
            Some(Money::from_dollars(1_400))
        );
        assert_eq!(
            g.get_value("wa.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(-1_400))
        );
    }
}
