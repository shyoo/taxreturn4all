//! Taxpayer data model, source documents, scenario loader, and interview metadata.

pub mod document;
pub mod filing_status;
pub mod interview;
pub mod people;
pub mod repeat;
pub mod residency;
pub mod save_file;
pub mod scenario;

#[cfg(kani)]
mod kani_proofs;

pub use document::Document;
pub use filing_status::FilingStatus;
pub use interview::{
    Choice, InterviewPage, InterviewRegistry, Progress, Question, QuestionDef, QuestionKind,
};
pub use people::{Dependent, PersonIdentity, Spouse, Taxpayer};
pub use repeat::{
    GroupCounts, IndexReference, RepeatError, RepeatGroup, RepeatGroupDef, RepeatInstance,
    remove_indexed_facts,
};
pub use residency::{ResidencyKind, ResidencyPeriod};
pub use save_file::{
    CURRENT_SCHEMA_VERSION, CapitalLossHistory, CapitalLossYearRecord, CarryoverHistory,
    CharitableCarryoverHistoryItem, MortgagePointsHistory, RentalDepreciationHistory, ResumeState,
    SaveFile, SaveMetadata,
};
pub use scenario::{DocumentEntry, Scenario, ScenarioError, ScenarioMeta};
