# taxreturn4all — Independent Round-2 Full-App UX, Anti-AI-Slop & WCAG 2.2 AA Audit

- **Date:** 2026-12-20
- **Branch / Commit:** `warmstart/t1549-run-an-independent-ruthless-full-app-ux` @ `554230619` (`554230619c9d85583e074518107818ab3a1ed57e`)
- **Auditor / Model:** Independent UX & Design-Craft Audit (Gemini — Round 2)
- **Scope:** `all` (`59` screens: desktop, `6` novice/high-income taxpayer personas incl. Persona 6 CA tech/investor, dark mode, mobile `390×844`)
- **Sweep Command:** `node app/scripts/uxaudit_sweep.mjs --scope all --out app/test-results/uxaudit/audit_gemini_r2 --build`
- **Screens Inspected:** `59` screens (`77` PNG files total: `59` viewport + `18` `_full.png` full-page captures; **100% directly pixel-inspected**)
- **Runtime Hygiene:** `0` pageErrors · `0` consoleErrors · `0` horizontal overflow (`max=0px`) · `0` clipped elements · `0` overlapping interactive controls · `0` demo-data badge leaks
- **Automated `@axe-core/playwright` WCAG 2.2 AA Totals (across 59 screens):** **`0` violations** (`critical=0`, `serious=0`, `moderate=0`, `minor=0`)
- **Auto-Flags (`0` screens):** None — `59/59 [clean]`
- **Non-Axe Advisory `uxSignals` (`0` screens):** None — `0` `placeholderOnlyInputs`, `0` `nestedBorderedCards`, `0` `badgeSoupContainers`, `0` `jargonWithoutHelp`

> **Rule 0 Note:** Green automated checks (`axe(0)`, `0` auto-flags) confirm the mechanical foundation — **not** that an ordinary human filing once a year will breeze through every screen. Every finding below comes directly from visually inspecting all `77` rendered PNGs at `554230619` (plus targeted read-only source verification). No application, Rust, CSS, or test files were modified. Unique defects carry canonical IDs (`R2-01`–`R2-34`); repeated occurrences cross-reference the canonical ID.

---

## Overall Scorecard & Comparison vs. Round 1 Baseline (`61–63/100 D`)

| Track | R1 Gemini (`15f00b16a`) | R1 Opus (`15f00b16a`) | **R2 Gemini (`554230619`)** | Weight | Delta vs. R1 |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Track 1 — Mechanical, Layout & WCAG 2.2 AA** | `10` | `11` | **`18`** | `20` | **+7 to +8** (`57` crit / `102` ser → **`0`**; `4` auto-flags → **`0`**) |
| **Track 2 — Anti-AI-Slop Visual Craft** | `17` | `17` | **`20`** | `25` | **+3** (Dark mode, FormsView, ExportView, Step 4, Modals hugely cleaner; orphan grids & 1-col dead space remain) |
| **Track 3 — Average-Human Cognitive Walkthrough** | `24` | `25` | **`30`** | `40` | **+5 to +6** (`0` P0s; strong new guided wizards & P6 auto-screens; Form 8960 routing, raw citation typo, Schedule B check & jargon remain) |
| **Track 4 — Cross-Screen Consistency & Systemic Craft** | `10` | `10` | **`12`** | `15` | **+2** (`MM/DD/YYYY`, mobile breadcrumbs & `(i)` icons unified; substep counter, Review-vs-Sidebar badge drift & CA/NY/IL drift remain) |
| **Total Score / Grade** | `61 / 100` (**D**) | `63 / 100` (**D**) | **`80 / 100` (B-)** | **`100`** | **+17 to +19 pts (D → B-)** |

### Hard Caps & Unique Finding Severity Counts

- **Hard Caps Evaluated:**
  - `🔴 P0 blocker`: **0** *(cleared — no C cap)*
  - `🟠 P1 broken/misleading`: **5** *(≥ 3 → **B- (`≤ 82`) cap active**)*
  - `critical` `axe-core` WCAG violations: **0** *(cleared — no axe cap)*
- **Final Score / Grade:** **`80 / 100` — Grade `B-`**

| Severity | Count | Canonical IDs |
| --- | :---: | --- |
| `🔴 P0 blocker` | **0** | *(all 3 R1 consensus P0s verified fixed!)* |
| `🟠 P1 broken/misleading` | **5** | `R2-01`, `R2-02`, `R2-03`, `R2-04`, `R2-05` |
| `🟡 P2 confusing/cluttered` | **21** | `R2-06`–`R2-26` |
| `🔵 P3 polish` | **8** | `R2-27`–`R2-34` |
| **Total Unique Findings** | **34** | *(down from `59` in R1 Gemini despite +9 new screens)* |

### Verified Round 1 Fixes vs. Open Gaps

| R1 Consensus Item (`uxaudit_synthesis_2026-12-20.md`) | R2 Status at `554230619` | Visual Evidence |
| --- | :---: | --- |
| CA Form 540 `l97`/`l98`/`l99`/`l110` mislabels (`P0`) | **✅ Fixed** | `27_forms_ca540_full.png` (`Overpaid tax`, `Amount applied…`, `Available overpayment`, `Total voluntary contributions` all correct; duplicate `l1`–`l5` rows removed) |
| `us.1099-div.0.owner` false `unsupported` & raw leak (`P0`) | **✅ Fixed** | `p2_family_1099div.png` (`Review & Audit` dropped `9` → `3`, `owner="joint"` clean) |
| W-2 Box 14 `CA SDI` blocking `us.w2.0.box14` (`P0`) | **✅ Fixed** | `p1_single_w2_editor.png`, `p1_single_health_step.png` (clean acceptance, zero amber banner) |
| All 8 `@axe-core/playwright` WCAG 2.2 AA rules (`57` crit / `102` ser) | **✅ Fixed** | `59/59` `axe(0)`, dark `.btn-done` & `.ready-warning-note` crisp (`d2`, `d3`) |
| `FormsView` `ws.eic_*` leak & `COMPUTED` badge soup | **✅ Fixed** | `25_forms_f1040.png` (`126` worksheets hidden, starts on `l1a`, zero `COMPUTED` pills; **4-row tab strip & 5× identical `"Filing status checkbox"` remain**) |
| `ExportView` `878px` buttons & uncollapsed `1040-X` / `f540nr` | **✅ Fixed** | `30`, `31` (intrinsic buttons, `1040-X` & nonresident blanks collapsed; **`Schedule B` still checked on `$1,250` interest on `30`**) |
| `PersonalWizard` Step 4 duplicate filing-status picker | **✅ Fixed** | `08`, `09` (single clean card radiogroup; **`2+2+1` orphan card remains**) |
| `QuestionRenderer` inline `(i)` icons & `MM/DD/YYYY` dates | **✅ Fixed** | `04`–`07`, `15`, `p4_landlord_rental_dep_modal` (**`p4_landlord_help_popover` still covers radio buttons**; orphan wrapped `(i)` icons on several labels) |
| `CapitalSaleDialog` actually captured open | **✅ Fixed** | `p3_investor_crypto_modal.png` (**`Verify both` button conflicts with 1099-B policy**) |
| `p4_landlord_schc_naics` `stretchedButtons` auto-flag | **✅ Fixed** | `0` auto-flags (`role="option"` clean) |
| `CommandPalette` `us.schf.l34` leak & `Advanced` `*` wildcard | **✅ Fixed** | `22`, `21` (plain-English placeholder; **some raw names like `F8283 input deduction` remain**) |
| `$4,100` SALT cue, `1099-DIV` 1b subset, `1099-R` Code G & `.t4a-checkbox`, K-12 gating, `Payments` collapse, `IL` copy, mobile breadcrumbs | **✅ Fixed** | `15`, `p2_family_1099div`, `p5_retiree_1099r_rollover`, `16`, `19`, `34`, `36`–`38` |
| **W-2 Box 12 truncation, CA/NY/IL drift, Welcome history, NY school district, `14e` jargon, new P6 Review bugs** | **⚠️ Open / New** | Detailed below as `R2-01`–`R2-34` |

