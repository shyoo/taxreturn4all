//! Repeatable interview groups: "add another" lists of household people, students, businesses and vehicles.
//!
//! A group owns every fact under its instance prefixes. Instances are dense (`0..count`):
//! removing one deletes all of its facts and shifts later instances down by one, so no
//! answer is left behind and none moves to a different person, student, business or vehicle.
//! Fact ids are unchanged; `us.schc.1.exp.l8` is still business 2's line 8.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use t4a_graph::{Graph, Value};

use crate::interview::{InterviewRegistry, Question};

/// A fact elsewhere in the return that selects one instance by index, such as the
/// `us.1099-nec.<n>.schc` business a 1099-NEC is reported on. `holder` and `pointer`
/// have one `*` in the same position, or both are concrete singleton fact IDs.
/// The engine treats a present holder with an absent or non-integer pointer as
/// instance 0, and so does this module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexReference {
    pub holder: String,
    pub pointer: String,
}

/// Definition of one repeatable group, registered by a year's rule crate.
#[derive(Debug, Clone)]
pub struct RepeatGroupDef {
    /// Stable kind id, e.g. `us.schc.vehicle`.
    pub kind: String,
    /// Concrete group path; a nested group uses `{p}` for its parent's index
    /// (`us.schc.{p}.vehicle`). Instance `i` is addressed as `<path>.<i>`.
    pub path: String,
    pub parent: Option<String>,
    pub section: String,
    pub label: String,
    /// The most instances the engine computes; adding past this is refused.
    pub max: usize,
    /// Fact-id prefixes one instance owns, with `{i}` for its index and `{p}` for its
    /// parent's (`us.schc.{p}.vehicle.{i}.`). Each ends with `.`.
    pub owns: Vec<String>,
    pub references: Vec<IndexReference>,
    /// Allows setting owned facts via `set_fact` without calling `add_instance` first.
    pub allow_direct_set: bool,
    pub help: String,
    pub citation: String,
}

impl RepeatGroupDef {
    pub fn new(
        kind: impl Into<String>,
        path: impl Into<String>,
        section: impl Into<String>,
        label: impl Into<String>,
        max: usize,
    ) -> Self {
        Self {
            kind: kind.into(),
            path: path.into(),
            parent: None,
            section: section.into(),
            label: label.into(),
            max,
            owns: Vec::new(),
            references: Vec::new(),
            allow_direct_set: false,
            help: String::new(),
            citation: String::new(),
        }
    }

    pub fn with_parent(mut self, parent: impl Into<String>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    pub fn owning(mut self, prefix: impl Into<String>) -> Self {
        self.owns.push(prefix.into());
        self
    }

    pub fn referenced_by(mut self, holder: impl Into<String>, pointer: impl Into<String>) -> Self {
        self.references.push(IndexReference {
            holder: holder.into(),
            pointer: pointer.into(),
        });
        self
    }

    /// Permits direct `set_fact` calls on owned instances below `max` without requiring an explicit `add_instance`.
    pub fn with_direct_set_compat(mut self) -> Self {
        self.allow_direct_set = true;
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }

    pub fn with_citation(mut self, citation: impl Into<String>) -> Self {
        self.citation = citation.into();
        self
    }

    fn concrete_path(&self, parent: Option<usize>) -> String {
        render(&self.path, parent, None)
    }
}

/// One group as presented on an interview page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepeatGroup {
    /// Concrete path passed back to `add_group_instance` / `remove_group_instance`.
    pub group: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub citation: String,
    pub count: usize,
    pub max: usize,
    pub can_add: bool,
    pub instances: Vec<RepeatInstance>,
}

