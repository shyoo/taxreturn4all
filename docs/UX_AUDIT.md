# Tax Return 4 All UX Audit Grading Rubric & Reference

Authoritative defect registry and rubric companion for the independent `/uxaudit` skill
([`.claude/skills/uxaudit/SKILL.md`](../.claude/skills/uxaudit/SKILL.md),
[`.agents/skills/uxaudit/SKILL.md`](../.agents/skills/uxaudit/SKILL.md)),
[`docs/DESIGN.md`](DESIGN.md), and [`docs/UX_AUDIT_PROFILE.md`](UX_AUDIT_PROFILE.md).

---

## 1. Philosophy: Human-Lens Verification

Automated tests verify that a button can be clicked and a tax formula matches an IRS worksheet. They **do not** verify whether a first-time taxpayer opening the app understands what is being asked, why it is being asked now, or what happens next.

`/uxaudit` treats the rendered desktop & mobile application—backed by the **real Rust `Session` engine**, never mocks—as an end-to-end human experience.

---

## 2. Four-Track Evaluation Checklist (Mapped to 100 pts)

Every screen/step in `manifest.json` is evaluated across the 4 independent audit tracks (combining automated geometry + `@axe-core/playwright` WCAG 2.2 AA, anti-AI-slop visual critique, average-human cognitive walkthroughs, and cross-screen systemic root-cause grouping):

### Track 1 — Automated Mechanical, Layout & WCAG 2.2 AA Gate (20 pts)
- Zero uncaught `pageerror` or `console.error` events.
- Zero horizontal scrollbar overflow (`scrollWidth <= clientWidth`) at both `1480×960` desktop and `390×844` mobile.
- Zero clipped text, cut-off buttons, or overlapping interactive elements.
- Zero UI-guidelines layout violations on desktop (`uxaudit_probe.mjs`: `mismatchedQuestionGrids === 0`, `misalignedQuestionRowTops === 0`, `stretchedInputs === 0`, `stretchedButtons === 0`, `midPageBackButtons === 0`).
- Zero `@axe-core/playwright` `critical` or `serious` WCAG 2.2 AA violations (color contrast `>= 4.5:1`, ARIA roles/labels, focus order, landmark/heading structure).
- Zero "Demo data · not a tax return" pill leakage when backed by `ui_driver`.
- Zero duplicated visible labels, repeated diagnostic spam floods, or leaked `snake_case`/fact IDs.

### Track 2 — Design-Director Anti-AI-Slop Visual Craft (25 pts)
- **Mandatory:** Every PNG (`shots/<id>.png` and `<id>_full.png`) MUST be opened and viewed directly.
- Follows [`docs/DESIGN.md`](DESIGN.md) ("Calm, precision desktop financial software") — no decorative gradients/glow/glassmorphism, no box-in-box nesting (`nestedBorderedCards`), no badge/pill soup (`badgeSoupContainers`), no icon soup.
- Crisp hierarchy, balanced density, clean whitespace rhythm, tabular numerals (`tabular-nums`) for dollar/tax amounts, true light & dark mode parity (`--scope dark`).
- Component craft ([`docs/UI_GUIDELINES.md`](UI_GUIDELINES.md)): **no inline expansion** (Add/Edit record editors open in a modal or dedicated page, never mid-page — Rule 4b, an owner rule: any violation is `🟠 P1`), top-anchored back navigation, compact single-line rows, flat underline tabs, `role="switch"` for binary preferences vs `.t4a-checkbox` for attestations/paper forms, consistent `Icon.svelte` pictograms.
- Complete 8-state tactile polish (default, hover, focus-visible, active, disabled, loading, empty, error) and `>= 44px` mobile touch ergonomics at `390×844`.

