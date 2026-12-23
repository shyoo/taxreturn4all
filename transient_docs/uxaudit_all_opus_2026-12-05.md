# UX Audit — scope `all` — Opus — 2026-12-05

Independent human-lens `/uxaudit` of the taxreturn4all desktop and mobile app, graded against
[`docs/UX_AUDIT.md`](../docs/UX_AUDIT.md) following [`.claude/skills/uxaudit/SKILL.md`](../.claude/skills/uxaudit/SKILL.md).
This was an audit-only run: no application, Rust, CSS or test code was changed.

## Header

| Field | Value |
| --- | --- |
| Date | 2026-12-05 (local), sweep `generatedAt` 2026-12-06T07:45Z |
| Branch / commit | `warmstart/t1471-you-are-an-independent-senior-ux-auditor` @ `99f33ee60` (`feat(uxaudit): add /uxaudit skill…`, on top of `83d38312a`) |
| Auditor / model | `claude-opus-5-5 (medium)` |
| Scope | `all` |
| Sweep command | `node app/scripts/uxaudit_sweep.mjs --scope all --build --out app/test-results/uxaudit/opus_run` |
| Sweep result | 37/37 screens captured (34 desktop 1480×960, 4 mobile 390×844 — `35`–`38`), 53 PNGs (37 viewport + 16 `_full`), 8 screens auto-flagged, `pageErrors` 0 and `consoleErrors` 0 on every screen, horizontal `overflow` 0px on every screen |
| Interactive spot-checks | `UXAUDIT_STATE_FILE=app/test-results/uxaudit/opus_browser.json node app/scripts/uxaudit_browser.mjs …` (each session ended with `stop`): dark mode on Review and Personal Step 2, the help popover, the Save dialog, Jump to Fix for all 4 blank-return diagnostics, typing into a computed Schedule E line, Advanced Search for "estimated", Generate on a TY2026 return, and the mobile `Sections` drawer |

> [!NOTE]
> **The first sweep without `--build` failed.** The sweep reused a stale `app/build` from 2026-11-21 whose
> `#tax-year-select` had only the `2025` option, so `selectOption('2026')` timed out after
> `01_welcome_ty2025`. The skill says the sweep "builds `app/build` … automatically if needed", but it
> did not detect the stale bundle. All results below come from the second run with `--build`
> (tooling note, disposition `A`/tooling, not counted as a product finding).

## Overall Scorecard

| Pass | Dimension | Max | Score | Basis |
| --- | --- | --- | --- | --- |
| Pass 1 | Mechanical & Layout Health | 15 | **10** | No page or console errors, no horizontal overflow. But the mobile Review cards and primary CTA are clipped (probe: 5 clipped elements), Forms View line-ID pills overlap the description column on every row, the Advanced Search drawer is see-through, and labels are duplicated on Education. |
| Pass 2 | Visual Pixel Inspection | 20 | **15** | A calm, consistent card system in light and dark mode, with tabular numerals in the ledger. Lost points: transparent Advanced drawer, overlapping Forms View rows, a 40-question dependent wall, cramped Quick Jump rows, and mobile header chrome that uses about 150px of the 844px viewport. |
| Pass 3 | Taxpayer Comprehension (Rule 0) | 20 | **10** | Personal Wizard copy is strong (plain English, cited help popovers). Topic screens fall back to labels generated from fact IDs (`Schedule A taxes income`, `Foreign tax has no line12 reductions`, `Capital k1 long`, raw `schd_l7`), and so do Forms View, CA/NY residency options and AI-intake JSON. |
| Pass 4 | Progressive Disclosure & Gating | 20 | **12** | The death-date toggle and MFS-only gating are correct. Failures: dependent rows show every tiebreaker and Form 8332/2120 question at once, Schedule E Property-A inputs show with zero properties, "Entered" badges appear on untouched topics, and topic cards promise fields they do not ask for (HSA coverage, estimated payments). |
| Pass 5 | Flow, Navigation & Actionability | 15 | **9** | Jump to Fix lands on the right screen 4/4 and the refund meter updates live. But federal estimated payments can only be entered in the Advanced drawer, the Why? drawer shows no citation and stays open across tabs, computed inputs silently revert typed values, the TY2026 export gate appears only after a click (with a raw `graph error:` prefix), and the sidebar highlights two sections after a jump. |
| Pass 6 | Cross-Screen Consistency | 10 | **6** | Section names drift (`Review & Audit` / `Review & Diagnostics`, `Export PDF` / `Export PDF Package` / `Export Official PDF`), Illinois shows as `IL`, money shows as both `$31500.00` and `$31,500.00`, CA/NY/IL handle residency and filing status three different ways, and Quick Jump lists New York on a US+CA return. |
| **Total** | | **100** | **62** | |

- **Letter grade: D (62/100)** — "Significant friction; ordinary filers would stall or misread questions."
- **Hard-cap check:** 1 unresolved blocker → cap C (≤ 79); 31 broken/misleading findings (≥ 3) → cap B- (≤ 82). The arithmetic total (62) is already below both caps, so the grade stays **D**.
- **Visual inspection:** all 53 PNGs under `shots/` were opened. The three 9041px-tall Forms View `_full` captures were also cropped to read individual rows.
- **Severity counts (findings only):** blocker **1** · broken/misleading **31** · confusing/cluttered **45** · polish **21** — 98 findings (matches `uxaudit_coverage_check.mjs`: 1 · 31 · 45 · 21).

Severity markers used on findings below (and only there, so the coverage gate's emoji counts equal the
finding counts): red circle = blocker · orange circle = broken/misleading · yellow circle =
confusing/cluttered · blue circle = polish.
Disposition legend: `A` Svelte component/gating · `B` guided taxonomy/wording (`guided.ts`) · `C` session diagnostics /
engine presentation (`t4a-session`, `t4a-*-2026`; ⛔ never the shipped TY2025 math crates `t4a-fed-2025`,
`t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`) · `D` layout/CSS/a11y · `E` owner decision.

> [!IMPORTANT]
> Every fix recommended below is presentation-only: labels, gating, layout, diagnostics wording or
> engine presentation metadata. None of them needs a change to TY2025 tax math. Where a label lives in a
> fact catalog owned by a shipped TY2025 crate, the fix belongs in a presentation overlay (`guided.ts`
> label/help map or the `t4a-session` presentation layer), not in `t4a-fed-2025` / `t4a-ca-2025` /
> `t4a-ny-2025` / `t4a-states-2025`.

---

## Screen-by-Screen Audit

Sweep order is preserved (the sweep captures `29_review_blank` right after the welcome screens).

### 01_welcome_ty2025

- **Inspected:** `shots/01_welcome_ty2025.png`, `shots/01_welcome_ty2025_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics n/a · inputs 57 · buttons 18 (7 disabled)
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** A balanced two-card layout, but the Open Saved Return card leaves ~190px of empty space between the buttons and the offline note. **Pass 3:** The tagline names "Official IRS and California forms" although 52 jurisdictions are offered. **Pass 4:** n/a. **Pass 5:** The primary CTA `Start 2025 Return →` is clear. The disabled sidebar items (Guided Interview … Export PDF) give no hint why they are greyed. **Pass 6:** A top-bar `US Refund: $0.00` pill shows before any return exists.
- *Capture note (not graded):* `01_welcome_ty2025_full.png` shows a different shell from the viewport shot: top tab bar instead of sidebar, an `Unsaved changes` pill, a passphrase field, and no `Browse…` / `Choose .t4a from device`. No height-based media query exists (checked `document.styleSheets`: width-only), so this looks like a sweep artifact. Worth a separate look at the sweep's full-page capture path.

1. 🟡 `A` — **The refund meter shows before a return is open.** Evidence: top bar `US Refund: $0.00` on the Welcome screen (01 and 02, also 35 mobile). An ordinary user reads "$0.00 refund" as a computed result. Fix: hide the meter until a session exists, or show `—` with "Start a return to see your refund".
2. 🟡 `B` — **The hero copy is California-specific.** Evidence: subtitle "Official IRS and California forms computed directly from IRS/FTB primary sources". Fix: "Official IRS and state forms computed from IRS and state primary sources" (or name the selected states dynamically).
3. 🟡 `A` — **The state label presumes residency.** Evidence: checklist option `California Form 540 (Full-year resident)`, while the CA interview later offers Form 540NR (see 32). Fix: label states by name only ("California") and decide 540 vs 540NR in the state interview.
4. 🔵 `D` — **The sidebar nav is disabled with no explanation.** Evidence: greyed `Guided Interview`, `Tax Documents`, `Forms View`, `Review & Audit`, `Export PDF`. Fix: tooltip or caption "Start or open a return first".
5. 🔵 `D` — **Dead zone in the Open Saved Return card** (~190px between `Choose .t4a from device` and the offline note at 1480×960). Fix: top-align the guarantee note or balance the card heights.

### 02_welcome_ty2026

- **Inspected:** `shots/02_welcome_ty2026.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · inputs 46 · buttons 18 (7 disabled)
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** The same layout as 01. A helper line "Additional TY2026 state modules will be added as final state forms release." appears under the list, which is good. **Pass 3:** `2026 (Federal — Early Preview)` is clear, but nothing on the card says PDF export will be blocked for 2026. **Pass 4:** The state list correctly shrinks (Alabama → Alaska → Arizona → California; Arkansas is gone). **Pass 5:** The CTA `Start 2026 Return →` gives no warning that the user can prepare but not print. **Pass 6:** The sidebar header still reads `TY2025 · Federal` while 2026 is selected.

