---
name: uxaudit
description: Independent, comprehensive UX, anti-AI-slop design craft, WCAG 2.2 AA accessibility, and novice-user cognitive walkthrough audit. Runs a real browser + automated DOM/axe-core sweep across desktop, realistic personas, dark mode, and mobile, inspects every rendered screenshot, and synthesizes systemic root-cause fixes without modifying application code.
---

# /uxaudit — Independent UX, Craft & Accessibility Audit

A project-agnostic, evidence-driven UX audit workflow combining:
- **Automated mechanical & WCAG 2.2 AA checks** (`@axe-core/playwright` + DOM geometry/signal probes)
- **Design-Director anti-AI-slop visual critique** — read [`references/anti_ai_slop_and_craft.md`](references/anti_ai_slop_and_craft.md)
- **Average-human cognitive walkthrough & plain-language form UX** — read [`references/human_ux_and_forms.md`](references/human_ux_and_forms.md)

When auditing a repository that provides a project design north star or audit profile, **read them before starting**:
- `docs/DESIGN.md` (aesthetic identity, tokens, anti-slop rules)
- `docs/UI_GUIDELINES.md` (component craft & layout guardrails)
- `docs/UX_AUDIT_PROFILE.md` (project personas, exact sweep/gate commands, constraints, routing dispositions)
- `docs/UX_AUDIT.md` (historical defect registry & scoring table, if present)

---

## Core Principle (Rule 0)

> **Audit what a real, untrained human actually sees and experiences — never whether code compiles or tests click through.**
>
> Automated E2E tests happily pass confusing, ugly, jargon-filled, "AI-slop" interfaces. If an ordinary user asks *"What is this asking me?"*, *"Where do I find that?"*, *"Why are there three nested boxes and six pills here?"*, or *"Where do I click next?"*, the screen fails — even with 100% green unit tests.

### Strict Audit-vs-Fix Separation
- **Audit runs NEVER edit application source, Rust/backend code, CSS, or tests.**
- Write findings incrementally to the report file (default: `transient_docs/uxaudit_<scope>_<model>_<YYYY-MM-DD>.md`).
- Fixes run in a **separate follow-up run/commit**, grouped by shared root-cause component.

---

## Workflow

### 1. Determine Scope & Capture Real Evidence
Read `docs/UX_AUDIT_PROFILE.md` for the project's exact sweep and interactive browser commands (default scope: `all`). Capture real rendered screenshots, DOM probes, and `@axe-core/playwright` WCAG 2.2 AA results — never mock screens when a real runtime driver exists.

For `Tax Return 4 All`:
```bash
node app/scripts/uxaudit_sweep.mjs --scope <scope> --out app/test-results/uxaudit/<run_id>
```
Whenever a static capture raises a question (modal behavior, focus order, keyboard `Tab`/`Escape`, hover/error state, popover positioning, dark-mode contrast), spot-check interactively with the persistent headless browser (set a unique `UXAUDIT_STATE_FILE` per worker) and shut it down cleanly when finished.

⛔ **Privacy rule:** Use synthetic fixture data only. Never read, paste, or commit real user/taxpayer data.

### 2. Mandatory Direct Pixel Inspection
Read `sheet.md` (or manifest index), then **open and visually inspect EVERY captured PNG** (`shots/<id>.png` and `<id>_full.png` when scrollable).
⛔ **Grading from DOM dumps, `sheet.md`, or source code alone is invalid.** Nested borders, pill clutter, awkward dead space, squished columns, clipping, truncation, dark-mode contrast failures, and wonky alignment only show up in pixels.

### 3. Execute All 4 Evaluation Tracks

