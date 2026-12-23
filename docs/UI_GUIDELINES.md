# Tax Return 4 All — General UI Guidelines

Authoritative component-craft rules for every screen, form, dialog, and panel under `app/`.
Referenced by [`AGENTS.md`](../AGENTS.md), [`docs/UX_AUDIT.md`](UX_AUDIT.md), and the
`/ui-craft` skill ([`.claude/skills/ui-craft/SKILL.md`](../.claude/skills/ui-craft/SKILL.md),
[`.agents/skills/ui-craft/SKILL.md`](../.agents/skills/ui-craft/SKILL.md)).

Apply these rules proactively whenever creating or modifying Svelte UI — not just on one form
(like W-2), but consistently across every form, importer, interview step, and settings view.

---

## 0. Core Philosophy: Make It Hard to Make a Mistake (Poka-Yoke)

Preventing user omissions and silent misentries is the primary design philosophy of Tax Return 4 All.
Whenever designing or reviewing a flow, ask *"How could a careful taxpayer accidentally enter the
wrong number or leave something out here?"* and prevent it structurally:

1. **Proactive plausibility warnings with 1-click recovery:** When an entry looks incomplete or
   contradictory (e.g., a single Form 1098 with unusually low Box 1 interest relative to Box 2
   principal or a lone Box 11 acquisition date suggesting a mid-year servicing transfer), flag it
   calmly inline and offer a direct 1-click action (`Add 2nd Form 1098`, `Use $…`, `Fix issue →`).
