//! The core Fact Graph engine.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::ops::Bound;
use std::sync::Arc;

/// Fast, non-cryptographic FxHash-style hasher for internal graph ID lookups.
/// Uses zero `unsafe` and zero external dependencies.
#[derive(Default)]
struct FastHasher {
    state: u64,
}

impl FastHasher {
    const K: u64 = 0x517c_c1b7_2722_0a95;

    #[inline]
    fn add_word(&mut self, word: u64) {
        self.state = (self.state.rotate_left(5) ^ word).wrapping_mul(Self::K);
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.state
    }

    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let mut chunk = [0u8; 8];
            chunk.copy_from_slice(&bytes[..8]);
            self.add_word(u64::from_ne_bytes(chunk));
            bytes = &bytes[8..];
        }
        if bytes.len() >= 4 {
            let mut chunk = [0u8; 4];
            chunk.copy_from_slice(&bytes[..4]);
            self.add_word(u64::from(u32::from_ne_bytes(chunk)));
            bytes = &bytes[4..];
        }
        if bytes.len() >= 2 {
            let mut chunk = [0u8; 2];
            chunk.copy_from_slice(&bytes[..2]);
            self.add_word(u64::from(u16::from_ne_bytes(chunk)));
            bytes = &bytes[2..];
        }
        if let Some(&b) = bytes.first() {
            self.add_word(u64::from(b));
        }
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add_word(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add_word(i as u64);
    }
}

#[derive(Clone, Default)]
struct FastBuildHasher;

impl BuildHasher for FastBuildHasher {
    type Hasher = FastHasher;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        FastHasher::default()
    }
}

type FastMap<K, V> = HashMap<K, V, FastBuildHasher>;
type FastSet<K> = HashSet<K, FastBuildHasher>;

use crate::context::EvalContext;
use crate::diagnostic::{Diagnostic, Explanation, ExplanationInput};
use crate::node::{DerivedNodeDef, RuleFn, matches_pattern, pattern_literal_prefix};
use crate::value::Value;

/// Reusable caller-owned scratch buffers for allocation-free dense topological sort.
pub(crate) struct TopoScratch<'a> {
    pub(crate) marks: &'a mut [u8],
    pub(crate) order: &'a mut [usize],
    pub(crate) path: &'a mut [usize],
    pub(crate) stack: &'a mut [(usize, usize)],
    pub(crate) cycle: &'a mut [usize],
}

/// Allocation-free iterative topological sort over dense node indices `0..node_count`.
/// Returns `Ok(order_len)` when acyclic, or `Err(cycle_len)` writing the cycle (ending
/// with the repeated entry node) into `scratch.cycle[..cycle_len]`.
pub(crate) fn topo_sort_dense_buf<A: AsRef<[usize]>>(
    node_count: usize,
    adj: &[A],
    scratch: &mut TopoScratch<'_>,
) -> Result<usize, usize> {
    scratch.marks[..node_count].fill(0);
    let mut order_len = 0usize;
    let mut path_len = 0usize;
    let mut stack_len = 0usize;
    let mut next_root = 0usize;
    let mut cycle_node: Option<usize> = None;

    while stack_len > 0 || next_root < node_count {
        if stack_len == 0 {
            let r = next_root;
            next_root += 1;
            if scratch.marks[r] != 0 {
                continue;
            }
            scratch.marks[r] = 1;
            scratch.path[path_len] = r;
            path_len += 1;
            scratch.stack[stack_len] = (r, 0);
            stack_len += 1;
            continue;
        }
        let top = stack_len - 1;
        let (u, next_i) = scratch.stack[top];
        let neighbors = adj[u].as_ref();
        if next_i < neighbors.len() {
            let v = neighbors[next_i];
            scratch.stack[top].1 = next_i + 1;
            match scratch.marks[v] {
                1 => {
                    cycle_node = Some(v);
                    break;
                }
                2 => {}
                _ => {
                    scratch.marks[v] = 1;
                    scratch.path[path_len] = v;
                    path_len += 1;
                    scratch.stack[stack_len] = (v, 0);
                    stack_len += 1;
                }
            }
        } else {
            stack_len -= 1;
            path_len -= 1;
            scratch.marks[u] = 2;
            scratch.order[order_len] = u;
            order_len += 1;
        }
    }

    if let Some(v) = cycle_node {
        let mut start_idx = 0usize;
        for (i, &node) in scratch.path.iter().take(node_count).enumerate() {
            if i >= path_len {
                break;
            }
            if node == v {
                start_idx = i;
                break;
            }
        }
        let seg_len = path_len - start_idx;
        for (k, dst) in scratch.cycle.iter_mut().take(node_count).enumerate() {
            if k >= seg_len {
                break;
            }
            *dst = scratch.path[start_idx + k];
        }
        scratch.cycle[seg_len] = v;
        return Err(seg_len + 1);
    }
    Ok(order_len)
}

