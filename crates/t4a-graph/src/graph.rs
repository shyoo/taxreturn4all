//! The core Fact Graph engine.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::ops::Bound;
use std::sync::Arc;

use crate::context::EvalContext;
use crate::diagnostic::{Diagnostic, Explanation, ExplanationInput};
use crate::node::{DerivedNodeDef, RuleFn, matches_pattern, pattern_literal_prefix};
use crate::value::Value;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    #[error("cycle detected in fact graph: {0}")]
    CycleDetected(String),
    #[error("node {0:?} is already registered")]
    AlreadyRegistered(String),
}

#[derive(Clone)]
struct TopoNode {
    id: String,
    compute: RuleFn,
    exact_deps: Vec<String>,
    wildcard_deps: Vec<String>,
    dependents: Vec<usize>,
    reads_self: bool,
}

#[derive(Clone, Default)]
struct GraphTopology {
    base_labels: BTreeMap<String, String>,
    derived_defs: BTreeMap<String, DerivedNodeDef>,
    topo_order: Vec<String>,
    topo_index: HashMap<String, usize>,
    reverse: BTreeMap<String, BTreeSet<String>>,
    wildcard_reverse: BTreeMap<String, Vec<String>>,
    topo_nodes: Vec<TopoNode>,
    reverse_idx: HashMap<String, Vec<usize>>,
}

/// A fact-graph engine that manages inputs, derived formulas, dependency tracking,
/// incremental recompute, and explanation traces.
#[derive(Clone)]
pub struct Graph {
    values: BTreeMap<String, Value>,
    extra_labels: BTreeMap<String, String>,
    topology: Arc<GraphTopology>,
    extra_reverse: HashMap<String, Vec<usize>>,
    explicit_derived_overrides: HashSet<String>,
    diagnostics: BTreeMap<String, Vec<Diagnostic>>,
    registering_batch: bool,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    pub fn new() -> Self {
        Self {
            values: BTreeMap::new(),
            extra_labels: BTreeMap::new(),
            topology: Arc::new(GraphTopology::default()),
            extra_reverse: HashMap::new(),
            explicit_derived_overrides: HashSet::new(),
            diagnostics: BTreeMap::new(),
            registering_batch: false,
        }
    }

    /// Registers a known input fact.
    pub fn register_input(&mut self, id: impl Into<String>, label: impl Into<String>) {
        let id_str = id.into();
        let label_str = label.into();
        if self.registering_batch
            || (Arc::strong_count(&self.topology) == 1 && self.extra_labels.is_empty())
        {
            if self.topology.base_labels.get(&id_str) != Some(&label_str) {
                Arc::make_mut(&mut self.topology)
                    .base_labels
                    .insert(id_str.clone(), label_str);
            }
        } else if self.extra_labels.get(&id_str) != Some(&label_str)
            && (self.extra_labels.contains_key(&id_str)
                || self.topology.base_labels.get(&id_str) != Some(&label_str))
        {
            self.extra_labels.insert(id_str.clone(), label_str);
        }
        self.values.entry(id_str).or_insert(Value::Absent);
    }

    /// Registers a derived node definition with its rule function and dependencies.
    /// Re-evaluates topological order and checks for dependency cycles.
    pub fn register_derived(&mut self, def: DerivedNodeDef) -> Result<(), GraphError> {
        let id = def.id.clone();
        self.extra_labels.remove(&id);
        let topo = Arc::make_mut(&mut self.topology);
        topo.base_labels.insert(id.clone(), def.label.clone());
        self.values.entry(id.clone()).or_insert(Value::Absent);
        topo.derived_defs.insert(id, def);
        if !self.registering_batch {
            self.rebuild_topo_order()?;
        }
        Ok(())
    }

    /// Installs a form family, checking cross-form cycles and rebuilding indexes once.
    /// The caller must not evaluate the graph within this closure.
    pub fn register_batch(
        &mut self,
        install: impl FnOnce(&mut Self) -> Result<(), GraphError>,
    ) -> Result<(), GraphError> {
        let outer = self.registering_batch;
        self.registering_batch = true;
        let result = install(self);
        self.registering_batch = outer;
        result?;
        if !outer {
            self.rebuild_topo_order()?;
        }
        Ok(())
    }