#### Track 1 — Automated Mechanical, Layout & WCAG 2.2 AA Gate (20 pts)
Inspect every screen's probe metrics and `@axe-core/playwright` results:
- `pageErrors === 0`, `consoleErrors === 0`, zero demo-mode leakage on real sessions.
- `horizontalOverflowPx === 0` at both desktop and mobile viewports.
- Zero clipped elements, truncated button labels, or overlapping interactive controls.
- Zero layout guardrail violations (`mismatchedQuestionGrids`, `misalignedQuestionRowTops`, `stretchedInputs`, `stretchedButtons`, `midPageBackButtons`, `duplicateLabels`, `repeatedDiagnostics`, `rawFactIdLeaks`, `unhelpfulHelp`).
- Review every `@axe-core/playwright` violation (`critical`, `serious`, `moderate`, `minor`), reporting rule ID, impact, affected selector, and exact fix.
- Review advisory `uxSignals` (`nestedBorderedCards`, `badgeSoupContainers`, `placeholderOnlyInputs`, `jargonWithoutHelp`) and confirm visually whether each is a real defect.

#### Track 2 — Design-Director Anti-AI-Slop Visual Craft (25 pts)
Apply [`references/anti_ai_slop_and_craft.md`](references/anti_ai_slop_and_craft.md) rigorously to every screenshot:
- Surface restraint: box-in-box nesting, gratuitous drop shadows, glassmorphism, decorative gradients/glows.
- Visual hierarchy & typography: clear primary focus per screen, scannable section breaks, tabular numerals on amounts/codes, proportional spacing/density (neither cramped nor empty wasteland).
- Component craft & clutter distillation: badge/pill soup, icon soup, redundant headers/copy, botsplaining, awkward wrapping/truncation, inconsistent CTA sizing.
- Interactive record flows: confirm Add/Edit flows open a separate surface (modal or dedicated page), never mid-page inline expansion (when required by the project guidelines).
- 8-state polish & dark-mode parity: `default`, `hover`, `focus-visible`, `active`, `disabled` (with clear reason), `loading`, `empty`, and `error`; contrast and surfaces in dark mode.
- Mobile ergonomics (`390×844`): tap targets (`>= 44px`), drawer usability, single-column adaptation, sticky bars never obscuring focused fields.

#### Track 3 — Average-Human Cognitive Walkthrough & Plain-English Forms (40 pts)
Apply [`references/human_ux_and_forms.md`](references/human_ux_and_forms.md) while walking each persona journey assuming **zero domain-software fluency**:
1. **Goal clarity:** Is it immediately obvious what this screen is asking and why it matters *now*?
2. **Zero-Googling helpfulness:** Can an ordinary human answer every non-obvious field from what is on screen? Check plain-English labels, persistent hint text / `(i)` popovers (*where to find it* + concrete `Example:`), and absence of placeholder-only instructions. **Reject boilerplate/citation-only `(i)` popovers** (e.g. `"California return input. See FTB 540 Booklet..."`, `"Enter this value if it applies..."`, `"Use the cited instructions..."`, or text that merely echoes the field label) as `🟠 P1` / `🟡 P2` defects — spot-check `(i)` popovers on state screens too, not just federal examples.
3. **Control ergonomics:** Are controls native to how a human thinks (presets, selects, modals, paper-form ordering) rather than tedious steppers, raw codes, or technical field dumps?
4. **Progressive disclosure & conditional gating:** Are rare edge cases tucked away cleanly until relevant? Does answering one field immediately show/hide dependent fields without jarring jumps or auto-opening raw override panels?
5. **Error recovery, feedback & reassurance:** Do warnings/errors tell the user *what happened* and *how to fix it* in calm human English? Are save status, live totals/impact, navigation breadcrumbs, and next-step CTAs unmistakable?

#### Track 4 — Cross-Screen Consistency & Systemic Root-Cause Synthesis (15 pts)
Stop nitpicking isolated screens — step back and diagnose **systemic patterns**:
- Compare terminology, capitalization, button styles, icon conventions, modal anatomy, empty states, light vs. dark, and desktop vs. mobile across every section.
- Group repeated symptoms under the **shared primitive / component / token / copy layer** that causes them (e.g., form renderer, repeat-group component, document editor shell, design tokens, copy dictionary) so one coherent refactor fixes an entire class of UX defects.

---

## 4. Severity & Scoring

