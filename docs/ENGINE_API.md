# Engine ↔ UI contract (v0)

The desktop app talks to the engine only through these 22 commands (Tauri `invoke`), all JSON. The
engine crates own the Rust types (`t4a-session`, `t4a-state`, `t4a-import`); the frontend mirrors
them in [`app/src/lib/engine/types.ts`](../app/src/lib/engine/types.ts). `app/src-tauri/src/lib.rs`
wires all 22 commands directly to `Mutex<t4a_session::Session>`; `MockEngine` (`app/src/lib/engine/mock.ts`)
implements the same contract for standalone browser development and Vitest unit tests.

Money crosses the boundary as a decimal string (`"1234.56"`), never a JS number.

| Command | Request | Response |
|---|---|---|
| `new_return` | `{ tax_year: 2025, states: ["ca"] }` | `ReturnHandle` |
| `open_return` / `save_return` | `{ path, passphrase?, resume? }` (`resume` on save only) | `ReturnHandle` / `{}` |
| `set_fact` | `{ id: FactId, value: FactValue \| null }` | `Delta` |
| `add_document` / `remove_document` | `{ kind: "w2" \| "1099-int" \| ..., owner?, data: { [box]: string } }` / `{ doc_id }` | `Delta` |
| `get_interview` | `{ section? }` | `InterviewPage` |
| `get_form` | `{ form: "us.f1040" }` | `FormView` |
| `explain` | `{ id: LineId }` | `Explanation` |
| `get_summary` | `{}` | `Summary` |
| `get_diagnostics` | `{}` | `Diagnostic[]` |
| `export_pdf` | `{ path }` | `ExportPdfResult` (`{ pages, forms: string[] }`) |
| `get_documents` / `update_document` | `{}` / `{ doc_id, data: { [box]: string } }` | `TaxDocument[]` / `Delta` |
| `add_group_instance` | `{ group: string }` | `GroupChange` |
| `remove_group_instance` | `{ group: string, index: number }` | `GroupChange` |
| `list_jurisdictions` | `{ tax_year?: number }` | `StateMeta[]` |
| `list_forms` | `{}` | `StateFormMeta[]` |
| `import_1099b_csv` | `{ path, start_index?, wash_sale_reviewed? }` | `Import1099bResult` |
| `import_prior_return` | `{ path, passphrase? }` | `ImportPriorReturnResult` |
| `compare_prior_return` | `{ path, passphrase? }` | `YearOverYearComparison` |
| `preview_pdf_documents` | `{ path }` | `PdfDocumentPreviewResult` |

Filing export uses the current `get_diagnostics` result: every Error or Unsupported
blocks the entire Federal/state package before PDF resources are read or the destination
is opened. Refusals include all blocking messages, affected fact IDs and available
citations. Warning and Info diagnostics do not block. The CLI `pdf` command and the
parity harness use this same Session exporter. Credit form identity/completeness
checks remain additional export requirements.

Calculation, explanations and saving remain available with blockers. Scenario
`expected_unsupported` and `recorded_only` annotations describe test evidence; they
never waive filing checks. Declared required forms without registered rules also
block; these requirements and their source citations persist in the optional
`required_forms` map in saved returns (older files default to an empty map). This
is a rule-presence check, not proof of complete form or PDF support. Resolving all
diagnostics is necessary for export, not a certification of a complete return.

Shapes:

```ts
type FactId = string;           // e.g. "us.filing_status", "us.w2.0.box1"
type LineId = string;           // see docs/CONVENTIONS.md#line-identifiers
type FactValue = string | boolean | number /* integers only: counts, years */ | { date: string };

interface ResumeState {
  screen?: string;
  interview_section?: string;
  guided_stage?: string;
  personal_step?: number;
  topic?: string;
  documents_section?: string;
  form?: string;
  selected_instances?: Record<string, number>;
  completed_sections?: string[];
  skipped_topics?: string[];
}

interface ReturnHandle {
  id: string;
  tax_year: number;
  states: string[];
  resume?: ResumeState | null;
}

interface Delta {               // returned by every mutation, so the UI updates without refetching
  changed: { id: LineId; value: string | null }[];
  summary: Summary;
  diagnostics_changed: boolean;
}
interface Summary {
  jurisdictions: { id: "us" | string; label: string; refund_or_owed: string /* +refund, -owed */;
                   total_tax: string; agi?: string }[];
}
interface InterviewPage {
  section: string; title: string; progress: { done: number; total: number };
  questions: Question[];        // only those relevant given current facts
  groups: RepeatGroup[];        // "add another" lists in this section (always present)
  next?: string; prev?: string;
}
interface Question {
  fact: FactId; kind: "money" | "bool" | "choice" | "text" | "date" | "count" | "document";
  label: string; help?: string; choices?: { value: string; label: string }[];
  value: FactValue | null; required: boolean; citation?: string;
  stage?: string; topic?: string; order?: number; advanced?: boolean;
}
interface FormView { form: string; title: string; lines: { id: LineId; label: string;
                     value: string | null; computed: boolean }[] }
interface Explanation {
  id: LineId; label: string; value: string | null;
  formula: string;              // human-readable, e.g. "line 9 − line 10"
  inputs: { id: LineId; label: string; value: string | null }[];
  citations: { text: string; url?: string }[];
}
interface Diagnostic { severity: "error" | "warning" | "info" | "unsupported";
                       message: string; ids: string[]; citation?: string }
```

See [`app/src/lib/engine/types.ts`](../app/src/lib/engine/types.ts) for the canonical TypeScript
mirrors of `StateMeta`, `StateFormMeta`, `Import1099bResult`, `ImportPriorReturnResult`,
`YearOverYearComparison`, and `PdfDocumentPreviewResult`.