### Track 3 — Average-Human Cognitive Walkthrough & Plain-English Forms (40 pts)
Walk each of the 5 novice-taxpayer personas (`docs/UX_AUDIT_PROFILE.md`) assuming **zero tax-software experience**:
- **Goal Clarity:** Does the screen make it obvious *what it is asking* and *why it matters right now*?
- **Zero-Googling Helpfulness:** Can an average human answer every field without Googling? Plain-English label first (IRS/state code secondary), persistent hint or `(i)` popover explaining *where to find this number* + concrete `Example:`, zero placeholder-only instructions (`placeholderOnlyInputs`).
- **Control Ergonomics:** Human-native presets/selects/modals instead of 12-click/365-click steppers or raw Form 4562 / snake_case dumps; logical paper-form order.
- **Progressive Disclosure & Gating:** Uncommon events (deceased dates, MFS, foreign ADS, Form 4562 overrides, custody/8332/2120) stay hidden until relevant; modal-managed facts never auto-expand raw override panels.
- **Error Recovery & Reassurance:** Specific plain-English validation/error guidance (*what went wrong* + *how to fix*), calm blue `"remaining"` phrasing for upcoming steps, clear refund/owed/save feedback, working `Fix it` jump links, and clear `Why?` citations.

### Track 4 — Cross-Screen Consistency & Systemic Root-Cause Synthesis (15 pts)
- Consistent terminology, year labels, card/button anatomy, and icon conventions across Welcome, Personal Wizard, Topic Hubs, 16 Document Forms, Modals, Forms View, Review, Export, TY2025 vs TY2026, Light vs Dark, Desktop vs Mobile.
- Parity between Federal sidebar stages, Mobile drawer, and Quick Jump (`Ctrl+K`).
- Group findings by **shared root-cause component/token** (not scattered screen nitpicks) so fixes cure whole defect classes in batch.

---

## 3. Quantitative Scoring & Letter Grades

Score each dimension out of its weight (`0` to `max`), sum to `0–100`, and apply hard caps:

| Score | Grade | Meaning |
| --- | --- | --- |
| `90–100` | **A** | Ship-ready consumer polish; zero blockers, zero broken/misleading UX |
| `80–89` | **B** | Solid & usable end-to-end; minor confusion or polish items remain |
| `70–79` | **C** | Functional core, but noticeable rough edges or misleading/cluttered screens |
| `60–69` | **D** | Significant friction; ordinary filers would stall or misread questions |
| `< 60` | **F** | Unusable or unsafe for self-directed tax filing |

### Hard Grade Caps
- **Any unresolved `🔴 P0 blocker`** caps overall grade at **C (`≤ 79`)** regardless of weighted arithmetic sum.
- **3 or more `🟠 P1 broken/misleading` findings** caps overall grade at **B- (`≤ 82`)**.
- **Any unresolved `@axe-core/playwright` `critical` WCAG violation** caps overall grade at **B- (`≤ 82`)**.
- **Missing visual inspection** (any screen in `manifest.json` omitted or graded without opening its screenshot) fails `uxaudit_coverage_check.mjs` and voids the audit.

---

## 4. Defect Catalog (Living Registry)