/// One added student, business or vehicle and its currently relevant questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepeatInstance {
    pub index: usize,
    /// `<group>.<index>`, e.g. `us.schc.1` or `us.schc.1.vehicle.0`.
    pub id: String,
    pub title: String,
    pub questions: Vec<Question>,
    #[serde(default)]
    pub groups: Vec<RepeatGroup>,
    pub removable: bool,
    /// Facts that point at this instance and must be reassigned or removed first.
    #[serde(default)]
    pub blocked_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RepeatError {
    #[error("{0:?} is not a repeatable interview group")]
    UnknownGroup(String),
    #[error("{group} supports at most {max} {label} entries")]
    Limit {
        group: String,
        label: String,
        max: usize,
    },
    #[error("add {parent} before adding to {group}")]
    ParentInactive { group: String, parent: String },
    #[error("{group} has no entry {index}")]
    NoInstance { group: String, index: usize },
    #[error("{instance} is still selected by {}; reassign or remove them first", ids.join(", "))]
    Referenced { instance: String, ids: Vec<String> },
    #[error("{fact} belongs to {instance}, which has not been added")]
    NotAdded { fact: String, instance: String },
    #[error("saved group count {group} = {count} is not valid for this return")]
    InvalidSaved { group: String, count: usize },
}

/// Active instance count per concrete group path.
pub type GroupCounts = BTreeMap<String, usize>;

struct Match {
    parent: Option<usize>,
    index: usize,
    len: usize,
}

pub(crate) fn parse_index(segment: &str) -> Option<usize> {
    let canonical = segment == "0" || (!segment.starts_with('0') && !segment.is_empty());
    if canonical && segment.bytes().all(|b| b.is_ascii_digit()) {
        segment.parse().ok()
    } else {
        None
    }
}

/// Maps an instance index after removing `removed`: returns `None` for the removed entry,
/// shifts later indices down by 1, and leaves earlier indices unchanged.
pub(crate) const fn shift_instance_index(index: usize, removed: usize) -> Option<usize> {
    if index == removed {
        None
    } else if index > removed {
        Some(index - 1)
    } else {
        Some(index)
    }
}

/// Matches an owned-prefix template against an id that continues past it.
fn match_template(template: &str, id: &str) -> Option<Match> {
    let t: Vec<&str> = template.trim_end_matches('.').split('.').collect();
    let s: Vec<&str> = id.split('.').collect();
    if s.len() <= t.len() {
        return None;
    }
    let (mut parent, mut index) = (None, None);
    for (ts, is) in t.iter().zip(&s) {
        match *ts {
            "{p}" => parent = Some(parse_index(is)?),
            "{i}" => index = Some(parse_index(is)?),
            _ if ts == is => {}
            _ => return None,
        }
    }
    Some(Match {
        parent,
        index: index?,
        len: s[..t.len()].iter().map(|x| x.len() + 1).sum(),
    })
}

fn render(template: &str, parent: Option<usize>, index: Option<usize>) -> String {
    let mut out = template.to_string();
    if let Some(p) = parent {
        out = out.replace("{p}", &p.to_string());
    }
    if let Some(i) = index {
        out = out.replace("{i}", &i.to_string());
    }
    out
}

