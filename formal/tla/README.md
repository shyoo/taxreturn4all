# TLA+ Formal Verification Specifications

Bounded-state-space TLA+ models for the core fact-graph engine (`t4a_graph::Graph`) and session lifecycle (`t4a_session::Session`), verified exhaustively with TLC.

## Specifications

- **`FactGraph.tla` / `FactGraph.cfg`** — Models `crates/t4a-graph/src/graph.rs` (`values`, `diagnostics`, `topo_order`, `reverse`, `wildcard_reverse`, incremental `set_value` propagation, and cold `recompute_all`).
  - Actions: `SetFact`, `ClearFact`, `AddWildcardFact`, `RecomputeAll`.
  - Verified invariants: `TypeOK`, `IncrementalMatchesFull`, `TopoRespectsDeps`, `NoGhostDiagnostics`.
- **`SessionSafety.tla` / `SessionSafety.cfg`** — Models `crates/t4a-session/src/session.rs`, `export.rs`, and `t4a_model::repeat` (`handle`, `facts`, `groups`, `diagnostics`, `saved_snapshots`, `last_exported`).
  - Actions: `NewReturn`, `SetFact`, `AddGroupInstance`, `RemoveGroupInstance`, `SaveReturn`, `OpenReturn`, `AttemptExportPdf`.
  - Verified invariants: `TypeOK`, `ExportRefusesUnsupportedAndErrors`, `SaveOpenEquivalence`, `RepeatGroupBoundsRespected`.

## Running TLC

From the repository root via `xtask`:

```powershell
cargo xtask verify-formal --tla
# or run Z3 + TLA+ TLC + Lean 4 together:
cargo xtask verify-formal --all
```

Or invoke TLC directly from `formal/tla/`:

```powershell
java -cp "..\..\formal\.cache\tla2tools.jar" tlc2.TLC -workers auto -metadir states FactGraph.tla
java -cp "..\..\formal\.cache\tla2tools.jar" tlc2.TLC -workers auto -metadir states SessionSafety.tla
```

## Verified TLC Results

TLC2 Version 2.19 (08 August 2024, rev `5a47802`), `-workers auto -metadir states`:

| Spec | States Generated | Distinct States | Search Depth | Time | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| `FactGraph.tla` (`MaxDocs = 2`) | 6,801 | 400 | 7 | 00s | Model checking completed. No error has been found. |
| `SessionSafety.tla` (`MaxSchC = 2, MaxVehicles = 1`) | 20,006,353 | 800,316 | 26 | 06s | Model checking completed. No error has been found. |
