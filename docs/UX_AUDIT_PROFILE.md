# Tax Return 4 All — UX Audit Project Profile

Thin domain adapter loaded by the independent `/uxaudit` skill
([`.claude/skills/uxaudit/SKILL.md`](../.claude/skills/uxaudit/SKILL.md),
[`.agents/skills/uxaudit/SKILL.md`](../.agents/skills/uxaudit/SKILL.md)).
Keep generic audit methodology in the skill itself; keep `Tax Return 4 All`-specific personas,
commands, constraints, and routing dispositions here.

---

## 1. Authoritative Project Context

- **Design North Star:** [`docs/DESIGN.md`](DESIGN.md) (Calm, Precision Desktop Financial Software)
- **Component Craft Guardrails:** [`docs/UI_GUIDELINES.md`](UI_GUIDELINES.md) (incl. Rule 4b no inline expansion)
- **Living Defect Registry & Historical Rubric:** [`docs/UX_AUDIT.md`](UX_AUDIT.md)
- **Architecture & Invariants:** [`AGENTS.md`](../AGENTS.md)

### Hard Project Guardrails During Audits & Fixes
- **Real Engine Only:** Audits run against the real Rust `ui_driver` + `t4a` CLI via
  `uxaudit_driver.mjs` (never mock mode; `"Demo data"` pill leakage is a `🔴 P0` defect).
- **Immutable Shipped Tax Years:** Audit findings routed to engine code (`C`) must target
  `crates/t4a-session`, `crates/t4a-agent`, `crates/t4a-model`, or `crates/t4a-*-2026`.
  **Never** modify shipped TY2025 math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`,
  `t4a-states-2025`).
- **Synthetic Data Only (No Real PII):** Use synthetic names/addresses and IRS test SSNs/EINs
  (`900-00-0001`, `900-00-0002`, `00-0000001` with `// pii-ok: synthetic` in tracked files).
  Never read or paste real taxpayer data.
- **Windows Background Hygiene:** Never kill browsers by image name. Always stop persistent
  browsers via `node app/scripts/uxaudit_browser.mjs stop`. Keep `windowsHide: true` helpers intact.

---

## 2. Five Novice-Taxpayer Personas (`--scope personas`)

Evaluate every step assuming an **ordinary human filing once a year without tax-software training**:

| # | Persona ID | Who They Are | Key Journeys Audited | Screens Captured |
| --- | --- | --- | --- | --- |
| 1 | `p1_single_w2` | **First-time single W-2 filer** (salary, employer HDHP, no prior filing confidence) | Personal Step 5 Health Coverage HDHP selector; W-2 manual editor (Boxes 1–20, Box 12/14, blank EIN amber warning) | `p1_single_health_step`, `p1_single_w2_editor` |
| 2 | `p2_family_mfj` | **Married couple with young child & mortgage** (1099-INT, 1099-DIV w/ foreign tax, 1098) | Step 3 child dependent age-tailored view + `Full year (12 months)` toggle; 1099-DIV editor (Box 2c, Foreign Tax Creditability) | `p2_family_child_dep`, `p2_family_1099div` |
| 3 | `p3_investor` | **RSU & crypto investor** (noncovered 1099-B, crypto sale, capital loss carryover) | 1099-B noncovered RSU editor + verification checkboxes; Guided Investments wizard with `CapitalSaleDialog` modal open | `p3_investor_1099b`, `p3_investor_crypto_modal` |
| 4 | `p4_landlord_biz` | **Landlord & side-hustle freelancer** (Schedule C + Schedule E residential rental) | Schedule C with `BusinessCodeModal` NAICS finder open; Schedule E with `RentalDepreciationModal` open; Schedule E `(i)` help popover open | `p4_landlord_schc_naics`, `p4_landlord_rental_dep_modal`, `p4_landlord_help_popover` |
| 5 | `p5_retiree` | **Retiree with direct rollover** (Form 1099-R Code G, MFJ `Belongs to` ownership, state withholding) | 1099-R editor with Code G direct rollover, `Belongs to` owner dropdown, and Box 15 state field | `p5_retiree_1099r_rollover` |