| ID | Date Found | Screen | Issue Summary | Severity | Disposition | Fix Commit & Regression Guard |
| --- | --- | --- | --- | --- | --- | --- |
| `UX-001` | `2026-12-05` | `personal_step2` | 3 death-date inputs shown immediately on Married; duplicate spouse death date | 🔴 | `A`, `B` | `83d38312a` (`interview_ux_invariants.spec.ts`, `interview_ux_audit.spec.ts`) |
| `UX-002` | `2026-12-05` | `personal_step2` | MFS-only `itemizes_separate` & `lived_apart_all_year` leaked on Step 2 with terse names | 🟠 | `B` | `83d38312a` (moved to Step 4 MFS-only) |
| `UX-003` | `2026-12-05` | `review_blank` | Fresh US+CA return emitted 196× identical CA filing-status error lines | 🔴 | `C` | `83d38312a` (`Session::diagnostics()` dedup) |
| `UX-101`–`UX-113` | `2026-12-06` | `all (37 screens)` | Dual-model Fix Run resolving transparent `AdvancedFieldsDrawer`, Form 2210 `$0` bools & missing estimated payments, TY2026 up-front Export gate, refund `FTB 3582` / `AlexParker` Export defaults, `FormsView` pill collision / sorting / counts / CA 540 descriptions, duplicate CA residency, mobile `ReviewView` clipping, double `$ $0.00` `MoneyInput`, Schedule E / Education / Investments / HSA / Foreign Tax / Person 0 / Tier 1 / BYOA copy & gating, plus auto-fresh `app/build` check (`f4ffe5c3f`); CA MFS community-property reminder (`09 #1`) and secondary `Proceed to Export PDF →` CTA + inline warning note (`29 #5`) | 🔴/🟠/🟡 | `A–D` | `f4ffe5c3f` + owner-decision follow-up (`interview_ux_invariants.spec.ts`, `interview_ux_audit.spec.ts`; `37/37 [clean]`) |
| `UX-114` | `2026-12-07` | `personal_step3`, `inspector_pane` | Exposed `Pub 501`/`FTB 3532` citations inline, cryptic `"0 of 4 added"` / `"Household person"` terminology, and alarming red `"2 error"` mid-interview Audit Check diagnostics on Step 3 | 🟠/🟡 | `A`, `B` | `RepeatGroupList.svelte` (`(i)` popover, `Children & Dependents` / `Dependent N` / Form 1040 helper), `guided.ts`, `InspectorPane.svelte` (blue `"remaining"` items + step labels), `interview_ux_audit.spec.ts` |
| `UX-115` | `2026-12-09` | `personal_step3`, `count_inputs` | `months_lived_with_taxpayer` required 12 clicks without a Full-year button, integer counts allowed `13` months in UI & Session, and underage children saw ~22 adult/college/support checks upfront | 🟠 | `A`, `B`, `C` | `crates/t4a-model/src/interview.rs` + `t4a-session` + `t4a-agent` (`default_count_bounds`, `validate_fact_value`), `QuestionRenderer.svelte` (`Full year (12 months)` / `Part of year`, inline bounds), `guided.ts` (`partitionPersonInstanceQuestions`), `RepeatGroupList.svelte`, `QuestionRenderer.svelte.spec.ts`, `interview_ux_audit.spec.ts` |
| `UX-116` | `2026-12-19` | `income_schc`, `income_rental`, `repeat_groups` | Schedule C & Rental `.business-section-grid` wrapped 12-col `QuestionRenderer` cards inside `repeat(auto-fit)` collapsing every input to 100% stretched width; `RepeatGroupList` rendered boxed `[Business 1 \| Remove]` items and a full-width stretched `Add another business` button; `IncomeHub` kept its parent banner visible above `← Back to topics` | 🟠 | `A`, `D` | `RepeatGroupList.svelte` (12-col grid, flat underline `role="tablist"`/`role="tab"`, compact `[+]` add button, in-panel `Remove`), `QuestionRenderer.svelte` + `layout.ts` (semantic `max-width` bounds & 12-col Schedule C spans), `IncomeHub.svelte` (hide `.hub-banner` when topic open), `uxaudit_probe.mjs` (`stretchedInputs`, `stretchedButtons`, `mismatchedQuestionGrids`, `midPageBackButtons`), `ui_guidelines.spec.ts`, `interview_ux_audit.spec.ts` |
| `UX-117` | `2026-12-19` | `income_investments` | `Add crypto sale` expanded an 11-field sale editor (tab strip + `[+]` + panel) inline in the middle of the Stocks & Crypto page, pushing Section 3 down — the owner's no-inline-expansion rule had never been written into `UI_GUIDELINES.md`, and Rule 3's repeat-group tab pattern was copied into a multi-section page | 🟠 | `A`, `D` | `CapitalSaleDialog.svelte` (modal draft editor, Cancel/Save) + compact saved-sales list in `InvestmentsTopic.svelte`; Rule 4b in `UI_GUIDELINES.md`, `AGENTS.md`, `/ui-craft`; `ui_guidelines.spec.ts` (Rule 4b static guard), `expectOpensSeparateSurface()` (`app/e2e/driver.ts`) in `interview_ux_audit.spec.ts` |

---

## 5. Dual-Model Independent Audit Protocol

Single-model self-audits miss blind spots shared with the author's own phrasing. High-rigor audits run **two independent frontier models in parallel** on the exact same app commit & rubric:

