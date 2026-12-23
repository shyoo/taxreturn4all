# taxreturn4all — Independent Full-App UX, Anti-AI-Slop & WCAG 2.2 AA Audit

- **Date:** 2026-12-20
- **Branch / Commit:** `warmstart/t1546-run-an-independent-ruthless-full-app-ux` @ `15f00b16a` (`15f00b16afa5fa3a21643833da261d502df44be6`)
- **Auditor / Model:** Independent UX & Design-Craft Audit (Gemini)
- **Scope:** `all` (desktop views, 5 novice-taxpayer personas, dark mode, mobile `390×844`)
- **Sweep Command:** `node app/scripts/uxaudit_sweep.mjs --scope all --out app/test-results/uxaudit/audit_gemini --build`
- **Screens Inspected:** `50` screens (`68` PNG files total: `50` viewport + `18` `_full.png` full-page captures; **100% directly pixel-inspected**)
- **Runtime Hygiene:** `0` pageErrors · `0` consoleErrors · `0` horizontal overflow · `0` clipped elements · `0` overlapping interactive controls · `0` demo-data badge leaks
- **Automated `axe-core` WCAG 2.2 AA Totals (across 50 screens):** `159` violation instances (**`57` critical**, **`102` serious**, `0` moderate, `0` minor) spanning 8 unique rules:
  - **Critical:** `aria-required-parent` (46 screens / 276 nodes), `aria-required-children` (7 screens / 7 nodes), `label` (2 screens / 4 nodes), `select-name` (2 screens / 2 nodes)
  - **Serious:** `color-contrast` (49 screens / 1,570 nodes), `label-content-name-mismatch` (49 screens / 189 nodes), `target-size` (3 screens / 145 nodes), `aria-input-field-name` (1 screen / 1 node)
- **Auto-Flags (`4` screens):**
  - `22_command_palette`: `🟠 rawFactIdLeaks(us.schf.l34)`
  - `30_export_ty2025_and_1040x`: `🟠 stretchedButtons(2: Compute Form 1040-X Diff@878px, Export Form 1040-X PDF@878px)`
  - `31_export_ty2026_gated`: `🟠 stretchedButtons(2: Compute Form 1040-X Diff@878px, PDF Export Locked (TY2026)@878px)`
  - `p4_landlord_schc_naics`: `🟠 stretchedButtons(10: NAICS result row buttons@678px)`
- **Non-Axe Advisory `uxSignals` (`4` screens):** `placeholderOnlyInputs(1)` on `p1_single_w2_editor`, `p3_investor_1099b`, `p5_retiree_1099r_rollover`, `d2_dark_documents_w2`

> **Methodology Note:** Every finding below is strictly observational and grounded in the actual rendered pixels at commit `15f00b16a` (plus targeted read-only source verification of root causes). No application, Rust, CSS, or test files were modified during this audit. Unique defects are assigned canonical IDs (`F-01`–`F-59`); repeated chrome/component occurrences cross-reference the canonical ID so severity counts reflect distinct root issues rather than 46× double-counting.

---

## Overall Scorecard

| Track | Score | Weight | Notes |
| --- | :---: | :---: | --- |
| **Track 1 — Automated Mechanical, Layout & WCAG 2.2 AA** | **10** | `20` | Clean runtime (0 errors/overflow/clipping), severely dragged down by 57 critical & 102 serious `axe-core` failures (1,570 low-contrast light-mode nodes, missing `tablist`/`columnheader`/labels). |
| **Track 2 — Design-Director Anti-AI-Slop Visual Craft** | **17** | `25` | Strong warm-stone desktop identity, dark mode, modals, and mobile nav — undercut by `FormsView` `COMPUTED` badge soup, Step 4 duplicate picker, orphan card grids, full-width `878px` Export buttons, and misaligned 2-column question rows. |
| **Track 3 — Average-Human Cognitive Walkthrough & Forms** | **24** | `40` | Strong novice copy in key places (Dependents callout, Schedule E `(i)` popover, NAICS, Depreciation modal), severely damaged by mislabeled CA Form 540 refund lines (`l97`/`l99`), joint `1099-DIV` flagged unsupported, raw fact ID leaks, silent `$2,300` stock-gain omission, mystery `$4,100` itemized total, and un-gated/contradictory form states. |
| **Track 4 — Cross-Screen Consistency & Systemic Craft** | **10** | `15` | Cohesive 3-pane shell and `← Back` discipline, undermined by shared-primitive defects (`Sidebar.svelte`, `tokens.css`, `QuestionRenderer.svelte`, `guided.ts`), mixed date formats, inconsistent radio card widths, and diagnostic vocabulary drift. |
| **Raw Total** | **61** | **`100`** | |
| **Hard Caps Triggered** | **Active** | — | **`🔴 P0` present → C (`≤ 79`)** · **`≥ 3` `🟠 P1` present → B- (`≤ 82`)** · **`critical` axe violations → B- (`≤ 82`)** |
| **Final Score / Grade** | **61 / 100** | **D** | Raw score sits below all hard caps (`60–69` = **D**). Fixing the top 6 systemic root causes will plausibly jump this app into the **B+ / A-** band. |

### Unique Finding Severity Counts

| Severity | Count | Canonical IDs |
| --- | :---: | --- |
| `🔴 P0 blocker` | **2** | `F-01`, `F-02` |
| `🟠 P1 broken/misleading` | **25** | `F-03`–`F-18`, `F-45`–`F-49`, `F-51`, `F-52`, `F-55`, `F-58` |
| `🟡 P2 confusing/cluttered` | **24** | `F-19`–`F-37`, `F-50`, `F-53`, `F-54`, `F-56`, `F-57` |
| `🔵 P3 polish` | **8** | `F-38`–`F-44`, `F-59` |
| **Total Unique Findings** | **59** | |

---

## Screen-by-Screen Findings

> Dispositions follow `docs/UX_AUDIT_PROFILE.md` §4: `A` Svelte components/views · `B` `guided.ts`/`boxHelp.ts`/`boxLabels.ts` · `C` Rust session/agent/model/TY2026 (**never** immutable TY2025 math crates `t4a-*-2025`) · `D` CSS/tokens/dark-mode/responsive/WCAG · `E` owner product/tax decision.

### 01_welcome_ty2025
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/01_welcome_ty2025.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`57` · buttons=`19` (disabled=`8`) · clipped=`0` · overlap=`0` · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6 nodes), `ser=3` (`color-contrast` 6, `label-content-name-mismatch` 2, `target-size` 52)
- **Verdict:** **Warn** — Warm, calm, trustworthy first impression with zero purple AI-slop gradients; crisp two-column onboarding. However, the right card duplicates file-opening actions, shows phantom version history on a fresh launch, and triggers critical/serious WCAG failures across the shared shell and jurisdiction list.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-03`:** **`Sidebar.svelte` `role="tab"` missing `role="tablist"` parent (46/50 screens, 276 nodes).** `axe` reports `aria-required-parent` (`critical`) on `.nav-tab[role="tab"]` inside `.nav-group > .nav-row` (`app/src/lib/components/Sidebar.svelte:253`). Screen readers announce broken tab roles. *Fix:* Use semantic `<nav>` + `<button aria-current="page">` (recommended for primary sidebar navigation) or wrap tabs directly inside `role="tablist"`.
  2. **`🟠 P1` · `T1` · `D` — `F-04`:** **Light-mode `color-contrast` failures across shared chrome & muted labels (49/50 screens, 1,570 nodes).** `axe` flags `.brand-year`, `.autosave-indicator`, `.app-version`, `.hero-badge` (light blue on pale blue pill), `.sidebar-section-label`, `.sec-label`, and `.btn-primary` text/surface pairs below WCAG AA 4.5:1. *Fix:* Darken muted text, pill foreground, and light-mode primary/badge tokens in `app/src/lib/styles/tokens.css`.
  3. **`🟠 P1` · `T1` · `D` — `F-05`:** **`label-content-name-mismatch` on chrome controls (49/50 screens, 189 nodes).** `aria-label` values on `.brand-btn` and `.palette-btn` (plus `.fed`/`.ca`/`.ny`/`.il` refund pills and Review button once a return opens) omit visible text, breaking voice-control users. *Fix:* Include visible text verbatim in `aria-label` or remove redundant `aria-label`.
  4. **`🟠 P1` · `T1` · `D` — `F-06`:** **Jurisdiction checkboxes fail WCAG 2.2 `target-size` (3 screens, 145 nodes).** All 52 state/territory checkboxes (`#jur-al`, `#jur-ak`, `#jur-az`, …) render smaller than `24×24px` without sufficient spacing. *Fix:* Make the entire row `<label>` clickable with `min-height: 36px` and generous hit area.
  5. **`🟡 P2` · `T3` · `A` — `F-19`:** **Redundant file-open controls and fresh-launch history noise.** `Open Saved Return` shows `File Path` + `Browse...`, `Open Return File` (full card width), *and* `Choose .t4a from device` (full card width) — novices cannot tell `Browse...` vs `Choose .t4a from device` apart. Below them, `"5 saved versions in history"` appears on a fresh launch before any return is open. *Fix:* Consolidate to a single clear `"Choose .t4a file…"` picker (plus collapsible path input for desktop power users) and hide version history when no return is open.
  6. **`🔵 P3` · `T2` · `D` — `F-38`:** **State scroll container clips `"Delaware Form PIT-RES"` with no scroll hint.** Add a subtle bottom fade gradient or visible scrollbar indicator so users realize 40+ more states lie below.

