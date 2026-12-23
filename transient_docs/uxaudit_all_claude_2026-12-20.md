# taxreturn4all — Independent Full-App UX, Craft & Accessibility Audit

- **Date:** `2026-12-20`
- **Branch / Commit:** `warmstart/t1547-run-an-independent-ruthless-full-app-ux` @ `15f00b16a`
- **Auditor:** Independent `/uxaudit` audit run (human-lens + anti-AI-slop + WCAG 2.2 AA)
- **Scope:** `all` (`welcome`, `personal`, `income`, `deductions`, `other`, `state`, `documents`, `forms`, `review`, `export`, `personas`, `dark`, `mobile`)
- **Exact Sweep Command:** `node app/scripts/uxaudit_sweep.mjs --scope all --out app/test-results/uxaudit/audit_claude`
- **Screens Captured & Visually Inspected:** `50` screens (`68` PNG files — all `50` viewport shots + all `18` `_full.png` full-page captures directly inspected)
- **Automated Probe Summary:** `0` pageErrors, `0` consoleErrors, `0` demo-mode leaks, `0px` horizontal overflow across desktop (`1480×960`) and mobile (`390×844`), `4` screens with auto-flags:
  - `22_command_palette`: `rawFactIdLeaks(us.schf.l34)`
  - `30_export_ty2025_and_1040x`: `stretchedButtons(2: Compute Form 1040-X Diff@878px, Export Form 1040-X PDF@878px)`
  - `31_export_ty2026_gated`: `stretchedButtons(2: Compute Form 1040-X Diff@878px, PDF Export Locked (TY2026)@878px)`
  - `p4_landlord_schc_naics`: `stretchedButtons(10)` on NAICS picker list rows (`678px`) — visually verified as selectable list-option rows needing `role="option"` semantics
- **`@axe-core/playwright` WCAG 2.2 AA Summary:** `57` critical + `102` serious + `0` moderate rule occurrences across `50/50` screens spanning `8` distinct rules:
  1. `aria-required-parent` (critical, `46` screens, `6` nodes/screen — `Sidebar.svelte` `.nav-tab[role="tab"]` missing `role="tablist"`)
  2. `aria-required-children` (critical, `7` screens — `ReviewView.svelte` `.filter-tabs[role="tablist"]` missing `role="tab"` children; `FormsView.svelte` `.table-header[role="row"]` missing `role="columnheader"` children)
  3. `label` (critical, `2` screens — `DocumentsView.svelte` W-2 Box `a` masked SSN input & Box `15` state input)
  4. `select-name` (critical, `2` screens — `DocumentsView.svelte` 1099-B Holding Period `<select>` & 1099-R Box `7` `<select>`)
  5. `color-contrast` (serious, `49` screens, up to `223` nodes/screen — light-mode `--text-muted` on `--bg-sidebar`, `--primary` `#0284c7` with `#fff` text `4.14:1 < 4.5:1`, `--refund` `#059669` on `#ecfdf5` `3.4:1 < 4.5:1`, Forms View `COMPUTED`/`Why?` pills, dark-mode `.btn-done` white-on-cyan & `.ready-warning-note` dark amber on `#141b27`)
  6. `label-content-name-mismatch` (serious, `49` screens, `2–4` nodes/screen — `Sidebar` `.brand-btn`, `TopBar` `.palette-btn`, `RefundMeter` `.fed`/`.ca`/`.ny`/`.il`, `MobileNavBar` `Review (3 issues)`)
  7. `target-size` (serious, `3` screens: `01`, `02`, `35` — `41–52` state checkboxes `#jur-al`..`#jur-wy` `< 24px`)
  8. `aria-input-field-name` (serious, `1` screen: `22_command_palette` — `.palette-list` missing accessible name)
- **Advisory `uxSignals` Summary:** `placeholderOnlyInputs(1)` on `4` document editor screens (`p1_single_w2_editor`, `p3_investor_1099b`, `p5_retiree_1099r_rollover`, `d2_dark_documents_w2`) due to unwired `<label>` on Employer/Payer name inputs; plus visual-only anti-AI-slop & human-UX defects caught directly in pixels (box-in-box nesting, 102+ `COMPUTED` pill soup, 2-line label row misalignments + floating `(i)` icons, raw-ID blocking diagnostics, factually inverted CA 540 payout line labels).
- **Synthetic Data Note:** Audit uses synthetic test data only (`Jordan`, `Casey`, `Summit Civic Systems`, `Cascade Coffee Roasters`, `Pacific Index Brokerage`, `Harbor Stock Plan`, `Sierra Retirement Trust`, `123 Oak St`, `00-0000001`). <!-- pii-ok: synthetic -->

> **Scope Discipline:** Audit-only run. Zero application, Rust, CSS, or test files were modified.

---

## Overall Scorecard

| Track | Weight | Score | Key Drivers |
| --- | :---: | :---: | --- |
| Track 1 — Automated Mechanical, Layout & WCAG 2.2 AA | `20` | **`11`** | `0` overflow/console errors/page errors, but `57` critical & `102` serious axe occurrences across `8` distinct rules (`aria-required-parent`, `aria-required-children`, `label`, `select-name`, `color-contrast`, `label-content-name-mismatch`, `target-size`, `aria-input-field-name`), plus `4` auto-flagged screens (`us.schf.l34`, `878px` Export buttons, NAICS option rows). |
| Track 2 — Design-Director Anti-AI-Slop Visual Craft | `25` | **`17`** | Strong calm paper foundation and Rule 4/4b wins (`BusinessCodeModal`, `RentalDepreciationModal`, compact Documents list, `d1_dark_income_hub`), undermined by `COMPUTED` pill soup on Forms View, box-in-box nesting (`Welcome`, `Personal Step 2`, `Home`, `Foreign Tax`, `Export`), 2-line label misalignment + detached `(i)` icons, dark-mode `.btn-done` / `.ready-warning-note` contrast breaks, and Rule 5 `role="switch"` on 1099-R paper checkbox. |
| Track 3 — Average-Human Cognitive Walkthrough & Forms | `40` | **`25`** | Good progressive disclosure wins (deceased toggle, MFS gating, 1099-DIV creditability card, age-tailored Step 3 collapse), undermined by **factually inverted CA 540 payout labels**, **blocking raw-ID diagnostics** for routine `CA SDI` and `1099-DIV Joint` owner, SALT double-counting trap, missing HSA core controls, NY school district zero-Googling failure, refund-filer Payments mismatch, Schedule E Line 41 override ambiguity, duplicate Filing Status selectors, 3 redundant child SSN questions, and leaked `Federal return facts` / `irs.i1040sd.2025` / `us.tips.business.*` jargon. |
| Track 4 — Cross-Screen Consistency & Systemic Craft | `15` | **`10`** | Consistent three-pane shell and responsive single-column adaptation, but severity flips across tabs (`1 remaining` vs `1 unsupported`), date formats disagree (`MM/DD/YYYY` vs `YYYY-MM-DD`), California copy leaks into Illinois, mode-toggle placement & card counts vary across hubs, and `Check rules` / `Other Taxes & Payme…` / mobile breadcrumbs truncate awkwardly. |
| **Total** | **`100`** | **`63`** | **Grade: `D`** |

### Hard Caps Applied
- `🔴 P0 blocker` findings present — caps overall grade at **C (`≤ 79`)**.
- `>= 3` `🟠 P1 broken/misleading` findings present — caps overall grade at **B- (`≤ 82`)**.
- `critical` `@axe-core/playwright` WCAG violations present — caps overall grade at **B- (`≤ 82`)**.
- **Raw weighted score `63 / 100` (Grade `D`)** sits below all cap ceilings.

### Severity Counts (Screen-by-Screen Findings)
Note: Systemic shell defects (e.g., `Sidebar.svelte` `aria-required-parent`, `tokens.css` `color-contrast`, `label-content-name-mismatch`) are recorded on every screen where they fire so each screen verdict is self-contained, and deduplicated into **12 root-cause batches** in Track 4.

- **`🔴 P0` (blocker / factually wrong / raw-ID blocking ordinary flow):** `5` occurrences across `5` screens (`27_forms_ca540`, `p1_single_health_step`, `p1_single_w2_editor`, `p2_family_child_dep`, `p2_family_1099div`) — `3` distinct root causes.
- **`🟠 P1` (broken / misleading / critical WCAG / auto-flag):** `80` occurrences across `50` screens (detailed per screen below).
- **`🟡 P2` (confusing / cluttered / AI-slop / ergonomics):** `53` occurrences across `44` screens.
- **`🔵 P3` (polish / microcopy / minor spacing):** `16` occurrences across `16` screens.

---

## Screen-by-Screen Findings

Every screen ID in `app/test-results/uxaudit/audit_claude/manifest.json` (`50/50`) is listed below in manifest order with direct pixel inspection notes.

### 01_welcome_ty2025
- **Title:** Welcome Screen (TY2025 Primary + US & CA) · **Persona:** Fresh launch · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/01_welcome_ty2025.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=57`, `buttons=19 (disabled=8)`, `clipped=0`, `overlapping=0`, `autoFlags=clean`, `axe(c=1, s=3, m=0)`
- **Verdict:** **Fail** — Calm two-column landing composition, but blocked by critical ARIA role misuse, tiny state checkbox targets, redundant open-file actions, and a false `• Unsaved` footer indicator before any return is open.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical `aria-required-parent` (`6` nodes) in Sidebar navigation.** `.nav-tab[role="tab"]` elements sit directly inside `<nav class="primary-nav">` with no `role="tablist"` parent. Replace `role="tab"` with semantic `<nav>` buttons using `aria-current="page"`.
  2. `🟠 P1` [T1, D] **Serious `target-size` (`52` nodes) on state jurisdiction checkboxes.** `#jur-al`..`#jur-wy` render `< 24px` clickable checkbox targets. Wrap each checkbox + state name in a `<label>` row with `min-height: 36px` desktop (`44px` mobile).
  3. `🟡 P2` [T1/T2, D] **`color-contrast` (`6` nodes) & `label-content-name-mismatch` (`2` nodes).** `.brand-year`, `.autosave-indicator`, and `.app-version` fall below `4.5:1` on `--bg-sidebar`; `.brand-btn` and `.palette-btn` accessible names omit visible text.
  4. `🟡 P2` [T3, A] **Dual redundant open-file actions.** `Open Saved Return` stacks `File Path` + `Browse...` + `Open Return File` directly above a second button `Choose .t4a from device`, leaving novices guessing which one to click. Unify into one primary `Open .t4a Return…` action with an optional path disclosure.
  5. `🟡 P2` [T3/T4, A] **False `• Unsaved` state with no return open.** The sidebar footer reads `• Unsaved` directly under `No return open` in the brand header. Hide the unsaved indicator until a return session is active.
  6. `🔵 P3` [T2, D] **Box-in-box nesting & list clipping.** `Strict Offline Guarantee` renders as a bordered sub-card inside the bordered `Open Saved Return` card below a large dead vertical gap, and `Delaware Form PIT-RES` clips halfway at the bottom of the state list scroll box.

