# Anti-AI-Slop Visual Craft & Web Interface Reference

Reference playbook for **Track 2** of `/uxaudit`.
Curated and adapted from:
- **`pbakaus/impeccable`** (Apache-2.0): `audit`, `critique`, `clarify`, `distill`, and `polish` lenses + AI-slop tells
- **`vercel-labs/agent-skills` — `web-design-guidelines`** (MIT): production web form, focus, typography, and interaction rules

Apply the target project's `docs/DESIGN.md` and `docs/UI_GUIDELINES.md` first where rules are more specific.

---

## 1. Visual "AI Slop" Tells (Flag & Distill)

| Tell | What It Looks Like | What Professional Craft Does Instead |
| --- | --- | --- |
| **Box-in-box nesting** | Card → bordered sub-card → bordered field box → floating pill well | Single calm card surface; separate internal sections with hairline dividers (`border-top`) and quiet uppercase labels |
| **Decorative SaaS gradients & glows** | Purple-to-indigo gradients, neon borders, `backdrop-filter: blur` on ordinary cards | Flat intentional surfaces using semantic design tokens; elevation shadows only for modals/popovers/drawers |
| **Badge / pill soup** | Rows of `Status: Off`, `Default`, `Optional`, `Active`, `Enabled` boxed pills competing for attention | Show only high-signal active context as quiet text; reserve colored pills for actionable status or counts |
| **Icon soup** | Decorative icon slapped onto every bullet, heading, or label regardless of meaning | Use icons purposefully for navigation, actions (`add`, `edit`, `trash`, `back`, `search`, `settings`), and help `(i)` |
| **Stretched wide-screen controls** | `$0.00` money box, 6-digit code, date, or `Add another…` button spanning 700–950px | Size inputs proportionally to their data; keep standalone buttons content-hugging (`align-self: flex-start` or inline row) |
| **Botsplaining / filler microcopy** | Exclamation marks, echoed labels, verbose "Welcome! Here you can conveniently…" filler | Concise, active-voice copy that answers a real user question or gets out of the way |
| **Wonky alignment & rhythm** | Sibling inputs shifted vertically because one has a caption; uneven padding/gaps; cramped 3-col wrapping | Consistent spacing scale, top-aligned form grid rows (`align-items: start`), comfortable vertical rhythm |
| **Inconsistent chrome & era drift** | Older views look different from newer views (tabs vs pills, border radii, button weights, icons) | One coherent primitive vocabulary across the whole app |
| **Typography & font-fallback drift** | Bundled fonts declared in CSS but never loaded (silent fallback to OS default), heavy `800` headings everywhere, or monospace used on dollar amounts/summaries | Load self-hosted variable fonts offline (`Inter Variable` / `JetBrains Mono Variable`), use `600`/`700` headings with `-0.02em` tracking, and reserve monospace strictly for IDs/codes/formulas while using tabular sans for currency |
| **Noisy secondary & row-destructive actions** | Low-priority skip buttons (`Not needed`) competing equally with primary CTAs, or saturated red `Delete` buttons on every list row | Demote low-priority skip/dismiss buttons to `ghost`, and rest repeated row-level `Delete` buttons in neutral ghost ink that turns red on hover/focus |
| **Mid-page inline expansion** | Clicking Add/Edit inserts a giant multi-field form in the middle of the page, pushing content down | Dedicated modal dialog (`role="dialog"`) or separate view with top-anchored `← Back` |

---

## 2. The Five Impeccable Lenses (Quick Pass Per Screen)

1. **`audit` (Technical integrity):** Contrast (`>= 4.5:1` body text, `>= 3:1` UI borders/large text), ARIA roles/names, keyboard reachability, focus visibility, responsive overflow, dark-mode token leakage (hardcoded light hexes inside `.dark`).
2. **`critique` (Hierarchy & taste):** Squint at the screenshot — where does your eye land first? Is that the #1 task on this screen? Are secondary metadata and primary CTAs clearly separated in weight?
3. **`clarify` (Copy & labeling):** Read labels, buttons, empty states, tooltips, and error banners. Eliminate ambiguity, duplicated headings, unexplained acronyms, and vague CTAs (*"Submit"*, *"Click here"*, *"Manage"* → *"Save return"*, *"Set up depreciation…"*, *"Fix 2 items"*).
4. **`distill` (Subtraction):** Ask *what can be removed or collapsed without losing clarity?* Strip redundant headers, duplicate nav bars, nested borders, decorative pills, and rare edge-case fields that belong behind progressive disclosure.
5. **`polish` (Final craft):** Check pixel alignment of rows/baselines, tabular numerals on financial columns, truncation/ellipsis handling, consistent icon sizing (`14–16px`), and clean borders where sticky bars meet scrolled content.

---

## 3. Production Web Interface & 8-State Checklist (`web-design-guidelines`)

- **Forms & Inputs:**
  - Every input has a programmatic `<label for>` or `aria-labelledby`/`aria-label`.
  - Proper `inputmode` / `type` (`decimal`, `numeric`, `text`, `email`) without breaking manual entry (e.g., no browser-hijacking date pickers when typing is faster).
  - Never use disappearing `placeholder` text as the only label or instruction.
  - Keep unit prefixes (`$`) single and clear — never double `$ $0.00`.
  - Prevent accidental double submission while saving/loading (`disabled` + `aria-busy`).
- **Focus & Keyboard:**
  - Never suppress `:focus-visible` outlines without an obvious replacement ring.
  - Logical `Tab` order following visual order; modal dialogs trap/manage focus cleanly and close on `Escape`.
  - Keyboard-only users can expand disclosures, switch tabs (`role="tablist"`/`role="tab"`), and operate toggles (`role="switch"`).
- **8-State Completeness:**
  1. `default` — calm, scannable, aligned
  2. `hover` — subtle affordance shift
  3. `focus-visible` — crisp visible ring
  4. `active` — clear selected/pressed feedback
  5. `disabled` — visibly muted + explanation when non-obvious why disabled
  6. `loading` — stable layout (no jarring jump) + busy indicator
  7. `empty` — helpful orientation telling the user what belongs here and how to add the first item
  8. `error` — inline, specific, human-readable, telling the user how to fix it
- **Typography & Layout Stability:**
  - Bundled offline fonts loaded (`Inter Variable` / `JetBrains Mono Variable` — zero silent fallback to OS defaults).
  - `font-variant-numeric: tabular-nums` on every financial figure, line number, date column, and count badge using tabular sans (`--font-sans`), reserving monospace (`--font-mono`) strictly for line IDs, codes, formulas, and file paths.
  - Hairline list rows inside cards instead of sunken 4-sided bordered sub-boxes.
  - Zero horizontal overflow at `1480×960` and `390×844`; mobile touch targets comfortably sized (`>= 44px`).
  - No sticky header/footer overlapping the focused input or bottom buttons without adequate scroll padding.
