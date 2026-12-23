//! StateModule trait definition.

use serde::{Deserialize, Serialize};
use t4a_graph::{Graph, GraphError};
use t4a_model::{InterviewRegistry, ResidencyKind};

/// High-level income tax regime for a sub-federal jurisdiction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateTaxRegime {
    NoIncomeTax,
    Flat,
    Progressive,
    Territory,
}

/// Form identifier and human-readable title exposed by a jurisdiction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateFormMeta {
    pub id: String,
    pub label: String,
}

impl StateFormMeta {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Discovery metadata describing an implemented jurisdiction module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMeta {
    pub code: String,
    pub display_name: String,
    pub tax_year: u32,
    pub regime: StateTaxRegime,
    pub primary_form: String,
    pub supported_residencies: Vec<ResidencyKind>,
    pub forms: Vec<StateFormMeta>,
}

#[derive(Debug, Clone, Default)]
pub struct StateSummaryConfig {
    pub total_tax_line: Option<String>,
    pub refund_or_owed_line: Option<String>,
    pub agi_line: Option<String>,
}

/// Filing package cover page instructions for a state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateCover {
    pub mailing_address: Vec<String>,
    pub attachments: Vec<String>,
}

/// A state tax module for a specific jurisdiction and tax year.
pub trait StateModule: Send + Sync {
    /// Lowercase jurisdiction code (e.g. "ca", "demo_state").
    fn state_code(&self) -> &str;

    /// Human-readable jurisdiction name (e.g. "California", "Demo State").
    fn display_name(&self) -> &str;

    /// Tax year this module handles.
    fn tax_year(&self) -> u32;

    /// Supported residency statuses.
    fn supported_residency_kinds(&self) -> &[ResidencyKind];

    /// High-level income tax regime (progressive, flat, no income tax, or territory).
    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Progressive
    }

    /// Primary return form identifier (e.g. "ca.f540"), or `None` if no return is filed.
    fn primary_form(&self) -> Option<&str> {
        None
    }

    /// Forms exposed by this jurisdiction in display order.
    fn forms(&self) -> Vec<StateFormMeta> {
        Vec::new()
    }

    /// Returns discovery metadata for this state module.
    fn metadata(&self) -> StateMeta {
        StateMeta {
            code: self.state_code().to_string(),
            display_name: self.display_name().to_string(),
            tax_year: self.tax_year(),
            regime: self.tax_regime(),
            primary_form: self.primary_form().unwrap_or_default().to_string(),
            supported_residencies: self.supported_residency_kinds().to_vec(),
            forms: self.forms(),
        }
    }

    /// Registers state-specific derived nodes into the fact graph.
    /// State rules may depend on federal `us.*` facts and intermediate lines.
    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError>;

    /// Registers state-specific interview questions.
    fn register_interview(&self, _registry: &mut InterviewRegistry) {}

    /// Line configuration for dashboard summary calculations.
    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig::default()
    }

    /// Export hook: decides whether an official form for this state is required for paper filing.
    /// Returns `Some(true)` if required, `Some(false)` if omitted, or `None` if this module
    /// defers to the generic non-zero-values rule.
    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        None
    }

    /// Export hook: generates the state filing package cover page (mailing address and attachments).
    /// Returns `None` if this state module does not provide a custom cover page.
    fn export_cover(&self, _graph: &Graph) -> Option<StateCover> {
        None
    }
}