    /// Rebuilds topological order and performs cycle detection.
    pub fn rebuild_topo_order(&mut self) -> Result<(), GraphError> {
        self.extra_reverse.clear();
        let topo = Arc::make_mut(&mut self.topology);
        let node_ids: Vec<&str> = topo.derived_defs.keys().map(String::as_str).collect();

        // Build adjacency list: A -> B means A depends on B (B must be evaluated before A)
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for &id in &node_ids {
            adj.insert(id, Vec::new());
        }

        let mut wildcard_derived_cache: HashMap<&str, Vec<&str>> = HashMap::new();
        for (id, def) in &topo.derived_defs {
            let mut deps = Vec::new();
            for dep in &def.dependencies {
                if dep.contains('*') {
                    // Check which derived nodes match the pattern (cached per unique wildcard)
                    let matches = wildcard_derived_cache
                        .entry(dep.as_str())
                        .or_insert_with(|| {
                            let prefix = pattern_literal_prefix(dep);
                            if prefix.is_empty() {
                                topo.derived_defs
                                    .keys()
                                    .map(String::as_str)
                                    .filter(|other_id| matches_pattern(dep, other_id))
                                    .collect()
                            } else {
                                topo.derived_defs
                                    .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                                    .map(|(k, _)| k.as_str())
                                    .take_while(|other_id| other_id.starts_with(prefix))
                                    .filter(|other_id| matches_pattern(dep, other_id))
                                    .collect()
                            }
                        });
                    for &other_id in matches.iter() {
                        if other_id != id.as_str() {
                            deps.push(other_id);
                        }
                    }
                } else if topo.derived_defs.contains_key(dep) && dep != id {
                    deps.push(dep.as_str());
                }
            }
            adj.insert(id.as_str(), deps);
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Mark {
            Visiting,
            Visited,
        }

        let mut marks: HashMap<&str, Mark> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        let mut path: Vec<&str> = Vec::new();

        fn dfs<'a>(
            u: &'a str,
            adj: &HashMap<&'a str, Vec<&'a str>>,
            marks: &mut HashMap<&'a str, Mark>,
            path: &mut Vec<&'a str>,
            order: &mut Vec<String>,
        ) -> Result<(), GraphError> {
            match marks.get(u) {
                Some(Mark::Visiting) => {
                    let mut cycle_str = String::new();
                    let start_idx = path.iter().position(|&x| x == u).unwrap_or(0);
                    for node in &path[start_idx..] {
                        cycle_str.push_str(node);
                        cycle_str.push_str(" -> ");
                    }
                    cycle_str.push_str(u);
                    return Err(GraphError::CycleDetected(cycle_str));
                }
                Some(Mark::Visited) => return Ok(()),
                None => {}
            }

            marks.insert(u, Mark::Visiting);
            path.push(u);

            if let Some(deps) = adj.get(u) {
                for &v in deps {
                    dfs(v, adj, marks, path, order)?;
                }
            }

            path.pop();
            marks.insert(u, Mark::Visited);
            order.push(u.to_string());
            Ok(())
        }

        for &id in &node_ids {
            if !marks.contains_key(id) {
                dfs(id, &adj, &mut marks, &mut path, &mut order)?;
            }
        }

        topo.topo_order = order;
        topo.topo_index.clear();
        topo.topo_index.reserve(topo.topo_order.len());
        for (idx, id) in topo.topo_order.iter().enumerate() {
            topo.topo_index.insert(id.clone(), idx);
        }
        topo.reverse.clear();
        topo.wildcard_reverse.clear();
        let mut wildcard_sets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (id, def) in &topo.derived_defs {
            for dep in &def.dependencies {
                if dep.contains('*') {
                    wildcard_sets
                        .entry(dep.clone())
                        .or_default()
                        .insert(id.clone());
                } else {
                    topo.reverse
                        .entry(dep.clone())
                        .or_default()
                        .insert(id.clone());
                }
            }
        }
        topo.wildcard_reverse = wildcard_sets
            .into_iter()
            .map(|(pat, deps)| (pat, deps.into_iter().collect()))
            .collect();
        let known: BTreeSet<String> = self
            .values
            .keys()
            .chain(topo.reverse.keys())
            .cloned()
            .collect();
        for id in self.values.keys() {
            topo.reverse.entry(id.clone()).or_default();
        }
        for (pattern, dependents) in &topo.wildcard_reverse {
            let prefix = pattern_literal_prefix(pattern);
            if prefix.is_empty() {
                for id in &known {
                    if matches_pattern(pattern, id) {
                        topo.reverse
                            .entry(id.clone())
                            .or_default()
                            .extend(dependents.iter().cloned());
                    }
                }
            } else {
                for id in known
                    .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                    .take_while(|id| id.starts_with(prefix))
                {
                    if matches_pattern(pattern, id) {
                        topo.reverse
                            .entry(id.clone())
                            .or_default()
                            .extend(dependents.iter().cloned());
                    }
                }
            }
        }

        topo.reverse_idx.clear();
        topo.reverse_idx.reserve(topo.reverse.len());
        for (src, deps) in &topo.reverse {
            if deps.is_empty() {
                continue;
            }
            let mut idxs: Vec<usize> = deps
                .iter()
                .filter_map(|dep| topo.topo_index.get(dep).copied())
                .collect();
            if !idxs.is_empty() {
                idxs.sort_unstable();
                idxs.dedup();
                topo.reverse_idx.insert(src.clone(), idxs);
            }
        }

        topo.topo_nodes.clear();
        topo.topo_nodes.reserve(topo.topo_order.len());
        for id in &topo.topo_order {
            let def = &topo.derived_defs[id];
            let mut exact_deps = Vec::new();
            let mut wildcard_deps = Vec::new();
            for dep in &def.dependencies {
                if dep.contains('*') {
                    wildcard_deps.push(dep.clone());
                } else {
                    exact_deps.push(dep.clone());
                }
            }
            exact_deps.sort();
            exact_deps.dedup();
            wildcard_deps.sort();
            wildcard_deps.dedup();
            let dependents = topo.reverse_idx.get(id).cloned().unwrap_or_default();
            let reads_self = def.dependencies.iter().any(|d| d == id);
            topo.topo_nodes.push(TopoNode {
                id: id.clone(),
                compute: Arc::clone(&def.compute),
                exact_deps,
                wildcard_deps,
                dependents,
                reads_self,
            });
        }
        Ok(())
    }