/// Reads an index pointer the way the engine's rules read it.
fn read_pointer(value: &Value) -> usize {
    let n = match value {
        Value::Integer(i) => *i,
        Value::Enum(s) | Value::Text(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    };
    usize::try_from(n).unwrap_or(0)
}

fn pointer_for(reference: &IndexReference, holder_id: &str) -> Option<String> {
    let h: Vec<&str> = reference.holder.split('.').collect();
    let s: Vec<&str> = holder_id.split('.').collect();
    let Some(star) = h.iter().position(|x| *x == "*") else {
        return Some(reference.pointer.clone());
    };
    let mut p: Vec<&str> = reference.pointer.split('.').collect();
    *p.get_mut(star)? = s.get(star)?;
    Some(p.join("."))
}

/// Rewrites ids owned by `template` under `parent` after instance `removed` goes:
/// that instance's ids are dropped and every later instance moves down by one.
fn shift_ids<V>(
    entries: BTreeMap<String, V>,
    template: &str,
    parent: Option<usize>,
    removed: usize,
) -> BTreeMap<String, V> {
    entries
        .into_iter()
        .filter_map(|(id, value)| match match_template(template, &id) {
            Some(m) if m.parent == parent => {
                let new_idx = shift_instance_index(m.index, removed)?;
                let new_id = if new_idx == m.index {
                    id
                } else {
                    format!(
                        "{}{}",
                        render(template, parent, Some(new_idx)),
                        &id[m.len..]
                    )
                };
                Some((new_id, value))
            }
            _ => Some((id, value)),
        })
        .collect()
}

/// Deletes the facts of one repeated item (a document position) and moves later ones
/// down, as when the source document at `removed` is deleted. `template` uses `{i}`.
pub fn remove_indexed_facts(facts: &mut BTreeMap<String, Value>, template: &str, removed: usize) {
    *facts = shift_ids(std::mem::take(facts), template, None, removed);
}

impl InterviewRegistry {
    fn group_def(&self, kind: &str) -> Option<&RepeatGroupDef> {
        self.groups().iter().find(|g| g.kind == kind)
    }

    fn children(&self, kind: &str) -> impl Iterator<Item = &RepeatGroupDef> {
        self.groups()
            .iter()
            .filter(move |g| g.parent.as_deref() == Some(kind))
    }

    /// Resolves a concrete group path to its definition and parent index.
    pub fn resolve_group(
        &self,
        path: &str,
    ) -> Result<(&RepeatGroupDef, Option<usize>), RepeatError> {
        let segs: Vec<&str> = path.split('.').collect();
        for def in self.groups() {
            let t: Vec<&str> = def.path.split('.').collect();
            if t.len() != segs.len() {
                continue;
            }
            let mut parent = None;
            let ok = t.iter().zip(&segs).all(|(ts, s)| {
                if *ts == "{p}" {
                    parent = parse_index(s);
                    parent.is_some()
                } else {
                    ts == s
                }
            });
            if ok {
                let parent_max = def
                    .parent
                    .as_deref()
                    .and_then(|k| self.group_def(k))
                    .map(|p| p.max);
                if parent.zip(parent_max).is_some_and(|(p, max)| p >= max) {
                    break;
                }
                return Ok((def, parent));
            }
        }
        Err(RepeatError::UnknownGroup(path.into()))
    }

    fn parent_of(&self, def: &RepeatGroupDef, parent: Option<usize>) -> Option<(String, usize)> {
        let parent_def = self.group_def(def.parent.as_deref()?)?;
        Some((parent_def.concrete_path(None), parent?))
    }

    /// Every instance whose owned prefix contains `id`, outermost first.
    fn owners(&self, id: &str) -> Vec<(&RepeatGroupDef, String, usize)> {
        let mut found: Vec<_> = self
            .groups()
            .iter()
            .flat_map(|def| {
                def.owns.iter().filter_map(move |t| {
                    let m = match_template(t, id)?;
                    (m.index < def.max).then(|| (def, def.concrete_path(m.parent), m.index))
                })
            })
            .collect();
        found.sort_by_key(|(def, _, _)| def.parent.is_some());
        found.dedup_by(|a, b| a.1 == b.1 && a.2 == b.2);
        found
    }

    /// Holder facts (such as a 1099-NEC's box 1) that select `index` of a root group.
    pub fn references_to(&self, def: &RepeatGroupDef, index: usize, graph: &Graph) -> Vec<String> {
        let mut ids = Vec::new();
        for reference in &def.references {
            for (id, value) in graph.values() {
                if value.is_absent() || !t4a_graph::matches_pattern(&reference.holder, id) {
                    continue;
                }
                let target = pointer_for(reference, id)
                    .map_or(0, |pointer| read_pointer(graph.get_value(&pointer)));
                if target == index {
                    ids.push(id.clone());
                }
            }
        }
        ids
    }

    /// Active instance counts: the larger of the saved count and what the return's facts
    /// imply. A save written before groups existed therefore keeps every answered
    /// instance, and a document assigned to a business keeps that business listed.
    pub fn active_groups(&self, stored: &GroupCounts, graph: &Graph) -> GroupCounts {
        let mut counts = GroupCounts::new();
        let mut bump = |path: String, index: usize| {
            let n = counts.entry(path).or_insert(0);
            *n = (*n).max(index + 1);
        };
        for (id, value) in graph.values() {
            if value.is_absent() || graph.derived_defs().contains_key(id) {
                continue;
            }
            for (_, path, index) in self.owners(id) {
                bump(path, index);
            }
        }
        for def in self.groups().iter().filter(|d| d.parent.is_none()) {
            for reference in &def.references {
                for (id, value) in graph.values() {
                    if value.is_absent() || !t4a_graph::matches_pattern(&reference.holder, id) {
                        continue;
                    }
                    let target = pointer_for(reference, id)
                        .map_or(0, |pointer| read_pointer(graph.get_value(&pointer)));
                    if target < def.max {
                        bump(def.concrete_path(None), target);
                    }
                }
            }
        }
        for (path, &count) in stored {
            if let Ok((def, _)) = self.resolve_group(path) {
                if count > 0 {
                    bump(path.clone(), count.min(def.max) - 1);
                }
            }
        }
        // A nested count without its parent instance is not active.
        let inactive: Vec<String> = counts
            .keys()
            .filter(|path| {
                !self.resolve_group(path).is_ok_and(|(def, parent)| {
                    self.parent_of(def, parent)
                        .is_none_or(|(pp, p)| counts.get(&pp).copied().unwrap_or(0) > p)
                })
            })
            .cloned()
            .collect();
        for path in inactive {
            counts.remove(&path);
        }
        counts
    }

    /// Refuses a value for an instance that has not been added. Clearing is always allowed.
    pub fn check_fact_active(&self, id: &str, counts: &GroupCounts) -> Result<(), RepeatError> {
        for (def, path, index) in self.owners(id) {
            if !def.allow_direct_set && counts.get(&path).copied().unwrap_or(0) <= index {
                return Err(RepeatError::NotAdded {
                    fact: id.into(),
                    instance: format!("{path}.{index}"),
                });
            }
        }
        Ok(())
    }

    /// Paths of the instances `id` belongs to, for persisting their counts.
    pub fn owning_instances(&self, id: &str) -> Vec<(String, usize)> {
        self.owners(id)
            .into_iter()
            .map(|(_, path, index)| (path, index))
            .collect()
    }

    /// Validates saved counts: known group paths within the engine's limits.
    pub fn validate_stored(&self, stored: &GroupCounts) -> Result<(), RepeatError> {
        for (path, &count) in stored {
            let invalid = || RepeatError::InvalidSaved {
                group: path.clone(),
                count,
            };
            let (def, _) = self.resolve_group(path).map_err(|_| invalid())?;
            if count > def.max {
                return Err(invalid());
            }
        }
        Ok(())
    }

    /// Adds one empty instance at the end of `path` and returns its index.
    pub fn add_instance(
        &self,
        path: &str,
        stored: &mut GroupCounts,
        graph: &Graph,
    ) -> Result<usize, RepeatError> {
        let (def, parent) = self.resolve_group(path)?;
        let counts = self.active_groups(stored, graph);
        if let Some((parent_path, p)) = self.parent_of(def, parent) {
            if counts.get(&parent_path).copied().unwrap_or(0) <= p {
                return Err(RepeatError::ParentInactive {
                    group: path.into(),
                    parent: format!("{parent_path}.{p}"),
                });
            }
            // Persist the parent too, so it cannot vanish while its child exists.
            stored.insert(parent_path.clone(), counts[&parent_path]);
        }
        let count = counts.get(path).copied().unwrap_or(0);
        if count >= def.max {
            return Err(RepeatError::Limit {
                group: path.into(),
                label: def.label.to_lowercase(),
                max: def.max,
            });
        }
        stored.insert(path.into(), count + 1);
        Ok(count)
    }

    /// Removes instance `index` of `path` with every fact and nested count it owns, then
    /// renumbers later instances and the pointers that select them.
    pub fn remove_instance(
        &self,
        path: &str,
        index: usize,
        facts: &mut BTreeMap<String, Value>,
        stored: &mut GroupCounts,
        graph: &Graph,
    ) -> Result<(), RepeatError> {
        let (def, parent) = self.resolve_group(path)?;
        let counts = self.active_groups(stored, graph);
        let count = counts.get(path).copied().unwrap_or(0);
        if index >= count {
            return Err(RepeatError::NoInstance {
                group: path.into(),
                index,
            });
        }
        let blocked = self.references_to(def, index, graph);
        if !blocked.is_empty() {
            return Err(RepeatError::Referenced {
                instance: format!("{path}.{index}"),
                ids: blocked,
            });
        }
        // Nested counts are implied by the facts as well; keep the survivors' counts
        // explicit before renumbering so an empty vehicle still follows its business.
        stored.extend(
            counts.into_iter().filter(|(k, _)| {
                k != path && def.owns.iter().any(|t| match_template(t, k).is_some())
            }),
        );
        for template in &def.owns {
            *facts = shift_ids(std::mem::take(facts), template, parent, index);
            *stored = shift_ids(std::mem::take(stored), template, parent, index);
        }
        for reference in &def.references {
            for (id, value) in facts.iter_mut() {
                if !t4a_graph::matches_pattern(&reference.pointer, id) {
                    continue;
                }
                let target = read_pointer(value);
                if target > index && target < def.max {
                    *value = Value::Integer(i64::try_from(target - 1).unwrap_or(0));
                }
            }
        }
        if count > 1 {
            stored.insert(path.into(), count - 1);
        } else {
            stored.remove(path);
        }
        Ok(())
    }

    /// Group views for `section`, holding each active instance's relevant questions.
    pub(crate) fn group_views(
        &self,
        section: &str,
        counts: &GroupCounts,
        questions: &mut BTreeMap<(String, usize), Vec<Question>>,
        graph: &Graph,
    ) -> Vec<RepeatGroup> {
        self.groups()
            .iter()
            .filter(|d| d.parent.is_none() && d.section == section)
            .map(|def| self.group_view(def, None, counts, questions, graph))
            .collect()
    }

    fn group_view(
        &self,
        def: &RepeatGroupDef,
        parent: Option<usize>,
        counts: &GroupCounts,
        questions: &mut BTreeMap<(String, usize), Vec<Question>>,
        graph: &Graph,
    ) -> RepeatGroup {
        let path = def.concrete_path(parent);
        let count = counts.get(&path).copied().unwrap_or(0);
        let instances = (0..count)
            .map(|index| {
                let blocked_by = self.references_to(def, index, graph);
                RepeatInstance {
                    index,
                    id: format!("{path}.{index}"),
                    title: format!("{} {}", def.label, index + 1),
                    questions: questions.remove(&(path.clone(), index)).unwrap_or_default(),
                    groups: self
                        .children(&def.kind)
                        .map(|child| self.group_view(child, Some(index), counts, questions, graph))
                        .collect(),
                    removable: blocked_by.is_empty(),
                    blocked_by,
                }
            })
            .collect();
        RepeatGroup {
            group: path,
            kind: def.kind.clone(),
            label: def.label.clone(),
            help: def.help.clone(),
            citation: def.citation.clone(),
            count,
            max: def.max,
            can_add: count < def.max,
            instances,
        }
    }

    /// The innermost active instance a question belongs to, `None` for an ordinary
    /// question, or `Err` when any owning instance is inactive (the question is hidden).
    pub(crate) fn question_instance(
        &self,
        fact: &str,
        counts: &GroupCounts,
    ) -> Result<Option<(String, usize)>, ()> {
        let owners = self.owners(fact);
        if owners
            .iter()
            .any(|(_, path, index)| counts.get(path).copied().unwrap_or(0) <= *index)
        {
            return Err(());
        }
        Ok(owners.last().map(|(_, path, index)| (path.clone(), *index)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_match_canonical_indexes_only() {
        let m = match_template("us.schc.{p}.vehicle.{i}.", "us.schc.2.vehicle.0.miles").unwrap();
        assert_eq!((m.parent, m.index), (Some(2), 0));
        assert_eq!(&"us.schc.2.vehicle.0.miles"[m.len..], "miles");
        assert!(match_template("us.schc.{i}.", "us.schc.01.l1").is_none());
        assert!(match_template("us.schc.{i}.", "us.schc.l31").is_none());
        assert!(match_template("us.schc.{i}.", "us.schc.1").is_none());
    }

    #[test]
    fn shifting_drops_the_removed_instance_and_renumbers_later_ones() {
        let facts: BTreeMap<String, i32> = [
            ("us.schc.0.a", 0),
            ("us.schc.1.a", 1),
            ("us.schc.2.a", 2),
            ("us.schc.10.a", 10),
            ("us.schcx.2.a", 99),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let shifted = shift_ids(facts, "us.schc.{i}.", None, 1);
        let keys: Vec<_> = shifted.iter().map(|(k, v)| format!("{k}={v}")).collect();
        assert_eq!(
            keys,
            [
                "us.schc.0.a=0",
                "us.schc.1.a=2",
                "us.schc.9.a=10",
                "us.schcx.2.a=99"
            ]
        );
    }
}
