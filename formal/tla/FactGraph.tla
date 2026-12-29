----------------------------- MODULE FactGraph -----------------------------
(*
 * TLA+ specification of t4a_graph::Graph (crates/t4a-graph/src/graph.rs).
 *
 * Models:
 *   - values: input facts (pre-registered + dynamically inserted wildcard facts)
 *             and derived node outputs
 *   - topo_order: topological order over derived nodes
 *   - reverse: exact dependency edges + lazily cached wildcard matches
 *   - wildcard_reverse: pattern -> dependent derived nodes
 *   - diagnostics: per-derived-node diagnostic sets
 *   - pending_sources: deferred batch mutation buffer (set_input_deferred,
 *                      remove_input_deferred, propagate_inputs)
 *   - explicit_derived_overrides: explicit overrides on self-reading derived
 *                                 nodes and EvalContext mask_self semantics
 *   - incremental propagation (set_value / propagate_inputs) vs
 *     cold topological evaluation from scratch (recompute_all)
 *)

EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS MaxDocs, MaxPending

VARIABLES
    values,
    diagnostics,
    topo_order,
    reverse,
    wildcard_reverse,
    pending_sources,
    explicit_derived_overrides

vars == <<values, diagnostics, topo_order, reverse, wildcard_reverse,
          pending_sources, explicit_derived_overrides>>

ABSENT == -1
InputDomain == {ABSENT, 0, 1, 2}
NonAbsentDomain == {0, 1, 2}

PreRegisteredInputs == {"us.w2.0.box1", "us.special.flag"}
WildcardId(idx) ==
    IF idx = 0 THEN "us.w2.0.box17"
    ELSE "us.w2.1.box17"

WildcardInputs == { WildcardId(i) : i \in 0..(MaxDocs - 1) }
AllInputs == PreRegisteredInputs \cup WildcardInputs
DerivedNodes == {"d.w2_box1", "d.w2_withholding", "d.trigger_check", "d.self_acc", "d.total_tax"}
SelfReadingNodes == {"d.self_acc"}

ExactDeps(d) ==
    CASE d = "d.w2_box1"        -> {"us.w2.0.box1"}
      [] d = "d.w2_withholding" -> {}
      [] d = "d.trigger_check"  -> {"us.special.flag", "d.w2_withholding"}
      [] d = "d.self_acc"       -> {"d.self_acc", "d.w2_box1"}
      [] d = "d.total_tax"      -> {"d.w2_box1", "d.w2_withholding", "d.trigger_check", "d.self_acc"}
      [] OTHER                  -> {}

WildcardDeps(d) ==
    CASE d = "d.w2_withholding" -> {"us.w2.*.box17"}
      [] OTHER                  -> {}

Patterns == {"us.w2.*.box17"}

MatchesPattern(pat, id) ==
    IF pat = "us.w2.*.box17" THEN id \in WildcardInputs
    ELSE pat = id

ReadsSelf(d) == d \in ExactDeps(d)

MaskSelf(node, overrides) ==
    ReadsSelf(node) /\ (node \notin overrides)

