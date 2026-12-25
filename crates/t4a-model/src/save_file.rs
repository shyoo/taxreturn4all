//! Versioned save-file schema.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use t4a_graph::{Graph, Value};
use t4a_money::Money;

use crate::document::{Document, populate_documents_graph_facts};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// One historical tax year in a taxpayer's multi-year capital loss carryover ledger.
///
/// Stored strictly in [`SaveFile::carryover_history`] (never injected as unknown graph facts
/// under `us.capital_loss.prior.**`) so shipped immutable TY2025 rules remain unaffected while
/// preserving full multi-year origin and realization context across `.t4a` roll-forwards.
///
/// Citations:
/// - `irs.i1040sd.2025`, p. 10 (Capital Loss Carryover Worksheet)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CapitalLossYearRecord {
    pub tax_year: u32,
    #[serde(default)]
    pub opening_short_term: Money,
    #[serde(default)]
    pub opening_long_term: Money,
    #[serde(default)]
    pub current_year_net_gain_or_loss: Money,
    #[serde(default)]
    pub deducted_against_ordinary_income: Money,
    #[serde(default)]
    pub ending_short_term: Money,
    #[serde(default)]
    pub ending_long_term: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Multi-year context for a capital loss carryover (origin year, original loss magnitudes,
/// taxpayer notes, and prior-year realization records).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CapitalLossHistory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_year: Option<u32>,
    #[serde(default)]
    pub original_short_term_loss: Money,
    #[serde(default)]
    pub original_long_term_loss: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prior_years: Vec<CapitalLossYearRecord>,
}

impl CapitalLossHistory {
    pub fn is_empty(&self) -> bool {
        self.origin_year.is_none()
            && self.original_short_term_loss.is_zero()
            && self.original_long_term_loss.is_zero()
            && self.notes.as_deref().is_none_or(|s| s.trim().is_empty())
            && self.prior_years.is_empty()
    }
}

/// Persistent context for a charitable contribution carryover (5-year FIFO schedule).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CharitableCarryoverHistoryItem {
    pub origin_year: u32,
    pub category: String,
    #[serde(default)]
    pub original_amount: Money,
    #[serde(default)]
    pub remaining_amount: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Persistent purchase and depreciation basis history for one Schedule E rental property
/// (`us.rental.property.<property_index>`).
///
/// Stored strictly in [`SaveFile::carryover_history`] so immutable TY2025 math crates remain
/// untouched while preserving purchase date, land value, capital improvements, personal-use
/// conversion FMV, and notes across `.t4a` tax-year roll-forwards.
///
/// Citations:
/// - `irs.p527.2025`, pp. 8–11, 16 (Basis, land separation, and personal-to-rental conversion)
/// - `irs.p946.2025`, pp. 28–29, 37, 40–41, Table A-6 (MACRS 27.5-yr GDS & 30-yr ADS)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RentalDepreciationHistory {
    pub property_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchase_date: Option<String>,
    #[serde(default)]
    pub purchase_price: Money,
    #[serde(default)]
    pub land_value: Money,
    #[serde(default)]
    pub capital_improvements: Money,
    #[serde(default)]
    pub converted_from_personal: bool,
    #[serde(default)]
    pub fmv_at_conversion: Money,
    #[serde(default)]
    pub land_fmv_at_conversion: Money,
    #[serde(default)]
    pub building_basis: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_in_service_year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_in_service_month: Option<u8>,
    #[serde(default)]
    pub is_foreign: bool,
    #[serde(default)]
    pub prior_depreciation: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Persistent mortgage / refinance points amortization history for one Schedule A points entry
/// (`us.scha.mortgage.points.<points_index>.*`).
///
/// Stored strictly in [`SaveFile::carryover_history`] so immutable TY2025 math crates remain
/// untouched while preserving points paid, term, prior-year cumulative deductions, and notes across
/// `.t4a` tax-year roll-forwards.
///
/// Citations:
/// - `irs.p936.2025`, pp. 8–9, 16 (Points on home purchase, refinancing, and early payoff)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MortgagePointsHistory {
    pub points_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default = "default_loan_type")]
    pub loan_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_date: Option<String>,
    #[serde(default)]
    pub points_paid: Money,
    #[serde(default)]
    pub is_reported: bool,
    #[serde(default)]
    pub term_months: i64,
    #[serde(default)]
    pub eligible_immediate_share: Money,
    #[serde(default)]
    pub previously_deducted: Money,
    #[serde(default)]
    pub payments_this_year: i64,
    #[serde(default)]
    pub has_ended: bool,
    #[serde(default)]
    pub is_same_lender_refinance: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

