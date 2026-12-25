//! Evaluation context passed to rule functions during graph computation.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Bound;

use t4a_money::{Money, Rate};

use crate::diagnostic::Diagnostic;
use crate::node::{matches_pattern, pattern_literal_prefix};
use crate::value::{Date, Value};

enum ReadScope<'a> {
    Slice(&'a str, &'a [String]),
    Split {
        node: &'a str,
        exact_sorted: &'a [String],
        wildcards: &'a [(String, String)],
    },
}

/// Context provided to a derived node rule during recomputation.
pub struct EvalContext<'a> {
    pub(crate) values: &'a BTreeMap<String, Value>,
    pub(crate) diagnostics: RefCell<Vec<Diagnostic>>,
    /// The node being evaluated and its declared dependencies. Reads outside them would make
    /// incremental recompute miss updates, so they are refused (see [`EvalContext::check_read`]).
    scope: Option<ReadScope<'a>>,
    mask_self: bool,
}

impl<'a> EvalContext<'a> {
    pub fn new(values: &'a BTreeMap<String, Value>) -> Self {
        Self {
            values,
            diagnostics: RefCell::new(Vec::new()),
            scope: None,
            mask_self: false,
        }
    }

    /// A context for evaluating `node`, which may only read ids matched by `dependencies`.
    pub fn for_node(
        values: &'a BTreeMap<String, Value>,
        node: &'a str,
        dependencies: &'a [String],
    ) -> Self {
        Self {
            values,
            diagnostics: RefCell::new(Vec::new()),
            scope: Some(ReadScope::Slice(node, dependencies)),
            mask_self: false,
        }
    }

    pub(crate) fn for_topo_node(
        values: &'a BTreeMap<String, Value>,
        node: &'a str,
        exact_sorted: &'a [String],
        wildcards: &'a [(String, String)],
        mask_self: bool,
    ) -> Self {
        Self {
            values,
            diagnostics: RefCell::new(Vec::new()),
            scope: Some(ReadScope::Split {
                node,
                exact_sorted,
                wildcards,
            }),
            mask_self,
        }
    }

    /// An undeclared read is a bug in the rule: the node would silently go stale when that input
    /// changes. Debug and test builds panic so the rule's tests catch it; release builds emit an
    /// error diagnostic instead of crashing the user's session.
    fn check_read(&self, id_or_pattern: &str) {
        let node = match &self.scope {
            None => return,
            Some(ReadScope::Slice(node, deps)) => {
                if deps.iter().any(|dep| matches_pattern(dep, id_or_pattern)) {
                    return;
                }
                *node
            }
            Some(ReadScope::Split {
                node,
                exact_sorted,
                wildcards,
            }) => {
                if !id_or_pattern.contains('*') {
                    let found_exact = if exact_sorted.len() <= 8 {
                        exact_sorted.iter().any(|d| d == id_or_pattern)
                    } else {
                        exact_sorted
                            .binary_search_by(|d| d.as_str().cmp(id_or_pattern))
                            .is_ok()
                    };
                    if found_exact
                        || wildcards.iter().any(|(p, prefix)| {
                            (prefix.is_empty() || id_or_pattern.starts_with(prefix.as_str()))
                                && matches_pattern(p, id_or_pattern)
                        })
                    {
                        return;
                    }
                } else if wildcards
                    .iter()
                    .any(|(p, _)| p == id_or_pattern || matches_pattern(p, id_or_pattern))
                {
                    return;
                }
                *node
            }
        };
        let message = format!("rule {node} read undeclared dependency {id_or_pattern}");
        if cfg!(debug_assertions) {
            panic!("{message}");
        }
        self.emit_error(message, vec![node.to_string()], None);
    }

    /// Retrieves the raw `Value` of a node, or `&Value::Absent` if not present.
    pub fn get(&self, id: &str) -> &Value {
        self.check_read(id);
        if self.mask_self
            && matches!(
                &self.scope,
                Some(ReadScope::Slice(node, _)) | Some(ReadScope::Split { node, .. }) if *node == id
            )
        {
            return &Value::Absent;
        }
        self.values.get(id).unwrap_or(&Value::Absent)
    }

    /// Retrieves a `Money` value, defaulting to `Money::ZERO` if absent or not money.
    pub fn get_money(&self, id: &str) -> Money {
        self.get(id).as_money().unwrap_or(Money::ZERO)
    }

    /// Retrieves a `Rate` value if present.
    pub fn get_rate(&self, id: &str) -> Option<Rate> {
        self.get(id).as_rate()
    }