DerivedDepsOf(d) ==
    { dep \in DerivedNodes :
        dep # d /\ (dep \in ExactDeps(d) \/ \E pat \in WildcardDeps(d) : MatchesPattern(pat, dep)) }

\* Deterministic topological sort matching Graph::rebuild_topo_order.
RECURSIVE BuildTopoRec(_, _)
BuildTopoRec(remaining, acc) ==
    IF remaining = {} THEN acc
    ELSE
        LET ready == { d \in remaining : DerivedDepsOf(d) \cap remaining = {} }
            next  == CHOOSE d \in ready : TRUE
        IN BuildTopoRec(remaining \ {next}, Append(acc, next))

BuildTopoOrder == BuildTopoRec(DerivedNodes, <<>>)

\* Evaluation helpers matching EvalContext::for_topo_node semantics.
ValOrZero(vals, id) ==
    IF id \in DOMAIN vals /\ vals[id] # ABSENT THEN vals[id] ELSE 0

SelfReadVal(node, vals, overrides) ==
    IF MaskSelf(node, overrides) THEN ABSENT
    ELSE IF node \in DOMAIN vals THEN vals[node]
    ELSE ABSENT

MatchingKeys(vals, pat) ==
    { k \in DOMAIN vals : MatchesPattern(pat, k) /\ vals[k] # ABSENT }

RECURSIVE SumSet(_, _)
SumSet(S, vals) ==
    IF S = {} THEN 0
    ELSE
        LET k == CHOOSE x \in S : TRUE
        IN ValOrZero(vals, k) + SumSet(S \ {k}, vals)

EvalNode(node, vals, overrides) ==
    CASE node = "d.w2_box1" ->
            [val |-> ValOrZero(vals, "us.w2.0.box1"), diags |-> {}]
      [] node = "d.w2_withholding" ->
            LET matching == MatchingKeys(vals, "us.w2.*.box17")
                hasBad   == \E k \in matching : vals[k] = 2
            IN [val   |-> SumSet(matching, vals),
                diags |-> IF hasBad THEN {"InvalidWithholding"} ELSE {}]
      [] node = "d.trigger_check" ->
            LET flag == IF "us.special.flag" \in DOMAIN vals THEN vals["us.special.flag"] ELSE ABSENT
                wh   == ValOrZero(vals, "d.w2_withholding")
                v    == IF flag = 1 THEN wh ELSE 0
                ds   == IF flag = 2 THEN {"UnsupportedRule"} ELSE {}
            IN [val |-> v, diags |-> ds]
      [] node = "d.self_acc" ->
            LET sv == SelfReadVal("d.self_acc", vals, overrides)
            IN IF sv # ABSENT THEN [val |-> sv, diags |-> {}]
               ELSE [val |-> ValOrZero(vals, "d.w2_box1"), diags |-> {}]
      [] node = "d.total_tax" ->
            LET total == ValOrZero(vals, "d.w2_box1")
                         + ValOrZero(vals, "d.w2_withholding")
                         + ValOrZero(vals, "d.trigger_check")
                         + ValOrZero(vals, "d.self_acc")
            IN [val   |-> total,
                diags |-> IF total >= 5 THEN {"HighTaxWarning"} ELSE {}]
      [] OTHER -> [val |-> ABSENT, diags |-> {}]

\* Graph::ensure_reverse_index over a set of pending sources.
RECURSIVE EnsureReverseRec(_, _)
EnsureReverseRec(rev, remaining) ==
    IF remaining = {} THEN rev
    ELSE
        LET id     == CHOOSE x \in remaining : TRUE
            cached == UNION { wildcard_reverse[pat] :
                                pat \in { p \in DOMAIN wildcard_reverse : MatchesPattern(p, id) } }
            nextRev == IF id \in DOMAIN rev THEN rev ELSE (id :> cached) @@ rev
        IN EnsureReverseRec(nextRev, remaining \ {id})

\* Graph::propagate_sources (crates/t4a-graph/src/graph.rs).
RECURSIVE Propagate(_, _, _, _, _, _, _)
Propagate(idx, order, rev, vals, diags, overrides, dirty) ==
    IF idx > Len(order) THEN
        [values |-> vals, diagnostics |-> diags]
    ELSE
        LET node == order[idx] IN
        IF node \notin dirty THEN
            Propagate(idx + 1, order, rev, vals, diags, overrides, dirty)
        ELSE
            LET eval     == EvalNode(node, vals, overrides)
                newVal   == eval.val
                newDiags == [diags EXCEPT ![node] = eval.diags]
            IN
            IF vals[node] # newVal THEN
                LET newVals  == [vals EXCEPT ![node] = newVal]
                    deps     == IF node \in DOMAIN rev THEN rev[node] ELSE {}
                    newDirty == dirty \cup deps
                IN Propagate(idx + 1, order, rev, newVals, newDiags, overrides, newDirty)
            ELSE
                Propagate(idx + 1, order, rev, vals, newDiags, overrides, dirty)

\* Cold topological evaluation from scratch (reference oracle for IncrementalMatchesFull).
RECURSIVE ColdEvalRec(_, _, _, _, _)
ColdEvalRec(idx, order, vals, diags, overrides) ==
    IF idx > Len(order) THEN
        [values |-> vals, diagnostics |-> diags]
    ELSE
        LET node == order[idx]
            eval == EvalNode(node, vals, overrides)
        IN ColdEvalRec(idx + 1, order,
                       [vals EXCEPT ![node] = eval.val],
                       [diags EXCEPT ![node] = eval.diags],
                       overrides)

ColdFromScratch(order, vals, overrides) ==
    LET baseVals  == [k \in DOMAIN vals |-> IF k \in (DerivedNodes \ overrides) THEN ABSENT ELSE vals[k]]
        baseDiags == [d \in DerivedNodes |-> {}]
    IN ColdEvalRec(1, order, baseVals, baseDiags, overrides)

-----------------------------------------------------------------------------
Init ==
    LET order    == BuildTopoOrder
        wRev     == [pat \in Patterns |-> { d \in DerivedNodes : pat \in WildcardDeps(d) }]
        known    == PreRegisteredInputs \cup DerivedNodes \cup UNION { ExactDeps(d) : d \in DerivedNodes }
        baseRev  == [id \in known |->
                        { d \in DerivedNodes : id \in ExactDeps(d) }
                        \cup UNION { wRev[pat] : pat \in { p \in Patterns : MatchesPattern(p, id) } }]
        baseVals == [id \in PreRegisteredInputs \cup DerivedNodes |-> ABSENT]
        baseDiag == [d \in DerivedNodes |-> {}]
        cold     == Propagate(1, order, baseRev, baseVals, baseDiag, {}, DerivedNodes)
    IN
    /\ topo_order = order
    /\ wildcard_reverse = wRev
    /\ reverse = baseRev
    /\ values = cold.values
    /\ diagnostics = cold.diagnostics
    /\ pending_sources = {}
    /\ explicit_derived_overrides = {}

\* Graph::set_value(id, val) (crates/t4a-graph/src/graph.rs).
SetValue(id, val) ==
    LET newOverrides ==
            IF id \in DerivedNodes THEN
                IF val = ABSENT THEN explicit_derived_overrides \ {id}
                ELSE explicit_derived_overrides \cup {id}
            ELSE explicit_derived_overrides
    IN
    IF id \in DOMAIN values /\ values[id] = val THEN
        /\ explicit_derived_overrides' = newOverrides
        /\ UNCHANGED <<values, diagnostics, topo_order, reverse, wildcard_reverse, pending_sources>>
    ELSE
        LET newVals == IF id \in DOMAIN values
                       THEN [values EXCEPT ![id] = val]
                       ELSE (id :> val) @@ values
            cached  == UNION { wildcard_reverse[pat] :
                                pat \in { p \in DOMAIN wildcard_reverse : MatchesPattern(p, id) } }
            newRev  == IF id \in DOMAIN reverse
                       THEN reverse
                       ELSE (id :> cached) @@ reverse
            dirty   == newRev[id]
            res     == Propagate(1, topo_order, newRev, newVals, diagnostics, newOverrides, dirty)
        IN
        /\ values' = res.values
        /\ diagnostics' = res.diagnostics
        /\ reverse' = newRev
        /\ explicit_derived_overrides' = newOverrides
        /\ UNCHANGED <<topo_order, wildcard_reverse, pending_sources>>

SetFact(id, val) ==
    /\ pending_sources = {}
    /\ id \in PreRegisteredInputs
    /\ val \in NonAbsentDomain
    /\ SetValue(id, val)

ClearFact(id) ==
    /\ pending_sources = {}
    /\ id \in AllInputs
    /\ SetValue(id, ABSENT)

AddWildcardFact(docIdx, val) ==
    /\ pending_sources = {}
    /\ docIdx \in 0..(MaxDocs - 1)
    /\ val \in NonAbsentDomain
    /\ SetValue(WildcardId(docIdx), val)

SetDerivedOverride(val) ==
    /\ pending_sources = {}
    /\ val \in NonAbsentDomain
    /\ SetValue("d.self_acc", val)

ClearDerivedOverride ==
    /\ pending_sources = {}
    /\ SetValue("d.self_acc", ABSENT)

\* Graph::set_input_deferred(id, val) (crates/t4a-graph/src/graph.rs).
SetInputDeferred(id, val) ==
    /\ id \in AllInputs
    /\ val \in NonAbsentDomain
    /\ (id \in pending_sources \/ Cardinality(pending_sources) < MaxPending)
    /\ IF id \in DOMAIN values /\ values[id] = val THEN
           UNCHANGED vars
       ELSE
           LET newVals == IF id \in DOMAIN values
                          THEN [values EXCEPT ![id] = val]
                          ELSE (id :> val) @@ values
           IN
           /\ values' = newVals
           /\ pending_sources' = pending_sources \cup {id}
           /\ UNCHANGED <<diagnostics, topo_order, reverse, wildcard_reverse, explicit_derived_overrides>>

\* Graph::remove_input_deferred(id) (crates/t4a-graph/src/graph.rs).
RemoveInputDeferred(id) ==
    /\ id \in AllInputs
    /\ (id \in pending_sources \/ Cardinality(pending_sources) < MaxPending)
    /\ IF id \in PreRegisteredInputs THEN
           IF values[id] # ABSENT THEN
               /\ values' = [values EXCEPT ![id] = ABSENT]
               /\ pending_sources' = pending_sources \cup {id}
               /\ UNCHANGED <<diagnostics, topo_order, reverse, wildcard_reverse, explicit_derived_overrides>>
           ELSE
               UNCHANGED vars
       ELSE
           IF id \in DOMAIN values THEN
               /\ values' = [k \in DOMAIN values \ {id} |-> values[k]]
               /\ pending_sources' = pending_sources \cup {id}
               /\ UNCHANGED <<diagnostics, topo_order, reverse, wildcard_reverse, explicit_derived_overrides>>
           ELSE
               UNCHANGED vars

\* Graph::propagate_inputs(sources) (crates/t4a-graph/src/graph.rs).
PropagateInputs ==
    /\ pending_sources # {}
    /\ LET newRev == EnsureReverseRec(reverse, pending_sources)
           dirty  == UNION { newRev[src] : src \in pending_sources }
           res    == Propagate(1, topo_order, newRev, values, diagnostics,
                               explicit_derived_overrides, dirty)
       IN
       /\ values' = res.values
       /\ diagnostics' = res.diagnostics
       /\ reverse' = newRev
       /\ pending_sources' = {}
       /\ UNCHANGED <<topo_order, wildcard_reverse, explicit_derived_overrides>>

\* Graph::recompute_all() (crates/t4a-graph/src/graph.rs).
RecomputeAll ==
    LET res == Propagate(1, topo_order, reverse, values, diagnostics,
                         explicit_derived_overrides, DerivedNodes)
    IN
    /\ values' = res.values
    /\ diagnostics' = res.diagnostics
    /\ pending_sources' = {}
    /\ UNCHANGED <<topo_order, reverse, wildcard_reverse, explicit_derived_overrides>>

Next ==
    \/ \E id \in PreRegisteredInputs, val \in NonAbsentDomain : SetFact(id, val)
    \/ \E id \in AllInputs : ClearFact(id)
    \/ \E docIdx \in 0..(MaxDocs - 1), val \in NonAbsentDomain : AddWildcardFact(docIdx, val)
    \/ \E val \in NonAbsentDomain : SetDerivedOverride(val)
    \/ ClearDerivedOverride
    \/ \E id \in AllInputs, val \in NonAbsentDomain : SetInputDeferred(id, val)
    \/ \E id \in AllInputs : RemoveInputDeferred(id)
    \/ PropagateInputs
    \/ RecomputeAll

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* Invariants

TypeOK ==
    /\ DOMAIN diagnostics = DerivedNodes
    /\ PreRegisteredInputs \cup DerivedNodes \subseteq DOMAIN values
    /\ DOMAIN values \subseteq AllInputs \cup DerivedNodes
    /\ \A k \in DOMAIN values \cap AllInputs : values[k] \in InputDomain
    /\ \A d \in DerivedNodes : diagnostics[d] \subseteq {"InvalidWithholding", "UnsupportedRule", "HighTaxWarning"}
    /\ explicit_derived_overrides \subseteq SelfReadingNodes
    /\ pending_sources \subseteq AllInputs

IncrementalMatchesFull ==
    (pending_sources = {}) =>
        LET cold == ColdFromScratch(topo_order, values, explicit_derived_overrides)
        IN
        /\ values = cold.values
        /\ diagnostics = cold.diagnostics

TopoRespectsDeps ==
    /\ Len(topo_order) = Cardinality(DerivedNodes)
    /\ \A d \in DerivedNodes : \E i \in 1..Len(topo_order) : topo_order[i] = d
    /\ \A i, j \in 1..Len(topo_order) :
          (topo_order[j] \in DerivedDepsOf(topo_order[i])) => j < i

NoGhostDiagnostics ==
    (pending_sources = {}) =>
        /\ (("us.special.flag" \notin DOMAIN values) \/ (values["us.special.flag"] # 2))
             => ("UnsupportedRule" \notin diagnostics["d.trigger_check"])
        /\ (\A k \in DOMAIN values : MatchesPattern("us.w2.*.box17", k) => values[k] # 2)
             => ("InvalidWithholding" \notin diagnostics["d.w2_withholding"])
        /\ (ValOrZero(values, "d.total_tax") < 5)
             => ("HighTaxWarning" \notin diagnostics["d.total_tax"])
        /\ \A d \in DerivedNodes : diagnostics[d] = EvalNode(d, values, explicit_derived_overrides).diags

OverrideMaskingSoundness ==
    /\ explicit_derived_overrides \subseteq SelfReadingNodes
    /\ (pending_sources = {}) =>
          /\ (("d.self_acc" \notin explicit_derived_overrides) =>
                /\ MaskSelf("d.self_acc", explicit_derived_overrides)
                /\ values["d.self_acc"] = ValOrZero(values, "d.w2_box1"))
          /\ (("d.self_acc" \in explicit_derived_overrides) =>
                /\ ~MaskSelf("d.self_acc", explicit_derived_overrides)
                /\ values["d.self_acc"] \in NonAbsentDomain
                /\ EvalNode("d.self_acc", values, explicit_derived_overrides).val = values["d.self_acc"])

DeferredBufferTypeOK ==
    /\ pending_sources \subseteq AllInputs
    /\ Cardinality(pending_sources) <= MaxPending
    /\ \A id \in (pending_sources \cap PreRegisteredInputs) : id \in DOMAIN values
=============================================================================
