//! Registry of state modules keyed by (state code, tax year).

use std::collections::HashMap;
use std::sync::Arc;

use t4a_model::ResidencyKind;

use crate::module::{StateMeta, StateModule};

/// Central registry of available state modules.
#[derive(Clone, Default)]
pub struct StateRegistry {
    modules: HashMap<(String, u32), Arc<dyn StateModule>>,
}

impl StateRegistry {
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    /// Registers a state module. Keyed by (lowercase state_code, tax_year).
    pub fn register(&mut self, module: Arc<dyn StateModule>) {
        let key = (module.state_code().to_ascii_lowercase(), module.tax_year());
        self.modules.insert(key, module);
    }

    /// Looks up a state module for a given jurisdiction code and tax year.
    pub fn get(&self, state_code: &str, tax_year: u32) -> Option<Arc<dyn StateModule>> {
        let key = (state_code.to_ascii_lowercase(), tax_year);
        self.modules.get(&key).cloned()
    }

    /// Returns a list of state codes available for a given tax year.
    pub fn available_states(&self, tax_year: u32) -> Vec<String> {
        let mut states: Vec<String> = self
            .modules
            .keys()
            .filter(|(_, year)| *year == tax_year)
            .map(|(code, _)| code.clone())
            .collect();
        states.sort();
        states
    }

    /// Returns discovery metadata for every state module available in `tax_year`,
    /// sorted alphabetically by `display_name` (and then `code`).
    pub fn available_state_meta(&self, tax_year: u32) -> Vec<StateMeta> {
        let mut meta: Vec<StateMeta> = self
            .modules
            .iter()
            .filter(|((_, year), _)| *year == tax_year)
            .map(|(_, module)| module.metadata())
            .collect();
        meta.sort_by(|a, b| {
            a.display_name
                .cmp(&b.display_name)
                .then_with(|| a.code.cmp(&b.code))
        });
        meta
    }

    /// Checks if a state module supports a given residency kind.
    pub fn supports_residency(&self, state_code: &str, tax_year: u32, kind: ResidencyKind) -> bool {
        if let Some(module) = self.get(state_code, tax_year) {
            module.supported_residency_kinds().contains(&kind)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::DemoStateModule;
    use crate::module::StateTaxRegime;

    #[test]
    fn available_state_meta_sorts_by_display_name_then_code_and_serializes() {
        let mut reg = StateRegistry::new();
        reg.register(Arc::new(DemoStateModule::new(2025)));
        let list = reg.available_state_meta(2025);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].code, "demo_state");
        assert_eq!(list[0].display_name, "Demo State");
        assert_eq!(list[0].regime, StateTaxRegime::Progressive);
        let json = serde_json::to_string(&list[0]).unwrap();
        assert!(json.contains("\"regime\":\"progressive\""));
        assert!(reg.available_state_meta(2024).is_empty());
    }
}