1. **Worker A (e.g., `gemini-4-neon` · `high`)** runs `uxaudit_sweep.mjs --scope all` in its isolated worktree, inspects all screenshots & probes, and writes `transient_docs/uxaudit_<scope>_gemini_<YYYY-MM-DD>.md`.
2. **Worker B (e.g., `claude-opus-5-5` · `medium`)** independently runs `uxaudit_sweep.mjs --scope all`, inspects all screenshots & probes, and writes `transient_docs/uxaudit_<scope>_opus_<YYYY-MM-DD>.md`.
3. **Coordinator Synthesis & Separate Fix Run:**
   - Merge both reports and triage consensus `🔴`/`🟠` items + high-value single-model catches into `transient_docs/uxaudit_synthesis_<YYYY-MM-DD>.md`.
   - Execute fixes in a **separate run**, keeping immutable TY2025 math crates untouched, adding permanent Vitest/Playwright invariants, and re-running the sweep + full checks to verify the improved grade.

---

## 6. Helper CLI Reference

All commands run from the repo root (or `app/` via `npm --prefix app run ...`).

### 6.1 Automated Multi-Persona Screenshot Sweep
```bash
node app/scripts/uxaudit_sweep.mjs \
  --scope all \
  --out app/test-results/uxaudit/run1
```
Options:
- `--scope <scope>`: one of `all`, `welcome`, `personal`, `income`, `deductions`, `other`, `state`, `documents`, `forms`, `review`, `export`, `personas`, `dark`, `mobile` (default: `all`)
- `--out <dir>`: output directory under `app/test-results/uxaudit/` (default: `app/test-results/uxaudit/latest`)
- `--build`: force `npm --prefix app run build` before serving `app/build` (`uxaudit_driver.mjs` also rebuilds automatically whenever any source under `app/src` is newer than `app/build/index.html`)
- `--headed`: show Chromium window while sweeping

Every captured screen runs `@axe-core/playwright` (WCAG 2.0/2.1/2.2 Level A & AA) plus `uxaudit_probe.mjs` layout & advisory `uxSignals` (`nestedBorderedCards`, `badgeSoupContainers`, `placeholderOnlyInputs`, `jargonWithoutHelp`).

### 6.2 Interactive Persistent Headless Browser (`uxaudit_browser.mjs`)
Uses a detached Chromium + real Rust `ui_driver` + static HTTP server on ephemeral ports (`127.0.0.1:0`), persisted via `UXAUDIT_STATE_FILE` (defaults to `app/test-results/uxaudit/browser_state.json`).

```bash
node app/scripts/uxaudit_browser.mjs start [--headed] [--mobile]
node app/scripts/uxaudit_browser.mjs start-return [--year 2025] [--states ca]
node app/scripts/uxaudit_browser.mjs tab <welcome|interview|documents|forms|review|export>
node app/scripts/uxaudit_browser.mjs stage <personal|income|deductions|other|state>
node app/scripts/uxaudit_browser.mjs step <1|2|3|4>
node app/scripts/uxaudit_browser.mjs topic "<topic title substring>"
node app/scripts/uxaudit_browser.mjs radio <factId> "<option label>"
node app/scripts/uxaudit_browser.mjs fill "<selector>" "<value>"
node app/scripts/uxaudit_browser.mjs click "<selectorOrText>"
node app/scripts/uxaudit_browser.mjs text [selector]
node app/scripts/uxaudit_browser.mjs probe [--axe]
node app/scripts/uxaudit_browser.mjs axe
node app/scripts/uxaudit_browser.mjs shot <out.png> [--full]
node app/scripts/uxaudit_browser.mjs eval "<js>"
node app/scripts/uxaudit_browser.mjs status
node app/scripts/uxaudit_browser.mjs stop
```

### 6.3 Mandatory Coverage Gate (`uxaudit_coverage_check.mjs`)
```bash
node app/scripts/uxaudit_coverage_check.mjs \
  --manifest app/test-results/uxaudit/run1/manifest.json \
  --report transient_docs/uxaudit_all_gemini_2026-12-05.md
```
Exits `0` only if every `screen.id` in `manifest.json` has a dedicated non-empty section (not blank/`TODO`) in the report, and prints severity counts.