### 02_welcome_ty2026
- **Title:** Welcome Screen (TY2026 Early Preview + Jurisdictions) · **Persona:** Fresh launch TY2026 selected · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/02_welcome_ty2026.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=46`, `buttons=19 (disabled=8)`, `clipped=0`, `overlapping=0`, `autoFlags=clean`, `axe(c=1, s=3, m=0)`
- **Verdict:** **Fail** — The amber `TY2026 Draft Preview` callout is clear and reassuring, but inherits the exact Welcome/Sidebar WCAG defects and stale `2025` path placeholder.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Welcome/Sidebar WCAG violations.** `aria-required-parent` (critical, `6` nodes) in `Sidebar.svelte`, `target-size` (serious, `41` nodes) on TY2026 state checkboxes `#jur-al`..`#jur-wy`, `color-contrast` (serious, `6` nodes), and `label-content-name-mismatch` (serious, `2` nodes).
  2. `🟡 P2` [T3, A] **Dual open buttons & false `• Unsaved` badge.** Same redundant `Open Return File` vs `Choose .t4a from device` split and `• Unsaved` indicator with no active return as `01_welcome_ty2025`.
  3. `🔵 P3` [T3, B] **Stale tax year in File Path placeholder.** Even with `2026 (Early Preview — Draft Locked)` selected, `File Path` still shows placeholder `C:\Users\...\return-2025.t4a`. Interpolate the selected tax year.

### 29_review_blank
- **Title:** Review & Audit on Fresh Blank US+CA Return · **Persona:** Blank TY2025 US+CA · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/29_review_blank.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=39 (disabled=2)`, `reviewBadge=4`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Clean card layout, but contains critical `tablist` ARIA errors, scary `UNSUPPORTED` framing for an unanswered CA health question, and mismatched jump destination labels.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical `aria-required-children` (`1` node) + `aria-required-parent` (`6` nodes).** `.filter-tabs` carries `role="tablist"` without `role="tab"` on its filter buttons (`All (4)`, `Errors (3)`, `Unsupported (1)`); `Sidebar.svelte` `.nav-tab[role="tab"]` lacks `role="tablist"`.
  2. `🟠 P1` [T3/T4, A/C] **Unanswered CA health coverage framed as `UNSUPPORTED` with conflicting jump labels.** Fresh blank return displays purple `UNSUPPORTED`: *"Confirm full-year household health coverage or complete unsupported FTB 3853"* pointing to `California -> Full-year health coverage`, while Inspector points to `Step 5 · Health Coverage`. Scares ordinary insured filers into believing CA returns are unsupported before they even answer Step 5.
  3. `🟡 P2` [T1/T2, D] **`color-contrast` (`30` nodes) & `label-content-name-mismatch` (`4` nodes).** Low contrast on muted sidebar labels, `.fed`/`.ca` green refund badges (`#059669` on `#ecfdf5`), and disabled `Compare Return` button; accessible name mismatch on `.brand-btn`, `.fed`, `.ca`, and Review badge.
  4. `🔵 P3` [T2, A] **Unexplained disabled button.** `Compare Return` is disabled with no muted inline hint explaining it unlocks after selecting a prior-year `.t4a` or `.pdf` file.

### 03_personal_step1_about_you
- **Title:** Personal Wizard Step 1: About You · **Persona:** Blank TY2025 US+CA · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/03_personal_step1_about_you.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=8`, `buttons=45 (disabled=1)`, `reviewBadge=4`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Crisp, balanced 12-column field layout, but opens with schema jargon (`Federal return facts` / `0 of 121`), truncates sidebar navigation at 1480px, and uses disappearing placeholder-only date formatting.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, B] **Schema jargon & intimidating raw count in interview header.** Displays **`Federal return facts`** and **`0 of 121 guided questions answered`** (most of those 121 facts are optional branches a W-2 filer never touches). Rename to `Federal Return` and report section/step progress instead of raw schema totals.
  3. `🟡 P2` [T2/T3, A/D] **Sidebar truncation, bordered step pills & mismatched badge tone.** `Other Taxes & Payme…` truncates with ellipsis at `1480×960`; the 5-step progress bar uses bordered pill cards instead of flat underline tabs (Rule 3); `Review & Audit` shows yellow `4` while the Inspector shows calm blue `4 remaining`.
  4. `🟡 P2` [T3, A/B] **Placeholder-only date format & free-text state box.** `Your date of birth` relies solely on disappearing placeholder `MM/DD/YYYY` (no persistent format hint); `Your Social Security number (SSN)` lacks a format hint (`XXX-XX-XXXX`); `State (2-letter code)` should be a state `<select>` dropdown.

### 04_personal_step2_single
- **Title:** Personal Wizard Step 2: Life Events (Unmarried or Legally Separated) · **Persona:** Unmarried TY2025 US+CA · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/04_personal_step2_single.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=41 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Deceased dates are cleanly gated behind the opt-in checkbox, but the 2-line question floats its `(i)` icon far to the right and wraps the deceased toggle in a nested box.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2, A/D] **Detached floating `(i)` icon on wrapped label.** On `"Did you pay more than half the cost of keeping up your home in 2025?"`, the `(i)` help button floats far right away from `"2025?"` due to flex alignment in `QuestionRenderer.svelte`. Anchor `(i)` inline immediately after the final word.
  3. `🟡 P2` [T2, D] **Box-in-box nesting on deceased opt-in toggle.** The deceased-taxpayer checkbox sits inside a sunken gray bordered box inside the bordered white card (Rule 3). Separate with a subtle hairline divider instead.
  4. `🔵 P3` [T3, B] **Inherited header jargon.** Still displays `Federal return facts` / `1 of 121 guided questions answered`.

### 05_personal_step2_married
- **Title:** Personal Wizard Step 2: Life Events (Married, Death Toggle Unchecked) · **Persona:** Married TY2025 US+CA · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/05_personal_step2_married.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=5`, `buttons=54 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Good progressive disclosure for spouse fields and deceased toggle, but two-column row misalignment and a jumping question denominator erode polish and trust.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2, A/D] **Two-column `<QuestionRenderer>` row misalignment & floating `(i)` icons.** Row 2 (`Did your spouse live...` 1-line vs `Did you pay more than half...` 2-line) and row 5 (`Can someone else claim...` 1-line vs `Does your spouse have...` 2-line) shift the right-column Yes/No buttons down `~18px` relative to their left-column siblings, while `(i)` icons detach to the right edge.
  3. `🟡 P2` [T3, B] **Unstable progress denominator & box-in-box toggle.** Selecting `Married` abruptly jumps the header counter from `1 of 121` to `1 of 132 guided questions answered`. Deceased toggle remains inside a nested bordered gray sub-card.

### 06_personal_step2_married_deceased
- **Title:** Personal Wizard Step 2: Life Events (Deceased Opt-in Checked) · **Persona:** Married + Deceased Opt-in · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/06_personal_step2_married_deceased.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=7`, `buttons=56 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Clean gating of both death-date inputs with no duplicate spouse field, but expands a second nested bordered box and shifts pronoun voice.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2, D] **Double box-in-box nesting & sibling row misalignment.** Checking the deceased toggle stacks a **second** gray bordered sub-card directly beneath the first gray bordered box inside the main white card, on top of the row-2 / row-5 Yes/No misalignment and floating `(i)` icons.
  3. `🔵 P3` [T3, B] **Pronoun drift & placeholder-only date format.** Switches from second-person (`Your date of birth` on Step 1) to third-person (`Taxpayer's date of death`); date format `MM/DD/YYYY` appears only as disappearing placeholder text.

### 07_personal_step3_family
- **Title:** Personal Wizard Step 3: Family & Dependents (1 Person Added) · **Persona:** Married + 1 Dependent · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/07_personal_step3_family.png`, `shots/07_personal_step3_family_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1587px`, `inputs=9`, `buttons=99 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Strong `Who to add / Do not add yourself or your spouse` callout and clean underline tab + `[+]` + in-panel `Remove`, but overwhelms novices with 3 nearly identical SSN/TIN due-date questions and an 18-pill Relationship grid.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, B] **Three consecutive near-duplicate SSN/TIN due-date questions.** Right after asking for the dependent's SSN/ITIN, Step 3 displays all three upfront before DOB is entered: `Does this person have an SSN valid for employment by the due date?`, `SSN valid for Earned Income Credit (issued on or before return due date)?`, and `Does this person have a valid SSN, ITIN, or ATIN by the due date?`. Consolidate into a single clear question or derive automatically from the entered SSN/TIN type.
  3. `🟡 P2` [T2/T3, A/D] **Oversized radio grids causing `1587px` vertical sprawl.** `Relationship to you` renders `18` radio pill boxes across 4 uneven rows (`Other household member` wraps to 2 lines), and `Citizenship or residency status` stacks `5` full-width radio rows. Use a clean `<select>` (or 4 common options + `<select>`) for both.
  4. `🟡 P2` [T2, A/D] **Echoed tab heading & floating `(i)` icons.** `Dependent 1` heading immediately repeats the active `Dependent 1` tab directly above it; wrapped bottom-row labels detach their `(i)` icons far right.

### 08_personal_step4_mfj
- **Title:** Personal Wizard Step 4: Filing Status (MFJ Selected) · **Persona:** Married Filing Jointly · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/08_personal_step4_mfj.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=0`, `buttons=44 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Shows the exact same 5 Filing Status choices twice in two completely different orders, forcing unnecessary scanning and visual clutter.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T2/T3, A] **Duplicate Filing Status selector in conflicting orders.** Top renders 5 recommendation cards (`MFJ`, `QSS`, `HoH`, `Single`, `MFS` in an awkward 4+1 orphan grid) AND immediately below renders `"Choose your 2025 filing status *"` as 5 full-width radio rows in a different order (`Single`, `MFJ`, `MFS`, `HoH`, `QSS`). Merge into one accessible radio-card selector with inline recommendation badges.
  3. `🟡 P2` [T2, D] **Awkward badge wrap.** On the `Qualifying Surviving Spouse` card, the `Check rules` pill breaks onto two cramped lines (`Check` / `rules`).

### 09_personal_step4_mfs
- **Title:** Personal Wizard Step 4: Filing Status (MFS Selected) · **Persona:** Married Filing Separately · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/09_personal_step4_mfs.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=0`, `buttons=50 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — MFS-only spouse questions and the California community property reminder are cleanly gated behind MFS, but inherits the duplicate Filing Status selector from Step 4.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T2/T3, A] **Duplicate Filing Status cards + mismatched radio list & `Check rules` wrap.** Same structural duplication and 4+1 orphan grid as `08_personal_step4_mfj`.
  3. `🔵 P3` [T3, B] **Publication jargon in CA reminder banner.** Move inline `(IRS Pub. 555 / FTB Pub. 1031)` and `Form 8958` citations inside an `(i)` popover or quiet footnote so the plain-English 50/50 split explanation stays effortless to skim.

