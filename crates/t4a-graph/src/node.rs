//! Node definitions and pattern matching for the fact graph.

use std::sync::Arc;

use crate::context::EvalContext;
use crate::diagnostic::Citation;
use crate::value::Value;

/// Longest byte prefix guaranteed to match the start of every `id` accepted by `pattern`.
///
/// Safe for narrowing sorted ranges (`BTreeMap::range`, `BTreeSet::range`): every `id`
/// for which `matches_pattern(pattern, id)` is true satisfies `id.starts_with(prefix)`.
pub fn pattern_literal_prefix(pattern: &str) -> &str {
    if pattern == "*" || pattern == "**" {
        return "";
    }
    let mut offset = 0;
    for seg in pattern.split('.') {
        if seg == "*" {
            // At least one segment follows, so any preceding '.' is mandatory.
            return &pattern[..offset];
        }
        if seg == "**" {
            // `**` may match zero segments, so a preceding '.' is not mandatory.
            return if offset > 0 {
                &pattern[..offset - 1]
            } else {
                ""
            };
        }
        offset += seg.len() + 1;
    }
    pattern
}

/// Checks whether an id matches a pattern.
///
/// Supports:
/// - Exact matches: `us.filing_status` matches `us.filing_status`
/// - Single-segment wildcards: `us.w2.*.box1` matches `us.w2.0.box1`, `us.w2.1.box1`, etc.
/// - Multi-segment wildcards: `us.w2.**` matches `us.w2.0.box1`, `us.w2.0`, etc.
pub fn matches_pattern(pattern: &str, id: &str) -> bool {
    if pattern == id || pattern == "**" || pattern == "*" {
        return true;
    }
    if !pattern.contains('*') {
        return false;
    }
    let prefix = pattern_literal_prefix(pattern);
    if !id.starts_with(prefix) {
        return false;
    }
    let rest_pat = &pattern[prefix.len()..];
    if rest_pat == ".**" {
        return id.len() == prefix.len() || id.as_bytes().get(prefix.len()) == Some(&b'.');
    }
    if rest_pat == "*" {
        let tail = &id[prefix.len()..];
        return !tail.is_empty() && !tail.contains('.');
    }
    if let Some(suffix) = rest_pat.strip_prefix('*')
        && !suffix.contains('*')
    {
        let tail = &id[prefix.len()..];
        return tail.len() > suffix.len()
            && tail.ends_with(suffix)
            && !tail[..tail.len() - suffix.len()].contains('.');
    }
    match_rest(Some(pattern), Some(id))
}

fn split_head(s: Option<&str>) -> Option<(&str, Option<&str>)> {
    let s = s?;
    match s.split_once('.') {
        Some((head, rest)) => Some((head, Some(rest))),
        None => Some((s, None)),
    }
}

fn match_rest(p: Option<&str>, id: Option<&str>) -> bool {
    let Some((p_head, p_tail)) = split_head(p) else {
        return id.is_none();
    };
    if p_head == "**" {
        if p_tail.is_none() {
            return true;
        }
        if match_rest(p_tail, id) {
            return true;
        }
        if let Some((_, id_tail)) = split_head(id) {
            return match_rest(p, id_tail);
        }
        return false;
    }
    let Some((id_head, id_tail)) = split_head(id) else {
        return false;
    };
    if p_head == "*" || p_head == id_head {
        return match_rest(p_tail, id_tail);
    }
    false
}

pub type RuleFn = Arc<dyn Fn(&EvalContext) -> Value + Send + Sync>;

/// Definition of a derived node in the fact graph.
#[derive(Clone)]
pub struct DerivedNodeDef {
    pub id: String,
    pub label: String,
    pub formula: String,
    pub citations: Vec<Citation>,
    pub dependencies: Vec<String>,
    pub compute: RuleFn,
}

impl DerivedNodeDef {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        formula: impl Into<String>,
        citations: Vec<Citation>,
        dependencies: Vec<String>,
        compute: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            formula: formula.into(),
            citations,
            dependencies,
            compute: Arc::new(compute),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pattern_matching() {
        assert!(matches_pattern("us.w2.*.box1", "us.w2.0.box1"));
        assert!(matches_pattern("us.w2.*.box1", "us.w2.12.box1"));
        assert!(!matches_pattern("us.w2.*.box1", "us.w2.0.box2"));
        assert!(!matches_pattern("us.w2.*.box1", "us.w2.box1"));
        assert!(!matches_pattern("us.w2.*.box1", "us.w2..box1"));
        assert!(!matches_pattern("us.w2.*.box1", "us.1099.0.box1"));

        assert!(matches_pattern("us.w2.*", "us.w2.0"));
        assert!(!matches_pattern("us.w2.*", "us.w2."));
        assert!(!matches_pattern("us.w2.*", "us.w2.0.box1"));

        assert!(matches_pattern("us.w2.**", "us.w2"));
        assert!(matches_pattern("us.w2.**", "us.w2.0.box1"));
        assert!(matches_pattern("us.w2.**", "us.w2.meta"));
        assert!(!matches_pattern("us.w2.**", "us.w20.box1"));
        assert!(!matches_pattern("us.w2.**", "us.1099.0"));

        assert!(matches_pattern("us.**.box1", "us.box1"));
        assert!(matches_pattern("us.**.box1", "us.w2.0.box1"));
        assert!(!matches_pattern("us.**.box1", "us.w2.0.box2"));
    }

    #[test]
    fn test_pattern_literal_prefix() {
        assert_eq!(pattern_literal_prefix("us.w2.*.box1"), "us.w2.");
        assert_eq!(pattern_literal_prefix("us.w2.**"), "us.w2");
        assert_eq!(pattern_literal_prefix("*.box1"), "");
        assert_eq!(pattern_literal_prefix("**.box1"), "");
        assert_eq!(pattern_literal_prefix("*"), "");
        assert_eq!(pattern_literal_prefix("**"), "");
        assert_eq!(
            pattern_literal_prefix("us.filing_status"),
            "us.filing_status"
        );
    }
}
