# California Schedule D (540) — California Capital Gain or Loss Adjustment — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
| :--- | :--- |
| Form | `ca.schd` (`Schedule D (540)` — California Capital Gain or Loss Adjustment; `California Capital Loss Carryover Worksheet`; Schedule CA (540) Part I, Section A, Line 7a integration `ca.schca.l7a.{a,b,c}`) |
| Sources | **2026 Conformity & Indexing:** `ftb.taxnews-2026-10.2026`, `ftb.whats-new.2026`, `ftb.sb711-final.2025`<br>**Schedule D (540) & Schedule CA (540) Primary Sources (2025 structural baseline pending late-December 2026 FTB release):** `ftb.schd.2025`, `ftb.ischd.2025`, `ftb.ischca.2025`, `ftb.p540.2025`, `ftb.p1001.2025`, `ftb.blank.schca.2025`<br>**Federal Cross-References:** `irs.i1040sd.2025`, `irs.p505.2026`, `congress.pl119-21.2025`, [`f540-core.md`](f540-core.md), [`f540-phase2.md`](f540-phase2.md) |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year California resident (`ca.residency = "full_year_resident"`) Schedule D (540) capital gain or loss adjustment, `$3,000 / $1,500` capital loss deduction limit, prior-year and next-year California Capital Loss Carryover Worksheets (`2025 -> 2026` and `2026 -> 2027`), HSA capital gain/loss routing (`ca.hsa.capital_gain`), and Schedule CA (540) Part I, Section A, Line 7a Columns B & C integration into California AGI (`ca.f540.l17`). Explicit `Unsupported` boundaries listed below (QSBS, QOF, installment sales / FTB 3805E, like-kind exchanges, Schedule K-1, Schedule D-1, FTB 3803 / 3805P, undistributed RIC gains, Form 540NR). |

---

## Release & Statutory Conformity Note (Tax Year 2026)

1. **Conformity Baseline (`Jan 1, 2025` IRC Cutoff):**
   - Under `SB 711` (Ch. 231, Stats. 2025) and `SB 1435` (Ch. 233, Stats. 2026), California's general IRC conformity date is **January 1, 2025** for taxable years beginning on or after January 1, 2025 (`ftb.taxnews-2026-10.2026`; `ftb.whats-new.2026`; `ftb.ischd.2025`, "General Information").
   - California generally conforms to federal capital gain/loss mechanics (`ftb.ischd.2025`, "General Information") **except as otherwise provided**, with four foundational structural differences:
     1. **No Short-Term / Long-Term Split & No Preferential Rate:** California taxes both short-term and long-term capital gains as ordinary income (`ftb.ischca.2025`, Line 7a; `ftb.p540.2025`, p. 60). Consequently, **Schedule D (540) does NOT split short-term and long-term transactions** — unlike federal Form 1040 Schedule D (Parts I and II), all California capital asset dispositions, carryovers, and distributions are combined in a single unified calculation (`ftb.schd.2025`, Sides 1–4).
     2. **Capital Loss Deduction Limit (`IRC § 1211(b)`):** Net capital loss deduction is capped at **`$3,000`** (`$1,500` if married/RDP filing separately) (`ftb.schd.2025`, Line 9b; `ftb.ischd.2025`, Line 9). This statutory cap is unindexed and unchanged for TY2026.
     3. **No Capital Loss Carryback:** Capital loss carrybacks are prohibited in California (`ftb.ischd.2025`, "Purpose" -> `ftb.p1001.2025`, p. 10; `ftb.ischca.2025`, Line 7a).
     4. **Statutory Nonconformity to Federal Exclusions/Deferrals:** California does **not** conform to `IRC §§ 1045 / 1202` Qualified Small Business Stock (QSBS) exclusion/deferral (including post-`Jan 1, 2025` `P.L. 119-21 § 70431` expansion; `congress.pl119-21.2025`, pp. 6, 170), `IRC §§ 1400Z-1 / 1400Z-2` Qualified Opportunity Fund (QOF) deferral/exclusion, TCJA `IRC § 1221` exclusion of self-created patents/inventions/formulas (`ftb.sb711-final.2025`, p. 11), or `IRC § 223` Health Savings Account (HSA) tax deferral (`ftb.ischd.2025`, "Important Information — Capital Assets" & Line 1 Col. (e); `ftb.ischca.2025`, Line 7a; `ftb.p1001.2025`, pp. 9–11).
2. **Pre-Release 2026 FTB Form Gate (`Info` Diagnostic):**
   - As of `2026-11-26`, FTB has not yet published `2026-540-d.pdf` or `2026-540-d-instructions.html` (HTTP 404; expected late December 2026 per `ftb.taxnews-2026-10.2026`).
   - Whenever Schedule D (540) is triggered (`ca.schd.required == true`), the engine **MUST emit a non-blocking `Info` diagnostic** noting that Schedule D (540) line structure (`1a–1v`, `2–12b`) and the Capital Loss Carryover Worksheet (`1–8`) are mapped from `ftb.schd.2025` and `ftb.ischd.2025` pending late-December 2026 FTB publication.
3. **Whole-Dollar Arithmetic:** All computations use `t4a_money::Money` (`clippy::float_arithmetic` denied). Each transaction's sales price, basis, and gain/loss round to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up) at the line boundary (`docs/CONVENTIONS.md#money`).

---

## Inputs

Consumes [`f540-core.md`](f540-core.md) inputs plus federal capital-transaction outputs and California-specific capital/carryover facts:

### Filing Status & Residency
| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.residency` / `ca.residency.status` | Enum | `"full_year_resident"` required; `"part_year_resident"` / `"nonresident"` emits `Unsupported` (Schedule D (540NR)) | `ftb.ischd.2025`; [`f540-core.md`](f540-core.md) |
| `ca.filing_status` / `us.filing_status` | Enum | `single \| mfj \| mfs \| hoh \| qss` (determines `$3,000` vs `$1,500` MFS loss limit on Line 9b) | `ftb.schd.2025`, Line 9b |

### Federal Facts & Lines Consumed (`t4a-fed-2026`)
| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l7a` | Money (signed) | Federal Form 1040 / 1040-SR line 7a capital gain or (loss) (`-> ca.schd.l10`) | `ftb.schd.2025`, Line 10 |
| `us.documents.capital_gain_distributions` | Money | Sum of federal Form 1099-DIV, box 2a (`-> ca.schd.l3` when Schedule D (540) is active) | `ftb.schd.2025`, Line 3; `ftb.ischd.2025`, Line 3 |
| `us.capital_sales.<n>.*`, `us.1099-b.<n>.*` | Lot records | Federal capital asset dispositions (`proceeds`/`box1d`, `basis`/`box1e`, `adjustment`/`box1g`, `wash_disallowed`, `selling_expenses`); optional CA per-lot overrides `ca_proceeds`, `ca_basis`, `ca_adjustment` | `ftb.ischd.2025`, Line 1; `crates/t4a-fed-2026/src/rules/capital.rs` |
| `us.schd.l1a.{d,e,h}`, `us.schd.l8a.{d,e,h}` | Money | Direct federal Schedule D short-term/long-term broker summary amounts (merged without ST/LT split when CA Schedule D runs) | `ftb.ischd.2025`, Line 1 |
| `us.schd.ws.carryover.l8`, `us.schd.ws.carryover.l13` | Money | Federal incoming prior-year ST/LT capital loss carryovers (used for carryover confirmation guard) | `ftb.ischd.2025`, Line 6; `crates/t4a-fed-2026/src/rules/capital.rs` |
| `us.schd.l16`, `us.schd.l21` | Money (signed) | Federal Schedule D combined gain/loss and allowed loss deduction | `crates/t4a-fed-2026/src/rules/capital.rs` |
| `us.schd.l4`, `us.schd.l5`, `us.schd.l11`, `us.schd.l12`, `us.schd.l0.qof` | Money / Bool | Federal specialty Schedule D lines / QOF flag (trigger `Unsupported` boundaries if non-zero / true) | `ftb.ischd.2025`; `crates/t4a-fed-2026/src/rules/capital.rs` |

### California-Specific Capital, HSA & Prior-Year Carryover Inputs
| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.schd.filed` | Bool (optional) | Explicit input override forcing Schedule D (540) to be completed (`ca.schd.required = true`); mirrors `us.schd.filed` | `ftb.schd.2025`, header |
| `ca.hsa.capital_gain` | Money (signed) | Net capital gain (positive) or capital loss (negative) realized from sale of investments inside an HSA (taxpayer-maintained CA basis; routed into CA Schedule D Line 1) | `ftb.ischca.2025`, Line 7a; `ftb.p1001.2025`, p. 9 |
| `ca.hsa.capital_loss` | Money (`>= 0`, optional) | Optional positive-magnitude HSA capital loss (netted as `-ca.hsa.capital_loss` if supplied alongside or instead of signed `ca.hsa.capital_gain`) | `ftb.ischca.2025`, Line 7a |
| `ca.capital_sales.<n>.description` | Text | Description of California-only / CA-adjusted capital property (e.g., HSA or differing-basis asset) | `ftb.schd.2025`, Line 1 Col. (a) |
| `ca.capital_sales.<n>.proceeds` | Money | Sales price (gross or net per 1099-B box 6) | `ftb.ischd.2025`, Line 1 Col. (b) |
| `ca.capital_sales.<n>.basis` | Money | California cost or other basis | `ftb.ischd.2025`, Line 1 Col. (c) |
| `ca.capital_sales.<n>.adjustment` | Money (signed) | Optional CA basis/expense adjustment (`selling_expenses` subtracted, `wash_disallowed` added) | `ftb.ischd.2025`, Line 1 Col. (c) |
| `ca.capital_sales.<n>.selling_expenses`, `.wash_disallowed` | Money | Optional selling expenses and CA disallowed wash-sale loss | `ftb.ischd.2025`, Line 1 |
| `ca.schd.l1.<row>.{b,c,d,e}` (`row` in `a..=v`) | Money | Optional direct row overrides matching printed Schedule D (540) lines `1a`–`1v` (`(b)` sales price, `(c)` basis, `(d)` loss `>= 0`, `(e)` gain `>= 0`) | `ftb.schd.2025`, Sides 1–4 |
| `ca.schd.l2.d`, `ca.schd.l2.e` | Money (`>= 0`) | California Schedule(s) K-1 (100S, 541, 565, 568) net loss / net gain (**`Unsupported` if `> $0`**; see Boundaries) | `ftb.schd.2025`, Line 2 |
| `ca.capital_loss.same_as_federal` | Bool | Confirmation that incoming 2025 -> 2026 California capital loss carryover equals total incoming federal carryover (`us.schd.ws.carryover.l8 + us.schd.ws.carryover.l13`) | `ftb.ischd.2025`, Line 6 |
| `ca.capital_loss.prior.direct_carryover` | Money (`>= 0`) | Direct entry of prior-year (2025) California capital loss carryover (`ca.schd.ws.carryover.l8` equivalent) | `ftb.ischd.2025`, Line 6 |
| `ca.capital_loss.prior.agi` | Money (signed) | Prior-year (2025) Form 540, line 17 (California AGI) for computing incoming carryover via Worksheet | `ftb.ischd.2025`, Worksheet Line 2 |
| `ca.capital_loss.prior.deduction` | Money (`>= 0`) | Prior-year (2025) Form 540, line 18 (CA standard or itemized deduction) | `ftb.ischd.2025`, Worksheet Line 3 |
| `ca.capital_loss.prior.taxable_income` | Money (signed, optional) | Optional pre-floor prior-year CA taxable income (`agi - deduction`), used if `prior.agi` and `prior.deduction` are omitted | `ftb.ischd.2025`, Worksheet Line 4 |
| `ca.capital_loss.prior.schd_l8` | Money (signed) | Prior-year (2025) California Schedule D (540), line 8 (combined CA net capital gain or loss) | `ftb.ischd.2025`, Worksheet Line 6 |
| `ca.capital_loss.prior.schd_l11` | Money (signed) | Prior-year (2025) California Schedule D (540), line 11 (allowed CA capital loss deduction, `<= 0`) | `ftb.ischd.2025`, Worksheet Line 1 |
| `ca.capital_loss.prior_nonresident_recalc_required` | Bool | Flag indicating portion of prior-year carryover arose while nonresident (`FTB Pub. 1100` recalculation required -> `Unsupported` unless resolved) | `ftb.ischd.2025`, Line 6 |

---

## Parameters (`crates/t4a-ca-2026/params.toml`)

```toml
[capital_loss]
source = "ftb.schd.2025, Line 9b; ftb.ischd.2025, Line 9; IRC § 1211(b)"
note = "Annual California net capital loss deduction limit (unindexed statutory cap; MFS is half of regular)."
regular = "3000"
mfs = "1500"
```

---

## Lines

### 1. Incoming California Capital Loss Carryover Worksheet (`2025 -> 2026`)

Evaluated to determine `ca.schd.l6` whenever `ca.capital_loss.prior.direct_carryover` is absent and prior-year CA Schedule D loss inputs (`ca.capital_loss.prior.schd_l8` / `schd_l11`) are provided (mirrors federal `us.schd.ws.carryover.*`, except unified without ST/LT split):

| Line id | Label (as printed in `ftb.ischd.2025`, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schd.ws.carryover.l1` | Prior CA Schedule D, line 11 loss as positive | `max(0, -ca.capital_loss.prior.schd_l11)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 1 |
| `ca.schd.ws.carryover.l2` | Prior Form 540, line 17 (CA AGI) | `ca.capital_loss.prior.agi` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 2 |
| `ca.schd.ws.carryover.l3` | Prior Form 540, line 18 (CA deduction) | `ca.capital_loss.prior.deduction` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 3 |
| `ca.schd.ws.carryover.l4` | Subtract line 3 from line 2 (signed) | `ca.capital_loss.prior.taxable_income ?? (ws.l2 - ws.l3)` *(if `< 0`, retain negative)* | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 4 |
| `ca.schd.ws.carryover.l5` | Combine line 1 and line 4 (`>= 0`) | `max(0, ws.l1 + ws.l4)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 5 |
| `ca.schd.ws.carryover.l6` | Prior CA Schedule D, line 8 loss as positive | `max(0, -ca.capital_loss.prior.schd_l8)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 6 |
| `ca.schd.ws.carryover.l7` | Smaller of line 1 or line 5 | `min(ws.l1, ws.l5)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 7 |
| `ca.schd.ws.carryover.l8` | Capital loss carryover to 2026 | `max(0, ws.l6 - ws.l7)` *(if `prior.schd_l8 >= $0` and `prior.schd_l11 >= $0`, `ws.l6 = $0` yields `$0`; incomplete/inconsistent prior records emit `Unsupported`)* | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 8 |