### 10_income_hub
- **Title:** Wages & Income Hub (With W-2 & 1099-INT Entered) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/10_income_hub.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=44 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Clear quick-add tax document grid and green `1 entered` states, but mixes sunken segmented chrome, uneven wrapped card action alignment, and conflicting severity colors for the same single remaining item.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `29` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2/T4, A/D] **Sunken toggle well, wrapped `+ Add` shift & missing topic count.** `I'll choose what applies | Walk me through everything` sits in a sunken bordered box-in-box well; `1099-G Government Payments` wraps to 2 lines shifting `+ Add` vertically relative to sibling cards; `Self-Employment & Freelance (Schedule C)` omits its `"0 of X answered"` count while all 4 sibling cards show it.
  3. `🟡 P2` [T3/T4, A] **Three conflicting visual signals for one item.** The exact same unanswered CA health-coverage item renders as a brown `!` on `California` in the sidebar, a yellow `1` badge on `Review & Audit`, and a calm blue `1 remaining` pill in the Inspector. Also `Mark completed` checkbox at bottom-left gives no context on what checking it does.

### 11_income_topic_business
- **Title:** Wages & Income: Self-Employment & Freelance (Schedule C) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/11_income_topic_business.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=0`, `buttons=30 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Great top-anchored `← Back to topics` (Rule 4) and compact `+ Add business` button (Rule 1), with helpful joint-return owner guidance; minor header jargon and empty-state phrasing gaps remain.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2/T3, A/B] **Header jargon & bare `0 of 5 added` label.** Still shows `Federal return facts` / `11 of 135 guided questions answered` above the topic; `0 of 5 added` lacks a brief plain-English note (unlike Step 3's Form 1040 helper) explaining the 5-business limit or telling users to click `Done` if they have none.

### 12_income_topic_rental_k1
- **Title:** Wages & Income: Rental Properties & Schedule K-1 · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/12_income_topic_rental_k1.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=37 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Shows advanced rental questions and an ambiguous manual `Line 41` dollar override immediately even when `0 of 3` properties have been added, with no K-1 guidance.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/B] **Premature & ambiguous Schedule E Line 41 override (no K-1 path).** With `0 of 3` rental properties added, the screen immediately displays `Do you qualify as a real estate professional...?`, `Schedule E Question A: Did you make any payments...`, and `Schedule E net rental, royalty, partnership, or estate income (Line 41)` (`$0.00`). A novice has no idea whether Line 41 overrides or adds to properties entered above, and sees zero K-1 guidance despite the sweep label (`rental_k1`). Gate `Real estate professional` and `Question A` behind having a property, and tuck Line 41 behind an explicit manual-override disclosure.
  3. `🔵 P3` [T2, D] **Code-first label.** `Schedule E Question A:` leads with IRS form-line numbering instead of plain English.

### 13_income_topic_investments
- **Title:** Wages & Income: Stocks, Crypto & Investment Details · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/13_income_topic_investments.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=8`, `buttons=31 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Excellent Rule 4b structure (1099-B navigates to Tax Documents, crypto gated cleanly behind Yes/No), but leaks a raw internal source citation ID in visible body copy and hides the affordance on the bottom disclosure.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, B] **Raw internal source-ID leak in body text.** Section 3 displays `"...until completely used (irs.i1040sd.2025 p. 10)."` Replace with plain English (`IRS Schedule D Instructions, p. 10`) or move inside an `(i)` popover.
  3. `🟡 P2` [T2, A] **Missing disclosure caret.** `"Specialized & Pass-Through Capital Items (Schedule K-1 / Forms 4797, 6252, 6781)  Advanced / Rarely Needed"` renders with no chevron/triangle indicator, reading like static disabled text rather than a clickable expander.

### 14_deductions_hub
- **Title:** Deductions & Credits Hub (Pick What Applies) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/14_deductions_hub.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=40 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — The live Standard (`$31,500.00`) vs Itemized (`$4,100.00`) comparison strip is very helpful, though toggle placement, card progress counts, and the 10-card grid rhythm need consistency polish.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2/T4, A/D] **Inconsistent mode-toggle placement, missing count & orphan card.** `I'll choose what applies | Walk me through everything` drops to a second left-aligned row (unlike right-aligned header placement in `10_income_hub` and `18_other_hub`); `Medical & Dental Expenses` omits `"0 of X answered"` while all 9 sibling cards display it; 10 cards leave `IRA Contributions & Saver's Credit` as a lone orphan on row 4.
  3. `🔵 P3` [T3, B] **Minor line-number jargon.** Summary header `APPLIED TO FORM 1040 LINE 12E` can be simplified to `APPLIED DEDUCTION` with the line reference secondary.

### 15_deductions_topic_home
- **Title:** Deductions: Home Mortgage & Property Taxes (Schedule A) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/15_deductions_topic_home.png`
- **Metrics:** `overflow=0px`, `inputs=7`, `buttons=40 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Helpful `Import Form 1098 with AI / PDF` shortcut and live `Standard deduction wins` callout, but creates a direct SALT double-counting trap against the pre-pulled `$4,100.00` W-2 withholding.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `27` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, B] **SALT double-counting trap.** The summary strip shows `ITEMIZED (SCHEDULE A L17) $4,100.00` (auto-pulled from W-2 Box 17 CA withholding) while every field below reads `$0.00`, YET the label instructs `"State and local income taxes paid (including W-2/1099 withholding)"`. Novices will re-type their `$4,100` W-2 withholding and double-count it. Explicitly state `"Already pulled from W-2/1099: $4,100.00 — enter only additional payments"` right below the label.
  3. `🟡 P2` [T2, A/D] **Misaligned 2-column inputs, detached `(i)` icons & box-in-box summary.** In Section 2, 2-line labels push inputs down relative to 1-line siblings and float `(i)` icons far right; the top summary strip renders as a bordered gray box inside the bordered white card.

### 16_deductions_topic_education
- **Title:** Deductions: Education Credits & Students (Form 8863) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/16_deductions_topic_education.png`
- **Metrics:** `overflow=0px`, `inputs=2`, `buttons=38 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Ungated educator dollar inputs appear before answering the Yes/No eligibility question, rows misalign vertically, and there is no link to Form 1098-T in Tax Documents.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/B] **Ungated educator expense fields & missing 1098-T link.** Both `$0.00` educator expense boxes appear immediately even when the user has not answered `Yes` to `"Were you an eligible K–12 teacher or educator?"`. Also provides no link/guidance to import or enter Form 1098-T in Tax Documents.
  3. `🟡 P2` [T2, A/D] **Horizontal row misalignment.** 1-line Yes/No questions on the left sit beside 2-line `$0.00` expense inputs on the right, shifting right-column controls down `~18px` with floating `(i)` icons.

### 17_deductions_topic_hsa
- **Title:** Deductions: Health Savings Accounts (HSA / Form 8889) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/17_deductions_topic_hsa.png`
- **Metrics:** `overflow=0px`, `inputs=2`, `buttons=30 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Topic subtitle promises HDHP coverage type and qualified medical distributions, yet the screen displays only 2 manual Line 2 contribution fields with no links to HDHP settings, W-2 Box 12 Code W, or Forms 1099-SA / 5498-SA.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `21` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/B] **Missing promised HSA workflow controls.** Subtitle promises *"HDHP coverage type, personal contributions, and qualified medical distributions"*, yet only `Your personal HSA contributions` and `Spouse's personal HSA contributions` exist here. Add a direct link/summary to Personal Step 5 HDHP coverage, show any W-2 Box 12 Code W payroll contributions, and link to Form 1099-SA / 5498-SA entry in Tax Documents.
  3. `🔵 P3` [T2, D] **Detached `(i)` icons & dead space.** Both 2-line labels detach their `(i)` icons far right above `500px+` of empty canvas.

### 18_other_hub
- **Title:** Other Taxes & Payments Hub · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/18_other_hub.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=32 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Clean, uncluttered two-card hub, but advertises a `foreign accounts` section that does not exist on the screen.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `20` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, B] **Misleading subtitle promise.** Subtitle reads *"Review estimated payments, **foreign accounts**, and foreign tax credits if any apply"*, yet only `Payments, Extensions & Estimated Taxes` and `Foreign Tax Credit` cards are shown — no FBAR / Schedule B Part III / Foreign Accounts card is present.
  3. `🔵 P3` [T2, D] **Sunken toggle well & unexplained checkbox.** Same sunken bordered pill well on the mode switcher and vague `Mark completed` checkbox.

### 19_other_topic_payments
- **Title:** Other Taxes: Payments, Extensions & Estimated Taxes · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/19_other_topic_payments.png`
- **Metrics:** `overflow=0px`, `inputs=5`, `buttons=39 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Poor grouping and cognitive mismatch: asks a taxpayer with a `$4,464.00` refund how much they are enclosing by check as field #1, mixed with ungrouped 2024 Form 2210 safe-harbor inputs.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `21` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/B] **Ungrouped refund-filer mismatch.** Taxpayer is due a `$4,464.00` refund, yet the first input asks `"Amount you plan to enclose by check or money order (enter $0 if paying online or due a refund)"`, immediately followed without section headers by 4 prior-year 2024 safe-harbor questions (`2024 AGI`, `$0 total federal tax liability`, `full 12-month tax year`, `2024 Form 1040 Line 24`). Group into: (1) `Estimated & Extension Payments`, (2) collapsed `Prior-Year Safe Harbor (only if you owe $1,000+)`, and (3) `Check / Money Order` only when balance due > `$0`.
  3. `🟡 P2` [T2, A/D] **Misaligned sibling rows.** Rows 1 and 3 shift inputs vertically where 2-line labels sit beside 1-line labels, with detached `(i)` icons.

### 20_other_topic_foreign_tax
- **Title:** Other Taxes: Foreign Tax Credit · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/20_other_topic_foreign_tax.png`
- **Metrics:** `overflow=0px`, `inputs=2`, `buttons=30 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Great plain-English explanation of VXUS/VTIAX Box 7 foreign taxes and a clean link to Documents, though Section 2 still asks the direct-credit election even when `$0.00` foreign tax exists.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `26` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, A] **Premature election when foreign tax is `$0.00`.** Even with `None entered yet` (`$0.00`), Section 2 still asks `"Do you want to claim the Foreign Tax Credit directly without Form 1116 (up to $600)?"`. Gate or soften until Box 7 / Box 6 foreign tax > `$0`.
  3. `🔵 P3` [T2, D] **Box-in-box strip & inconsistent decimals.** Summary strip uses a nested bordered gray box and mixes `$600` (no cents) next to `$0.00`.