fn default_loan_type() -> String {
    "refinance".to_string()
}

/// Persistent multi-year carryover and digital-asset disclosure context stored in `.t4a`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CarryoverHistory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_loss: Option<CapitalLossHistory>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charitable: Vec<CharitableCarryoverHistoryItem>,
    /// Explicit Form 1040 Page 1 Digital Assets Yes/No answer (`irs.i1040gi.2025` pp. 16-17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digital_assets_answer: Option<bool>,
    /// Persistent Schedule E rental property purchase/depreciation history rolled forward across years.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rental_assets: Vec<RentalDepreciationHistory>,
    /// Persistent Schedule A mortgage/refinance points amortization schedules rolled forward across years.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mortgage_points: Vec<MortgagePointsHistory>,
}

impl CarryoverHistory {
    pub fn is_empty(&self) -> bool {
        self.capital_loss
            .as_ref()
            .is_none_or(CapitalLossHistory::is_empty)
            && self.charitable.is_empty()
            && self.digital_assets_answer.is_none()
            && self.rental_assets.is_empty()
            && self.mortgage_points.is_empty()
    }
}

/// UI navigation state captured on save so reopening returns the user to where they left off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ResumeState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interview_section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guided_stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personal_step: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documents_section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub selected_instances: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub completed_sections: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_topics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SaveMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<ResumeState>,
}

/// The persistent return file stored on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFile {
    pub schema_version: u32,
    pub tax_year: u32,
    pub jurisdictions: Vec<String>,
    #[serde(default)]
    pub facts: BTreeMap<String, Value>,
    #[serde(default)]
    pub documents: Vec<Document>,
    /// Added instances per repeatable group path (`us.schc`, `us.schc.0.vehicle`).
    /// Older saves omit it; their counts are implied by the instances' facts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<SaveMetadata>,
    /// Form prefixes required by an imported source package, with their source citations.
    /// Kept across save/reopen so a partial scenario cannot become filing-ready by saving it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub required_forms: BTreeMap<String, String>,
    /// Persistent multi-year carryover timeline context (origin year, original loss, prior years
    /// realized) and Form 1040 digital-assets answer, rolled forward cleanly across `.t4a` years.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carryover_history: Option<CarryoverHistory>,
}