1. 🟡 `A` — **The TY2026 limits are not stated where the year is picked.** Evidence: no preview/export-gate copy near `#tax-year-select` when `2026` is chosen; the gate only appears as an error after Generate (see 31). Fix: an inline notice under the select, e.g. "Preview: calculations work now; official PDFs unlock when the IRS publishes final 2026 forms."
2. 🔵 `A` — **The sidebar year label disagrees with the selection.** Evidence: sidebar header `TY2025 · Federal` while the select shows `2026 (Federal — Early Preview)`. Fix: show "No return open" until Start is pressed.

### 29_review_blank

- **Inspected:** `shots/29_review_blank.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · **diagnostics 4** (3 errors, 1 unsupported) · reviewBadge 4
- **Verdict: Warn**
- **Pass 1:** The UX-003 regression is fixed: 4 deduplicated items, not 196. **Pass 2:** A clear summary row (Blocking 3 / Unsupported 1 / Warnings 0 / Total 4) and filter chips. **Pass 3:** Every card prints raw fact IDs ("Affected identifiers: `ca.filing_status`", `ca.health_coverage.full_year`, `us.filing_status`, `us.taxpayer.marital_status_dec31`); the probe missed them because they are inside `<code>`. **Pass 4:** "Select a valid California filing status" is listed *before* the federal root cause it derives from. **Pass 5:** Jump to Fix lands on the right screen for all 4 items (spot-checked: CA page scrolled to the question, Health → CA page, Filing status → Step 4, Marital → Step 2). The target question is not highlighted or focused (`document.activeElement` = the clicked button). **Pass 6:** The ledger shows `Refund $0.00` for both returns on an empty file.

1. 🟠 `C` — **Raw fact IDs are shown to taxpayers on every diagnostic.** Evidence: `Affected identifiers: ca.filing_status`, `ca.health_coverage.full_year`, `us.filing_status`, `us.taxpayer.marital_status_dec31` (also in 28, 38). Fix: replace with the question's plain label ("California filing status") or move the IDs behind a developer toggle.
2. 🟡 `C` — **Derived diagnostic is shown before its root cause.** Evidence: order is CA filing status → CA health → federal filing status → marital status; the CA error resolves once federal status is chosen. Fix: sort root-cause facts first, and mark derived items "Resolves when you choose your federal filing status".
3. 🟡 `C` — **A routine CA question is labelled "Unsupported".** Evidence: purple `UNSUPPORTED` card "Confirm full-year household health coverage or complete unsupported FTB 3853" on a blank return (persists in 28). An ordinary filer reads "unsupported" as "this app can't do my return". Fix: phrase it as a question to answer ("Did everyone in your household have health coverage all year?"), and keep "unsupported" for the No branch only.
4. 🟡 `A` — **Jump to Fix does not highlight the target.** Evidence: after the click the CA page scrolls to y=185, but focus stays on `BUTTON` and nothing flashes. Fix: focus the target input and add a short highlight ring.
5. 🟡 `E` — **`Proceed to Export PDF →` is fully enabled with 3 blocking errors.** Evidence: the primary blue CTA in the "Ready to produce paper filing package?" card. Fix (owner call): disable it with "Fix 3 blocking errors first", or keep it enabled with a confirm step.
6. 🔵 `C` — **Citations are very broad.** Evidence: `FTB 540 Booklet (2025) pp.12-21, Form 540 lines 6-115`. Fix: narrow to the page/line that governs the specific check.

### 03_personal_step1_about_you

- **Inspected:** `shots/03_personal_step1_about_you.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 4 · inputs 8
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** A good 3-column grid with consistent help icons. **Pass 3:** Plain English throughout; "Is your Social Security number valid for employment?" has a help icon. **Pass 4:** Only the basics are asked. **Pass 5:** `Continue to 2. Life Events →` is clear, and the stepper and breadcrumb agree. **Pass 6:** Consistent with the other steps.

1. 🟡 `C` — **The progress counter counts defaults as answers.** Evidence: "8 of 138 guided questions answered" on a fresh blank return (also 9 of 138/149 on Step 2). Fix: count only facts the user entered or confirmed.
2. 🔵 `A` — **State is free text.** Evidence: `State (2-letter code)` text input. Fix: use a state select (validated and mobile-friendly).

### 04_personal_step2_single

- **Inspected:** `shots/04_personal_step2_single.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 3 · inputs 1
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** Good. **Pass 3:** The help popover (spot-checked in dark mode) explains the Dec 31 rule and the 2025-widow case with a `Source: Pub 501 (2025) p.6` citation. That is a strong pattern. **Pass 4:** The deceased opt-in checkbox is collapsed (UX-001 fix holds). **Pass 5:** CTAs clear. **Pass 6:** OK.

1. 🔵 `B` — **The deceased toggle label mixes two grammatical forms.** Evidence: "Filing for a deceased taxpayer, or did your spouse pass away in 2023–2025?". Fix: "Did you or your spouse pass away, or are you filing for someone who died? (2023–2025)".

### 05_personal_step2_married

- **Inspected:** `shots/05_personal_step2_married.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 4 · inputs 5
- **Verdict: Warn**
- **Pass 1:** Clean, and no death-date fields leak (UX-001 holds). **Pass 2:** Good. **Pass 3:** Plain. **Pass 4:** The spouse-identity block (name, SSN, DOB, blind, dependent, SSN-valid) sits on a step titled "Marital status & life events". **Pass 5:** The Audit Check rail gains "Selected filing status does not meet the supplied eligibility facts" before any filing status has been chosen. **Pass 6:** OK.

1. 🟠 `C` — **False eligibility error before a filing status exists.** Evidence: rail item "Selected filing status does not meet the supplied eligibility facts" appears on Married (also 06, 07, 36, 38) while Step 4 is still unanswered. Fix: suppress this rule until `us.filing_status` has a value; the "Select a valid filing status" error already covers the empty case.
2. 🟡 `B` — **The HoH "keeping up a home" question appears for every married filer.** Evidence: "Did you pay more than half the cost of keeping up your home in 2025?" next to "Did your spouse live in your home during the last 6 months of 2025?". It also shows *before* marital status is answered (spot-check after Jump to Fix, `opus_jump_3.png`). Fix: show it only for Unmarried, or for Married + spouse lived apart.
3. 🔵 `B` — **Spouse identity fields are on "Life Events".** Fix: a sub-heading "About your spouse" or a separate card.

### 06_personal_step2_married_deceased