---

## Screen-by-Screen Findings

> Dispositions per `docs/UX_AUDIT_PROFILE.md` §4: `A` Svelte UI components/views · `B` `guided.ts` / `boxHelp.ts` / `boxLabels.ts` / `citation.ts` · `C` Rust session/agent/model/TY2026 (**never** immutable TY2025 math crates `t4a-*-2025`) · `D` CSS/tokens/dark-mode/responsive/WCAG · `E` owner product/tax decision.

### 01_welcome_ty2025
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/01_welcome_ty2025.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`57` · buttons=`17` (disabled=`8`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Massive upgrade from R1: `axe(0)`, single `Open Return File` CTA, no `• Unsaved` dot, dynamic `return-2025.t4a` placeholder, bottom fade on the state list, and clean `"Other Taxes"` sidebar label. Two small novice-onboarding quirks remain.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `R2-06`:** **`Open Return File` button sits *above* the `File Path` input, with no `Browse…` button, and `"6 saved versions in history"` shows on a fresh launch.** Users cannot tell whether clicking `Open Return File` opens a native file picker or tries to open the text inside `File Path` below it (`return-2025.t4a`). Seeing `"6 saved versions in history"` before any return is open also feels eerie on first launch (recurs on `02`, `35`). *Fix:* Place the `File Path` input + `Browse…` above a secondary `Open from Path` link (or label the primary button `"Choose .t4a File…"` and tuck manual path under `<details>`), and clarify `"6 auto-saved drafts on this device"` or hide when empty.
  2. **`🔵 P3` · `T2` · `D` — `R2-27`:** **Selected `"California Form 540 (Full-year resident)"` sits half-obscured inside the bottom scroll fade.** Auto-scroll selected state into full view or increase list height slightly (`+28px`) so the 5th item reads cleanly above the fade.

### 02_welcome_ty2026
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/02_welcome_ty2026.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`46` · buttons=`17` (disabled=`8`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Crisp TY2026 Draft Preview callout and dynamic `return-2026.t4a` placeholder; California is cleanly visible and checked. Inherits `R2-06` (`Open Return File` above `File Path` + fresh-launch history).

### 03_personal_step1_about_you
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/03_personal_step1_about_you.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`45` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Dramatically calmer than R1! `"Federal Return"`, **`Step 1 of 5 · Personal & Family`**, and neutral **`US Enter income` / `CA Enter income`** pills replace scary `0 of 121` and premature green `$0.00` pills.
- **Findings:**
  1. **`🟡 P2` · `T4` · `A` — `R2-07`:** **Right sidebar `LIVE RETURN LEDGER` still shows green `Refund $0.00` while top-bar pills say `Enter income` (recurs on `03`–`09`, `29`, `31`–`34`).** Mild status contradiction on a brand-new blank return. *Fix:* Display `—` / `"Enter income"` on the `Refund` row when AGI and withholding are both `$0`.
  2. **`🔵 P3` · `T2` · `B` — `R2-28`:** **All-caps placeholder `"E.G. CA"` on `State (2-letter code)` (also on `p4` Rental).** Looks like it's shouting compared to lowercase `"e.g. NYC, Yonkers"` elsewhere. *Fix:* Lowercase to `"e.g. CA"` and add subtle caret/list affordance if backed by `<datalist>`.

### 04_personal_step2_single
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/04_personal_step2_single.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`41` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Inline `(i)` icons, bounded radio bars, and clean hairline deceased opt-in look vastly better! However, the stage-vs-substep header label is now confusing across Steps 2–5.
- **Findings:**
  1. **`🟡 P2` · `T4` · `A` — `R2-08`:** **Top-right `"Step 1 of 5 · Personal & Family"` header conflicts with sub-steps `2. Life Events` through `5. Health Coverage` (recurs on `04`–`09`, `p1_single_health_step`, `p2_family_child_dep`, `36`).** Seeing `"Step 1 of 5"` directly above an active `"2. Life Events"` or `"4. Filing Status"` pill makes novices think the progress bar is stuck. *Fix:* Rename the stage indicator to `"Section 1 of 5 · Personal & Family"` (keeping `"Step X"` for the inner 1–5 stepper).
  - *Also inherits:* `R2-07`.

### 05_personal_step2_married
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/05_personal_step2_married.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`5` · buttons=`54` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Clean inline `(i)` icons and bounded radios. However, 4 Yes/No questions stack single-column down the left half leaving ~420px of dead whitespace on the right.
- **Findings:**
  1. **`🟡 P2` · `T2` · `D` — `R2-09`:** **Single-column stacking of short Yes/No questions wastes ~420px on the right and inflates vertical scroll (recurs on `05`, `06`, `07`, `p2_family_child_dep`, `32b`).** Now that `(i)` icons sit inline beside labels, pairing concise Yes/No questions 2-up on desktop (`span 6`) tightens rhythm noticeably (and eliminates `06`'s 11px overflow).
  - *Also inherits:* `R2-07`, `R2-08`.

### 06_personal_step2_married_deceased
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/06_personal_step2_married_deceased.png`
- **Metrics:** `1480×960` (`scrollH=971px`) · overflow=`0px` · inputs=`7` · buttons=`56` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Empathetic progressive disclosure for bereavement dates (`MM/DD/YYYY` consistent). Inherits `R2-07`, `R2-08`, `R2-09` (fixing `R2-09` removes the unnecessary 11px scroll).

### 07_personal_step3_family
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/07_personal_step3_family.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/07_personal_step3_family_full.png`
- **Metrics:** `1480×960` (`scrollH=1637px`) · overflow=`0px` · inputs=`10` · buttons=`75` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — `Relationship to you` is now a crisp `<select>` (huge win!), flat underline tabs + anchored `Remove` look great, and `Who to add` callout shines. Still taller than R1 (`1637px` vs `1587px`) because 8 Yes/No items stack single-column below 5 stacked `Citizenship` bars.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `R2-10`:** **Adjacent support questions still lack inline Qualifying Child vs Qualifying Relative distinction, and `Citizenship` stays 5 stacked radio cards.** Add brief inline hints (`"(Qualifying Child test)"` vs `"(Qualifying Relative test)"`) and consider making `Citizenship or residency status` a `<select>` matching `Relationship to you`.
  - *Also inherits:* `R2-07`, `R2-08`, `R2-09` (8 stacked Yes/No rows leaving right half empty).

### 08_personal_step4_mfj
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/08_personal_step4_mfj.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`38` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Huge R1 fix! Duplicate lower radio list completely eliminated; single clean radiogroup with single-line `"Check rules"` tags.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `R2-11`:** **Orphan `2+2+1` filing-status grid (`Married filing separately` sits alone on row 3) + non-obvious `"Check rules"` label (recurs on `09`).** Make `"Check rules"` clearly interactive or explain on click why `Single`/`HoH` don't match, and balance the grid (`2`-col with `MFS` compact beside a short comparison tip, or `3+2`).
  - *Also inherits:* `R2-07`, `R2-08`.

### 09_personal_step4_mfs
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/09_personal_step4_mfs.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`44` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Clean conditional MFS questions and empathetic California Community Property Reminder callout. Inherits `R2-07`, `R2-08`, `R2-11`.

### 10_income_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/10_income_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`44` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Schedule C now shows `"0 added"` consistently! Crisp emerald entered states and clean toggle.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `R2-12`:** **Orphan card grid rows (`3+2` on Income, `3+3+3+1` on Deductions `14`, `3+1` on NY `33`) and bare `"Mark completed"` checkbox above `← Back`.** Rebalance hubs (2-column compact rows or balanced grids) and move `"Mark completed"` into a quiet header action with tooltip/label `"Mark section reviewed"`.

### 11_income_topic_business
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/11_income_topic_business.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`30` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Calm, clear empty state with helpful joint-return `Business owner` tip.
- **Findings:**
  1. **`🔵 P3` · `T3` · `B` — `R2-29`:** **Unexplained `"0 of 5 added"` cap.** Briefly note `"up to 5 businesses"` or omit the denominator until near capacity.

### 12_income_topic_rental_k1
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/12_income_topic_rental_k1.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`30` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Awesome R1 fix! Manual `Line 41` override is cleanly collapsed inside `▸ Manual Schedule E Line 41 override (royalties, partnerships, or estates)`. Zero confusion!

### 13_income_topic_investments
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/13_income_topic_investments.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`31` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Stellar R1 cleanup! Humanized `(IRS Schedule D Instructions, p. 10)`, crisp `▸` disclosure arrow on `Specialized & Pass-Through Capital Items`, clear 3-step flow, worked `$435.13` example link.

### 14_deductions_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/14_deductions_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`40` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Clear Standard vs Itemized comparison and clean `"Optional"` on Medical. One mystery number left on the overview.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `R2-13`:** **Overview `$4,100.00` `ITEMIZED DEDUCTIONS (SCHEDULE A)` still lacks source breakdown (even though `15` now has it!).** Add `"Includes $4,100.00 from W-2 Box 17"` below `$4,100.00` on `14` (and `14d`) so novices never wonder where `$4,100.00` came from before clicking into Home/SALT.
  - *Also inherits:* `R2-12` (`3+3+3+1` orphan grid + bare `Mark completed`).

### 15_deductions_topic_home
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/15_deductions_topic_home.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`7` · buttons=`40` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Huge win! **`Already pulled from your W-2/1099s: $4,100.00 — enter only additional state/local tax payments made directly.`** + top-aligned inputs + `"Standard deduction wins"`!
- **Findings:**
  1. **`🔵 P3` · `T2` · `D` — `R2-30`:** **Orphan `(i)` icon wraps alone onto line 2 (recurs on `15`, `17`, `19`, `33`, `36`, `p4_landlord_schc_naics`).** Use `white-space: nowrap` binding the last word + `(i)` button together (`<span>word&nbsp;<button/></span>`) so the help dot never sits orphaned on its own line.

### 16_deductions_topic_education
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/16_deductions_topic_education.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`37` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Clean R1 fix! K-12 educator expense inputs properly gated behind Yes/No, and `Enter or import Form 1098-T →` links smoothly to Tax Documents. *(Tiny polish: optional subheading distinguishing `Form 8863` students from `Schedule 1` K-12 educator expenses.)*

### 17_deductions_topic_hsa
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/17_deductions_topic_hsa.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`32` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Nice new guided `HsaTopic` with top summary strip and direct links to Step 5 / 1099-SA / 5498-SA! Two novice-clarity tweaks remain.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `R2-14`:** **Shows `"IRS annual limit: $0.00"` before HDHP coverage is set, plus two stacked bordered cards instead of hairline sections.** A taxpayer with an HSA who hasn't finished Step 5 yet sees a misleading `$0.00` limit (`"Set HDHP coverage in Step 5 to calculate limit"` is much clearer). Also collapse the separate `YOUR HSA` and `SPOUSE'S HSA` bordered cards into one card with a hairline divider (`docs/UI_GUIDELINES.md` Rule 3).
  - *Also inherits:* `R2-30` (orphan `2) (i)` wrap).

### 14b_deductions_topic_family_credits
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/14b_deductions_topic_family_credits.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`33` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Clean new `FamilyCreditsTopic` with crisp summary strip and `Manage dependents in Step 3 →` link. One confusing silent default on `Skip EIC?`.
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `R2-15`:** **`"Skip the Earned Income Credit (EIC)?"` defaults to `Yes` with no explanation why (unlike `p6_high_income_eic`).** On this `$93,250` MFJ return with `0` dependents, the user never clicked `Yes` — yet sees `Yes` pre-selected and wonders *"Why did it skip my credit?"* Also renders 3 separate stacked bordered cards instead of hairline sections. *Fix:* Show the same calm income-limit banner seen on `p6_high_income_eic` (`"Your income ($93,250.00) is above the EIC limit..."`) whenever EIC is auto-skipped, and flatten to 1 card with hairlines.

### 14c_deductions_topic_dependent_care
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/14c_deductions_topic_dependent_care.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`29` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Gold-standard plain-English guided wizard! Concrete summer-day-camp vs overnight-camp/kindergarten distinction, crisp worked example link, zero jargon, clean gating.

### 14d_deductions_topic_charity
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/14d_deductions_topic_charity.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`8` · buttons=`29` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Great thrift-shop FMV explanation and $250 receipt reminder. Minor affordance gap at bottom.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `R2-16`:** **`CharityTopic.svelte:417` `"Conservation Easements & Specialized Charitable Categories"` lacks a disclosure `▸` chevron.** Looks like static footer text instead of an expandable `<details>` control (exact same pattern R1 fixed on `Investments`). *Fix:* Add crisp `<summary>` disclosure chevron styling.
  - *Also inherits:* `R2-13` (`TOTAL ITEMIZED DEDUCTIONS $4,100.00` lacks W-2 source note).

### 14e_deductions_topic_retirement_contrib
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/14e_deductions_topic_retirement_contrib.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`4` · buttons=`29` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Crisp 2025 IRA limit strip (`$7,000 + $1,000 catch-up if 50+`) and helpful `"Do not include workplace 401(k)/403(b)"` warning. One internal-jargon phrase leaked into the example link.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `R2-17`:** **Internal field phrasing `"and leaving 'elected deductible' blank"` exposed in `RetirementContribTopic.svelte:100`.** Novices have no idea what `'elected deductible'` means. *Fix:* Rewrite to `"Traditional vs. Roth IRA (and letting the app maximize your deduction)"`.

### 18_other_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/18_other_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`32` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Quiet, focused 2-card hub with clear primary CTA (`Continue to California Return →`).
- **Findings:**
  1. **`🔵 P3` · `T4` · `B` — `R2-31`:** **Minor naming drift: sidebar says `"Other Taxes"` while header & breadcrumb say `"Other Taxes & Payments"`.** Acceptable for width, or align header/sidebar consistently (`"Other Taxes & Payments"` fits only if sidebar slightly wider).

### 19_other_topic_payments
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/19_other_topic_payments.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`5` · buttons=`30` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Huge R1 win! Estimated/extension payments stay front and center, while `Prior-year safe harbor (Form 2210 — only needed if you owe $1,000+)` and `Paying by paper check or money order (optional — you are currently not owing a balance)` tuck neatly into collapsed disclosures. Inherits `R2-30` (orphan `(i)` on `Form 1040-ES` label).

### 20_other_topic_foreign_tax
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/20_other_topic_foreign_tax.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`30` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Gold-standard novice design: crisp summary strip, ETF examples (`VXUS or VTIAX`), worked example disclosure, clear election radios.
- **Findings:**
  1. **`🔵 P3` · `T3` · `B` — `R2-32`:** **`"No — skip or handle separately"` could clarify Form 1116.** Briefly note `"No — skip (or file Form 1116 separately)"`.

### 21_advanced_search_dialog
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/21_advanced_search_dialog.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`25` · buttons=`70` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Raw wildcard `*` row (`Tips business * other deductions`) is gone! However, several developer-style field names still appear inside the drawer.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `R2-18`:** **Developer-style labels remain in Advanced Search (`"F8283 input deduction"`, `"Nol deduction"`, `"Itemizes deductions"`, `"Qualified Business Income deduction coop patron"`).** Even power users benefit from clean English (`"Form 8283 charitable deduction"`, `"Net Operating Loss (NOL) deduction"`, `"Co-op patron QBI deduction"`).

### 22_command_palette
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/22_command_palette.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`3` · buttons=`52` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Major R1 fix!** `us.schf.l34` leak gone (now `"Search sections, forms, or tax topics (e.g. W-2, mortgage, child credit)..."`), `.palette-list` WCAG fixed (`axe(0)`). *(Ultra-tiny polish: vertical row padding in result list remains snug.)*

### 23_documents_populated
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/23_documents_populated.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`34` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Ultra-clean single-line document rows, owner grouping (`Jordan (You)`), crisp `+ Add a Form`, consistent blue `1 remaining` pill matching `Guided Interview`!

### 25_forms_f1040
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/25_forms_f1040.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/25_forms_f1040_full.png`
- **Metrics:** `1480×960` (`scrollH=3642px`) · overflow=`0px` · inputs=`0` · buttons=`120` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Night-and-day R1 fix! Zero `COMPUTED` badge soup, `126` internal worksheets cleanly hidden (table starts straight on `us.f1040.l1a W-2 wages`), `role="columnheader"` fixed (`axe(0)`). Two structural polish gaps remain.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `R2-19`:** **4-row ungrouped form tab strip mixes Federal and California forms (recurs on `26`, `27`).** 14 flat text tabs wrap awkwardly across 4 lines. *Fix:* Group into `Federal` and `State (CA)` rows or a compact form picker `<select>`.
  2. **`🟡 P2` · `T3` · `B` — `R2-20`:** **Five identical `"Filing status checkbox"` descriptions at bottom of `25_forms_f1040_full.png` omit which status each row represents.** Users must decode `us.f1040.l0.filing.mfj` vs `.hoh`/`.mfs`/`.qss`/`.single` from the raw monospace ID. *Fix:* Label `"Filing status — Married filing jointly"`, etc. (mirroring CA Form 540 `l1`–`l5`!).

### 26_forms_explain_drawer
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/26_forms_explain_drawer.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/26_forms_explain_drawer_full.png`
- **Metrics:** `1480×960` (`scrollH=3642px`) · overflow=`0px` · inputs=`0` · buttons=`120` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Clicking row 1 now opens **`W-2 wages $92,000.00`** (`us.f1040.l1a`) with clean formatted citations (`Form 1040 (2025) pp.1-2 · i1040 (2025) pp.22-40,60-65`)! Inherits `R2-19`.
- **Findings:**
  1. **`🔵 P3` · `T3` · `A` — `R2-33`:** **`INPUTS (1)` echoes `us.w2.0.box1` twice (title and subtitle).** Show human title (`"W-2 Box 1 · Summit Civic Systems"`) above monospace `us.w2.0.box1`.

### 27_forms_ca540
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/27_forms_ca540.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/27_forms_ca540_full.png`
- **Metrics:** `1480×960` (`scrollH=3119px`) · overflow=`0px` · inputs=`0` · buttons=`108` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Verified R1 `P0 #1` FIXED!** All payout lines (`l97` `Overpaid tax` `$2,406.00`, `l98` `Amount applied to next year's estimated tax` `$0.00`, `l99` `Available overpayment (before voluntary contributions)` `$2,406.00`, `l110` `Total voluntary contributions` `$0.00`, `l115` `California refund or no amount due` `$2,406.00`) are accurate and unmistakable; duplicate `l1`–`l5` rows removed (`64` clean lines). Inherits `R2-19` (4-row tab strip).

### 28_review_populated
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/28_review_populated.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`35` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Jump targets unified (`Step 5 · Health Coverage` on both card & sidebar) and `.filter-tabs` ARIA fixed (`axe(0)`). However, main Review and the sidebar now disagree on severity right beside each other!
- **Findings:**
  1. **`🟠 P1` · `T4` · `A` — `R2-01`:** **Contradictory severity badges side-by-side: Main Review shows `UNSUPPORTED` (purple) while Sidebar `AUDIT CHECK` shows `1 remaining` (blue) for the exact same item (recurs on `29`, `d3_dark_review`).** On `29_review_blank`, main shows **`3 BLOCKING ERRORS` + `1 UNSUPPORTED`** while 30px away the sidebar shows calm blue **`4 remaining`**. Novices cannot tell whether their return has a real blocker or a normal unanswered step. *Fix:* Drive both Review cards and `InspectorPane` from a single severity classification (and keep unanswered upcoming steps calm blue `"remaining"` everywhere — including Review — until the user tries to export).
  2. **`🟡 P2` · `T2` · `A` — `R2-21`:** **Disabled `Compare Return` contrast + raw citations placed *above* headlines + active `Proceed to Export PDF →` beside `"Resolve 1 item above"` (recurs on `29`, `38`, `p6_high_income_review`).** `Compare Return` renders pale washed-out blue with no tooltip explaining why it's disabled (enter a path first); citations visually outrank the human action headline. *Fix:* Put plain-English headline on line 1, citation beneath, use muted neutral styling + reason hint for disabled `Compare Return`, and label `Proceed to Export PDF →` clearly (e.g., `"Preview Export →"` when blocked).

### 29_review_blank
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/29_review_blank.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`39` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Clean KPI strip and jump buttons, `axe(0)`. Inherits `R2-01` (`3 errors + 1 unsupported` vs `4 remaining`), `R2-07` (`Refund $0.00` vs `Enter income`), and `R2-21`.

### 30_export_ty2025_and_1040x
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/30_export_ty2025_and_1040x.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`33` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — **MASSIVE R1 improvement!** Zero stretched `878px` buttons, `Optional nonresident / part-year blank PDFs (2)` collapsed cleanly, **`Amend Return (Form 1040-X)`** collapsed cleanly (`Optional — only needed if changing an already-filed return`), crisp `Export will be refused until the 1 open Review item is resolved.` note! One real tax-accuracy display bug remains.
- **Findings:**
  1. **`🟠 P1` · `T3` · `A` — `R2-02`:** **`ExportView.svelte:76` falsely green-checks `Schedule B (Form 1040)` when taxable interest is only `$1,250.00` (below the `$1,500` IRS threshold), and leaves `Generate Filing Package (PDF)` looking bright blue/enabled directly above `"Export will be refused"`.** Line 76 checks `if (hasInterestOrDividendDocs)` instead of checking whether `Schedule B` is actually required (`> $1,500`). *Fix:* Gate the `Schedule B` checklist item on the actual computed threshold (`> $1,500` interest/dividends or foreign-account Part III yes), and disable or secondary-style `Generate Filing Package (PDF)` when open blocking Review items exist.

### 31_export_ty2026_gated
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/31_export_ty2026_gated.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`30` (disabled=`4`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Huge win!** `Schedule B` no longer green-checked on blank TY2026 return; amber TY2026 Early Preview banner clear; `Amend Return (Form 1040-X)` neatly collapsed.
- **Findings:**
  1. **`🔵 P3` · `T2` · `D` — `R2-34`:** **Disabled `"PDF Export Locked (TY2026 Preview)"` button keeps saturated sky-blue fill.** Muted neutral surface + lock icon reads unmistakably disabled.
  - *Also inherits:* `R2-07` (`Refund $0.00` in ledger vs `Enter income` pills).

### 32_state_california
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/32_state_california.png`
- **Metrics:** `1480×960` (`scrollH=988px`) · overflow=`0px` · inputs=`2` · buttons=`56` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — `California filing status` is now a clean `<select>`! Minor cross-state drift and crude stepper remain.
- **Findings:**
  1. **`🟡 P2` · `T4` · `A` — `R2-22`:** **State residency UX drift across CA/NY/IL + premature `"<State> resident return"` header (recurs on `32`, `32b`, `33`, `34`).** `32` still uses stacked radio bars for residency while NY (`33`) & IL (`34`) use inline horizontal pills; all three print `"California/New York/Illinois resident return"` *before* residency is chosen; CA `Number of qualifying California dependents` still uses a crude `- 0 +` stepper without noting Step 3 sync; `32`'s bottom footer buttons sit 28px below the 960px fold (`scrollH=988px`). *Fix:* Unify residency pickers as inline horizontal pills, use neutral `"California State Return"` header until selected, and tighten CA vertical padding slightly to fit inside `960px`.
  - *Also inherits:* `R2-07`.

### 32b_state_ca_credits
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/32b_state_ca_credits.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`3` · buttons=`50` (disabled=`3`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Plain-English CalEITC/YCTC labels are awesome (zero `ftb3514` / `ftb3506` raw jargon!). However, layout pairing and gating need polish.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `R2-23`:** **Un-gated CalEITC follow-ups + unrelated Child Care credit paired next to `Skip CalEITC?` + raw `- 0 +` steppers.** On row 1, `Number of qualifying persons for California Child & Dependent Care Credit` sits awkwardly beside `Skip California Earned Income Tax Credit (CalEITC)?`, while all 5 CalEITC/YCTC questions show immediately before answering `Skip?` (and stack single-column leaving ~420px empty right space). *Fix:* Gate CalEITC follow-ups behind `Skip === false` (matching Federal `14b`), separate Child & Dependent Care under its own hairline subheading, and explain that qualifying persons sync from Federal Step 3/Form 2441.
  - *Also inherits:* `R2-07`, `R2-22`.

### 33_state_new_york
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/33_state_new_york.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/33_state_new_york_full.png`
- **Metrics:** `1480×960` (`scrollH=1281px`) · overflow=`0px` · inputs=`4` · buttons=`60` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Inline residency pills look sharp, but novices still face unexplained NY form codes and no school district code lookup helper.
- **Findings:**
  1. **`🟡 P2` · `T3` · `B` — `R2-24`:** **NY `(Item E)` / `(Item E(1))` jargon, no `3-digit school district code` lookup hint, and premature `0 of 35` NYC/Yonkers count.** Ordinary NY filers cannot recall their 3-digit school district code without Googling; `0 of 35 answered` under `NYC & Yonkers Local Taxes` scares non-NYC filers before answering Yes to NYC/Yonkers residency; gray `$0.00` placeholder sits on mandatory use tax. *Fix:* Add a plain-English hint/link for NY school district codes, tuck `(Item E)` into secondary text, and hide the `0 of 35` count until NYC/Yonkers residency is `Yes`.
  - *Also inherits:* `R2-07`, `R2-12` (orphan `New York Deductions & Modifications` card on row 2), `R2-22`, `R2-30` (orphan `(i)` under `Sales or compensating use tax owed`).

### 34_state_tier2_il
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/34_state_tier2_il.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`2` · buttons=`50` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — **Hardcoded California HSA subtitle fixed!** Still has minor wording/truncation polish.
- **Findings:**
  - *Inherits:* `R2-07`, `R2-22` (premature `"Illinois resident return"` header; premature truncated `"Illinois full-year resident Form IL-1040 is supported; part-year and nonresident..."` sidebar note before residency is chosen; statement-style Yes/No labels missing `?`).

### p1_single_health_step
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p1_single_health_step.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`4` · buttons=`36` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Spotless!** `us.w2.0.box14` completely gone; calm `1 remaining` pill; crisp plain-English HDHP options. Inherits `R2-08` (`Step 1 of 5` above `5. Health Coverage`).

### p1_single_w2_editor
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p1_single_w2_editor.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p1_single_w2_editor_full.png`
- **Metrics:** `1480×960` (`scrollH=1233px`) · overflow=`0px` · inputs=`26` · buttons=`60` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Verified R1 `P0 #3` FIXED!** `CA SDI` cleanly accepted with zero amber banner, all box labels wired (`axe(0)`), no sticky overlap in `_full.png`. One minor truncation remains.
- **Findings:**
  1. **`🟡 P2` · `T2` · `A` — `R2-25`:** **W-2 Box 12 `<select>` still truncates `"DD — Cost of employer-sponsor"` mid-word.** Widen the code column (`+60px` / `min-width: 320px`) so the full IRS code meaning reads cleanly without opening the dropdown.

### p2_family_child_dep
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p2_family_child_dep.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p2_family_child_dep_full.png`
- **Metrics:** `1480×960` (`scrollH=1426px`) · overflow=`0px` · inputs=`10` · buttons=`66` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Massive R1 win! `Review & Audit` dropped from `9` → `3`, `us.1099-div.0.owner` gone, duplicate Form 1116 row gone! Great age-tailoring (age 7 hides `Full-time student` and selects `Full year (12 months)`).
- **Findings:**
  1. **`🟡 P2` · `T3` · `A` — `R2-26`:** **`Relationship to you` `<select>` displays completely blank on `p2_family_child_dep` instead of `"Select…"` or the child's saved relationship.** Check fixture/option value mapping so an unselected or non-matching value always shows `"Select…"`.
  - *Also inherits:* `R2-08`, `R2-09` (single-column stack below `Citizenship`), `R2-10`.

### p2_family_1099div
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p2_family_1099div.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p2_family_1099div_full.png`
- **Metrics:** `1480×960` (`scrollH=1168px`) · overflow=`0px` · inputs=`17` · buttons=`55` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Verified R1 `P0 #2` FIXED!** `Belongs to: Joint (Both)` no longer triggers any error or raw ID leak! Added crisp `"Already included in Box 1a (subset, not added on top)."` cue under Box 1b and simplified heading to `FOREIGN TAX CHECK (BOX 7)`. *(Tiny polish: `Refundable excess withholding` and `Related-payment withholding` remain slightly technical, though their inline hints clarify `"$0.00 if none"`.)*

### p3_investor_1099b
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p3_investor_1099b.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`45` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Crisp noncovered RSU UX: explicit `<select>` label (`axe(0)`), clear `role="switch"` toggle (`No — Noncovered security`), intentional dual lot-verification checkboxes (no `Confirm both` shortcut).

### p3_investor_crypto_modal
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p3_investor_crypto_modal.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p3_investor_crypto_modal_full.png`
- **Metrics:** `1480×960` (`scrollH=1021px`) · overflow=`0px` · inputs=`21` · buttons=`44` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Now properly captured open! `CapitalSaleDialog` (`Add crypto sale`) is super crisp: live `Computed gain / (loss): $0.00`, `MM/DD/YYYY or Various` date hints, clear `Selling / network fees` hint, and behind the modal the amber `1 noncovered Fo…` notice explains why the unverified 1099-B is excluded. Two small consistency tweaks:
  - **Findings:** `CapitalSaleDialog.svelte:232` still shows **`✓ Verify both`** shortcut — contradicting the intentional policy on `p3_investor_1099b` where `Confirm both` was removed so humans attest individually (Disp. `A`, minor inconsistency); `Holding period` sits alone on row 3 (`Asset type` + `Holding period` on one row saves vertical height); and `Form 8949 Part I, Box I` in the modal header subtitle reads as insider tax jargon for crypto novices. *(Folded into Action Plan under `CapitalSaleDialog` polish.)*

### p4_landlord_schc_naics
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_schc_naics.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_schc_naics_full.png`
- **Metrics:** `1480×960` (`scrollH=1317px`) · overflow=`0px` · inputs=`43` · buttons=`366` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Best-in-class modal craft! Zero `stretchedButtons` auto-flag, plain-English search prompt, smart `"SUGGESTED FOR 'WEB DESIGN'"`, clean `999000 (Unclassified)` fallback. Behind modal inherits `R2-30` (orphan `(i)` on `Line 21` / `Line 20b` / `Part V`).

### p4_landlord_rental_dep_modal
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_rental_dep_modal.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_rental_dep_modal_full.png`
- **Metrics:** `1480×960` (`scrollH=1692px`) · overflow=`0px` · inputs=`46` · buttons=`78` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Verified R1 date-format fix (`MM/DD/YYYY`)!** Live building basis + deduction preview, clean `27.5-yr GDS` vs `30-yr ADS` toggle, crisp `Converted from a personal home?` rule; behind it `Property type (1-8)` is now a crisp `<select>`. Inherits `R2-28` (`"E.G. CA"` uppercase placeholder).

### p4_landlord_help_popover
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_help_popover.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p4_landlord_help_popover_full.png`
- **Metrics:** `1480×960` (`scrollH=1692px`) · overflow=`0px` · inputs=`36` · buttons=`75` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Gold-standard plain-English help copy AND humanized citation footer (`IRS Schedule E (2025) · IRS Schedule E Instructions (2025) pp.1-12 · IRS Pub. 527 (2025)`). However, the popover still physically covers the `In the U.S.` / `Foreign country` radio buttons it explains! *Fix:* Flip placement to the right of the `(i)` trigger when space allows (so the user can read while selecting). *(Also tiny row polish: `Domestic depreciation deduction (27.5-yr GDS, Line 18)` wraps 2 lines lowering its `$0.00` box in `_full.png`.)*

### p5_retiree_1099r_rollover
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p5_retiree_1099r_rollover.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`10` · buttons=`44` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Spotless R1 remediation!** Standard `.t4a-checkbox` on `IRA / SEP / SIMPLE box checked` (Rule 5), calm **`Direct rollover (Code G) — generally not taxable when Box 2a is $0.`** reassurance, narrowed `Box 15 State` (`CA`), explicit `<select>` label (`axe(0)`).

### p6_high_income_eic
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p6_high_income_eic.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`0` · buttons=`32` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Standout novice-saving UX!** Calm emerald banner: `"Your income ($433,500.00) is above the 2025 Earned Income Credit limit ($26,214.00), so EIC does not apply to your return — nothing needed here."` with clean collapsed `▸ Show Earned Income Credit (EIC) questions anyway` override! *(Use this exact pattern to fix `R2-15` on `14b`!)*

### p6_high_income_hsa
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p6_high_income_hsa.png`
- **Metrics:** `1480×960` (`scrollH=1017px`) · overflow=`0px` · inputs=`3` · buttons=`37` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Awesome amber guidance banner (`"Your IRS HSA contribution limit is currently $0 because HDHP coverage isn't set yet."` + `Open Step 5: Health Coverage →`) and clean `axe(0)` contrast! Minor box-in-box nesting & repetition inside the card: `Your HSA account value on December 31 (Form 5498-SA Box 5)` sits in a bordered amber mini-card inside the bordered `YOUR HSA` card (`UI_GUIDELINES.md` Rule 3) and repeats `"HSA excess contribution detected — confirm HDHP coverage in Step 5..."` word-for-word from the sidebar. *Fix:* Flatten to a left accent rule + hairline divider and shorten the inline helper.

### p6_high_income_ca_credits
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/p6_high_income_ca_credits.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`3` · buttons=`34` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Stellar CalEITC pre-screening!** `"Your California AGI ($437,800.00) is above the 2025 CalEITC income limit ($32,900.00) — California Earned Income Tax Credit (FTB 3514) does not apply."` *(Two subtle notes: `California` sidebar icon displays a green checkmark even though CA AGI `$437,800` differs from Federal AGI `$433,500` by `$4,300` — adding a tiny 1-line note `"California taxes HSA contributions"` would delight Bay Area filers! Also same raw `- 0 +` stepper on Child & Dependent Care qualifying persons.)*

### p6_high_income_review
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/p6_high_income_review.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/p6_high_income_review_full.png`
- **Metrics:** `1480×960` (`scrollH=1307px`) · overflow=`0px` · inputs=`1` · buttons=`43` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Fail** — **Highest-impact cluster of remaining defects in Round 2!** Persona 6's complex return immediately surfaces 3 real `🟠 P1` bugs that ordinary high-income filers would stumble right into:
- **Findings:**
  1. **`🟠 P1` · `T3` · `A` — `R2-03`:** **Broken `Jump to Fix →` dead-end on `Form 8960 line 9b` (`INFO` card #6) routes straight to `Step 1 · About You`!** A taxpayer clicking `Jump to Fix →` on a Net Investment Income Tax (`Form 8960`) state-tax allocation note lands on **Name / SSN / Mailing Address**! *Fix:* Map `us.f8960.*` diagnostics in `resolveFactTarget()` / `describeDiagnosticLocation()` to `Other Taxes → Investments / Form 8960` (or hide `Jump to Fix →` on pure `INFO` cards with no guided input).
  2. **`🟠 P1` · `T3` · `B` — `R2-04`:** **Raw source ID `irs.blank.f8889.2025 p.1` + concatenated typo `p.8line 43` (plus raw `i1116 (2025)`, `i5329 (2025)`, `i8960 (2025)`) leak through `app/src/lib/util/citation.ts:118` (`formatCitation`).** Originates from `crates/t4a-fed-2025/src/rules/f8889.rs:3` (immutable — **do NOT edit `t4a-fed-2025`**!). *Fix:* Update `formatCitation()` to map `irs.blank.f8889.*`, `i1116`, `i5329`, and `i8960` into human-readable titles (`"IRS Form 8889"`, `"IRS Form 1116 Instructions"`, etc.) and preserve whitespace between `p.8` and `line 43`.
  3. **`🟠 P1` · `T3` · `C` — `R2-05`:** **Opaque tax-attorney jargon & backwards phrasing in `INFO` and `ERROR` headlines + mismatched `7` vs `6` counts.**
     - `"Form 8960 line 9b allocates the deducted income taxes by the ratio of line 8 to AGI, the method the IRS illustrates; enter an allocation to use another reasonable method or to add investment property taxes"` — unintelligible to a non-CPA!
     - `"Enter first-day eligible coverage (none includes Medicare/disqualifying coverage)"` — `"none includes Medicare"` reads ambiguously backwards (means *"choose 'None' if you had Medicare or other non-HDHP coverage"*).
     - `TOTAL ITEMS: 7` (with `BLOCKING ERRORS: 2`, `UNSUPPORTED SCOPE: 4`, `WARNINGS: 0`) omits the `Info (1)` KPI card AND disagrees with `"Resolve 6 items above before generating a paper filing package"` + sidebar `"2 errors | 4 unsupported"` (`View all (7)`).
     *Fix:* Rewrite both messages in calm plain English in `t4a-session` / `sanitizeDiagnosticMessage()` (never `t4a-*-2025`), add an `INFO` KPI count (or exclude `INFO` from `TOTAL ITEMS`), and harmonize header/footer counts.
  - *Also inherits:* `R2-21` (citations above headlines, washed-out disabled `Compare Return`, active `Proceed to Export PDF →`).

### d1_dark_income_hub
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/d1_dark_income_hub.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`44` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Studio-grade dark mode!** Deep slate hierarchy, crisp emerald entered states, `axe(0)`, dark `Save return` footer button. Inherits `R2-12` (`3+2` orphan grid & bare `Mark completed`).

### d2_dark_documents_w2
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/d2_dark_documents_w2.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/d2_dark_documents_w2_full.png`
- **Metrics:** `1480×960` (`scrollH=1145px`) · overflow=`0px` · inputs=`25` · buttons=`58` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Verified R1 dark-mode contrast fix!** `.btn-done` (`Done`) now renders razor-sharp dark ink (`#0b1120`) on sky blue (`#38bdf8`), zero sticky overlap in `_full.png`, `axe(0)`.

### d3_dark_review
- **Screenshot:** `app/test-results/uxaudit/audit_gemini_r2/shots/d3_dark_review.png`
- **Metrics:** `1480×960` · overflow=`0px` · inputs=`1` · buttons=`35` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — **Verified R1 dark-mode `.ready-warning-note` contrast fix!** Crisp bright amber `#fbbf24` text, sleek surfaces, `axe(0)`. Inherits `R2-01` (main `UNSUPPORTED` purple vs sidebar `1 remaining` blue) and `R2-21`.

### 35_mobile_welcome
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/35_mobile_welcome.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/35_mobile_welcome_full.png`
- **Metrics:** `390×844` (`scrollH=1273px`) · overflow=`0px` · inputs=`57` · buttons=`7` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Clean `>= 44px` touch checkbox rows (`axe(0)`), crisp fade gradient, single `Open Return File` CTA, zero Windows path leak, zero overflow. Inherits `R2-06` (`Open Return File` above `File Path` + fresh-launch history).

### 36_mobile_personal_step2
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/36_mobile_personal_step2.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/36_mobile_personal_step2_full.png`
- **Metrics:** `390×844` (`scrollH=1445px`) · overflow=`0px` · inputs=`5` · buttons=`36` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — **Huge mobile win!** Clean single breadcrumb (`Personal & Family`), horizontal scrollable stepper with right fade (no more 3-row pill sprawl!), calm `US Enter income` / `CA Enter income` pills, crisp bottom nav bar. *(Note: `_full.png` draws `position: fixed` bottom nav mid-image as a Playwright screenshot artifact — live viewport shot is clean.)* Inherits `R2-08` (`Step 1 of 5` above `2. Life Events`) and `R2-30` (orphan `(i)` wraps under `"December 31, 2025?"`).

### 37_mobile_income_hub
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/37_mobile_income_hub.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/37_mobile_income_hub_full.png`
- **Metrics:** `390×844` (`scrollH=1735px`) · overflow=`0px` · inputs=`1` · buttons=`28` (disabled=`1`) · `axe(0)` · `[clean]`
- **Verdict:** **Pass** — Crisp breadcrumb (`Wages & Income`), effortless single-column thumb cards, consistent `"0 added"` on Schedule C, zero overflow. *(Minor parity note: `"I'll choose what applies" | "Walk me through everything"` mode toggle present on desktop `10` is still omitted on mobile `37`.)*

### 38_mobile_review
- **Screenshots:** `app/test-results/uxaudit/audit_gemini_r2/shots/38_mobile_review.png`, `app/test-results/uxaudit/audit_gemini_r2/shots/38_mobile_review_full.png`
- **Metrics:** `390×844` (`scrollH=1395px`) · overflow=`0px` · inputs=`1` · buttons=`19` (disabled=`2`) · `axe(0)` · `[clean]`
- **Verdict:** **Warn** — Crisp `2×2` KPI strip, clean breadcrumb (`Review & Audit`), easy full-width thumb buttons, zero overflow. Inherits `R2-21` (washed-out disabled `Compare Return`, raw citation above headline, clipped Windows `C:\...\return-2024.t4a or return-2` placeholder in `_full.png`, active `Proceed to Export PDF →`).

---

## Systemic Root-Cause Matrix (Track 4)

Grouping all 34 unique Round-2 findings under the shared primitives in `docs/UX_AUDIT_PROFILE.md` §5:

| Shared Primitive / File | Canonical Findings | Affected Screens | Systemic Root Cause | Unified Batch Fix |
| --- | --- | --- | --- | --- |
| **`InspectorPane.svelte` / `ReviewView.svelte` / `FormsView.svelte` / `ExportView.svelte`** | `R2-01`, `R2-02`, `R2-19`, `R2-20`, `R2-21`, `R2-33`, `R2-34` | `25`–`31`, `p6_high_income_review`, `d3`, `38` | `Review` vs `Sidebar` disagree on severity (`UNSUPPORTED` vs `remaining`); `ExportView.svelte:76` checks doc presence instead of `$1,500` Schedule B threshold; `FormsView` keeps 4-row ungrouped tab strip & 5× identical `"Filing status checkbox"`; disabled `Compare Return` & TY2026 lock buttons lack clear disabled chrome; raw citations sit above diagnostic headlines; `INFO` KPI card omitted from `TOTAL ITEMS: 7` strip. | Unify Review/Sidebar severity & KPI counts; gate Schedule B checklist on `> $1,500` threshold; group `FormsView` tabs by jurisdiction & name each filing status checkbox; demote citations below headlines; style disabled buttons neutrally with reason tooltips. *(Disp. `A`/`B`/`D`)* |
| **`app/src/lib/util/citation.ts` + `crates/t4a-session` diagnostics** | `R2-03`, `R2-04`, `R2-05` | `p6_high_income_review` | `formatCitation()` misses `irs.blank.f8889.2025`, `i1116`, `i5329`, `i8960` and strips space (`p.8line 43`) from immutable `t4a-fed-2025/src/rules/f8889.rs:3`; `resolveFactTarget()` falls back `Form 8960 line 9b` to `Step 1 · About You`; `INFO`/`ERROR` headlines use dense CPA wording (`"none includes Medicare"`). | Add missing citation mappings + space guard in `citation.ts`; route `us.f8960.*` properly (or hide `Jump to Fix` on `INFO`); rewrite Form 8960 & HSA headlines in `t4a-session` (**never** `t4a-*-2025`). *(Disp. `B`/`C`)* |
| **`TopicHub.svelte` / `PersonalWizard.svelte` / `IncomeHub.svelte` / `WelcomeView.svelte`** | `R2-06`, `R2-07`, `R2-08`, `R2-11`, `R2-12`, `R2-13`, `R2-14`, `R2-15`, `R2-16`, `R2-22`, `R2-27`, `R2-29` | `01`–`14`, `14b`, `14d`, `17`, `32`–`34`, `p1`–`p2`, `p6_high_income_hsa`, `35`–`37` | `Step 1 of 5 · Personal & Family` conflicts with inner Steps 2–5; `Open Return File` above `File Path` + fresh-launch history; `LIVE RETURN LEDGER` `$0.00` vs top-bar `Enter income`; orphan grids (`2+2+1`, `3+2`, `3+3+3+1`, `3+1`); `14b` auto-skips EIC silently; `14` & `14d` omit `$4,100` W-2 SALT note; `14d` missing `▸` chevron; `17` shows `$0.00` HSA limit before Step 5; stacked cards in `14b`/`17`/`p6_hsa`; CA vs NY/IL residency picker drift & premature `"<State> resident return"` header. | Rename stage header `"Section X of 5"`; reorder/consolidate Welcome file opener; hide `$0.00` Refund before income; rebalance grids; reuse `p6` EIC banner on `14b`; add W-2 source cue on `14`/`14d`; add `▸` to `CharityTopic.svelte:417`; clarify pre-Step-5 HSA limit; flatten stacked mini-cards to hairlines; unify CA/NY/IL residency pills & dynamic headers. *(Disp. `A`/`D`)* |
| **`QuestionRenderer.svelte` / `RepeatGroupList.svelte` / `InfoPopover.svelte`** | `R2-09`, `R2-26`, `R2-30` | `05`–`07`, `15`, `17`, `19`, `32b`, `33`, `p2`, `p4`, `36` | Short Yes/No questions stack single-column leaving ~420px dead right space; trailing `(i)` icons wrap orphaned onto line 2; `p4_landlord_help_popover` covers its own radio buttons; `Relationship` select renders blank on `p2_family_child_dep`. | Pair concise Yes/No questions 2-up (`span 6`) on desktop; bind `last-word + (i)` with `nowrap`; anchor `InfoPopover` to right/side when space permits; verify `p2` `Relationship` empty fallback renders `"Select…"`. *(Disp. `A`/`D`)* |
| **`DocumentsView.svelte` / `CapitalSaleDialog.svelte`** | `R2-25` *(+ `CapitalSaleDialog` `Verify both` / row layout)* | `p1_single_w2_editor`, `p3_investor_crypto_modal` | W-2 Box 12 `<select>` clips `"DD — Cost of employer-sponsor"`; `CapitalSaleDialog.svelte:232` keeps `Verify both` contradicting `1099-B` policy. | Widen Box 12 `<select>` (`min-width: 320px`); align `CapitalSaleDialog` verification UX with `1099-B` & pair `Asset type` + `Holding period` on one row. *(Disp. `A`)* |
| **`guided.ts` / `RetirementContribTopic.svelte` / `boxLabels.ts`** | `R2-10`, `R2-17`, `R2-18`, `R2-23`, `R2-24`, `R2-28`, `R2-31`, `R2-32` | `03`, `07`, `14e`, `18`, `20`, `21`, `32b`, `33` | `'elected deductible'` phrasing in `14e`; `F8283 input deduction` / `Nol deduction` in Advanced Search; un-gated CalEITC follow-ups on `32b`; NY `Item E`/`3-digit school district code` & premature `0 of 35`; Step 3 support-test wording; `"E.G. CA"` uppercase placeholder; minor sidebar/1116 wording drift. | Clean up plain-English copy in `guided.ts` & `RetirementContribTopic.svelte:100`; gate `32b` CalEITC follow-ups behind `Skip === false`; add NY school district hint; lowercase `"e.g. CA"`. *(Disp. `B`)* |

---

## Prioritized Action Plan (Ordered by User Impact ÷ Effort)

| Priority | Batch Fix | Severity | Disp. | Target Files | Verification Gate |
| :---: | --- | :---: | :---: | --- | --- |
| **1** | **Fix `formatCitation()` (`irs.blank.f8889.2025`, `p.8line 43`, `i1116`/`i5329`/`i8960`), `Form 8960` jump target (off `Step 1`), & plain-English P6 Review headlines + `7` vs `6` KPI count** | `🟠 P1` | `B`/`C` | `app/src/lib/util/citation.ts`, `crates/t4a-session` (**not `t4a-*-2025`**), `ReviewView.svelte` | Unit tests + re-sweep `p6_high_income_review` |
| **2** | **Gate `ExportView.svelte:76` `Schedule B` checklist on `$1,500` threshold & unify `Review` vs `Sidebar` severity badge** | `🟠 P1` | `A` | `ExportView.svelte`, `ReviewView.svelte`, `InspectorPane.svelte` | Vitest + re-sweep `28`, `29`, `30` |
| **3** | **Fix `14b` silent EIC skip banner, `17` pre-Step-5 `$0.00` HSA limit, `14d` missing `▸` chevron, `14e` `'elected deductible'`, & `14`/`14d` W-2 SALT note** | `🟡 P2` | `A`/`B` | `FamilyCreditsTopic.svelte`, `HsaTopic.svelte`, `CharityTopic.svelte`, `RetirementContribTopic.svelte`, `TopicHub.svelte` | Re-sweep `14`, `14b`, `14d`, `14e`, `17` |
| **4** | **Rename `"Step 1 of 5"` stage header to `"Section 1 of 5"`, hide blank `$0.00` Refund in Ledger, widen W-2 Box 12 `<select>`, & group `FormsView` tabs + label 5× `"Filing status checkbox"` rows** | `🟡 P2` | `A`/`B` | `PersonalWizard.svelte`, `InspectorPane.svelte`, `DocumentsView.svelte`, `FormsView.svelte` | Re-sweep `03`–`09`, `25`, `p1_single_w2_editor` |
| **5** | **Pair 2-up Yes/No grids (`R2-09`), bind trailing `(i)` with `nowrap` (`R2-30`), flip `InfoPopover` away from radios, rebalance orphan hub grids, & fix `01` Welcome opener/history** | `🟡 P2` / `🔵 P3` | `A`/`D` | `QuestionRenderer.svelte`, `InfoPopover.svelte`, `WelcomeView.svelte`, `IncomeHub.svelte`, `TopicHub.svelte` | Re-sweep `01`, `05`–`08`, `10`, `14`, `15`, `p4_landlord_help_popover`, `36` |
| **6** | **CA/NY/IL parity (`32`, `32b`, `33`, `34`), `CapitalSaleDialog` `Verify both` alignment, `p2` blank `Relationship`, & `Advanced` search copy polish** | `🟡 P2` / `🔵 P3` | `A`/`B` | `guided.ts`, `CapitalSaleDialog.svelte`, `RepeatGroupList.svelte`, `TopBar.svelte` | Full 59-screen `--scope all` re-sweep targeting **`90+ (A-)`** |