    /// Inserts an input value without propagating downstream derived nodes yet.
    /// Intended for batch loading immediately followed by [`Graph::recompute_all`].
    /// Returns `true` if the stored value changed.
    pub fn set_input_deferred(&mut self, id: impl Into<String>, val: Value) -> bool {
        let id_str = id.into();
        if self.topology.derived_defs.contains_key(&id_str) {
            if val.is_absent() {
                self.explicit_derived_overrides.remove(&id_str);
            } else {
                self.explicit_derived_overrides.insert(id_str.clone());
            }
        }
        if self.values.get(&id_str) == Some(&val) {
            return false;
        }
        self.values.insert(id_str, val);
        true
    }

    fn ensure_reverse_index(&mut self, id_str: &str) {
        if !self.topology.reverse.contains_key(id_str) && !self.extra_reverse.contains_key(id_str) {
            let mut dep_idxs = Vec::new();
            for (pattern, deps) in &self.topology.wildcard_reverse {
                if matches_pattern(pattern, id_str) {
                    for dep in deps {
                        if let Some(&idx) = self.topology.topo_index.get(dep) {
                            dep_idxs.push(idx);
                        }
                    }
                }
            }
            dep_idxs.sort_unstable();
            dep_idxs.dedup();
            self.extra_reverse.insert(id_str.to_string(), dep_idxs);
        }
    }

    /// Clears or removes an input value without propagating downstream derived nodes yet.
    /// Intended for batch updates immediately followed by [`Graph::propagate_inputs`].
    /// Returns `true` if a base input changed to `Absent` or a dynamic input was removed.
    pub fn remove_input_deferred(&mut self, id: &str) -> bool {
        self.explicit_derived_overrides.remove(id);
        if self.topology.base_labels.contains_key(id) {
            let changed = self.values.get(id).is_some_and(|v| *v != Value::Absent);
            if changed {
                self.values.insert(id.to_string(), Value::Absent);
            }
            changed
        } else {
            self.extra_labels.remove(id);
            self.values.remove(id).is_some()
        }
    }