    /// Retrieves a `bool` value, defaulting to `false` if absent.
    pub fn get_bool(&self, id: &str) -> bool {
        self.get(id).as_bool().unwrap_or(false)
    }

    /// Retrieves an integer value, defaulting to `0` if absent.
    pub fn get_integer(&self, id: &str) -> i64 {
        self.get(id).as_integer().unwrap_or(0)
    }

    /// Retrieves a `Date` value if present.
    pub fn get_date(&self, id: &str) -> Option<Date> {
        self.get(id).as_date()
    }

    /// Retrieves a string/enum value if present.
    pub fn get_str(&self, id: &str) -> Option<&str> {
        self.get(id).as_str()
    }

    /// Queries all non-absent nodes in the graph matching a pattern.
    pub fn query(&self, pattern: &str) -> Vec<(&str, &Value)> {
        self.check_read(pattern);
        let prefix = pattern_literal_prefix(pattern);
        let match_entry = |(id, val): (&'a String, &'a Value)| -> Option<(&'a str, &'a Value)> {
            if !val.is_absent() && matches_pattern(pattern, id) {
                Some((id.as_str(), val))
            } else {
                None
            }
        };
        if prefix.is_empty() {
            self.values.iter().filter_map(match_entry).collect()
        } else {
            self.values
                .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                .take_while(|(id, _)| id.starts_with(prefix))
                .filter_map(match_entry)
                .collect()
        }
    }

    fn for_each_matching<'b>(&'b self, pattern: &str, mut f: impl FnMut(&'b Value)) {
        self.check_read(pattern);
        let prefix = pattern_literal_prefix(pattern);
        if prefix.is_empty() {
            for (id, val) in self.values {
                if !val.is_absent() && matches_pattern(pattern, id) {
                    f(val);
                }
            }
        } else {
            for (id, val) in self
                .values
                .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                .take_while(|(id, _)| id.starts_with(prefix))
            {
                if !val.is_absent() && matches_pattern(pattern, id) {
                    f(val);
                }
            }
        }
    }

    /// Sums money values of all non-absent nodes matching a pattern.
    pub fn sum_money(&self, pattern: &str) -> Money {
        let mut total = Money::ZERO;
        self.for_each_matching(pattern, |val| {
            if let Some(m) = val.as_money() {
                total += m;
            }
        });
        total
    }

    /// Counts non-absent nodes matching a pattern.
    pub fn count_matching(&self, pattern: &str) -> i64 {
        let mut count = 0i64;
        self.for_each_matching(pattern, |_| {
            count += 1;
        });
        count
    }

    /// Returns `true` if any non-absent node in the graph matches `pattern`.
    pub fn has_any(&self, pattern: &str) -> bool {
        self.check_read(pattern);
        let prefix = pattern_literal_prefix(pattern);
        if prefix.is_empty() {
            self.values
                .iter()
                .any(|(id, val)| !val.is_absent() && matches_pattern(pattern, id))
        } else {
            self.values
                .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                .take_while(|(id, _)| id.starts_with(prefix))
                .any(|(id, val)| !val.is_absent() && matches_pattern(pattern, id))
        }
    }

    /// Emits a diagnostic produced during rule evaluation.
    pub fn emit_diagnostic(&self, diag: Diagnostic) {
        self.diagnostics.borrow_mut().push(diag);
    }

    /// Emits a warning diagnostic.
    pub fn emit_warning(
        &self,
        message: impl Into<String>,
        ids: Vec<String>,
        citation: Option<String>,
    ) {
        self.emit_diagnostic(Diagnostic::warning(message, ids, citation));
    }

    /// Emits an error diagnostic.
    pub fn emit_error(
        &self,
        message: impl Into<String>,
        ids: Vec<String>,
        citation: Option<String>,
    ) {
        self.emit_diagnostic(Diagnostic::error(message, ids, citation));
    }

    /// Emits an info diagnostic.
    pub fn emit_info(
        &self,
        message: impl Into<String>,
        ids: Vec<String>,
        citation: Option<String>,
    ) {
        self.emit_diagnostic(Diagnostic::info(message, ids, citation));
    }

    /// Emits an unsupported condition diagnostic.
    pub fn emit_unsupported(
        &self,
        message: impl Into<String>,
        ids: Vec<String>,
        citation: Option<String>,
    ) {
        self.emit_diagnostic(Diagnostic::unsupported(message, ids, citation));
    }

    pub(crate) fn take_diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics.take()
    }
}