### 22_command_palette
- **Title:** Search Dialog (Ctrl+K) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/22_command_palette.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=3`, `buttons=52 (disabled=1)`, `rawLeaks=1`, `autoFlags=rawFactIdLeaks(us.schf.l34)`, `axe(c=1, s=3, m=0)`
- **Verdict:** **Fail** — Clean keyboard-first command palette layout, but auto-flagged for leaking a raw internal fact ID in the search placeholder and missing an accessible name on `.palette-list`.
- **Findings:**
  1. `🟠 P1` [T1/T3, B] **Auto-flagged `rawFactIdLeaks(us.schf.l34)`.** Input placeholder reads `"Search sections, forms, or any tax field (e.g. f8880, us.schf.l34)..."`. Replace with human examples: `"(e.g. W-2, mortgage interest, Form 8880, California)"`.
  2. `🟠 P1` [T1, D] **Serious `aria-input-field-name` (`1` node) + systemic Sidebar WCAG issues.** `.palette-list` lacks an accessible name; `Sidebar.svelte` triggers `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `30` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T3, B] **Jargon subtitle & repetitive pill tags.** `Other Taxes & Payments` subtitle mentions `Form 2210` and `Schedule B Part III` (neither visible on `18_other_hub`); every row stamps repetitive bordered `SCREEN` / `INTERVIEW` chips on the right.

### 21_advanced_search_dialog
- **Title:** Search & Edit All Fields Drawer ("deduction") · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/21_advanced_search_dialog.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=26`, `buttons=71 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Useful power-user drawer, but exposes an unexpanded wildcard template key (`us.tips.business.*.other_deductions`) as a live editable input alongside raw catalog labels.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `26` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, B/C] **Wildcard template & raw internal key labels leaked as editable fields.** Renders `us.tips.business.*.other_deductions` literally labeled **`"Tips business * other deductions"`** and `us.f8283.input.deduction` labeled **`"F8283 input deduction"`**. Exclude unexpanded `*` template keys from editable search results and humanize remaining catalog labels.
  3. `🔵 P3` [T3, B] **Schema jargon in drawer header.** Says `(Federal return facts)` and `(total 1011 in federal)`.

### 23_documents_populated
- **Title:** Tax Documents Screen (W-2 Selected + AI Intake Panel) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/23_documents_populated.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=34 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Clean compact hairline document list honoring Rule 4b, but switching to Tax Documents abruptly flips the same CA health-coverage item from blue `1 remaining` to alarming purple `1 unsupported`.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3/T4, A] **Inspector severity flips on tab switch.** The exact same unanswered CA health-coverage item that showed calm blue `1 remaining` in Guided Interview (`10`–`20`) turns into purple **`1 unsupported`** in Tax Documents (`23`), Forms View (`25`–`27`), and Export (`30`). Unify Inspector classification across all tabs.
  3. `🟡 P2` [T2/T4, A] **Missing `edit` pictogram & bare checkbox.** `Edit` button lacks an `Icon.svelte` `edit` icon while sibling `Delete` has a trash icon; `Mark completed` checkbox lacks contextual helper copy.

### 25_forms_f1040
- **Title:** Forms View: Federal Form 1040 · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/25_forms_f1040.png`, `shots/25_forms_f1040_full.png`
- **Metrics:** `overflow=0px`, `scrollH=4760px`, `inputs=0`, `buttons=146 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Leaks 20+ internal EIC worksheets straight into the top of Form 1040 despite the worksheet toggle being OFF, floods every single row with low-contrast `COMPUTED` pill soup (`223` axe contrast nodes), and wraps 14 forms across 4 cramped rows.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical `aria-required-children` (`1` node) + `aria-required-parent` (`6` nodes).** `.table-header[role="row"]` lacks `role="columnheader"` children; `Sidebar.svelte` `.nav-tab[role="tab"]` lacks `role="tablist"`.
  2. `🟠 P1` [T3, A/C] **Internal EIC worksheets leak into default Form 1040 view.** Even with `Show internal worksheets (100)` toggled OFF, rows 1–2 are `us.f1040.ws.eic_a.l1` (*Worksheet A earned income*) and `us.f1040.ws.eic_step5.l1` (*Step 5 wages*), with `20+` `ws.eic_*` rows interleaved throughout Form 1040. Filter `*.ws.*` consistently out of default view.
  3. `🟠 P1` [T1/T2, D] **`223` `color-contrast` violations & AI-slop `COMPUTED` pill soup.** Every one of the `102` rows stamps an identical low-contrast light-blue `COMPUTED` pill (pure noise since all lines in this view are computed) plus low-contrast `Why?` pills. Remove the redundant `COMPUTED` badge and raise `Why?` contrast to `>= 4.5:1`.
  4. `🟡 P2` [T2/T3, A] **Cramped 4-row form tab bar with irrelevant `$0` forms.** Wraps `14` forms inside a sunken box including `Form 8582`, `Form 4562`, `Form 8283`, `CA Form 540NR`, `CA Form 3801`, and `CA Form 3885A` for a simple full-year W-2 resident. Group active forms separately from `$0`/inactive schedules.

### 26_forms_explain_drawer
- **Title:** Forms View: Why? Explain Drawer / Inspector Open · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/26_forms_explain_drawer.png`, `shots/26_forms_explain_drawer_full.png`
- **Metrics:** `overflow=0px`, `scrollH=4760px`, `inputs=0`, `buttons=146 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — The `WHY THIS NUMBER?` drawer layout itself is clean with clickable inputs and citations, but opens on a leaked internal EIC worksheet and displays raw formula IDs without a plain-English summary.
- **Findings:**
  1. `🟠 P1` [T1, D] **Same FormsView/Sidebar WCAG violations.** `aria-required-children` (critical, `1` node on `.table-header`), `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `220` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/C] **Opens on leaked `ws.eic_*` row with raw formula/citation jargon.** Clicking the first row's `Why?` button explains internal `us.f1040.ws.eic_a.l1` instead of Form 1040 Line 1a Wages, showing raw formula `us.f1040.ws.eic_step5.l5` and terse citation shorthand `i1040gi (2025) pp.40-48` without a plain-English explanation line.

### 27_forms_ca540
- **Title:** Forms View: California Form 540 · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/27_forms_ca540.png`, `shots/27_forms_ca540_full.png`
- **Metrics:** `overflow=0px`, `scrollH=3354px`, `inputs=0`, `buttons=112 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — **Critical `🔴 P0` factual label inversion** on California Form 540 refund/payout lines tells a filer receiving a `$2,406.00` refund that `$2,406.00` is both applied to next year's estimated tax and donated to voluntary contributions!
- **Findings:**
  1. `🔴 P0` [T3, B] **Factually inverted / wrong California Form 540 payout line labels (`app/src/lib/engine/guided.ts:1396`).** On a return with a `$2,406.00` refund:
     - `ca.f540.l97` (Overpaid tax) is labeled **`"Amount you want applied to next year's estimated tax"` = `$2,406.00`**.
     - `ca.f540.l99` (Overpaid tax available) is labeled **`"Total voluntary contributions"` = `$2,406.00`**.
     - `ca.f540.l93` & `l95` share duplicate label `"Payment/tax balance"`; `l99` & `l110` share duplicate label `"Total voluntary contributions"`.
     - `ca.f540.refund_or_owed` displays **positive `$2,406.00`** under the contradictory label **`"Net California refund (negative) or balance due (positive)"`**.
     Fix the display label mapping in `guided.ts` (never edit immutable `t4a-ca-2025` math).
  2. `🟠 P1` [T1, D] **Same FormsView/Sidebar WCAG violations.** `aria-required-children` (critical, `1` node), `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `157` nodes from `COMPUTED` pill soup + `Why?`), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T2/T3, A/B] **Duplicate filing-status rows.** `ca.f540.l1`..`l5` appear back-to-back with `ca.f540.l1.single`..`l5.survivor` (`10` rows for `5` filing statuses).

### 28_review_populated
- **Title:** Review & Audit Diagnostics (Populated MFJ US+CA Return) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/28_review_populated.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=35 (disabled=2)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Clean diagnostic card layout, but repeats the `tablist` critical ARIA error and misclassifies unanswered CA health coverage as `UNSUPPORTED` with conflicting jump labels.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical `aria-required-children` (`1` node) + `aria-required-parent` (`6` nodes).** `.filter-tabs[role="tablist"]` lacks `role="tab"` on its buttons; `Sidebar.svelte` `.nav-tab[role="tab"]` lacks `role="tablist"`. Plus `color-contrast` (serious, `18` nodes) and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3/T4, A/C] **Misleading `UNSUPPORTED` framing & conflicting jump destination.** Same unanswered CA health-coverage item shows `UNSUPPORTED` (`California -> Full-year health coverage`) in main pane while Inspector points to `Step 5 · Health Coverage`.
  3. `🔵 P3` [T2, A] **Disabled `Compare Return` button lacks explanation.** Low contrast and no helper text stating why it is disabled.

### 30_export_ty2025_and_1040x
- **Title:** Export Official PDF & Form 1040-X Amended Return (TY2025) · **Persona:** MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/30_export_ty2025_and_1040x.png`, `shots/30_export_ty2025_and_1040x_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1406px`, `inputs=10`, `buttons=39 (disabled=1)`, `reviewBadge=1`, `autoFlags=stretchedButtons(2)`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Auto-flagged 878px stretched Form 1040-X buttons, confusing enabled PDF CTAs below a blocking red banner, raw SHA-256 nonresident blank downloads shown to a full-year resident, and an entire 10-field Form 1040-X workstation expanded upfront.
- **Findings:**
  1. `🟠 P1` [T1/T2, D] **Auto-flagged Rule 1 `stretchedButtons` (`2` buttons @ `878px`).** `Compute Form 1040-X Diff` and `Export Form 1040-X PDF` stretch full card width (`878px`). Place both in a compact inline row (`align-self: flex-start`).
  2. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `27` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟠 P1` [T3, A] **Severe novice clutter & conflicting export signals.** (a) Red banner warns *"Resolve errors or unsupported scope items in Review & Audit before generating a paper filing package"* yet BOTH `Generate Filing Package (PDF)` and `Download / Share PDF Package` remain bright, enabled, stacked full-width buttons with no explanation of how they differ; (b) `Official State Blank PDFs (On-Demand Cache)` exposes **nonresident** `f540nr` & `schcanr` with raw `SHA-256` hashes and bright blue `Download & Verify` CTAs to a **full-year CA resident**; (c) the full 10-field **Amend Return (Form 1040-X)** editor is expanded upfront for every first-time filer, with redundant path + raw `<input type="file">` (`Choose File No file chosen`) and `$`-less `0.00` inputs. Move unneeded blank downloads and Form 1040-X behind collapsed disclosures or a secondary tab.
  4. `🟡 P2` [T2, D] **Box-in-box nesting.** `Included Official Forms` stacks `3` bordered gray mini-cards inside a bordered card; `Mailing addresses` sits inside a gray bordered sub-card.