### 02_welcome_ty2026
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/02_welcome_ty2026.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`46` · buttons=`19` (disabled=`8`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=3` (`color-contrast` 6, `label-content-name-mismatch` 2, `target-size` 41)
- **Verdict:** **Warn** — The inline `"TY2026 Draft Preview"` notice directly under the Tax Year dropdown is clear, calm, and honest about PDF export unlocking later. Inherits `F-03`, `F-04`, `F-05`, `F-06`, `F-19`, and `F-38` from `01_welcome_ty2025` (with `"Florida (No state income tax)"` clipped at the scroll edge).
- **Findings:** No unique screen-level findings beyond `01_welcome_ty2025`.

### 03_personal_step1_about_you
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/03_personal_step1_about_you.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`45` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Clean, calm, easy-to-scan form layout with helpful `(i)` icons close to labels. However, novices immediately face intimidating `"0 of 121 guided questions answered"` copy, premature `$0.00` green refund pills before entering any income, and a truncated sidebar label.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-20`:** **Intimidating dynamic question counter (`0 of 121 guided questions answered`) and premature `$0.00` refund meter.** Seeing `"121"` on Step 1 (which later jumps to `132`, `135`, `142` as branches open) feels exhausting to a first-time filer. Showing green `US Refund: $0.00` / `CA Refund: $0.00` pills before any income is entered is also misleading noise. *Fix:* Show section-level step progress (`Step 1 of 5 · Personal & Family`) instead of raw conditional fact counts, and display `—` / `"Enter income to estimate"` until the first income document or amount exists.
  2. **`🟡 P2` · `T3` · `A` — `F-21`:** **`State (2-letter code)` uses a free-text input instead of a searchable dropdown.** Invites typos (`"Cal"`, `"Cali"`). *Fix:* Replace with a 50-state/DC/territory `<select>` or datalist combobox.
  3. **`🔵 P3` · `T2` · `D` — `F-39`:** **Sidebar label truncates `"Other Taxes & Payme..."` on all open-return desktop views.** *Fix:* Shorten label to `"Other Taxes"` or widen sidebar slightly (`248px → 260px`) / adjust font padding.
  - *Also inherits:* `F-03`, `F-04` (incl. pale-green `.fed`/`.ca` refund pills), `F-05`.

### 04_personal_step2_single
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/04_personal_step2_single.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`41` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Deceased-filer opt-in card is thoughtful progressive disclosure. However, the 2-option marital status picker stretches across the entire card width (~850px), and the wrapping question detaches its `(i)` icon far to the right edge.
- **Findings:**
  1. **`🟠 P1` · `T2` · `D` — `F-07`:** **Systemic `QuestionRenderer` misaligned 2-column row tops & detached floating `(i)` icons.** On `"Did you pay more than half the cost of keeping up your home in 2025?"`, the `(i)` button floats ~120px away from `"2025?"` at the right edge of its grid track. The same component also causes misaligned input/radio tops wherever adjacent labels wrap to different line counts (seen sharply in `05`, `07`, `15`, `16`, `17`, `19`, `p4`). *Fix:* Render `(i)` inline immediately after the label text (never `justify-content: space-between`), and align label slots/controls on a consistent grid baseline (`align-self: end` on the input wrapper or CSS subgrid).
  2. **`🟡 P2` · `T2` · `A` — `F-22`:** **Short 2–5 option radio questions stretch to full ~850px stacked bars.** `"Married"` and `"Unmarried or legally separated"` consume full container width unnecessarily (recurs on `07`, `08`, `09`, `32`, `34`, `p2`). *Fix:* Use compact inline horizontal pill groups for 2–4 short options and constrained `max-width: 440px` stacked cards (or native `<select>` for 5+ options).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 05_personal_step2_married
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/05_personal_step2_married.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`5` · buttons=`54` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Selecting `Married` smoothly reveals spouse fields and keeps the deceased opt-in cleanly tucked away. However, side-by-side Yes/No rows sit at mismatched vertical heights and total question count silently jumped from `121` to `132`.
- **Findings:**
  - *Inherits:* `F-03`, `F-04`, `F-05`, `F-07` (`Did your spouse live…` 1-line vs `Did you pay more than half…` 2-line misaligns Yes/No pills; detached `(i)` icons), `F-20` (`1 of 132`), `F-22` (full-width `Married`/`Unmarried`), `F-39`.

### 06_personal_step2_married_deceased
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/06_personal_step2_married_deceased.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`7` · buttons=`56` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Progressive disclosure for bereavement dates (`Spouse's date of death` and `Taxpayer's date of death`) works gently and empathetically with clear `MM/DD/YYYY` placeholders.
- **Findings:**
  - *Inherits:* `F-03`, `F-04`, `F-05`, `F-07`, `F-20`, `F-22`, `F-39`.

### 07_personal_step3_family
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/07_personal_step3_family.png`, `app/test-results/uxaudit/audit_gemini/shots/07_personal_step3_family_full.png`
- **Metrics:** `1480×960` (`scrollH=1587px`) · overflow=`0px` · inputs=`9` · buttons=`99` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Strong tab pattern (`Dependent 1` + `[+]`, `Remove` anchored inside panel), great plain-English `"Who to add / Do not add yourself or your spouse"` box with an example, and clean collapsed `<details>` for 20 optional special dependent questions. However, the 18-card Relationship grid and 5 full-width Citizenship bars bloat vertical height dramatically.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `F-23`:** **18-option `Relationship to you` radio-card grid + 5 stacked `Citizenship` bars bloat the screen.** `"Other household member"` wraps to 2 lines making row 4 uneven, and 18 bordered pills force heavy visual scanning compared to a single clean `<select>` (saving ~200px). *Fix:* Replace `Relationship to you` with a grouped `<select>` and tighten `Citizenship or residency status` to a compact `<select>` or constrained `max-width` radio list.
  2. **`🟡 P2` · `T3` · `B` — `F-24`:** **Adjacent support questions lack inline plain-English distinction.** `"Did they pay more than half of their own support?"` and `"Did you pay more than half of their total support?"` look nearly identical without a brief inline parenthetical distinguishing Qualifying Child vs Qualifying Relative.
  3. **`🟡 P2` · `T2` · `D` — `F-25`:** **Placeholder `$0.00` money inputs look pre-filled/disabled across forms.** Across `07`, `12`, `15`, `16`, `17`, `19`, `33`, `34`, `p1`–`p5`, gray `$0.00` placeholder text mimics a disabled `0` value — risky on mandatory fields like NY use tax (`33`). *Fix:* Use blank placeholder or muted `$` prefix + subtle hint `"Leave blank if $0"`.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-07` (detached `(i)` on `SSN valid for Earned Income Credit…`, `Was this person's main home…`), `F-20`, `F-22`, `F-39`.

### 08_personal_step4_mfj
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/08_personal_step4_mfj.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`44` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — The single most duplicated control on the entire app: users see *two* complete 5-option filing status pickers stacked on top of each other.
- **Findings:**
  1. **`🟠 P1` · `T2` · `A` — `F-08`:** **Duplicate filing-status picker (5 recommendation cards + 5 stacked radio buttons underneath).** `PersonalWizard.svelte:163-185` renders 5 interactive recommendation cards (`Married Filing Jointly`, `Qualifying Surviving Spouse`, `Head of Household`, `Single`, `Married Filing Separately`) in a `4+1` orphan grid, *and immediately below* renders `QuestionRenderer`'s second full-width 5-radio list (`Choose your 2025 filing status *`). `"Check rules"` pill on `Qualifying Surviving Spouse` also wraps awkwardly onto two lines (`Check` / `rules`). *Fix:* Delete the duplicate lower radio list — make the 5 cards themselves a single semantic `role="radiogroup"` laid out in a clean 5-up or 3+2 balanced grid with `white-space: nowrap` badges.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 09_personal_step4_mfs
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/09_personal_step4_mfs.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`50` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — Selecting MFS thoughtfully triggers the live `"California Community Property Reminder (Married Filing Separately)"` callout (excellent domain empathy!), but inherits the severe duplicate filing-status picker (`F-08`).
- **Findings:**
  - *Inherits:* `F-03`, `F-04`, `F-05`, `F-08` (duplicate picker + orphan `4+1` grid + wrapped `"Check rules"` pill), `F-20`, `F-39`.

### 10_income_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/10_income_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`44` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 29, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Visually one of the strongest screens: emerald borders + `1 entered` pills on `W-2` and `1099-INT` give instant scan clarity, and the `"I'll choose what applies" | "Walk me through everything"` toggle respects novice pacing.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `F-26`:** **Two competing card grids + orphan bottom rows + inconsistent counters.** 8 document cards (`4×2`) sit directly above 5 topic cards (`3+2` orphan row); `SSA-1099` and `1099-G` titles wrap awkwardly next to `+ Add`; `1099-B` reads `Import →` while others say `+ Add`; `Self-Employment & Freelance (Schedule C)` omits an `"X of Y answered"` counter shown on the other 4 cards. *Fix:* Balance card titles/spacing, add consistent empty-state caption on Schedule C, and group document cards tightly as a compact quick-add row.
  2. **`🔵 P3` · `T2` · `A` — `F-40`:** **Bare `"Mark completed"` checkbox floats awkwardly above `← Back`.** Appears on `10`, `14`, `18`, `23` without clarifying *why* a user should manually check it when auto-progress exists. *Fix:* Place subtly in the header bar or clarify `"Mark section reviewed"`.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 11_income_topic_business
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/11_income_topic_business.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`30` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Pass** — Crisp, calm empty state with top-anchored `← Back to topics`, helpful joint-return `Business owner` callout, and clear `+ Add business` button.
- **Findings:**
  1. **`🔵 P3` · `T3` · `B` — `F-41`:** **Unexplained `"0 of 5 added"` cap.** Briefly note `"Up to 5 businesses (IRS limit per return section)"` or hide the denominator until near capacity.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 12_income_topic_rental_k1
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/12_income_topic_rental_k1.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`37` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Clean empty state visually, but novices face an ambiguous choice between adding a rental property and typing a summary number into Line 41.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-27`:** **Ambiguous raw `Line 41` override next to empty property list + raw `"Schedule E Question A"` jargon.** A landlord seeing `No rental property added. [+ Add rental property]` directly above `Schedule E net rental, royalty, partnership, or estate income (Line 41)` cannot tell whether Line 41 gets overwritten by adding a property or is a separate K-1/override entry. *Fix:* Tuck manual `Line 41` under a collapsible `"Advanced: K-1 or direct Line 41 total override"` disclosure and rewrite `"Schedule E Question A"` in plain English first (form code in parentheses).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-25`, `F-39`.

### 13_income_topic_investments
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/13_income_topic_investments.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`31` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Very strong numbered 3-step hierarchy, plain-English radio labels (`"Yes — I sold, swapped, or earned crypto"`), and concrete example link (`earned $435.13`). Dragged down by a raw IRS source-code leak and an unstyled bottom disclosure trigger.
- **Findings:**
  1. **`🟠 P1` · `T3` · `B` — `F-09`:** **Raw internal citation ID `(irs.i1040sd.2025 p. 10)` leaks into user-facing copy.** Under Question 3 (capital loss carryover), the prose prints the internal TOML source ID verbatim instead of `"IRS Schedule D instructions, p. 10"`. (Also visible in `p3_investor_crypto_modal`.) *Fix:* Humanize source IDs in user-visible guidance; reserve internal source keys for citation metadata/`Why?` drawer.
  2. **`🔵 P3` · `T2` · `A` — `F-42`:** **Bottom `"Specialized & Pass-Through Capital Items…"` lacks a disclosure chevron/affordance.** Reads like static footer text instead of an expandable section. *Fix:* Add a clear `▸` toggle or `<summary>` styling.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 14_deductions_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/14_deductions_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`40` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Top `Standard ($31,500.00)` vs `Itemized ($4,100.00)` vs `Applied ($31,500.00)` strip is genuinely awesome for human understanding, though showing `$4,100.00` without explanation triggers novice confusion, and the 10-card `3×4` grid leaves two empty orphan slots.
- **Findings:**
  1. **`🟠 P1` · `T3` · `A` — `F-10`:** **Mystery `$4,100.00` `ITEMIZED DEDUCTIONS (SCHEDULE A)` figure with zero source attribution (and blank `$0.00` inputs on `15_deductions_topic_home`).** On a return with only W-2 (`$4,100` CA tax withheld) and 1099-INT, the user never entered any deduction yet sees `$4,100.00` itemized — and clicking into Home Mortgage & Property Taxes (`15`) still shows empty `$0.00` inputs underneath `$4,100.00`. *Fix:* Add a one-line breakdown subtitle (`"Includes $4,100.00 auto-pulled from W-2 Box 17 state tax"`) in both the hub strip and the SALT field helper.
  2. **`🟡 P2` · `T2` · `A` — `F-28`:** **10-card `3×4` grid creates an orphaned single card (`IRA Contributions & Saver's Credit`) on row 4.** *Fix:* Switch to a 2-column compact row/card layout (`5×2` = zero orphans) or split Credits vs Deductions clearly.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`, `F-40`.

### 15_deductions_topic_home
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/15_deductions_topic_home.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`7` · buttons=`40` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 27, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Nice top Standard vs Itemized strip (`"Standard deduction wins"`!) and clear `Import Form 1098 with AI / PDF` action. Undermined by misaligned 2-column input rows and the unexplained `$4,100.00` figure above blank `$0.00` SALT inputs.
- **Findings:**
  - *Inherits:* `F-03`, `F-04`, `F-05`, `F-07` (sharp vertical misalignment between `Foreign income taxes paid` vs `State and local income taxes paid`, and `Personal property taxes` vs `Real estate taxes`, plus detached `(i)` icons), `F-10` (mystery `$4,100.00` above empty `$0.00` SALT box), `F-20`, `F-25`, `F-39`.

### 16_deductions_topic_education
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/16_deductions_topic_education.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`38` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Clean compact layout, but violates progressive disclosure by showing educator dollar inputs before the user answers the gating Yes/No questions.
- **Findings:**
  1. **`🟠 P1` · `T3` · `B` — `F-11`:** **Un-gated K-12 educator expense inputs appear before answering `"Were you an eligible K-12 teacher or educator?"`** Both taxpayer and spouse `$0.00` expense boxes are visible and editable immediately alongside unanswered Yes/No radios, and sit misaligned below the radio pills. Also K-12 educator expenses (Schedule 1 adjustment) are grouped under `"Education Credits & Students (Form 8863)"` without clarifying they are separate from Form 8863. *Fix:* Gate each expense input behind `=== true` on its corresponding Yes/No toggle, and add a clear subheading `"K–12 Educator Expenses (Schedule 1)"`.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-07`, `F-20`, `F-25`, `F-39`.

### 17_deductions_topic_hsa
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/17_deductions_topic_hsa.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`30` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 21, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Very calm 2-input view, but lacks a crucial novice guardrail against double-counting payroll HSA contributions.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-29`:** **Missing W-2 Box 12 Code W double-counting reassurance.** Ordinary employees with payroll HSA contributions often re-enter their W-2 Box 12W figure in `"personal HSA contributions made outside payroll"`. *Fix:* Add a one-line inline callout right above the inputs: `"Do NOT include payroll HSA contributions (already pulled from W-2 Box 12 Code W). Enter only after-tax deposits you made directly."`
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-07` (detached `(i)` on spouse label), `F-20`, `F-25`, `F-39`.

### 18_other_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/18_other_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`32` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 20, `label-content-name-mismatch` 4)
- **Verdict:** **Pass** — Clean, quiet 2-card hub with unmistakable primary CTA (`Continue to California Return →`).
- **Findings:**
  - *Inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`, `F-40`.

### 19_other_topic_payments
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/19_other_topic_payments.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`5` · buttons=`39` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 21, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Poor cognitive grouping: mixes a future filing-day check payment, 2024 prior-year safe-harbor facts, and 2025 estimated/extension payments into one unlabeled block with misaligned rows.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-30`:** **Unstructured mixing of 3 distinct payment concepts with no subheadings.** Asking `"Amount you plan to enclose by check or money order"` *first* — right next to `"2024 Adjusted Gross Income (AGI)"` and above `"Form 1040-ES"` / `"Form 4868"` — confuses novices. *Fix:* Split into three short subsections: *1. 2025 Payments Already Made (1040-ES / 4868)*, *2. Prior-Year (2024) Safe Harbor (for penalty check)*, and *3. Check Payment Enclosed (if owing)*.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-07` (row 1 & row 3 vertical misalignment + detached `(i)`), `F-20`, `F-25`, `F-39`.

### 20_other_topic_foreign_tax
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/20_other_topic_foreign_tax.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`30` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 26, `label-content-name-mismatch` 4)
- **Verdict:** **Pass** — Gold-standard novice design: crisp summary strip (`$0.00 | $600 | $0.00`), real ETF examples (`VXUS or VTIAX`), worked example disclosure link, and unambiguous radio choices.
- **Findings:**
  1. **`🔵 P3` · `T3` · `B` — `F-43`:** **Slightly vague `"No — skip or handle separately"` option.** Clarify what to do if foreign tax exceeds `$300 / $600` (Form 1116 is currently unsupported / handled outside this flow).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### 21_advanced_search_dialog
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/21_advanced_search_dialog.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`26` · buttons=`71` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 26, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Power-user drawer is fast and well-scoped, clearly labeled `"Advanced: Search All Fields"`, but raw schema strings and a literal `*` wildcard leak directly into labels.
- **Findings:**
  1. **`🟠 P1` · `T3` · `B` — `F-12`:** **Raw schema IDs and literal `*` wildcard leak into field labels in Advanced Search.** Renders `"Tips business * other deductions"` (from `us.tips.business.*.other_deductions`), `"F8283 input deduction"` (from `us.f8283.input.deduction`), and `"Nol deduction"` without plain-English casing or humanization. *Fix:* Filter template wildcard rows (`*`) out of live editable search results (or expand per active business) and provide human-readable labels in `guided.ts` / `interview_enrichment.rs`.
  - *Also inherits:* `F-03`, `F-04`, `F-05`.

### 22_command_palette
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/22_command_palette.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`3` · buttons=`52` (disabled=`1`) · `autoFlags`: `🟠 rawFactIdLeaks(us.schf.l34)` · `axe`: `crit=1` (`aria-required-parent` 6), `ser=3` (`aria-input-field-name` 1, `color-contrast` 30, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Sleek frosted modal with crisp keyboard footer (`↑ ↓ to navigate · ↵ to select · ESC to close`). Auto-flagged for raw fact ID leak and missing accessible name on `.palette-list`.
- **Findings:**
  1. **`🟠 P1` · `T1` · `B` — `F-13`:** **Raw fact ID `us.schf.l34` exposed in Command Palette placeholder.** Displays `"Search sections, forms, or any tax field (e.g. f8880, us.schf.l34)..."` — intimidating developer syntax for an ordinary taxpayer. *Fix:* Change placeholder examples to human terms (`e.g. W-2, mortgage interest, Form 8880, Roth IRA`).
  2. **`🟠 P1` · `T1` · `D` — `F-14`:** **`aria-input-field-name` (`serious`) on `.palette-list` in `CommandPalette.svelte`.** ARIA combobox/listbox lacks an accessible name for screen readers. *Fix:* Add `aria-label="Search results"` to `.palette-list` (or appropriate `role="listbox"` label).
  3. **`🔵 P3` · `T2` · `D` — `F-44`:** **Tight vertical spacing between palette result rows.** Subtitle nearly touches the next item's bold title; add `padding-block: 8px` and subtle bottom divider/gap.
  - *Also inherits:* `F-03`, `F-04`, `F-05`.

### 23_documents_populated
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/23_documents_populated.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`34` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Super clean compact list rows (`Edit` + trash `Delete`, no inline expansion!), crisp `+ Add a Form` button, and owner chip (`Jordan`). However, the right `AUDIT CHECK` sidebar abruptly changes the same diagnostic's status badge from blue `1 remaining` to purple `1 unsupported`.
- **Findings:**
  1. **`🟡 P2` · `T4` · `A` — `F-31`:** **Inconsistent status badge & copy for identical diagnostic across views.** `Guided Interview` (`10`–`20`) labels the CA health coverage prompt as blue **`1 remaining`**, while `Tax Documents` (`23`), `Forms` (`25`–`27`), and `Review` (`28`) switch the exact same item to purple **`1 unsupported`** — making novices think they hit a new software limitation simply by switching tabs! *Fix:* Standardize diagnostic severity classification in `InspectorPane.svelte` / `t4a-session` (missing required answer = blue `"remaining"`, genuinely unsupported tax scenario = purple `"unsupported"`).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-39`, `F-40`.

### 25_forms_f1040
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/25_forms_f1040.png`, `app/test-results/uxaudit/audit_gemini/shots/25_forms_f1040_full.png`
- **Metrics:** `1480×960` (`scrollH=4760px`) · overflow=`0px` · inputs=`0` · buttons=`146` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 223, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — Visually overwhelming wall of badge soup (102 `COMPUTED` + 102 `Why?` pills = 223 contrast violations!), 4-line ungrouped tab wrap, internal EIC worksheets leaking past the hide toggle, and missing `role="columnheader"`.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-15`:** **`FormsView.svelte:136` `.table-header` fails `aria-required-children` (`critical`).** Uses `role="row"` containing plain `<span>` elements instead of `role="columnheader"` (seen on `25`, `26`, `27`). *Fix:* Change header `<span class="col ...">` elements to `role="columnheader"` (or use native `<table>` / `<th>` / `<td>`).
  2. **`🟠 P1` · `T3` · `A` — `F-16`:** **Internal EIC worksheets (`us.f1040.ws.eic_*`) display even when toggle reads `"Show internal worksheets (100)"`.** The very first two rows visible by default are `us.f1040.ws.eic_a.l1` and `us.f1040.ws.eic_step5.l1` instead of Form 1040 Line 1a (`W-2 wages`)! *Fix:* Expand `isInternalFormLine()` to filter `*.ws.*` lines by default so novices see clean official IRS Form 1040 lines in paper order (`Line 1a → 1z → 2a → …`).
  3. **`🟡 P2` · `T2` · `A` — `F-32`:** **Heavy `COMPUTED` badge soup + 4-row ungrouped form tab strip.** Repeating 102 identical all-caps `COMPUTED` pills on a page titled `"Computed Form Lines"` is pure noise (and drives 223 low-contrast `axe` failures!). Fourteen form tabs wrap chaotically across 4 rows mixing Federal and California forms. *Fix:* Drop the redundant `COMPUTED` pill (only tag non-computed overrides if any), mute `Why?` to a ghost/subtle link button, and group form tabs cleanly into `"Federal"` and `"California"` rows (or a compact form `<select>`).
  - *Also inherits:* `F-03`, `F-04` (223 nodes!), `F-05`, `F-31`, `F-39`.

### 26_forms_explain_drawer
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/26_forms_explain_drawer.png`, `app/test-results/uxaudit/audit_gemini/shots/26_forms_explain_drawer_full.png`
- **Metrics:** `1480×960` (`scrollH=4760px`) · overflow=`0px` · inputs=`0` · buttons=`146` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 220, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — The `"WHY THIS NUMBER?"` inspector is a standout transparency differentiator (value, formula, inputs, primary-source IRS/FTB citations!). Slightly cluttered by raw worksheet IDs and pale-blue contrast.
- **Findings:**
  - *Inherits:* `F-03`, `F-04` (220 nodes incl. pale-blue formula/input ID chips), `F-05`, `F-15`, `F-16` (clicking row 1 inspects internal `us.f1040.ws.eic_a.l1` rather than Form 1040 Line 1a), `F-32`, `F-39`.

### 27_forms_ca540
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/27_forms_ca540.png`, `app/test-results/uxaudit/audit_gemini/shots/27_forms_ca540_full.png`
- **Metrics:** `1480×960` (`scrollH=3354px`) · overflow=`0px` · inputs=`0` · buttons=`112` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 157, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — **Catastrophic misleading line labels** caught directly in `_full.png`: shows the taxpayer's `$2,406.00` California refund as *"Amount you want applied to next year's estimated tax"* AND *"Total voluntary contributions"*!
- **Findings:**
  1. **`🔴 P0` · `T3` · `B` — `F-01`:** **CA Form 540 lines `l97`, `l98`, and `l99` are severely mislabeled in `app/src/lib/engine/guided.ts:1396-1400` (off-by-one + duplicated copy-paste).** Verified against `crates/t4a-ca-2025/src/rules.rs:864-915` (TY2025 math is intact — **do NOT edit `t4a-ca-2025`**!):
     - `ca.f540.l97` displays **`$2,406.00`** (available overpayment) labeled **`"Amount you want applied to next year’s estimated tax"`**
     - `ca.f540.l98` displays **`$0.00`** (amount applied to next year's estimated tax) labeled **`"Refund or no amount due (subtotal)"`**
     - `ca.f540.l99` displays **`$2,406.00`** (overpaid tax minus est. tax applied) labeled **`"Total voluntary contributions"`** (verbatim duplicate of `ca.f540.l110`!)
     A California taxpayer inspecting Forms View reasonably panics thinking their entire `$2,406` refund was applied to next year's taxes or donated away! *Fix:* Align `guided.ts` labels for `ca.f540.l97`–`l99` to match the FTB Form 540 instructions and `rules.rs` semantics (also audit `ca.f540.l1`–`l5` vs `.single`/`.joint`/etc. duplicate-looking rows).
  - *Also inherits:* `F-03`, `F-04` (157 nodes), `F-05`, `F-15`, `F-31`, `F-32`, `F-39`.

### 28_review_populated
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/28_review_populated.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`35` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 18, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Crisp KPI strip (`BLOCKING ERRORS | UNSUPPORTED SCOPE | WARNINGS | TOTAL ITEMS`), collapsible `▸ Technical IDs`, and clean `Jump to Fix →` affordance. Undercut by a contradictory jump-target location for the same diagnostic, broken `.filter-tabs` ARIA, and washed-out `Compare Return` contrast.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-17`:** **`ReviewView.svelte:196` `.filter-tabs` fails `aria-required-children` (`critical`).** Appears on `28`, `29`, `d3_dark_review`, `38_mobile_review` because `role="tablist"` wraps buttons missing `role="tab"` (or non-tab children). *Fix:* Add `role="tab"` + `aria-selected` to each filter button (or use a `<div role="group" aria-label="Filter diagnostics">`).
  2. **`🟠 P1` · `T3` · `C` — `F-18`:** **Contradictory location reported for CA health coverage diagnostic (and duplicate items on `p2`).** Main Review card reads **`California → Full-year health coverage`**, while right sidebar `AUDIT CHECK` reads **`Step 5 · Health Coverage`** for the exact same diagnostic. On `p2_family_child_dep`, the sidebar also prints two verbatim identical `"The no-Form-1116 election requires an affirmative answer..."` rows back-to-back. *Fix:* Single canonical target route/label per diagnostic + deduplicate identical messages in `InspectorPane.svelte` / `t4a-session` (never `t4a-*-2025`).
  3. **`🟡 P2` · `T2` · `A` — `F-33`:** **Washed-out `Compare Return` button contrast + raw citations placed above diagnostic titles + active `Proceed to Export PDF →` despite warning.** In `ReviewView`, the raw citation (`FTB 540 Booklet (2025) pp.12-21…`) sits visually above the human headline, reducing scan speed; `Compare Return` is washed-out pale blue when disabled with no tooltip explaining why; `"Resolve 1 item above…"` appears next to an active-looking `Proceed to Export PDF →` button (also in `29`, `38`). *Fix:* Demote citations below the headline, clarify disabled button state/reason, and explain that users can preview Export before resolving warnings.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-31`, `F-39`.

### 29_review_blank
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/29_review_blank.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`39` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 30, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Clear actionable list on a blank return (`3 errors`, `1 unsupported`). Same structural and copy issues as `28_review_populated`.
- **Findings:**
  - *Inherits:* `F-03`, `F-04` (30 nodes), `F-05`, `F-17`, `F-18` (`California → Full-year health coverage` vs `Step 5 · Health Coverage`), `F-33`, `F-39`.

### 30_export_ty2025_and_1040x
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/30_export_ty2025_and_1040x.png`, `app/test-results/uxaudit/audit_gemini/shots/30_export_ty2025_and_1040x_full.png`
- **Metrics:** `1480×960` (`scrollH=1406px`) · overflow=`0px` · inputs=`10` · buttons=`39` (disabled=`1`) · `autoFlags`: `🟠 stretchedButtons(2: Compute Form 1040-X Diff@878px, Export Form 1040-X PDF@878px)` · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 27, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — Strong `Paper Mailing Instructions` card (stepped 1–4, crisp addresses!). Undermined by full-width `878px` buttons, a misleading `Schedule B` green check, resident-facing nonresident blank PDFs + SHA-256 hashes, and an uncollapsed `Form 1040-X` form with duplicate file pickers.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-45`:** **Stretched `878px` standalone action buttons in `ExportView.svelte` (`docs/UI_GUIDELINES.md` Rule 1).** `Compute Form 1040-X Diff` and `Export Form 1040-X PDF` (and `PDF Export Locked (TY2026)` on `31`) span full container width edge-to-edge. *Fix:* Align left/right with intrinsic button width (`width: auto; max-width: max-content`).
  2. **`🟠 P1` · `T3` · `A` — `F-46`:** **`Included Official Forms` falsely green-checks `Schedule B (Form 1040)` and leaves `Generate Filing Package (PDF)` active despite red blocker banner.** Interest is `$1,250.00` (below `$1,500` Schedule B threshold), and `31_export_ty2026_gated` green-checks `Form 1040`, `Schedule B`, and `CA Form 540` on a *blank* return! Plus the red alert says `"Resolve errors or unsupported scope items… before generating"` while `Generate Filing Package (PDF)` remains a bright enabled blue button right underneath. *Fix:* Compute included-form rows dynamically from `formView`/thresholds and clarify/disable export or label `"Generate Draft PDF Anyway"` when blocking items exist.
  3. **`🟡 P2` · `T3` · `A` — `F-34`:** **Uncollapsed `Form 1040-X` amendment section, duplicated file pickers, double `Line 16` labels, and raw SHA-256 nonresident PDFs.** First-time filers are greeted by `ftb.f540nr.2025.pdf` / `schcanr` (nonresident forms shown to a full-year CA resident!) with raw `SHA-256: 00c5c7491e5a...` hashes, plus an expanded `Form 1040-X` form with both `Original Return File (.t4a Path) [Browse...]` and native `Or Upload Original .t4a File [Choose File]`, and two fields both citing `(Line 16)` (`Tax Paid with Original Return` and `Additional Tax Paid After Filing`). *Fix:* Hide Form 1040-X and the on-demand blank PDF cache inside collapsed `<details>` disclosures, filter state blanks to match selected residency status, deduplicate the `.t4a` picker, and distinguish Form 1040-X line references clearly.
  - *Also inherits:* `F-03`, `F-04` (27 nodes), `F-05`, `F-31`, `F-39`.

### 31_export_ty2026_gated
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/31_export_ty2026_gated.png`, `app/test-results/uxaudit/audit_gemini/shots/31_export_ty2026_gated_full.png`
- **Metrics:** `1480×960` (`scrollH=1214px`) · overflow=`0px` · inputs=`10` · buttons=`34` (disabled=`6`) · `autoFlags`: `🟠 stretchedButtons(2: Compute Form 1040-X Diff@878px, PDF Export Locked (TY2026)@878px)` · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 20, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — The amber `"TY2026 Early Preview — Official PDF Export Locked"` banner is clear, calm, and honest! Inherits `F-45` (`878px` buttons), `F-46` (`Schedule B` green-checked on a blank return), and `F-34` (uncollapsed 1040-X with duplicate file pickers).
- **Findings:**
  - *Inherits:* `F-03`, `F-04` (incl. washed-out white-on-pale-blue disabled locked buttons), `F-05`, `F-34`, `F-39`, `F-45`, `F-46`.

### 32_state_california
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/32_state_california.png`
- **Metrics:** `1480×960` (`scrollH=1000px`) · overflow=`0px` · inputs=`1` · buttons=`61` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Mostly calm and comprehensive California interview, but shows inconsistent radio styling vs NY/IL, assumes `"California resident return"` before residency is chosen, and uses a crude `- 0 +` stepper for dependents.
- **Findings:**
  1. **`🟡 P2` · `T4` · `A` — `F-35`:** **State residency UI drift across CA/NY/IL + premature `"California resident return"` header + crude `- 0 +` dependent stepper.** `32` renders `California residency status` as 3 full-width `850px` stacked radio bars while NY (`33`) and IL (`34`) use compact inline horizontal pills; `32` also prints `"California resident return"` before the user picks residency, asks CA health coverage without noting it syncs from Federal Step 5, and uses a raw `- 0 +` stepper for qualifying CA dependents without offering auto-sync from Step 3. *Fix:* Align CA/NY/IL residency pickers to compact inline pills, make the header dynamic, and clarify Step 3 / Step 5 auto-sync.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20` (`0 of 18`), `F-22` (5 full-width stacked CA filing status bars), `F-39`. Note: `← Back to Federal` / `Proceed to Review & Audit →` slightly clipped 40px below the 960px fold (`scrollH=1000px`).

### 33_state_new_york
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/33_state_new_york.png`, `app/test-results/uxaudit/audit_gemini/shots/33_state_new_york_full.png`
- **Metrics:** `1480×960` (`scrollH=1142px`) · overflow=`0px` · inputs=`4` · buttons=`60` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 20, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Good inline horizontal residency pills! However, ordinary NY filers face unexplained form jargon (`Item E`, `Item E(1)`), a mandatory 3-digit school district code with zero lookup helper, and an intimidating `0 of 60` question count (`0 of 35` for NYC/Yonkers before saying Yes!).
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-36`:** **Zero-Googling gaps on NY `3-digit school district code`, `(Item E)` / `(Item E(1))` jargon, and premature `0 of 35` NYC/Yonkers counter.** A typical filer does not know their 3-digit NY school district code offhand; `(Item E)` / `(Item E(1))` read like tax-form codes instead of plain English; and the `New York Deductions & Modifications` card sits orphaned alone on row 2. *Fix:* Add a short helper link / searchable NY school district lookup hint, move `Item E` codes into subtle secondary tags, and only count NYC/Yonkers questions once NYC/Yonkers residency is toggled Yes.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20` (`0 of 60`), `F-22` (5 full-width filing status bars), `F-25` (gray `$0.00` placeholder on mandatory NY use tax!), `F-39`.

### 34_state_tier2_il
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/34_state_tier2_il.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`50` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 21, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Clean single-screen Tier-2 state form with inline residency pills. Minor copy polish and premature sidebar diagnostic truncation.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `F-37`:** **Truncated premature IL diagnostic + statement-style Yes/No labels missing `?`.** Right sidebar truncates `"Illinois full-year resident Form IL-1040 is supported; part-year and nonresident..."` before residency is even picked; `"Claiming credit for income taxes paid to another state on Illinois return"` and `"Claiming Illinois Schedule ICR credits…"` lack question marks and plain-English cues. *Fix:* Show the part-year/nonresident notice only when those options are selected, allow wrapping or shorter copy in `InspectorPane`, and phrase Yes/No prompts as clear questions.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-22` (full-width `Illinois use tax reporting method` stacked bars), `F-25`, `F-35`, `F-39`.

### p1_single_health_step
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/p1_single_health_step.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`4` · buttons=`37` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 22, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — The main Step 5 screen itself is a model of clarity for a first-time W-2 filer (plain-English HDHP subtitle, 4 crisp horizontal options, clear CA requirement note). Completely spoiled on the right edge by a raw internal fact ID leaking into `AUDIT CHECK`.
- **Findings:**
  1. **`🟠 P1` · `T3` · `C` — `F-47`:** **Raw fact ID `us.w2.0.box14` leaks into `AUDIT CHECK` diagnostic (and `p1_single_w2_editor` amber banner).** Displays `"us.w2.0.box14 requires a form or situation not implemented in the TY2025 federal core"` — terrifying gibberish for a first-time filer whose W-2 simply contains `CA SDI` in Box 14! Worse, `p1_single_w2_editor`'s Box 14 helper explicitly tells users *"Recognized items (such as California VPDI) are applied automatically"* — directly contradicting the warning shown for `CA SDI`. *Fix:* Format diagnostic messages with human field names (`"W-2 Box 14 (Other) — Cascade Coffee Roasters"`) in `t4a-session` / `InspectorPane.svelte`, and recognize `"CA SDI"` / clarify VPDI equivalence (never edit `t4a-*-2025` math).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-20`, `F-39`.

### p1_single_w2_editor
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p1_single_w2_editor.png`, `app/test-results/uxaudit/audit_gemini/shots/p1_single_w2_editor_full.png`
- **Metrics:** `1480×960` (`scrollH=1320px`) · overflow=`0px` · inputs=`26` · buttons=`62` (disabled=`1`) · `autoFlags`: clean · `uxSignals`: `placeholderOnlyInputs(1)` (`"Employer Name & Address"`) · `axe`: `crit=2` (`aria-required-parent` 6, `label` 2), `ser=2` (`color-contrast` 24, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — Clean W-2 paper-form box ordering (`Boxes 1–20`) and crisp Box 14 inline highlight! However, fails critical WCAG `label` checks, truncates Box 12 dropdown text, uses a placeholder-only employer field, and shows contradictory `CA SDI` / `us.w2.0.box14` messaging.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-48`:** **Critical WCAG `label` violations on W-2 Box a masked SSN (`input[value="***-**-**** (Masked)"]`) and Box 15 State (`input[maxlength="2"]`) + `placeholderOnlyInputs(1)` on Employer Name & Address.** Recurs on `d2_dark_documents_w2` (and `placeholderOnlyInputs` recurs on `p3_investor_1099b`, `p5_retiree_1099r_rollover`). *Fix:* Bind explicit `<label for="...">` or `aria-label` to every box input in `DocumentsView.svelte`.
  2. **`🟠 P1` · `T2` · `A` — `F-49`:** **Box 12 `<select>` truncates `"DD — Cost of employer-spon"` mid-word.** Cannot read the actual code meaning (`"employer-sponsored health coverage"`) without opening the native dropdown. *Fix:* Widen the Box 12 code `<select>` column (`min-width: 280px` / flex `2fr` vs amount `1fr`).
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-25`, `F-39`, `F-47` (`us.w2.0.box14` raw ID leak + `CA SDI` contradiction).

### p2_family_child_dep
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p2_family_child_dep.png`, `app/test-results/uxaudit/audit_gemini/shots/p2_family_child_dep_full.png`
- **Metrics:** `1480×960` (`scrollH=1443px`) · overflow=`0px` · inputs=`9` · buttons=`85` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 26, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Great age-tailoring! Because DOB is `03/10/2018` (age 7), `Full-time student` is smartly hidden and `Full year (12 months)` is cleanly selected. Ruined in the sidebar by `us.1099-div.0.owner`, duplicate diagnostics, and an overwhelming `Review & Audit (9)` badge count.
- **Findings:**
  - *Inherits:* `F-02` (`us.1099-div.0.owner` raw leak in sidebar — see `p2_family_1099div`), `F-03`, `F-04`, `F-05`, `F-07`, `F-18` (two identical `"The no-Form-1116 election requires an affirmative answer…"` rows rendered back-to-back in `AUDIT CHECK`!), `F-20`, `F-22`, `F-23`, `F-24`, `F-25`, `F-39`.

### p2_family_1099div
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p2_family_1099div.png`, `app/test-results/uxaudit/audit_gemini/shots/p2_family_1099div_full.png`
- **Metrics:** `1480×960` (`scrollH=1170px`) · overflow=`0px` · inputs=`17` · buttons=`56` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 26, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — **Severe trust/functional bug**: the app flags its own `Belongs to: Joint (Both)` dropdown as *"not implemented in the TY2025 federal core"* with a raw internal fact ID!
- **Findings:**
  1. **`🔴 P0` · `T3` · `C` — `F-02`:** **App flags its own `Belongs to: Joint (Both)` ownership dropdown as unimplemented (`us.1099-div.0.owner`) and leaks the raw fact ID (recurs on `p2`, `p3`, `p4`, `p5` sidebars).** The amber banner reads: **`Belongs to: us.1099-div.0.owner requires a form or situation not implemented in the TY2025 federal core`**. A married couple entering a routine joint brokerage 1099-DIV cannot tell whether their return is legally broken or safe to file. *Fix:* Filter/handle `*.owner` metadata cleanly in `t4a-session` diagnostic emission (never emit an `unsupported` diagnostic for the UI's own ownership tag; keep TY2025 math crates immutable) and sanitize all fact IDs out of user-facing messages.
  2. **`🟡 P2` · `T3` · `B` — `F-50`:** **Box 1b (`Qualified dividends`) lacks `"subset of Box 1a — do not add"` cue + dense FTC jargon (`statement creditability`, `disallowances`, `related-payment withholding`).** Ordinary investors often assume Box 1a + 1b add together, and the `FOREIGN TAX CREDITABILITY` box uses tax-attorney wording even though its helper sentences try to clarify. *Fix:* Add a tiny inline cue under Box 1b (`"Already included in Box 1a"`) and simplify the FTC box heading to `"Foreign Tax Check (Box 7)"`.
  - *Also inherits:* `F-03`, `F-04`, `F-05`, `F-25`, `F-39`.

### p3_investor_1099b
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/p3_investor_1099b.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`45` (disabled=`1`) · `autoFlags`: clean · `uxSignals`: `placeholderOnlyInputs(1)` (`"Institution or Payer Name"`) · `axe`: `crit=2` (`aria-required-parent` 6, `select-name` 1), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Thoughtful RSU/noncovered UX! Clean `role="switch"` toggle (`No — Noncovered security`), clear W-2 basis matching hint, and crisp required-attestation checkboxes (`Basis & holding period verified`, `Wash-sale review completed`). Needs explicit `<select>` label binding.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-51`:** **Critical WCAG `select-name` violation on `Holding period` (`1099-B`) and `Distribution code & plan type` (`1099-R` Box 7 on `p5`).** Neither `<select>` is programmatically associated with its visual label via `for`/`id` or `aria-label`. *Fix:* Bind `id`/`for` on all `<select>` elements inside `DocumentsView.svelte`.
  - *Also inherits:* `F-02`, `F-03`, `F-04`, `F-05`, `F-25`, `F-39`, `F-48` (`placeholderOnlyInputs(1)` on `"Institution or Payer Name"`).

### p3_investor_crypto_modal
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/p3_investor_crypto_modal.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`38` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 30, `label-content-name-mismatch` 4)
- **Verdict:** **Fail** — Two major issues surfaced: (1) the top investment gain summary silently omits the `$2,300` Harbor Stock Plan gain with zero explanation; (2) the crypto modal itself was **not captured open** because the sweep script did not click `"Yes — I sold, swapped, or earned crypto"` first.
- **Findings:**
  1. **`🟠 P1` · `T3` · `A` — `F-52`:** **Silent omission of `$2,300.00` unverified 1099-B gain in `2025 NET GAIN / (LOSS)` summary strip.** The page says `"1 Form 1099-B statement currently entered"` (`$18,500` proceeds − `$16,200` basis = `$2,300` gain) right beneath a summary strip claiming **`2025 NET GAIN / (LOSS): $420.00`** (which is only the 1099-DIV capital gain distribution!). An investor immediately thinks the app dropped their `$2,300` stock sale! *Fix:* Show an inline note under the metric (`"Excludes 1 unverified 1099-B statement — verify lot basis to include"`).
  2. **`🟡 P2` · `T1` · `A` — `F-53`:** **Sweep coverage note (`uxaudit_sweep.mjs`): `Add crypto sale` modal did not open in this capture.** Because the button is gated behind selecting `"Yes — I sold, swapped, or earned crypto"` first, `uxaudit_sweep.mjs` skipped clicking it and photographed the underlying page instead. *Fix:* Update the sweep persona step to select `"Yes — I sold, swapped, or earned crypto"` before clicking `Add crypto sale` so future audits actually inspect `CapitalSaleDialog` pixels.
  - *Also inherits:* `F-02`, `F-03`, `F-04`, `F-05`, `F-09` (`irs.i1040sd.2025 p. 10`), `F-39`.

### p4_landlord_schc_naics
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_schc_naics.png`, `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_schc_naics_full.png`
- **Metrics:** `1480×960` (`scrollH=1292px`) · overflow=`0px` · inputs=`43` · buttons=`366` (disabled=`1`) · `autoFlags`: `🟠 stretchedButtons(10: NAICS list row buttons@678px)` · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 36, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — **Best-in-class modal craft!** Plain-English search prompt (`piano tutoring, software, Uber, or Etsy`), smart `"SUGGESTED FOR 'WEB DESIGN'"`, clean `999000 (Unclassified)` fallback, and clean collapsed `Additional expenses — 27 optional` behind it. Flagged for full-width list-row `<button>` elements.
- **Findings:**
  1. **`🟡 P2` · `T1` · `D` — `F-54`:** **Auto-flagged `stretchedButtons(10)` on NAICS modal result rows (`@678px`).** Visually, selectable list rows inside a modal look natural, though `<button>` width triggers `docs/UI_GUIDELINES.md` Rule 1. *Fix:* Either mark selectable listbox rows semantically (`role="option"` inside `role="listbox"`) or explicitly allow list-row options in the probe.
  - *Also inherits:* `F-02`, `F-03`, `F-04` (36 nodes), `F-05`, `F-07` (`Business travel` vs 2-line `Business meals` misalignment behind modal), `F-25`, `F-39`.

### p4_landlord_rental_dep_modal
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_rental_dep_modal.png`, `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_rental_dep_modal_full.png`
- **Metrics:** `1480×960` (`scrollH=1777px`) · overflow=`0px` · inputs=`45` · buttons=`87` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 27, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Excellent `Set up depreciation — 123 Oak St` modal! Live building basis & estimated deduction header, crystal-clear `In the U.S. (27.5-yr GDS)` vs `Outside the U.S. (30-yr ADS)` toggle, helpful `"Converted from a personal home?"` option. Marred by a jarring date-format mismatch vs the rest of the app.
- **Findings:**
  1. **`🟠 P1` · `T4` · `A` — `F-55`:** **Date format inconsistency: `YYYY-MM-DD` in Depreciation modal vs `MM/DD/YYYY` in Personal Wizard (`03`, `05`, `06`, `07`).** A US landlord trained by Step 1 (`MM/DD/YYYY`) will instinctively type `05/15/2019` into `Date purchased (optional)` expecting it to match. *Fix:* Standardize on `MM/DD/YYYY` (with tolerant parser accepting both `MM/DD/YYYY` and `YYYY-MM-DD`) across all date fields.
  - *Also inherits:* `F-02`, `F-03`, `F-04`, `F-05`, `F-07` (`State (2-letter code or foreign jurisdiction)` pushes its input box ~16px lower than `City`/`ZIP` in `_full.png` behind the modal!), `F-25`, `F-39`.

### p4_landlord_help_popover
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_help_popover.png`, `app/test-results/uxaudit/audit_gemini/shots/p4_landlord_help_popover_full.png`
- **Metrics:** `1480×960` (`scrollH=1777px`) · overflow=`0px` · inputs=`35` · buttons=`84` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=2` (`color-contrast` 26, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — **Gold-standard help copy!** Explains `27.5-yr GDS` vs `30-yr straight-line ADS`, USD conversion, and concrete examples (`San Jose, CA` vs `Seoul, South Korea or London, UK`). However, the popover physically hides the exact control it describes!
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `F-56`:** **Help `(i)` popover opens directly on top of the `In the U.S.` / `Foreign country` radio buttons and `Street address` inputs.** Users cannot read the explanation *while* choosing the radio option beneath it; popover should flip right/below cleanly (e.g., anchor to right of `(i)` trigger using viewport-aware positioning) and humanize the footer source string (`irs.f1040se.2025; irs.p527.2025` → `"IRS Schedule E instructions & Pub. 527"`).
  - *Also inherits:* `F-02`, `F-03`, `F-04`, `F-05`, `F-07` (`Domestic depreciation deduction (27.5-yr GDS, Line 18)` wraps and drops below `Utilities`/`Other rental expenses` in `_full.png`), `F-25`, `F-39`.

### p5_retiree_1099r_rollover
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/p5_retiree_1099r_rollover.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`44` (disabled=`1`) · `autoFlags`: clean · `uxSignals`: `placeholderOnlyInputs(1)` (`"Institution or Payer Name"`) · `axe`: `crit=2` (`aria-required-parent` 6, `select-name` 1), `ser=2` (`color-contrast` 23, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Calm, uncluttered 1099-R editor with clear `Belongs to: Casey (Spouse)` dropdown, clean `G — Direct rollover` code text, and `IRA / SEP / SIMPLE` switch. Missing `<select>` label association and could reassure anxious retirees on a `$45,000` tax-free rollover.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `F-57`:** **Wide `15 State (2-letter code)` input (~240px for `"CA"`) and missing reassurance badge on Code `G` `$0.00` taxable rollover.** A retiree seeing `$45,000.00` in Gross Distribution appreciates a calm green inline note (`"Direct rollover (Code G) — typically non-taxable"`). Also shrink `Box 15 State` width to `~84px` to match data shape (`docs/UI_GUIDELINES.md`).
  - *Also inherits:* `F-02`, `F-03`, `F-04`, `F-05`, `F-25`, `F-39`, `F-48` (`placeholderOnlyInputs(1)`), `F-51` (`select-name` critical on Box 7 `<select>`).

### d1_dark_income_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/d1_dark_income_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`44` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-parent` 6), `ser=1` (`label-content-name-mismatch` 4)
- **Verdict:** **Pass** — **Stunning dark-mode studio craft!** Deep calm slate surfaces, crisp emerald active borders on `W-2` and `1099-INT`, **ZERO `color-contrast` violations** (vastly cleaner than light mode's 1,570 low-contrast nodes!). Proper dark slate `Save return` footer button.
- **Findings:**
  - *Inherits:* `F-03`, `F-05`, `F-20`, `F-26`, `F-39`, `F-40`.

### d2_dark_documents_w2
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/d2_dark_documents_w2.png`, `app/test-results/uxaudit/audit_gemini/shots/d2_dark_documents_w2_full.png`
- **Metrics:** `1480×960` (`scrollH=1145px`) · overflow=`0px` · inputs=`25` · buttons=`58` (disabled=`1`) · `autoFlags`: clean · `uxSignals`: `placeholderOnlyInputs(1)` (`"Employer Name & Address"`) · `axe`: `crit=2` (`aria-required-parent` 6, `label` 2), `ser=2` (`color-contrast` 1, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Gorgeous dark-mode W-2 editor surface hierarchy (zero sticky overlap in `_full.png`, dark `Save return` button renders correctly). One real dark-mode button contrast failure plus inherited W-2 label gaps.
- **Findings:**
  1. **`🟠 P1` · `T1` · `D` — `F-58`:** **Dark-mode `color-contrast` failure on `.btn-done` (`Done` button) and `.ready-warning-note` (`d3_dark_review`).** Under `.dark`, `--primary` shifts to bright sky-blue (`#38bdf8`) while `.btn-done` keeps white `#ffffff` text (below WCAG AA 4.5:1); on `d3_dark_review`, `.ready-warning-note` renders muted amber text against dark slate surface below contrast threshold. *Fix:* Use dark ink (`#0b1120`) on `#38bdf8` primary buttons in `.dark` (or darken primary button fill), and brighten `--warning-text` in `.dark` (`tokens.css`).
  - *Also inherits:* `F-03`, `F-05`, `F-25`, `F-31`, `F-39`, `F-48` (`label` critical on Box a masked SSN + Box 15 State + `placeholderOnlyInputs(1)`).

### d3_dark_review
- **Screenshot:** `app/test-results/uxaudit/audit_gemini/shots/d3_dark_review.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`35` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=2` (`aria-required-children` 1, `aria-required-parent` 6), `ser=2` (`color-contrast` 1, `label-content-name-mismatch` 4)
- **Verdict:** **Warn** — Sleek, legible dark-mode review layout with crisp diagnostic accent border. Shares `F-58` contrast issue on `.ready-warning-note`, plus Review ARIA and copy items.
- **Findings:**
  - *Inherits:* `F-03`, `F-05`, `F-17` (`.filter-tabs` `aria-required-children`), `F-18` (contradictory jump target), `F-31`, `F-33`, `F-39`, `F-58` (`.ready-warning-note` dark-mode contrast).

### 35_mobile_welcome
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/35_mobile_welcome.png`, `app/test-results/uxaudit/audit_gemini/shots/35_mobile_welcome_full.png`
- **Metrics:** `390×844` (`scrollH=1294px`) · overflow=`0px` · inputs=`57` · buttons=`9` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=0`, `ser=2` (`color-contrast` 3, `target-size` 52)
- **Verdict:** **Warn** — Remarkably clean mobile welcome flow! Zero horizontal overflow, crisp `Sections` button, comfortable single-column cards. Still fails touch `target-size` on all 52 jurisdiction checkboxes.
- **Findings:**
  - *Inherits:* `F-04` (3 nodes incl. pale hero badge), `F-06` (`target-size` critical for touch ergonomics on 52 checkboxes), `F-19` (duplicate Open/Choose buttons + fresh-launch history), `F-38` (clipped `Delaware Form PIT-RES`).

### 36_mobile_personal_step2
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/36_mobile_personal_step2.png`, `app/test-results/uxaudit/audit_gemini/shots/36_mobile_personal_step2_full.png`
- **Metrics:** `390×844` (`scrollH=1478px`) · overflow=`0px` · inputs=`5` · buttons=`36` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=0`, `ser=2` (`color-contrast` 9, `label-content-name-mismatch` 3)
- **Verdict:** **Warn** — Great single-column adaptation and crisp fixed bottom nav bar (`Interview | Documents | Forms | Review 3 | Export`). Top breadcrumb truncates clumsily alongside `Sections`. *(Note: `_full.png` paints the `position: fixed` bottom bar mid-image as a Playwright screenshot artifact — actual viewport shot is clean.)*
- **Findings:**
  1. **`🔵 P3` · `T2` · `D` — `F-59`:** **Mobile top breadcrumb truncates both segments (`"Guided Int... > Personal & ..."`).** On `36` and `37`, showing the parent prefix `"Guided Int..."` steals space from the actual screen name. *Fix:* On `< 640px`, hide the parent breadcrumb segment and show only the current section title (`"Personal & Family"`, `"Wages & Income"`).
  - *Also inherits:* `F-04` (9 nodes), `F-05` (3 nodes), `F-07` (detached `(i)` icon at right edge of wrapped mobile labels), `F-20` (`1 of 132` + premature `$0.00` refund pills).

### 37_mobile_income_hub
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/37_mobile_income_hub.png`, `app/test-results/uxaudit/audit_gemini/shots/37_mobile_income_hub_full.png`
- **Metrics:** `390×844` (`scrollH=1712px`) · overflow=`0px` · inputs=`1` · buttons=`28` (disabled=`1`) · `autoFlags`: clean · `axe`: `crit=0`, `ser=2` (`color-contrast` 17, `label-content-name-mismatch` 3)
- **Verdict:** **Pass** — Very comfortable single-column mobile card stack with clear `+ Add` thumb targets, zero overflow, and crisp bottom navigation. Minor breadcrumb truncation (`F-59`) and inherited light-mode contrast (`F-04`).
- **Findings:**
  - *Inherits:* `F-04` (17 nodes), `F-05` (3 nodes), `F-20`, `F-40`, `F-59` (`"Guided Int... > Wages & I..."`).

### 38_mobile_review
- **Screenshots:** `app/test-results/uxaudit/audit_gemini/shots/38_mobile_review.png`, `app/test-results/uxaudit/audit_gemini/shots/38_mobile_review_full.png`
- **Metrics:** `390×844` (`scrollH=1393px`) · overflow=`0px` · inputs=`1` · buttons=`19` (disabled=`2`) · `autoFlags`: clean · `axe`: `crit=1` (`aria-required-children` 1), `ser=2` (`color-contrast` 13, `label-content-name-mismatch` 3)
- **Verdict:** **Warn** — Crisp `2×2` KPI strip, readable diagnostic cards, and easy full-width thumb buttons on mobile! Inherits Review ARIA, YoY placeholder clipping (`C:\...\return-2024.t4a or return-2`), and light-mode contrast issues.
- **Findings:**
  - *Inherits:* `F-04` (13 nodes), `F-05` (3 nodes), `F-17` (`.filter-tabs` `aria-required-children`), `F-33` (washed-out `Compare Return`, raw citation above headline, active `Proceed to Export PDF →`). *(Minor mobile micro-detail: shorten YoY placeholder to `"return-2024.t4a or .pdf"` so it fits cleanly at `390px`.)*

---

## Systemic Root-Cause Matrix (Track 4)

Grouping all 59 unique findings under the shared primitives in `docs/UX_AUDIT_PROFILE.md` §5 — one coherent batch fix per primitive eliminates entire classes of defects:

| Shared Primitive / File | Canonical Findings | Affected Screens | Systemic Root Cause | Unified Batch Fix |
| --- | --- | --- | --- | --- |
| **`Sidebar.svelte` / `TopBar.svelte` / `MobileNavBar.svelte` / `CommandPalette.svelte`** | `F-03`, `F-05`, `F-13`, `F-14`, `F-39`, `F-44`, `F-59` | **49 / 50 screens** | `role="tab"` used without `role="tablist"` parent (`Sidebar.svelte:253`); redundant `aria-label` omitting visible text; sidebar truncating `"Other Taxes & Payme..."`; Command Palette raw `us.schf.l34` placeholder + unnamed `.palette-list`; mobile breadcrumb truncating both segments. | Replace sidebar `role="tab"` with `<nav>` + `aria-current="page"`; align `aria-label` with visible text; shorten `"Other Taxes"`; humanize palette placeholder & label `.palette-list`; hide parent breadcrumb below `640px`. *(Disp. `D`/`B`)* |
| **`tokens.css`** | `F-04`, `F-06`, `F-54`, `F-58` | **49 / 50 screens** | Light-mode muted text, pale-blue pills, pale-green refund badges, and disabled/primary button tokens sit below WCAG AA 4.5:1 (`1,570` nodes); dark-mode `.btn-done` white-on-`#38bdf8` and `.ready-warning-note` amber fail AA; welcome checkbox rows `< 24px`. | Tune light-mode foreground/pill tokens (`>= 4.5:1`), switch dark `.btn-primary`/`.btn-done` ink to `#0b1120` & brighten dark amber warning token, and enforce `min-height: 36px` checkbox rows. *(Disp. `D`)* |
| **`QuestionRenderer.svelte` / `RepeatGroupList.svelte`** | `F-07`, `F-22`, `F-23`, `F-25`, `F-41`, `F-56` | `04`–`07`, `11`, `15`–`17`, `19`, `32`–`34`, `p2`, `p4`, `36` | Wrapping 2-column labels push `(i)` button far right and misalign sibling inputs; short 2–5 option radios stretch full `850px`; 18-option `Relationship` grid bloats Step 3; `$0.00` placeholders mimic filled/disabled values; `(i)` popover covers its own trigger/control. | Inline `(i)` right after label text; align input/radio wrappers onto uniform row baseline; constrain radio widths / convert 5+ lists to `<select>`; clear `$0.00` placeholders; add viewport/edge-aware popover placement. *(Disp. `A`/`D`)* |
| **`DocumentsView.svelte` / `ImportPanels.svelte` / `AiIntakePanel.svelte`** | `F-48`, `F-49`, `F-51`, `F-57` | `p1_single_w2_editor`, `p2_family_1099div`, `p3_investor_1099b`, `p5_retiree_1099r_rollover`, `d2_dark_documents_w2` | Missing explicit `for`/`id` bindings on W-2 Box a/Box 15, placeholder-only employer inputs, and `<select>` boxes (1099-B Holding period, 1099-R Box 7); narrow Box 12 `<select>` clipping `"DD — Cost of employer-spon"`; wide Box 15 State input. | Audit and bind `<label for>` across every document box; widen Box 12 `<select>`; size Box 15 State to `~84px`; add calm Code `G` rollover reassurance pill. *(Disp. `A`/`D`)* |
| **`TopicHub.svelte` / `PersonalWizard.svelte` / `IncomeHub.svelte`** | `F-08`, `F-10`, `F-19`, `F-21`, `F-26`, `F-28`, `F-35`, `F-38`, `F-40`, `F-42`, `F-52`, `F-55` | `01`, `02`, `03`, `08`–`10`, `13`–`15`, `32`–`34`, `p3`, `p4`, `35`, `37` | Step 4 renders duplicate filing-status pickers; orphan card grid rows (`4+1`, `3+2`, `3+3+3+1`); Welcome duplicates Open/Choose file controls & leaks history on fresh launch; `Date purchased` uses `YYYY-MM-DD` vs `MM/DD/YYYY`; silent omissions on `$4,100` itemized total & `$2,300` unverified 1099-B gain; state hub drift (CA vs NY/IL). | Remove duplicate Step 4 radio list; rebalance hub grids; unify file picker & date format (`MM/DD/YYYY`); add inline breakdown subtitles on `$4,100` itemized & unverified `1099-B` gain; standardize state residency pills. *(Disp. `A`)* |
| **`InspectorPane.svelte` / `ReviewView.svelte` / `FormsView.svelte` / `ExportView.svelte`** | `F-15`, `F-17`, `F-31`, `F-32`, `F-33`, `F-34`, `F-45`, `F-46` | `23`, `25`–`29`, `30`–`31`, `p1`–`p5`, `d2`–`d3`, `38` | Missing `role="columnheader"` (`FormsView`) & `role="tab"` (`ReviewView`); `FormsView` leaks `ws.eic_*` rows + 102 `COMPUTED` badge soup + 4-row tab strip; `ExportView` stretches `878px` buttons, green-checks `Schedule B` prematurely, shows `f540nr`/SHA-256 to residents, leaves `1040-X` uncollapsed; `AUDIT CHECK` switches `"remaining"` ↔ `"unsupported"` on the same diagnostic. | Add missing ARIA roles; filter `*.ws.*` by default; drop redundant `COMPUTED` badge & group tabs by jurisdiction; collapse `1040-X` & blank PDF cache into `<details>`; fix intrinsic button widths; compute Export form checklist dynamically; unify status badge vocabulary. *(Disp. `A`/`D`)* |
| **`guided.ts` / `interview_enrichment.rs` / `boxHelp.ts` / `boxLabels.ts`** | `F-01`, `F-09`, `F-11`, `F-12`, `F-16`, `F-20`, `F-24`, `F-27`, `F-29`, `F-30`, `F-36`, `F-37`, `F-43`, `F-50` | `03`–`21`, `25`–`27`, `32`–`34`, `p2`–`p3` | Off-by-one/duplicated CA Form 540 labels (`l97`/`l98`/`l99` in `guided.ts:1396-1400`); raw source IDs (`irs.i1040sd.2025 p. 10`) & wildcard `*` labels leaked to UI; K-12 educator inputs un-gated; intimidating dynamic question counts (`121 → 142`); missing plain-English cues (HSA W-2 12W, 1099-DIV 1b subset, NY school district, Payments subheadings). | Fix `ca.f540.l97`–`l99` immediately; strip raw source IDs & `*` templates; gate K-12 inputs behind Yes/No; replace raw counts with step progress; add concise plain-English cues & subheadings. *(Disp. `B`)* |
| **`t4a-session` diagnostics (+ `uxaudit_sweep.mjs`)** | `F-02`, `F-18`, `F-47`, `F-53` | `28`–`29`, `p1`–`p5` | Session diagnostics emit `unsupported` for UI metadata (`us.1099-div.0.owner`), leak raw fact IDs (`us.w2.0.box14`), emit duplicate 1116 rows, contradict target location (`California` vs `Step 5`), and flag `CA SDI` despite VPDI helper. *(Separate test bug: `uxaudit_sweep.mjs` omits clicking `Yes` before `Add crypto sale`.)* | Suppress `unsupported` on valid `*.owner` tags, humanize all diagnostic field labels, deduplicate messages, emit single canonical jump target, and recognize `CA SDI` in `t4a-session` (**never touch immutable `t4a-*-2025` math crates**). *(Disp. `C`)* |

---

## Prioritized Action Plan (Ordered by User Impact ÷ Effort)

| Priority | Batch Fix | Severity | Disp. | Target Files | Verification Gate |
| :---: | --- | :---: | :---: | --- | --- |
| **1** | **Fix CA Form 540 `l97`/`l98`/`l99` mislabels & raw citation/wildcard leaks** | `🔴 P0` / `🟠 P1` | `B` | `app/src/lib/engine/guided.ts` | Unit test verifying `l97`/`l98`/`l99` labels + `FormsView` CA 540 screenshot |
| **2** | **Suppress `*.owner` unsupported diagnostic, humanize `us.w2.0.box14` / `CA SDI`, deduplicate & unify Jump targets** | `🔴 P0` / `🟠 P1` | `C` | `crates/t4a-session` (**not `t4a-*-2025`**) | `cargo test -p t4a-session` + re-sweep `p1`–`p5` & `28_review_populated` |
| **3** | **Fix the 4 critical `axe-core` rules + dark-mode button contrast (`0` criticals target!)** | `🟠 P1` | `D` | `Sidebar.svelte`, `ReviewView.svelte`, `FormsView.svelte`, `CommandPalette.svelte`, `DocumentsView.svelte`, `tokens.css` | `uxaudit_sweep.mjs` → `axe crit=0` & `color-contrast` sharply reduced |
| **4** | **Remove duplicate Step 4 filing-status picker & add missing source notes (`$4,100` itemized, `$2,300` unverified 1099-B)** | `🟠 P1` | `A` | `PersonalWizard.svelte`, `DeductionsHub`, `InvestmentsWizard` | Re-sweep `08`, `09`, `14`, `15`, `p3_investor_crypto_modal` |
| **5** | **Fix `FormsView` worksheet filter (`ws.eic_*`), drop `COMPUTED` badge soup, group form tabs, & fix `ExportView` `878px` buttons / `Schedule B` check** | `🟠 P1` / `🟡 P2` | `A`/`D` | `FormsView.svelte`, `ExportView.svelte` | `uxaudit_probe` `0` `stretchedButtons` + visual inspection of `25`, `27`, `30`, `31` |
| **6** | **Fix `QuestionRenderer` inline `(i)` placement, row baseline alignment, & popover flip + standardize `MM/DD/YYYY`** | `🟠 P1` / `🟡 P2` | `A`/`D` | `QuestionRenderer.svelte`, `RentalDepreciationModal.svelte` | Re-sweep `04`, `05`, `07`, `15`, `16`, `19`, `p4_*` |
| **7** | **Tune light-mode `tokens.css` contrast palette (`1,570` nodes) & `target-size` on Welcome jurisdiction checkboxes** | `🟠 P1` | `D` | `tokens.css`, `WelcomeView.svelte` | `uxaudit_sweep.mjs` → `0` `target-size` & major drop in `color-contrast` |
| **8** | **Plain-English polish & progressive disclosure batch** (gate K-12 inputs, `1040-X` `<details>`, `HSA` 12W cue, `1099-DIV` 1b cue, `1099-R` Code G pill, `Payments` subheadings, `Box 12` width, `State` `<select>`, `Welcome` dedupe, `CA`/`NY`/`IL` consistency, mobile breadcrumb, `uxaudit_sweep.mjs` crypto modal click) | `🟡 P2` / `🔵 P3` | `A`/`B` | `guided.ts`, `DocumentsView.svelte`, `WelcomeView.svelte`, `TopBar.svelte`, `uxaudit_sweep.mjs` | Full `--scope all` re-audit + visual pixel check |
