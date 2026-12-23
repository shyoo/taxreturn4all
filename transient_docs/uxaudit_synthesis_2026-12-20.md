# taxreturn4all — Dual-Model Independent UX Audit Synthesis (`2026-12-20`)

Synthesis of two independent 50-screen full-app audits executed in parallel against commit
`15f00b16a` using the independent 4-track `/uxaudit` skill
([`.claude/skills/uxaudit/SKILL.md`](../.claude/skills/uxaudit/SKILL.md),
[`.agents/skills/uxaudit/SKILL.md`](../.agents/skills/uxaudit/SKILL.md)),
[`docs/DESIGN.md`](../docs/DESIGN.md), and [`docs/UX_AUDIT_PROFILE.md`](../docs/UX_AUDIT_PROFILE.md):

- **Gemini (`t1546`, `128cd1074`):** [`transient_docs/uxaudit_all_gemini_2026-12-20.md`](uxaudit_all_gemini_2026-12-20.md)
- **Claude Opus (`t1547`, `15b57306f`):** [`transient_docs/uxaudit_all_claude_2026-12-20.md`](uxaudit_all_claude_2026-12-20.md)
- **Synthetic Data Note:** All fixtures are synthetic only (`00-0000001`). <!-- pii-ok: synthetic -->
- **Immutable TY2025 Rule:** None of the recommended fixes below touch shipped TY2025 math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`).

---

## 1. Executive Scorecard Comparison

| Metric | Gemini (`t1546`) | Claude Opus (`t1547`) | Consensus |
| --- | :---: | :---: | --- |
| Screens / PNGs inspected | `50` / `68` (`100%`) | `50` / `68` (`100%`) | Exact match |
| Runtime errors / overflow / clipping | `0` / `0px` / `0` | `0` / `0px` / `0` | Exact match |
| Auto-flagged screens | `4` (`22`, `30`, `31`, `p4_naics`) | `4` (`22`, `30`, `31`, `p4_naics`) | Exact match |
| `@axe-core/playwright` WCAG 2.2 AA | `57` critical · `102` serious (`8` rules) | `57` critical · `102` serious (`8` rules) | Exact match |
| Track 1 — Mechanical, Layout & WCAG (`/20`) | `10` | `11` | Clean geometry, severe axe gaps |
| Track 2 — Anti-AI-Slop Visual Craft (`/25`) | `17` | `17` | Strong base, pill/nesting/alignment clutter |
| Track 3 — Average-Human Forms (`/40`) | `24` | `25` | Real P0 trust/label bugs + missing cues |
| Track 4 — Cross-Screen Consistency (`/15`) | `10` | `10` | Shared-primitive drift |
| **Total Score / Grade** | **`61 / 100` (D)** | **`63 / 100` (D)** | **Grade D** (all 3 hard caps active) |

---

## 2. Consensus `🔴 P0` Blockers & Wrong Tax Copy (Fix First)

Both independent auditors converged on the exact same `3` root-cause `P0` defects:

1. **CA Form 540 payout/refund line mislabeling** *(Disp. `B` — `app/src/lib/engine/guided.ts` ~line 1396; do NOT touch `t4a-ca-2025`)*
   - Off-by-one / inverted display labels on `ca.f540.l97`, `ca.f540.l98`, `ca.f540.l99`, plus duplicate `l93`/`l95` & `l99`/`l110` and `refund_or_owed` labels. Taxpayers reading CA Form 540 in `FormsView` see wrong refund/owed descriptions.
2. **False `unsupported` diagnostic + raw fact ID leak for `Belongs to: Joint (Both)` on `1099-DIV`** *(Disp. `C` — `crates/t4a-session`, never `t4a-*-2025`)*
   - `us.1099-div.0.owner` emits an amber blocking diagnostic saying the app's own ownership dropdown is *"not implemented in the TY2025 federal core"*, leaking the raw schema ID across `p2`–`p5` sidebars.
3. **`CA SDI` on W-2 Box 14 flagged as blocking `us.w2.0.box14` `unsupported` despite helper copy inviting it** *(Disp. `C` — `crates/t4a-session`, never `t4a-*-2025`)*
   - The W-2 Box 14 helper explicitly suggests entering `CA SDI`, yet TY2025 session diagnostics emit a blocking raw-ID `unsupported` error on `us.w2.0.box14`.

---

## 3. Prioritized Systemic Fix Plan (4 Ordered Batches)

Fixing these 4 cohesive batches targets the shared primitives that caused nearly all `50`-screen symptoms and is projected to move the app from **D (`~62/100`)** into the **B+ / A-** band.

### Batch 1 — `P0` Blockers, Wrong Copy & Diagnostic Hygiene (`B`, `C`)
- **Files:** `app/src/lib/engine/guided.ts`, `crates/t4a-session` *(zero edits to `t4a-*-2025`)*
- Fix CA Form 540 display labels (`ca.f540.l97`, `l98`, `l99`, `l93`/`l95`, `l110`, `refund_or_owed`).
- Suppress `unsupported` diagnostics on valid `*.owner` metadata (`us.1099-div.0.owner`) and recognize `CA SDI` cleanly alongside `VPDI` in Box 14 without blocking.
- Sanitize all raw fact IDs out of user-facing diagnostic messages (`us.w2.0.box14`, `us.1099-div.0.owner`, `us.schf.l34`, `us.tips.business.*`).
- Deduplicate identical Foreign Tax Credit (`Form 1116`) diagnostics in `Session::diagnostics()`.
- Unify unanswered CA health-coverage severity & jump targets across Interview, Review, and `InspectorPane` (keep unanswered upcoming steps calm blue `"remaining"`, not scary red/purple `"unsupported"`).
- Fix Illinois hardcoded California HSA subtitle (`guided.ts:442`) and strip raw TOML source IDs (`irs.i1040sd.2025 p. 10`, `irs.f1040se.2025`) into human-readable titles.

### Batch 2 — Clear All `8` `@axe-core/playwright` WCAG 2.2 AA Rules (`D`)
*Goal: `57` critical → **`0` critical**, and eliminate the bulk of `102` serious occurrences.*
- `Sidebar.svelte`: Replace `.nav-tab[role="tab"]` inside `<nav>` with semantic buttons using `aria-current="page"` (clears `46` screens / `276` nodes of `aria-required-parent`); fix `.brand-btn` `label-content-name-mismatch`.
- `ReviewView.svelte` & `FormsView.svelte`: Add `role="tab"` + `aria-selected` on `.filter-tabs[role="tablist"]` and `role="columnheader"` on `.table-header[role="row"]` (clears all `7` `aria-required-children` criticals).
- `DocumentsView.svelte`: Bind explicit `<label for>` / `id` (or `aria-label`) on W-2 Boxes `a` (masked SSN), `c` (employer name — clears `placeholderOnlyInputs`), and `15` (state), plus `1099-B` Box `2` (`Holding period`) and `1099-R` Box `7` (`<select>`) (clears all `label` and `select-name` criticals).
- `CommandPalette.svelte`: Add `aria-label` to `.palette-list` (clears `aria-input-field-name`) and replace `us.schf.l34` placeholder with plain-English examples.
- `WelcomeView.svelte`: Wrap jurisdiction checkboxes (`#jur-al`..`#jur-wy`) in `min-height: 36px` desktop / `44px` mobile clickable `<label>` rows (clears `target-size` across `41–52` nodes).
- `TopBar.svelte`, `RefundMeter`, `MobileNavBar.svelte`: Align `aria-label` with visible text (`label-content-name-mismatch`, `49` screens / `189` nodes).
- `tokens.css` (+ `.btn-done`, `.ready-warning-note`): Raise light-mode `--text-muted`, `--primary` `#0284c7` button text (`4.14:1`), and `--refund` `#059669` on `#ecfdf5` (`3.4:1`) to `>= 4.5:1`; switch dark-mode `.btn-done` ink on `#38bdf8` to `#0b1120` and `.ready-warning-note` amber from hardcoded `#b45309` to `var(--warning)` (`#fbbf24`).