- **Inspected:** `shots/06_personal_step2_married_deceased.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 4 · inputs 7
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** The revealed death-date card is visually grouped. **Pass 3:** OK. **Pass 4:** Exactly two death-date fields (taxpayer and spouse), so the UX-001 dedup holds. **Pass 5:** OK. **Pass 6:** OK.

1. 🟡 `B` — **"Taxpayer" is used for "you".** Evidence: `Taxpayer's date of death (only if filing for a deceased taxpayer)` beside `Spouse's date of death (2023–2025)`; elsewhere the wizard says "you". Fix: "Date of death of the person this return is for (if you are filing for someone who died)".

### 07_personal_step3_family

- **Inspected:** `shots/07_personal_step3_family.png`, `shots/07_personal_step3_family_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · diagnostics 4 · scrollH 2869px · buttons 153
- **Verdict: Fail**
- **Pass 1:** Clean mechanically. **Pass 2:** The full page shows a 2,869px wall: an 18-row full-width radio list for "Relationship to you", 5 citizenship rows, then about 40 yes/no questions. **Pass 3:** The bottom rows are generated labels with zero-based indexes: `Person 0 EIC born died without SSN confirmed`, `Person 0 is married`, `Person 0 married dependency exception confirmed`, `Person 0 EIC claim relinquished`, on a card titled "Household person 1". **Pass 4:** Tiebreaker, Form 8332, Form 2120 and "other claimant's AGI" questions all show for every person, with no gating. **Pass 5:** `Continue to 4. Filing Status →` sits at the bottom of the wall. **Pass 6:** Heading uses "Household person 1", not the person's name.

1. 🟠 `B` — **Raw, zero-indexed generated labels.** Evidence: `Person 0 EIC born died without SSN confirmed`, `Person 0 is married`, `Person 0 married dependency exception confirmed`, `Person 0 EIC claim relinquished` (full shot, last two rows). Fix: author plain labels in `guided.ts` ("Was this child born or did they die in 2025 without getting an SSN?") and use 1-based names or the entered first name.
2. 🟠 `B` — **A yes/no control for a dollar-sounding question.** Evidence: `Highest AGI of any eligible parent` with `Yes / No` radios, directly below `Other claimant's Adjusted Gross Income (AGI)` ($ field). Fix: reword to the actual boolean ("Is your AGI higher than any other parent who could claim this child?").
3. 🟠 `A` — **No progressive disclosure inside a dependent.** Evidence: about 40 questions including `Tiebreaker: Are you this child's parent?`, `Did a custodial parent sign Form 8332…`, `…Form 2120 multiple support agreement?` show at once. Fix: reveal tiebreaker/8332/2120 only after "Could someone else also claim this child?" = Yes, and support tests only for qualifying-relative relationships.
4. 🟡 `D` — **18 full-width radio rows for relationship.** Evidence: Son … Unrelated person, about 670px tall. Fix: a select or a 3-column chip grid.
5. 🟡 `B` — **Dense limitation copy.** Evidence: "Reassign an explicitly selected FTB 3532 qualifying person before removing that person. This interview supports four people; extra printed rows or statements require separate support." plus an inline citation line. Fix: one plain sentence, with the 4-person limit and FTB 3532 detail behind a help popover.
6. 🔵 `B` — **Odd phrasing.** Evidence: "Household member relationship did not violate local law in 2025". Fix: "Did your relationship with this person comply with local law?" (with help text).

### 08_personal_step4_mfj

- **Inspected:** `shots/08_personal_step4_mfj.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** Informative status cards with amounts ($31,500 / $23,625). **Pass 3:** Clear tradeoff text. **Pass 4:** No MFS-only questions on MFJ (UX-002 holds). **Pass 5:** Choosing MFJ clears all 3 errors (rail drops to 1 unsupported). **Pass 6:** OK.

1. 🟡 `A` — **Two parallel controls for one choice.** Evidence: five status cards (`Recommended`, `Check rules`, `Eligible` badges) above a separate five-option radio list. Users may wonder whether clicking a card selects it. Fix: make the cards the radio group, or turn them into read-only guidance for each radio row.
2. 🔵 `B` — **The "Recommended" basis is not explained.** Evidence: badge on MFJ with $0 income entered. Fix: "Recommended based on your answers so far" tooltip.

### 09_personal_step4_mfs

- **Inspected:** `shots/09_personal_step4_mfs.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** Good. **Pass 3:** The MFS questions are in plain English. **Pass 4:** They appear only on MFS, so the UX-002 fix holds. **Pass 5:** OK. **Pass 6:** "entire tax year" vs "all of 2025" elsewhere.

1. 🟡 `E` — **No community-property prompt for a CA MFS filer.** Evidence: US+CA return, MFS selected, no question or note about splitting community income (Pub 555 / FTB community-property rules). Fix: owner decision on whether to add a notice or an unsupported diagnostic for CA/community-property MFS.
2. 🔵 `B` — **Wording drift.** Evidence: "Did you and your spouse live apart for the entire tax year?" Fix: "…for all of 2025?".

### 10_income_hub

- **Inspected:** `shots/10_income_hub.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** A clear document grid and topic cards. The refund meter updates (US $4,464 / CA $2,406). **Pass 3:** Good. **Pass 4:** `Rental Properties & Royalties (Schedule E)` shows an `Entered` badge, "8 of 19 answered" and `Review →` although no rental exists. **Pass 5:** CTAs clear. **Pass 6:** `1099-G Government Payments` has its `+ Add` wrapped onto its own line.

1. 🟠 `C` — **Phantom "Entered" status on untouched topics.** Evidence: Rental card `Entered` · "8 of 19 answered" (also mobile 37). The spot-check showed that the 8 computed Schedule E totals (`l23a`–`l26`) hold real `$0.00` values and count as answered. Fix: exclude computed/derived facts from topic progress and "Entered" detection.
2. 🔵 `D` — **Wrapped `+ Add`.** Evidence: the 1099-G card's `+ Add` breaks onto two lines. Fix: `white-space: nowrap` on the action.

### 11_income_topic_business

- **Inspected:** `shots/11_income_topic_business.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** A clean empty state ("No business added." + `Add business`). **Pass 3:** Mostly plain. **Pass 4:** Correct; nothing shows until a business is added. **Pass 5:** `← Back to topics` and `Continue` are present. **Pass 6:** OK.

1. 🟡 `B` — **Technical citation and reassignment copy before anything is added.** Evidence: "A 1099-NEC or 1099-K is reported on business 1 unless you choose another, so reassign or remove those forms before removing their business." plus `i1040sc (2025) p.3, Line A…`. Fix: show the reassignment note only once a 1099-NEC/K exists and more than one business is listed, and move citations behind an info icon.

### 12_income_topic_rental_k1

- **Inspected:** `shots/12_income_topic_rental_k1.png`, `shots/12_income_topic_rental_k1_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · scrollH 1384px · inputs 14
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** A long two-column grid. **Pass 3:** Labels are form-line jargon with a leaked `l` prefix: `Schedule E line l23a: Total rents received across all properties`, `… line l24: Income. Add positive amounts on line 21`, `… line l41: Total income or (loss) transferred to Schedule 1 line 5`, `MACRS`, `ADS`, `IRC § 469(c)(7)`. **Pass 4:** With "0 of 3 added", the screen still shows Schedule E Questions A/B, 8 totals and 7 `Schedule E Property A …` depreciation inputs. **Pass 5:** **Spot-check:** typing `12000` into `input-us.sche.l26` and blurring silently reverts it to `$0.00`. The editable-looking box is a computed line. **Pass 6:** The heading says "Rental Properties & Royalties (Schedule E)" but the K-1 entry is not visible here.

1. 🟠 `A` — **Computed Schedule E totals look like editable inputs and silently discard typing.** Evidence: `input-us.sche.l23a`…`l26` (`readOnly=false`, `disabled=false`) revert to `$0.00` after input (spot-check). Fix: render computed lines as read-only values with a `Why?` link, or hide them from the interview.
2. 🟠 `A` — **Property-level questions show with zero properties.** Evidence: `Schedule E Property A prior-year MACRS depreciation`, `…27.5-year residential rental building basis placed in service in 2025`, `…month placed in service in 2025 (1-12)`, `Schedule E amortization period in months` all visible while "No rental property added.". Fix: gate Property-A facts (and Questions A/B) on at least one property.
3. 🟡 `B` — **Leaked line-ID prefix and form jargon.** Evidence: `line l23a`, `line l24`, `line l41`; `MACRS`, `ADS`. Fix: drop the `l` prefix ("line 23a"), lead with plain language ("Total rent you received"), and explain MACRS/ADS in help text.

### 13_income_topic_investments

- **Inspected:** `shots/13_income_topic_investments.png`
- **Probe:** overflow 0px · duplicates 0 · **rawLeaks 4** (`schd_l7`, `schd_l15`, `schd_l16`, `schd_l21`) · clipped 0 · errors 0/0 · inputs 9
- **Verdict: Fail**
- **Pass 1:** The auto-flag is confirmed in pixels. **Pass 2:** Sparse grid. **Pass 3:** Four inputs are labelled with raw slugs (`schd_l7`, `schd_l15`, `schd_l16`, `schd_l21`), and four more are humanized IDs (`Capital k1 long`, `Capital k1 short`, `Capital other long`, `Capital other short`). The topic title promises "Stocks, Crypto" but nothing mentions crypto or links the 1099-B importer. **Pass 4:** Computed Schedule D lines are asked as inputs. **Pass 5:** No path from here to 1099-B entry (it lives in Tax Documents). **Pass 6:** n/a.

1. 🟠 `B` — **Raw snake_case labels.** Evidence: `schd_l7`, `schd_l15`, `schd_l16`, `schd_l21`. Fix: plain labels such as "Net short-term capital gain or loss (Schedule D line 7)", or hide them if computed.
2. 🟠 `B` — **ID-derived labels with no meaning to a filer.** Evidence: `Capital k1 long`, `Capital other short`. Fix: "Long-term capital gain from Schedule K-1", "Other short-term gains not on a 1099-B" + help text.
3. 🟡 `A` — **No bridge to the 1099-B / crypto workflow.** Fix: a top-of-topic card "Sold stocks or crypto? Import your 1099-B →" that links to Tax Documents.

### 14_deductions_hub

- **Inspected:** `shots/14_deductions_hub.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** The standard-vs-itemized strip is a good orientation device. **Pass 3:** Cards pair form numbers with purposes (good). **Pass 4:** The EIC card shows `Entered` · "1 of 6 answered" with nothing entered. **Pass 5:** CTAs clear. **Pass 6:** Amounts print as `$31500.00` / `$4100.00` (no thousands separator) while the ledger uses `$93,250.00`.