/// Iterative topological sort over dense node indices `0..node_count`.
/// Returns `Ok(postorder)` when acyclic, or `Err(cycle)` ending with the repeated entry node.
pub(crate) fn topo_sort_dense(
    node_count: usize,
    adj: &[Vec<usize>],
) -> Result<Vec<usize>, Vec<usize>> {
    let mut marks = vec![0u8; node_count];
    let mut order = vec![0usize; node_count];
    let mut path = vec![0usize; node_count];
    let mut stack = vec![(0usize, 0usize); node_count];
    let mut cycle = vec![0usize; node_count + 1];
    let mut scratch = TopoScratch {
        marks: &mut marks,
        order: &mut order,
        path: &mut path,
        stack: &mut stack,
        cycle: &mut cycle,
    };
    match topo_sort_dense_buf(node_count, adj, &mut scratch) {
        Ok(len) => {
            order.truncate(len);
            Ok(order)
        }
        Err(len) => {
            cycle.truncate(len);
            Err(cycle)
        }
    }
}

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
    /// `(pattern, literal_prefix)`
    wildcard_deps: Vec<(String, String)>,
    dependents: Vec<usize>,
    reads_self: bool,
}

#[derive(Clone, Default)]
struct GraphTopology {
    base_labels: BTreeMap<String, String>,
    derived_defs: BTreeMap<String, DerivedNodeDef>,
    /// `(pattern, literal_prefix, dependent_topo_indices)`
    wildcard_reverse: Vec<(String, String, Vec<usize>)>,
    topo_nodes: Vec<TopoNode>,
    reverse_idx: FastMap<String, Vec<usize>>,
}

