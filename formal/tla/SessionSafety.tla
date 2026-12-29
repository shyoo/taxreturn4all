--------------------------- MODULE SessionSafety ---------------------------
(*
 * TLA+ specification of t4a_session::Session (crates/t4a-session/src/session.rs),
 * PDF export validation (crates/t4a-session/src/export.rs), encrypted snapshot
 * history (crates/t4a-session/src/history.rs), Form 1040-X amendments
 * (crates/t4a-session/src/amend.rs), and repeatable groups
 * (crates/t4a-model/src/repeat.rs).
 *
 * Models:
 *   - handle: active return handle (tax_year \in {2025, 2026}, states)
 *   - facts: input fact map (global + repeatable group-owned facts)
 *   - groups: repeatable group instance counts (us.schc and nested vehicle)
 *   - docs: document map (up to MaxDocs) with owner in {"taxpayer", "spouse"}
 *   - diagnostics: active diagnostics derived from handle, facts & docs
 *   - saved_snapshots: persisted SaveFile snapshots for save/open round-trips
 *   - history: bounded HistoryStore sequence with adjacent deduplication
 *   - carryover: strictly non-decreasing multi-year carryover history sequence
 *   - last_exported: outcome, blocker & tax-year snapshot of AttemptExportPdf
 *   - last_amend: Form 1040-X reconciliation of saved original vs active return
 *   - last_open_ok / last_history_restore_ok: round-trip soundness flags
 *)

EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS MaxSchC, MaxVehicles, MaxDocs, MaxHistory, MaxCarryover

VARIABLES
    handle,
    facts,
    groups,
    docs,
    diagnostics,
    saved_snapshots,
    history,
    carryover,
    last_exported,
    last_amend,
    last_open_ok,
    last_history_restore_ok

vars == <<handle, facts, groups, docs, diagnostics, saved_snapshots, history,
          carryover, last_exported, last_amend, last_open_ok, last_history_restore_ok>>

ABSENT == -1
SaveSlots == {1}
TaxYears == {2025, 2026}
StatesDomain == {{}, {"ca"}}
Owners == {"taxpayer", "spouse"}

DocId(i) ==
    IF i = 0 THEN "doc-0"
    ELSE "doc-1"

DocIds == { DocId(i) : i \in 0..(MaxDocs - 1) }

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

ApplyFactPairs ==
    { <<"us.wages", "us.diag_mode">>,
      <<"us.wages", "us.schc.0.gross">>,
      <<"us.schc.0.gross", "us.schc.0.vehicle.0.miles">>,
      <<"us.schc.0.gross", "us.schc.1.gross">> }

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

\* Deterministic diagnostic computation from (handle, facts, docs).
ComputeDiagnostics(h, f, d) ==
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