### Batch 3 — Anti-AI-Slop Visual Craft, Layout & Auto-Flags (`A`, `D`, harness)
- `FormsView.svelte`: Filter `*.ws.*` (`ws.eic_*`) worksheets out of default Form 1040, remove the redundant `COMPUTED` pill repeated on all 102+ rows, dedupe CA 540 `l1`–`l5` rows, group active vs `$0` forms cleanly, and raise `Why?` pill contrast.
- `ExportView.svelte`: Put Form 1040-X buttons in an inline row (`align-self: flex-start`, clears `878px` `stretchedButtons`), collapse Form 1040-X and optional nonresident blank PDF caches (`f540nr`/`schcanr`/SHA-256) behind `<details>`, compute `Schedule B` included checklist dynamically, disable/clarify blocked PDF CTAs, and flatten nested gray boxes to hairlines.
- `QuestionRenderer.svelte` & `RentalDepreciationModal.svelte`: Render `(i)` inline immediately after wrapped label text (stop `justify-content: space-between` right-floating), align sibling multi-column inputs cleanly on a consistent row baseline, add viewport-aware popover flipping, standardize date format & persistent hints to `MM/DD/YYYY` across the app, and remove `tabindex="-1"` on `.help-toggle` (keyboard accessibility).
- `PersonalWizard.svelte`: Merge Step 4 duplicate Filing Status selectors into one clear radio-card group; rename `Federal return facts` to `Federal Return`.
- `DocumentsView.svelte`: Switch `1099-R` Box 7 paper checkbox from `role="switch"` to `.t4a-checkbox` (Rule 5), widen W-2 Box 12 `<select>` so `"DD — Cost of employer-sponsored…"` doesn't truncate, and narrow `1099-R` Box 15 state to `~6rem`.
- `app/scripts/uxaudit_sweep.mjs` & `uxaudit_probe.mjs`: Select `"Yes — I sold, swapped, or earned crypto"` before clicking `Add crypto sale` in Persona 3 so `CapitalSaleDialog` is actually captured; add `role="option"` on NAICS modal list rows and exclude listbox options from `stretchedButtons`.