    /// Sets the value of a node and incrementally recomputes downstream nodes.
    /// Returns the list of line/fact IDs whose values changed.
    pub fn set_value(&mut self, id: impl Into<String>, val: Value) -> Vec<String> {
        let id_str = id.into();
        if self.topology.derived_defs.contains_key(&id_str) {
            if val.is_absent() {
                self.explicit_derived_overrides.remove(&id_str);
            } else {
                self.explicit_derived_overrides.insert(id_str.clone());
            }
        }
        let old_val = self.values.get(&id_str);
        if old_val == Some(&val) {
            return Vec::new();
        }

        self.values.insert(id_str.clone(), val);
        let mut changed = vec![id_str.clone()];

        self.ensure_reverse_index(&id_str);
        self.propagate_recompute(&id_str, &mut changed);
        changed
    }

    /// Incrementally propagates downstream derived nodes after batch input mutations.
    /// Returns `sources` followed by every derived node ID whose value changed.
    pub fn propagate_inputs(&mut self, sources: &[String]) -> Vec<String> {
        if sources.is_empty() {
            return Vec::new();
        }
        for src in sources {
            self.ensure_reverse_index(src);
        }
        let mut changed = sources.to_vec();
        let refs: Vec<&str> = sources.iter().map(String::as_str).collect();
        self.propagate_sources(&refs, &mut changed);
        changed
    }

    /// Recomputes all derived nodes in topological order.
    /// Returns the list of line/fact IDs whose values changed.
    pub fn recompute_all(&mut self) -> Vec<String> {
        let topology = Arc::clone(&self.topology);
        let mut changed = Vec::new();
        for node in &topology.topo_nodes {
            let mask_self = node.reads_self && !self.explicit_derived_overrides.contains(&node.id);
            let ctx = EvalContext::for_topo_node(
                &self.values,
                &node.id,
                &node.exact_deps,
                &node.wildcard_deps,
                mask_self,
            );
            let new_val = (node.compute)(&ctx);
            let diags = ctx.take_diagnostics();

            if diags.is_empty() {
                if !self.diagnostics.is_empty() {
                    self.diagnostics.remove(&node.id);
                }
            } else {
                self.diagnostics.insert(node.id.clone(), diags);
            }

            let value_changed = if let Some(slot) = self.values.get_mut(&node.id) {
                if *slot != new_val {
                    *slot = new_val;
                    true
                } else {
                    false
                }
            } else {
                self.values.insert(node.id.clone(), new_val);
                true
            };
            if value_changed {
                changed.push(node.id.clone());
            }
        }
        changed
    }

    fn propagate_recompute(&mut self, initial_source: &str, changed: &mut Vec<String>) {
        self.propagate_sources(&[initial_source], changed);
    }

    fn propagate_sources(&mut self, sources: &[&str], changed: &mut Vec<String>) {
        let topology = Arc::clone(&self.topology);
        if topology.topo_nodes.is_empty() {
            return;
        }
        let mut in_queue = vec![false; topology.topo_nodes.len()];
        let mut heap: BinaryHeap<Reverse<usize>> = BinaryHeap::new();
        for &source in sources {
            let idxs = if let Some(idxs) = topology.reverse_idx.get(source) {
                idxs
            } else if let Some(idxs) = self.extra_reverse.get(source) {
                idxs
            } else {
                continue;
            };
            for &idx in idxs {
                if !in_queue[idx] {
                    in_queue[idx] = true;
                    heap.push(Reverse(idx));
                }
            }
        }
        if heap.is_empty() {
            return;
        }

        // Evaluate only reachable dirty nodes in strict ascending topological order
        while let Some(Reverse(idx)) = heap.pop() {
            let node = &topology.topo_nodes[idx];
            let mask_self = node.reads_self && !self.explicit_derived_overrides.contains(&node.id);

            let ctx = EvalContext::for_topo_node(
                &self.values,
                &node.id,
                &node.exact_deps,
                &node.wildcard_deps,
                mask_self,
            );
            let new_val = (node.compute)(&ctx);
            let diags = ctx.take_diagnostics();

            if diags.is_empty() {
                if !self.diagnostics.is_empty() {
                    self.diagnostics.remove(&node.id);
                }
            } else {
                self.diagnostics.insert(node.id.clone(), diags);
            }

            let value_changed = if let Some(slot) = self.values.get_mut(&node.id) {
                if *slot != new_val {
                    *slot = new_val;
                    true
                } else {
                    false
                }
            } else {
                self.values.insert(node.id.clone(), new_val);
                true
            };
            if value_changed {
                changed.push(node.id.clone());

                for &dep_idx in &node.dependents {
                    if !in_queue[dep_idx] {
                        in_queue[dep_idx] = true;
                        heap.push(Reverse(dep_idx));
                    }
                }
            }
        }
    }