2. **Clarifying Yes/No gates for trap-prone inputs:** Gate easily misunderstood or easy-to-forget
   situations behind explicit plain-English `<YesNoGate>` prompts (e.g., *"Was this mortgage
   transferred to a new servicer or refinanced?"*, *"Did you sell or exchange investments inside
   your HSA?"*, *"Did you pay discount points?"*).
3. **Source-first copy & lookalike warnings (Rule 5c):** Always state inline *where* to get the
   figure (exact prior-year form + line number or custodian statement) and warn against common
   lookalikes (e.g., unrealized gains vs realized sales, carryover vs `-$3,000` annual cap).
4. **Complete by default (multi-form imports & roll-forwards):** Extract every nonzero section of
   consolidated documents in one pass by default and roll forward prior-year carryovers/schedules
   automatically so users never miss sibling forms.

---

## 1. Never Stretch Inputs or Action Buttons Edge-to-Edge Without a Clear Reason

- **Default rule:** Do **not** put `width: 100%` on a text input, money input, code input, file
  picker, path field, search field, or **standalone action button** (such as `Add another business`)
  across a wide desktop card (`>= 600px`) unless the content genuinely needs full width (e.g.,
  multi-line JSON textareas, full-width code viewers, or explicit selectable option cards).
- **Watch out for flex-column button stretching:** Inside `display: flex; flex-direction: column`,
  the default `align-items: stretch` silently stretches bare `<button>` children 100% edge-to-edge.
  Always place action buttons inside an inline row (`display: flex; align-items: center`) or set
  `align-self: flex-start`.
- **12-column grid rule for `<QuestionRenderer>` (CRITICAL):** `QuestionRenderer.svelte` applies
  `grid-column: span var(--q-span, 12)` (`2`–`12`) assuming a **12-column parent grid**. **NEVER**
  wrap `<QuestionRenderer>` inside `grid-template-columns: repeat(auto-fit, ...)` or
  `repeat(auto-fill, ...)` — putting `span 4`/`span 6` items in a 3-track `auto-fit` grid collapses
  every question into a 100%-wide stretched single column! Always use
  `grid-template-columns: repeat(12, minmax(0, 1fr))` on desktop (collapsing to `1fr` at
  `max-width: 720px`) AND keep semantic `max-width` bounds on `.text-field` and `MoneyInput`.
- **Size controls proportionally to expected data:**
  - 2-letter state codes / ZIP / short codes: `5rem–7rem` (`~80–112px`, `span 2`)
  - 6-digit NAICS / SSN / EIN / dates / currency amounts / counts: `max-width: 12rem–16rem`
    (`span 3–4`, 3 columns on wide desktop)
  - General single-line text, short notes, search queries, file pickers, and local paths:
    `max-width: 24rem–30rem` paired inline with their action button (`Browse...`, `Scan PDF`, `Extract`)
- **Anti-pattern to avoid:** Giving single currency boxes, 6-digit NAICS codes, short selects, or
  `Add another ...` buttons full-card width so a `$0.00` box or button spans 750–900px left-to-right.

## 2. Prefer Compact, Single-Line Horizontal Rows

- Keep `label + control + primary/browse action` on **one compact horizontal line** on desktop
  when there are 1–2 inputs, wrapping gracefully on mobile (`<= 640px`).
- **Anti-pattern to avoid:** Stacking `Label` (line 1) → `Full-width stretched input` (line 2) →
  `Lonely primary button` (line 3) for every file import or note field.
- **Tight vertical rhythm:** Eliminate dead empty whitespace between titles, headers, and form
  bodies. Use `--space-2` to `--space-3-5` gaps and `--space-3` to `--space-4` card padding so
  common forms fit comfortably without needless scrolling.

## 3. Avoid Box-in-Box Nesting

- Use **at most one bordered card surface** (`--bg-surface` + `1px solid --border-subtle`) per
  logical panel.
- **Never nest bordered boxes inside cards** for individual form fields (`.box` should have
  `border: none; background: transparent`), sub-sections, result previews, or floating tab wells.
- Separate logical groups inside a card with **hairline dividers** (`border-top: 1px solid var(--border-subtle)`)
  and muted uppercase section headings (`11px`, `letter-spacing: 0.05em`), not nested mini-cards.
- Prefer **flat underline tabs** (active bottom border on a shared hairline baseline) over sunken
  box-in-box segmented wells floating under headings.
- **Repeat-group tab anatomy (`RepeatGroupList.svelte`):** Multi-item groups (Businesses, Rental
  Properties, Dependents, Students, Vehicles) MUST render populated items as **flat underline tabs**
  (`role="tablist"` / `role="tab"`, hairline bottom border) followed immediately on the same row by
  a compact **`[+]`** add button (`<Icon name="plus" />`, `aria-label="Add another …"`). **Never**
  place destructive `Remove` buttons inside tabs; place `Remove` (with `<Icon name="trash" />`)
  inside the active item's panel header/footer instead.

## 4. Put Back Navigation at the Top — Never Mid-Page

- When entering a dedicated detail/editor view (e.g., editing a Form W-2, 1099, 1098, or an open
  interview topic such as Schedule C or Rental Properties), hide **all** parent overview headers
  and intro banners (`IncomeHub`, `TopicHub`, `DocumentsView`) so the `← Back` button never floats
  awkwardly mid-page below overview copy.
- Place `← Back to …` cleanly at the **top-left** of the view header (paired with `<Icon name="arrowLeft" />`),
  followed directly by the detail title and right-aligned mode tabs on a single unified header bar.

## 4b. No Inline Expansion — Add/Edit a Record in a Modal or a Dedicated Page (Owner Rule)

⛔ **Owner decision, non-negotiable.** Clicking **Add** (or **Edit**) for a record — a tax document
(W-2, 1099, 1098…), a crypto / non-1099-B sale, a donation item, a lot, an asset, any entry with its
own set of fields — must open a **separate surface**:

- a **modal dialog** (`role="dialog"` + `aria-modal="true"`, labelled by its title, `Escape` /
  `Cancel` discard, explicit primary `Save`), or
- a **dedicated page/view** that replaces the current one (`DocumentsView`'s per-form editor, opened
  via `appState.open…`), with `← Back` at the top (Rule 4).

**Never** insert the record's editor **inline in the middle of the existing page** — not below the
Add button, not as a tab panel that appears between sections, not appended under a catalog or list.
An inline editor pushes everything after it down, buries the next section, and mixes "the list of
what I entered" with "the form I'm filling in". The page itself shows only a **compact list of saved
records** (one hairline row each: label, key amount, status, `Edit` + trash `Remove`) and the Add
buttons.

- Add buttons that open a modal carry `aria-haspopup="dialog"`; Add buttons that navigate call an
  `appState.open…` method. `ui_guidelines.spec.ts` fails the build on any other Add button in
  `components/guided/*`, `TopicHub.svelte`, or `IncomeHub.svelte`, and on any `[+]` inside a record
  tablist there.
- Every new Add flow gets an E2E call to `expectOpensSeparateSurface()` (`app/e2e/driver.ts`), which
  measures that a modal opened (or the view changed) **and** that no later page content moved.
- **Not covered by this rule:** progressive disclosure of a few related questions behind a Yes/No gate
  (`YesNoGate`), help/example disclosures, and `RepeatGroupList` instance tabs when the repeat group
  *is* the main content of its own dedicated step/topic view (Rule 3).
- Reference implementations: `CapitalSaleDialog.svelte` (modal) and `DocumentsView.svelte`
  (dedicated per-form page).

## 5. Keep Metadata Calm and Use Slide Switch Toggles for Binary Settings

- **Restraint on status badges:** Do not dump rows of boxed status pills inside cards
  (`Provider: X | PII Masking: ON | MCP Access: Off`), especially inactive `"Off"` badges that
  add visual noise without actionable value.
- Show only high-signal active context as quiet inline metadata (e.g., active provider/model text;
  omit optional flags like `MCP Access` from inline summaries unless explicitly enabled).
- **Use slide switch toggle buttons** (`<input type="checkbox" role="switch" class="t4a-switch" />`
  from `app/src/lib/styles/tokens.css`) for binary on/off preferences and feature toggles
  (e.g., `PII Masking`, `MCP Access`) instead of read-only status badges
  or bulky checkbox boxes. Keeping `<input type="checkbox" role="switch">` preserves native
  keyboard (`Space`), screen-reader switch semantics, and Playwright `.check()`/`.uncheck()` support.
- **Keep human-verified attestation & completion boxes as green checkboxes** (`<input type="checkbox" class="t4a-checkbox is-verified" />`,
  no `role="switch"`) whenever the taxpayer explicitly verifies accuracy or marks an open-ended
  section complete (such as 1099-B basis/holding-period & wash-sale review, 1099-DIV/INT foreign
  tax creditability confirmation, and `Mark completed`).
- **Keep official paper tax-form checkboxes as standard checkboxes** (`<input type="checkbox" class="t4a-checkbox" />`,
  no `role="switch"`) when mirroring physical checkboxes on an IRS or state form (such as Form W-2
  Box 13: `Statutory employee`, `Retirement plan`, `Third-party sick pay`).

## 5b. Actionable Attention Warnings (Never Show an Unexplained Sidebar `!`)

- **Single source of truth:** Whenever **any** left-pane navigation node (`Personal & Family` + Steps
  1–5, `Wages & Income`, `Deductions & Credits`, `Other Taxes`, any State Return, or `Tax Documents →
  Income / Deductions & Credits`) shows `Needs attention` (`status === 'attention'`), opening that
  node **must** immediately render `<AttentionBanner>` explaining in plain English (via
  `sanitizeDiagnosticMessage`, zero raw fact IDs) *what* needs attention, *where* to fix it, and a
  1-click action button (`Fix issue →`, `Open document →`, or `Go to Step X →`).
- **Include hidden/advanced & routed facts:** Topic-level attribution (`topicBlockingDiagnostics`
  and `stageAttentionItems` in `app/src/lib/engine/progress.ts`) must inspect *all* questions in
  the topic (including `advanced: true` facts such as `us.hsa.*.year_end_value`), group prefixes,
  CA Schedule P, `capital-sale`/`1099-b` missing basis, and `resolveFactTarget`-routed diagnostics
  so sidebar dots and in-view topic cards can never disagree.
- **Never show `"Not needed"` on a topic with an error:** Any topic card, walkthrough header, or
  detail footer with a blocking diagnostic must use `canSkipTopic(hasRealActivity, topicIssues)`,
  display `<ProgressDot status="attention" />` + a `Needs attention` badge + `Review →`, and hide
  `"Not needed"` (both the skip button and the skipped state).
- **Consistent red needs-fix highlighting:** Use semantic red tokens (`--error`, `--error-bg`,
  `--error-border`, `--error-ring` — `#b91c1c` light / `#f87171` dark) for *every* needs-fix /
  attention indicator — `ProgressDot` (`attention`), `AttentionBanner`, `TopicHub` cards/badges,
  `QuestionRenderer` `.has-attention`, `DocumentsView` `.box-attention` / `.has-attention`, saved
  rows, and modal fix banners/fields (`Sidebar` & `MobileNavBar` review badges too). Apply
  `.t4a-field-attention` + `.t4a-field-error` on custom field wrappers and pass `invalid={true}`
  to `MoneyInput` / `DateInput` so the exact offending label, input border/tint, and unchecked
  verification checkbox stand out in red (never leaving blank required cost basis or missing fields
  unmarked). Reserve amber (`--owed*`) strictly for *tax balance owed* displays and non-error saving
  states.
- **Guardrails:** Enforced by `assertAttentionActionabilityInvariant` in `progress.spec.ts`, static
  wiring & red-token checks in `ui_guidelines.spec.ts`, component tests in `TopicHub.svelte.spec.ts`
  and `CapitalSaleDialog.svelte.spec.ts`, and end-to-end Playwright assertions in
  `interview_ux_audit.spec.ts`.

## 5c. Source-First Questions: Always Tell the User Where to Get the Information

- **Default rule:** Until the user is explicitly typing straight from a labeled tax-form box
  (e.g., Form W-2 Box 1 or Form 1099-INT Box 1), every non-obvious question **must** state inline
  **where to get that information** — the exact prior-year form and line number, the custodian
  statement, or a 1-click import option.
- **Never ask for *this year's* computed line as an input:** When filling out a TY2025 return, do
  **not** label an input `"Schedule D (540), Line 6"` without anchoring the user to their **2024**
  return (or worksheet). Either ask for the exact **prior-year** lines and compute the carryover
  automatically, or explicitly direct the user to *"Line 8 of your prior-year Carryover Worksheet"*
  with a concrete worked example.
- **Explain the difference from common lookalikes:** Call out frequent traps inline (e.g., a
  carryover is the unused leftover *above* the `-$3,000` annual deduction, and W-2 Box 12 Code W
  HSA contributions are already handled automatically on Schedule CA).
- **Prefer automatic roll-forward & progressive disclosure:** When a prior-year `.t4a` carries the
  answer, import it automatically; when a question doesn't apply (e.g., `$0` federal carryover and
  no state carryover), collapse it behind a plain-English disclosure.

