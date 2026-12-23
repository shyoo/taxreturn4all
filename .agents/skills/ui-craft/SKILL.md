---
name: ui-craft
description: Audit and fix form, layout, and component UI consistency across Tax Return 4 All using docs/UI_GUIDELINES.md — eliminates inline expansion (Add/Edit record editors must open in a modal or dedicated page), unjustified full-width stretched inputs, box-in-box nesting, mid-page back buttons, dead vertical whitespace, noisy status pill strips, and missing action pictograms; standardizes compact single-line rows, flat underline tabs, slide switch toggles (role="switch"), and Icon.svelte pictograms across all forms and views.
---

# /ui-craft — Consistent Compact Form & Component UI

Authoritative ruleset: **[`docs/UI_GUIDELINES.md`](../../docs/UI_GUIDELINES.md)**. Read it in full before editing any UI component.

Use this skill whenever:
- Enhancing or refactoring any form, document editor, import panel, settings dialog, or interview view;
- Reviewing screenshots or fixing repeated UI layout defects across sibling screens;
- Adding a new form or control under `app/src/lib/` so it matches the rest of the app on the first try.

---

## 1. Identify Scope (Never Fix Only One Form in Isolation)

Whenever a UI defect is reported on one form (e.g., W-2), immediately inspect **all sibling forms and views** that share the same pattern:
- `app/src/lib/views/DocumentsView.svelte` (all 16 document forms: `w2`, `1099-int/div/b/nec/misc/k/r/g`, `ssa-1099`, `w2g`, `1098`, `1098-e`, `1098-t`, `1099-sa`, `5498-sa`, plus list/add/editor chrome)
- `app/src/lib/components/AiIntakePanel.svelte` (inline controls, metadata bar, settings modal, review table)
- `app/src/lib/components/ImportPanels.svelte` (1099-B CSV, prior-year carryovers, local W-2/1099 PDF)
- `app/src/lib/views/ReviewView.svelte`, `WelcomeView.svelte`, `ExportView.svelte`, `FormsView.svelte`
- `app/src/lib/components/RepeatGroupList.svelte`, `QuestionRenderer.svelte`, `PersonalWizard.svelte`, `TopicHub.svelte`

---

## 2. Apply the Core UI Craft Rules (`docs/UI_GUIDELINES.md`)

0. **⛔ No Inline Expansion — Add/Edit a Record in a Modal or a Dedicated Page (Rule 4b, owner rule, CRITICAL):**
   - Clicking **Add** / **Edit** for any record (tax document, crypto or non-1099-B sale, donation item, lot, asset …) must open a **modal dialog** (`role="dialog"` + `aria-modal="true"`, `Cancel` / `Save`) or a **dedicated page** (`appState.open…`, `← Back` at the top). **Never** expand the editor inline in the middle of the page — not under the Add button, not as a tab panel inserted between sections, not appended below a catalog or list.
   - The page shows only a compact hairline list of saved records (label, amount, status, `Edit` + trash `Remove`) plus the Add buttons. Add buttons that open a modal carry `aria-haspopup="dialog"`.
   - Reference: `app/src/lib/components/guided/CapitalSaleDialog.svelte` (modal) and `DocumentsView.svelte` (dedicated per-form page). Cover every new Add flow with `expectOpensSeparateSurface()` from `app/e2e/driver.ts`.
1. **No Unjustified Full-Width Stretched Inputs or Action Buttons (CRITICAL):**
   - Bound text, money, code, note, file, and path inputs (`max-width: 7rem–30rem` by semantic data size) and pack them into 12-column desktop rows; never stretch `$0.00` currency boxes, 6-digit NAICS codes, or standalone action buttons (like `Add another business` inside a flex column) edge-to-edge across a wide card.
   - **Never wrap `<QuestionRenderer>` inside `repeat(auto-fit/auto-fill, ...)` grids** — `QuestionRenderer` uses 12-column `grid-column: span var(--q-span, 12)`, so an `auto-fit` parent collapses every question into a 100%-wide stretched column! Always use `grid-template-columns: repeat(12, minmax(0, 1fr))`.