1. 🟡 `C` — **Phantom "Entered" on EIC.** Evidence: `Earned Income & Family Credits` `Entered` · "1 of 6 answered". Fix: same root cause as 10 #1.
2. 🟡 `D` — **Inconsistent currency formatting.** Evidence: `$31500.00`, `$4100.00` (strip) vs `$93,250.00` (ledger); also `Wages: $92000.00` in 23. Fix: route every amount through one `Intl.NumberFormat` currency formatter.
3. 🔵 `B` — **Unexplained $4,100 itemized figure.** Evidence: `ITEMIZED DEDUCTIONS (SCHEDULE A) $4100.00` with no input on Schedule A. It appears to be state withholding as SALT. Fix: a one-line breakdown ("$4,100 state income tax withheld").

### 15_deductions_topic_home

- **Inspected:** `shots/15_deductions_topic_home.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · inputs 9
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** A neat grid. **Pass 3:** All 10 labels are humanized fact IDs that an ordinary filer cannot act on: `Schedule A mortgage no points`, `Schedule A mortgage no interest`, `Schedule A mortgage is eligible`, `Schedule A taxes income`, `Schedule A taxes sales`, `Schedule A taxes foreign income`. The probe's snake_case regex misses these. **Pass 4:** No Form 1098 entry or link. **Pass 5:** No guidance on whether `taxes income` should include the W-2 state withholding already counted ($4,100), which risks double entry. **Pass 6:** n/a.

1. 🟠 `B` — **The Schedule A topic is labelled entirely with ID-derived phrases.** Evidence: the labels above. Fix: author real questions ("Mortgage interest from your Form 1098 (box 1)", "State and local income taxes you paid that are not on your W-2", "Do you want to deduct sales tax instead of income tax?").
2. 🟡 `B` — **Possible double counting of SALT.** Evidence: `Schedule A taxes income` input beside an itemized total that already includes $4,100 withholding. Fix: help text "Don't include state tax withheld on your W-2 — we already counted $4,100."

### 16_deductions_topic_education

- **Inspected:** `shots/16_deductions_topic_education.png`
- **Probe:** overflow 0px · **duplicates 2** · rawLeaks 0 · clipped 0 · errors 0/0 · inputs 2
- **Verdict: Fail**
- **Pass 1:** The duplicate-label auto-flag is confirmed. **Pass 2:** Two identical labels sit side by side. **Pass 3:** `Spouse's qualified educator expenses (up to $300)` labels both a $ field and a Yes/No; the same for `Your qualified…`. **Pass 4:** The educator expense (a Schedule 1 adjustment for K-12 teachers) is placed under "Education Credits & Students (Form 8863)". **Pass 5:** The student list empty state is fine. **Pass 6:** n/a.

1. 🟠 `B` — **Duplicate labels for different facts.** Evidence: `Spouse's qualified educator expenses (up to $300)` ×2, `Your qualified educator expenses (up to $300)` ×2 (one $ input, one Yes/No). Fix: label the boolean "Were you a K-12 teacher, counselor or aide for at least 900 hours in 2025?".
2. 🟡 `B` — **Misplaced topic.** Fix: move educator expenses to an "Adjustments" topic, or retitle the card "Education credits & teacher expenses".

### 17_deductions_topic_hsa

- **Inspected:** `shots/17_deductions_topic_hsa.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · inputs 2
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** Two inputs, then a large empty area. **Pass 3:** Terse labels `HSA spouse contributions`, `HSA taxpayer contributions`; it is unclear whether employer (W-2 code W) contributions belong here. **Pass 4:** The topic subtitle promises "HDHP coverage type, personal contributions, and qualified medical distributions" but only contributions are asked. **Pass 5:** OK. **Pass 6:** "taxpayer" again.

1. 🟠 `B` — **Ambiguous contribution field risks over-deduction, and the topic promises questions it does not ask.** Evidence: subtitle vs the two inputs. Fix: "Contributions you made yourself (not through payroll — don't include W-2 box 12 code W)", and add or link the HDHP coverage question (or change the subtitle).

### 18_other_hub

- **Inspected:** `shots/18_other_hub.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 1
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** Only two cards; a large empty canvas. **Pass 3:** The intro says "Review estimated payments, foreign accounts, and foreign tax credits" but there is no foreign-accounts (FBAR / Schedule B Part III) card. **Pass 4:** OK. **Pass 5:** `Continue to California Return →` is clear. **Pass 6:** Quick Jump describes this stage as "Payments, Form 2210, foreign tax credit, Schedule B Part III".

1. 🟡 `B` — **The intro promises a foreign-accounts topic that is not present.** Fix: add the FBAR/Schedule B Part III card here or drop "foreign accounts" from the intro and the Quick Jump description.

### 19_other_topic_payments

- **Inspected:** `shots/19_other_topic_payments.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · inputs 6
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** OK. **Pass 3:** `Prior AGI 2024`, `Prior no tax liability 2024`, `Prior return filed 12 months`, `Prior tax 2024`, `Prior tax 2025` are ID-derived. "Prior tax 2025" is the current year. **Pass 4:** The topic is titled "Payments, Extensions & Estimated Taxes" and subtitled "Extension payments, estimated tax payments…" but has **no field for 2025 estimated payments or extension payments**. **Pass 5:** **Spot-check:** Advanced Search for "estimated" finds `Estimated payments made` (`us.estimated_payments_made`). It is reachable only through the Advanced drawer, which renders illegibly (see 21). **Pass 6:** Illinois asks "Illinois estimated tax payments made" in its main state screen (34) while federal hides the equivalent.

1. 🔴 `B` — **Federal estimated tax payments cannot be entered from the guided interview.** Evidence: the topic promises estimated payments, its 6 fields contain none, and the only entry point is `Estimated payments made` in "Advanced: Search all fields" (`opus_adv_estimated.png`). A filer who paid 1040-ES quarterlies will likely miss them and overstate the balance due. Fix: add "Federal estimated tax payments you made for 2025 (Form 1040-ES)" and "Amount paid with an extension (Form 4868)" to this topic in `guided.ts`.
2. 🟠 `A` — **Yes/no facts rendered as currency inputs.** Evidence: `Prior no tax liability 2024` and `Prior return filed 12 months` show `$ 0.00` money boxes. Fix: render booleans as Yes/No ("Did you owe no tax for 2024, and was 2024 a full 12-month year?").
3. 🟡 `B` — **Form 2210 safe-harbor inputs lack context.** Evidence: `Prior AGI 2024`, `Prior tax 2024`, `Prior tax 2025`. Fix: group them under "Underpayment penalty check (optional)" with plain labels ("Total tax on your 2024 return, Form 1040 line 24").

### 20_other_topic_foreign_tax

- **Inspected:** `shots/20_other_topic_foreign_tax.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · inputs 0 · 8 yes/no groups
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** A tidy grid. **Pass 3:** All 8 labels are ID-derived: `Foreign tax is eligible individual`, `Foreign tax has no line12 reductions`, `Foreign tax elect without 1116`, `Foreign tax has redetermination`. **Pass 4:** No dollar field for foreign tax paid; no hint that it comes from 1099-DIV/INT box 7/6. **Pass 5:** OK. **Pass 6:** n/a.

