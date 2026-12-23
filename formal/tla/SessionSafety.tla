--------------------------- MODULE SessionSafety ---------------------------
(*
 * TLA+ specification of t4a_session::Session (crates/t4a-session/src/session.rs),
 * export validation (crates/t4a-session/src/export.rs), and repeatable groups
 * (crates/t4a-model/src/repeat.rs).
 *
 * Models:
 *   - handle: active return handle (tax_year, states)
 *   - facts: input fact map (global + repeatable group-owned facts)
 *   - groups: repeatable group instance counts (us.schc and nested vehicle)
 *   - diagnostics: active diagnostics derived from handle & facts
 *   - saved_snapshots: persisted SaveFile snapshots for save/open round-trips
 *   - last_exported: outcome & diagnostic snapshot of last AttemptExportPdf
 *)

EXTENDS Integers, FiniteSets, TLC

CONSTANTS MaxSchC, MaxVehicles

VARIABLES
    handle,
    facts,
    groups,
    diagnostics,
    saved_snapshots,
    last_exported,
    last_open_ok

vars == <<handle, facts, groups, diagnostics, saved_snapshots, last_exported, last_open_ok>>

ABSENT == -1
SaveSlots == {1}

GroupPaths == {"us.schc", "us.schc.0.vehicle", "us.schc.1.vehicle"}

GroupMin(g) == 0
GroupMax(g) ==
    IF g = "us.schc" THEN MaxSchC ELSE MaxVehicles

VehicleGroup(p) ==
    IF p = 0 THEN "us.schc.0.vehicle" ELSE "us.schc.1.vehicle"

FactIds ==
    { "us.wages",
      "us.diag_mode",
      "us.schc.0.gross",
      "us.schc.1.gross",
      "us.schc.0.vehicle.0.miles",
      "us.schc.1.vehicle.0.miles" }

FactDomain(id) ==
    CASE id = "us.diag_mode" -> {ABSENT, 1, 2}
      [] OTHER               -> {ABSENT, 1}

DiagIds == {"W_HighWages", "U_Unsupported", "E_Invalid"}

DiagSeverity(d) ==
    CASE d = "W_HighWages"   -> "Warning"
      [] d = "U_Unsupported" -> "Unsupported"
      [] d = "E_Invalid"     -> "Error"
      [] OTHER               -> "Info"

HasExportBlocker(diags) ==
    \E d \in diags : DiagSeverity(d) \in {"Error", "Unsupported"}

\* Deterministic diagnostic computation from (handle, facts), matching Session::diagnostics.
ComputeDiagnostics(h, f) ==
    (IF f["us.wages"] = 1 THEN {"W_HighWages"} ELSE {})
    \cup (IF f["us.diag_mode"] = 1 THEN {"U_Unsupported"} ELSE {})
    \cup (IF f["us.diag_mode"] = 2 THEN {"E_Invalid"} ELSE {})

\* Active group check matching InterviewRegistry::check_fact_active.
FactActive(id, grps) ==
    CASE id = "us.schc.0.gross"           -> grps["us.schc"] > 0
      [] id = "us.schc.1.gross"           -> grps["us.schc"] > 1
      [] id = "us.schc.0.vehicle.0.miles" -> grps["us.schc"] > 0 /\ grps["us.schc.0.vehicle"] > 0
      [] id = "us.schc.1.vehicle.0.miles" -> grps["us.schc"] > 1 /\ grps["us.schc.1.vehicle"] > 0
      [] OTHER                            -> TRUE

EmptyFacts == [id \in FactIds |-> ABSENT]
EmptyGroups == [g \in GroupPaths |-> 0]
NoExport == [attempted |-> FALSE, succeeded |-> FALSE, had_blocker |-> FALSE]
EmptySnapshot ==
    [present     |-> FALSE,
     handle      |-> [tax_year |-> 2025, states |-> {}],
     facts       |-> EmptyFacts,
     groups      |-> EmptyGroups,
     saved_diags |-> {}]

-----------------------------------------------------------------------------
Init ==
    /\ handle = [tax_year |-> 2025, states |-> {}]
    /\ facts = EmptyFacts
    /\ groups = EmptyGroups
    /\ diagnostics = ComputeDiagnostics(handle, facts)
    /\ saved_snapshots = [s \in SaveSlots |-> EmptySnapshot]
    /\ last_exported = NoExport
    /\ last_open_ok = TRUE