### 31_export_ty2026_gated
- **Title:** Export Official PDF Screen on TY2026 Early Preview (Draft Gate) · **Persona:** Fresh TY2026 Return · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/31_export_ty2026_gated.png`, `shots/31_export_ty2026_gated_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1214px`, `inputs=10`, `buttons=34 (disabled=6)`, `reviewBadge=2`, `autoFlags=stretchedButtons(2)`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — The amber TY2026 preview lock banner is crystal clear and correctly disables PDF export, but inherits the 878px stretched Form 1040-X buttons and upfront amended-return clutter.
- **Findings:**
  1. `🟠 P1` [T1/T2, D] **Auto-flagged Rule 1 `stretchedButtons` (`2` buttons @ `878px`) + systemic Sidebar WCAG violations.** `Compute Form 1040-X Diff` and `PDF Export Locked (TY2026)` stretch `878px` edge-to-edge; `Sidebar.svelte` triggers `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `20` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, A] **Upfront Form 1040-X sprawl & truncated Inspector message.** Full 10-field Form 1040-X workstation remains expanded with raw `<input type="file">` and `$`-less `0.00` inputs; Inspector truncates `"Confirm full-year household health coverage or complete unsupported Form…"` cutting off `FTB 3853`.

### 32_state_california
- **Title:** State Interview: California (Form 540 / Residency) · **Persona:** Fresh TY2025 US+CA · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/32_state_california.png`
- **Metrics:** `overflow=0px`, `scrollH=1000px`, `inputs=1`, `buttons=61 (disabled=2)`, `reviewBadge=4`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — Clean single-card layout, though it forces novices to re-answer federal filing status, dependent count, and full-year health coverage without explaining auto-sync or prefill.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, A/B] **Redundant re-entry of Federal answers.** Asks `California filing status` (5 full-width radio rows) and `Number of qualifying California dependents` (`[- 0 +]` stepper) from scratch with no note on matching/prefilling from Federal Steps 3 & 4, and duplicates `Entire tax household had qualifying health coverage all year` from Federal Step 5.
  3. `🔵 P3` [T2, D] **Tight fold clipping.** Bottom `Back to Federal` and `Proceed to Review & Audit` buttons sit just past the `960px` fold (`scrollH=1000px`), partially clipped at the bottom edge.

### 33_state_new_york
- **Title:** State Interview: New York (IT-201 / NYC & Yonkers) · **Persona:** Fresh TY2025 US+NY · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/33_state_new_york.png`, `shots/33_state_new_york_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1142px`, `inputs=4`, `buttons=60 (disabled=1)`, `reviewBadge=2`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Fails the Zero-Googling test on NY's 3-digit school district code (no lookup modal unlike Schedule C NAICS) and shows NYC/Yonkers living-quarters questions before residency is selected.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `20` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A/B] **Zero-Googling failure on NY School District + raw item codes.** Prompts for `New York State permanent home county name`, `School district name`, and `3-digit school district code` as raw free-text boxes with **no lookup modal/dropdown** (unlike `BusinessCodeModal` for NAICS). Also surfaces `(Item E)` / `(Item E(1))` jargon and both NYC and Yonkers living-quarters questions upfront before residency is chosen.
  3. `🟡 P2` [T2, A/D] **Row misalignment & orphan card.** `3-digit school district code` (1-line) misaligns with `Sales or compensating use tax owed (mandatory entry, enter 0 if none)` (2-line) + floating `(i)` icon; `New York Deductions & Modifications` sits as an orphan card on row 2.

### 34_state_tier2_il
- **Title:** State Interview: Illinois (Tier-2 State Sample) · **Persona:** Fresh TY2025 US+IL · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/34_state_tier2_il.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=2`, `buttons=50 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Leaks hardcoded California HSA tax-difference copy onto the Illinois state adjustments card (wrong tax law context for IL filers!).
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `21` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3/T4, B] **Wrong state copy leaked from California (`app/src/lib/engine/guided.ts:442`).** Illinois's `State Income & Deduction Adjustments` card displays the hardcoded California subtitle **`"HSA differences, charitable contribution caps, and MFS living-apart rules"`** — Illinois conforms to federal HSA rules. Parameterize adjustment subtitles per jurisdiction.
  3. `🟡 P2` [T2/T3, A/D] **Floating `(i)` icons & truncated Inspector note.** Wrapped 2-line Illinois labels detach `(i)` icons far right; Inspector truncates `"Illinois full-year resident Form IL-1040 is supported; part-year and nonresident…"` under blue `3 remaining`.

### p1_single_health_step
- **Title:** Persona 1 (Single W-2): Personal Step 5 Health Coverage & HDHP · **Persona:** P1: First-Time Single W-2 Filer · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p1_single_health_step.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=4`, `buttons=37 (disabled=1)`, `reviewBadge=2`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — The Step 5 main card itself is calm, clear, and novice-friendly, but the Inspector flashes a blocking `🔴 P0` raw fact-ID error triggered by entering standard `CA SDI` on W-2 Box 14.
- **Findings:**
  1. `🔴 P0` [T3, C] **Raw fact-ID blocking diagnostic leaked into Inspector for routine CA W-2.** Right-hand Audit Check displays purple `1 unsupported`: **`us.w2.0.box14 requires a form or situation not implemented in the TY2025 federal core`** triggered by entering standard `CA SDI` in W-2 Box 14 (see `p1_single_w2_editor`).
  2. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `22` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🔵 P3` [T4, A] **Misplaced sidebar `!` indicator.** Sidebar shows amber `!` on `Wages & Income` and `California`, while `Personal & Family` shows only a calm blue partial-circle even though Step 5 hosts the remaining CA health question.

### p1_single_w2_editor
- **Title:** Persona 1 (Single W-2): W-2 Manual Editor (Box 12/14 + Blank EIN Warning) · **Persona:** P1: First-Time Single W-2 Filer · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p1_single_w2_editor.png`, `shots/p1_single_w2_editor_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1320px`, `inputs=26`, `buttons=62 (disabled=1)`, `reviewBadge=2`, `uxSignals=placeholderOnlyInputs(1)`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Paper-form Box 1–20 order, amber blank-EIN highlight, and trash-icon delete button are well crafted, **but** the app contradicts its own Box 14 helper text by firing a blocking raw-ID error on `CA SDI`, and omits programmatic labels on Boxes `a`, `c`, and `15`.
- **Findings:**
  1. `🔴 P0` [T3, B/C] **Self-contradictory blocking raw-ID error on `CA SDI` in Box 14.** W-2 Box 14 helper copy explicitly invites users to enter `CA SDI` (visible on `d2_dark_documents_w2`), yet entering `CA SDI` emits blocking `unsupported` diagnostic **`Box 14 (Other): us.w2.0.box14 requires a form or situation not implemented in the TY2025 federal core`**. Recognize `CA SDI` (synonym for CA VPDI) or handle cleanly without raw fact-ID panic.
  2. `🟠 P1` [T1, D] **Critical WCAG `label` (`2` nodes) + `placeholderOnlyInputs(1)`.** Box `a` (`input[value="***-**-**** (Masked)"]`) and Box `15` (`input[maxlength="2"]`) lack programmatic `<label for>` wiring; Box `c` (`Employer's name, address, and ZIP code`) triggers `placeholderOnlyInputs(1)` for the same reason. Plus systemic `Sidebar` `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `24` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T2/T3, A/D] **Truncated Box 12 code text & clipped warning.** Box 12 `<select>` truncates **`DD — Cost of employer-spon…`** so novices cannot read the full meaning; when scrolled down, the amber Box `b Employer EIN` warning text clips at the top fold.

### p2_family_child_dep
- **Title:** Persona 2 (Family MFJ): Step 3 Child Dependent (Age-Tailored + Full-Year) · **Persona:** P2: Married Family w/ Child & Mortgage · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p2_family_child_dep.png`, `shots/p2_family_child_dep_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1443px`, `inputs=9`, `buttons=85 (disabled=1)`, `reviewBadge=9`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Age-tailoring cleanly collapses `25` optional questions and the `Full year (12 months)` preset is great, but the Inspector floods with `8` `unsupported` items including raw `us.1099-div.0.owner` and duplicate identical Foreign Tax Credit lines.
- **Findings:**
  1. `🔴 P0` [T3, C] **Inspector flooded with `8` `unsupported` errors (raw ID + duplicates).** Displays `us.1099-div.0.owner requires a form or situation not implemented in the TY2025…` AND repeats **`The no-Form-1116 election requires an affirmative answer to every eligibility…`** multiple times identically (`9` review items on a routine family return).
  2. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `26` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T3, B] **Adult-sounding questions still shown upfront for a 7-year-old.** Even after DOB `03/10/2018` triggers age-tailoring, the screen still asks `Did they pay more than half of their own support?`, `Their 2025 gross taxable income ($0.00)`, and `Does this person have an SSN valid for employment by the due date?` with no inline reassurance that standard U.S. citizen child SSNs qualify.
  4. `🟡 P2` [T2, A/D] **18-pill Relationship grid, echoed heading & row misalignment.** Repeats the same oversized radio grid, echoed `Dependent 1` heading, and floating `(i)` icon next to `Their 2025 gross taxable income`.

### p2_family_1099div
- **Title:** Persona 2 (Family MFJ): 1099-DIV Editor (Foreign Tax Creditability) · **Persona:** P2: Married Family w/ Child & Mortgage · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p2_family_1099div.png`, `shots/p2_family_1099div_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1170px`, `inputs=17`, `buttons=56 (disabled=1)`, `reviewBadge=9`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — The `FOREIGN TAX CREDITABILITY (BOX 7)` card with its 1-click `✓ Confirm eligible ($0 disallowances)` button is genuinely thoughtful UX, **but** selecting `Belongs to: Joint (Both)` breaks the return with a blocking raw-ID `unsupported` error!
- **Findings:**
  1. `🔴 P0` [T3, A/C] **Built-in `Belongs to` dropdown triggers blocking `unsupported` raw-ID error.** Choosing `Joint (Both)` at the top of Form 1099-DIV emits **`Belongs to: us.1099-div.0.owner requires a form or situation not implemented in the TY2025 federal core`**, breaking a core MFJ workflow with a developer fact ID. Stop emitting unsupported `owner` facts on TY2025 1099-DIV or handle joint ownership cleanly in session/UI.
  2. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `26` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟠 P1` [T3, C] **Duplicate identical Foreign Tax Credit diagnostics.** Inspector repeats `The no-Form-1116 election requires an affirmative answer to every eligibility…` multiple times (deduplication gap in `Session::diagnostics()`).
  4. `🔵 P3` [T2/T3, A] **Rare dividend boxes expanded upfront.** Boxes `2b`, `2c`, `2d`, `12`, and `13` (unrecaptured Sec. 1250, Sec. 1202, collectibles, exempt-interest, PAB dividends) show upfront even when `$0.00`; consider tucking into the collapsed additional-boxes disclosure unless populated.

### p3_investor_1099b
- **Title:** Persona 3 (Investor): Noncovered 1099-B RSU Editor & Verification Checkboxes · **Persona:** P3: RSU & Crypto Investor · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p3_investor_1099b.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=10`, `buttons=45 (disabled=1)`, `reviewBadge=10`, `uxSignals=placeholderOnlyInputs(1)`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Clean paper-form layout, proper `.t4a-switch` for Box 5/12, crisp `.t4a-checkbox` lot attestations, and helpful RSU/ESPP basis hint, but fails critical WCAG `select-name` on Holding period and omits a jump link in the top warning banner.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical WCAG `select-name` (`1` node) + `placeholderOnlyInputs(1)` + systemic Sidebar WCAG.** Box `2` `Holding period` `<select>` lacks `<label for>` / `aria-label`; `Payer / Filer / Lender name` lacks programmatic label wiring; `Sidebar.svelte` triggers `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, A/B] **Dense top banner lacking jump link.** `"Complete lot basis/term records and cross-account/spouse/IRA wash-sale review are required"` uses technical phrasing and omits a `Go to Required Lot Verification →` jump link (unlike 1099-DIV's `Go to Foreign Tax Creditability →`).

### p3_investor_crypto_modal
- **Title:** Persona 3 (Investor): Investments Wizard w/ Add Crypto Sale Modal Open · **Persona:** P3: RSU & Crypto Investor · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p3_investor_crypto_modal.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=8`, `buttons=38 (disabled=1)`, `reviewBadge=10`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Silently omits the entered `$2,300` 1099-B gain from the top `$420.00` net-gain summary with no explanation, leaks raw `irs.i1040sd.2025`, and note that `CapitalSaleDialog` was not opened in this sweep capture.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `30` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3, A] **Silently excluded unverified 1099-B gain in summary strip.** Section 1 clearly lists `1 Form 1099-B statement currently entered` (`1099-B: Harbor Stock Plan`, `$2,300` gain), yet the summary strip directly above displays `2025 NET GAIN / (LOSS) $420.00` (only the 1099-DIV capital gain distribution) with **zero note** explaining that the `$2,300` lot is excluded pending verification!
  3. `🟠 P1` [T3, B] **Raw internal source-ID leak & missing disclosure caret.** Inherits `(irs.i1040sd.2025 p. 10)` in Section 3 and the caret-less `Specialized & Pass-Through Capital Items` disclosure from `13_income_topic_investments`.
  4. `🟡 P2` [T1/Audit Transparency, A] **Sweep capture gap (modal not open).** `CapitalSaleDialog` did **not** open here because `uxaudit_sweep.mjs` looked for `Add crypto sale` before selecting `Yes — I sold, swapped, or earned crypto` (properly gated in the UI). Update the sweep script in a separate fix run so the open modal is actually captured and audited.

