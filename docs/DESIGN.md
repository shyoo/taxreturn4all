# Tax Return 4 All — Design System & Product Aesthetic North Star

Authoritative visual identity, anti-AI-slop standards, and average-human tax-form UX bar for
`Tax Return 4 All`. Used by engineers, designers, `/ui-craft`, and the independent `/uxaudit` skill
([`.claude/skills/uxaudit/SKILL.md`](../.claude/skills/uxaudit/SKILL.md)).

Component-level layout guardrails live in [`docs/UI_GUIDELINES.md`](UI_GUIDELINES.md); domain
persona/command wiring for audits lives in [`docs/UX_AUDIT_PROFILE.md`](UX_AUDIT_PROFILE.md).

---

## 1. Visual Identity & Tone

**Target aesthetic: Calm, precision desktop financial software.**
Think Linear / Stripe / modern desktop financial software craft fused with GOV.UK form calmness:

- **Trustworthy, quiet authority.** Warm paper canvas (`#f7f6f3`) with crisp white ledger surfaces
  (`#ffffff`) in light mode; rich slate-zinc (`#0b0f17` canvas, `#141b27` surface) in dark mode.
  Users are doing a high-anxiety annual chore involving real money and IRS deadlines — the
  interface should feel steady, clear, and respectful of their attention.
- **High clarity, comfortable density.** Show what is needed for the current step without
  sprawling vertical wastelands or cramped spreadsheet walls. Never hide critical context, and
  never dump rare tax exceptions onto ordinary filers.
- **Local-first & zero gimmicks.** No fake cheerleading, no marketing fluff, no upsells, no
  decorative visual noise. Every pixel either helps the user answer accurately, verify a number,
  or understand what happens next.

---

## 2. Design Tokens (`app/src/lib/styles/tokens.css`)

Always reference CSS custom properties — never scatter raw hex codes in components.

| Role | Light Mode | Dark Mode | Usage |
| --- | --- | --- | --- |
| Canvas | `--bg-canvas: #f7f6f3` | `#0b0f17` | App backdrop behind cards/panes |
| Sidebar | `--bg-sidebar: #f0efe9` | `#0e131d` | Left navigation rail |
| Surface | `--bg-surface: #ffffff` | `#141b27` | Cards, panels, tables, form sheets |
| Elevated | `--bg-surface-elevated: #ffffff` | `#1b2435` | Modals, popovers, drawers |
| Sunken | `--bg-surface-sunken: #f3f2ed` | `#090d14` | Quiet recessed tracks, table heads |
| Borders | `--border-subtle: #e7e5df` / `--border-default: #d6d3cb` / `--border-strong: #a8a29e` | `#1e293b` / `#2d3b50` / `#475569` | Hairlines (`subtle`), inputs (`default`), hover/active (`strong`) |
| Ink | `--text-primary: #18181b` / `--text-secondary: #44403c` / `--text-muted: #57534e` | `#f8fafc` / `#cbd5e1` / `#94a3b8` | Headings/values, body copy, captions |
| Civic Blue (Action) | `--primary: #0369a1` (`hover: #075985`, `subtle: #e0f2fe`) | `#38bdf8` (`hover: #7dd3fc`) | Primary CTAs, focus rings, active nav, info links |
| Refund / Done | `--refund: #047857` (`bg: #ecfdf5`, `border: #a7f3d0`) | `#10b981` | Refunds, entered/completed records, verified checkboxes |
| Owed / Warning | `--owed` / `--warning: #92400e` (`bg: #fffbeb`, `border: #fde68a`) | `#fbbf24` | Balance due, missing recommended info, caution notes |
| Error | `--error: #b91c1c` (`bg: #fef2f2`, `border: #fecaca`) | `#f87171` | Invalid inputs, blocking filing issues, destructive actions |
| Unsupported | `--unsupported: #7e22ce` (`bg: #faf5ff`, `border: #e9d5ff`) | `#c084fc` | Explicit engine scope refusals |

- **Typography:**
  - `--font-sans`: bundled offline `@fontsource-variable/inter` (`"Inter Variable"`, OFL-1.1) with native OS fallbacks (`-apple-system`, `Segoe UI`, `Roboto`). Body enables OpenType disambiguated numerals/letters (`cv02`, `cv03`, `cv04`, `cv11`).
  - `--font-mono`: bundled offline `@fontsource-variable/jetbrains-mono` (`"JetBrains Mono Variable"`, OFL-1.1) strictly for IRS line IDs, EIN/SSN masks, file paths, formulas, and codes — **not** currency values or list summaries.
  - **Tabular sans numerals (`.tabular-nums`)** on **every** dollar amount, tax rate, line count, and KPI metric (`font-family: var(--font-sans); font-variant-numeric: tabular-nums; font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;`) so columns align without heavy monospace noise.
  - **Scale:** `--text-2xs: 0.7rem` (eyebrow/uppercase labels only — never body copy), `--text-xs: 0.75rem`,
    `--text-sm: 0.8125rem`, `--text-base: 0.875rem`, `--text-lg: 1.0625rem`, `--text-xl: 1.2rem`,
    `--text-2xl: 1.4rem`, `--text-3xl: 1.65rem`.
  - **Tracking & Weights:** `--tracking-tight: -0.02em`, `--tracking-snug: -0.01em`, `--tracking-eyebrow: 0.06em`, `--weight-heading: 600`, `--weight-display: 700`, `--weight-num: 600`.