\* Session::new_return (crates/t4a-session/src/session.rs:80-94).
NewReturn(yr, st) ==
    /\ yr \in {2025}
    /\ st \in {{}, {"ca"}}
    /\ LET newHandle == [tax_year |-> yr, states |-> st]
       IN
       /\ handle' = newHandle
       /\ facts' = EmptyFacts
       /\ groups' = EmptyGroups
       /\ diagnostics' = ComputeDiagnostics(newHandle, EmptyFacts)
       /\ UNCHANGED <<saved_snapshots, last_exported, last_open_ok>>

\* Session::set_fact (crates/t4a-session/src/session.rs:169-207).
SetFact(id, val) ==
    /\ id \in FactIds
    /\ val \in FactDomain(id)
    /\ IF val # ABSENT /\ ~FactActive(id, groups) THEN
           \* Refused by InterviewRegistry::check_fact_active (RepeatError::NotAdded)
           UNCHANGED vars
       ELSE
           LET newFacts == [facts EXCEPT ![id] = val]
           IN
           /\ facts' = newFacts
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts)
           /\ UNCHANGED <<handle, groups, saved_snapshots, last_exported, last_open_ok>>

\* Session::add_group_instance (crates/t4a-model/src/repeat.rs:439-467).
AddGroupInstance(path) ==
    /\ path \in GroupPaths
    /\ LET parentInactive ==
               \/ (path = "us.schc.0.vehicle" /\ groups["us.schc"] <= 0)
               \/ (path = "us.schc.1.vehicle" /\ groups["us.schc"] <= 1)
           atLimit == groups[path] >= GroupMax(path)
       IN
       IF parentInactive \/ atLimit THEN
           \* Refused with RepeatError::ParentInactive or RepeatError::Limit
           UNCHANGED vars
       ELSE
           /\ groups' = [groups EXCEPT ![path] = groups[path] + 1]
           /\ UNCHANGED <<handle, facts, diagnostics, saved_snapshots, last_exported, last_open_ok>>

\* Session::remove_group_instance (crates/t4a-model/src/repeat.rs:471-521).
RemoveGroupInstance(path, idx) ==
    /\ path \in GroupPaths
    /\ idx \in 0..(GroupMax(path) - 1)
    /\ IF idx >= groups[path] THEN
           \* Refused with RepeatError::NoInstance
           UNCHANGED vars
       ELSE IF path = "us.schc" /\ idx = 0 THEN
           LET newFacts ==
                   [facts EXCEPT
                       !["us.schc.0.gross"]           = facts["us.schc.1.gross"],
                       !["us.schc.1.gross"]           = ABSENT,
                       !["us.schc.0.vehicle.0.miles"] = facts["us.schc.1.vehicle.0.miles"],
                       !["us.schc.1.vehicle.0.miles"] = ABSENT]
               newGroups ==
                   [groups EXCEPT
                       !["us.schc"]           = groups["us.schc"] - 1,
                       !["us.schc.0.vehicle"] = groups["us.schc.1.vehicle"],
                       !["us.schc.1.vehicle"] = 0]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts)
           /\ UNCHANGED <<handle, saved_snapshots, last_exported, last_open_ok>>
       ELSE IF path = "us.schc" /\ idx = 1 THEN
           LET newFacts ==
                   [facts EXCEPT
                       !["us.schc.1.gross"]           = ABSENT,
                       !["us.schc.1.vehicle.0.miles"] = ABSENT]
               newGroups ==
                   [groups EXCEPT
                       !["us.schc"]           = groups["us.schc"] - 1,
                       !["us.schc.1.vehicle"] = 0]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts)
           /\ UNCHANGED <<handle, saved_snapshots, last_exported, last_open_ok>>
       ELSE IF path = "us.schc.0.vehicle" /\ idx = 0 THEN
           LET newFacts == [facts EXCEPT !["us.schc.0.vehicle.0.miles"] = ABSENT]
               newGroups == [groups EXCEPT !["us.schc.0.vehicle"] = groups["us.schc.0.vehicle"] - 1]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts)
           /\ UNCHANGED <<handle, saved_snapshots, last_exported, last_open_ok>>
       ELSE
           \* path = "us.schc.1.vehicle" /\ idx = 0
           LET newFacts == [facts EXCEPT !["us.schc.1.vehicle.0.miles"] = ABSENT]
               newGroups == [groups EXCEPT !["us.schc.1.vehicle"] = groups["us.schc.1.vehicle"] - 1]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts)
           /\ UNCHANGED <<handle, saved_snapshots, last_exported, last_open_ok>>