### p4_landlord_schc_naics
- **Title:** Persona 4 (Landlord/Biz): Schedule C w/ NAICS Finder Modal Open · **Persona:** P4: Landlord & Side-Business Freelancer · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p4_landlord_schc_naics.png`, `shots/p4_landlord_schc_naics_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1292px`, `inputs=43`, `buttons=366 (disabled=1)`, `reviewBadge=10`, `autoFlags=stretchedButtons(10)`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Warn** — `BusinessCodeModal` itself is crisp, scannable, and high-craft (great search, suggestions, and `999000` fallback); the `stretchedButtons(10)` flag is a semantic false positive on list rows, while the background 3-column Schedule C grid shows row-height misalignment.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `36` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T1/T2, A] **Auto-flagged `stretchedButtons(10)` on NAICS picker rows (`678px`).** Direct pixel inspection confirms these are selectable list-option rows, **not** standalone action buttons. Add `role="listbox"` / `role="option"` semantics (and exclude listbox options in `uxaudit_probe.mjs`).
  3. `🟡 P2` [T2, A/D] **Schedule C 3-column row misalignment & echoed heading.** Behind the modal (`_full.png`), expense rows misalign vertically whenever a sibling label wraps to 2 lines (`Repairs` vs `Rent or lease 20a/20b`; `Business travel` vs `Business meals 50% deductible` vs `Other business expenses`), `(i)` icons float right, and the `Web design` heading echoes the active `Web design` tab.

### p4_landlord_rental_dep_modal
- **Title:** Persona 4 (Landlord/Biz): Schedule E w/ Rental Depreciation Modal Open · **Persona:** P4: Landlord & Side-Business Freelancer · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p4_landlord_rental_dep_modal.png`, `shots/p4_landlord_rental_dep_modal_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1777px`, `inputs=45`, `buttons=87 (disabled=2)`, `reviewBadge=10`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — The guided purchase-price-minus-land modal with live `Building basis / Est. 2025 deduction` readout is a standout novice-friendly pattern (Rule 4b), but switches date format from `MM/DD/YYYY` to `YYYY-MM-DD` and misaligns the State box behind the modal.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `27` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟠 P1` [T3/T4, A] **Date-format inconsistency inside `RentalDepreciationModal`.** `Date purchased (optional)` uses placeholder **`YYYY-MM-DD`**, contradicting **`MM/DD/YYYY`** used on every other date input across Personal Steps 1–3. Standardize date format and parsing across the entire app.
  3. `🟡 P2` [T2, A/D] **Disabled Save clarity & background State box drop.** Disabled `Save depreciation` button has faint contrast and its prerequisite hint sits up in Section 2 instead of adjacent to the button. Behind the modal (`_full.png`), `State (2-letter code or foreign jurisdiction)` wraps to 2 lines, pushing the State input `~18px` below Street, City, and ZIP.

### p4_landlord_help_popover
- **Title:** Persona 4 (Landlord/Biz): Schedule E Plain-English (i) Help Popover Open · **Persona:** P4: Landlord & Side-Business Freelancer · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p4_landlord_help_popover.png`, `shots/p4_landlord_help_popover_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1777px`, `inputs=35`, `buttons=84 (disabled=1)`, `reviewBadge=10`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — The popover's plain-English explanation and concrete San Jose / Seoul / London `Example:` are exemplary, but its footer leaks raw internal TOML citation keys (`irs.f1040se.2025`, `irs.i1040se.2025`, `irs.p527.2025`) and the underlying form duplicates depreciation entry.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar/chrome WCAG violations.** `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `26` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T3, B] **Raw internal TOML source keys in `(i)` popover footer.** Displays `Source: irs.f1040se.2025; irs.i1040se.2025 pp.1-12; irs.p527.2025`. Format as human-readable `"IRS Schedule E (2025), Instructions pp. 1–12, Pub. 527"`.
  3. `🟡 P2` [T2/T3, A/B] **Jargon labels & duplicate Line 18 depreciation controls.** `Qualified Joint Venture (QJV)` and `Active participation` lack inline plain-English cues; `Domestic depreciation deduction (27.5-yr GDS, Line 18)` misaligns with `Utilities` / `Other rental expenses` and sits directly above the duplicate `PROPERTY DEPRECIATION (LINE 18)` `Set up depreciation…` section.

### p5_retiree_1099r_rollover
- **Title:** Persona 5 (Retiree): 1099-R Code G Rollover, Belongs To & Box 15 State · **Persona:** P5: Retiree w/ Direct Rollover · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/p5_retiree_1099r_rollover.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=10`, `buttons=44 (disabled=1)`, `reviewBadge=10`, `uxSignals=placeholderOnlyInputs(1)`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Good news: `Belongs to: Casey (Spouse)` and Code `G` direct rollover work cleanly without emitting a false `owner` error (unlike 1099-DIV!). Fails critical WCAG `select-name` on Box 7, violates Rule 5 with a switch for a paper IRS checkbox, and stretches Box 15 `CA`.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical WCAG `select-name` (`1` node) + `placeholderOnlyInputs(1)` + systemic Sidebar WCAG.** Box `7` `Distribution code & plan type` `<select>` (`.box-7 > select`) lacks programmatic label wiring; `Payer / Filer / Lender name` lacks `<label for>`; `Sidebar.svelte` triggers `aria-required-parent` (critical, `6` nodes), `color-contrast` (serious, `23` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2/T4, A] **Rule 5 violation (`role="switch"` on physical IRS checkbox).** `IRA / SEP / SIMPLE box checked` mirrors a physical IRS Form 1099-R Box 7 checkbox, yet renders as a slide switch (`role="switch"`) instead of standard `.t4a-checkbox` (inconsistent with W-2 Box 13).
  3. `🟡 P2` [T2/T3, A/D] **Stretched 2-letter state box & missing Box 2b cue.** Box `15 State (2-letter code)` (`CA`) stretches `~270px` wide (Rule 1 specifies `5rem–7rem` for 2-letter codes, matching W-2 Box 15). Also lacks Box `2b` (*Taxable amount not determined* / *Total distribution*) guidance helpful to retirees.

### d1_dark_income_hub
- **Title:** Dark Mode: Wages & Income Hub · **Persona:** Dark Mode MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/d1_dark_income_hub.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=44 (disabled=1)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=1, s=1, m=0)`
- **Verdict:** **Warn** — Strong dark-mode showcase: **zero `color-contrast` axe violations**, crisp `#0b0f17` / `#141b27` surfaces, proper dark-ink text on `#38bdf8` primary buttons, zero light-hex leaks. Inherits Sidebar ARIA and light-mode Income Hub layout tweaks.
- **Findings:**
  1. `🟠 P1` [T1, D] **Systemic Sidebar WCAG violations.** `aria-required-parent` (critical, `6` nodes) and `label-content-name-mismatch` (serious, `4` nodes).
  2. `🟡 P2` [T2/T4, A/D] **Same Income Hub craft items as light mode.** Sunken toggle well, `1099-G` `+ Add` alignment shift, missing `"0 of X answered"` count on Schedule C card, and sidebar `Other Taxes & Payme…` truncation.

### d2_dark_documents_w2
- **Title:** Dark Mode: W-2 Manual Editor · **Persona:** Dark Mode MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/d2_dark_documents_w2.png`, `shots/d2_dark_documents_w2_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1145px`, `inputs=25`, `buttons=58 (disabled=1)`, `reviewBadge=1`, `uxSignals=placeholderOnlyInputs(1)`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Clean dark form fields overall, but the bottom-right `Done` button fails contrast badly (white ink on bright `#38bdf8` cyan), Box 14 contradicts its own `CA SDI` helper copy, and W-2 label wiring fails critical WCAG `label`.
- **Findings:**
  1. `🟠 P1` [T1/T2, D] **Dark-mode contrast failure on `.btn-done` (serious, `1` node).** Hardcoded `#ffffff` text on `#38bdf8` cyan (`~2.1:1`, fails WCAG AA `4.5:1`). Use `var(--text-on-primary)` (dark `#0b0f17` ink in `.dark`, matching `d1_dark_income_hub`).
  2. `🟠 P1` [T1, D] **Same W-2 critical WCAG `label` (`2` nodes) + `placeholderOnlyInputs(1)` + Sidebar ARIA.** Missing `<label for>` on Boxes `a`, `c`, and `15`; `Sidebar.svelte` `aria-required-parent` (critical, `6` nodes) and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T3, B] **Contradictory Box 14 helper copy.** Explicitly suggests `"such as VPDI, CA SDI, union dues, or 414(h) contributions"`, directly contradicting the blocking `us.w2.0.box14` error observed in `p1_single_w2_editor`.