GroupBoundsHold(g, f) ==
    /\ \A p \in GroupPaths :
          GroupMin(p) <= g[p] /\ g[p] <= GroupMax(p)
    /\ \A p \in 0..(MaxSchC - 1) :
          g[VehicleGroup(p)] > 0 => g["us.schc"] > p
    /\ (f["us.schc.0.gross"] # ABSENT => g["us.schc"] > 0)
    /\ (f["us.schc.1.gross"] # ABSENT => g["us.schc"] > 1)
    /\ (f["us.schc.0.vehicle.0.miles"] # ABSENT =>
          (g["us.schc"] > 0 /\ g["us.schc.0.vehicle"] > 0))
    /\ (f["us.schc.1.vehicle.0.miles"] # ABSENT =>
          (g["us.schc"] > 1 /\ g["us.schc.1.vehicle"] > 0))

TaxOf(f) ==
    (IF f["us.wages"] = 1 THEN 1 ELSE 0)
    + (IF f["us.schc.0.gross"] = 1 THEN 1 ELSE 0)

PayOf(f, d) ==
    (IF f["us.schc.0.vehicle.0.miles"] = 1 THEN 1 ELSE 0)
    + Cardinality(DOMAIN d)

EmptyFacts == [id \in FactIds |-> ABSENT]
EmptyGroups == [g \in GroupPaths |-> 0]
EmptyDocs == [x \in {} |-> [owner |-> "taxpayer"]]

NextFreeDocId(d) ==
    LET free == { i \in 0..(MaxDocs - 1) : DocId(i) \notin DOMAIN d }
        minI == CHOOSE i \in free : \A j \in free : i <= j
    IN DocId(minI)

NoExport ==
    [attempted   |-> FALSE,
     succeeded   |-> FALSE,
     had_blocker |-> FALSE,
     tax_year    |-> 2025]

NoAmend ==
    [computed       |-> FALSE,
     tax_year       |-> 2025,
     col_a          |-> 0,
     col_b          |-> 0,
     col_c          |-> 0,
     tax_c          |-> 0,
     pay_c          |-> 0,
     amount_you_owe |-> 0,
     overpayment    |-> 0]

CurrentSnap ==
    [handle      |-> handle,
     facts       |-> facts,
     groups      |-> groups,
     docs        |-> docs,
     saved_diags |-> diagnostics]

EmptySnapshot ==
    [present     |-> FALSE,
     handle      |-> [tax_year |-> 2025, states |-> {}],
     facts       |-> EmptyFacts,
     groups      |-> EmptyGroups,
     docs        |-> EmptyDocs,
     saved_diags |-> {}]

-----------------------------------------------------------------------------
\* Structural state constraint keeping TLC exhaustive in < 20s while preserving
\* reachability of every protocol action and edge case.
CleanSnapMix(h, f, d) ==
    /\ (DOMAIN d # {}) => (f["us.diag_mode"] = ABSENT /\ h.states = {})
    /\ (f["us.diag_mode"] # ABSENT) => (h.states = {})

CleanForGroups(h, f, d) ==
    /\ DOMAIN d = {}
    /\ f["us.diag_mode"] = ABSENT
    /\ h.states = {}
    /\ f["us.wages"] = ABSENT

CleanForMultiSnap(h, f, g, d) ==
    /\ g["us.schc"] = 0
    /\ f["us.diag_mode"] = ABSENT
    /\ h.states = {}
    /\ Cardinality(DOMAIN d) <= 1

StateConstraint ==
    LET s1            == saved_snapshots[1]
        savedPresent  == s1.present
        histLen       == Len(history)
        totalSnaps    == (IF savedPresent THEN 1 ELSE 0) + histLen
        hasGrps       == \/ groups["us.schc"] > 0
                         \/ (savedPresent /\ s1.groups["us.schc"] > 0)
                         \/ (\E i \in 1..histLen : history[i].groups["us.schc"] > 0)
    IN
    /\ totalSnaps <= 2
    /\ IF hasGrps THEN
           /\ totalSnaps <= 1
           /\ carryover = <<>>
           /\ CleanForGroups(handle, facts, docs)
           /\ (savedPresent => CleanForGroups(s1.handle, s1.facts, s1.docs))
           /\ (\A i \in 1..histLen : CleanForGroups(history[i].handle, history[i].facts, history[i].docs))
       ELSE IF totalSnaps = 2 \/ Len(carryover) > 0 THEN
           /\ (totalSnaps = 2 => carryover = <<>>)
           /\ (Len(carryover) > 0 => totalSnaps <= 1)
           /\ CleanForMultiSnap(handle, facts, groups, docs)
           /\ (savedPresent => CleanForMultiSnap(s1.handle, s1.facts, s1.groups, s1.docs))
           /\ (\A i \in 1..histLen : CleanForMultiSnap(history[i].handle, history[i].facts, history[i].groups, history[i].docs))
       ELSE IF totalSnaps = 1 THEN
           /\ CleanSnapMix(handle, facts, docs)
           /\ (savedPresent => CleanSnapMix(s1.handle, s1.facts, s1.docs))
           /\ (\A i \in 1..histLen : CleanSnapMix(history[i].handle, history[i].facts, history[i].docs))
       ELSE
           TRUE

-----------------------------------------------------------------------------
Init ==
    /\ handle = [tax_year |-> 2025, states |-> {}]
    /\ facts = EmptyFacts
    /\ groups = EmptyGroups
    /\ docs = EmptyDocs
    /\ diagnostics = ComputeDiagnostics(handle, facts, docs)
    /\ saved_snapshots = [s \in SaveSlots |-> EmptySnapshot]
    /\ history = <<>>
    /\ carryover = <<>>
    /\ last_exported = NoExport
    /\ last_amend = NoAmend
    /\ last_open_ok = TRUE
    /\ last_history_restore_ok = TRUE

\* Session::new_return (crates/t4a-session/src/session.rs).
NewReturn(yr, st) ==
    /\ yr \in TaxYears
    /\ st \in StatesDomain
    /\ LET newHandle == [tax_year |-> yr, states |-> st]
       IN
       /\ handle' = newHandle
       /\ facts' = EmptyFacts
       /\ groups' = EmptyGroups
       /\ docs' = EmptyDocs
       /\ diagnostics' = ComputeDiagnostics(newHandle, EmptyFacts, EmptyDocs)
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<saved_snapshots, history, carryover, last_open_ok, last_history_restore_ok>>

\* Session::set_fact (crates/t4a-session/src/session.rs).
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
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, groups, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>

\* Session::apply_facts (crates/t4a-session/src/session.rs): atomic multi-fact update.
ApplyFacts(pair, val1, val2) ==
    /\ pair \in ApplyFactPairs
    /\ val1 \in FactDomain(pair[1])
    /\ val2 \in FactDomain(pair[2])
    /\ IF (val1 # ABSENT /\ ~FactActive(pair[1], groups))
          \/ (val2 # ABSENT /\ ~FactActive(pair[2], groups)) THEN
           \* Entire batch refused atomically
           UNCHANGED vars
       ELSE
           LET newFacts == [facts EXCEPT ![pair[1]] = val1, ![pair[2]] = val2]
           IN
           /\ facts' = newFacts
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, groups, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>

\* Session::add_group_instance (crates/t4a-model/src/repeat.rs).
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
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, facts, docs, diagnostics, saved_snapshots, history,
                          carryover, last_open_ok, last_history_restore_ok>>

\* Session::remove_group_instance (crates/t4a-model/src/repeat.rs).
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
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>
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
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>
       ELSE IF path = "us.schc.0.vehicle" /\ idx = 0 THEN
           LET newFacts == [facts EXCEPT !["us.schc.0.vehicle.0.miles"] = ABSENT]
               newGroups == [groups EXCEPT !["us.schc.0.vehicle"] = groups["us.schc.0.vehicle"] - 1]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>
       ELSE
           \* path = "us.schc.1.vehicle" /\ idx = 0
           LET newFacts == [facts EXCEPT !["us.schc.1.vehicle.0.miles"] = ABSENT]
               newGroups == [groups EXCEPT !["us.schc.1.vehicle"] = groups["us.schc.1.vehicle"] - 1]
           IN
           /\ facts' = newFacts
           /\ groups' = newGroups
           /\ diagnostics' = ComputeDiagnostics(handle, newFacts, docs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, docs, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>

\* Session::add_document (crates/t4a-session/src/session.rs).
AddDocument(owner) ==
    /\ owner \in Owners
    /\ IF Cardinality(DOMAIN docs) >= MaxDocs THEN
           UNCHANGED vars
       ELSE
           LET newId   == NextFreeDocId(docs)
               newDocs == (newId :> [owner |-> owner]) @@ docs
           IN
           /\ docs' = newDocs
           /\ diagnostics' = ComputeDiagnostics(handle, facts, newDocs)
           /\ last_exported' = NoExport
           /\ last_amend' = NoAmend
           /\ UNCHANGED <<handle, facts, groups, saved_snapshots, history, carryover,
                          last_open_ok, last_history_restore_ok>>

\* Session::update_document_with_owner (crates/t4a-session/src/session.rs).
UpdateDocumentWithOwner(id, newOwner) ==
    /\ id \in DOMAIN docs
    /\ newOwner \in Owners
    /\ LET newDocs == [docs EXCEPT ![id] = [owner |-> newOwner]]
       IN
       /\ docs' = newDocs
       /\ diagnostics' = ComputeDiagnostics(handle, facts, newDocs)
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<handle, facts, groups, saved_snapshots, history, carryover,
                      last_open_ok, last_history_restore_ok>>

\* Session::remove_document (crates/t4a-session/src/session.rs).
RemoveDocument(id) ==
    /\ id \in DOMAIN docs
    /\ LET newDocs == [k \in DOMAIN docs \ {id} |-> docs[k]]
       IN
       /\ docs' = newDocs
       /\ diagnostics' = ComputeDiagnostics(handle, facts, newDocs)
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<handle, facts, groups, saved_snapshots, history, carryover,
                      last_open_ok, last_history_restore_ok>>

\* Session::save_return (crates/t4a-session/src/session.rs).
SaveReturn(slot) ==
    /\ slot \in SaveSlots
    /\ LET snap == [present     |-> TRUE,
                    handle      |-> handle,
                    facts       |-> facts,
                    groups      |-> groups,
                    docs        |-> docs,
                    saved_diags |-> diagnostics]
       IN
       /\ saved_snapshots' = [saved_snapshots EXCEPT ![slot] = snap]
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, history, carryover,
                      last_open_ok, last_history_restore_ok>>

\* Session::open_return (crates/t4a-session/src/session.rs).
OpenReturn(slot) ==
    /\ slot \in SaveSlots
    /\ saved_snapshots[slot].present
    /\ LET snap      == saved_snapshots[slot]
           validGrp  == GroupBoundsHold(snap.groups, snap.facts)
           validDocs == Cardinality(DOMAIN snap.docs) <= MaxDocs
           newDiags  == ComputeDiagnostics(snap.handle, snap.facts, snap.docs)
       IN
       /\ validGrp
       /\ validDocs
       /\ handle' = snap.handle
       /\ facts' = snap.facts
       /\ groups' = snap.groups
       /\ docs' = snap.docs
       /\ diagnostics' = newDiags
       /\ last_open_ok' =
              ( /\ handle' = snap.handle
                /\ facts' = snap.facts
                /\ groups' = snap.groups
                /\ docs' = snap.docs
                /\ newDiags = snap.saved_diags )
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<saved_snapshots, history, carryover, last_history_restore_ok>>

\* HistoryStore::record_snapshot_at (crates/t4a-session/src/history.rs), deduplicated.
AutoSaveSnapshot ==
    IF Len(history) > 0 /\ history[1] = CurrentSnap THEN
        UNCHANGED vars
    ELSE
        LET prepended == <<CurrentSnap>> \o history
            keepLen   == IF Len(prepended) <= MaxHistory THEN Len(prepended) ELSE MaxHistory
        IN
        /\ history' = SubSeq(prepended, 1, keepLen)
        /\ last_exported' = NoExport
        /\ last_amend' = NoAmend
        /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, saved_snapshots,
                       carryover, last_open_ok, last_history_restore_ok>>

\* Session::restore_history_snapshot (crates/t4a-session/src/session.rs).
RestoreHistorySnapshot(idx) ==
    /\ idx \in 1..Len(history)
    /\ LET snap     == history[idx]
           newDiags == ComputeDiagnostics(snap.handle, snap.facts, snap.docs)
       IN
       /\ handle' = snap.handle
       /\ facts' = snap.facts
       /\ groups' = snap.groups
       /\ docs' = snap.docs
       /\ diagnostics' = newDiags
       /\ last_history_restore_ok' =
              ( /\ handle' = snap.handle
                /\ facts' = snap.facts
                /\ groups' = snap.groups
                /\ docs' = snap.docs
                /\ newDiags = snap.saved_diags )
       /\ last_exported' = NoExport
       /\ last_amend' = NoAmend
       /\ UNCHANGED <<saved_snapshots, history, carryover, last_open_ok>>

\* HistoryStore::delete_snapshot (crates/t4a-session/src/history.rs).
DeleteHistorySnapshot(idx) ==
    /\ idx \in 1..Len(history)
    /\ history' = SubSeq(history, 1, idx - 1) \o SubSeq(history, idx + 1, Len(history))
    /\ last_exported' = NoExport
    /\ last_amend' = NoAmend
    /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, saved_snapshots,
                   carryover, last_open_ok, last_history_restore_ok>>

\* CarryoverHistory roll-forward appending strictly non-decreasing tax year.
RollForwardCarryover ==
    IF Len(carryover) >= MaxCarryover
       \/ (Len(carryover) > 0 /\ carryover[Len(carryover)] > handle.tax_year) THEN
        UNCHANGED vars
    ELSE
        /\ carryover' = Append(carryover, handle.tax_year)
        /\ last_exported' = NoExport
        /\ last_amend' = NoAmend
        /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, saved_snapshots,
                       history, last_open_ok, last_history_restore_ok>>

\* Session::compute_amendment (crates/t4a-session/src/amend.rs).
ComputeAmendment ==
    /\ saved_snapshots[1].present
    /\ saved_snapshots[1].handle.tax_year = handle.tax_year
    /\ LET orig == saved_snapshots[1]
           colA == TaxOf(orig.facts)
           colC == TaxOf(facts)
           colB == colC - colA
           taxC == colC
           payC == PayOf(facts, docs)
           owe  == IF taxC > payC THEN taxC - payC ELSE 0
           ovp  == IF payC > taxC THEN payC - taxC ELSE 0
       IN
       /\ last_amend' = [computed       |-> TRUE,
                         tax_year       |-> handle.tax_year,
                         col_a          |-> colA,
                         col_b          |-> colB,
                         col_c          |-> colC,
                         tax_c          |-> taxC,
                         pay_c          |-> payC,
                         amount_you_owe |-> owe,
                         overpayment    |-> ovp]
       /\ last_exported' = NoExport
       /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, saved_snapshots,
                      history, carryover, last_open_ok, last_history_restore_ok>>

\* Session::export_pdf_bytes / validate_filing_export (crates/t4a-session/src/export.rs).
AttemptExportPdf ==
    LET hadBlocker == HasExportBlocker(diagnostics)
        blocked    == hadBlocker \/ (handle.tax_year = 2026)
    IN
    /\ last_exported' = [attempted   |-> TRUE,
                         succeeded   |-> ~blocked,
                         had_blocker |-> hadBlocker,
                         tax_year    |-> handle.tax_year]
    /\ last_amend' = NoAmend
    /\ UNCHANGED <<handle, facts, groups, docs, diagnostics, saved_snapshots,
                   history, carryover, last_open_ok, last_history_restore_ok>>

Next ==
    \/ \E yr \in TaxYears, st \in StatesDomain : NewReturn(yr, st)
    \/ \E id \in FactIds : \E val \in FactDomain(id) : SetFact(id, val)
    \/ \E pair \in ApplyFactPairs : \E v1 \in FactDomain(pair[1]), v2 \in FactDomain(pair[2]) :
          ApplyFacts(pair, v1, v2)
    \/ \E path \in GroupPaths : AddGroupInstance(path)
    \/ \E path \in GroupPaths : \E idx \in 0..(GroupMax(path) - 1) : RemoveGroupInstance(path, idx)
    \/ \E owner \in Owners : AddDocument(owner)
    \/ \E id \in DOMAIN docs : \E newOwner \in Owners : UpdateDocumentWithOwner(id, newOwner)
    \/ \E id \in DOMAIN docs : RemoveDocument(id)
    \/ \E slot \in SaveSlots : SaveReturn(slot)
    \/ \E slot \in SaveSlots : OpenReturn(slot)
    \/ AutoSaveSnapshot
    \/ \E idx \in 1..Len(history) : RestoreHistorySnapshot(idx)
    \/ \E idx \in 1..Len(history) : DeleteHistorySnapshot(idx)
    \/ RollForwardCarryover
    \/ ComputeAmendment
    \/ AttemptExportPdf

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* Invariants

TypeOK ==
    /\ handle.tax_year \in TaxYears
    /\ handle.states \in StatesDomain
    /\ DOMAIN facts = FactIds
    /\ \A id \in FactIds : facts[id] \in FactDomain(id)
    /\ DOMAIN groups = GroupPaths
    /\ DOMAIN docs \subseteq DocIds
    /\ Cardinality(DOMAIN docs) <= MaxDocs
    /\ \A id \in DOMAIN docs : docs[id].owner \in Owners
    /\ diagnostics \subseteq DiagIds
    /\ Len(history) <= MaxHistory
    /\ Len(carryover) <= MaxCarryover
    /\ last_exported.attempted \in BOOLEAN
    /\ last_exported.succeeded \in BOOLEAN
    /\ last_exported.had_blocker \in BOOLEAN
    /\ last_exported.tax_year \in TaxYears
    /\ last_amend.computed \in BOOLEAN
    /\ last_amend.tax_year \in TaxYears
    /\ last_open_ok \in BOOLEAN
    /\ last_history_restore_ok \in BOOLEAN

ExportRefusesUnsupportedAndErrors ==
    /\ (last_exported.attempted /\ last_exported.had_blocker)
         => ~last_exported.succeeded
    /\ last_exported.succeeded => ~last_exported.had_blocker

Ty2026ExportAlwaysBlocked ==
    /\ (last_exported.attempted /\ last_exported.tax_year = 2026)
         => ~last_exported.succeeded
    /\ last_exported.succeeded => last_exported.tax_year = 2025

SaveOpenEquivalence ==
    /\ last_open_ok = TRUE
    /\ \A slot \in SaveSlots :
          saved_snapshots[slot].present =>
              LET snap == saved_snapshots[slot]
              IN
              /\ snap.saved_diags = ComputeDiagnostics(snap.handle, snap.facts, snap.docs)
              /\ GroupBoundsHold(snap.groups, snap.facts)
              /\ Cardinality(DOMAIN snap.docs) <= MaxDocs

HistoryRestoreSoundness ==
    /\ last_history_restore_ok = TRUE
    /\ Len(history) <= MaxHistory
    /\ \A i \in 1..Len(history) :
          LET snap == history[i]
          IN
          /\ snap.saved_diags = ComputeDiagnostics(snap.handle, snap.facts, snap.docs)
          /\ GroupBoundsHold(snap.groups, snap.facts)
          /\ Cardinality(DOMAIN snap.docs) <= MaxDocs
          /\ \A id \in DOMAIN snap.docs : snap.docs[id].owner \in Owners
    /\ \A i \in 1..(Len(history) - 1) : history[i] # history[i + 1]

RepeatGroupBoundsRespected ==
    GroupBoundsHold(groups, facts)

AmendmentConservation ==
    last_amend.computed =>
        /\ last_amend.col_b = last_amend.col_c - last_amend.col_a
        /\ last_amend.amount_you_owe >= 0
        /\ last_amend.overpayment >= 0
        /\ (last_amend.amount_you_owe = 0 \/ last_amend.overpayment = 0)
        /\ last_amend.amount_you_owe - last_amend.overpayment = last_amend.tax_c - last_amend.pay_c

CarryoverHistoryValid ==
    /\ Len(carryover) <= MaxCarryover
    /\ \A i \in 1..Len(carryover) : carryover[i] \in TaxYears
    /\ \A i \in 1..(Len(carryover) - 1) : carryover[i] <= carryover[i + 1]
=============================================================================