### Typography Roles

| Role | Family | Size | Weight | Tracking | Usage |
| --- | --- | --- | --- | --- | --- |
| Display / Hero | `--font-sans` | `--text-2xl` | `--weight-display` (`700`) | `--tracking-tight` | Welcome hero title, large trace/KPI figures |
| Page Title | `--font-sans` | `--text-xl` | `--weight-heading` (`600`) | `--tracking-tight` | `Forms`, `Review`, `Export` view headers |
| Section / Card Title | `--font-sans` | `--text-base`–`--text-sm` | `600`–`700` | normal | Hub headers, card titles, form banners |
| Body / UI Label | `--font-sans` | `--text-sm`–`--text-base` | `400`–`500` | normal | Prose, descriptions, controls |
| Tabular Currency / Metric | `--font-sans` | inherits | `--weight-num` (`600`) | `tnum` + `cv11` | Form line amounts, doc summaries, KPIs, ledger balances |
| Eyebrow / Column Header | `--font-sans` | `--text-2xs` | `700` | `--tracking-eyebrow` | Uppercase section & table headers |
| Code / Line ID | `--font-mono` | `--text-xs` | `400`–`600` | normal | `us.f1040.l1z`, formulas, file paths, form codes |

### Button Tiers & List-Row Recipes

| Tier | Rest State | Hover / Focus | Usage |
| --- | --- | --- | --- |
| Primary | `--primary` fill, `--primary-contrast` ink | `--primary-hover` fill | Single primary CTA per panel (`Generate Filled Tax Forms (PDF)`, `Done`, `+ Add a Form`) |
| Secondary | `--bg-surface`, `1px solid --border-default`, `--text-secondary`/`primary` | `--bg-hover`, `--border-strong` | Alternate actions (`Download / Share`, `Edit`, `Start →`) |
| Ghost | Transparent fill & border, `--text-muted` | `--bg-hover`, `--border-subtle`, `--text-primary` | Low-priority skip/dismiss actions (`Not needed`) so primary paths stand out |
| Destructive-hover | Transparent fill & border, `--text-muted` (with `trash` icon) | `--error-bg`, `--error-border`, `--error` | Repeated row-level `Delete` buttons inside multi-row lists (`DocumentsView`) |
| Destructive (single) | `--error-bg`, `--error-border`, `--error` | subtle darken | Single destructive action inside a dedicated editor header |
| Hairline List Rows | Transparent row, `border-bottom: 1px solid --border-subtle` | `--bg-hover` (when clickable) | Checklists & items inside bordered cards (e.g., `ExportView` included forms) — never sunken bordered sub-boxes |
- **Spacing & Radii:**
  - Spacing scale: `--space-1` (`4px`) through `--space-16` (`64px`); standard control height
    `--control-height: 32px` (desktop), `>= 44px` tap targets on mobile (`<= 768px`).
  - Radii: `--radius-sm: 5px`, `--radius-md: 7px`, `--radius-lg: 10px`, `--radius-xl: 13px`,
    `--radius-full: 9999px`.
  - Shell geometry: `--sidebar-width: 232px`, `--topbar-height: 48px`, `--inspector-width: 296px`.
  - Shadows reserved for true elevation (modals, popovers, drawers) — flat cards rely on
    `1px solid var(--border-subtle)` and surface contrast, not drop-shadow stacks.

---

## 3. Anti-AI-Slop Standards

Adapted from **`pbakaus/impeccable`** (Apache-2.0) and **`vercel-labs/agent-skills`
`web-design-guidelines`** (MIT). Any screen showing these tells fails Track 2 review:

1. **No surface/border soup (box-in-box):** At most **one** bordered card surface per logical panel.
   Inside cards, group sections with hairline dividers (`border-top: 1px solid var(--border-subtle)`)
   and quiet uppercase labels — never nested bordered mini-cards or sunken floating tab wells.
2. **No decorative gradients, glows, or glassmorphism:** No purple-to-indigo SaaS gradients,
   `backdrop-filter: blur` gimmicks on normal content cards, or neon glow borders.