## Repeatable groups ("add another" lists)

The engine owns five groups. Their limits reflect the implemented interview and form rows; adding past one is refused, never silently dropped.

| `kind` | `group` path | Label | `max` | Owns facts |
|---|---|---|---|---|
| `us.person` | `us.person` | Household person | 4 | `us.person.<i>.*`, `id.dependent.<i>.*`, `ca.ftb3532.person.<i>.*` |
| `us.edu.student` | `us.edu.student` | Student | 5 | `us.edu.student.<i>.*`, `id.edu.student.<i>.*` (incl. both institutions) |
| `us.schc` | `us.schc` | Business | 5 | `us.schc.<i>.*` (incl. its vehicles), `us.f7206.<i>.*` |
| `us.schc.vehicle` | `us.schc.<b>.vehicle` | Vehicle | 1 | `us.schc.<b>.vehicle.<i>.*` |
| `us.rental.property` | `us.rental.property` | Rental property | 3 | `us.rental.property.<i>.*`, `ca.rental.property.<i>.*`, `ca.ftb3885a.<i>.*` |

Household templates become concrete questions for each added person, including
relationship/citizenship choices, first/last name and identifier. A person's FTB 3532
days appear in that person's Federal interview card while the schedule's marital
status and optional person selector remain on the California page. Older saves and
scenarios infer household entries from their existing facts. Removal shifts their
identity and days together and reindexes an explicit `ca.ftb3532.qualifying_person`;
removing its selected person refuses until the selection is reassigned or cleared.
The four-entry interview limit is a UI/output limit, not a dependency eligibility rule.
California dependent and CalEITC count confirmations remain explicit inputs; review
those aggregate answers after changing the household. PDF identity-row completeness
is a separate open boundary in `research/P07-HOUSEHOLD-2025.md`.

Fact ids are unchanged (`us.schc.1.exp.l8` is business 2's line 8). A group's questions are
never in `InterviewPage.questions`; they appear only under an added instance, each still
filtered by its own condition (a student's eligibility confirmations, identity and school
fields appear once that student has adjusted expenses). Questions of instances that are not
added are not counted in `progress`. Filer-level questions (`us.edu.residency_confirmed`,
`us.edu.filer_*`) stay in `questions`.

```ts
interface RepeatGroup {
  group: string;                // concrete path to pass to add/remove: "us.schc.1.vehicle"
  kind: "us.person" | "us.edu.student" | "us.schc" | "us.schc.vehicle" | "us.rental.property";
  label: string; help: string; citation: string;
  count: number; max: number; can_add: boolean;   // can_add = count < max
  instances: RepeatInstance[];  // indexes 0..count-1, dense
}
interface RepeatInstance {
  index: number;                // zero-based; facts use it
  id: string;                   // `${group}.${index}`: "us.schc.1", "us.schc.1.vehicle.0"
  title: string;                // "Business 2"
  questions: Question[];        // this entry's relevant questions (not its nested groups')
  groups: RepeatGroup[];        // nested lists: a business has one vehicle group; else []
  removable: boolean;           // false while blocked_by is non-empty
  blocked_by: FactId[];         // facts selecting this entry, e.g. "us.1099-nec.0.box1"
}
interface GroupChange { group: string; index: number /* added or removed */; delta: Delta }
```

Example page fragment after adding one business and its vehicle:

```json
{ "group": "us.schc", "kind": "us.schc", "label": "Business", "help": "…", "citation": "i1040sc (2025) p.3, Line A: …",
  "count": 1, "max": 5, "can_add": true,
  "instances": [ { "index": 0, "id": "us.schc.0", "title": "Business 1", "questions": [ … ],
    "removable": true, "blocked_by": [],
    "groups": [ { "group": "us.schc.0.vehicle", "kind": "us.schc.vehicle", "label": "Vehicle", "help": "…",
      "citation": "…", "count": 1, "max": 1, "can_add": false,
      "instances": [ { "index": 0, "id": "us.schc.0.vehicle.0", "title": "Vehicle 1", "questions": [ … ],
        "groups": [], "removable": true, "blocked_by": [] } ] } ] } ] }
```

Semantics:

- `add_group_instance` appends an empty entry and returns its index. Errors: unknown path,
  `max` reached, or a vehicle for a business that has not been added.
- `set_fact` with a non-null value for an entry that has not been added fails with code
  `invalid_group`; clearing (`null`) is always allowed. Add first, then answer.
- `remove_group_instance` deletes every fact the entry owns (including a business's
  vehicles and Form 7206 premiums, or a student's identity and school data), then moves
  each later entry down one index with all of its facts and nested vehicles, so nothing is
  left behind or attached to a different person or business. 1099-NEC/1099-K
  `us.<kind>.<n>.schc` business selections pointing past the removed business are
  decremented. Removal is refused while a document still selects the entry (`blocked_by`);
  a 1099-NEC/1099-K with no `schc` answer selects business index 0, as the rules read it.
  Re-fetch `get_interview` after a change: indexes, ids and titles of later entries shift.
- `us.<kind>.<n>.schc` is a `count` question; send an integer.
- `remove_document` also deletes facts entered against that document (`us.<kind>.<n>.*`)
  and moves later documents' facts of the same kind down one position.
- Command errors are `{ code, message }`; group errors use code `invalid_group`.

Save files gain an optional `groups` map of added counts per path, e.g.
`{ "us.edu.student": 1, "us.schc": 2, "us.schc.1.vehicle": 1 }`, so empty entries survive
save/open. Older saves have none: an entry is active if any of its facts is present, or if
a document selects it, so a gap (only student 3 answered) lists students 1-3. A saved count
above `max` or for an unknown path fails `open_return`.

