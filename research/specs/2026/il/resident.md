# Form IL-1040: Illinois Resident Individual Income Tax Return — TY2026

| | |
|---|---|
| Form | `il.il1040` (`il1040`, `il.schm`, `il.schile`, `schicr`, `schwit` — full-year resident) |
| Sources | **2026 Primary:** `il-dor.il1040es.2026`, `il-dor.il700t.2026`, `il-dor.pub130.2026`, `il-dor.qa-exemption.2026`<br>**Baseline Structural Reference (pending 2026 Form IL-1040 / Schedule instructions):** `ildor.il1040.2025`, `ildor.il1040i.2025`, `ildor.schm.2025`, `ildor.schile.2025`, `ildor.pub101.2025`, `ildor.pub120.2025` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year Illinois resident monetary core on Form IL-1040 (Tier 1): federal AGI starting point (`us.f1040.l11b`, fallback `l11a`), federally tax-exempt interest/dividend addback (`Line 2 = us.f1040.l2a`), Schedule M core subtractions (Line 22 U.S. Treasury/agency interest and Line 25 non-Illinois state tax refund recovery), Line 5 Social Security & qualifying retirement subtraction, Line 6 Illinois income tax refund subtraction, **TY2026 Step 4 Exemption Allowance (`$2,925` personal/dependent + `$1,000` age 65+/blind, dependent base-income test at `$2,925`, `$250,000`/`$500,000` AGI cliff)**, **flat `4.95%` tax (`Line 12`)**, use tax reporting (`Line 21`: `"none"` / `"worksheet"`), Illinois withholding (`Box 15 == "IL"`), and estimated payments (`Line 26`). Explicit `Unsupported` boundaries: part-year/nonresident (`Schedule NR`), `Schedule CR` other-state credit (`Line 15`), `Schedule ICR` (`Line 16`), `Schedule 1299-C` (`Line 17`), investment credit recapture (`Line 13`), household employment tax (`Line 20`), cannabis/gaming surcharge (`Line 22`), pass-through/PTET credits (`Lines 27–28`), **Illinois EITC & Child Tax Credit (`Lines 29–30` / `Schedule IL-E/EITC` Steps 3–5)**, `Form IL-2210`, complex Schedule M lines, use-tax table (`"table"` pending 2026 UT table or `> $600`/`$1,200`), and paper PDF export pending 2026 IL-1040 release. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (`Widowed` on IL-1040) | `ildor.il1040.2025` Step 1 Line B |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (`il-dor.qa-exemption.2026`: turned 65 at any point in 2026, i.e., `dob <= 1961-12-31` / `dob < 1962-01-01`; note `t4a-states-2025` used IRS-style `aged_born_before = "1961-01-02"`, which corresponds to `dob <= 1962-01-01` in TY2026 — confirm Jan. 1 boundary on `IL-1040-I (2026)` release) | `il-dor.qa-exemption.2026` |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Boolean | Legally blind (`$1,000` each) | `il-dor.qa-exemption.2026` |
| `us.taxpayer.can_be_claimed_as_dependent` / `us.spouse.*` | Boolean | Dependent on another's return (controls `$2,925` base-income test) | `il-dor.qa-exemption.2026` |
| `us.dependents.count` | Integer | Qualifying dependents (`$2,925` each) | `il-dor.qa-exemption.2026`; `il-dor.il700t.2026` p. 3 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal AGI (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.f1040.l2a` / `l4b` / `l5b` / `l6b` | Money | Tax-exempt interest (`l2a` added on Line 2); IRA/pension/SS (`l4b+l5b+l6b` subtracted on Line 5) | `ildor.pub120.2025` baseline |
| `us.sch1.l1` / `us.f4972.l30` | Money | State/local refunds (`l1`); Form 4972 lump-sum (`> 0` -> `Unsupported`) | `ildor.il1040i.2025` baseline |
| `us.1099-int.*.box3` / `us.1099-oid.*.box8` | Money | U.S. Treasury/Savings Bond interest & OID (Schedule M Line 22) | `ildor.pub101.2025` baseline |
| `us.w2.*.box15`, `.box17` / `us.1099-*` | String / Money | `"IL"` state code and IL tax withheld | `il-dor.pub130.2026` |
| `il.residency` | Choice | `full_year_resident` \| `part_year_resident` \| `nonresident` | `ildor.il1040.2025` Step 1 Line D |
| `il.estimated_payments` | Money | 2026 Form IL-1040-ES payments + 2025 overpayment applied | `il-dor.il1040es.2026` |
| `il.other_state_credit_claimed` / `il.schicr.claimed` / `il.eitc.claimed` | Boolean | Out-of-scope credit boundary triggers | `il-dor.il1040es.2026` p. 2 Line 8 |
| `il.use_tax.method` / `il.use_tax.amount` | Choice / Money | `"none"` (default), `"worksheet"` (`il.use_tax.amount`), or `"table"` (`Unsupported` pending 2026 table) | `ildor.il1040i.2025` baseline |
| `il.il_refund_in_sch1_l1` / `il.other_state_refund_in_sch1_l1` | Money | IL refund (Line 6) vs non-IL refund (Schedule M Line 25) | `ildor.il1040i.2025` baseline |
| `il.unsupported.*` | Any | Escape-hatch boundary markers | Engine boundary convention |

## Lines

All dollar amounts round to whole dollars (`ROUND_HALF_UP`).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.schm.l12` / `l22` / `l25` / `l42` | Schedule M Additions & Subtractions | `l12 = $0` (`Unsupported` if additions supplied); `l22 = max(0, Σ box3 + box8 - excluded)`; `l25 = other_state_refund_in_sch1_l1`; `l42 = l22 + l25` | dollars | `ildor.schm.2025` baseline |
| `il.schile.s2.l1` | Dependent exemption allowance | `us.dependents.count * $2,925` (`$0` if FAGI `> $500,000` MFJ / `> $250,000` other) | dollars | `il-dor.qa-exemption.2026`; `il-dor.il700t.2026` p. 3 |
| `il.il1040.l1`..`l4` | Total income | `l1 = us.f1040.l11b (or l11a)`, `l2 = us.f1040.l2a`, `l3 = schm.l12`, `l4 = l1 + l2 + l3` | dollars | `ildor.il1040.2025` baseline |
| `il.il1040.l5`..`l9` | Subtractions & Base Income | `l5 = SS/IRA/pension`, `l6 = IL refund`, `l7 = schm.l42`, `l8 = l5 + l6 + l7`, `l9 = max(0, l4 - l8)` | dollars | `ildor.il1040.2025` baseline |
| `il.il1040.l10a` | Personal exemption | `$0` if FAGI `> $500k` MFJ / `$250k` other. Else **`$2,925`** (`single`/`hoh`/`mfs`/`qss`; `$0` if dependent and `l9 > $2,925`), **`$5,850`** (`mfj`; reduced by `$2,925` per dependent spouse when `l9 > $2,925` / `$5,850`) | dollars | `il-dor.qa-exemption.2026`; `il-dor.il700t.2026` p. 3 |
| `il.il1040.l10b` / `l10c` | Age 65+ & Blind exemptions | `$0` if FAGI `> limit`; else `count(age >= 65) * $1,000` + `count(blind) * $1,000` | dollars | `il-dor.qa-exemption.2026` |
| `il.il1040.l10d` / `l10` | Dependent & Total exemptions | `$0` if FAGI `> limit`; else `l10a + l10b + l10c + il.schile.s2.l1` | dollars | `il-dor.qa-exemption.2026` |
| `il.il1040.l11` | Net income | `max(0, il.il1040.l9 - il.il1040.l10)` | dollars | `il-dor.il1040es.2026` p. 2 Line 3 |
| `il.il1040.l12` | Tax amount (**4.95%**) | `round_dollars(il.il1040.l11 * 4.95%)` | dollars | `il-dor.il1040es.2026` p. 2 Line 4; `il-dor.il700t.2026` p. 1, 3 |
| `il.il1040.l13`..`l23` | Credits, Use Tax & Total Tax | Nonrefundable credits `$0` in Tier 1 (`Unsupported` if claimed); `l21 = use_tax` (`$0` default); `l23 = l19 + l21` | dollars | `il-dor.il1040es.2026` p. 2 |
| `il.il1040.l25`..`l41` | Withholding, Payments & Refund/Owed | `l25 = Σ IL withholding`, `l26 = il.estimated_payments`, `l31 = l25 + l26`, `l32 = max(0, l31 - l23)`, `l33 = max(0, l23 - l31)` | dollars | `il-dor.il1040es.2026` p. 2 |
| `il.summary.agi` | Summary Illinois base income | `il.il1040.l9` | dollars | `StateSummaryConfig` |
| `il.summary.total_tax` | Summary total tax | `il.il1040.l23` | dollars | `StateSummaryConfig` |
| `il.summary.refund_or_owed` | Summary refund (+) or owed (-) | `il.il1040.l37 - il.il1040.l41` (equivalently `l31 - l23`) | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **TY2026 Exemption Allowance & AGI Cliff (`il-dor.qa-exemption.2026`, `il-dor.il700t.2026` p. 3):**
   - Basic exemption indexed to **`$2,925`** per taxpayer, spouse, and dependent for tax years beginning Jan. 1, 2026 (up from `$2,850` in TY2025).
   - **Dependent rule:** If claimed as a dependent by someone else, the `$2,925` personal exemption is allowed ONLY if Illinois base income (`il.il1040.l9`) `<= $2,925`; if `l9 > $2,925`, it drops to `$0`.
   - **AGI cliff:** Entire Line 10 (`l10a + l10b + l10c + l10d`) is `$0` when FAGI `> $500,000` (`mfj`) or `> $250,000` (all other filing statuses).
2. **Below-AGI Federal Deductions (`§ 170(p)`, Schedule 1-A, `§ 199A`):** Form IL-1040 starts at Federal AGI (`us.f1040.l11b`); federal below-AGI deductions do not flow into Illinois base income.
3. **Explicit `Unsupported` Boundaries:** `il.residency != "full_year_resident"`, `il.other_state_credit_claimed`, `il.schicr.claimed`, `il.eitc.claimed` (or `us.f1040.l27a > $0` without opt-out), `il.use_tax.method == "table"` (or `> $600`/`$1,200`), `us.f4972.l30 > $0`, `il.unsupported.*`, and paper PDF export (`il.pdf_2026_unavailable`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`il-single-w2`) | Single, W-2 `$60,000`, IL wh `$2,900` | `l1 = 60000`, `l9 = 60000`, `l10a = 2925`, `l11 = 57075`, `l12 = 2825` (`57075 * 4.95% = 2825.2125 -> 2825`), `refund_or_owed = 75` |
| Synthetic TY2026 MFJ Dependents (`il-mfj-dependents`) | MFJ, W-2 `$80,000` + `$40,000`, IL wh `$5,400`, 2 dependents | `l1 = 120000`, `l10a = 5850`, `l10d = 5850`, `l10 = 11700`, `l11 = 108300`, `l12 = 5361` (`108300 * 4.95% = 5360.85 -> 5361`), `refund_or_owed = 39` |
| Synthetic TY2026 Senior (`il-senior-retirement`) | Single age 67 (`1959-03-01`), pension `$30,000` (IL wh `$200`), IRA `$10,000`, taxable SS `$17,000`, bank int `$10,000` | `l1 = 67000`, `l5 = 57000`, `l9 = 10000`, `l10a = 2925`, `l10b = 1000`, `l10 = 3925`, `l11 = 6075`, `l12 = 301` (`6075 * 4.95% = 300.7125 -> 301`), `refund_or_owed = -101` |
| Synthetic TY2026 Cliff (`il-high-agi-cliff`) | Single, W-2 `$300,000` (`> $250,000`), IL wh `$14,000` | `l1 = 300000`, `l10 = 0`, `l11 = 300000`, `l12 = 14850`, `refund_or_owed = -850` |

## Changes from prior year

- **Personal & dependent exemption allowance (`il-dor.qa-exemption.2026`, `il-dor.il700t.2026` p. 3):** Indexed from `$2,850` (TY2025) to **`$2,925`** per exemption for TY2026.

## Open questions

- **2026 `Form IL-1040` / `IL-1040-I` / `Schedule IL-E/EITC` Publication:** Awaiting final 2026 instructions for updated Use Tax Table, Schedule IL-E/EITC / Schedule ICR parameters (all guarded `Unsupported` in Tier 1), and final confirmation of the Jan. 1 birthday edge case (`dob <= 1961-12-31` per `il-dor.qa-exemption.2026` vs. federal-style `dob <= 1962-01-01`).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter il-2026`: verified 4/4 pinned sources (`il-dor.il1040es.2026`, `il-dor.il700t.2026`, `il-dor.pub130.2026`, `il-dor.qa-exemption.2026`).
  - Audited cached sources directly: confirmed **`4.95%`** flat rate (`IL-1040-ES` p. 2 Line 4, `IL-700-T` pp. 1, 3), **`$2,925`** personal and dependent exemption allowance (`il-dor.qa-exemption.2026`, `IL-700-T` p. 3), dependent base-income test at `$2,925`, `$1,000` age 65+/blind exemption, `$500,000` (MFJ) / `$250,000` (other) FAGI cliff, and `IL-E/EITC` Steps 3–5 / `Schedule ICR` `Unsupported` boundaries.
  - Cross-checked `crates/t4a-states-2025/src/il.rs` & `params/il.toml`: clarified `il.il1040` `primary_form()`, explicit `il.summary.{agi,total_tax,refund_or_owed}` (`l37 - l41`), Z3-compatible `[flat_tax]` (`rate = "4.95"`), and noted the Jan. 1 age-65 boundary nuance (`il-dor.qa-exemption.2026` vs. 2025 `params/il.toml` `1961-01-02`).
  - Recomputed all 4 worked examples (`il-single-w2`, `il-mfj-dependents`, `il-senior-retirement`, `il-high-agi-cliff`) in Python `Decimal` (`ROUND_HALF_UP`): exact match.