1. 🟠 `B` — **Unanswerable ID-derived questions.** Evidence: the 8 labels above. Fix: rewrite as the Form 1116 exemption checklist in plain English ("Was all your foreign income passive, like dividends or interest?", "Was your total foreign tax $300 or less ($600 if married filing jointly)?"). Lead with "Foreign tax paid comes from box 7 of your 1099-DIV."

### 21_advanced_search_dialog

- **Inspected:** `shots/21_advanced_search_dialog.png` (+ spot-check `opus_adv_estimated.png`)
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · overlapping 0 (probe) · errors 0/0 · inputs 24
- **Verdict: Fail**
- **Pass 1:** The probe reports 0 overlaps, but the pixels show the drawer has no opaque background. Underlying page text and controls render *through* it: "Continue to California Return →" crosses the `Es2026 Qualified Business Income deduction estimate` label, and in the spot-check "Your Social Security number (SSN)" sits on top of "Estimated payments made". **Pass 2:** Illegible. The drawer title also collides with the top bar (`Undo`, refund pills). **Pass 3:** Faint raw IDs are captioned above each label (`us.taxpayer.date_of_death`, `us.f8283.input.deduction`, `us.scha.salt_exclusions.3a`), and labels read `F8283 input deduction`, `Es2026 Qualified Business Income deduction estimate`, `Schedule A salt exclusions 3a`. **Pass 4:** n/a (a power tool). **Pass 5:** The search for "deduction" ranks two *date-of-death* fields first. **Pass 6:** n/a.

1. 🟠 `D` — **The drawer is see-through, so page content overlaps its fields.** Evidence: the two screenshots above. Fix: give the drawer panel an opaque `background: var(--surface)` and a z-index above the main content, and keep the backdrop dim behind it.
2. 🟡 `B` — **Jargon labels in a drawer that carries required facts.** Evidence: `F8283 input deduction`, `Es2026 …`, `salt exclusions 3a`. Fix: author labels for every fact the drawer can surface. This matters because 19 #1 currently routes users here.
3. 🟡 `A` — **Search relevance.** Evidence: "deduction" → `Date of death (only if filing for a deceased taxpayer)` first. Fix: rank label matches above description/ID matches.

### 22_command_palette