> **Incoming Line 6 Resolution Precedence (`ca.schd.l6`):**
> 1. If `ca.capital_loss.prior.direct_carryover` is provided -> `ca.schd.l6 = max(0, direct_carryover)`.
> 2. Else if `ca.capital_loss.prior.schd_l8 < $0` or `ca.capital_loss.prior.schd_l11 < $0`: verify all required prior-year fields (`agi`/`taxable_income`, `deduction` if `taxable_income` absent, `schd_l8`, `schd_l11`) are present and consistent (`schd_l11 <= $0`, `schd_l8 < $0` iff `schd_l11 < $0`, `|schd_l11| <= |schd_l8|`; otherwise emit `Unsupported`), then `ca.schd.l6 = ca.schd.ws.carryover.l8`.
> 3. Else if `ca.capital_loss.same_as_federal == true` -> `ca.schd.l6 = us.schd.ws.carryover.l8 + us.schd.ws.carryover.l13`.
> 4. Else -> `$0` (and if `us.schd.ws.carryover.l8 + us.schd.ws.carryover.l13 > $0`, emit **`Unsupported`** per Confirmation Guard in Conditions § 3).

---

### 2. Schedule D (540) Lines (`ca.schd.*`)

California Schedule D (540) has **22 transaction rows** (`1a` through `1v` across Sides 1–4: `a–f` Side 1, `g–m` Side 2, `n–t` Side 3, `u–v` Side 4) and summary Lines `2`–`12b` on Side 4.

- **Per-lot gain/loss resolution for Line 1:**
  - Each federal lot (`us.capital_sales.<n>`, `us.1099-b.<n>`) is mapped using `(ca_proceeds ?? fed_proceeds)`, `(ca_basis ?? fed_basis)`, and `(ca_adjustment ?? fed_adjustment)`, regardless of holding period (`short` or `long`), where `fed_proceeds = proceeds + box1d`, `fed_basis = basis + box1e`, and `fed_adjustment = adjustment + box1g + wash_disallowed - selling_expenses` (`crates/t4a-fed-2026/src/rules/capital.rs`). For each lot, `net = round(proceeds) - round(basis) + round(adjustment)`; if `net < 0`, `abs(net)` enters Column `(d)` Loss; if `net > 0`, `net` enters Column `(e)` Gain.
  - Federal direct broker summary lines (`us.schd.l1a.{d,e,h}` and `us.schd.l8a.{d,e,h}`): for each of ST (`l1a`) and LT (`l8a`), `direct_net = h ?? (round(d) - round(e))`; negative enters Column `(d)` Loss, positive enters Column `(e)` Gain.
  - Each standalone California lot (`ca.capital_sales.<n>`) contributes `net = round(proceeds) - round(basis) + round(adjustment + wash_disallowed - selling_expenses)` to Column `(d)` (`net < 0`) or Column `(e)` (`net > 0`).
  - Explicit form rows (`ca.schd.l1.<row>.{b,c,d,e}` for `row` in `a..=v`): if `(d)` or `(e)` is provided, use it directly; else compute from `(b)` sales price and `(c)` basis.
  - **HSA Capital Gain / Loss (`ca.hsa.capital_gain`, `ca.hsa.capital_loss`):** Let `hsa_net = round(ca.hsa.capital_gain) - round(ca.hsa.capital_loss)`. If `hsa_net > $0`, add `hsa_net` to Line 1 Column `(e)` Gain; if `hsa_net < $0`, add `abs(hsa_net)` to Line 1 Column `(d)` Loss.