2. **Compact Single-Line Rows & Tight Spacing:**
   - Place `label + bounded input + Browse / primary action` on one horizontal row on desktop (`flex-wrap: wrap` for mobile `<= 640px`).
   - Remove dead vertical gaps ("Spaces.") between titles, headers, and controls.
3. **Eliminate Box-in-Box Nesting & Use Flat Underline Tabs on Repeat Groups:**
   - Keep one card surface per logical panel. Use hairline dividers (`border-top: 1px solid var(--border-subtle)`) for sub-sections and flat underline tabs (`border-bottom: 2px solid var(--primary)`) instead of sunken bordered tab boxes or nested field cards.
   - For multi-item repeat groups (`RepeatGroupList.svelte`: Businesses, Rentals, Dependents, Students, Vehicles) **that are the main content of their own dedicated step/topic view**, render flat underline tabs (`role="tablist"` / `role="tab"`) followed by a compact inline **`[+]`** add button (`<Icon name="plus" />`) on the tab row, and place destructive `Remove` buttons inside the active panel header/footer — **never** inside tabs. ⛔ Do **not** copy this tab-panel pattern into a multi-section guided page (`components/guided/*`, `TopicHub`, `IncomeHub`): there it is an inline expansion (rule 0), and `ui_guidelines.spec.ts` fails on a `[+]` record tab there.
4. **Top-Anchored Navigation & Integrated Editor Header:**
   - Place `← Back` at the top-left of detail/editor and open-topic pages — hide parent hub banners (`IncomeHub`, `TopicHub`, `DocumentsView`) whenever a topic/detail form is active so `← Back` never floats mid-page. Pair the detail title and mode tabs on one unified header bar.
5. **Calm Metadata & Slide Switch Toggles (`role="switch"`):**
   - Replace noisy multi-pill status strips (especially `"Off"` badges) with quiet inline text metadata showing only active values.
   - Use `<input type="checkbox" role="switch" class="t4a-switch" />` (defined in `app/src/lib/styles/tokens.css`) for binary on/off toggles so they render as accessible slide switches and remain compatible with keyboard navigation and Playwright `.check()`/`.uncheck()`.
6. **Code-Native Pictograms (`Icon.svelte`):**
   - Pair destructive buttons (`Delete`, `Delete this W-2`, `Delete this Document`, `Remove`) with `<Icon name="trash" size={14} />` and navigation buttons (`Back`) with `<Icon name="arrowLeft" size={14} />` from `app/src/lib/components/Icon.svelte` (never raw emoji).

---

## 3. Verify Programmatically & Visually (Mandatory — Never Rely on jsdom Alone)

1. **Automated static & real-browser layout invariants:**
   - Run `npm --prefix app test` (includes `app/src/lib/engine/ui_guidelines.spec.ts` catching inline-expanding Add buttons in guided pages, mismatched `QuestionRenderer` grids, unbounded input CSS, tab-embedded `Remove` buttons, and mid-page `Back` banners).
   - For every Add/Edit record action you add or touch, call `expectOpensSeparateSurface(page, trigger, label)` (`app/e2e/driver.ts`) in the E2E: it fails unless a modal opened (or the view changed) **and** no later page content moved.
   - Add or update Playwright E2E assertions (`app/e2e/interview_ux_audit.spec.ts`) invoking `collectDomProbe` + `analyzeDomProbe` from `app/scripts/uxaudit_probe.mjs` and asserting `autoFlags` is empty (`mismatchedQuestionGrids: []`, `stretchedInputs: []`, `stretchedButtons: []`, `midPageBackButtons: []`, `horizontalOverflowPx: 0`) at desktop (`1480×960`) and zero overflow at mobile (`390×844`).
2. **Inspect rendered pixels directly:**
   - Capture and open desktop & mobile PNGs via `node app/scripts/uxaudit_browser.mjs` (or `uxaudit_sweep.mjs`) — Vitest jsdom has no CSS layout engine, so never claim a visual fix without viewing rendered screenshots.
3. **Run checks:**
   - `npm --prefix app run check && npm --prefix app test`
   - `npm --prefix app run test:e2e`
   - Plus core workspace checks in `AGENTS.md` (`cargo xtask verify-landing` or `cargo fmt`, `cargo clippy`, `cargo test`, `cargo xtask pii-scan`).
