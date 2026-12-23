# taxreturn4all Independent Senior UX Audit (`all` — `gemini-4-neon (high)`)

| Field | Value |
| --- | --- |
| **Date** | `2026-12-05` (sweep timestamp `2026-12-06T07:44:45.976Z`) |
| **Commit SHA** | `99f33ee60` (branch `warmstart/t1470-you-are-an-independent-senior-ux-auditor`) |
| **Auditor / Model** | Independent Senior UX Auditor · `gemini-4-neon (high)` |
| **Audit Scope** | `all` — `37` screens (`33` desktop `1480×960` + `4` mobile `390×844`; `52` PNGs total including `15` `*_full.png` captures) + `6` interactive spot-checks |
| **Sweep Command** | `node app/scripts/uxaudit_sweep.mjs --scope all --build --out app/test-results/uxaudit/gemini_run` |
| **Engine Backing** | Real Rust `ui_driver` + `t4a` CLI over ephemeral `127.0.0.1:0` static bundle (`0` mock screens, `0` Demo banner leaks) |
| **Audit-Only Contract** | Zero application, CSS, Rust, or test files modified; report-only artifact |

> **Immutability Note (Shipped TY2025 Math Crates):** Per `AGENTS.md`, shipped TY2025 tax math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`) are immutable. All TY2025 interview presentation, label, input-kind override, and gating fixes below MUST be applied in the Svelte UI (`app/src/lib/engine/guided.ts`, `app/src/lib/components/*`, `app/src/lib/views/*`) or `crates/t4a-session` presentation layer — and mirrored into `t4a-*-2026` catalogs for TY2026.

---

## 1. Overall Weighted Scorecard & Hard-Cap Evaluation

| Pass / Dimension | Max | Score | Summary Assessment |
| --- | ---: | ---: | --- |
| **Pass 1 — Mechanical & Layout Health** | 15 | **10** | `0` `pageErrors`, `0` `consoleErrors`, `0px` horizontal document overflow across all `37` screens, `0` Demo banner leaks, and clean diagnostic deduplication (`4` vs `196` on fresh blank US+CA). Penalized for transparent `AdvancedFieldsDrawer` (`--bg-app` missing token), `FormsView` column-1 pill collision, `38_mobile_review` `5` clipped elements, `16_deductions_topic_education` duplicate labels, and `MoneyInput` double `$ $0.00` rendering. |
| **Pass 2 — Visual Pixel Inspection** | 20 | **14** | Strong Hybrid Civic Ledger light mode (`#f7f6f3`) and slate-zinc dark mode (`#0b0f17`), crisp cards, readable typography, clean mobile drawer (`spot_mobile_drawer.png`) and Save modal (`spot_save_dialog.png`). Penalized for unreadable transparent Advanced Search overlay, Form 1040 line-ID text collisions, mobile Review right-edge clipping (`Proceed to Ex`), unformatted `$31500.00`/`$92000.00`, wrapping `1099-G + Add` & `Check rules` badges, and 3-row mobile top bar bloat. |
| **Pass 3 — Taxpayer Comprehension (Rule 0)** | 20 | **11** | Personal Steps 1, 2, 4, Business empty state, and Deductions Hub cards read cleanly. Penalized for raw `schd_l7..l21`, `full_year_resident`/`lookup_table`, `Person 0 ...`, `ca.f540.l13`/`is_blind`, `StagedIntake JSON`, `C:\\path\\to\\original_return.t4a`, `"Tier 1"` jargon, dummy `Schedule A mortgage no interest`/`no points` inputs, boolean Form 2210 facts rendered as `$ 0.00`, `$2.00` CA exemption headcount, boilerplate `"Repeat *"` tooltip text, and refund `FTB 3582` check instructions. |
| **Pass 4 — Progressive Disclosure & Gating** | 20 | **12** | Deceased opt-in checkbox (`05`/`06`) and Step 4 MFS gating (`08`/`09`) are excellent. Penalized for 38-question (`2,869px`) household person dump (`07`), 9 computed Schedule E lines + 7 Property A depreciation fields exposed with `0` properties (`12`), contradictory duplicate CA residency questions (`32`), missing TY2026 top-level export draft gate (`31`), unconditional Yonkers/IL adjustment clutter (`33`/`34`), and topic subtitles promising missing fields (`12`, `17`, `19`). |
| **Pass 5 — Flow, Navigation & Actionability** | 15 | **11** | Live `RefundMeter` & `LIVE RETURN LEDGER` update immediately on W-2/1099-INT entry, `Jump to Fix →` lands accurately on California (`spot_jump_ftb3853.png`), and `Ctrl+K` Command Palette is fast. Penalized for non-existent `C:\Users\AlexParker\...` Export path with no Browse picker, un-enterable boolean Form 2210 inputs, stale `Why?` inspector persisting across tabs (`27`/`28`/`30`), phantom `8 of 138` / `Entered (8 of 19)` progress, and no post-jump field focus highlight. |
| **Pass 6 — Cross-Screen Consistency** | 10 | **6** | Unified shell and visual language across screens, but undermined by inconsistent currency formatting (`$93,250.00` vs `$31500.00` vs `$92000.00` vs `$ $0.00`), inconsistent breadcrumbs (`California`/`New York` vs `IL` vs `us.f1040`), hardcoded California copy across Welcome/Review/Export/Command Palette, `New York State Return` shown in Command Palette for a CA-only return, and mixed native `<input type="file">` vs styled `Browse...` buttons. |
| **Total Weighted Score** | **100** | **64** | **Raw Grade: D** (`60–69`: Significant friction; ordinary filers would stall or misread questions) |

### Hard-Cap & Severity Summary
- **Hard Grade Cap Check (`docs/UX_AUDIT.md` §3):** **Triggered.** There are **7 distinct root-cause `🔴 blocker` issues** (any `🔴` caps overall grade at `C ≤ 79`) and **15+ `🟠 broken/misleading` issues** (`≥ 3` `🟠` caps overall grade at `B- ≤ 82`). Because the weighted score is **64 / 100**, the final grade is **D (64 / 100)** (below both caps).
- **Screen Verdicts (`37` screens):** `6` Pass · `15` Warn · `16` Fail
- **Sweep Auto-Flags:** `8` of `37` screens triggered mechanical auto-flags (`13`, `16`, `23`, `30`, `31`, `32`, `33`, `38`); visual pixel inspection uncovered **11 additional high-severity screens** that passed DOM probes as `[clean]` (`01`, `02`, `07`, `10`, `12`, `15`, `19`, `21`, `25`, `26`, `27`).

---

## 2. Interactive Spot-Check Summary (`uxaudit_browser.mjs`)

All interactive spot-checks ran via `UXAUDIT_STATE_FILE=app/test-results/uxaudit/gemini_browser.json node app/scripts/uxaudit_browser.mjs ...` and exited cleanly via `stop`:

1. **Save / Passphrase Dialog (`spot_save_dialog.png`):** Crisp centered modal (`Save tax return`, *"Your return is automatically encrypted so other programs cannot read your tax data."*, opt-in `Lock this file with a passphrase`). Minor polish: `Download .t4a file` vs `Choose file and save` could clarify local save vs browser download.
2. **Jump-to-Fix from Review (`spot_jump_ftb3853.png`):** Clicking `Jump to Fix →` on `ca.health_coverage.full_year` (`FTB 3853`) accurately switched to `Guided Interview > California` and scrolled the target question into view, though adding a brief focus ring/highlight on the target question would help filers locate it immediately among the 8 visible California questions.
3. **Help `(i)` Popover (`spot_tooltip_investments.png`):** Clicking `(i)` on `Capital k1 long` revealed machine-generated boilerplate: *"Enter capital k1 long. Use the cited instructions to establish eligibility; amounts are dollars. Repeat \* for each document or person."* plus raw `Source: irs.i8949.2025 pp.3-13; ...` — unhelpful and leaks wildcard `*` syntax.
4. **Dark Mode Contrast (`spot_dark_step2.png`, `spot_dark_advanced.png`):** Dark mode on `Personal Step 2` (`#0b0f17` canvas) has crisp typography, borders, and contrast (minor polish: unchecked checkbox renders a stark white fill). However, opening `Advanced: Search all fields` in dark mode (`spot_dark_advanced.png`) reproduces the exact same **transparent drawer background blocker (`--bg-app`)** as light mode.
5. **Mobile Navigation Drawer (`spot_mobile_drawer.png`):** At `390×844`, tapping `Sections` opens a clean, solid warm-paper left slide-over drawer containing all primary tabs, Federal/State stages, `Advanced: Search all fields`, `Save return`, and the theme toggle with comfortable touch targets and zero clipping.

---

## 3. Screen-by-Screen Audit (All 37 Screens)

### 01_welcome_ty2025
- **Title:** Welcome Screen (TY2025 Primary + US & CA) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/01_welcome_ty2025.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=0`, `demoPill=false`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean two-column card layout (`Start a New Return` / `Open Saved Return`) with zero overflow or console errors (Passes 1–2). However, hero copy still claims California-only scope despite listing 52 jurisdictions below, pre-session chrome displays a misleading `$0.00` refund and `• Unsaved` badge before any return exists, and the state list clips its bottom visible row without scroll affordance (Passes 3–6).
- **Findings:**
  1. 🟠 **[Disp. A]** Hero subtitle in `app/src/lib/views/WelcomeView.svelte:236` reads *"Official IRS and California forms computed directly from IRS/FTB primary sources"*, directly contradicting the 52-jurisdiction checklist (`Alabama Form 40`, `Alaska`, `Arizona`, etc.) right beneath it. **Fix:** Update subtitle to *"Official IRS and state forms computed directly from primary tax-agency sources."*
  2. 🟡 **[Disp. A]** Top bar and sidebar show `TY2025 · Federal`, `US Refund: $0.00`, and `• Unsaved` before any return has been started or opened. **Fix:** Hide `RefundMeter`, `TY2025 · Federal` session subtitle, and `Unsaved` indicator while `appState.hasReturn === false`.
  3. 🟡 **[Disp. A]** State checkbox label reads `California Form 540 (Full-year resident)`, which misleads Form 540NR part-year/nonresident filers into thinking CA nonresident filing is unsupported. **Fix:** Display `California Form 540 / 540NR`.
  4. 🟡 **[Disp. A]** `Open Saved Return` exposes both `Browse...` + `Open Return File` AND `Choose .t4a from device` with a Windows-only placeholder `C:\Users\...\return-2025.t4a`, without explaining how the two file pickers differ. **Fix:** Consolidate into one clear primary file picker on desktop (or collapse the browser file-input fallback when Tauri native dialog is available).
  5. 🔵 **[Disp. D]** The scrollable jurisdiction box cuts off `Delaware Form PIT-RES` vertically at the bottom edge with no scroll shadow or count indicator (*"52 jurisdictions available — scroll or search"*). **Fix:** Add a bottom scroll-fade hint and a live jurisdiction counter.

### 02_welcome_ty2026
- **Title:** Welcome Screen (TY2026 Early Preview + Jurisdictions) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/02_welcome_ty2026.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=0`, `demoPill=false`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Selecting `2026` cleanly updates the jurisdiction list (`41` active TY2026 sub-federal jurisdictions + helper note *"Additional TY2026 state modules will be added as final state forms release"*) and button copy (`Start 2026 Return →`). However, the dropdown label contradicts the active state list, and surrounding chrome still shows `2025` strings.
- **Findings:**
  1. 🟠 **[Disp. A]** `#tax-year-select` option in `app/src/lib/views/WelcomeView.svelte:253` reads `2026 (Federal — Early Preview)`, even though 41 sub-federal jurisdictions (including California pre-checked right below) are selectable for TY2026. **Fix:** Rename to `2026 (Early Preview — Calculations Only, PDF Export Locked)` so both multi-state support and the draft export limit are clear upfront.
  2. 🟡 **[Disp. A]** While `2026` is selected, the top-left brand subhead still shows `TY2025 · Federal` and the right-hand file path placeholder stays `C:\Users\...\return-2025.t4a`. **Fix:** Hide the session year subtitle until a return is active and keep placeholder year neutral (`return-2025.t4a` or dynamic `return-${selectedYear}.t4a`).

### 03_personal_step1_about_you
- **Title:** Personal Wizard Step 1: About You (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/03_personal_step1_about_you.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=8`, `buttons=41`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean 11-question identity & eligibility grid with crisp visual rhythm, good manual date input (`MM/DD/YYYY`), and concise deduplicated Audit Check (`4` items). Main friction is the phantom `"8 of 138 guided questions answered"` counter on a brand-new blank return and premature red audit errors before the user reaches Step 2/4.
- **Findings:**
  1. 🟠 **[Disp. B]** Progress header shows **`8 of 138 guided questions answered`** on a completely untouched return because 8 computed Schedule E summary lines (`us.sche.l23a`–`l26`) are pre-populated with `$0.00` defaults as editable interview facts (see `12_income_topic_rental_k1`). **Fix:** Exclude derived/computed lines from guided interview questions and progress denominators in `app/src/lib/engine/guided.ts` (keeping `t4a-fed-2025` untouched).
  2. 🟡 **[Disp. A]** Right-hand `AUDIT CHECK` shows 3 red errors (`Select a valid California filing status`, `Select a valid filing status`, `Marital status at year end is required...`) and 1 purple unsupported badge (`Confirm full-year household health coverage...`, truncated with `...`) on Step 1 before the user has even reached Step 2 or California. **Fix:** Soften unvisited-step missing facts into neutral *"Remaining required items"* checklist cues until the user visits that stage or opens Review & Audit.
  3. 🔵 **[Disp. A]** Identity text inputs (`Your Social Security number (SSN)`, `State (2-letter code)`, `ZIP code`) lack format hint placeholders (e.g., `XXX-XX-XXXX`, `CA`, `90210`). **Fix:** Add clean format placeholders on non-date identity inputs in `PersonalWizard.svelte` / `QuestionRenderer.svelte`.

### 04_personal_step2_single
- **Title:** Personal Wizard Step 2: Life Events (Unmarried or Legally Separated) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/04_personal_step2_single.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=1`, `buttons=37`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=3`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Excellent progressive disclosure — choosing *Unmarried or legally separated* hides all spouse fields cleanly, shows only the single Head-of-Household home-upkeep question plus the opt-in deceased-taxpayer checkbox, and drops the audit badge count from `4` to `3`. Clear navigation (`← Previous Step`, `Continue to 3. Family & Dependents →`).
- **Findings:**
  1. 🔵 **[Disp. A]** The question *"Did you pay more than half the cost of keeping up your home in 2025?"* wraps awkwardly onto two lines (`in` / `2025?`) in column 1 despite empty space to its right. **Fix:** Allow full-width grid span (`col-span-2`) for standalone single-column questions on Step 2 when no spouse fields are shown.

### 05_personal_step2_married
- **Title:** Personal Wizard Step 2: Life Events (Married, Death Toggle Unchecked) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/05_personal_step2_married.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=5`, `buttons=51`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Selecting *Married* smoothly reveals the 8 spouse details + 6-month living-together question while keeping deceased-filer date fields properly gated behind `#toggle-deceased-events` and MFS questions cleanly absent (verified regression pass from `UX-001` & `UX-002`). Dark mode spot-check (`spot_dark_step2.png`) also renders with high legibility.
- **Findings:**
  1. 🟡 **[Disp. C]** Selecting `Married` immediately triggers an Audit Check error reading **`Selected filing status does not meet the supplied eligibility facts`** even though the taxpayer has not reached Step 4 (`4. Filing Status`) and has not selected any filing status yet. **Fix:** In `crates/t4a-session` diagnostic presentation (or `app/src/lib/engine/state.svelte.ts` display filtering; do not modify shipped `t4a-fed-2025` math), suppress the eligibility-mismatch wording when `us.filing_status` is still unset, since `Select a valid filing status` already covers the missing status.
  2. 🔵 **[Disp. D]** In dark mode (`spot_dark_step2.png`), the unchecked native checkbox inside `#toggle-deceased-events` renders with a stark white fill against the dark surface. **Fix:** Style `accent-color` and custom dark-mode border/background on `.deceased-toggle input[type="checkbox"]`.

### 06_personal_step2_married_deceased
- **Title:** Personal Wizard Step 2: Life Events (Deceased Opt-in Checked) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/06_personal_step2_married_deceased.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=7`, `buttons=53`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Checking `#toggle-deceased-events` cleanly reveals a single compact card with exactly two deduplicated date inputs (`Spouse's date of death (2023–2025)` and `Taxpayer's date of death (only if filing for a deceased taxpayer)`), zero clutter, zero clipping, and `MM/DD/YYYY` placeholders.
- **Findings:**
  1. 🔵 **[Disp. B]** Minor copy consistency: Step 1 uses second person (`Your date of birth`), whereas the revealed field uses third person (`Taxpayer's date of death (only if filing for a deceased taxpayer)`). Clear enough for preparers/executors, so polish-only.

### 07_personal_step3_family
- **Title:** Personal Wizard Step 3: Family & Dependents (1 Person Added) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/07_personal_step3_family.png` and `app/test-results/uxaudit/gemini_run/shots/07_personal_step3_family_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=2869px`, `pageErrors=0`, `consoleErrors=0`, `inputs=6`, `buttons=153`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`, `questionLabels=38`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Adding a single household person explodes the page to **`2,869px` tall with 38 questions and 153 buttons** — an overwhelming wall for a parent simply adding a child. Visual inspection of `_full.png` also exposed four leaked 0-indexed internal labels (`Person 0 ...`) directly under `Household person 1`.
- **Findings:**
  1. 🟠 **[Disp. B]** Four questions at the bottom of `07_personal_step3_family_full.png` display raw 0-indexed machine-humanized labels right under `Household person 1`: **`Person 0 EIC born died without SSN confirmed`**, **`Person 0 is married`**, **`Person 0 married dependency exception confirmed`**, and **`Person 0 EIC claim relinquished`**. **Fix:** Add plain-English 1-indexed (or pronoun-based) label overrides in `app/src/lib/engine/guided.ts` and gate them behind relevant conditions (e.g., married/EIC exceptions under an expandable *Special situations* section).
  2. 🟠 **[Disp. A, B]** All `38` household-person questions render unconditionally in one flat list — including 20+ rare divorce/tiebreaker/custody/Form 8332/Form 2120/joint-return/parent-separate-home/EIC-relinquishment questions that do not apply to an ordinary married couple claiming their young child. **Fix:** Split `RepeatGroupList` person cards into **Basic details** (~8 core questions: name, SSN, relationship, DOB, citizenship, months lived with you, student/disabled, support) plus collapsible **Special custody, divorce & tiebreaker rules** (revealed only if *"Could someone else also claim this person?"* = Yes or toggled open).
  3. 🟡 **[Disp. A, D]** `Relationship to you` renders as an **18-row full-width vertical radio stack** (`Son`, `Daughter`, `Stepchild`, ..., `Unrelated person`), consuming nearly the entire `960px` viewport height before the user even sees `Date of birth`. **Fix:** Render choice lists with `> 6` options as a native/accessible `<select>` dropdown or compact 3-column pill grid in `QuestionRenderer.svelte` / `layout.ts`.
  4. 🟡 **[Disp. B]** Intro paragraph under `Household person list` exposes California-specific jargon (*"Reassign an explicitly selected FTB 3532 qualifying person before removing that person"*) and raw citation text (`Pub 501 (2025) pp.8-22; Form 1040 (2025) p.1, Dependents; FTB 3532 (2025) Part III`) in a Federal Personal step. **Fix:** Move citations into a subtle tooltip/disclosure and mention California FTB 3532 only when CA is selected and Head of Household applies.

### 08_personal_step4_mfj
- **Title:** Personal Wizard Step 4: Filing Status (MFJ Selected) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/08_personal_step4_mfj.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=40`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Pub 501 recommendation cards clearly surface *Married Filing Jointly* (`Recommended`, `$31,500` standard deduction) and drop audit errors from `4` to `1` (`FTB 3853`). However, presenting BOTH 5 interactive recommendation cards AND a duplicate 5-row radio list directly beneath them creates visual redundancy and a 4+1 orphan card row.
- **Findings:**
  1. 🟡 **[Disp. A]** Screen duplicates the exact same 5 filing statuses twice: first as clickable recommendation cards (`Married Filing Jointly`, `Qualifying Surviving Spouse`, `Head of Household`, `Single`, `Married Filing Separately`), then immediately below as a 5-option vertical radio group (`Choose your 2025 filing status *`). **Fix:** Make the recommendation cards themselves the accessible `role="radiogroup"` control (or keep the radio list and show a single compact recommendation callout banner above it).
  2. 🟡 **[Disp. D]** The 5 cards render as 4 cards on row 1 and 1 orphan card on row 2, and the `Check rules` pill on `Qualifying Surviving Spouse` wraps onto two cramped lines (`Check` / `rules`). **Fix:** Add `white-space: nowrap` to the status badge pill and use a balanced 3+2 or 2-column grid (or sort Eligible/Recommended cards cleanly).
  3. 🔵 **[Disp. A]** `Choose your 2025 filing status *` displays a red asterisk without any legend explaining `*` elsewhere in the wizard. **Fix:** Remove the lone `*` or use consistent `(Required)` micro-badges across required steps.

### 09_personal_step4_mfs
- **Title:** Personal Wizard Step 4: Filing Status (MFS Selected) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/09_personal_step4_mfs.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=46`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Verified fix for `UX-002`: selecting *Married filing separately* cleanly reveals the two plain-English MFS-only questions (*"Does your spouse itemize deductions on a separate return?"* and *"Did you and your spouse live apart for the entire tax year?"*) right at the bottom of Step 4 with `(i)` help buttons. Inherits the minor card/radio duplication and `Check rules` badge wrap noted on `08_personal_step4_mfj`.
- **Findings:**
  1. 🟡 **[Disp. A, D]** Inherits the redundant card + radio double list and wrapping `Check rules` pill from `08_personal_step4_mfj`.

### 10_income_hub
- **Title:** Wages & Income Hub (With W-2 & 1099-INT Entered) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/10_income_hub.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=41`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Live `RefundMeter` (`US Refund: $4,464.00`, `CA Refund: $2,406.00`) and `LIVE RETURN LEDGER` (`AGI $93,250.00`) work great, and the document quick-entry strip (`W-2 Wages: 1 entered`, `1099-INT Interest: 1 entered`) is intuitive. However, Schedule E is falsely highlighted as `Entered` with `8 of 19 answered` despite zero rental properties entered.
- **Findings:**
  1. 🟠 **[Disp. B]** `Rental Properties & Royalties (Schedule E)` displays a blue active border, **`Entered`** badge, **`8 of 19 answered`**, and `Review →` button even though the taxpayer has **0 rental properties** and never opened the topic — caused by 8 pre-filled `$0.00` computed Schedule E lines (`us.sche.l23a`–`l26`) being counted as answered user inputs. **Fix:** Filter derived `us.sche.l23a`..`l41` lines out of guided topic inputs in `app/src/lib/engine/guided.ts` so untouched Schedule E shows `0 answered` and `Start →`.
  2. 🟡 **[Disp. D]** On the `1099-G Government Payments` quick-card in the 4-column document grid, the `+ Add` action text wraps onto two lines (`+` above `Add`). **Fix:** Add `white-space: nowrap; flex-shrink: 0;` to the `+ Add` pill in `IncomeHub.svelte`.

### 11_income_topic_business
- **Title:** Wages & Income: Self-Employment & Freelance (Schedule C) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/11_income_topic_business.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=27`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Clean, calm empty state (`0 of 5 added`, `No business added.`, `Add business`) with zero premature Schedule C clutter and crisp `← Back to topics` navigation.
- **Findings:**
  1. 🔵 **[Disp. A]** Raw IRS citation string `i1040sc (2025) p.3, Line A: a separate Schedule C for each business` is rendered as plain paragraph text in `RepeatGroupList.svelte`. **Fix:** Style citations in a muted metadata caption or inside an `(i)` info disclosure.
  2. 🔵 **[Disp. A]** Bottom stage footer (`← Back to Personal & Family` / `Continue to Deductions & Credits →`) remains visible inside an individual topic, which can feel abrupt compared to finishing the topic and returning to the Wages & Income hub. **Fix:** Consider a primary `Done with Self-Employment` button that returns to the topic hub.

### 12_income_topic_rental_k1
- **Title:** Wages & Income: Rental Properties & Schedule K-1 (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/12_income_topic_rental_k1.png` and `app/test-results/uxaudit/gemini_run/shots/12_income_topic_rental_k1_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1384px`, `pageErrors=0`, `consoleErrors=0`, `inputs=14`, `buttons=56`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=19`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Despite `0 of 3 added` (`No rental property added`), the screen dumps 19 dense Schedule E and Form 4562 inputs — including 9 **computed summary lines** rendered as editable money fields with **double dollar signs (`$ $0.00`)** and internal line codes (`line l23a`..`l41`), while promising Schedule K-1 pass-through income in the subtitle with no K-1 inputs present on TY2025.
- **Findings:**
  1. 🟠 **[Disp. A, B]** **Computed Schedule E totals exposed as editable inputs with internal codes (`line l23a`..`l41`) and double dollar signs (`$ $0.00`):** `crates/t4a-fed-2025/src/rules/sche.rs:1165-1192` registered derived summary lines (`us.sche.l23a`..`l26`, `l41`) as `QuestionKind::Money` inputs, and `app/src/lib/components/MoneyInput.svelte:34,81` renders `<span class="currency-prefix">$</span>` alongside `formatMoney(value)` (which ALSO prepends `$`), producing **`$ $0.00`** in 8 boxes! **Fix:** (a) In `MoneyInput.svelte`, strip the leading `$` from `displayValue` when `.currency-prefix` is rendered; (b) in `app/src/lib/engine/guided.ts` (without editing immutable `t4a-fed-2025`), exclude derived summary lines `us.sche.l23a`–`l26` and `us.sche.l41` from editable interview questions.
  2. 🟠 **[Disp. A, B]** **Unconditional Form 4562 / Property A fields shown with `0` rental properties:** 7 depreciation/amortization fields (`Schedule E Property A prior-year MACRS depreciation`, `27.5-year residential rental building basis`, `month placed in service (1-12)`, `39-year nonresidential...`, `30-year ADS...`, `amortizable amount...`, `amortization period in months`) plus `Schedule E Question A`/`B` and `Qualifying real estate professional under IRC § 469(c)(7)` appear even when `No rental property added`. **Fix:** Gate Schedule E questions and Form 4562 depreciation inputs behind having at least 1 rental property (or an explicit opt-in toggle) and reword IRC § 469(c)(7) into plain English.
  3. 🟠 **[Disp. B]** **Subtitle promises Schedule K-1 on TY2025 when none exists:** Header subtitle reads *"Rental properties (Form 4562) and Schedule K-1 pass-through income (1065 / 1120-S / 1041)"*, yet Schedule K-1 is TY2026-only and has zero inputs on this TY2025 screen. **Fix:** Conditionally display the Schedule K-1 subtitle phrase only on `tax_year >= 2026`.
  4. 🟡 **[Disp. D]** Grid pairing puts `Schedule E Question B` in column 1 next to `Schedule E line l23a` in column 2, shifting subsequent related fields out of alignment. **Fix:** Group boolean compliance questions (`Question A` / `Question B`) in a dedicated row before numeric fields.

### 13_income_topic_investments
- **Title:** Wages & Income: Stocks, Crypto & Investment Details (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/13_income_topic_investments.png` (plus tooltip spot-check `spot_tooltip_investments.png`)
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=9`, `buttons=35`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=4`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Every single input label except `Prior-year taxable income` fails Rule 0 comprehension: four raw snake_case slugs (`schd_l7`, `schd_l15`, `schd_l16`, `schd_l21`), four unedited lowercase abbreviations (`Capital k1 long/short`, `Capital other long/short`), and a machine-generated `(i)` tooltip leaking wildcard `*` syntax.
- **Findings:**
  1. 🟠 **[Disp. B]** **4 raw `snake_case` Schedule D carryover labels (`schd_l7`, `schd_l15`, `schd_l16`, `schd_l21`):** An ordinary taxpayer has no way to know these refer to **2024 (prior-year) Schedule D Lines 7, 15, 16, and 21** for the Capital Loss Carryover Worksheet. **Fix:** Map `us.capital_loss.prior.schd_l7/l15/l16/l21` in `app/src/lib/engine/guided.ts` to plain-English labels (e.g., *"2024 Schedule D Line 7 — Net short-term capital gain or (loss)"*) grouped under a collapsible *"Prior-Year Capital Loss Carryover (from your 2024 return)"* card.
  2. 🟠 **[Disp. B]** **Cryptic K-1 / Other capital gain labels + boilerplate `(i)` help:** `Capital k1 long`, `Capital k1 short`, `Capital other long`, `Capital other short` lack capitalization, gain/(loss) sign guidance, and helpful tooltips (`spot_tooltip_investments.png` reads *"Enter capital k1 long. Use the cited instructions... Repeat \* for each document or person."*). **Fix:** Override labels and help copy in `guided.ts` (e.g., *"Long-term capital gain or (loss) from Schedule K-1 (enter losses as negative)"*) and remove `"Repeat *"` boilerplate from non-wildcard help strings.
  3. 🟡 **[Disp. B]** Subtitle mentions *"Schedule B flags"* (*"Capital loss carryovers, Schedule B flags, and K-1 capital gains/losses"*), yet no Schedule B foreign-account/trust flags appear on this topic screen. **Fix:** Either surface the Schedule B Part III flags here or update the subtitle to match the actual fields shown.

### 14_deductions_hub
- **Title:** Deductions & Credits Hub (Pick What Applies) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/14_deductions_hub.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=36`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean 3×3 topic grid with clear plain-English topic descriptions and a genuinely helpful live Standard vs. Itemized Deduction comparison strip at the top. Minor numeric formatting inconsistency and premature `Entered` badge on the EIC card.
- **Findings:**
  1. 🟡 **[Disp. A]** Standard vs. Itemized Deduction comparison strip displays **`$31500.00`**, **`$4100.00`**, and **`$31500.00`** without thousands commas, directly contrasting with `$93,250.00` and `$4,464.00` in the right-hand Live Return Ledger. **Fix:** Format all three figures through `formatMoney()` in `TopicHub.svelte`.
  2. 🟡 **[Disp. B]** `Earned Income & Family Credits (EIC / Child Tax)` shows a blue border and `Entered (1 of 6 answered)` before the user has opened Deductions & Credits (likely triggered by `us.taxpayer.ssn_valid_for_employment` answered during Personal Step 1 or default EIC fact). **Fix:** Count only topic-local facts (not Personal Step 1 facts) toward a topic's `Entered` state.
  3. 🔵 **[Disp. A]** Banner label `APPLIED TO FORM 1040 LINE 12E` uses IRS line jargon without stating *"Using Standard Deduction (higher)"* in plain English. **Fix:** Show `APPLIED DEDUCTION · Standard (Form 1040 Line 12e)` for instant clarity.

### 15_deductions_topic_home
- **Title:** Deductions: Home Mortgage & Property Taxes (Schedule A) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/15_deductions_topic_home.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=9`, `buttons=38`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=10`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Exposes two nonexistent internal dummy placeholder facts (`Schedule A mortgage no interest` and `Schedule A mortgage no points`) as editable `$ 0.00` currency boxes, alongside 8 unedited robotic humanized labels (`Schedule A taxes foreign income`, `Schedule A mortgage is eligible`, etc.).
- **Findings:**
  1. 🟠 **[Disp. B]** **Internal dummy facts `us.scha.mortgage.no_interest` and `us.scha.mortgage.no_points` exposed as editable `$ 0.00` money inputs:** In `crates/t4a-fed-2025/src/rules/scha.rs:835-844`, those two names are always-absent zero-value placeholders in a tuple loop over lines `8a`/`8b`/`8c`, NOT real taxpayer inputs! Showing **`Schedule A mortgage no interest [$ 0.00]`** and **`Schedule A mortgage no points [$ 0.00]`** baffles any homeowner. **Fix:** Hide `us.scha.mortgage.no_interest` and `us.scha.mortgage.no_points` in `app/src/lib/engine/guided.ts` (and remove/exclude them from interview auto-discovery in `t4a-fed-2026`; never edit shipped `t4a-fed-2025`).
  2. 🟠 **[Disp. B]** All remaining 8 labels are raw machine-humanized slugs (`Schedule A mortgage current year interest`, `Schedule A mortgage interest not reported`, `Schedule A mortgage is eligible`, `Schedule A taxes foreign income`, `Schedule A taxes income`, `Schedule A taxes personal property`, `Schedule A taxes real estate`, `Schedule A taxes sales`) with no Form 1098 cross-reference or SALT cap guidance. **Fix:** Add plain-English labels and contextual help in `guided.ts` (e.g., *"Home mortgage interest reported on Form 1098 (Box 1)"*, *"Real estate / property taxes paid on your home"*, *"State & local sales tax paid (optional alternative to income tax)"*).

### 16_deductions_topic_education
- **Title:** Deductions: Education Credits & Students (Form 8863) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/16_deductions_topic_education.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=2`, `buttons=35`, `clipped=0`, `overlapping=0`, `dupLabels=2`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=4`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Clean `Student list` empty state, but immediately underneath it renders **two pairs of identical duplicate labels** where the `$ 0.00` expense box appears to the left of an identically labeled `Yes` / `No` eligibility radio!
- **Findings:**
  1. 🟠 **[Disp. B, A]** **Duplicate labels ×2 & inverted eligibility flow:** `crates/t4a-fed-2025/src/rules/interview_catalog.rs:738-745` assigns the exact same label (`Spouse's qualified educator expenses (up to $300)` and `Your qualified educator expenses (up to $300)`) to BOTH the boolean eligibility facts (`us.spouse.is_eligible_educator`, `us.taxpayer.is_eligible_educator`) AND the dollar inputs (`us.spouse.educator_expenses`, `us.taxpayer.educator_expenses`). Worse, the dollar input appears to the left of the Yes/No radio! **Fix:** In `app/src/lib/engine/guided.ts` (preserving immutable `t4a-fed-2025`), relabel the booleans to *"Were you an eligible K–12 teacher or educator (900+ hours)?"* / *"Was your spouse an eligible K–12 educator?"*, place them **first**, and reveal the dollar input only when `Yes` is selected.
  2. 🟡 **[Disp. B]** K–12 Educator Expenses (Schedule 1 above-the-line adjustment) appear inside `Education Credits & Students (Form 8863)` whose subtitle says only *"College tuition (AOTC / Lifetime Learning) per eligible student"*. **Fix:** Update the topic title/subtitle to mention *"College tuition (Form 8863) & K–12 educator expenses"* (or separate Educator Expenses into its own sub-heading).
  3. 🔵 **[Disp. A]** `Student list` prints raw `i8863 (2025) p.6, Specific Instructions: a separate Part III for each individual` as inline body copy. **Fix:** Move citation into muted caption/tooltip.

### 17_deductions_topic_hsa
- **Title:** Deductions: Health Savings Accounts (HSA / Form 8889) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/17_deductions_topic_hsa.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=2`, `buttons=28`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=2`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Severe mismatch between what the topic promises and what it actually collects: the subtitle states *"HDHP coverage type, personal contributions, and qualified medical distributions"*, yet only two terse contribution fields appear (with Spouse ordered before Taxpayer), leaving HDHP coverage type and distributions completely hidden!
- **Findings:**
  1. 🟠 **[Disp. B]** **Missing promised HSA coverage-type & distribution inputs:** A taxpayer with an HSA cannot claim the Form 8889 deduction or report Form 1099-SA medical distributions without specifying HDHP coverage type (Self-only vs. Family), yet only `HSA spouse contributions` and `HSA taxpayer contributions` are surfaced here. **Fix:** Include HDHP coverage type, employer contributions (if not on W-2 Box 12W), and qualified medical distribution fields directly inside the HSA topic (gated behind a clean *"Did you or your spouse have an HSA in 2025?"* toggle).
  2. 🟡 **[Disp. B]** Ordering puts `HSA spouse contributions` before `HSA taxpayer contributions` and uses terse machine-humanized wording. **Fix:** Put Taxpayer first (`Your personal HSA contributions (not through payroll)`) followed by Spouse (`Spouse's personal HSA contributions`).

### 18_other_hub
- **Title:** Other Taxes & Payments Hub (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/18_other_hub.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=29`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Visually clean 2-card layout (`Payments, Extensions & Estimated Taxes` and `Foreign Tax Credit`) with clear primary button `Continue to California Return →`. Only gap is that the stage subtitle promises *"foreign accounts"* (FBAR / Schedule B Part III) while no Foreign Accounts topic card exists in the hub.
- **Findings:**
  1. 🟡 **[Disp. B]** Stage intro says *"Review estimated payments, foreign accounts, and foreign tax credits if any apply"*, yet there is no Foreign Accounts / FBAR topic card in the hub (those facts live only in Advanced Search). **Fix:** Either add a `Foreign Financial Accounts (Schedule B / FBAR)` topic card or align the subtitle with the visible cards.

### 19_other_topic_payments
- **Title:** Other Taxes: Payments, Extensions & Estimated Taxes (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/19_other_topic_payments.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=6`, `buttons=32`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=6`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Contains a severe input-type blocker invisible to DOM probes: two boolean Form 2210 safe-harbor questions (`Prior no tax liability 2024` and `Prior return filed 12 months`) render as **`$ 0.00` dollar currency boxes**, making them impossible to answer as Yes/No. Additionally, `Prior tax 2025` appears unexplained on a TY2025 return, and actual estimated/extension payment inputs promised by the subtitle are missing.
- **Findings:**
  1. 🔴 **[Disp. A, B, C]** **Boolean Form 2210 safe-harbor facts rendered as `$ 0.00` Money inputs:** `us.prior.no_tax_liability_2024` (*"Prior no tax liability 2024"*) and `us.prior.return_filed_12_months` (*"Prior return filed 12 months"*) are consumed via `c.get_bool(...)` in `crates/t4a-fed-2025/src/rules/f2210.rs:185,522`, yet render as `$ 0.00` dollar text fields! A taxpayer literally cannot set a boolean `true`/`false` in a currency box to qualify for the Form 2210 underpayment-penalty safe harbor. **Fix:** Override their `QuestionKind` to `'bool'` with plain-English labels (*"Did you have $0 total federal tax liability on your 2024 return?"*, *"Did your 2024 return cover a full 12-month tax year?"*) in `app/src/lib/engine/guided.ts` / `crates/t4a-session` interview builder (keeping shipped `t4a-fed-2025` math untouched) and register them explicitly as `QuestionKind::Bool` in `t4a-fed-2026`.
  2. 🟠 **[Disp. B]** **Unexplained `Prior tax 2025` on a TY2025 return + missing estimated/extension payment fields:** Showing `Prior tax 2025` alongside `Prior tax 2024` on a TY2025 return confuses taxpayers (why is 2025 called "Prior"?), and the topic subtitle promises *"Extension payments, estimated tax payments, and check/money order amount"* while omitting 2025 quarterly estimated tax payment and Form 4868 extension payment inputs. **Fix:** Hide/relabel `Prior tax 2025` (only relevant for TY2026 safe harbor) and surface 2025 quarterly estimated payments & Form 4868 extension payment inputs directly in this topic.

### 20_other_topic_foreign_tax
- **Title:** Other Taxes: Foreign Tax Credit (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/20_other_topic_foreign_tax.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=50`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=8`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Clean 2-column radio grid visually, but all 8 visible labels fail Rule 0 comprehension — raw machine-humanized engine fact names filled with IRS jargon (`line12`, `1116`, `redetermination`) and zero input for foreign taxes paid or a clear opt-in gate (*"Did you pay foreign income taxes in 2025?"*).
- **Findings:**
  1. 🟠 **[Disp. B]** All 8 labels are raw machine-humanized jargon (`Foreign tax is eligible individual`, `Foreign tax has only passive foreign income`, `Foreign tax has all income on qualified statements`, `Foreign tax has no line12 reductions`, `Foreign tax has no special cases`, `Foreign tax elect without 1116`, `Foreign tax has other foreign taxes`, `Foreign tax has redetermination` — including missing space `line12` and unexplained Form `1116`). **Fix:** Add an opt-in gate (*"Did you pay foreign income taxes reported on a 1099-DIV / 1099-INT or other statement?"*) and rewrite all 8 labels in plain English explaining the Form 1116 direct-credit election (`≤ $300` single / `≤ $600` MFJ) in `app/src/lib/engine/guided.ts`.

### 21_advanced_search_dialog
- **Title:** Advanced: Search All Fields Dialog ("deduction") (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/21_advanced_search_dialog.png` (plus Dark Mode spot-check `spot_dark_advanced.png`)
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=24`, `buttons=85`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`, `questionLabels=34`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Severe visual blocker missed by DOM probes:** the slide-over drawer has a **completely transparent background** in both Light Mode (`21_advanced_search_dialog.png`) and Dark Mode (`spot_dark_advanced.png`), causing every search result label and input to collide directly over the dimmed underlying Foreign Tax Credit / Live Return Ledger / Audit Check text!
- **Findings:**
  1. 🔴 **[Disp. D]** **Transparent slide-over drawer background makes text unreadable in Light & Dark modes:** `app/src/lib/components/AdvancedFieldsDrawer.svelte:113` sets `.drawer-panel { background: var(--bg-app); }`, but `--bg-app` does not exist anywhere in `app/src/lib/styles/tokens.css` (only `--bg-canvas` and `--bg-surface` exist). The panel therefore renders completely transparent over `.drawer-backdrop`, producing severe text overlap (`Carryover of disallowed Section 179...` over `Foreign tax has no line12 reductions`, `Es2026 Qualified Business Income...` over `Continue to California Return →`). **Fix:** Change `background: var(--bg-app);` to `background: var(--bg-surface); box-shadow: var(--shadow-lg);` in `AdvancedFieldsDrawer.svelte:113` and add a computed-style regression assertion verifying non-transparent background in both light and dark themes.
  2. 🟡 **[Disp. B]** Search query `"deduction"` surfaces `Es2026 Qualified Business Income deduction estimate` (an internal TY2026 estimated-tax helper with unspaced `Es2026`) and `F8283 input deduction` (raw abbreviation) plus `us.scha.salt_exclusions.3a`/`3b`. **Fix:** Humanize these advanced field labels and filter TY2026 estimate helpers unless `tax_year >= 2026` or explicitly searched.

### 22_command_palette
- **Title:** Quick Jump Command Palette (`Ctrl+K`) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/22_command_palette.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=1`, `buttons=73`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Visually crisp, opaque modal surface with clean backdrop blur, clear `SCREEN`/`INTERVIEW` category pills, and intuitive keyboard hints (`↑ ↓ to navigate`, `↵ to select`, `ESC to close`). Only issue is jurisdiction scoping in the static command list.
- **Findings:**
  1. 🟡 **[Disp. A]** On a **US + California only** return, `CommandPalette.svelte` still lists **`New York State Return`** as a navigable interview entry, and the description for `Official Forms View` hardcodes *"Browse Form 1040 & CA 540 line-by-line"* regardless of selected states. **Fix:** Filter state interview entries in `CommandPalette.svelte` against `appState.summary.jurisdictions` and make the Forms View subtitle jurisdiction-aware (*"Browse Form 1040 and active state returns line-by-line"*).

### 23_documents_populated
- **Title:** Tax Documents Screen (W-2 Selected + AI Intake Panel) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/23_documents_populated.png` and `app/test-results/uxaudit/gemini_run/shots/23_documents_populated_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1468px`, `pageErrors=0`, `consoleErrors=0`, `inputs=7`, `buttons=30` (`disabled=5`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=3`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clear left document list (`W-2s (1)` / `1099s (1)`) and rich BYOA/CSV/prior-year/PDF import cards. However, the top editor area sits empty instead of auto-selecting the entered W-2, the AI card exposes raw developer JSON schema terminology (`StagedIntake JSON`, `schema_version`, `tax_year`, `source_provider`), and file inputs mix unstyled native `Choose Files` with styled `Browse...` buttons.
- **Findings:**
  1. 🟠 **[Disp. A]** `AI Document Intake (BYOA)` exposes developer schema jargon right on the primary card: **`Or Paste StagedIntake JSON Directly`** with placeholder `{"schema_version": 1, "tax_year": 2025, "source_provider": "free:chatgpt", "documents": [...], "facts": {}}`. Ordinary filers do not know what `StagedIntake JSON` or `schema_version` means. **Fix:** Relabel to *"Step 2: Paste the AI's structured reply here"* with a plain-English placeholder (*"Paste the JSON block copied from ChatGPT, Claude, or Gemini..."*) and move advanced schema details under a collapsible help note.
  2. 🟡 **[Disp. A]** Even with 1 W-2 entered, the right-hand editor defaults to an empty dashed placeholder (*"Select or add a tax document from the sidebar to view and edit its boxes."*) taking up prime above-the-fold space, and the sidebar card formats wages as **`W2 / Wages: $92000.00`** (missing hyphen in `W-2` and missing thousands comma). **Fix:** Auto-select the first entered document on initial view and format card wages via `formatMoney()` (`W-2 · Wages: $92,000.00`).
  3. 🟡 **[Disp. D]** `Tax Statement Photo or PDF` uses an unstyled native HTML `<input type="file">` (`Choose Files No file chosen`), clashing visually with the styled `Browse...` buttons in the three import cards right beneath it (which also hardcode Windows backslash placeholders `C:\...\brokerage-1099b.csv`, `C:\...\return-2024.t4a`, `C:\...\w2-2025.pdf`). **Fix:** Style the AI photo/PDF file picker consistently and use OS-neutral example filenames (`brokerage-1099b.csv`, `w2-2025.pdf`).

### 25_forms_f1040
- **Title:** Forms View: Federal Form 1040 (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/25_forms_f1040.png` and `app/test-results/uxaudit/gemini_run/shots/25_forms_f1040_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=9041px`, `pageErrors=0`, `consoleErrors=0`, `buttons=233`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Major visual collision + unusable ordering missed by DOM probes:** long `LINE ID` pills smash directly on top of `OFFICIAL DESCRIPTION` text throughout the table, lines are sorted alphabetically (`l10` before `l1a`!) instead of official IRS Form 1040 line order, and internal helper/worksheet rows flood the top and bottom of the `9,041px`-tall page.
- **Findings:**
  1. 🔴 **[Disp. D]** **`LINE ID` pills overflow column 1 and collide directly on top of `OFFICIAL DESCRIPTION` text:** In `app/src/lib/views/FormsView.svelte:249,265,280`, `.table-header` and `.table-row` hardcode `grid-template-columns: 180px 1fr 130px 76px;` with no `min-width: 0`, `overflow: hidden`, or `text-overflow: ellipsis` on `.col-id` / `.line-id-tag`. Consequently, `us.f1040.agi_before_passive_loss`, all 24 `us.f1040.l0.dependent.0..3.*` rows, and dozens of `us.f1040.ws.*` worksheet rows bleed straight across the Official Description column, making descriptions unreadable! **Fix:** Give `.col-id` `min-width: 0; overflow: hidden;` and either format compact IRS line numbers (`Line 1a`, `Line 11b`, with full ID on hover/in `Why?`) or widen/truncate `.line-id-tag` with `max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: inline-block;`.
  2. 🟠 **[Disp. A, C]** **Lexicographic sorting + internal helper & worksheet flood (`202` lines, `9,041px`):** Form 1040 renders in raw ASCII string order (`agi_before_passive_loss`, `itemizes`, 24 `false` dependent checkboxes for a 0-dependent return, `l10`, `l11a`, ..., `l19`, THEN `l1a`, `l1z`, THEN `l20`..`l38`, THEN `l2a`..`l9`, followed by 100+ internal `ws.*` worksheet lines!). A taxpayer trying to verify Form 1040 Line 1a → Line 11b → Line 24 → Line 35a cannot follow the form at all. **Fix:** Sort Form 1040 lines in natural official IRS line order (`l1a`..`l1z`, `l2a`..`l38`) in `FormsView.svelte` (or `crates/t4a-session`), hide empty `dependent.*` rows when count is `0`, and collapse internal `ws.*` / helper nodes behind a *"Show internal worksheets (100+)"* toggle (plus add a live filter/search box).
  3. 🟡 **[Disp. A]** Top breadcrumb displays raw form ID **`Computed Forms > us.f1040`** instead of `Computed Forms > Form 1040`, and all 14 form tabs (including `California Form 540NR` and `CA Schedule CA (540NR)` on a full-year resident return, and `Schedule E` / `Form 8582` / `Form 4562` / `Form 8283` when unused) appear in a 4-row tab block. **Fix:** Map breadcrumb through `FORM_TAB_LABELS` and visually distinguish active/filed forms from empty optional forms.

### 26_forms_explain_drawer
- **Title:** Forms View: Why? Explain Drawer / Inspector Open (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/26_forms_explain_drawer.png` and `app/test-results/uxaudit/gemini_run/shots/26_forms_explain_drawer_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=9041px`, `pageErrors=0`, `consoleErrors=0`, `buttons=232`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** The docked right-hand `WHY THIS NUMBER?` inspector pane itself has clean layout and crisp typography (`f1040 agi before passive loss`, `$0.00`, `FORMULA`). However, it inherits the severe `LINE ID` text collision from `25_forms_f1040`, AND because the very first Form 1040 row is the internal helper `us.f1040.agi_before_passive_loss`, clicking its `Why?` button displays **`FORMULA: Taxpayer input`** with no legal citation — misleading because AGI before passive loss is an internal engine line, not a user-entered fact.
- **Findings:**
  1. 🔴 **[Disp. D]** Inherits the `FormsView.svelte` `.line-id-tag` column-1 text collision over `OFFICIAL DESCRIPTION` from `25_forms_f1040`.
  2. 🟠 **[Disp. A, C]** Clicking `Why?` on row 1 (`us.f1040.agi_before_passive_loss`) displays `f1040 agi before passive loss`, `$0.00`, and `FORMULA: Taxpayer input` with zero citation — a confusing artifact of exposing an internal optional override hook (`sche.rs:518`) as the top line of Form 1040. **Fix:** Exclude internal override hooks (`us.f1040.agi_before_passive_loss`) from the default official Form 1040 view so Line 1a / Line 1z appear first with real computed formulas and IRS citations.

### 27_forms_ca540
- **Title:** Forms View: California Form 540 (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/27_forms_ca540.png` and `app/test-results/uxaudit/gemini_run/shots/27_forms_ca540_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=3322px`, `pageErrors=0`, `consoleErrors=0`, `buttons=99`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** No column-1 pill collision on CA 540 (shorter IDs), but visual inspection of `27_forms_ca540.png` and `_full.png` caught three clear defects: integer exemption counts formatted as dollar currency (`$2.00`), raw line IDs and `snake_case` slugs rendered directly in `OFFICIAL DESCRIPTION`, and lexicographic line ordering (`l115 Refund` before `l12 State wages`).
- **Findings:**
  1. 🟠 **[Disp. A]** **Integer person counts formatted as dollars (`$2.00` / `$0.00`):** `app/src/lib/views/FormsView.svelte:117` calls `formatMoney(line.value)` unconditionally, rendering `ca.f540.l7.count` (*Personal exemption count*) as **`$2.00`** and `ca.f540.l10.count` (*Dependent exemption count*) as **`$0.00`**! **Fix:** Check `line.value` type / `.count` suffix (or include a typed `kind` on `FormLine`) so counts render as plain integers (`2`, `0`) rather than currency.
  2. 🟠 **[Disp. B, C]** **Raw IDs and `snake_case` in `OFFICIAL DESCRIPTION` + lexicographic ordering:** `OFFICIAL DESCRIPTION` displays raw strings **`ca.f540.l112`**, **`ca.f540.l113`**, **`ca.f540.l13`** (`$93,250.00`), **`ca.f540.l18`** (`$11,412.00`), **`ca.f540.l34`**, **`ca.f540.l43`–`l45`**, **`ca.f540.l63`**, **`ca.f540.l72`–`l77`**, **`is_blind`**, and **`is_senior`** — and lines appear in ASCII order (`l1`, `l10`, `l100`, `l11`, `l110`–`l115`, `l12`, `l13`...). **Fix:** Supply plain-English Form 540 line descriptions and natural numeric line ordering in `FormsView.svelte` / `crates/t4a-session` (without touching immutable `t4a-ca-2025` tax math).
  3. 🟡 **[Disp. A]** **Stale `WHY THIS NUMBER?` inspector persists across form and screen switches:** Switching from Form 1040 to CA Form 540 (and subsequently to `Review & Audit` in `28` and `Export PDF` in `30`) keeps `us.f1040.agi_before_passive_loss ($0.00)` stuck in the right inspector, hiding the `LIVE RETURN LEDGER` and `AUDIT CHECK`! **Fix:** Clear `appState.explainedLine` when changing `activeForm` or navigating away from `Forms View`.

### 28_review_populated
- **Title:** Review & Audit Diagnostics (Populated MFJ US+CA Return) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/28_review_populated.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=1`, `buttons=22` (`disabled=2`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `diagnostics=1`, `reviewBadge=1`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean 4-card KPI strip (`0` Blocking Errors, `1` Unsupported Scope, `0` Warnings, `1` Total Items), crisp filter pills, clean Year-over-Year comparison section, and verified working `Jump to Fix →` button (`spot_jump_ftb3853.png`). Main UX blemishes are leaked raw `Affected identifiers`, hardcoded California copy in the export CTA card, and the stale `Why?` inspector persisting from Forms View.
- **Findings:**
  1. 🟠 **[Disp. A]** Diagnostic card prints raw internal fact ID `Affected identifiers: ca.health_coverage.full_year` prominently beneath the message. **Fix:** Replace raw `Affected identifiers:` pills with a plain-English target label (e.g., *"California → Health coverage confirmation"*) and tuck raw fact IDs behind a subtle expandable *"Technical details"* disclosure.
  2. 🟡 **[Disp. A]** `Ready to produce paper filing package?` in `app/src/lib/views/ReviewView.svelte:344` hardcodes *"Assemble the official IRS 1040 and California 540 PDFs in official sequence with attachment vouchers"* regardless of which states are active, and `Prior-Year .t4a File Path` omits `.pdf` in the `<label>` even though the subtitle and placeholder accept `.pdf`. **Fix:** Dynamically list active jurisdictions and update label to `Prior-Year Return (.t4a or .pdf)`.
  3. 🟡 **[Disp. A]** Stale `WHY THIS NUMBER?` (`us.f1040.agi_before_passive_loss`) remains pinned in the right-hand inspector on `Review & Audit`, hiding the Live Return Ledger. **Fix:** Auto-reset `explainedLine` on tab navigation.

### 29_review_blank
- **Title:** Review & Audit on Fresh Blank US+CA Return (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/29_review_blank.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=960px`, `pageErrors=0`, `consoleErrors=0`, `inputs=1`, `buttons=30` (`disabled=2`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `diagnostics=4`, `repeatedDiagnostics=0`, `reviewBadge=4`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Verified fix for `UX-003` — fresh blank US+CA return displays exactly **4 deduplicated, unique diagnostics** (`3` errors, `1` unsupported; `0` duplicates vs `196×` pre-`83d38312a`). Clean visual hierarchy and balanced desktop density.
- **Findings:**
  1. 🟠 **[Disp. A]** All 4 diagnostic cards display raw monospace fact IDs (`ca.filing_status`, `ca.health_coverage.full_year`, `us.filing_status`, `us.taxpayer.marital_status_dec31`) under `Affected identifiers:`. **Fix:** Display human-readable section/field names on the card face and tuck fact IDs into a technical details toggle.
  2. 🟡 **[Disp. A]** `Proceed to Export PDF →` CTA button is bright primary blue even while `3` Blocking Errors and `1` Unsupported Scope diagnostic are active. **Fix:** Style as secondary or add inline note (*"Resolve 4 items above before generating a filing package"*).

### 30_export_ty2025_and_1040x
- **Title:** Export Official PDF & Form 1040-X Amended Return (TY2025) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/30_export_ty2025_and_1040x.png` and `app/test-results/uxaudit/gemini_run/shots/30_export_ty2025_and_1040x_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1396px`, `pageErrors=0`, `consoleErrors=0`, `inputs=10`, `buttons=22` (`disabled=1`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=1`, `reviewBadge=1`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Multiple high-severity filing-accuracy & usability blockers:** `ExportView.svelte` renders **hardcoded static forms & mailing instructions** that instruct a **`$2,406.00` California refund taxpayer** to mail payment voucher **`FTB 3582`** with a check, prefills a **non-existent fake personal username path (`C:\Users\AlexParker\Documents\...`)** with no `Browse...` button, shows double-escaped `C:\\path\\to\\original_return.t4a` in Form 1040-X, and fails to warn about the active `Review & Audit` blocker!
- **Findings:**
  1. 🔴 **[Disp. A, C]** **Wrong/misleading legal filing instruction (`FTB 3582` payment voucher shown for a `$2,406` refund) + hardcoded static form list & mailing addresses:** `app/src/lib/views/ExportView.svelte:250-380` hardcodes 4 forms (`Form 1040 (2025)`, `Schedule B`, `California Form 540 (2025)`, `FTB 3582`) and Step 3 *"Enclose California payment: Make check payable to 'Franchise Tax Board' with voucher FTB 3582"* regardless of actual refund/owed balance or active state! A taxpayer due a `$2,406.00` refund is literally told to include a payment voucher and mail a check! **Fix:** Populate `Included Official Forms` and `Paper Mailing Instructions` dynamically from the Rust `Session` engine (`list_forms` / export cover data + actual `refund_or_owed` sign per jurisdiction), hiding payment vouchers & check steps whenever the taxpayer has a refund or `$0` balance due.
  2. 🔴 **[Disp. A]** **Hardcoded non-existent `C:\Users\AlexParker\Documents\...` default paths with no Save-As Browse picker:** `ExportView.svelte:17` (`C:\Users\AlexParker\Documents\TaxReturn2025_AlexParker.pdf`) and `ExportView.svelte:137` (`C:\Users\AlexParker\Documents\Form1040X_Amended.pdf`) prefill a fictional username path that fails on every real user's PC, AND neither input has a `Browse...` / Save-As dialog button (and `Save Form 1040-X PDF To` truncates the filename inside its narrow 3-column cell). **Fix:** Default to the OS Documents directory via Tauri path API (or leave empty with a dynamic taxpayer-name filename like `TaxReturn-2025.pdf`), and attach a native Save-As `Browse...` button next to both path inputs.
  3. 🟠 **[Disp. A]** **Double-escaped placeholder `C:\\path\\to\\original_return.t4a` + missing unresolved-diagnostics warning banner:** In `ExportView.svelte:544`, `placeholder="C:\\path\\to\\original_return.t4a"` displays literal double backslashes and snake_case `original_return`; meanwhile, the sidebar shows `Review & Audit (1)` (`UNSUPPORTED`), yet Export displays zero pre-export warning banner before clicking `Generate Filing Package (PDF)`. **Fix:** Fix placeholder to OS-neutral `original-return-2025.t4a`, add a prominent amber/red callout banner whenever blocking/unsupported Review diagnostics exist (with a `Go to Review & Audit →` button), and align the native `<input type="file">` (`Or Upload Original .t4a File`) with desktop styling.
  4. 🟡 **[Disp. A]** `Official State Blank PDFs (On-Demand Cache)` shows `f540nr` and `schcanr` (`Not downloaded`) with raw filenames (`ftb.f540nr.2025.pdf`) and truncated SHA-256 hashes for a full-year resident return, without clarifying that nonresident blanks are only needed if filing Form 540NR. **Fix:** Label them *"Optional — Nonresident / Part-Year Form 540NR"* or collapse optional blanks when not required by the current return.

### 31_export_ty2026_gated
- **Title:** Export Official PDF Screen on TY2026 Early Preview (Draft Gate) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/31_export_ty2026_gated.png` and `app/test-results/uxaudit/gemini_run/shots/31_export_ty2026_gated_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1412px`, `pageErrors=0`, `consoleErrors=0`, `inputs=10`, `buttons=24` (`disabled=1`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=1`, `reviewBadge=2`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Critical TY2026 Draft-Gate Failure:** Despite the top-left badge reading **`TY2026 · US & CA`**, the Export screen still shows **2025 forms** (`Form 1040 (2025)`, `California Form 540 (2025)`), **2025 filename** (`TaxReturn2025_AlexParker.pdf`), **2025 state blanks** (`ftb.f540nr.2025.pdf`), AND leaves **`Generate Filing Package (PDF)`**, **`Download / Share PDF Package`**, and **`Export Form 1040-X PDF`** bright blue and clickable with ZERO top-level TY2026 draft-export-locked banner!
- **Findings:**
  1. 🔴 **[Disp. A, C]** **TY2026 PDF export screen lacks a top-level draft gate, displays `2025` form labels/paths, and leaves export buttons enabled:** Per `docs/UX_AUDIT.md` Pass 4, TY2026 draft preview must clearly communicate *why* PDF export is locked and what works now vs. what awaits final forms. Instead, `ExportView.svelte` shows `Form 1040 (2025)`, `California Form 540 (2025)`, `TaxReturn2025_AlexParker.pdf`, `ftb.f540nr.2025.pdf`, and active primary export buttons (mentioning the TY2026 lock only in a single sentence buried at the bottom of the Form 1040-X card while keeping `Export Form 1040-X PDF` enabled!). **Fix:** When `appState.taxYear >= 2026`, render a clear top-of-page **TY2026 Early Preview — Official PDF Export Locked** banner explaining that calculations, forms view, and Form 1040-X diff work now while official fillable PDF generation unlocks once final IRS/state TY2026 forms release; disable `Generate Filing Package (PDF)`, `Download / Share PDF Package`, and `Export Form 1040-X PDF` with explanatory tooltips; and interpolate `appState.taxYear` into form titles and filenames.
  2. 🟠 **[Disp. A]** Inherits `C:\\path\\to\\original_return.t4a` double-backslash placeholder and hardcoded `AlexParker` path from `30_export_ty2025_and_1040x`.

### 32_state_california
- **Title:** State Interview: California (Form 540 / Residency) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/32_state_california.png` and `app/test-results/uxaudit/gemini_run/shots/32_state_california_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1145px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=62`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=3`, `reviewBadge=4`, `questionLabels=8`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Contradictory duplicate residency questions + raw `snake_case` leaks:** The screen asks California residency **twice in a row**, with Question 1 offering `Form 540NR` for part-year/nonresidents and Question 2 immediately declaring `Part-year resident (not supported)` and `Nonresident (not supported)` while leaking raw enum tokens!
- **Findings:**
  1. 🔴 **[Disp. A, B, C]** **Two directly contradictory California residency questions back-to-back (`ca.residency.status` vs `ca.residency`):** Question 1 (`ca.residency.status`: *California residency status (Form 540 vs Form 540NR)*) offers `Full-year California resident (Form 540)`, `Full-year nonresident (Form 540NR)`, and `Part-year California resident (Form 540NR)`. Question 2 (`ca.residency`, `crates/t4a-ca-2025/src/rules.rs:161-163`) immediately asks **`California residency (full_year_resident, part_year_resident, nonresident)`** with options `Full-year resident`, **`Part-year resident (not supported)`**, and **`Nonresident (not supported)`**! An ordinary filer sees two residency questions that flatly contradict each other. **Fix:** In `app/src/lib/engine/guided.ts` / `state.svelte.ts` (without modifying immutable `t4a-ca-2025` math), present a **single** plain-English California residency question (`ca.residency.status`) and automatically keep legacy `ca.residency` synchronized (or hide `ca.residency` from the UI while syncing its value on change); clean up the dual fact in `t4a-ca-2026`.
  2. 🟠 **[Disp. B]** **Raw `snake_case` enum tokens leaked in visible labels:** Both `California residency (full_year_resident, part_year_resident, nonresident)` and **`Use tax method: none, lookup_table, worksheet`** print internal enum keys right above radio buttons that already have clean human labels (`No use tax due`, `Lookup table`, `Use tax worksheet`). **Fix:** Override the use-tax label in `guided.ts` to *"California use tax (for untaxed out-of-state purchases)"*.
  3. 🟡 **[Disp. B]** `California filing status` re-asks all 5 filing statuses without noting that California normally matches your federal filing status (except Registered Domestic Partners or certain MFS exceptions). **Fix:** Add helper text or an opt-in *"Same as federal filing status"* default indicator.

### 33_state_new_york
- **Title:** State Interview: New York (IT-201 / NYC & Yonkers) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/33_state_new_york.png` and `app/test-results/uxaudit/gemini_run/shots/33_state_new_york_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1140px`, `pageErrors=0`, `consoleErrors=0`, `inputs=4`, `buttons=57`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=2`, `reviewBadge=2`, `questionLabels=10`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Clean 4-topic New York structure (`Nonresident & Part-Year`, `NYC & Yonkers Local Taxes`, `State Tax Credits`, `NY Deductions & Modifications`) and accurate `New York · Form IT-201` ledger card. Fails comprehension and progressive disclosure due to leaked `snake_case` residency tokens, terse Yonkers labels, and unconditional local/nonresident exposure.
- **Findings:**
  1. 🟠 **[Disp. B]** **Raw `snake_case` enum tokens in residency question:** `New York residency (full_year_resident, part_year_resident, nonresident)` (`crates/t4a-ny-2025/src/rules.rs:226`) leaks raw enum keys above clean radio pills (`Full-year resident`, `Part-year resident`, `Nonresident`). **Fix:** Override label in `app/src/lib/engine/guided.ts` to *"New York State residency status for 2025"* (and update `t4a-ny-2026`).
  2. 🟡 **[Disp. B]** Terse machine-humanized Yonkers labels (`Yonkers full year resident`, `Yonkers living quarters`) and NYC `Item E` / `Item E(1)` appear unconditionally on the main NY card alongside the `Nonresident & Part-Year Residency Details` card before residency is even chosen. **Fix:** Rewrite Yonkers labels as full questions (*"Were you a Yonkers resident for all of 2025?"*, *"Did you maintain living quarters in Yonkers in 2025?"*) and add a brief lookup hint for `3-digit school district code` (*"See NY Form IT-201 instructions school district table"*).

### 34_state_tier2_il
- **Title:** State Interview: Illinois (Tier-2 State Sample) (`1480×960`)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/34_state_tier2_il.png` and `app/test-results/uxaudit/gemini_run/shots/34_state_tier2_il_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1106px`, `pageErrors=0`, `consoleErrors=0`, `inputs=8`, `buttons=52`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=3`, `questionLabels=12`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** Good clean radio labels on `Illinois residency status` (no `snake_case` leak!). However, the fresh return immediately fires an unsupported diagnostic exposing internal `"Tier 1"` jargon before residency is selected, dumps 12 dense line-number-heavy adjustment fields onto the main card (including conditional `Illinois use tax worksheet amount` when `None ($0)` isn't even bypassed), and breaks cross-screen consistency in the breadcrumb and ledger card.
- **Findings:**
  1. 🟠 **[Disp. C, A]** **Premature unsupported diagnostic leaking internal `"Tier 1"` jargon:** Right-hand `AUDIT CHECK` shows **`Illinois Form IL-1040 Tier 1 supports full-year residents only; Schedule NR part-...`** before the taxpayer has selected any residency status! Ordinary filers have no idea what *"Tier 1"* means. **Fix:** Rephrase user-facing diagnostics (in `crates/t4a-session` presentation / `t4a-states-2026`; never edit shipped `t4a-states-2025` math) to *"Select your Illinois residency status (full-year resident Form IL-1040 supported; part-year/nonresident Schedule NR is not supported)."*
  2. 🟠 **[Disp. B]** **12 dense, jargon-heavy Illinois adjustments dumped on the main card without gating:** `Illinois use tax worksheet amount` appears unconditionally even before selecting `Exact Use Tax (UT) Worksheet amount`, alongside niche questions packed with IRS/IL line numbers (`Government retirement or Sec. 457 deferred compensation included in 1040 Line 1z`, `Non-qualified retirement plan amounts on 1040 Line 4b/5b ineligible for IL Line 5`, `Portion of 1099-INT Box 3 not exempt from Illinois tax`, `Illinois income tax overpayment included in federal Schedule 1 Line 1`). **Fix:** Keep core residency, estimated payments, and use-tax method on the main card; gate `Illinois use tax worksheet amount` behind selecting `Exact Use Tax (UT) Worksheet amount`; and move the 5 niche subtraction/addition adjustments into an optional `Illinois Income Adjustments` topic card (matching CA/NY).
  3. 🟡 **[Disp. A]** **Cross-screen naming mismatches:** Top breadcrumb reads **`Guided Interview > IL`** (2-letter code) instead of `Illinois` (unlike `California`/`New York`), `LIVE RETURN LEDGER` reads **`Illinois`** without `· Form IL-1040` (unlike `California · Form 540` and `New York · Form IT-201`), and the `State Tax Credits` card repeats generic CA/NY copy (*"Other-state tax credits (OSTC), Earned Income Credit, child, and dependent care credits"*) even though it contains only `1` Illinois question. **Fix:** Resolve full state name in `TopBar.svelte` breadcrumb, include form name in `InspectorPane.svelte` ledger cards, and tailor state topic card descriptions to the questions inside.

### 35_mobile_welcome
- **Title:** Mobile (`390×844`): Welcome Screen
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/35_mobile_welcome.png` and `app/test-results/uxaudit/gemini_run/shots/35_mobile_welcome_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1296px`, `pageErrors=0`, `consoleErrors=0`, `inputs=57`, `buttons=14` (`disabled=6`), `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=0`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean single-column responsive stack with comfortable tap targets, zero horizontal overflow, and readable typography. *(Note: the bottom tab bar appearing mid-page in `35_mobile_welcome_full.png` is a standard Playwright `fullPage: true` artifact over `position: fixed`, not a live scroll defect.)* Inherits desktop Welcome copy issues plus minor mobile chrome noise before a return is started.
- **Findings:**
  1. 🟠 **[Disp. A]** Inherits stale *"Official IRS and California forms"* subtitle and `California Form 540 (Full-year resident)` label from `01_welcome_ty2025`.
  2. 🟡 **[Disp. A, D]** Before starting a return, the mobile header displays `US Refund: $0.00`, an active `Sections` drawer button, and a disabled 5-tab bottom bar (`Interview`, `Documents`, `Forms`, `Review`, `Export`), consuming ~180px of precious `390×844` vertical screen space and pushing `Start 2025 Return →` down to the bottom edge. Also `Search states or territories (e.g. TX, California)..` clips its final ellipsis dot. **Fix:** Hide the refund pill and disabled bottom navigation bar while on the Welcome screen (`!appState.hasReturn`), and shorten placeholder to `Search states (e.g. TX, California)...`.

### 36_mobile_personal_step2
- **Title:** Mobile (`390×844`): Personal Wizard Step 2 (Married)
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/36_mobile_personal_step2.png` and `app/test-results/uxaudit/gemini_run/shots/36_mobile_personal_step2_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1500px`, `pageErrors=0`, `consoleErrors=0`, `inputs=5`, `buttons=35`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`, `questionLabels=10`
- **Verdict:** **Pass**
- **6-Pass Evaluation:** Very solid mobile ergonomics! Single-column form fields, large tappable radio pills, clear 2×2 step tabs (`1. About You`, `2. Life Events`, `3. Family & Dependents`, `4. Filing Status`), properly gated deceased checkbox, crisp `← Previous Step` / `Continue to 3. Family & Dependents →` footer buttons, and clean mobile `Sections` drawer (`spot_mobile_drawer.png`).
- **Findings:**
  1. 🟡 **[Disp. D]** Mobile top bar wraps into **3 stacked rows** (`Sections` + `Guided Interview > Personal & Family`, then `Undo` + `Search` on row 2, then `US Refund` + `CA Refund` pills on row 3), consuming ~155px above the scroll area on an `844px` phone viewport. **Fix:** Keep `Undo` and `Search` icon buttons on row 1 right-aligned (truncating breadcrumb to `Personal & Family` on `<= 480px`) to reclaim ~48px of vertical reading space.

### 37_mobile_income_hub
- **Title:** Mobile (`390×844`): Wages & Income Hub
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/37_mobile_income_hub.png` and `app/test-results/uxaudit/gemini_run/shots/37_mobile_income_hub_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1714px`, `pageErrors=0`, `consoleErrors=0`, `inputs=0`, `buttons=28`, `clipped=0`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `reviewBadge=4`
- **Verdict:** **Warn**
- **6-Pass Evaluation:** Clean single-column vertical stacking of document cards (unlike desktop `10_income_hub`, `+ Add` does NOT wrap awkwardly on `1099-G`!) and topic cards, with clear footer buttons (`← Back to Personal & Family` / `Continue to Deductions & Credits →`). Inherits the false Schedule E `Entered (8 of 19 answered)` card bug and 3-row mobile top bar.
- **Findings:**
  1. 🟠 **[Disp. B]** Inherits the false `Rental Properties & Royalties (Schedule E)` **`Entered` (`8 of 19 answered`, `Review →`)** state with 0 rental properties from `10_income_hub` / `12_income_topic_rental_k1`.
  2. 🟡 **[Disp. D]** Inherits the 3-row mobile top bar height (~155px) from `36_mobile_personal_step2`.

### 38_mobile_review
- **Title:** Mobile (`390×844`): Review & Audit
- **Screenshot Inspected:** `app/test-results/uxaudit/gemini_run/shots/38_mobile_review.png` and `app/test-results/uxaudit/gemini_run/shots/38_mobile_review_full.png`
- **DOM Probe Metrics:** `overflow=0px`, `scrollH=1436px`, `pageErrors=0`, `consoleErrors=0`, `inputs=1`, `buttons=20` (`disabled=2`), `clipped=5`, `overlapping=0`, `dupLabels=0`, `rawLeaks=0`, `diagnostics=4`, `reviewBadge=4`
- **Verdict:** **Fail**
- **6-Pass Evaluation:** **Severe mobile right-edge clipping blocker:** Both the DOM probe (`clippedElements(5)`) and visual inspection of `38_mobile_review.png` / `_full.png` show the entire Review content pushing past the right edge of the `390px` viewport — slicing off the right side of the `UNSUPPORTED SCOPE` and `TOTAL ITEMS` KPI cards, clipping all four `Jump to Fix →` buttons past `390px` (`right: 395px`), and crushing the primary CTA `Proceed to Export PDF →` into **`Proceed to Ex`** (`scrollWidth: 168px` inside `clientWidth: 99px`)!
- **Findings:**
  1. 🔴 **[Disp. D]** **Mobile `390px` right-edge clipping across KPI strip, all 4 diagnostic cards, and primary Export CTA (`Proceed to Ex`):** In `app/src/lib/views/ReviewView.svelte:478-489, 622-655`, `.diag-card` and `.ready-card` use horizontal `display: flex; justify-content: space-between;` with no `@media (max-width: 720px)` column stacking, `.diag-main` lacks `min-width: 0`, and `.btn-jump` (`white-space: nowrap`) + `.id-tag` (`ca.health_coverage.full_year`) force the container wider than `390px`, clipping `Jump to Fix →` (`left: 285, right: 395, vw: 390`) and chopping `Proceed to Export PDF →` to `Proceed to Ex` (`168px` in `99px`). **Fix:** Add `@media (max-width: 720px)` rules in `ReviewView.svelte` to stack `.diag-card`, `.ready-card`, and `.yoy-path-row` vertically (`flex-direction: column; align-items: stretch;`), add `min-width: 0; overflow-wrap: anywhere;` on `.diag-main` and `.id-tag`, reduce `.review-layout` horizontal padding to `var(--space-3)`, and make `.btn-jump` and `.btn-export-cta` `width: 100%;` on narrow viewports.
  2. 🟠 **[Disp. A]** Inherits raw `Affected identifiers:` fact ID pills and hardcoded California copy in `Ready to produce paper filing package?` from `28_review_populated` / `29_review_blank`.

---

## 4. Pass 6 — Cross-Screen Consistency Summary

Comparing all 37 screens side-by-side (`Welcome`, `Personal`, `Income`, `Deductions`, `Other`, `State`, `Documents`, `Forms`, `Review`, `Export`, `TY2025` vs `TY2026`, `Desktop` vs `Mobile`) revealed six systemic inconsistencies that should be solved via shared helpers rather than screen-by-screen patches:

1. **Four Different Currency Formats Across the App:**
   - Live Return Ledger / Refund Meter: `$93,250.00` (proper commas + single `$`).
   - Deductions Hub comparison strip (`14`–`17`) & Documents sidebar card (`23`): `$31500.00`, `$4100.00`, `$92000.00` (missing commas).
   - Pre-filled `MoneyInput` fields (`12_income_topic_rental_k1`): **`$ $0.00`** (double `$` prefix from `.currency-prefix` + `formatMoney`).
   - Forms View integer counts (`27_forms_ca540`): **`$2.00`** for 2 personal exemptions (`formatMoney` applied to counts).
   - **Shared Fix:** Route all currency displays through one `formatMoney()` helper, strip `$` inside `MoneyInput.svelte`'s `<input>` value (since `.currency-prefix` renders `$`), and format count fields as integers.
2. **Stale California-Only Copy Across Multi-State Screens:**
   - `WelcomeView.svelte` (*"Official IRS and California forms"*), `ReviewView.svelte` (*"IRS 1040 and California 540 PDFs"*), `CommandPalette.svelte` (*"Browse Form 1040 & CA 540"* + static `New York State Return` on CA-only returns), and `ExportView.svelte` (hardcoded `Form 1040 (2025)` + `California Form 540 (2025)` + `FTB 3582` payment voucher).
   - **Shared Fix:** Derive jurisdiction names, form titles, and mailing instructions dynamically from `appState.summary.jurisdictions` and `Session` metadata.
3. **Inconsistent Jurisdiction & Form Breadcrumbs / Headers:**
   - Top bar shows `Guided Interview > California` (`32`), `Guided Interview > New York` (`33`), **`Guided Interview > IL`** (`34`), **`Computed Forms > us.f1040`** (`25`), and **`Computed Forms > ca.f540`** (`27`).
   - Ledger cards show `California · Form 540` and `New York · Form IT-201`, but plain `Illinois` (no form name).
   - **Shared Fix:** Use a shared jurisdiction display-name + primary-form-name map across `TopBar.svelte`, `InspectorPane.svelte`, `FormsView.svelte`, and `CommandPalette.svelte`.
4. **Inconsistent File Picker Patterns & Windows-Only Placeholder Paths:**
   - Native unstyled `<input type="file">` (`Choose Files No file chosen`) in `DocumentsView` AI Intake and `ExportView` Form 1040-X vs. styled text input + `Browse...` in `WelcomeView`, `DocumentsView` CSV/PDF importers, and `ReviewView` YoY vs. **no `Browse...` button at all** on `ExportView` `Save Package To` and `Save Form 1040-X PDF To` (prefilled with `C:\Users\AlexParker\...`).
   - **Shared Fix:** Build a single reusable `FilePathField.svelte` component (styled path/picker, OS-neutral placeholders, Tauri native open/save dialog + browser fallback).
5. **Inconsistent Progressive Disclosure Between Newer and Older Topics:**
   - Personal Steps 1–2–4 (`03`–`06`, `08`–`09`) and Business (`11`) have exemplary gating, whereas Family (`07`), Schedule E (`12`), Schedule A (`15`), Education (`16`), HSA (`17`), Payments (`19`), Foreign Tax (`20`), CA (`32`), NY (`33`), and IL (`34`) still expose raw engine-generated labels, dummy/computed facts, or 12–38 ungated fields.
6. **Stale Right-Hand Inspector Context Across Navigation:**
   - Opening `Why?` in `Forms View` (`26`) leaves that Form 1040 line pinned in the right-hand inspector even after switching to `CA Form 540` (`27`), `Review & Audit` (`28`), and `Export PDF` (`30`), hiding `LIVE RETURN LEDGER` and `AUDIT CHECK`.

---

## 5. Prioritized Action Plan (Top Fixes Ranked by Severity & Taxpayer Impact)

> All fixes below respect `AGENTS.md`: **zero edits to immutable shipped TY2025 math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`)**. Apply TY2025 presentation/input-kind/label/gating overrides in `app/src/lib/` or `crates/t4a-session`, and mirror structural catalog improvements into `t4a-*-2026`.

| Priority | ID | Severity | Disp. | Screens | Root Cause & Concrete Fix |
| :---: | :---: | :---: | :---: | --- | --- |
| **1** | `F-01` | 🔴 | `D` | `21`, `spot_dark_advanced` | **Fix transparent `AdvancedFieldsDrawer`:** Replace nonexistent `background: var(--bg-app);` in `app/src/lib/components/AdvancedFieldsDrawer.svelte:113` with `background: var(--bg-surface); box-shadow: var(--shadow-lg);`. Add light & dark computed-background regression guard. |
| **2** | `F-02` | 🔴 | `A, B, C` | `19` | **Fix Form 2210 boolean safe-harbor inputs rendered as `$ 0.00`:** Override `us.prior.no_tax_liability_2024` and `us.prior.return_filed_12_months` to `kind: 'bool'` with plain-English labels in `guided.ts` / `t4a-session` (and `t4a-fed-2026`); remove/hide `Prior tax 2025` on TY2025 and add 2025 estimated/extension payment fields. |
| **3** | `F-03` | 🔴 | `A, C` | `31` | **Implement real TY2026 Draft Export Gate in `ExportView.svelte`:** Show a prominent top-of-page TY2026 Early Preview locked banner, disable `Generate Filing Package (PDF)`, `Download / Share PDF Package`, and `Export Form 1040-X PDF` when `taxYear >= 2026`, and dynamically interpolate `taxYear` into form labels, blanks, and default filenames. |
| **4** | `F-04` | 🔴 | `A, C` | `30`, `31` | **Replace hardcoded static Export forms, refund `FTB 3582` instructions, and `AlexParker` paths:** Populate `Included Official Forms` & `Paper Mailing Instructions` from `Session` (never show `FTB 3582` payment voucher or check instructions when refund `>= $0`), replace `C:\Users\AlexParker\Documents\...` with OS-appropriate defaults + native Save-As `Browse...` button, fix `C:\\path\\to\\original_return.t4a`, and add an unresolved-diagnostics pre-export warning banner. |
| **5** | `F-05` | 🔴 | `D, A, C` | `25`, `26`, `27` | **Fix `FormsView` column-1 text collision, line ordering, and count formatting:** Constrain `.col-id` / `.line-id-tag` (`min-width: 0; overflow: hidden; text-overflow: ellipsis;` or compact `Line 1a` tags) in `FormsView.svelte:249-288`; sort lines in natural official IRS/FTB line order; collapse internal `ws.*` / `agi_before_passive_loss` / empty `dependent.*` rows; render `.count` lines as integers instead of `$2.00`; map raw CA `ca.f540.l*` / `is_blind` / `is_senior` descriptions; and clear `explainedLine` on form/tab change. |
| **6** | `F-06` | 🔴 | `A, B, C` | `32` | **Unify contradictory California residency questions:** Hide legacy `ca.residency` (*Part-year/Nonresident (not supported)*) in the UI, keep a single plain-English residency control backed by `ca.residency.status` (syncing legacy `ca.residency` automatically), and remove `snake_case` from CA & NY residency and CA use-tax labels (`32`, `33`). |
| **7** | `F-07` | 🔴 | `D` | `38` | **Fix mobile `ReviewView` right-edge clipping (`390px`):** Stack `.diag-card`, `.ready-card`, and `.yoy-path-row` vertically under `@media (max-width: 720px)` in `ReviewView.svelte`, add `min-width: 0; overflow-wrap: anywhere;` on `.diag-main`/`.id-tag`, and make `.btn-jump` & `.btn-export-cta` full-width so `Proceed to Export PDF →` is never chopped to `Proceed to Ex`. |
| **8** | `F-08` | 🟠 | `A, B` | `03`, `10`, `12`, `37` | **Fix `MoneyInput` `$ $0.00` double prefix & hide computed Schedule E summary lines:** Strip `$` from `displayValue` in `MoneyInput.svelte:34` (since `.currency-prefix` renders `$`); exclude derived `us.sche.l23a`–`l26`, `l41` from editable interview inputs in `guided.ts` (simultaneously fixing phantom `8 of 138` blank progress and false `Rental Properties: Entered (8 of 19)` badge); gate Form 4562 Property A fields behind `>= 1` rental property; hide K-1 subtitle on TY2025. |
| **9** | `F-09` | 🟠 | `B, A` | `13`, `15`, `16`, `17`, `20` | **Clean up Income/Deductions/Other topic labels, duplicates, and missing fields:** Fix `16` duplicate Educator labels + put Yes/No gate before `$` input; hide dummy `us.scha.mortgage.no_interest` & `no_points` in `15` and humanize all 8 Schedule A labels; replace `schd_l7..l21` & `Capital k1 *` in `13` (and strip `"Repeat *"` tooltip boilerplate); add missing HDHP coverage & distribution fields to `17` (Taxpayer before Spouse); humanize & gate the 8 Foreign Tax Credit booleans in `20`. |
| **10** | `F-10` | 🟠 | `A, B` | `07` | **Tame 38-question Household Person wall (`2,869px`):** Convert 18-option `Relationship to you` radio stack to a `<select>` dropdown or compact grid; fix raw 0-indexed `Person 0 ...` labels; collapse 20+ rare tiebreaker/custody/Form 8332/2120 questions behind a *"Special custody or shared-claim rules"* toggle. |
| **11** | `F-11` | 🟠 | `A, B, C` | `01`, `02`, `22`, `23`, `28`, `29`, `34` | **Eliminate remaining jargon & cross-screen leaks:** Replace `StagedIntake JSON` developer placeholder (`23`); hide raw `Affected identifiers:` behind a technical toggle (`28`/`29`); remove `"Tier 1"` jargon and premature IL unsupported error (`34`); update Welcome subtitle (`01`) and TY2026 dropdown label (`02`); filter `CommandPalette` states by active jurisdictions (`22`); unify `TopBar` breadcrumbs (`IL` -> `Illinois`, `us.f1040` -> `Form 1040`), `formatMoney` commas (`14`, `23`), and mobile header density (`35`, `36`). |