### d3_dark_review
- **Title:** Dark Mode: Review & Audit · **Persona:** Dark Mode MFJ W-2 + 1099-INT · **Viewport:** `1480×960`
- **Screenshots Inspected:** `shots/d3_dark_review.png`
- **Metrics:** `overflow=0px`, `scrollH=960px`, `inputs=1`, `buttons=35 (disabled=2)`, `reviewBadge=1`, `autoFlags=clean`, `axe(c=2, s=2, m=0)`
- **Verdict:** **Fail** — Hardcoded light-mode dark amber text on `.ready-warning-note` is nearly illegible on the `#141b27` dark card surface; inherits `ReviewView` `tablist` and CA health-coverage framing issues.
- **Findings:**
  1. `🟠 P1` [T1/T2, D] **Dark-mode contrast failure on `.ready-warning-note` (serious, `1` node).** `"Resolve 1 item above before generating a paper filing package."` renders hardcoded dark amber `#b45309` on dark `#141b27`. Replace with `var(--warning)` (`#fbbf24` in `.dark`).
  2. `🟠 P1` [T1, D] **Same ReviewView/Sidebar WCAG violations.** `aria-required-children` (critical, `1` node on `.filter-tabs`), `aria-required-parent` (critical, `6` nodes), and `label-content-name-mismatch` (serious, `4` nodes).
  3. `🟡 P2` [T2/T3, A] **Same CA health `UNSUPPORTED` framing & faint disabled `Compare Return` button.**

### 35_mobile_welcome
- **Title:** Mobile (`390×844`): Welcome Screen · **Persona:** Mobile Fresh Launch · **Viewport:** `390×844`
- **Screenshots Inspected:** `shots/35_mobile_welcome.png`, `shots/35_mobile_welcome_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1294px`, `inputs=57`, `buttons=9 (disabled=1)`, `reviewBadge=0`, `autoFlags=clean`, `axe(c=0, s=2, m=0)`
- **Verdict:** **Fail** — Clean `0px`-overflow single-column layout with zero critical axe errors, but tiny state checkboxes fail mobile touch targets and a Windows desktop `C:\Users\...` path input leaks onto a phone screen.
- **Findings:**
  1. `🟠 P1` [T1/T2, D] **Mobile WCAG `target-size` (serious, `52` nodes).** State checkboxes `#jur-al`..`#jur-wy` render `~16px` targets — below the `24px` WCAG 2.2 AA floor and far below the `44px` mobile guideline in `DESIGN.md`.
  2. `🟠 P1` [T1, D] **Serious `color-contrast` (`3` nodes).** `.hero-badge`, `.selected-chip`, and `.btn-primary` (`#ffffff` on `#0284c7` = `4.14:1 < 4.5:1`).
  3. `🟡 P2` [T3, A] **Desktop Windows file-path chrome on mobile.** Displays `File Path: C:\Users\...\return-2025.t4a` + `Browse...` + `Open Return File` directly above `Choose .t4a from device` on `390×844`. Hide desktop path entry on mobile/touch viewports.

### 36_mobile_personal_step2
- **Title:** Mobile (`390×844`): Personal Wizard Step 2 (Married) · **Persona:** Mobile Married TY2025 US+CA · **Viewport:** `390×844`
- **Screenshots Inspected:** `shots/36_mobile_personal_step2.png`, `shots/36_mobile_personal_step2_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1478px`, `inputs=5`, `buttons=36 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=0, s=2, m=0)`
- **Verdict:** **Warn** — Crisp `0px`-overflow single-column forms and solid bottom tab bar with zero critical axe errors, though the breadcrumb double-truncates and 5 step pills eat `~120px` above the fold.
- **Findings:**
  1. `🟠 P1` [T1, D] **Serious `color-contrast` (`9` nodes) & `label-content-name-mismatch` (`3` nodes).** `.fed`/`.ca` green refund badges (`#059669` on `#ecfdf5`) and `.btn-primary` fail `4.5:1`; `.fed`, `.ca`, and mobile `Review (3 issues)` accessible names mismatch visible text.
  2. `🟡 P2` [T2, D] **Double-truncated breadcrumb & 3-row step-pill sprawl.** Top bar truncates to **`Guided Int… > Personal & …`**; 5 step pills wrap into 3 rows consuming `~120px` above the fold (collapse to a compact `Step 2 of 5: Life Events` header on mobile); bottom `← Previous Step` & `Continue to 3. Family & Dependents →` wrap tightly side-by-side.

### 37_mobile_income_hub
- **Title:** Mobile (`390×844`): Wages & Income Hub · **Persona:** Mobile MFJ/Married TY2025 · **Viewport:** `390×844`
- **Screenshots Inspected:** `shots/37_mobile_income_hub.png`, `shots/37_mobile_income_hub_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1712px`, `inputs=1`, `buttons=28 (disabled=1)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=0, s=2, m=0)`
- **Verdict:** **Warn** — Clean single-column document and topic cards with `0px` overflow and zero critical axe errors; missing desktop mode-toggle parity and double-truncated breadcrumb.
- **Findings:**
  1. `🟠 P1` [T1, D] **Serious `color-contrast` (`17` nodes) & `label-content-name-mismatch` (`3` nodes).** Same `.fed`/`.ca` refund badge contrast and accessible-name mismatch on `.fed`, `.ca`, and mobile `Review (3 issues)`.
  2. `🟡 P2` [T2/T4, D] **Breadcrumb truncation & missing mode toggle.** Top breadcrumb truncates to **`Guided Int… > Wages & I…`**; the `I'll choose what applies | Walk me through everything` mode toggle disappears on mobile (missing parity with desktop).

### 38_mobile_review
- **Title:** Mobile (`390×844`): Review & Audit · **Persona:** Mobile Fresh TY2025 US+CA · **Viewport:** `390×844`
- **Screenshots Inspected:** `shots/38_mobile_review.png`, `shots/38_mobile_review_full.png`
- **Metrics:** `overflow=0px`, `scrollH=1393px`, `inputs=1`, `buttons=19 (disabled=2)`, `reviewBadge=3`, `autoFlags=clean`, `axe(c=1, s=2, m=0)`
- **Verdict:** **Fail** — Clean single-column cards and KPI tiles with `0px` overflow, but carries the critical `ReviewView` `tablist` ARIA error and shows a truncated Windows desktop path placeholder on mobile.
- **Findings:**
  1. `🟠 P1` [T1, D] **Critical `aria-required-children` (`1` node) + contrast/name-mismatch.** `.filter-tabs[role="tablist"]` lacks `role="tab"` on its buttons; `color-contrast` (serious, `13` nodes incl. `.fed`/`.ca` & disabled `Compare Return`) and `label-content-name-mismatch` (serious, `3` nodes: `.fed`, `.ca`, `button[aria-label="Review (3 issues)"]`).
  2. `🟡 P2` [T3, A] **Truncated Windows path placeholder & `UNSUPPORTED` framing.** `Prior-Year Return (.t4a or .pdf Path)` displays truncated `C:\...\return-2024.t4a or return-2…` on `390px` mobile; same CA health `UNSUPPORTED` framing as desktop Review.

---

## Track 4 — Systemic Root-Cause Matrix

Grouping repeated screen-level defects under their shared component, token, or engine primitive so one coherent fix run cures entire defect classes in batch.