\* Session::save_return (crates/t4a-session/src/session.rs:146-166).
SaveReturn(slot) ==
    /\ slot \in SaveSlots
    /\ LET snap == [present     |-> TRUE,
                    handle      |-> handle,
                    facts       |-> facts,
                    groups      |-> groups,
                    saved_diags |-> diagnostics]
       IN
       /\ saved_snapshots' = [saved_snapshots EXCEPT ![slot] = snap]
       /\ UNCHANGED <<handle, facts, groups, diagnostics, last_exported, last_open_ok>>

\* Session::open_return (crates/t4a-session/src/session.rs:97-143).
\* Recomputes diagnostics from the loaded SaveFile payload and verifies equivalence.
OpenReturn(slot) ==
    /\ slot \in SaveSlots
    /\ saved_snapshots[slot].present
    /\ LET snap     == saved_snapshots[slot]
           validGrp == \A g \in GroupPaths :
                           GroupMin(g) <= snap.groups[g] /\ snap.groups[g] <= GroupMax(g)
           newDiags == ComputeDiagnostics(snap.handle, snap.facts)
       IN
       /\ validGrp
       /\ handle' = snap.handle
       /\ facts' = snap.facts
       /\ groups' = snap.groups
       /\ diagnostics' = newDiags
       /\ last_open_ok' =
              ( /\ facts' = snap.facts
                /\ groups' = snap.groups
                /\ newDiags = snap.saved_diags )
       /\ UNCHANGED <<saved_snapshots, last_exported>>

\* Session::export_pdf / validate_filing_export (crates/t4a-session/src/export.rs:1149-1178).
AttemptExportPdf ==
    LET blocked == HasExportBlocker(diagnostics)
    IN
    /\ last_exported' = [attempted   |-> TRUE,
                         succeeded   |-> ~blocked,
                         had_blocker |-> blocked]
    /\ UNCHANGED <<handle, facts, groups, diagnostics, saved_snapshots, last_open_ok>>

Next ==
    \/ \E yr \in {2025}, st \in {{}, {"ca"}} : NewReturn(yr, st)
    \/ \E id \in FactIds : \E val \in FactDomain(id) : SetFact(id, val)
    \/ \E path \in GroupPaths : AddGroupInstance(path)
    \/ \E path \in GroupPaths : \E idx \in 0..(GroupMax(path) - 1) : RemoveGroupInstance(path, idx)
    \/ \E slot \in SaveSlots : SaveReturn(slot)
    \/ \E slot \in SaveSlots : OpenReturn(slot)
    \/ AttemptExportPdf

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* Invariants

TypeOK ==
    /\ handle.tax_year \in {2025}
    /\ handle.states \in {{}, {"ca"}}
    /\ DOMAIN facts = FactIds
    /\ \A id \in FactIds : facts[id] \in FactDomain(id)
    /\ DOMAIN groups = GroupPaths
    /\ diagnostics \subseteq DiagIds
    /\ last_exported.attempted \in BOOLEAN
    /\ last_exported.succeeded \in BOOLEAN
    /\ last_exported.had_blocker \in BOOLEAN
    /\ last_open_ok \in BOOLEAN

ExportRefusesUnsupportedAndErrors ==
    /\ (last_exported.attempted /\ last_exported.had_blocker)
         => ~last_exported.succeeded
    /\ last_exported.succeeded => ~last_exported.had_blocker

SaveOpenEquivalence ==
    /\ last_open_ok = TRUE
    /\ \A slot \in SaveSlots :
          saved_snapshots[slot].present =>
              LET snap == saved_snapshots[slot]
              IN
              /\ snap.saved_diags = ComputeDiagnostics(snap.handle, snap.facts)
              /\ \A g \in GroupPaths :
                    GroupMin(g) <= snap.groups[g] /\ snap.groups[g] <= GroupMax(g)

RepeatGroupBoundsRespected ==
    /\ \A g \in GroupPaths :
          GroupMin(g) <= groups[g] /\ groups[g] <= GroupMax(g)
    /\ \A p \in 0..(MaxSchC - 1) :
          groups[VehicleGroup(p)] > 0 => groups["us.schc"] > p
    /\ (facts["us.schc.0.gross"] # ABSENT => groups["us.schc"] > 0)
    /\ (facts["us.schc.1.gross"] # ABSENT => groups["us.schc"] > 1)
    /\ (facts["us.schc.0.vehicle.0.miles"] # ABSENT =>
          (groups["us.schc"] > 0 /\ groups["us.schc.0.vehicle"] > 0))
    /\ (facts["us.schc.1.vehicle.0.miles"] # ABSENT =>
          (groups["us.schc"] > 1 /\ groups["us.schc.1.vehicle"] > 0))
=============================================================================