/// A fact-graph engine that manages inputs, derived formulas, dependency tracking,
/// incremental recompute, and explanation traces.
#[derive(Clone)]
pub struct Graph {
    values: BTreeMap<String, Value>,
    extra_labels: BTreeMap<String, String>,
    topology: Arc<GraphTopology>,
    extra_reverse: FastMap<String, Vec<usize>>,
    explicit_derived_overrides: FastSet<String>,
    diagnostics: BTreeMap<String, Vec<Diagnostic>>,
    registering_batch: bool,
    evaluated: bool,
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
            extra_reverse: FastMap::default(),
            explicit_derived_overrides: FastSet::default(),
            diagnostics: BTreeMap::new(),
            registering_batch: false,
            evaluated: false,
        }
    }

    /// Returns `true` if `recompute_all` has completed since the last derived-node change.
    pub fn is_evaluated(&self) -> bool {
        self.evaluated
    }

    fn topology_mut(topology: &mut Arc<GraphTopology>) -> &mut GraphTopology {
        #[cfg(kani)]
        {
            // Avoid pulling recursive `BTreeMap::clone::clone_subtree` into `Arc::make_mut`
            // under CBMC; Kani harnesses always mutate uniquely-owned graphs.
            Arc::get_mut(topology).expect("Kani graph harnesses mutate uniquely-owned topologies")
        }
        #[cfg(not(kani))]
        {
            Arc::make_mut(topology)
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
                Self::topology_mut(&mut self.topology)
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
        let topo = Self::topology_mut(&mut self.topology);
        topo.base_labels.insert(id.clone(), def.label.clone());
        self.values.entry(id.clone()).or_insert(Value::Absent);
        topo.derived_defs.insert(id, def);
        self.evaluated = false;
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
        self.evaluated = false;
        let topo = Self::topology_mut(&mut self.topology);
        let node_ids: Vec<&str> = topo.derived_defs.keys().map(String::as_str).collect();
        let node_count = node_ids.len();
        let mut id_to_raw_idx: FastMap<&str, usize> =
            HashMap::with_capacity_and_hasher(node_count, FastBuildHasher);
        for (raw_idx, &id) in node_ids.iter().enumerate() {
            id_to_raw_idx.insert(id, raw_idx);
        }

        // Build adjacency list using dense indices: adj[a] contains b if a depends on b
        let mut adj: Vec<Vec<usize>> = Vec::with_capacity(node_count);
        let mut wildcard_derived_cache: FastMap<&str, Vec<usize>> = FastMap::default();
        for (raw_idx, &id) in node_ids.iter().enumerate() {
            let def = &topo.derived_defs[id];
            let mut deps = Vec::new();
            for dep in &def.dependencies {
                if dep.contains('*') {
                    let matches = wildcard_derived_cache
                        .entry(dep.as_str())
                        .or_insert_with(|| {
                            let prefix = pattern_literal_prefix(dep);
                            if prefix.is_empty() {
                                node_ids
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, other_id)| matches_pattern(dep, other_id))
                                    .map(|(i, _)| i)
                                    .collect()
                            } else {
                                topo.derived_defs
                                    .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
                                    .map(|(k, _)| k.as_str())
                                    .take_while(|other_id| other_id.starts_with(prefix))
                                    .filter(|other_id| matches_pattern(dep, other_id))
                                    .filter_map(|other_id| id_to_raw_idx.get(other_id).copied())
                                    .collect()
                            }
                        });
                    for &other_idx in matches.iter() {
                        if other_idx != raw_idx {
                            deps.push(other_idx);
                        }
                    }
                } else if let Some(&other_idx) = id_to_raw_idx.get(dep.as_str())
                    && other_idx != raw_idx
                {
                    deps.push(other_idx);
                }
            }
            adj.push(deps);
        }

        let order_raw = topo_sort_dense(node_count, &adj).map_err(|cycle| {
            let cycle_str = cycle
                .iter()
                .map(|&n| node_ids[n])
                .collect::<Vec<_>>()
                .join(" -> ");
            GraphError::CycleDetected(cycle_str)
        })?;

        let derived_defs = &topo.derived_defs;
        let reverse_idx = &mut topo.reverse_idx;
        let mut wildcard_sets: FastMap<&str, Vec<usize>> = FastMap::default();
        reverse_idx.clear();
        reverse_idx.reserve(node_count);
        let mut known_keys: Vec<&str> = Vec::with_capacity(self.values.len() + node_count * 2);
        for id in self.values.keys() {
            known_keys.push(id.as_str());
        }
        for (topo_idx, &raw_idx) in order_raw.iter().enumerate() {
            let id = node_ids[raw_idx];
            let def = &derived_defs[id];
            for dep in &def.dependencies {
                if dep.contains('*') {
                    wildcard_sets
                        .entry(dep.as_str())
                        .or_default()
                        .push(topo_idx);
                } else {
                    reverse_idx.entry(dep.clone()).or_default().push(topo_idx);
                    known_keys.push(dep.as_str());
                }
            }
        }
        known_keys.sort_unstable();
        known_keys.dedup();

        let mut wildcard_reverse: Vec<(String, String, Vec<usize>)> =
            Vec::with_capacity(wildcard_sets.len());
        for (pattern, mut deps) in wildcard_sets {
            deps.sort_unstable();
            deps.dedup();
            let prefix = pattern_literal_prefix(pattern);
            let slice: &[&str] = if prefix.is_empty() {
                &known_keys
            } else {
                let start = known_keys.partition_point(|k| *k < prefix);
                &known_keys[start..]
            };
            for &id in slice {
                if !prefix.is_empty() && !id.starts_with(prefix) {
                    break;
                }
                if matches_pattern(pattern, id) {
                    reverse_idx
                        .entry(id.to_string())
                        .or_default()
                        .extend(deps.iter().copied());
                }
            }
            wildcard_reverse.push((pattern.to_string(), prefix.to_string(), deps));
        }
        wildcard_reverse.sort_by(|a, b| a.0.cmp(&b.0));
        topo.wildcard_reverse = wildcard_reverse;

        for idxs in reverse_idx.values_mut() {
            if idxs.len() > 1 {
                idxs.sort_unstable();
                idxs.dedup();
            }
        }

        topo.topo_nodes.clear();
        topo.topo_nodes.reserve(order_raw.len());
        for &raw_idx in &order_raw {
            let id = node_ids[raw_idx];
            let def = &derived_defs[id];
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
            let wildcard_deps: Vec<(String, String)> = wildcard_deps
                .into_iter()
                .map(|pat| {
                    let prefix = pattern_literal_prefix(&pat).to_string();
                    (pat, prefix)
                })
                .collect();
            let dependents = reverse_idx.get(id).cloned().unwrap_or_default();
            let reads_self = def.dependencies.iter().any(|d| d == id);
            topo.topo_nodes.push(TopoNode {
                id: id.to_string(),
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
        if !self.topology.reverse_idx.contains_key(id_str)
            && !self.extra_reverse.contains_key(id_str)
        {
            let mut dep_idxs = Vec::new();
            for (pattern, prefix, deps) in &self.topology.wildcard_reverse {
                if (prefix.is_empty() || id_str.starts_with(prefix.as_str()))
                    && matches_pattern(pattern, id_str)
                {
                    dep_idxs.extend_from_slice(deps);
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
            let mask_self = node.reads_self
                && (self.explicit_derived_overrides.is_empty()
                    || !self.explicit_derived_overrides.contains(&node.id));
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
        self.evaluated = true;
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
            let mask_self = node.reads_self
                && (self.explicit_derived_overrides.is_empty()
                    || !self.explicit_derived_overrides.contains(&node.id));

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
                .reverse_idx
                .get(id)
                .is_some_and(|deps| !deps.is_empty())
            {
                return true;
            }
            return self
                .topology
                .wildcard_reverse
                .iter()
                .any(|(pattern, prefix, _)| {
                    (prefix.is_empty() || id.starts_with(prefix.as_str()))
                        && matches_pattern(pattern, id)
                });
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

#[cfg(test)]
mod topo_tests {
    use super::topo_sort_dense;

    #[test]
    fn topo_sort_dense_matches_all_64_three_node_graphs() {
        for mask in 0u8..64 {
            let e01 = (mask & (1 << 0)) != 0;
            let e02 = (mask & (1 << 1)) != 0;
            let e10 = (mask & (1 << 2)) != 0;
            let e12 = (mask & (1 << 3)) != 0;
            let e20 = (mask & (1 << 4)) != 0;
            let e21 = (mask & (1 << 5)) != 0;

            let mut adj = [Vec::new(), Vec::new(), Vec::new()];
            if e01 {
                adj[0].push(1);
            }
            if e02 {
                adj[0].push(2);
            }
            if e10 {
                adj[1].push(0);
            }
            if e12 {
                adj[1].push(2);
            }
            if e20 {
                adj[2].push(0);
            }
            if e21 {
                adj[2].push(1);
            }

            let has_cycle = (e01 && e10)
                || (e02 && e20)
                || (e12 && e21)
                || (e01 && e12 && e20)
                || (e02 && e21 && e10);

            match topo_sort_dense(3, &adj) {
                Err(cycle) => {
                    assert!(has_cycle, "false cycle for mask {mask}: {cycle:?}");
                    assert!(cycle.len() >= 2, "short cycle for mask {mask}: {cycle:?}");
                    assert_eq!(
                        cycle[0],
                        cycle[cycle.len() - 1],
                        "open cycle for mask {mask}"
                    );
                }
                Ok(order) => {
                    assert!(!has_cycle, "missed cycle for mask {mask}: {order:?}");
                    assert_eq!(order.len(), 3);
                    let mut pos = [3usize; 3];
                    for (p, &node) in order.iter().enumerate() {
                        assert!(node < 3);
                        assert_eq!(pos[node], 3);
                        pos[node] = p;
                    }
                    for u in 0..3 {
                        for &v in &adj[u] {
                            assert!(pos[v] < pos[u], "bad order for mask {mask}: {order:?}");
                        }
                    }
                }
            }
        }
    }
}