- **Inspected:** `shots/22_command_palette.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · inputs 1
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** Rows are packed with no gap: each subtitle sits directly on the next title, and the selected-row highlight cuts through the subtitle "Step-by-step interview questions". **Pass 3:** Clear row text. **Pass 4:** It lists `New York State Return` on a US+CA return. **Pass 5:** Keyboard hints are shown. **Pass 6:** Names differ from the sidebar: `Review & Diagnostics` vs `Review & Audit`, `Export PDF Package` vs `Export PDF`, `Official Forms View` vs `Forms View`.

1. 🟠 `A` — **Quick Jump offers a state not on the return.** Evidence: `New York State Return — INTERVIEW` on a US+CA session. Fix: build palette entries from the session's jurisdictions.
2. 🟡 `D` — **Cramped rows.** Fix: add 6–8px vertical padding per item and make the highlight cover title and subtitle.
3. 🟡 `A` — **Section names differ from the sidebar.** Fix: reuse the sidebar labels.

### 23_documents_populated

- **Inspected:** `shots/23_documents_populated.png`, `shots/23_documents_populated_full.png`
- **Probe:** overflow 0px · duplicates 0 · **rawLeaks 3** (`schema_version`, `tax_year`, `source_provider`) · clipped 0 · errors 0/0 · scrollH 1468px
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** A good card rhythm, but the top-right panel is a 145px dashed empty box. The screen title says "W-2 Selected" yet no document is open ("Select or add a tax document from the sidebar…"). **Pass 3:** Developer terms are exposed: `AI Document Intake (BYOA)`, `Or Paste StagedIntake JSON Directly`, a JSON placeholder `{"schema_version": 1, "tax_year": 2025, "source_provider": "free:chatgpt", …}`, `MCP Access: Off`, `PII Masking: ON`. **Pass 4:** The advanced JSON paste is always expanded. **Pass 5:** Import buttons are correctly disabled until a path is given. **Pass 6:** `Wages: $92000.00` has no separator.

1. 🟠 `A` — **Developer JSON contract is shown to every filer.** Evidence: the `StagedIntake JSON` textarea + `schema_version`/`source_provider` placeholder. Fix: collapse it under "Advanced: paste AI output", and replace the placeholder with "Paste the reply from your AI chat here".
2. 🟡 `B` — **Unexplained acronyms.** Evidence: `BYOA`, `MCP Access`, `PII Masking`. Fix: "Use your own AI (optional)", "Hide personal info from the AI: On", and explain MCP in AI Settings only.
3. 🔵 `D` — **"Sidebar" is ambiguous.** Evidence: "Select or add a tax document from the sidebar". Fix: "from the list on the left", or auto-select the first document.

### 25_forms_f1040

- **Inspected:** `shots/25_forms_f1040.png`, `shots/25_forms_f1040_full.png` (cropped at y=1900, 4200, 7000 to read rows)
- **Probe:** overflow 0px · duplicates 0 (probe) · rawLeaks 0 (probe) · clipped 0 (probe) · errors 0/0 · scrollH **9041px** · 202 lines · buttons 233
- **Verdict: Fail**
- **Pass 1:** Long line IDs overflow the `LINE ID` column into the description on every row (`us.f1040.agi_before_passive_loss` covers "f1040 agi before passive loss"; `us.f1040.10.dependent.0.ct…` covers "Dependents section checkbox"). **Pass 2:** A 9,041px table. **Pass 3:** The breadcrumb reads `Computed Forms > us.f1040`. Rows are sorted *lexically by internal ID*, so the form opens with `agi before passive loss $0.00` (while AGI is $93,250) and about 40 identical `Dependents section checkbox false` rows. `l12e…l19` come before `l1a`, and worksheet internals follow (`Social Security worksheet percentage $6,000.00`, `Computed taxable benefits $41,863.00` on a return with **no Social Security**, about 10 rows of `Publication 915 worksheet line`). Booleans print as `false`/`true`. **Pass 4:** Every worksheet line is shown regardless of applicability. **Pass 5:** `Why?` works (see 26). **Pass 6:** The tab list includes 540NR, Schedule CA (540NR), FTB 3801, FTB 3885A, Form 8582, 4562 and 8283 on a W-2 + interest full-year-resident return.

1. 🟠 `C` — **Lines are in internal-ID order, not form order.** Evidence: first row `us.f1040.agi_before_passive_loss` `$0.00`; `l12e`–`l19` precede `l1a`. Fix: sort by the official line sequence (presentation metadata in `t4a-session`), and put non-form helper facts in a collapsed "Worksheets" section.
2. 🟠 `C` — **Not-applicable worksheet values look like real amounts.** Evidence: `Computed taxable benefits $41,863.00` and `Social Security worksheet percentage $6,000.00` with $0 benefits (final `Taxable benefits $0.00`). Fix: hide worksheets whose gating input is zero, and fix the mislabelled `…percentage` rows that show dollars.
3. 🟠 `D` — **ID pills overlap description text.** Evidence: every row with an ID longer than ~22 characters (crops). Fix: give the column `min-width`/`overflow:hidden; text-overflow:ellipsis` or wrap the ID under the description.
4. 🟡 `A` — **Raw ID in the breadcrumb and booleans as `false`.** Evidence: `Computed Forms > us.f1040`; values `false`. Fix: breadcrumb "Form 1040"; show checkboxes as ☐/☑ or "No/Yes".
5. 🟡 `A` — **Duplicate descriptions.** Evidence: about 40 rows "Dependents section checkbox", 9 rows "Publication 915 worksheet line". Fix: include the person and column in the description ("Dependent 1 — child tax credit box").
6. 🟡 `A` — **Irrelevant form tabs.** Fix: show only forms with non-empty or required content, and put the rest under "More forms".

### 26_forms_explain_drawer

- **Inspected:** `shots/26_forms_explain_drawer.png`, `shots/26_forms_explain_drawer_full.png` (drawer cropped)
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** The drawer is tidy but nearly empty. **Pass 3:** Title `f1040 agi before passive loss`, value `$0.00`, raw ID pill `us.f1040.agi_before_passive_loss`, formula `Taxpayer input`. The row's table entry lacks the `COMPUTED` badge, which is consistent with an input, but a $0 "AGI before passive loss" next to a $93,250 AGI is confusing. **Pass 4:** n/a. **Pass 5:** **No IRS citation**, although the page subtitle promises "inspect its formula and legal citations". It also persists across tabs: the same drawer stays open on CA 540 (27), Review (28) and Export (30). **Pass 6:** It replaces the Live Return Ledger while open.

1. 🟠 `C` — **The Why? drawer omits citations and formula inputs.** Evidence: only `FORMULA: Taxpayer input`, no source line, no inputs. Fix: always render the citation block (IRS form/instructions page), plus "entered on: <screen> → Jump" for taxpayer inputs and the input list for computed lines.
2. 🟡 `A` — **The stale drawer follows the user across tabs.** Evidence: 1040 drawer visible on 27, 28 and 30. Fix: close or reset the drawer on tab change, or when the selected line is not on the current form.

### 27_forms_ca540

- **Inspected:** `shots/27_forms_ca540.png`, `shots/27_forms_ca540_full.png`
- **Probe:** overflow 0px · duplicates 0 (probe) · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · scrollH 3322px · 69 lines
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** Readable row heights. **Pass 3:** 15 descriptions are the raw ID (`ca.f540.l112`, `ca.f540.l113`, `ca.f540.l13`, `ca.f540.l18`, `ca.f540.l34`, `ca.f540.l43`–`l45`, `ca.f540.l63`, `ca.f540.l72`–`l77`), and two are snake_case (`is_blind`, `is_senior`). Counts print as dollars (`Personal exemption count $2.00`, `Dependent exemption count $0.00`). The order is lexical (`l1`, `l10`, `l100`, `l11`, `l110`…). **Pass 4:** n/a. **Pass 5:** A stale 1040 Why? drawer is still open. **Pass 6:** "Payment/tax balance" appears ×5 with different values.

1. 🟠 `C` — **Raw IDs and snake_case as CA line descriptions.** Evidence: the list above. Fix: add official short descriptions to the CA 540 presentation map (presentation layer only; `t4a-ca-2025` math untouched).
2. 🟡 `C` — **Counts formatted as currency.** Evidence: `Personal exemption count $2.00`. Fix: type-aware value formatting (count → `2`).
3. 🟡 `C` — **Lexical line order.** Fix: same as 25 #1.

### 28_review_populated

- **Inspected:** `shots/28_review_populated.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 (probe) · clipped 0 · errors 0/0 · **diagnostics 1** (unsupported)
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** A clean all-clear layout (Blocking 0). **Pass 3:** The only remaining item is the CA health-coverage "UNSUPPORTED" card with `Affected identifiers: ca.health_coverage.full_year` (see 29 #1, #3). **Pass 4:** n/a. **Pass 5:** `Proceed to Export PDF →` is appropriate here. The stale Why? drawer from Forms View still occupies the right rail. **Pass 6:** OK.

1. 🟡 `C` — **A fully populated return still ends on an "Unsupported" item that one Yes answer would clear.** Evidence: the persistent FTB 3853 card. Fix: surface it as an unanswered question in the CA interview with a "Mark answered" path (same root as 29 #3).

### 30_export_ty2025_and_1040x

- **Inspected:** `shots/30_export_ty2025_and_1040x.png`, `shots/30_export_ty2025_and_1040x_full.png`
- **Probe:** overflow 0px · duplicates 0 · **rawLeaks 1** (`original_return`) · clipped 0 · errors 0/0 · inputs 10
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** Good two-column package/mailing layout. **Pass 3:** The `Save Package To` field is pre-filled with a hard-coded default path that names a fictitious user (`<home>\Documents\TaxReturn2025_<First><Last>.pdf`, dark text, i.e. a value rather than a placeholder). The same applies to `Save Form 1040-X PDF To`. The 1040-X placeholder shows doubled backslashes `C:\\path\\to\\original_return.t4a`. **Pass 4:** For a return with a **CA refund of $2,406**, the package includes `FTB 3582 — California Payment Voucher` and step 3 says "Enclose California payment: Make check payable to 'Franchise Tax Board' with voucher FTB 3582". **Pass 5:** The state blank PDF section offers `f540nr` / `schcanr` (nonresident forms) for a full-year resident, labelled with raw slugs `ftb.f540nr.2025.pdf` and SHA-256 prefixes. **Pass 6:** The IRS/FTB mailing addresses for CA residents look correct and show both refund and payment variants.

1. 🟠 `A` — **Hard-coded fictitious-user default save paths.** Evidence: `Save Package To` and `Save Form 1040-X PDF To` default values. These are not placeholders. Fix: derive the default from the OS documents directory (Tauri `documentDir()`) and the taxpayer's entered last name, or leave the field empty with a `Browse…` button.
2. 🟠 `C` — **Payment voucher and "enclose payment" step on a refund return.** Evidence: `FTB 3582` in Included Official Forms; step 3 text; CA ledger `Refund $2,406.00`. Fix: include FTB 3582 and the payment step only when the CA balance due is > 0, and choose the mailing address variant from the computed result.
3. 🟡 `A` — **Nonresident blank PDFs offered to a resident, with raw slugs.** Evidence: `f540nr ftb.f540nr.2025.pdf`, `schcanr ftb.schcanr.2025.pdf`. Fix: list only blanks needed for this return, title them "Form 540NR (nonresident)", and move SHA-256 to a details disclosure.
4. 🔵 `A` — **Escaped placeholder.** Evidence: `C:\\path\\to\\original_return.t4a`. Fix: un-escape (single backslashes) or use "Choose your original .t4a file".

### 31_export_ty2026_gated

- **Inspected:** `shots/31_export_ty2026_gated.png`, `shots/31_export_ty2026_gated_full.png` (+ spot-check `opus_ty2026_generate.png`)
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 1 (`original_return`) · clipped 0 · errors 0/0 · diagnostics 2
- **Verdict: Fail**
- **Pass 1:** Clean. **Pass 2:** Identical to the TY2025 export screen. **Pass 3:** On a **TY2026** return (sidebar `TY2026 · US & CA`) the screen lists `Form 1040 (2025)`, `California Form 540 (2025)`, defaults to `TaxReturn2025_…pdf`, and offers `ftb.f540nr.2025.pdf` blanks. **Pass 4:** No up-front gate. `Generate Filing Package (PDF)` is a fully enabled primary button. The only 2026 notice is inside the 1040-X card ("official fillable IRS PDF export remains locked until TY2026 Form 1040-X leaves draft status"). **Pass 5:** **Spot-check:** clicking Generate shows a red box "Export failed. graph error: Official fillable IRS PDFs for tax year 2026 have not been published yet; paper-filing PDF export requires final 2026 forms." The gate holds, but only after the click, and it leaks the internal `graph error:` prefix. **Pass 6:** The rail shows "1 errors".

1. 🟠 `A` — **The TY2026 export gate is not communicated before the action, and the form/year labels are wrong.** Evidence: the `(2025)` form list, `TaxReturn2025` default, enabled Generate, post-click failure. Fix: on TY2026 sessions, replace the package card with a gate banner ("2026 forms aren't final yet — you can prepare and save your return; official PDFs unlock when the IRS publishes them"), disable Generate with that reason, and derive form labels and filename from the session year.
2. 🟡 `C` — **Internal error prefix shown.** Evidence: `Export failed. graph error: …`. Fix: map engine errors to user copy and log the raw text.
3. 🔵 `C` — **Pluralisation.** Evidence: `1 errors` in the Audit Check rail. Fix: `1 error`.

### 32_state_california

- **Inspected:** `shots/32_state_california.png`, `shots/32_state_california_full.png` (+ Jump to Fix spot-checks `opus_jump1.png`, `opus_jump_1.png`)
- **Probe:** overflow 0px · duplicates 0 · **rawLeaks 3** (`full_year_resident`, `part_year_resident`, `lookup_table`) · clipped 0 · errors 0/0 · diagnostics 4
- **Verdict: Fail**
- **Pass 1:** The auto-flags are confirmed. **Pass 2:** Long radio stacks. **Pass 3:** Two residency questions back to back: `California residency status (Form 540 vs Form 540NR)` offers *Part-year California resident (Form 540NR)* as a normal choice, and then `California residency (full_year_resident, part_year_resident, nonresident)` labels the same choice *Part-year resident (not supported)*. `Use tax method: none, lookup_table, worksheet` leaks enum slugs. Statements are used where questions belong ("Entire tax household had qualifying health coverage all year"). **Pass 4:** `California filing status` is asked again (5 options) although CA follows the federal status except for RDPs; a blank return shows "Select a valid California filing status" as an error. **Pass 5:** Jump to Fix lands here with no highlight (see 29 #4). **Pass 6:** NY (33) has one residency question and IL (34) has no filing-status question, so each state behaves differently.

1. 🟠 `B` — **Duplicate, contradictory residency questions.** Evidence: the two residency groups above. Fix: keep one residency question. If part-year/nonresident is unsupported for this year, say so once in plain English and route to an unsupported diagnostic.
2. 🟠 `B` — **Raw enum slugs in labels.** Evidence: `(full_year_resident, part_year_resident, nonresident)`, `none, lookup_table, worksheet`. Fix: "Where did you live in 2025?" and "How do you want to report California use tax?" with plain option text only.
3. 🟠 `C` — **Redundant CA filing status that errors on a fresh return.** Evidence: `California filing status` radio group + blocking error. Fix: default CA status from federal (RDP being the only override) and ask only "Are you in a registered domestic partnership?".
4. 🟡 `B` — **Statements instead of questions.** Evidence: "Entire tax household had qualifying health coverage all year", "Paid rent on California principal home for at least half the year". Fix: "Did everyone in your household have health coverage all year?", "Did you rent your main home in California for at least half the year?".
5. 🔵 `B` — **Premature heading.** Evidence: the page title "California resident return" before residency is chosen. Fix: "California return".

### 33_state_new_york

- **Inspected:** `shots/33_state_new_york.png`, `shots/33_state_new_york_full.png`
- **Probe:** overflow 0px · duplicates 0 · **rawLeaks 2** (`full_year_resident`, `part_year_resident`) · clipped 0 · errors 0/0 · diagnostics 2
- **Verdict: Warn**
- **Pass 1:** The auto-flag is confirmed. **Pass 2:** A good chip layout for residency. **Pass 3:** `New York residency (full_year_resident, part_year_resident, nonresident)` leaks slugs. `Yonkers full year resident`, `Yonkers living quarters` are terse fragments. `(Item E)`, `(Item E(1))` and `MCTMT` are unexplained. **Pass 4:** NY also asks `Filing status` again, but unlike CA it raises no NY filing-status error. **Pass 5:** Four sub-topic cards are clear. **Pass 6:** "0 of 60 guided questions answered" vs CA "0 of 19". The heading says "New York resident return" before residency is chosen.

1. 🟠 `B` — **Raw enum slugs in the NY residency label.** Evidence: as above. Fix: the same pattern as 32 #2.
2. 🟡 `B` — **Terse Yonkers fragments and unexplained form references.** Fix: "Did you live in Yonkers all year?", "Did you keep a home in Yonkers?" and expand MCTMT on first use.
3. 🟡 `C` — **Duplicate filing-status question.** Fix: as 32 #3.
4. 🔵 `A` — **Free-text county and school district.** Fix: a county select and a district lookup.

### 34_state_tier2_il

- **Inspected:** `shots/34_state_tier2_il.png`, `shots/34_state_tier2_il_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · diagnostics 3
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** A dense two-column grid of $ inputs. **Pass 3:** Labels are precise but form-line heavy ("Non-qualified retirement plan amounts on 1040 Line 4b/5b ineligible for IL Line 5"). `Use Tax (UT)` is fine. **Pass 4:** The residency radio offers Part-year/Nonresident with no "(not supported)" note, while the rail already shows "Illinois Form IL-1040 Tier 1 supports full-year residents only; Schedule NR part-…" before residency is answered. **Pass 5:** OK. **Pass 6:** The breadcrumb shows `Guided Interview > IL` and the ledger card reads just `Illinois` (no form name), vs `California · Form 540` / `New York · Form IT-201`.

1. 🟡 `C` — **Internal "Tier 1" jargon in a diagnostic shown before residency is chosen.** Fix: show it only after Part-year/Nonresident is selected, and phrase it "Part-year and nonresident Illinois returns aren't supported yet."
2. 🟡 `A` — **Breadcrumb and ledger naming inconsistency.** Evidence: `IL` crumb, `Illinois` ledger title with no `· Form IL-1040`. Fix: use the full state name and form number everywhere.
3. 🔵 `B` — **Form-line-first wording.** Fix: lead with the plain concept and move the line reference to help text.

### 35_mobile_welcome

- **Inspected:** `shots/35_mobile_welcome.png`, `shots/35_mobile_welcome_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · scrollH 1296px
- **Verdict: Pass** (minor)
- **Pass 1:** Clean. **Pass 2:** It stacks well and the touch targets are fine. The fixed bottom nav sits just below the `Start 2025 Return →` CTA. **Pass 3:** As on desktop (California-specific hero, 01 #2). **Pass 4:** n/a. **Pass 5:** The bottom nav items are greyed with no explanation (01 #4). **Pass 6:** A `US Refund: $0.00` pill shows before a return exists (01 #1).

1. 🔵 `D` — **The Open Saved Return card is only reachable by scrolling past the long state list.** Fix: on mobile, make "Open saved return" a secondary button directly under the primary CTA.

### 36_mobile_personal_step2

- **Inspected:** `shots/36_mobile_personal_step2.png`, `shots/36_mobile_personal_step2_full.png` (+ spot-check `opus_mobile_drawer.png`)
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · scrollH 1500px · diagnostics 4
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** The header uses three rows (Sections + breadcrumb, Undo + Search, refund pills), about 150px or 18% of the viewport, before content starts. **Pass 3:** Same copy as desktop. **Pass 4:** The death-date toggle is collapsed (good). **Pass 5:** The `Sections` drawer (spot-check) is complete and mirrors the desktop sidebar, with the Review badge and Advanced search. `← Previous Step` wraps onto two lines. **Pass 6:** Parity is good.

1. 🟡 `D` — **Mobile top chrome is too tall.** Fix: merge Undo/Search into the first row and collapse the refund pills into one compact meter.
2. 🔵 `D` — **Two-line `← Previous Step`.** Fix: shorten to "← Back" on narrow widths.

### 37_mobile_income_hub

- **Inspected:** `shots/37_mobile_income_hub.png`, `shots/37_mobile_income_hub_full.png`
- **Probe:** overflow 0px · duplicates 0 · rawLeaks 0 · clipped 0 · errors 0/0 · scrollH 1714px
- **Verdict: Warn**
- **Pass 1:** Clean. **Pass 2:** Single-column cards read well and `+ Add` is aligned. **Pass 3:** Clear. **Pass 4:** The Rental card again shows `Entered` · "8 of 19 answered" with no rental (10 #1). **Pass 5:** The bottom CTAs wrap to two lines each. **Pass 6:** Parity with desktop is good.

1. 🟡 `C` — **Phantom "Entered" badge on mobile** (same root cause as 10 #1). Fix: as 10 #1.

### 38_mobile_review

- **Inspected:** `shots/38_mobile_review.png`, `shots/38_mobile_review_full.png`
- **Probe:** overflow 0px (document) · duplicates 0 · rawLeaks 0 (probe) · **clipped 5** (4× `Jump to Fix →` right edge 395 > 390; `Proceed to Export PDF →` scrollWidth 168 > clientWidth 99) · errors 0/0 · diagnostics 4
- **Verdict: Fail**
- **Pass 1:** The auto-flag is confirmed. Every card's right border is cut off, the 2-up summary tiles extend past the edge (`UNSUPPORTED SCOPE` is cut), and the primary CTA reads `Proceed to Ex…`. **Pass 2:** Citations wrap into 3–4 lines of monospace beside the badge. **Pass 3:** Raw identifiers as on desktop (29 #1). **Pass 4:** The diagnostic set differs from the desktop blank review (the Married persona adds the false "Selected filing status does not meet…" error, 05 #1). **Pass 5:** Jump to Fix is still tappable but clipped. **Pass 6:** The same content as desktop otherwise.

1. 🟠 `D` — **Mobile Review content and primary CTA are clipped at 390px.** Evidence: probe rects and pixels as above. Fix: let the review column use `min-width: 0` / `max-width: 100%`, stack the summary tiles 1-up or shrink them, put `Jump to Fix` below the message on narrow widths, and make the export CTA full-width.
2. 🔵 `D` — **Citation text dominates cards on mobile.** Fix: hide citations behind a "Source" disclosure under 768px.

---

## Interactive Spot-Check Summary

| Check | Result |
| --- | --- |
| Dark mode (`Toggle theme`) on Review + Step 2 | **Pass.** Readable contrast on error/unsupported cards, ledger and popover. Disabled `Compare Return` is low-contrast, which is acceptable for a disabled control. |
| Help popover (`Explain` button, marital status) | **Pass.** Plain-English rule + `Source: Pub 501 (2025) p.6`. It overlaps the neighbouring question while open and stays open beneath the Save modal (polish). |
| Save dialog (`Save return`) | **Warn.** It says "Your return is automatically encrypted so other programs cannot read your tax data" and then offers an opt-in "Lock this file with a passphrase". Without a passphrase it is unclear what the encryption protects against, and the difference between `Download .t4a file` and `Choose file and save` is not explained (see Pass 6 table). |
| Jump to Fix ×4 (blank US+CA) | **Pass on routing, Warn on focus.** All four land on the right screen; none focuses or highlights the target. The sidebar keeps `Review & Audit` highlighted alongside `Guided Interview` after the jump. |
| Computed Schedule E line (`input-us.sche.l26`) | **Fail.** Typed `12000` silently reverts to `$0.00` (12 #1). |
| Advanced Search "estimated" | **Fail.** The only home of federal estimated payments, and the drawer is see-through (19 #1, 21 #1). |
| TY2026 `Generate Filing Package (PDF)` | **Warn.** The gate holds, but only after the click, with `graph error:` (31 #1, #2). |
| Mobile `Sections` drawer | **Pass.** Full parity with the desktop sidebar. |

## Cross-Screen Consistency Summary (Pass 6)

| Theme | Where it diverges | Recommendation |
| --- | --- | --- |
| Section names | Sidebar `Review & Audit` / Quick Jump `Review & Diagnostics` / page `Return Review & Audit Diagnostics`. Sidebar `Export PDF` / Quick Jump `Export PDF Package` / breadcrumb `Export Official PDF` / heading `Export Official Filing Package`. `Forms View` / `Official Forms View` / `Computed Forms`. | One label table shared by sidebar, mobile nav, breadcrumb and palette. |
| State identity | `California · Form 540` and `New York · Form IT-201` vs `Illinois` (no form), breadcrumb `IL` | Full name + form everywhere. |
| State interview anatomy | CA: two residency questions + its own filing status (errors when blank). NY: one residency question + its own filing status (no error). IL: residency only, unsupported note pre-shown | One shared state-core template: residency → (RDP/state overrides) → topics. |
| Money formatting | `$31500.00`, `$4100.00`, `Wages: $92000.00` vs `$93,250.00`, `$4,464.00`; counts as `$2.00` | One currency formatter; type-aware counts and booleans. |
| Label provenance | Personal Wizard and IL labels are authored prose. Schedule A, Foreign Tax, Investments, Payments, HSA, Schedule E, the dependent tail and Advanced Search fall back to ID-derived labels | Add a `guided.ts` invariant: no visible label may be derived from a fact ID (extend `interview_ux_invariants.spec.ts`; the current probe regex catches only snake_case). |
| "Taxpayer" vs "you" | Step 2 `Taxpayer's date of death`, HSA `taxpayer contributions` | Second person throughout. |
| Year labels | TY2026 export lists `(2025)` forms and a `TaxReturn2025` filename; the sidebar shows `TY2025` while 2026 is selected on Welcome | Derive every year label from the session year. |
| Jurisdiction scoping | Quick Jump lists New York on a CA return; Forms View lists 540NR forms for a resident; Export offers 540NR blanks | Filter by session jurisdictions and residency. |
| Persistent panels | The Why? drawer survives tab changes; the sidebar double-highlights after Jump to Fix | Panel state keyed to the active tab. |
| Save copy | Save dialog: "automatically encrypted" + optional passphrase; Welcome: "encrypted or plain local return file" | One consistent explanation of what is encrypted, with what, and when. |

## Prioritized Action Plan (Top Fixes)

Ranked by severity, then by how many ordinary filers hit it. "Ref" points to the numbered finding above.

| # | Ref | Severity | Disp. | Fix | Why it ranks here |
| --- | --- | --- | --- | --- | --- |
| 1 | 19 #1 | blocker | B | Add federal **estimated tax payments** and **extension payment** fields to the Payments topic. | Anyone who paid quarterlies overstates tax due; today the only home is an illegible power-tool drawer. |
| 2 | 15 #1, 20 #1, 13 #1–2, 19 #2–3, 17 #1, 07 #1–2, 21 #2 | broken | B | Replace every **ID-derived label** in Schedule A, Foreign Tax, Investments, Payments, HSA, the dependent tail and Advanced Search with authored questions, and add an invariant test that fails on ID-derived labels. | The single largest Rule-0 failure; it covers six topic screens. |
| 3 | 32 #1–3, 33 #1, 33 #3 | broken | B/C | Collapse the CA **residency** questions into one, remove enum slugs, and **default state filing status from federal**. | Every CA/NY filer sees contradictory or duplicate questions and a blocking error on a fresh return. |
| 4 | 30 #2, 30 #1, 31 #1 | broken | C/A | Make the **export package outcome-aware** (no FTB 3582 or "enclose payment" on refunds), derive default paths from the OS docs folder, and **gate TY2026 export up front** with year-correct labels. | Mailing instructions that contradict the return, and a fictitious default path, on the final step. |
| 5 | 25 #1–3, 27 #1, 26 #1 | broken | C/D | **Forms View:** official line order, hide not-applicable worksheets, fix ID-column overlap, real CA descriptions, and citations in the Why? drawer. | This is the transparency promise ("Every number is traced"), and it currently shows $41,863 of phantom Social Security. |
| 6 | 12 #1–2, 10 #1 | broken | A/C | Render **computed lines read-only**, gate Property-A fields on at least one property, and stop counting computed facts as "answered/Entered". | Silent input loss and false progress signals. |
| 7 | 05 #1, 29 #1 | broken | C | Suppress the **"does not meet eligibility"** rule until a status is chosen, and replace **raw identifiers** on diagnostics with question labels. | Shows on every married return from Step 2 onward. |
| 8 | 21 #1, 38 #1 | broken | D | Make the **Advanced drawer opaque**, and fix **mobile Review clipping** (min-width 0, stacked tiles, full-width CTA). | Illegible or clipped core surfaces. |
| 9 | 07 #3, 16 #1, 23 #1, 22 #1 | broken | A/B | Gate dependent tiebreaker/8332/2120 questions, de-duplicate educator labels, collapse the AI-intake JSON, and scope Quick Jump to session states. | Clutter and misleading options on frequently visited screens. |
| 10 | Pass 6 table | confusing | A/D | Unify section names, currency formatting, state naming and year labels; reset panel state on tab change. | Raises the Pass 6 score; low effort. |

> [!NOTE]
> Regression guards to add in the separate Fix run (per the skill's §6): extend
> `app/src/lib/engine/interview_ux_invariants.spec.ts` with (a) "no visible label equals or is
> mechanically derived from its fact ID", (b) "every topic whose subtitle names a concept exposes at
> least one fact for it" (catches 19 #1, 17 #1), (c) "computed facts are not rendered as editable inputs
> and are excluded from progress counts". Extend `app/e2e/interview_ux_audit.spec.ts` with a 390×844 Review
> no-clipping assertion and a TY2026 export-gate-before-click assertion.