    /// Returns the value of a node, or `&Value::Absent` if unset.
    pub fn get_value(&self, id: &str) -> &Value {
        self.values.get(id).unwrap_or(&Value::Absent)
    }

    /// Returns all values in the graph.
    pub fn values(&self) -> &BTreeMap<String, Value> {
        &self.values
    }

    /// Returns all registered derived node definitions.
    pub fn derived_defs(&self) -> &BTreeMap<String, DerivedNodeDef> {
        &self.topology.derived_defs
    }

    /// Whether any rule declares `id` as a dependency, directly or through a pattern.
    /// A supplied fact that nothing reads cannot change the return, which almost always
    /// means its id is misspelled.
    pub fn reads(&self, id: &str) -> bool {
        if !self.registering_batch {
            if self
                .topology
                .reverse
                .get(id)
                .is_some_and(|deps| !deps.is_empty())
            {
                return true;
            }
            return self
                .topology
                .wildcard_reverse
                .keys()
                .any(|pattern| matches_pattern(pattern, id));
        }
        self.topology
            .derived_defs
            .values()
            .any(|def| def.dependencies.iter().any(|dep| matches_pattern(dep, id)))
    }

    /// Returns the label of a node if known.
    pub fn get_label(&self, id: &str) -> Option<&str> {
        self.extra_labels
            .get(id)
            .or_else(|| self.topology.base_labels.get(id))
            .map(String::as_str)
    }

    /// Returns all diagnostics currently emitted across the graph.
    pub fn get_diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics.values().flatten().cloned().collect()
    }

    /// Current diagnostics paired with the id of the derived node whose last evaluation
    /// emitted them. A diagnostic's `ids` name the facts to fix, which several rules can
    /// share; the emitting node says which rule raised it.
    pub fn diagnostics_by_node(&self) -> impl Iterator<Item = (&str, &Diagnostic)> {
        self.diagnostics
            .iter()
            .flat_map(|(node, diags)| diags.iter().map(move |d| (node.as_str(), d)))
    }

    /// Produces an explanation trace for a node.
    pub fn explain(&self, id: &str) -> Option<Explanation> {
        let label = self.get_label(id)?.to_string();
        let val = self.values.get(id)?;
        let value_str = val.to_display_string();

        if let Some(def) = self.topology.derived_defs.get(id) {
            let mut inputs = Vec::new();
            for dep in &def.dependencies {
                if dep.contains('*') {
                    let prefix = pattern_literal_prefix(dep);
                    let mut push_if_matched = |(matched_id, matched_val): (&String, &Value)| {
                        if !matched_val.is_absent() && matches_pattern(dep, matched_id) {
                            inputs.push(ExplanationInput {
                                id: matched_id.clone(),
                                label: self
                                    .get_label(matched_id)
                                    .map(str::to_string)
                                    .unwrap_or_else(|| matched_id.clone()),
                                value: matched_val.to_display_string(),
                            });
                        }
                    };
                    if prefix.is_empty() {
                        for entry in &self.values {
                            push_if_matched(entry);
                        }
                    } else {
                        for entry in self
                            .values
                            .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                            .take_while(|(k, _)| k.starts_with(prefix))
                        {
                            push_if_matched(entry);
                        }
                    }
                } else if let Some(dep_val) = self.values.get(dep) {
                    inputs.push(ExplanationInput {
                        id: dep.clone(),
                        label: self
                            .get_label(dep)
                            .map(str::to_string)
                            .unwrap_or_else(|| dep.clone()),
                        value: dep_val.to_display_string(),
                    });
                }
            }

            Some(Explanation {
                id: id.to_string(),
                label,
                value: value_str,
                formula: def.formula.clone(),
                inputs,
                citations: def.citations.clone(),
            })
        } else {
            // Input fact explanation
            Some(Explanation {
                id: id.to_string(),
                label,
                value: value_str,
                formula: "Taxpayer input".to_string(),
                inputs: Vec::new(),
                citations: Vec::new(),
            })
        }
    }
}
