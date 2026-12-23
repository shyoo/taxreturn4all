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
 *   - incremental propagation (set_value / propagate_recompute) vs
 *     cold topological evaluation from scratch (recompute_all)
 *)

EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS MaxDocs

VARIABLES
    values,
    diagnostics,
    topo_order,
    reverse,
    wildcard_reverse

vars == <<values, diagnostics, topo_order, reverse, wildcard_reverse>>

ABSENT == -1
InputDomain == {ABSENT, 0, 1, 2}
NonAbsentDomain == {0, 1, 2}

PreRegisteredInputs == {"us.w2.0.box1", "us.special.flag"}
WildcardId(idx) ==
    IF idx = 0 THEN "us.w2.0.box17"
    ELSE "us.w2.1.box17"

WildcardInputs == { WildcardId(i) : i \in 0..(MaxDocs - 1) }
AllInputs == PreRegisteredInputs \cup WildcardInputs
DerivedNodes == {"d.w2_box1", "d.w2_withholding", "d.trigger_check", "d.total_tax"}

ExactDeps(d) ==
    CASE d = "d.w2_box1"        -> {"us.w2.0.box1"}
      [] d = "d.w2_withholding" -> {}
      [] d = "d.trigger_check"  -> {"us.special.flag", "d.w2_withholding"}
      [] d = "d.total_tax"      -> {"d.w2_box1", "d.w2_withholding", "d.trigger_check"}
      [] OTHER                  -> {}

WildcardDeps(d) ==
    CASE d = "d.w2_withholding" -> {"us.w2.*.box17"}
      [] OTHER                  -> {}

Patterns == {"us.w2.*.box17"}

MatchesPattern(pat, id) ==
    IF pat = "us.w2.*.box17" THEN id \in WildcardInputs
    ELSE pat = id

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

\* Evaluation helpers matching EvalContext::for_node semantics.
ValOrZero(vals, id) ==
    IF id \in DOMAIN vals /\ vals[id] # ABSENT THEN vals[id] ELSE 0