| Line id | Label (as printed on `ftb.schd.2025`, abbreviated) | Formula / rule | Sign / Rounding | Citation |
|---|---|---|---|---|
| `ca.schd.l1.d` | Line 1 total loss (rows `1a–1v`, col. (d)) | `Σ` loss magnitudes (`max(0, c - b)`) across federal-carried lots (with any `ca_*` overrides), `ca.capital_sales.*`, direct `ca.schd.l1.<row>.d`, and `max(0, -hsa_net)` | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Sides 1–4, Line 1 Col. (d); `ftb.ischd.2025`, Line 1 |
| `ca.schd.l1.e` | Line 1 total gain (rows `1a–1v`, col. (e)) | `Σ` gain magnitudes (`max(0, b - c)`) across federal-carried lots (with any `ca_*` overrides), `ca.capital_sales.*`, direct `ca.schd.l1.<row>.e`, and `max(0, hsa_net)` | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Sides 1–4, Line 1 Col. (e); `ftb.ischd.2025`, Line 1 |
| `ca.schd.l2.d` | Net loss on CA Schedule(s) K-1 (100S, 541, 565, 568), col. (d) | Input (`>= 0`; **`Unsupported` if `> $0`**) | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 2 Col. (d); `ftb.ischd.2025`, Line 2 |
| `ca.schd.l2.e` | Net gain on CA Schedule(s) K-1 (100S, 541, 565, 568), col. (e) | Input (`>= 0`; **`Unsupported` if `> $0`**) | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 2 Col. (e); `ftb.ischd.2025`, Line 2 |
| `ca.schd.l3` | Capital gain distributions (Form 1099-DIV, box 2a) | `us.documents.capital_gain_distributions` (Form 2439 undistributed gains excluded per `ftb.ischd.2025`, Line 3) | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 3; `ftb.ischd.2025`, Line 3 |
| `ca.schd.l4` | Total 2026 gains from all sources | `ca.schd.l1.e + ca.schd.l2.e + ca.schd.l3` | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 4 |
| `ca.schd.l5` | 2026 loss | `ca.schd.l1.d + ca.schd.l2.d` *(printed in `( )` on form)* | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 5 |
| `ca.schd.l6` | California capital loss carryover from 2025 | Incoming CA carryover resolved per Section 1 *(printed in `( )` on form)* | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 6; `ftb.ischd.2025`, Line 6 |
| `ca.schd.l7` | Total 2026 loss | `ca.schd.l5 + ca.schd.l6` *(printed in `( )` on form)* | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 7 |
| `ca.schd.l8` | Net gain or (loss) | `ca.schd.l4 - ca.schd.l7` *(positive if `l4 > l7`; negative if `l7 > l4`)* | **signed**; whole dollars | `ftb.schd.2025`, Side 4, Line 8; `ftb.ischd.2025`, Line 8 |
| `ca.schd.l9a` | The loss on line 8 (magnitude, subline 9a) | If `l8 < 0`: `abs(l8)`; else `$0` *(informational subline 9a)* | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 9a |
| `ca.schd.l9b` | Capital loss limit (`$3,000` or `$1,500` MFS) | `ca.param.capital_loss[mfs ? mfs : regular]` (`$1,500` if `mfs`, else `$3,000`) | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 9b; `ftb.ischd.2025`, Line 9 |
| `ca.schd.l9` | Allowed California capital loss (when line 8 is a loss) | If `l8 < 0`: `-min(-l8, ca.schd.l9b)`; else `$0` *(printed in `( )` on form)* | **signed** (`<= 0`); whole dollars | `ftb.schd.2025`, Side 4, Line 9; `ftb.ischd.2025`, Line 9 |
| `ca.schd.l10` | Gain or (loss) from federal Form 1040 / 1040-SR, line 7a | `us.f1040.l7a` | **signed**; whole dollars | `ftb.schd.2025`, Side 4, Line 10 |
| `ca.schd.l11` | California gain from line 8 or (loss) from line 9 | If `l8 < 0`: `ca.schd.l9`; else `ca.schd.l8` | **signed**; whole dollars | `ftb.schd.2025`, Side 4, Line 11 |
| `ca.schd.l12a` | If line 10 is more than line 11 (`-> Sch CA l7a Col B`) | `max(0, ca.schd.l10 - ca.schd.l11)` | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 12a; `ftb.ischd.2025`, Line 12a |
| `ca.schd.l12b` | If line 10 is less than line 11 (`-> Sch CA l7a Col C`) | `max(0, ca.schd.l11 - ca.schd.l10)` | `>= 0` magnitude; whole dollars | `ftb.schd.2025`, Side 4, Line 12b; `ftb.ischd.2025`, Line 12b |

---

### 3. Schedule CA (540) Part I, Section A, Line 7a & Form 540 AGI Flow