### Batch 4 — Average-Human Cognitive Walkthrough & Mobile Polish (`A`, `B`, `D`)
- **Context & anti-confusion cues:** Add inline breakdown note for `$4,100` pre-pulled W-2 SALT on Schedule A, inline note for unverified `$2,300` `1099-B` gain on Investments summary, `"Already included in Box 1a"` cue under `1099-DIV` Box 1b, simplified `"Foreign Tax Check (Box 7)"` heading, `HSA` links to HDHP / W-2 Box 12W / 1099-SA, `1098-T` link on Education, `Payments` subheadings (moving check-enclosure down), `Schedule E` Line 41 override gating & avoiding duplicate Line 18 visual competition, and `1099-R` Code `G` reassurance pill.
- **Progressive disclosure & ergonomics:** Gate K-12 educator inputs behind Yes/No, consolidate 3 redundant Step 3 child SSN/TIN due-date booleans into 1, convert 18-item `Relationship` & `Citizenship` radio grids to `<select>`, replace `State (2-letter code)` free-text with a `<select>`/combobox, clear misleading `$0.00` placeholders where helpful, and add NY school district lookup guidance/modal.
- **Welcome & Shell polish:** Unify dual `Open Return File` / `Choose .t4a from device` buttons, hide `• Unsaved` & fresh-launch history before a return is loaded, interpolate selected tax year into `File Path` placeholder, hide Windows `C:\Users\...` path on mobile, shorten sidebar `"Other Taxes & Payme..."` to `"Other Taxes"`, replace intimidating `"0 of 121 guided questions answered"` + premature `$0.00` refund pills with calm step progress & `"Enter income to estimate"`.
- **Mobile & Cross-Screen parity:** Hide parent breadcrumb prefix below `640px` (stops `"Guided Int… > Wages & I…"`), collapse 3-row mobile step pills to compact `"Step 2 of 5: Life Events"`, restore mode toggle parity on mobile hubs, and rebalance orphan hub card grids (`4+1`, `3+2`).

---

## 4. Notable Single-Model Catches Preserved

- **Gemini (`t1546`) unique highlights:** `F-19` fresh-launch version history noise; `F-20` premature green `$0.00` refund meter before any income; `F-21` free-text `State (2-letter code)` → `<select>`; `F-29` un-gated K-12 educator inputs; `F-38` scroll-clipping fade hint on state list; `F-40` orphan hub card grids; `F-50` `1099-DIV` Box 1b `"subset of Box 1a"` cue; `F-52` silent omission of unverified `$2,300` `1099-B` gain on Investments summary; `F-57` `1099-R` Code `G` reassurance pill.
- **Claude Opus (`t1547`) unique highlights:** Exact contrast ratios (`#0284c7`/`#fff` = `4.14:1`, `#059669`/`#ecfdf5` = `3.4:1`, dark `.btn-done` `~2.1:1`); `1099-R` Box 7 Rule 5 violation (`role="switch"` on paper checkbox); `guided.ts:442` hardcoded CA subtitle leaking into Illinois; `FormsView` duplicate CA 540 `l1`–`l5` rows; `Welcome` false `• Unsaved` indicator & hardcoded `2025` path placeholder; `Personal Step 3` 3 redundant child SSN booleans; `Schedule A` SALT double-count trap; `Payments` refund-filer check-enclosure ordering; `Mobile` missing mode toggle & 3-row step-pill sprawl; raw TOML `Source:` keys in `(i)` popover footer.

---

## 5. Verification Plan for the Follow-Up Fix Run

After implementing Batches 1–4 in a separate fix run (with immutable TY2025 math crates untouched):
1. Add Vitest / Playwright regression guards (`ui_guidelines.spec.ts`, `interview_ux_invariants.spec.ts`, `interview_ux_audit.spec.ts`) for CA 540 `l97`–`l99`, `*.owner` / `CA SDI` diagnostics, `axe` `critical === 0`, and `ExportView` intrinsic button widths.
2. Re-run `node app/scripts/uxaudit_sweep.mjs --scope all --out app/test-results/uxaudit/post_fix` and visually inspect updated screenshots (confirm `0` `autoFlags`, `0` critical `axe` violations, and `CapitalSaleDialog` captured open).
3. Run `cargo xtask verify-landing` and confirm `grade >= B+ / A-`.
