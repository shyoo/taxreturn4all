# North Carolina Resident Individual Income Tax (Form D-400) — TY2026

| | |
|---|---|
| Form | `nc.d400` (`d400`, supported by `nc.d400schs` Schedule S; `nc.d400scha` and `nc.d400tc` guarded `Unsupported`) |
| Sources | **2026 Primary:** `nc-dor.nc30.2026`, `nc-dor.std-itemized.2026`, `nc-leg.gs105-153-7.2026`, `nc-leg.gs105-153-5.2026`<br>**Baseline Structural Reference (pending 2026 Form D-400 / D-401 release):** `nc-dor.d401.2025`, `nc-dor.d400.2025`, `nc-dor.d400-schs.2025` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year resident monetary core: Federal AGI starting point (`us.f1040.l11b`, fallback `l11a`), core Schedule S adjustments (non-NC municipal bond interest addition, state/local tax refund subtraction, U.S. government obligation interest subtraction, Social Security/Railroad Retirement subtraction), NC Child Deduction (`G.S. § 105-153.5(a1)`), NC Standard Deduction (`$12,750` / `$25,500` / `$19,125` / `$0` MFS spouse itemizing), **TY2026 flat `3.99%` tax** (`G.S. § 105-153.7(a)`), NC withholding (`Box 15 == "NC"`), estimated payments, and summary nodes (`nc.summary.*`). Explicit `Unsupported` boundaries: part-year/nonresident (`Schedule PN`), `D-400TC` other-state tax credit, **NC Schedule A itemized deductions** (`nc.itemized_deductions`, pending 2026 `D-401` guidance on IRC § 164 SALT cap conformity), Bailey/Uniformed Services retirement deductions, bonus depreciation/§ 179/NOL/PTE/IRC nonconformity items, and paper PDF export until 2026 D-400 forms ship. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nc.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview` |
| `nc.estimated_payments` | Money | 2026 NC estimated tax and extension payments | `register_tier1_resident_interview` |
| `nc.other_state_credit_claimed` | Bool | Whether claiming `D-400TC` credit for income taxes paid to another state | `register_tier1_resident_interview` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `G.S. § 105-153.5(a)(1)` |
| `us.dependents.ctc_count` | Integer | Number of qualifying children allowed a federal child tax credit under `IRC § 24` | `G.S. § 105-153.5(a1)` (`nc-leg.gs105-153-5.2026`) |
| `us.sch1.l1` | Money | State or local income tax refund included in federal AGI | `G.S. § 105-153.5(b)` |
| `us.1099-int.*.box3` | Money | Interest from direct obligations of the United States included in FAGI | `nc-dor.d401.2025` baseline; `G.S. § 105-153.5(b)(1)` |
| `us.f1040.l6b` | Money | Taxable Social Security benefits included in FAGI | `G.S. § 105-153.5(b)(5a)` |
| `us.w2.*.box15`, `.box17` | Text / Money | State postal code (`"NC"`) and NC income tax withheld | `nc-dor.nc30.2026` |
| `us.1099-*.state` / withholding | Money | NC income tax withheld on Forms 1099 / W-2G matching `"NC"` | `nc-dor.nc30.2026` |
| `nc.muni_interest_non_nc` | Money | Interest from obligations of states other than NC (added back on Sch S Line 1) | `G.S. § 105-153.5(c)(1)` (`nc-leg.gs105-153-5.2026`) |
| `nc.mfs_spouse_itemizes` | Bool | For MFS filers, whether the other spouse claims itemized deductions (reduces NC standard deduction to `$0`) | `nc-dor.std-itemized.2026` |
| `nc.itemized.*` | Any | Optional NC Schedule A itemized deductions (triggers `Unsupported` in TY2026 Tier 1 pending `D-401 (2026)`) | `nc-dor.std-itemized.2026` |
| `nc.use_tax` | Money | NC Consumer Use Tax (default `$0`) | `nc-dor.d401.2025` baseline |
| `nc.unsupported.*` | Any | Escape-hatch marker for out-of-scope NC adjustments/credits | Engine boundary convention |

## Lines

All dollar amounts are rounded to the nearest whole dollar (`ROUND_HALF_UP`, `$0.50` rounds up).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nc.d400schs.l1` | Interest from non-NC state obligations | `nc.muni_interest_non_nc` (default `$0`) | dollars | `G.S. § 105-153.5(c)(1)` (`nc-leg.gs105-153-5.2026`) |
| `nc.d400schs.l16` | Total additions | `nc.d400schs.l1` (`Unsupported` if non-Tier-1 additions supplied) | dollars | `nc-dor.d400-schs.2025` baseline |
| `nc.d400schs.l17` | State or local income tax refund | `us.sch1.l1` | dollars | `G.S. § 105-153.5(b)` |
| `nc.d400schs.l18` | Interest from U.S. obligations | $\sum \text{us.1099-int.*.box3}$ | dollars | `G.S. § 105-153.5(b)(1)` |
| `nc.d400schs.l19` | Taxable Social Security & RR benefits | `us.f1040.l6b` | dollars | `G.S. § 105-153.5(b)(5a)` |
| `nc.d400schs.l41` | Total deductions | `l17 + l18 + l19` | dollars | `nc-dor.d400-schs.2025` baseline |
| `nc.d400.l6` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `G.S. § 105-153.5` |
| `nc.d400.l7` | Additions to federal AGI | `nc.d400schs.l16` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l8` | Add Lines 6 and 7 | `nc.d400.l6 + nc.d400.l7` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l9` | Deductions from federal AGI | `nc.d400schs.l41` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l10a` | Number of qualifying children | `us.dependents.ctc_count` (`IRC § 24`) | integer | `G.S. § 105-153.5(a1)` |
| `nc.d400.l10b` | Child deduction | `nc.d400.l10a * table_amount(us.filing_status, nc.d400.l6)` (see Condition 1) | dollars | `G.S. § 105-153.5(a1)` (`nc-leg.gs105-153-5.2026`) |
| `nc.d400.l11` | NC standard deduction | `$12,750` (`single`/`mfs`), `$0` (`mfs` spouse itemizes or ineligible for fed std ded), `$19,125` (`hoh`), `$25,500` (`mfj`/`qss`). No extra 65+/blind amount. (`nc.itemized.*` triggers `Unsupported`.) | dollars | `G.S. § 105-153.5(a)(1)`; `nc-dor.std-itemized.2026` |
| `nc.d400.l12a` | Add Lines 9, 10b, and 11 | `nc.d400.l9 + nc.d400.l10b + nc.d400.l11` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l12b` | Subtract Line 12a from Line 8 | `nc.d400.l8 - nc.d400.l12a` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l14` | North Carolina taxable income | `nc.d400.l12b` (full-year resident) | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l15` | North Carolina income tax | `round_dollars(max(0, nc.d400.l14) * 3.99%)` (`0.0399`) | dollars | `G.S. § 105-153.7(a)` (`nc-leg.gs105-153-7.2026`); `nc-dor.nc30.2026` p. 1 |
| `nc.d400.l16` | Tax credits (`D-400TC`) | `$0` in Tier 1 (if `nc.other_state_credit_claimed`, emit `Unsupported` ID `nc.other_state_credit`) | dollars | `nc-dor.d400tc.2025` baseline |
| `nc.d400.l17` | Net tax after credits | `max(0, nc.d400.l15 - nc.d400.l16)` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l18` | Consumer use tax | `nc.use_tax` (default `$0`) | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l19` | Total tax | `nc.d400.l17 + nc.d400.l18` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l20a` / `l20b` | Taxpayer / Spouse NC tax withheld | Sum of `"NC"` W-2 / 1099 / W-2G withholding | dollars | `nc-dor.nc30.2026` |
| `nc.d400.l25` | Net payments | `l20a + l20b + nc.estimated_payments` | dollars | `nc-dor.d400.2025` baseline |
| `nc.d400.l26a` / `l28` | Tax due / Overpayment | `max(0, l19 - l25)` / `max(0, l25 - l19)` | dollars | `nc-dor.d400.2025` baseline |
| `nc.summary.agi` | Summary AGI | `nc.d400.l6` | dollars | `nc-dor.d400.2025` baseline |
| `nc.summary.total_tax` | Summary total tax | `nc.d400.l19` | dollars | `nc-dor.d400.2025` baseline |
| `nc.summary.refund_or_owed` | Summary refund (+) or owed (-) | `nc.d400.l25 - nc.d400.l19` | dollars | `nc-dor.d400.2025` baseline |
| `nc.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year, `nc.other_state_credit_claimed`, `nc.itemized.*`, `nc.unsupported.*`, and unmodeled IRC nonconformity items | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2026 Child Deduction Table (`G.S. § 105-153.5(a1)`, `nc-leg.gs105-153-5.2026`):**
   Based on `us.filing_status` and **Federal AGI (`nc.d400.l6`)**, per qualifying child (`IRC § 24`):
   - **MFJ / QSS:** `<= $40,000`: `$3,000`; `> $40,000–$60,000`: `$2,500`; `> $60,000–$80,000`: `$2,000`; `> $80,000–$100,000`: `$1,500`; `> $100,000–$120,000`: `$1,000`; `> $120,000–$140,000`: `$500`; `> $140,000`: `$0`.
   - **HOH:** `<= $30,000`: `$3,000`; `> $30,000–$45,000`: `$2,500`; `> $45,000–$60,000`: `$2,000`; `> $60,000–$75,000`: `$1,500`; `> $75,000–$90,000`: `$1,000`; `> $90,000–$105,000`: `$500`; `> $105,000`: `$0`.
   - **Single / MFS:** `<= $20,000`: `$3,000`; `> $20,000–$30,000`: `$2,500`; `> $30,000–$40,000`: `$2,000`; `> $40,000–$50,000`: `$1,500`; `> $50,000–$60,000`: `$1,000`; `> $60,000–$70,000`: `$500`; `> $70,000`: `$0`.