Per `ftb.schd.2025` Lines 12a–12b and `ftb.ischca.2025` Line 7a:

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schca.l7a.a` | Capital gain or (loss) — Federal (Col. A) | `us.f1040.l7a` | whole dollars (signed) | `ftb.ischca.2025`, Col. A; `ftb.blank.schca.2025`, Side 1 |
| `ca.schca.l7a.b` | Capital gain or (loss) — Subtractions (Col. B) | If `ca.schd.required`: `ca.schd.l12a`; else `$0` | whole dollars (`>= 0`) | `ftb.schd.2025`, Line 12a; `ftb.ischd.2025`, Line 12a |
| `ca.schca.l7a.c` | Capital gain or (loss) — Additions (Col. C) | If `ca.schd.required`: `ca.schd.l12b`; else `$0` | whole dollars (`>= 0`) | `ftb.schd.2025`, Line 12b; `ftb.ischd.2025`, Line 12b |
| `ca.schca.s1.l10.b` | Total income subtractions (Col. B) | Existing sum **plus `ca.schca.l7a.b`** (`l2b.b + l6b.b + l7a.b + s1.l1.b + s1.l7.b + s1.l9a.b`) | whole dollars | `ftb.ischca.2025`, Line 10; `rules.rs` |
| `ca.schca.s1.l10.c` | Total income additions (Col. C) | Existing sum **plus `ca.schca.l7a.c`** (`l1z.c + l2b.c + l3b.c + l7a.c + s1.l2a.c`) | whole dollars | `ftb.ischca.2025`, Line 10; `rules.rs` |
| `ca.f540.l14` .. `l17` | California AGI (`ca.f540.l17`) | `l14 = max(0, l27.b) + max(0, -l27.c)` and `l16 = max(0, l27.c) + max(0, -l27.b)`, so **`l17 = us.f1040.l11b - l14 + l16`** (`= l13 - (l27.b - l27.c)`) replaces `us.f1040.l7a` with `ca.schd.l11` (`us.f1040.l7a - l12a + l12b == ca.schd.l11` algebraically in all gain/loss combinations) | whole dollars | [`f540-core.md`](f540-core.md); `ftb.p540.2025`, pp. 13, 66 |

> **Acyclic Dependency Check (Zero Circularity):**
> - Schedule D (540) Lines `1–12b` depend ONLY on transactions, carryovers from 2025, `ca.hsa.capital_gain`, `us.f1040.l7a`, and `ca.filing_status` — **they do NOT depend on `ca.f540.l17` or `ca.f540.l18`**.
> - `ca.schca.l7a.{b,c}` flows into `ca.schca.s1.l10.{b,c}` -> `ca.schca.s1.l27.{b,c}` -> `ca.f540.l14..l17` -> `ca.f540.l18` (note: Schedule CA Part II itemized percentage caps and 2% miscellaneous floor use **federal AGI `ca.f540.l13`**, not `ca.f540.l17`) -> `ca.f540.l19`.
> - Finally, the **Outgoing California Capital Loss Carryover Worksheet (`2026 -> 2027`)** consumes `ca.schd.l8`, `ca.schd.l11`, `ca.f540.l17`, and `ca.f540.l18` cleanly at the end of the DAG.

---

### 4. Outgoing California Capital Loss Carryover Worksheet (`2026 -> 2027`)

Evaluated whenever `ca.schd.l8 < $0` (including returns where `ca.schd.l12a = $0` and `ca.schd.l12b = $0`, because differences between `ca.f540.l17 - ca.f540.l18` and federal `us.f1040.l11b - us.f1040.l14` can cause California's 2026 -> 2027 carryover to diverge from federal `us.schd.ws.next_carryover.{l8,l13}`):

| Line id | Label (as printed in `ftb.ischd.2025`, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schd.ws.next_carryover.l1` | Loss from Schedule D (540), line 11, as positive | `max(0, -ca.schd.l11)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 1 |
| `ca.schd.ws.next_carryover.l2` | Form 540, line 17 (CA AGI) | `ca.f540.l17` | whole dollars (signed) | `ftb.ischd.2025`, Carryover Worksheet, Line 2 |
| `ca.schd.ws.next_carryover.l3` | Form 540, line 18 (CA deduction) | `ca.f540.l18` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 3 |
| `ca.schd.ws.next_carryover.l4` | Subtract line 3 from line 2 (if `< 0`, retain negative) | `ca.f540.l17 - ca.f540.l18` | whole dollars (signed) | `ftb.ischd.2025`, Carryover Worksheet, Line 4 |
| `ca.schd.ws.next_carryover.l5` | Combine line 1 and line 4 (if `< 0`, enter `-0-`) | `max(0, ws.l1 + ws.l4)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 5 |
| `ca.schd.ws.next_carryover.l6` | Loss from Schedule D (540), line 8, as positive | `max(0, -ca.schd.l8)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 6 |
| `ca.schd.ws.next_carryover.l7` | Smaller of line 1 or line 5 | `min(ws.l1, ws.l5)` | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 7 |
| `ca.schd.ws.next_carryover.l8` | Capital loss carryover to 2027 | `max(0, ws.l6 - ws.l7)` *(zero if `ca.schd.l8 >= $0`)* | whole dollars | `ftb.ischd.2025`, Carryover Worksheet, Line 8 |

> **Prior-Year Extractor Coordination (`t4a-import`):**
> `ca.schd.ws.next_carryover.l8` (alongside `ca.f540.l17`, `ca.f540.l18`, `ca.schd.l8`, and `ca.schd.l11`) mirrors federal `us.schd.ws.next_carryover.{l8,l13}` so `t4a-import` can extract `ca.capital_loss.prior.{agi,deduction,schd_l8,schd_l11}` for TY2027 roll-forward.

---

## Conditions and Edge Cases

### 1. When Schedule D (540) Is Required (`ca.schd.required`)
Per `ftb.schd.2025` ("Do not complete this schedule if all of your California gains (losses) are the same as your federal gains (losses)") and `ftb.ischd.2025` ("Purpose"):
- `ca.schd.required` is **`true`** when ANY of the following holds:
  1. `ca.schd.filed` input override is `true`;
  2. Any CA-specific capital gain/loss input is present/non-zero: `ca.hsa.capital_gain != $0`, `ca.hsa.capital_loss != $0`, non-empty `ca.capital_sales.*`, non-empty `ca.schd.l1.<row>.*`, `ca.schd.l2.d > $0`, `ca.schd.l2.e > $0`, or any federal lot has a `ca_proceeds` / `ca_basis` / `ca_adjustment` differing from its federal amount;
  3. Incoming California carryover (`ca.schd.l6`) differs from total incoming federal carryover (`us.schd.ws.carryover.l8 + us.schd.ws.carryover.l13`), OR explicit `ca.capital_loss.prior.*` inputs are supplied and yield `ca.schd.l11 != us.f1040.l7a`;
  4. `ca.schd.l11 != us.f1040.l7a` (i.e., `ca.schd.l12a > $0` or `ca.schd.l12b > $0`).
- Note: Even when `ca.schd.required == false` (no current-year Line 7a adjustment), `ca.schd.l8`, `ca.schd.l11`, and `ca.schd.ws.next_carryover.*` still evaluate so outgoing 2026 -> 2027 CA carryover is always accurately tracked.

### 2. Coordination with `ca.hsa.capital_gain` (Resolving Existing `Unsupported` Gate)
- Under `ftb.ischca.2025` Line 7a (`ftb.p540.2025`, p. 60), *"Gain or loss from the sale of investments inside an HSA"* is explicitly listed as a difference routed through **Schedule D (540)** to compute Schedule CA (540) Part I, Section A, Line 7a.
- **Design Decision:** Route `ca.hsa.capital_gain` (and optional `ca.hsa.capital_loss`) directly into **Schedule D (540) Line 1** rather than bypassing Schedule D onto `ca.schca.l7a.c`. Routing through Schedule D (540) ensures HSA capital gains/losses properly net against non-HSA capital gains/losses, respect the `$3,000 / $1,500` capital loss deduction limit (Line 9), and flow into the California Capital Loss Carryover Worksheet (Line 8 -> `2027`).
- Consequently, when Schedule D (540) is implemented in `t4a-ca-2026`, `ca.hsa.capital_gain` is **promoted from `Unsupported` to supported** in `crates/t4a-ca-2026/src/rules.rs` (while `ca.hsa.archer_msa_rollover` remains `Unsupported` due to the separate 12.5% tax on Form FTB 3805P). Cross-year cumulative HSA basis tracking remains a taxpayer-maintained record (`ca-hsa-nonconformity.md`).

### 3. Explicit `Unsupported` Boundaries
Returns triggering any of the following **MUST emit an `Unsupported` diagnostic** (never a silent wrong answer):
1. **Incoming Carryover Confirmation Guard:** `us.schd.ws.carryover.l8 + us.schd.ws.carryover.l13 > $0` when neither `ca.capital_loss.prior.*` (`direct_carryover`, `schd_l8`, or `schd_l11`) nor `ca.capital_loss.same_as_federal == true` is supplied.
2. **Nonresident / Part-Year Residency (`FTB Pub. 1100` / Schedule D (540NR)):** `ca.residency != "full_year_resident"` or `ca.capital_loss.prior_nonresident_recalc_required == true`.
3. **Qualified Small Business Stock (`IRC §§ 1045 / 1202`):** `us.capital_sales.*.section1202 == true`, `us.1099-b.*.section1202 == true`, or `ca.schd.qsbs_adjustment != $0` (California allows zero exclusion/rollover; full realized gain is taxable per `ftb.p1001.2025`, p. 11).
4. **Qualified Opportunity Zone Funds (`IRC §§ 1400Z-1 / 1400Z-2`):** `us.schd.l0.qof == true`, `us.capital_sales.*.qof == true`, `us.1099-b.*.qof == true`, or `ca.schd.qof_adjustment != $0`.
5. **California Schedule(s) K-1 (`100S, 541, 565, 568`):** `ca.schd.l2.d != $0`, `ca.schd.l2.e != $0`, `us.schd.l5 != $0`, or `us.schd.l12 != $0`.
6. **Installment Sales (`Form FTB 3805E`), Like-Kind Exchanges (`IRC § 1031` / Form 8824), Casualties (`Form 4684`), Straddles (`§ 1092` / Form 6781), Business Property (`Schedule D-1` / Form 4797):** `ca.ftb3805e.*`, `ca.schd.like_kind_exchange == true`, `us.schd.l4 != $0`, `us.schd.l11 != $0`, `us.capital_sales.*.straddle == true`, `us.1099-b.*.straddle == true`, or `ca.business.has_depreciation_difference == true`.
7. **Other Specialty Capital Regimes & Related Forms:**
   - **Form FTB 3805P** (`ca.hsa.archer_msa_rollover`, early retirement additional tax) and **Form FTB 3803** (`ca.ftb3803.*` / `ca.kiddie_tax.*` parent/child capital gain election).
   - **Form 2439 Undistributed RIC Capital Gains** (`ca.schd.ric_undistributed_gain != $0`, `ftb.p1001.2025`, p. 10).
   - **Assisted Housing Gain Deferral (`R&TC § 18041.5`)** (`ca.schd.assisted_housing_deferral == true`), **Self-Created Patents (`IRC § 1221(a)(3)` nonconformity)** (`ca.schd.patent_capital_asset == true`), **Pre-1987 Inherited/S-Corp Basis**, **Form FTB 3801 Passive Activity Losses** (`ca.ftb3801.*`), and **Capital Loss Carrybacks** (`ca.schd.carryback_claimed == true`, `ftb.p1001.2025`, p. 10).

---

## Worked Examples (Become Tests)

All arithmetic below is verified using Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: Multi-Year CA vs. Federal Capital Loss Carryover + Current-Year Transactions + 2027 Carryover
- **Facts:** Single, age 35, full-year CA resident, not dependent, full-year health coverage. W-2 `$90,000` (box 1 & 16, `"CA"` `$3,500`). Current-year sales (same basis federally & CA): ST lot proceeds `$8,000`, basis `$6,000` (`+$2,000`); LT lot proceeds `$10,000`, basis `$15,000` (`-$5,000`); 1099-DIV box 2a `$1,000`.
  - Federal prior-year carryover: `us.schd.ws.carryover.l8 = $0`, `us.schd.ws.carryover.l13 = $2,000`.
  - California 2025 prior-year inputs (`ca.capital_loss.prior.*`): `agi = $20,000`, `deduction = $5,706`, `schd_l8 = -$11,000`, `schd_l11 = -$3,000`.
- **Incoming CA Carryover Worksheet (`2025 -> 2026`):** `ws.l1 = $3,000`, `ws.l2 = $20,000`, `ws.l3 = $5,706`, `ws.l4 = $14,294`, `ws.l5 = $17,294`, `ws.l6 = $11,000`, `ws.l7 = $3,000` -> **`ca.schd.ws.carryover.l8 = ca.schd.l6 = $8,000`**.
- **Federal (`t4a-fed-2026`):** `us.schd.l7 = $2,000`, `us.schd.l15 = -$6,000`, `us.schd.l16 = -$4,000`, `us.schd.l21 = us.f1040.l7a = -$3,000`, `us.f1040.l11b = $87,000`, `us.schd.ws.next_carryover.l13 = $1,000`.
- **California Schedule D (540) & Form 540:**
  - `ca.schd.l1.d = $5,000`, `ca.schd.l1.e = $2,000`, `ca.schd.l3 = $1,000`.
  - `ca.schd.l4 = $3,000`, `ca.schd.l5 = $5,000`, `ca.schd.l6 = $8,000`, `ca.schd.l7 = $13,000`.
  - `ca.schd.l8 = -$10,000`, `ca.schd.l9 = -$3,000`, `ca.schd.l10 = -$3,000`, `ca.schd.l11 = -$3,000`.
  - `ca.schd.l12a = $0`, `ca.schd.l12b = $0` (`ca.schca.l7a.b = $0`, `c = $0`).
  - **`ca.f540.l17 (CA AGI) = $87,000`**, `ca.f540.l18 = $5,900`, `ca.f540.l19 = $81,100`. Schedule X: `$3,310.88 + 0.093 * ($81,100 - $75,197) = $3,859.859` -> **`ca.f540.l31 = $3,860`** *(emits `Info` notes for Schedule D baseline and `<= $100k` Tax Table)*.
- **Outgoing CA Carryover Worksheet (`2026 -> 2027`):** `ws.l1 = $3,000`, `ws.l2 = $87,000`, `ws.l3 = $5,900`, `ws.l4 = $81,100`, `ws.l5 = $84,100`, `ws.l6 = $10,000`, `ws.l7 = $3,000` -> **`ca.schd.ws.next_carryover.l8 = $7,000`** (vs. federal `$1,000`).

### Example 2: CA Carryover Offsets Federal Capital Gain (`l12a` -> Schedule CA Line 7a Col. B) & MFS `$1,500` Limit
- **Part 2A (`Single`, CA carryover `$9,000` vs. Federal `$0`):**
  - W-2 `$100,000`; current-year lot proceeds `$15,000`, basis `$10,000` (`+$5,000` gain); `ca.capital_loss.prior.direct_carryover = $9,000`.
  - Federal: `us.f1040.l7a = $5,000`, `us.f1040.l11b = $105,000`.
  - CA Schedule D: `l4 = $5,000`, `l5 = $0`, `l6 = $9,000`, `l7 = $9,000`, `l8 = -$4,000`, `l9 = -$3,000`, `l10 = $5,000`, `l11 = -$3,000` -> **`ca.schd.l12a = $8,000`** -> **`ca.schca.l7a.b = $8,000`**.
  - **`ca.f540.l17 (CA AGI) = $105,000 - $8,000 = $97,000`**. Outgoing 2027 carryover: **`ca.schd.ws.next_carryover.l8 = $1,000`**.
- **Part 2B (`MFS`, `$1,500` Loss Limit):**
  - W-2 `$100,000`; lot proceeds `$10,000`, federal basis `$11,000` (`-$1,000` Fed loss), `ca_basis = $14,000` (`-$4,000` CA loss); no carryover.
  - CA Schedule D (`mfs`): `l8 = -$4,000`, `l9b = $1,500`, **`l9 = -$1,500`**, `l10 = -$1,000`, `l11 = -$1,500` -> **`ca.schd.l12a = $500`** -> **`ca.schca.l7a.b = $500`**.
  - **`ca.f540.l17 = $98,500`**, `ca.f540.l18 = $5,900`, `ws.l4 = $92,600`, `ws.l6 = $4,000`, `ws.l7 = $1,500` -> **`ca.schd.ws.next_carryover.l8 = $2,500`**.

### Example 3: HSA Capital Gain (`ca.hsa.capital_gain`) + Basis Difference (`l12b` -> Schedule CA Line 7a Col. C)
- **Facts:** Single, under 65, full-year health coverage. W-2 `$80,000` (`"CA"` `$4,000`). 1099-B lot: proceeds `$12,000`, federal basis `$14,000` (`-$2,000` Fed loss), `ca_basis = $10,000` (`+$2,000` CA gain). HSA earnings: `ca.hsa.interest = $200`, `ca.hsa.capital_gain = $3,000`.
- **Federal:** `us.f1040.l7a = -$2,000`, `us.f1040.l11b = $78,000`.
- **CA Schedule D (540):** `ca.schd.l1.e = $2,000 + $3,000 = $5,000`, `ca.schd.l1.d = $0`, `l4 = $5,000`, `l7 = $0`, `l8 = $5,000`, `l10 = -$2,000`, `l11 = $5,000` -> **`ca.schd.l12b = $7,000`** -> **`ca.schca.l7a.c = $7,000`**.
- **Schedule CA & Form 540:** `ca.schca.l2b.c = $200`, `ca.schca.l7a.c = $7,000` -> `ca.f540.l16 = $7,200`, **`ca.f540.l17 (CA AGI) = $85,200`**, `l18 = $5,900`, `l19 = $79,300`. Schedule X: `$3,310.88 + 0.093 * ($79,300 - $75,197) = $3,692.459` -> **`l31 = $3,692`**, `l32 = $158`, `l33 = l64 = $3,534`, `l71 = $4,000`, **`l115 (Refund) = $466`**.

### Example 4: Negative Pre-Floor CA Taxable Income on Outgoing Carryover Worksheet (`ws.l4 < 0`)
- **Facts:** Single, W-2 `$4,000`, standard deduction `$5,900`, full-year health coverage. Lot: proceeds `$5,000`, federal basis `$5,000` (`$0` Fed gain/loss), `ca_basis = $10,000` (`-$5,000` CA loss).
- **CA Schedule D & Form 540:** `l8 = -$5,000`, `l9 = -$3,000`, `l10 = $0`, `l11 = -$3,000` -> **`ca.schd.l12a = $3,000`** (`ca.schca.l7a.b = $3,000`). **`ca.f540.l17 = $1,000`**, `ca.f540.l18 = $5,900`, `ca.f540.l19 = $0`.
- **Outgoing CA Carryover Worksheet (`2026 -> 2027`):** `ws.l1 = $3,000`, `ws.l2 = $1,000`, `ws.l3 = $5,900`, **`ws.l4 = -$4,900`**, `ws.l5 = max(0, $3,000 - $4,900) = $0`, `ws.l6 = $5,000`, `ws.l7 = min($3,000, $0) = $0` -> **`ca.schd.ws.next_carryover.l8 = $5,000`** (full `$5,000` carries forward because CA standard deduction exceeded income).

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 (`t4a-ca-2025`) | TY2026 (`t4a-ca-2026`) | Source |
| :--- | :--- | :--- | :--- |
| Schedule D (540) Support | Not implemented (`ca.schca.l7a.{b,c}` absent; `ca.hsa.capital_gain` `Unsupported`) | **Full Schedule D (540) & Carryover Worksheet** specified for `t4a-ca-2026`, including `ca.hsa.capital_gain` routing | `ftb.schd.2025`; `ftb.ischd.2025`; `ftb.ischca.2025` |
| IRC Conformity Date | `Jan 1, 2025` (`SB 711`) | `Jan 1, 2025` (`SB 711` + `SB 1435`); nonconforming to `P.L. 119-21 § 70431` QSBS expansion & pre-existing `§§ 1202/1045/1400Z/223` | `ftb.taxnews-2026-10.2026`; `ftb.sb711-final.2025` |
| Capital Loss Deduction Limit | `$3,000` (`$1,500` MFS) | Unchanged (`$3,000` / `$1,500` MFS) | `ftb.schd.2025`, Line 9b |

---

## Open Questions

1. **Late-December 2026 FTB Release:** Verify `2026-540-d.pdf` and `2026-540-d-instructions.html` upon FTB publication (late December 2026) to confirm no line renumbering (`1a–1v`, `2–12b`) or Carryover Worksheet (`1–8`) changes occurred, and lift the pre-release `Info` diagnostic once verified.
2. **Schedule D (540NR) Nonresident/Part-Year Allocation:** Out of scope for TY2026 resident-only `t4a-ca-2026`; defer to future Form 540NR implementation.
3. **`t4a-import` Roll-Forward Wiring:** Confirm whether `t4a-import` should automatically emit `ca.capital_loss.prior.*` from `ca.schd.ws.next_carryover.l8` when rolling forward TY2026 `.t4a` returns into TY2027.

---

## Verification log

- **Independent Reviewer & Date:** Independent Verifier (`2026-11-26`) per [`docs/CONVENTIONS.md#specs`](../../../docs/CONVENTIONS.md#specs).
- **Source Registry & Cache Audit:**
  - Ran `cargo xtask fetch-sources --filter ca-2026-schd`: all 3 sources (`ftb.schd.2025`, `ftb.ischd.2025`, `ftb.ischca.2025`) verified `ok`.
  - Verified all 12 cited source IDs exist across `research/sources/*.toml` (`ca-2026-schd.toml`, `ca-2026.toml`, `ca-2025.toml`, `us-2025.toml`/`us-2026.toml`, `ca-blank-2025.toml` etc.).
  - Inspected cached primaries directly: `ftb.schd.2025.pdf` (Sides 1–4: Lines `1a–1v` and `2–12b`), `ftb.ischd.2025.html` (Line `1–12b` instructions, Line 12a/12b examples, and 8-line California Capital Loss Carryover Worksheet), `ftb.ischca.2025.html` (Part I Section A Line 7a), `ftb.p540.2025.pdf` (p. 60), `ftb.p1001.2025.pdf` (pp. 9–11), `ftb.sb711-final.2025.pdf` (p. 11), `ftb.taxnews-2026-10.2026.html`, `ftb.whats-new.2026.html`, and `congress.pl119-21.2025.pdf` (pp. 6, 170).