3. **No icon soup or badge/pill spam:** Use `Icon.svelte` pictograms intentionally (nav, add, edit,
   trash, back, settings, sparkles, search, info). Do not paste icons onto every bullet or stack
   rows of `"Off" | "Disabled" | "Default"` status pills. Show only high-signal active state.
4. **No "botsplaining" or robotic microcopy:** Cut filler headers, exclamation-mark cheerleading,
   echoed labels ("Optional note — enter an optional note"), and raw developer jargon (`snake_case`,
   fact IDs, stack traces, internal form keys).
5. **No stretched or misaligned controls:** Size text, money, code, date, and file inputs
   proportionally to their data; never stretch standalone action buttons edge-to-edge on wide
   desktop cards; align sibling `<QuestionRenderer>` cells from the top (`align-items: start`) on
   12-column grids.
6. **No mid-page inline expansion (Rule 4b):** Clicking Add/Edit on any record (document, sale,
   asset, lot, rental depreciation) opens a modal dialog or dedicated page — never pushes later
   sections down inside the page.
7. **Complete 8-state tactile polish:** Every interactive control cleanly handles `default`,
   `hover`, `focus-visible` (crisp `--focus-ring`, never removed), `active`, `disabled` (with clear
   reason why when non-obvious), `loading` (prevent double-submit, keep layout stable), `empty`
   (calm actionable first-run guidance), and `error` (specific, inline, recoverable).
8. **True dark-mode parity:** Dark mode is a first-class surface check, not an afterthought —
   verify contrast (`>= 4.5:1` text, `>= 3:1` UI borders/icons), modal backdrops, callouts, and
   disabled controls in `.dark`.

---

## 4. Average-Human Tax Form UX Standards

Adapted from **GOV.UK Service Manual**, **U.S. Web Design System (USWDS)**, and **Nielsen's 10
Usability Heuristics**. Assume an ordinary human filing once a year with **zero tax-software
fluency**:

1. **Zero-Googling Comprehension:** Every non-obvious question or IRS/state box must be answerable
   from what is on screen right now:
   - Plain-English label first (form/line number secondary, e.g., `Wages, tips, other compensation (Box 1)`).
   - **Persistent hint text** or accessible **`(i)` InfoPopover** explaining *what it means*,
     *where to find it on the paper/PDF form*, and a concrete **`Example:`** when helpful.
   - **Never rely on vanishing placeholders** as the sole label or instruction.
2. **Human-Native Controls:** Match the control to how a person thinks:
   - Prefer quick presets for common cases (`Full year (12 months)` / `Part of year`, `Full year (365 days)` / `Part of year`, `None (0 days)` / `Some personal days`) before showing raw numeric boxes.
   - Use 4-digit year inputs and named-month `<select>`s — never 12-click or 365-click `+/-` steppers.
   - Group related paper-form fields cleanly in paper-form order (e.g., W-2 boxes, Schedule E lines).
3. **Ruthless Progressive Disclosure & Conditional Gating:**
   - Uncommon events (deceased dates, MFS rules, foreign ADS elections, Form 4562 overrides,
     custody/8332/2120) stay gated behind opt-in toggles, topic cards, or collapsed `<details>`
     until relevant — and modal-managed fields must never auto-expand raw override panels.
4. **Actionable Errors, Reassurance & Orientation:**
   - Validate with plain-English instructions stating *what went wrong* and *how to fix it*
     (e.g., `"Enter the 9-digit EIN as XX-XXXXXXX"` — never `"regex mismatch"`).
   - Always make location, save state, refund/owed impact, and next action obvious.
   - Calm tone for unfinished upcoming steps (blue `"remaining"`, not scary red `"error"` badges).
5. **Accessible by Construction (WCAG 2.2 AA):**
   - Programmatic label wiring (`for`/`id` or `aria-labelledby`), proper `role="dialog"` /
     `aria-modal="true"` / `Escape` handling, `role="switch"` for binary preferences vs `.t4a-checkbox`
     for paper-form & attestation checkboxes, `>= 4.5:1` contrast, `>= 44×44px` mobile touch targets,
     zero horizontal overflow at `390×844` and `1480×960`.

---

## 5. Attribution

- Anti-AI-slop visual/craft & critique/clarify/distill/polish lens adapted from
  [`pbakaus/impeccable`](https://github.com/pbakaus/impeccable) (Apache-2.0).
- Web interface, form, focus, and state guidelines adapted from
  [`vercel-labs/agent-skills`](https://github.com/vercel-labs/agent-skills)
  (`web-design-guidelines`, MIT).
- Accessibility automation powered by
  [`@axe-core/playwright`](https://github.com/dequelabs/axe-core-npm) (MPL-2.0, `devDependency`).
- Plain-language, hint-text, and complex-form UX principles informed by the GOV.UK Service Manual
  (OGL v3.0), U.S. Web Design System (USWDS, public domain), and Jakob Nielsen's 10 Usability
  Heuristics.