| # | Root-Cause Primitive / File | Defect Class & Severity | Affected Screens | Root Cause | Batch Fix Recommendation |
| :-: | --- | --- | --- | --- | --- |
| 1 | `app/src/lib/styles/tokens.css` (+ `.btn-done`, `.ready-warning-note`) | WCAG AA `color-contrast` light & dark (`🟠 P1`) | `49/50` screens (all except `d1_dark_income_hub`) | `--text-muted` on `--bg-sidebar`, `--primary` `#0284c7` w/ `#fff` (`4.14:1`), `--refund` `#059669` on `#ecfdf5` (`3.4:1`), hardcoded `#fff` on `.btn-done` cyan (`~2.1:1`), and hardcoded `#b45309` on dark `.ready-warning-note`. | Darken light `--primary` / `--refund-text` / `--text-muted` to `>= 4.5:1`; replace hardcoded colors in `.btn-done` and `.ready-warning-note` with `var(--text-on-primary)` and `var(--warning)`. |
| 2 | `Sidebar.svelte`, `TopBar.svelte`, `RefundMeter.svelte`, `MobileNavBar.svelte` | `aria-required-parent` (critical), `label-content-name-mismatch` (serious), nav truncation (`🟠 P1` / `🟡 P2`) | `46–49` screens (`01`–`38`, `p1`–`p5`, `d1`–`d3`) | `.nav-tab[role="tab"]` inside `<nav>` with no `role="tablist"`; `aria-label` values omit visible button text; sidebar width clips `Other Taxes & Payme…`; mobile header double-truncates breadcrumbs. | Replace `role="tab"` in `Sidebar` with `<button aria-current="page">`; align `aria-label`s with visible text (or drop redundant overrides); widen/shorten `Other Taxes & Payments` nav label; show compact current-step title on mobile. |
| 3 | `DocumentsView.svelte` + `crates/t4a-session` | `🔴 P0` blocking raw-ID diagnostics (`us.1099-div.0.owner`, `us.w2.0.box14` `CA SDI`); critical `label` & `select-name`; `placeholderOnlyInputs`; Rule 5 switch; truncation/sizing | `p1_single_w2_editor`, `p1_single_health_step`, `p2_family_1099div`, `p2_family_child_dep`, `p3_investor_1099b`, `p5_retiree_1099r_rollover`, `d2_dark_documents_w2` | TY2025 core emits `unsupported` with raw fact IDs for `CA SDI` (despite Box 14 helper copy inviting it!) and `1099-DIV` `Joint (Both)` owner; W-2 Boxes `a`/`c`/`15`, 1099-B Box `2`, and 1099-R Box `7` lack `<label for>`; 1099-R Box 7 paper checkbox uses `role="switch"`; Box 12 truncates `DD`; 1099-R Box 15 stretches `270px`. | Recognize `CA SDI` as CA VPDI; stop emitting unsupported `owner` fact on TY2025 1099-DIV (without editing TY2025 math); wire `<label for>`/`id` on all form boxes; switch 1099-R Box 7 to `.t4a-checkbox`; widen Box 12 select & narrow 1099-R Box 15 to `6rem`. |
| 4 | `FormsView.svelte` + `app/src/lib/engine/guided.ts` (`ca.f540.l97/l99/refund_or_owed`) | `🔴 P0` inverted CA 540 payout labels; critical `aria-required-children`; leaked `ws.eic_*` worksheets; 223-node `COMPUTED` pill soup; cramped 14-tab wrap | `25_forms_f1040`, `26_forms_explain_drawer`, `27_forms_ca540` | `guided.ts:1396` maps `ca.f540.l97`/`l99`/`refund_or_owed` incorrectly & duplicates `l93`/`l95` & `l99`/`l110` labels; `.table-header[role="row"]` uses non-`columnheader` children; default view fails to filter `*.ws.*`; every row prints identical `COMPUTED` pill; duplicate CA 540 `l1`–`l5` rows. | Fix CA 540 display labels in `guided.ts` (never touch immutable `t4a-ca-2025` math); add `role="columnheader"`; filter `*.ws.*` when worksheet toggle is off; remove redundant `COMPUTED` pill from every row; raise `Why?` contrast; group active vs `$0` forms. |
| 5 | `QuestionRenderer.svelte` | 2-line row misalignment; detached right-floating `(i)` icons; disappearing `MM/DD/YYYY` placeholders; `YYYY-MM-DD` mismatch; raw TOML `Source:` keys | `03`–`07`, `15`, `16`, `19`, `33`, `34`, `p2_family_child_dep`, `p4_*` | Label + `(i)` flex row uses `justify-content: space-between`, detaching `(i)` on wrapped labels; controls sit directly beneath variable-height labels instead of bottom-aligned row track; `RentalDepreciationModal` uses `YYYY-MM-DD`; `(i)` footer renders raw TOML IDs. | Render `(i)` inline immediately after label text; align sibling inputs cleanly (`grid` subgrid or uniform label block); add persistent date-format hints & standardize on `MM/DD/YYYY`; format `Source:` IDs to human-readable publication titles. |
| 6 | `ReviewView.svelte` + `InspectorPane.svelte` + `crates/t4a-session` | Critical `aria-required-children`; `UNSUPPORTED` vs `remaining` severity flip across tabs; mismatched jump labels; duplicate FTC diagnostics | `23`, `25`–`29`, `38`, `d3_dark_review`, `p2_family_*`, `p3_investor_*` | `.filter-tabs[role="tablist"]` buttons lack `role="tab"`; unanswered CA health coverage is classified differently in Interview vs other tabs (`remaining` vs `unsupported`) with divergent jump text; `Session::diagnostics()` fails to dedupe identical FTC messages. | Add `role="tab"` + `aria-selected` to Review filter tabs; unify classification & jump labels across Interview/Review/Inspector (keep unanswered questions calm blue); dedupe identical FTC messages in `t4a-session`. |
| 7 | `ExportView.svelte` | Auto-flagged `878px` `stretchedButtons`; expanded 10-field Form 1040-X & raw SHA-256 nonresident downloads; enabled PDF CTAs under blocking banner; box-in-box nesting | `30_export_ty2025_and_1040x`, `31_export_ty2026_gated` | Form 1040-X buttons sit directly inside flex-column container (`align-items: stretch`); unneeded `f540nr`/`schcanr` blank downloads & 1040-X editor render expanded by default; `Included Official Forms` nests 3 gray bordered boxes inside the card. | Put Form 1040-X buttons in an inline row (`align-self: flex-start`); collapse 1040-X and optional nonresident blank caches behind `<details>` or secondary tab; differentiate or disable blocked PDF CTAs clearly; replace nested boxes with hairlines. |
| 8 | `PersonalWizard.svelte` + `RepeatGroupList.svelte` | `Federal return facts` & jumping `0 of 121` count; duplicate Filing Status selectors; 3 redundant child SSN questions; 18-pill Relationship grid; bordered step pills | `03`–`09`, `p2_family_child_dep`, `36_mobile_personal_step2` | Wizard exposes internal schema fact count; Step 4 renders both recommendation cards and radio rows in conflicting order; Step 3 asks 3 separate SSN/TIN due-date booleans and 18 radio pills; step pills use bordered boxes; mobile shows 3 rows of step pills. | Rename header to `Federal Return` with calm step progress; merge Step 4 into one radio-card group; collapse 3 child SSN questions into 1; convert 18-item Relationship & Citizenship radios to `<select>`; use flat underline tabs (compact label on mobile). |
| 9 | `TopicHub.svelte` + `IncomeHub.svelte` + `guided.ts` | Hardcoded CA subtitle on Illinois; missing HSA controls; refund-filer Payments mismatch; Schedule E Line 41 override ambiguity; SALT double-count trap; raw `irs.i1040sd.2025`; NY school district free-text | `10`–`20`, `32`–`34`, `p3_investor_crypto_modal`, `37_mobile_income_hub` | `guided.ts:442` hardcodes CA subtitle for all states; HSA topic omits links to HDHP/W-2 Box 12 W/1099-SA; SALT label invites re-typing pre-pulled W-2 withholding; Payments puts check-enclosure first; NY lacks school district lookup; `TopicHub` mode-toggle placement and card counts vary. | Parameterize state subtitles; add HSA & 1098-T links; show pre-pulled SALT amount explicitly; group Payments & gate Line 41 override; add NY school district lookup modal; replace `irs.i1040sd.2025` with plain English; add disclosure caret; standardize hub header & mobile mode toggle. |
| 10 | `WelcomeView.svelte` | Mobile & desktop `target-size` (`41–52` checkboxes); dual Open buttons; false `• Unsaved` badge; desktop `C:\Users\...` path on mobile | `01_welcome_ty2025`, `02_welcome_ty2026`, `35_mobile_welcome` | Bare `<input type="checkbox">` targets `< 24px`; desktop path UI and device picker both render side-by-side/stacked on all viewports; footer displays `• Unsaved` when no return is loaded; placeholder year hardcoded to `2025`. | Wrap checkboxes in `>= 36px` (`44px` mobile) clickable label rows; unify Open flow and hide Windows path input on mobile; hide `• Unsaved` when `no return open`; interpolate selected tax year in placeholder. |
| 11 | `CommandPalette.svelte` + `AdvancedFieldsDrawer.svelte` | Auto-flagged `rawFactIdLeaks(us.schf.l34)`; `aria-input-field-name`; wildcard `us.tips.business.*` editable field | `21_advanced_search_dialog`, `22_command_palette` | Placeholder gives internal schema key `us.schf.l34` as example; `.palette-list` lacks accessible name; search drawer fails to filter unexpanded `*` template facts and raw labels (`F8283 input deduction`). | Replace placeholder with plain-English examples; add `aria-label` to `.palette-list`; filter `*` wildcard keys out of `AdvancedFieldsDrawer` and humanize remaining catalog labels. |
| 12 | `app/scripts/uxaudit_sweep.mjs` + `uxaudit_probe.mjs` | Test-harness capture gap & option-row false positive | `p3_investor_crypto_modal`, `p4_landlord_schc_naics` | Sweep searched for `Add crypto sale` before selecting `Yes` crypto radio; `uxaudit_probe.mjs` flags full-width `BusinessCodeModal` list rows as `stretchedButtons`. | Select `Yes — I sold, swapped, or earned crypto` before clicking `Add crypto sale` in sweep; give NAICS rows `role="option"` and exclude listbox options from `stretchedButtons`. |

---

## Prioritized Action Plan (User Impact ÷ Effort)

1. **Batch 1 — Fix `🔴 P0` Blockers & Wrong Tax Copy (Highest ROI)**
   - Fix inverted CA Form 540 payout line labels (`ca.f540.l97`, `l99`, `l93`/`l95`, `l110`, `refund_or_owed`) in `app/src/lib/engine/guided.ts:1396` (leave immutable TY2025 math untouched).
   - Recognize `CA SDI` in W-2 Box 14 and stop emitting raw-ID blocking `unsupported` diagnostics for `us.w2.0.box14` (`CA SDI`) and `us.1099-div.0.owner` (`Joint (Both)`).
   - Deduplicate identical Foreign Tax Credit diagnostics in `crates/t4a-session` (`Session::diagnostics()`).
2. **Batch 2 — Clear All `critical` WCAG 2.2 AA & Dark/Light Contrast Failures**
   - `tokens.css` + `.btn-done` + `.ready-warning-note`: raise `--primary`, `--refund`, `--text-muted` contrast to `>= 4.5:1` and replace hardcoded dark-mode button/warning colors.
   - Fix `aria-required-parent` (`Sidebar.svelte`), `aria-required-children` (`ReviewView.svelte`, `FormsView.svelte`), `label` / `select-name` / `placeholderOnlyInputs` (`DocumentsView.svelte`), `aria-input-field-name` (`CommandPalette.svelte`), `target-size` (`WelcomeView.svelte` checkboxes), and `label-content-name-mismatch` (`Sidebar`, `TopBar`, `RefundMeter`, `MobileNavBar`).
3. **Batch 3 — Eliminate Visual Clutter, Auto-Flags & Broken Alignments**
   - `FormsView.svelte`: filter `*.ws.*` rows out of default Form 1040, remove redundant `COMPUTED` badge from all 102+ rows, dedupe CA 540 `l1`–`l5` rows, group active vs `$0` forms.
   - `ExportView.svelte`: put Form 1040-X buttons in an inline row (kills 878px `stretchedButtons`), collapse Form 1040-X and unneeded nonresident blank caches, clarify/gate blocked PDF CTAs, flatten nested boxes.
   - `QuestionRenderer.svelte`: keep `(i)` inline with wrapped label text, top/bottom-align sibling inputs on multi-column rows, standardize `MM/DD/YYYY` + persistent hints, humanize popover `Source:` citations.
   - `PersonalWizard.svelte` & `DocumentsView.svelte`: merge Step 4 duplicate Filing Status selector, rename `Federal return facts` header, switch 1099-R Box 7 to `.t4a-checkbox`, widen W-2 Box 12 select, narrow 1099-R Box 15 to `6rem`.
4. **Batch 4 — Plain-English Cognitive Walkthrough & Mobile Polish**
   - Fix Illinois hardcoded CA HSA subtitle (`guided.ts:442`), replace `us.schf.l34` & `irs.i1040sd.2025` leaks, filter `us.tips.business.*` wildcard facts from `AdvancedFieldsDrawer`.
   - Unify unanswered CA health-coverage severity (`remaining` vs `unsupported`) & jump labels across Interview/Review/Inspector.
   - Add explicit pre-pulled W-2 note on SALT (`15`), HSA/1098-T links (`16`, `17`), Payments section grouping (`19`), Schedule E Line 41 gating (`12`), unverified 1099-B note on Investments summary (`p3_crypto`), NY school district lookup modal (`33`), and consolidate Step 3 child SSN questions + `<select>` for Relationship (`07`, `p2_child`).
   - Mobile/Welcome polish: hide `C:\Users\...` paths and `• Unsaved` when inappropriate, unify dual Open buttons, add compact mobile step indicator & mode toggle parity, update `uxaudit_sweep.mjs` to open `CapitalSaleDialog` and `uxaudit_probe.mjs` to ignore `role="option"` rows.