## 6. Use Code-Native Pictograms on Key Actions

- Always pair destructive actions (`Delete this W-2`, `Delete this Document`, `Delete`, `Remove`)
  with a crisp SVG trash-can pictogram (`<Icon name="trash" size={14} />`) from
  `app/src/lib/components/Icon.svelte`.
- Pair directional/utility actions (`Back`, `Settings`, `Search`, `Save`, `Undo`) with matching
  `Icon.svelte` pictograms (`arrowLeft`, `settings`, `search`, `save`, `undo`) — never raw emoji.
- Keep `<Icon>` `aria-hidden="true"` so button accessible names remain clean plain text.

## 7. Quick Pre-Commit Craft Checklist (Mandatory Gate)

⛔ **Vitest jsdom has NO real CSS layout engine** (`getBoundingClientRect()` returns `0`). Passing
component unit tests alone does NOT verify layout! Before finishing any PR touching `app/src/lib/`:

1. **Static & automated layout guards pass:** `npm --prefix app test` (runs
   `app/src/lib/engine/ui_guidelines.spec.ts` + `uxaudit_helpers.spec.ts` + `layout.spec.ts`) and
   `npm --prefix app run test:e2e` (runs live `uxaudit_probe.mjs` geometry assertions).
2. **Zero `uxaudit_probe` layout auto-flags on modified screens:** Run `node app/scripts/uxaudit_browser.mjs`
   `probe` and verify `mismatchedQuestionGrids: []`, `stretchedInputs: []`, `stretchedButtons: []`,
   `midPageBackButtons: []`, `horizontalOverflowPx: 0`, `clippedElements: []`, `overlappingInteractive: []`.
