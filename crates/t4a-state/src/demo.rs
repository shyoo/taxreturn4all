//! Demo state module for testing the StateModule architecture.

use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};

use crate::module::{StateCover, StateModule, StateSummaryConfig};

/// A test-only demo state module ("demo_state") for TY2025.
/// Demonstrates state rules consuming federal `us.*` facts and lines.
pub struct DemoStateModule {
    pub tax_year: u32,
}

impl DemoStateModule {
    pub const STATE_CODE: &'static str = "demo_state";

    pub fn new(tax_year: u32) -> Self {
        Self { tax_year }
    }
}

impl Default for DemoStateModule {
    fn default() -> Self {
        Self::new(2025)
    }
}

impl StateModule for DemoStateModule {
    fn state_code(&self) -> &str {
        Self::STATE_CODE
    }

    fn display_name(&self) -> &str {
        "Demo State"
    }

    fn tax_year(&self) -> u32 {
        self.tax_year
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        // Register inputs
        graph.register_input("demo_state.residency", "State residency status");
        graph.register_input("demo_state.credit", "Demo state credit");

        // Line 1: State starting income = Federal AGI (`us.demo.l3` or `us.demo.l1`)
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l1",
            "State Starting Income",
            "Federal AGI from us.demo.l3",
            vec![Citation::new("Demo State Code §101")],
            vec!["us.demo.l3".to_string(), "us.demo.l1".to_string()],
            |ctx| {
                let agi = ctx.get_money("us.demo.l3");
                if agi.is_zero() {
                    Value::Money(ctx.get_money("us.demo.l1"))
                } else {
                    Value::Money(agi)
                }
            },
        ))?;

        // Line 2: State standard exemption ($5,000)
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l2",
            "State Exemption",
            "$5,000 standard state exemption",
            vec![Citation::new("Demo State Code §102")],
            vec![],
            |_ctx| Value::Money(Money::from_dollars(5_000)),
        ))?;

        // Line 3: State Taxable Income = max(0, line 1 - line 2)
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l3",
            "State Taxable Income",
            "max(0, line 1 - line 2)",
            vec![Citation::new("Demo State Code §103")],
            vec![
                "demo_state.f1.l1".to_string(),
                "demo_state.f1.l2".to_string(),
            ],
            |ctx| {
                let l1 = ctx.get_money("demo_state.f1.l1");
                let l2 = ctx.get_money("demo_state.f1.l2");
                Value::Money((l1 - l2).non_negative())
            },
        ))?;

        // Line 4: State Tax = 5% of Line 3
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l4",
            "State Tax",
            "5% of taxable income (line 3)",
            vec![Citation::new("Demo State Code §104")],
            vec!["demo_state.f1.l3".to_string()],
            |ctx| {
                let taxable = ctx.get_money("demo_state.f1.l3");
                let rate = Rate::percent("5").unwrap_or(Rate::ZERO);
                Value::Money(taxable.mul_rate(rate))
            },
        ))?;

        // Line 5: State Withholding = sum of box 17 across W-2s
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l5",
            "State Tax Withheld",
            "Sum of W-2 Box 17 state tax withheld",
            vec![Citation::new("Demo State Instructions Line 5")],
            vec!["us.w2.*.box17".to_string()],
            |ctx| Value::Money(ctx.sum_money("us.w2.*.box17")),
        ))?;

        // Line 6: State Refund or Owed = Line 5 - Line 4
        graph.register_derived(DerivedNodeDef::new(
            "demo_state.f1.l6",
            "State Refund or Amount Owed",
            "line 5 - line 4",
            vec![Citation::new("Demo State Instructions Line 6")],
            vec![
                "demo_state.f1.l4".to_string(),
                "demo_state.f1.l5".to_string(),
            ],
            |ctx| {
                let tax = ctx.get_money("demo_state.f1.l4");
                let withheld = ctx.get_money("demo_state.f1.l5");
                Value::Money(withheld - tax)
            },
        ))?;

        Ok(())
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        registry.add_section("demo_state", "Demo State Taxes");
        registry.register_question(QuestionDef::new(
            "demo_state.residency",
            QuestionKind::Choice,
            "demo_state",
            "What was your residency in Demo State?",
        ));
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("demo_state.f1.l4".to_string()),
            refund_or_owed_line: Some("demo_state.f1.l6".to_string()),
            agi_line: Some("demo_state.f1.l1".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        if form == "demo1" { Some(true) } else { None }
    }

    fn export_cover(&self, _graph: &Graph) -> Option<StateCover> {
        Some(StateCover {
            mailing_address: vec![
                "Demo State Department of Revenue".into(),
                "123 Capital Way".into(),
                "Demoville DS 00001".into(),
            ],
            attachments: vec![
                "Attach demo state W-2.".into(),
                "Sign and date before mailing.".into(),
            ],
        })
    }
}
