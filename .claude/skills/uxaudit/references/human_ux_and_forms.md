# Average-Human UX, Cognitive Walkthrough & Complex-Form Reference

Reference playbook for **Track 3** of `/uxaudit`.
Synthesizes:
- **Nielsen's 10 Usability Heuristics**
- **Cognitive Walkthrough Methodology** (Wharton et al., adapted for novice-persona software audits)
- **GOV.UK Service Manual** (OGL v3.0) & **U.S. Web Design System (USWDS)** complex-form guidelines

---

## 1. The Novice-User Assumption

Assume the person using the app is an **intelligent adult with zero domain-software training**:
- They do this task **once a year**, possibly tired, worried about making a costly mistake.
- They have a stack of PDFs or paper forms in front of them — they do **not** know internal schema names, tax-code subsections, or form line-number trivia.
- They skim headings and bold words first, skip dense paragraphs of legalese, and get anxious when the app flashes red errors for things they simply haven't reached yet.

---

## 2. Five Cognitive Walkthrough Questions (Run Per Step/Journey)

At every step of a persona journey, ask all 5 questions literally from the screenshot:

1. **Goal Formation:** *Will the user understand what this step is asking and why it matters right now?*
   - Fail examples: Dumping unrelated questions under a vague heading; asking about a rare life event before establishing whether it applies.
2. **Action Visibility:** *Will the user immediately notice where to click or type next?*
   - Fail examples: Hidden primary CTA below a wall of collapsed options; confusingly labeled buttons; duplicate competing navigation bars.
3. **Label-to-Intent Match (Zero-Googling Test):** *Can an ordinary person map their real-world document/situation to this label without searching Google?*
   - Fail examples: `"QJV"`, `"ADS eligibility"`, `"l18_user"`, `"8949(e)"`, `"itemizes_separate"`, `"MAGI"` without plain-English explanation; **boilerplate or citation-only `(i)` popovers** (e.g. `"California return input. See FTB 540 Booklet..."`, `"Enter this value if it applies..."`, `"Use the cited instructions..."`, or text that repeats the label without explaining meaning/examples).
   - Pass standard: Plain-English name first, form/line code secondary, plus persistent hint or `(i)` popover explaining **what it means**, **where to find it on the document**, and a **concrete `Example:`** (never a bare citation stub).
4. **Control Ergonomics:** *Does the input match how a human thinks and answers?*
   - Fail examples: `+/-` stepper requiring 12 clicks for a full year or 365 clicks for rental days; free-text code input with no lookup modal for 304 NAICS codes; raw multi-field depreciation override dump instead of asking purchase price & land value.
   - Pass standard: Quick presets for common cases (`Full year (12 months)` / `Part of year`), named-month `<select>`, direct 4-digit year input, lookup/calculator modals when needed.
5. **Feedback, Reassurance & Recovery:** *After acting, does the user clearly see what changed, whether it saved, and what to do if something is wrong?*
   - Fail examples: Scary red `"error"` badges for upcoming unanswered steps; cryptic `"validation failed"` banners; `Fix it` button that jumps to the wrong tab or leaves the user hunting for the field; losing unsaved input on navigation or dialog close.

---

## 3. GOV.UK / USWDS Complex-Form Rules (Checklist)

- **Plain language & active voice:** Short sentences, concrete verbs, everyday nouns (*"Money you paid to repair the rental"* rather than *"Expenditures attributable to ordinary and necessary repairs"*).
- **Persistent hint text (never placeholder-only):** Help that disappears the moment the user types causes memory errors and fails contrast. Place hints directly beside/below the label (or behind an accessible `(i)` popover for rich examples + citations).
- **Paper-form empathy:** When entering data from a paper/PDF tax form, show fields in recognizable paper-form order with box numbers clearly paired with plain-English titles (e.g., `Box 1 · Wages, tips, other compensation`).
- **One clear decision per section:** Group tightly related fields together (address, ownership, income, expenses); gate complex/rare branches behind an explicit Yes/No question or collapsed disclosure.
- **Constructive, actionable validation:** State (a) which field, (b) what is wrong, and (c) exact format/fix (e.g., `"Employer EIN must be 9 digits (XX-XXXXXXX)"`). Never blame the user or surface raw regex/Rust error strings.
- **Calm defaults & opt-in risk:** Never silently invent `$0` where missing data changes tax legally (e.g., missing stock cost basis must be flagged, not defaulted to `$0`). Warn clearly when a feature is draft/early preview or unsupported instead of guessing.
- **Safe exits & persistence:** Auto-save status is clear; destructive actions (`Remove`, `Delete`) are clearly labeled with a trash icon, kept out of tab bars, and never share the same emphasis as primary actions.

---

## 4. Nielsen's 10 Usability Heuristics (Tagging Cheat Sheet)

| # | Heuristic | Common Failure in Complex Apps |
| --- | --- | --- |
| H1 | Visibility of system status | Unclear save state, silent recomputation, no progress indicator, missing live refund/owed update |
| H2 | Match between system and real world | Leaked `snake_case`, internal IDs, statutory jargon before plain English |
| H3 | User control and freedom | Missing `Cancel`/`Undo`/`← Back`, forced linear trap, accidentally closing unsaved work |
| H4 | Consistency and standards | Same action named/styled differently on sibling pages, mixed checkboxes vs switches |
| H5 | Error prevention | Missing input bounds (`13` months allowed), ambiguous toggles, destructive button inside a tab |
| H6 | Recognition rather than recall | Requiring users to remember a prior-step number, NAICS code, or box meaning without hint/lookup |
| H7 | Flexibility and efficiency | No presets (`Full year`), no search (`Ctrl+K`), retyping prior-year data every year |
| H8 | Aesthetic and minimalist design | AI-slop box-in-box nesting, badge/pill soup, irrelevant edge-case fields visible upfront |
| H9 | Help users recognize/recover from errors | Cryptic error codes, repeated spam diagnostics, broken `Fix it` jump links |
| H10 | Help and documentation | Missing `(i)` context, boilerplate/citation-only `(i)` stubs (`"return input. See ..."`), missing "where to find this on your form", no concrete examples |