### Severity Levels
- `🔴 P0 blocker` — Cannot complete flow, dangerous/wrong default or guidance, crash, severe clipping/unusable mobile layout, demo-data leak, or unreadable contrast blocking action.
- `🟠 P1 broken/misleading` — Wrong-place or prematurely shown question, duplicated inputs/diagnostics, unexplained technical jargon/`snake_case`, inline-expansion violation, broken jump/focus target, `critical`/`serious` WCAG failure affecting core interaction, or misleading copy/sample.
- `🟡 P2 confusing/cluttered` — AI-slop box-in-box / badge soup / icon soup, weak hierarchy, missing helpful `(i)`/hint context or example, poor control ergonomics (raw stepper/unhelpful layout), awkward wrapping/density, missing disabled/empty explanation, inconsistent terminology.
- `🔵 P3 polish` — Minor spacing, alignment, microcopy tightening, icon consistency, or subtle visual craft upgrade.

### Scorecard (0–100) & Hard Caps
| Track | Weight |
| --- | --- |
| Track 1 — Automated Mechanical, Layout & WCAG 2.2 AA | `20` |
| Track 2 — Design-Director Anti-AI-Slop Visual Craft | `25` |
| Track 3 — Average-Human Cognitive Walkthrough & Forms | `40` |
| Track 4 — Cross-Screen Consistency & Systemic Craft | `15` |
| **Total** | **`100`** |

- `90–100` **A** · `80–89` **B** · `70–79` **C** · `60–69` **D** · `< 60` **F**
- **Hard caps:** Any `🔴 P0` caps at **C (`≤ 79`)**; `>= 3` `🟠 P1` caps at **B- (`≤ 82`)**; any `critical` axe WCAG violation caps at **B- (`≤ 82`)**. Missing screenshot inspection voids the audit.

---

## 5. Required Report Format

Write findings incrementally (do not wait until the end) to `transient_docs/uxaudit_<scope>_<model>_<YYYY-MM-DD>.md`:

1. **Header:** Date, branch/commit SHA, auditor/model, scope, exact sweep command, total screens, `axe-core` summary, `uxSignals` summary.
2. **Overall Scorecard Table:** Track 1–4 scores, total `/ 100`, grade, hard caps applied, severity counts (`🔴`/`🟠`/`🟡`/`🔵`).
3. **Screen-by-Screen Findings:** One `### <screen_id>` subsection for **EVERY** screen ID in `manifest.json`:
   - Screenshot inspected (`shots/<screen_id>.png` [+ `_full.png`]) + key DOM & `axe` metrics
   - Verdict (`Pass` / `Warn` / `Fail`) + concise human-lens & visual-craft critique
   - Numbered findings with severity (`🔴`/`🟠`/`🟡`/`🔵`), Track (`T1–T4`), routing disposition (`A–E` from profile), concrete evidence (selector/copy/screenshot observation), and recommended fix
4. **Systemic Root-Cause Matrix (Track 4):** Table grouping repeated defects by shared component/token/primitive, listing affected screens, root cause, and batch fix recommendation.
5. **Prioritized Action Plan:** Top fixes ordered by user impact ÷ effort (quick high-ROI batch refactors first).

### Mandatory Completion Gates
Before finishing an audit run, verify BOTH exit `0` (using the commands from `docs/UX_AUDIT_PROFILE.md`):
- Coverage check: `node app/scripts/uxaudit_coverage_check.mjs --manifest <manifest.json> --report <report.md>`
- Privacy/PII check (if defined by the repo, e.g., `cargo xtask pii-scan`)

---

## 6. Attribution

Methodology adapted from open-source frameworks under permissive licenses:
- [`pbakaus/impeccable`](https://github.com/pbakaus/impeccable) (Apache-2.0) — anti-AI-slop critique/audit/clarify/distill/polish lens
- [`vercel-labs/agent-skills`](https://github.com/vercel-labs/agent-skills) (`web-design-guidelines`, MIT) — form, focus, and web interface rules
- [`@axe-core/playwright`](https://github.com/dequelabs/axe-core-npm) (MPL-2.0) — automated WCAG 2.2 AA engine
- GOV.UK Service Manual (OGL v3.0), USWDS (public domain), Nielsen's 10 Usability Heuristics, and cognitive walkthrough practice