3. **Inspect rendered pixels directly:** Capture and visually open desktop (`1480×960`) and mobile
   (`390×844`) PNGs via `uxaudit_browser.mjs shot ... --full` — never claim a visual fix from CSS alone.
4. **No box-in-box & clean tabs:** Verify form fields, repeat-group tabs (with inline `[+]` button
   and in-panel `Remove`), and inline sub-sections use hairlines and flat underline tabs instead of
   nested bordered boxes.
5. **Top-anchored back button:** Verify detail/editor and open-topic views hide parent hub banners
   and place `← Back` cleanly at the top-left with zero dead vertical whitespace.
6. **No inline expansion (Rule 4b):** Click every Add/Edit record action you touched and confirm it
   opens a modal dialog or a dedicated page — never an editor expanding mid-page — and that the E2E
   covers it with `expectOpensSeparateSurface()`.
7. **Calm metadata, switches & pictograms:** Verify binary on/off toggles use `.t4a-switch`
   (`role="switch"`), human attestations use `.t4a-checkbox.is-verified`, and every Delete / Remove /
   Add / Back action includes its `Icon.svelte` pictogram across all sibling forms.
8. **Source-first inline guidance (Rule 5c):** Verify every non-box-copy question tells the user
   inline **where** to find the answer (exact prior-year form/line or statement), never asks for
   *this year's* computed line as the source, and includes a plain-English worked example.
9. **Mistake-proofing (Section 0):** For trap-prone, partial-year, or multi-document flows, verify
   plausibility warnings, clarifying `<YesNoGate>` prompts, and complete-by-default imports make
   omissions and common misentries hard to commit.
