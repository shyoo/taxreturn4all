# TLA+ Formal Verification Specifications

Bounded-state-space TLA+ models for the core fact-graph engine (`t4a_graph::Graph`) and session lifecycle (`t4a_session::Session`), verified exhaustively with TLC.

## Specifications

- **`FactGraph.tla` / `FactGraph.cfg`** — Models `crates/t4a-graph/src/graph.rs` and `crates/t4a-graph/src/context.rs` (`values`, `diagnostics`, `topo_order`, `reverse`, `wildcard_reverse`, `pending_sources` deferred batch buffer, `explicit_derived_overrides` and `mask_self` semantics on self-reading derived node `d.self_acc`, incremental `set_value` / `propagate_inputs`, and cold `recompute_all`).
  - Constants: `MaxDocs = 2`, `MaxPending = 2`.
  - Actions: `SetFact`, `ClearFact`, `AddWildcardFact`, `SetDerivedOverride`, `ClearDerivedOverride`, `SetInputDeferred`, `RemoveInputDeferred`, `PropagateInputs`, `RecomputeAll`.
  - Verified invariants: `TypeOK`, `IncrementalMatchesFull` (when `pending_sources = {}`), `TopoRespectsDeps`, `NoGhostDiagnostics` (when `pending_sources = {}`), `OverrideMaskingSoundness`, `DeferredBufferTypeOK`.
- **`SessionSafety.tla` / `SessionSafety.cfg`** — Models `crates/t4a-session/src/{session,export,history,amend}.rs` and `t4a_model::repeat` (`handle` with `tax_year \in {2025, 2026}`, `facts`, `groups`, `docs` map with owner in `{"taxpayer", "spouse"}`, `diagnostics`, `saved_snapshots`, bounded deduplicated `history` store, strictly non-decreasing `carryover` history, `last_exported`, `last_amend`, `last_open_ok`, `last_history_restore_ok`).
  - Constants: `MaxSchC = 2`, `MaxVehicles = 1`, `MaxDocs = 2`, `MaxHistory = 2`, `MaxCarryover = 2`.
  - State constraint: `StateConstraint` caps combined saved/history snapshots (`<= 2`) and separates orthogonal feature combinations (`groups`, `docs`, `diag_mode`, `states`, `carryover`) while preserving 100% action coverage of every protocol transition.
  - Actions: `NewReturn`, `SetFact`, `ApplyFacts`, `AddGroupInstance`, `RemoveGroupInstance`, `AddDocument`, `UpdateDocumentWithOwner`, `RemoveDocument`, `SaveReturn`, `OpenReturn`, `AutoSaveSnapshot`, `RestoreHistorySnapshot`, `DeleteHistorySnapshot`, `RollForwardCarryover`, `ComputeAmendment`, `AttemptExportPdf`.
  - Verified invariants: `TypeOK`, `ExportRefusesUnsupportedAndErrors`, `Ty2026ExportAlwaysBlocked`, `SaveOpenEquivalence`, `HistoryRestoreSoundness`, `RepeatGroupBoundsRespected`, `AmendmentConservation`, `CarryoverHistoryValid`.

## Running TLC

From the repository root via `xtask`:

```powershell
cargo xtask verify-formal --tla
# or run Z3 + TLA+ TLC + Lean 4 together:
cargo xtask verify-formal --all
```

Or invoke TLC directly from `formal/tla/` (use JDK 21 in `$env:JAVA_HOME` on Windows if `PATH` resolves JRE 8 first):

```powershell
& "$env:JAVA_HOME\bin\java.exe" -cp "..\.cache\tla2tools.jar" tlc2.TLC -workers auto -metadir states -cleanup -config FactGraph.cfg FactGraph.tla
& "$env:JAVA_HOME\bin\java.exe" -cp "..\.cache\tla2tools.jar" tlc2.TLC -workers auto -metadir states -cleanup -config SessionSafety.cfg SessionSafety.tla
```

## Verified TLC Results

TLC2 Version 2026.12.27.014309 (rev: `52a6ba2`), `-workers auto -metadir states -cleanup` on OpenJDK 21.0.13.1 (20 workers):

| Spec | States Generated | Distinct States | Search Depth | Time | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| `FactGraph.tla` (`MaxDocs = 2, MaxPending = 2`) | 3,721,153 | 289,536 | 13 | 13s | Model checking completed. No error has been found. |
| `SessionSafety.tla` (`MaxSchC = 2, MaxVehicles = 1, MaxDocs = 2, MaxHistory = 2, MaxCarryover = 2`, `StateConstraint`) | 4,055,377 | 78,248 | 19 | 05s | Model checking completed. No error has been found. |