- **Codebase Compatibility Cross-Check:**
  - Checked `crates/t4a-ca-2026/src/rules.rs`: confirmed `ca.schca.l7a.a` (`<- us.f1040.l7a`) is distinct from `ca.schca.s1.l7.{a,b}` (unemployment), `ca.schca.s1.l10.{b,c}` needs `ca.schca.l7a.{b,c}` added, `ca.f540.l14/l16` handles signed `l27.{b,c}` cleanly without sign inversion, and `ca.hsa.capital_gain` is currently gated in `ca.scope` (ready to be promoted when Schedule D is implemented).
  - Checked `crates/t4a-fed-2026/src/rules/{capital.rs,f1040.rs}` and `crates/t4a-graph/src/graph.rs`.
- **Exact Computational Audit:** Recomputed all 4 Worked Examples (including Part 2A and Part 2B MFS `$1,500` limit, Schedule X tax calculations, and both Incoming/Outgoing Carryover Worksheets) in Python `Decimal` (`ROUND_HALF_UP`) — 100% match across all figures.
- **Discrepancies Found & Fixed:**
  1. Corrected `ftb.p1001.2025` page citation for Form 2439 Undistributed RIC Capital Gains from `p. 8` to `p. 10`, and removed unverified `R&TC §§ 18151 / 18152 / 18155` citations that were not present in any cached source (retaining verified `R&TC § 18041.5` and `P.L. 119-21 § 70431`).
  2. Separated optional input override `ca.schd.filed` from derived node `ca.schd.required` (matching `us.schd.filed` / `us.capital.schedule_required` in `crates/t4a-fed-2026/src/rules/capital.rs` and avoiding `t4a-graph` input/derived ID collision).
  3. Clarified `fed_proceeds`, `fed_basis`, and `fed_adjustment` definitions from `crates/t4a-fed-2026/src/rules/capital.rs` and fixed `ca.schd.ws.carryover.l8` / Precedence rule 2 so incomplete/inconsistent prior-year records (`schd_l8 < $0` with absent/non-negative `schd_l11`) emit `Unsupported` instead of silently short-circuiting to `$0`.
  4. Corrected `ca.schd.l9a` label to match printed `ftb.schd.2025` Side 4 Line 9a (`"The loss on line 8"`), refined `ca.f540.l14/l16` formula to match `rules.rs`, and broadened `ca.schd.l2.{d,e}` K-1 `Unsupported` check to `!= $0`.
