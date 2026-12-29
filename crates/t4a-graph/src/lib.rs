//! Fact-graph engine for tax computation.
//!
//! Provides typed values, dependency tracking, cycle detection, incremental recomputation,
//! rule-emitted diagnostics, and human-readable explanation traces.

pub mod context;
pub mod diagnostic;
pub mod graph;
pub mod node;
pub mod value;

#[cfg(kani)]
mod kani_proofs;

pub use context::EvalContext;
pub use diagnostic::{Citation, Diagnostic, Explanation, ExplanationInput, Severity};
pub use graph::{Graph, GraphError};
pub use node::{DerivedNodeDef, RuleFn, matches_pattern, pattern_literal_prefix};
pub use value::{Date, DateParseError, Value};