impl SaveFile {
    pub fn new(tax_year: u32, jurisdictions: Vec<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            tax_year,
            jurisdictions,
            facts: BTreeMap::new(),
            documents: Vec::new(),
            groups: BTreeMap::new(),
            metadata: None,
            required_forms: BTreeMap::new(),
            carryover_history: None,
        }
    }

    pub fn to_json_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(self)
    }

    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// Populates a `Graph` with the stored facts and documents, returning changed node IDs.
    pub fn populate_graph(&self, graph: &mut Graph) -> Vec<String> {
        self.populate_graph_with_mode(graph, false)
    }

    /// Populates a `Graph` with the stored facts and documents, using incremental propagation
    /// when the graph has already completed an initial evaluation.
    pub fn populate_graph_incremental(&self, graph: &mut Graph) -> Vec<String> {
        self.populate_graph_with_mode(graph, true)
    }

    fn populate_graph_with_mode(&self, graph: &mut Graph, allow_incremental: bool) -> Vec<String> {
        let mut changed = Vec::new();
        for (id, val) in &self.facts {
            if !graph.values().contains_key(id) {
                graph.register_input(id.clone(), id.clone());
            }
            if graph.set_input_deferred(id.clone(), val.clone()) {
                changed.push(id.clone());
            }
        }

        let mut doc_facts = BTreeMap::new();
        let kind_counts = populate_documents_graph_facts(
            &self.documents,
            self.tax_year,
            &self.facts,
            &mut doc_facts,
        );
        for (id, val) in doc_facts {
            if self.facts.contains_key(&id) {
                continue;
            }
            if !graph.values().contains_key(&id) {
                graph.register_input(id.clone(), id.clone());
            }
            if graph.set_input_deferred(id.clone(), val) {
                changed.push(id);
            }
        }

        for (kind, count) in kind_counts {
            let id = format!("us.{kind}.count");
            if !graph.values().contains_key(&id) {
                graph.register_input(id.clone(), id.clone());
            }
            if graph.set_input_deferred(id.clone(), Value::Integer(count as i64)) {
                changed.push(id);
            }
        }

        if allow_incremental && graph.is_evaluated() {
            let propagated = graph.propagate_inputs(&changed);
            changed.extend(propagated);
        } else {
            changed.extend(graph.recompute_all());
        }
        changed.sort();
        changed.dedup();
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_save_file_without_carryover_history_deserializes_and_roundtrips_history() {
        let legacy_json = br#"{
            "schema_version": 1,
            "tax_year": 2025,
            "jurisdictions": ["us"],
            "facts": {},
            "documents": []
        }"#;
        let parsed = SaveFile::from_json_bytes(legacy_json).expect("legacy save should parse");
        assert!(parsed.carryover_history.is_none());

        let mut with_history = SaveFile::new(2025, vec!["us".into()]);
        with_history.carryover_history = Some(CarryoverHistory {
            capital_loss: Some(CapitalLossHistory {
                origin_year: Some(2024),
                original_short_term_loss: Money::ZERO,
                original_long_term_loss: Money::from_dollars(12_000),
                notes: Some("2024 stock loss carryover".into()),
                prior_years: vec![CapitalLossYearRecord {
                    tax_year: 2024,
                    opening_short_term: Money::ZERO,
                    opening_long_term: Money::ZERO,
                    current_year_net_gain_or_loss: Money::from_dollars(-12_000),
                    deducted_against_ordinary_income: Money::from_dollars(3_000),
                    ending_short_term: Money::ZERO,
                    ending_long_term: Money::from_dollars(9_000),
                    source: Some("manual".into()),
                }],
            }),
            charitable: Vec::new(),
            digital_assets_answer: Some(true),
            rental_assets: vec![RentalDepreciationHistory {
                property_index: 0,
                purchase_date: Some("2025-08-01".into()),
                purchase_price: Money::from_dollars(400_000),
                land_value: Money::from_dollars(125_000),
                capital_improvements: Money::ZERO,
                converted_from_personal: false,
                fmv_at_conversion: Money::ZERO,
                land_fmv_at_conversion: Money::ZERO,
                building_basis: Money::from_dollars(275_000),
                placed_in_service_year: Some(2025),
                placed_in_service_month: Some(8),
                is_foreign: false,
                prior_depreciation: Money::ZERO,
                notes: Some("Single-family rental".into()),
            }],
            mortgage_points: vec![MortgagePointsHistory {
                points_index: 0,
                label: Some("2020 Refinance".into()),
                loan_type: "refinance".into(),
                points_date: Some("2020-07-01".into()),
                points_paid: Money::from_dollars(3_600),
                is_reported: false,
                term_months: 360,
                eligible_immediate_share: Money::ZERO,
                previously_deducted: Money::from_dollars(600),
                payments_this_year: 12,
                has_ended: false,
                is_same_lender_refinance: false,
                notes: Some("Synthetic refi points".into()),
            }],
        });
        let bytes = with_history.to_json_bytes().unwrap();
        let reopened = SaveFile::from_json_bytes(&bytes).unwrap();
        assert_eq!(reopened.carryover_history, with_history.carryover_history);
    }

    #[test]
    fn resume_state_skipped_topics_defaults_empty_and_roundtrips() {
        let legacy_json = br#"{
            "schema_version": 1,
            "tax_year": 2025,
            "jurisdictions": ["us"],
            "facts": {},
            "documents": [],
            "metadata": {
                "resume": {
                    "screen": "interview",
                    "completed_sections": ["docs:income"]
                }
            }
        }"#;
        let parsed = SaveFile::from_json_bytes(legacy_json).expect("legacy resume should parse");
        let resume = parsed.metadata.unwrap().resume.unwrap();
        assert!(resume.skipped_topics.is_empty());

        let mut with_skipped = SaveFile::new(2025, vec!["us".into(), "ca".into()]);
        with_skipped.metadata = Some(SaveMetadata {
            resume: Some(ResumeState {
                screen: Some("interview".into()),
                skipped_topics: vec![
                    "federal:education".into(),
                    "california:state_credits".into(),
                ],
                ..Default::default()
            }),
            ..Default::default()
        });
        let bytes = with_skipped.to_json_bytes().unwrap();
        let reopened = SaveFile::from_json_bytes(&bytes).unwrap();
        assert_eq!(
            reopened.metadata.unwrap().resume.unwrap().skipped_topics,
            vec![
                "federal:education".to_string(),
                "california:state_credits".to_string()
            ]
        );
    }
}