MatchingKeys(vals, pat) ==
    { k \in DOMAIN vals : MatchesPattern(pat, k) /\ vals[k] # ABSENT }

RECURSIVE SumSet(_, _)
SumSet(S, vals) ==
    IF S = {} THEN 0
    ELSE
        LET k == CHOOSE x \in S : TRUE
        IN ValOrZero(vals, k) + SumSet(S \ {k}, vals)

EvalNode(node, vals) ==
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
      [] node = "d.total_tax" ->
            LET total == ValOrZero(vals, "d.w2_box1") + ValOrZero(vals, "d.w2_withholding") + ValOrZero(vals, "d.trigger_check")
            IN [val   |-> total,
                diags |-> IF total >= 5 THEN {"HighTaxWarning"} ELSE {}]
      [] OTHER -> [val |-> ABSENT, diags |-> {}]

\* Graph::propagate_recompute (crates/t4a-graph/src/graph.rs:285-315).
RECURSIVE Propagate(_, _, _, _, _, _)
Propagate(idx, order, rev, vals, diags, dirty) ==
    IF idx > Len(order) THEN
        [values |-> vals, diagnostics |-> diags]
    ELSE
        LET node == order[idx] IN
        IF node \notin dirty THEN
            Propagate(idx + 1, order, rev, vals, diags, dirty)
        ELSE
            LET eval     == EvalNode(node, vals)
                newVal   == eval.val
                newDiags == [diags EXCEPT ![node] = eval.diags]
            IN
            IF vals[node] # newVal THEN
                LET newVals  == [vals EXCEPT ![node] = newVal]
                    deps     == IF node \in DOMAIN rev THEN rev[node] ELSE {}
                    newDirty == dirty \cup deps
                IN Propagate(idx + 1, order, rev, newVals, newDiags, newDirty)
            ELSE
                Propagate(idx + 1, order, rev, vals, newDiags, dirty)

\* Cold topological evaluation from scratch (reference oracle for IncrementalMatchesFull).
RECURSIVE ColdEvalRec(_, _, _, _)
ColdEvalRec(idx, order, vals, diags) ==
    IF idx > Len(order) THEN
        [values |-> vals, diagnostics |-> diags]
    ELSE
        LET node == order[idx]
            eval == EvalNode(node, vals)
        IN ColdEvalRec(idx + 1, order, [vals EXCEPT ![node] = eval.val], [diags EXCEPT ![node] = eval.diags])

ColdFromScratch(order, vals) ==
    LET baseVals  == [k \in DOMAIN vals |-> IF k \in DerivedNodes THEN ABSENT ELSE vals[k]]
        baseDiags == [d \in DerivedNodes |-> {}]
    IN ColdEvalRec(1, order, baseVals, baseDiags)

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
        cold     == Propagate(1, order, baseRev, baseVals, baseDiag, DerivedNodes)
    IN
    /\ topo_order = order
    /\ wildcard_reverse = wRev
    /\ reverse = baseRev
    /\ values = cold.values
    /\ diagnostics = cold.diagnostics

\* Graph::set_value(id, val) (crates/t4a-graph/src/graph.rs:252-274).
SetValue(id, val) ==
    IF id \in DOMAIN values /\ values[id] = val THEN
        UNCHANGED vars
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
            res     == Propagate(1, topo_order, newRev, newVals, diagnostics, dirty)
        IN
        /\ values' = res.values
        /\ diagnostics' = res.diagnostics
        /\ reverse' = newRev
        /\ UNCHANGED <<topo_order, wildcard_reverse>>

SetFact(id, val) ==
    /\ id \in PreRegisteredInputs
    /\ val \in NonAbsentDomain
    /\ SetValue(id, val)

ClearFact(id) ==
    /\ id \in AllInputs
    /\ SetValue(id, ABSENT)

AddWildcardFact(docIdx, val) ==
    /\ docIdx \in 0..(MaxDocs - 1)
    /\ val \in NonAbsentDomain
    /\ SetValue(WildcardId(docIdx), val)

\* Graph::recompute_all() (crates/t4a-graph/src/graph.rs:278-283).
RecomputeAll ==
    LET res == Propagate(1, topo_order, reverse, values, diagnostics, DerivedNodes)
    IN
    /\ values' = res.values
    /\ diagnostics' = res.diagnostics
    /\ UNCHANGED <<topo_order, reverse, wildcard_reverse>>

Next ==
    \/ \E id \in PreRegisteredInputs, val \in NonAbsentDomain : SetFact(id, val)
    \/ \E id \in AllInputs : ClearFact(id)
    \/ \E docIdx \in 0..(MaxDocs - 1), val \in NonAbsentDomain : AddWildcardFact(docIdx, val)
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

IncrementalMatchesFull ==
    LET cold == ColdFromScratch(topo_order, values)
    IN
    /\ values = cold.values
    /\ diagnostics = cold.diagnostics

TopoRespectsDeps ==
    /\ Len(topo_order) = Cardinality(DerivedNodes)
    /\ \A d \in DerivedNodes : \E i \in 1..Len(topo_order) : topo_order[i] = d
    /\ \A i, j \in 1..Len(topo_order) :
          (topo_order[j] \in DerivedDepsOf(topo_order[i])) => j < i

NoGhostDiagnostics ==
    /\ (("us.special.flag" \notin DOMAIN values) \/ (values["us.special.flag"] # 2))
         => ("UnsupportedRule" \notin diagnostics["d.trigger_check"])
    /\ (\A k \in DOMAIN values : MatchesPattern("us.w2.*.box17", k) => values[k] # 2)
         => ("InvalidWithholding" \notin diagnostics["d.w2_withholding"])
    /\ (ValOrZero(values, "d.total_tax") < 5)
         => ("HighTaxWarning" \notin diagnostics["d.total_tax"])
    /\ \A d \in DerivedNodes : diagnostics[d] = EvalNode(d, values).diags
=============================================================================
