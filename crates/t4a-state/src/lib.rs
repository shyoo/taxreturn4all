//! State module framework for multi-jurisdiction tax calculation.

pub mod demo;
pub mod module;
pub mod registry;

pub use demo::DemoStateModule;
pub use module::{
    StateCover, StateFormMeta, StateMeta, StateModule, StateSummaryConfig, StateTaxRegime,
};
pub use registry::StateRegistry;