2. **NC Itemized Deductions (`nc.d400scha`, `Unsupported` pending `D-401 (2026)`):**
   - `nc-dor.std-itemized.2026` notes the `$10,000` (`$5,000` MFS) IRC § 164 real estate tax cap *"For taxable years 2018 through 2025."* Because federal P.L. 119-21 raised the federal SALT cap for 2025–2029 and `D-401 (2026)` has not yet been published to confirm NC's 2026 Schedule A real estate tax limit or IRC conformity update, Tier 1 emits `Diagnostic::unsupported` (`nc.itemized_deductions`) whenever `nc.itemized.*` is supplied/claimed.
3. **Below-AGI Federal Deductions (`§ 170(p)`, Schedule 1-A, `§ 199A`):**
   - Because Form D-400 starts at Federal AGI (`nc.d400.l6 = us.f1040.l11b`), federal below-AGI deductions (`us.f1040.charity_non_itemizer`, `us.sch1a.l38`, `us.f1040.l13a`) do not flow into NC taxable income.
4. **Out-of-Scope `Unsupported` Boundaries:** Part-year/nonresident (`Schedule PN`), `D-400TC` other-state credit (`nc.other_state_credit`), Bailey/Uniformed Services retirement, NC-NOL, PTE adjustments, and paper PDF export (`nc.pdf_2026_unavailable`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`nc-single-w2`) | Single NC resident, W-2 `$72,750`, NC withheld `$2,500` | `nc.d400.l6 = 72750`, `l11 = 12750`, `l14 = 60000`, `l15 = 2394` (`60000 * 3.99%`), `refund_or_owed = 106` |
| Synthetic TY2026 MFJ Dependents (`nc-mfj-dependents`) | MFJ NC residents, W-2 `$75,000` (NC wh `$2,000`), 2 CTC children | `nc.d400.l6 = 75000`, `l10a = 2`, `l10b = 4000`, `l11 = 25500`, `l14 = 45500`, `l15 = 1815` (`45500 * 3.99% = 1815.45 -> 1815`), `refund_or_owed = 185` |
| Synthetic TY2026 Investor (`nc-investor-treasury`) | Single NC resident, W-2 `$60,000` (NC wh `$2,600`), 1099-INT box1 `$1,500` + box3 `$3,500`, 1099-DIV `$2,000`, LTCG `$12,000` | `nc.d400.l6 = 79000`, `l9 = 3500`, `l11 = 12750`, `l14 = 62750`, `l15 = 2504` (`62750 * 3.99% = 2503.725 -> 2504`), `refund_or_owed = 96` |
| Synthetic TY2026 Boundary (`nc-other-state-unsupported`) | Single NC resident, W-2 `$400,000`, `nc.other_state_credit_claimed = true` | `nc.summary.agi = 400000`, `expected_unsupported = ["nc.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`G.S. § 105-153.7(a)`; `nc-leg.gs105-153-7.2026`; `nc-dor.nc30.2026` p. 1):** Individual income tax flat rate decreased from **`4.25%`** (TY2025) to **`3.99%`** (TY2026, per Session Law 2023-134).
- **Standard Deduction & Child Deduction (`nc-leg.gs105-153-5.2026`):** Standard deduction remains `$12,750` (Single/MFS) / `$19,125` (HOH) / `$25,500` (MFJ/QSS), and Child Deduction tiers remain unchanged.
- **Effective 2026 Statutory Amendments (`nc-leg.gs105-153-5.2026`):** Claim of right (`§ 105-153.5(a)(2)d`), S-Corp basis (`(c1)`), and federal partnership adjustment (`(c2)(24)-(25)`) updates took effect Jan. 1, 2026.

## Open questions

- **2026 `D-400` / `D-401` Publication:** Awaiting 2026 `D-401` instruction booklet for final NC Schedule A real estate property tax cap confirmation (`nc.itemized.*` remains guarded `Unsupported` in Tier 1).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter nc-2026`: verified 4/4 pinned sources (`nc-dor.nc30.2026`, `nc-dor.std-itemized.2026`, `nc-leg.gs105-153-7.2026`, `nc-leg.gs105-153-5.2026`).
  - Audited cached primary sources directly: confirmed TY2026 **`3.99%`** flat rate (`G.S. § 105-153.7(a)` "After 2025 3.99%", `NC-30 (2026)` p. 1), standard deduction `$12,750 / $19,125 / $25,500` (`$0` MFS spouse itemizing or ineligible for fed std ded), Child Deduction tiers (`G.S. § 105-153.5(a1)`), and `"2018 through 2025"` SALT cap note supporting the conservative `nc.itemized_deductions` `Unsupported` boundary.
  - Cross-checked `crates/t4a-states-2025/src/nc.rs` & `params/nc.toml`: confirmed `primary_form() = Some("nc.d400")`, `nc.summary.{agi,total_tax,refund_or_owed}`, `l20a`/`l20b` (taxpayer/spouse withholding), and Z3-compatible `[flat_tax]` (`over = "0"`, `rate = "3.99"`).
  - Recomputed all 3 numeric worked examples (`nc-single-w2`, `nc-mfj-dependents`, `nc-investor-treasury`) in Python `Decimal` (`ROUND_HALF_UP`): exact match.