Additional scopes covered under `--scope all`:
- `welcome`, `personal`, `income`, `deductions`, `other`, `state` (CA/NY/IL), `documents`, `forms` (1040, `Why?`, CA 540), `review`, `export` (TY2025/1040-X + TY2026 draft gate), `dark` (dark-mode contrast & surface checks: `d1_dark_income_hub`, `d2_dark_documents_w2`, `d3_dark_review`), `mobile` (`390×844` responsive views).

---

## 3. Verification & Sweep Commands

```bash
# Full automated sweep (all desktop + 5 personas + dark mode + mobile + @axe-core/playwright)
node app/scripts/uxaudit_sweep.mjs --scope all --out app/test-results/uxaudit/<run_id>

# Targeted scopes:
# all | welcome | personal | income | deductions | other | state |
# documents | forms | review | export | personas | dark | mobile

# Interactive persistent browser for ad-hoc spot checks (modals, popovers, errors, keyboard focus, axe)
export UXAUDIT_STATE_FILE=app/test-results/uxaudit/<worker>_browser.json
node app/scripts/uxaudit_browser.mjs start [--mobile]
node app/scripts/uxaudit_browser.mjs start-return --year 2025 --states ca
node app/scripts/uxaudit_browser.mjs probe
node app/scripts/uxaudit_browser.mjs axe
node app/scripts/uxaudit_browser.mjs shot app/test-results/uxaudit/<worker>_check.png --full
node app/scripts/uxaudit_browser.mjs stop

# Mandatory report coverage & privacy gates (both must exit 0)
node app/scripts/uxaudit_coverage_check.mjs \
  --manifest app/test-results/uxaudit/<run_id>/manifest.json \
  --report transient_docs/uxaudit_<scope>_<model>_<YYYY-MM-DD>.md
cargo xtask pii-scan
```

---

## 4. Routing Dispositions

Tag every finding in audit reports with one disposition:

| Code | Target Area | Files |
| --- | --- | --- |
| `A` | Svelte UI component, progressive disclosure, modal/page flow, help popovers | `app/src/lib/components/*`, `app/src/lib/views/*` |
| `B` | Guided interview taxonomy, wording, labels, help text, step/topic placement | `app/src/lib/engine/guided.ts`, `app/src/lib/util/boxHelp.ts`, `boxLabels.ts` |
| `C` | Session diagnostics, interview enrichment, validation, TY2026 catalog (**never TY2025 math**) | `crates/t4a-session`, `crates/t4a-agent`, `crates/t4a-model`, `crates/t4a-*-2026` |
| `D` | Layout, CSS tokens, typography, dark mode, responsive, WCAG/ARIA | `app/src/lib/styles/tokens.css`, `app/src/**/*.svelte` |
| `E` | Product or tax-design decision requiring owner input (do not guess) | Escalate in report |

---

## 5. Key Shared Primitives (For Track 4 Systemic Root-Cause Grouping)

Group recurring screen-level symptoms under these shared root-cause primitives whenever applicable:
- `QuestionRenderer.svelte` (labels, `(i)` popovers, hints, counts/presets, widths, diagnostics)
- `RepeatGroupList.svelte` (tabs, `[+]`, `Remove`, section grids, optional `<details>`, summary strips)
- `DocumentsView.svelte` / `ImportPanels.svelte` / `AiIntakePanel.svelte` (16 paper forms, AI/PDF import tabs, draft review table, owner selector)
- `TopicHub.svelte` / `PersonalWizard.svelte` / `IncomeHub.svelte` (topic cards, back headers, banners, walkthrough mode)
- `InspectorPane.svelte` / `ReviewView.svelte` / `FormsView.svelte` / `ExportView.svelte` (live ledger, audit check, `Why?`, export gates)
- `Sidebar.svelte` / `TopBar.svelte` / `MobileNavBar.svelte` / `CommandPalette.svelte` (navigation chrome, mobile drawer, Ctrl+K)
- `tokens.css` (surface contrast, dark mode, focus rings, spacing, radii, typography, `.t4a-switch`/`.t4a-checkbox`)
- `guided.ts` / `interview_enrichment.rs` / `boxHelp.ts` / `boxLabels.ts` (plain-English copy, gating, examples)
